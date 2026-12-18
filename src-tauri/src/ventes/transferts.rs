//! Transferts : un document créé à partir d'un autre, tout de suite enregistré (puis modifiable).
//!
//! - Devis → commande : toutes les lignes, chacune liée à sa ligne de devis. Un devis encore en
//!   attente est accepté au passage. Une seule commande active (non annulée) par devis.
//! - Commande → bon de livraison (brouillon) : les lignes suivies qui ont encore une quantité
//!   disponible, pour cette quantité ; chaque ligne pointe vers sa ligne de commande (pilote).
//!   Les titres des sections concernées sont repris. L'utilisateur ajuste ensuite les quantités.
//! - Devis ou commande → facture (brouillon) : quantités restant à facturer, acompte, situation
//!   (avancement cumulé) ou solde ; bons de livraison validés → une facture ; facture émise →
//!   avoir d'annulation ou partiel. Les montants sont calculés par `facturation::completer`.
//!
//! Les sous-lignes (éco-contribution, unités offertes, articles obligatoires) passent avec leur
//! ligne (`rattachement::reprendre`) ; l'éco-contribution suit toujours ce qui est repris.

use rusqlite::{params, Connection, Transaction};
use serde_json::json;

use super::rattachement::{self, Rattachement, Titres};
use super::facturation::{self, ModeFacturation};
use super::model::{DemandeFacture, DocumentDetail, SaisieDocument, SaisieLigne};
use super::repo::{self, aujourd_hui, copie, copie_ligne, Base, Copie};
use super::{Action, Etat, NatureAvoir, NatureFacture, TypeDocument};
use crate::commun::audit::{self, ActionAudit};
use crate::commun::calcul::{RemiseGlobale, TypeLigne};
use crate::error::{AppError, Resultat};
use crate::tr;

fn erreur<T>(champ: &str, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

/// Crée un document de type `vers` à partir du document `id`. Renvoie le nouveau document.
pub fn transformer(conn: &mut Connection, id: i64, vers: TypeDocument) -> Resultat<DocumentDetail> {
    let tx = conn.transaction()?;
    let source = repo::lire(&tx, id)?;
    let action = match (source.type_document, vers) {
        (TypeDocument::Devis, TypeDocument::CommandeClient) => Action::CreerCommande,
        (TypeDocument::CommandeClient, TypeDocument::BonLivraison) => Action::CreerLivraison,
        _ => return erreur("type", tr!("Ce document ne peut pas être repris dans ce type de document.")),
    };
    if !source.actions.contains(&action) {
        return erreur("action", message_refus(&source, action));
    }
    let saisie = match action {
        Action::CreerCommande => {
            accepter_au_passage(&tx, &source)?;
            pour_commande(&source)
        }
        _ => pour_livraison(&source)?,
    };
    let nouveau = repo::inserer(&tx, saisie, Base::Transfert(std::slice::from_ref(&source)))?;
    tx.commit()?;
    repo::lire(conn, nouveau)
}

fn message_refus(source: &DocumentDetail, action: Action) -> String {
    let numero = source.numero.clone().unwrap_or_default();
    match action {
        Action::CreerCommande if source.liens.iter().any(|l| l.sens == "suite" && l.type_document == TypeDocument::CommandeClient) => {
            tr!("Le devis {numero} a déjà une commande.", numero = numero)
        }
        Action::CreerCommande => tr!("Le devis {numero} doit être finalisé (en attente) ou accepté pour devenir une commande.", numero = numero),
        _ if source.etat != Etat::EnCours => tr!("La commande {numero} n'est plus en cours.", numero = numero),
        _ => tr!("Il ne reste rien à livrer sur la commande {numero}.", numero = numero),
    }
}

/// Un devis encore en attente est accepté (aujourd'hui) au moment de devenir une commande ou une facture.
fn accepter_au_passage(tx: &rusqlite::Transaction<'_>, devis: &DocumentDetail) -> Resultat<()> {
    if devis.etat != Etat::EnAttente {
        return Ok(());
    }
    let date = aujourd_hui();
    if devis.date > date {
        return erreur("date", tr!("Ce devis est daté d'un jour à venir : il ne peut pas encore être accepté."));
    }
    tx.execute(
        "UPDATE documents_vente SET etat = 'accepte', date_acceptation = ?1,
                modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
          WHERE id = ?2",
        params![date, devis.id],
    )?;
    audit::tracer(
        tx,
        devis.type_document.as_str(),
        devis.id,
        ActionAudit::Validation,
        Some(&json!({ "action": "accepter", "de": devis.etat, "vers": Etat::Accepte, "numero": devis.numero })),
    )?;
    Ok(())
}

fn pour_commande(devis: &DocumentDetail) -> super::model::SaisieDocument {
    let mut s = copie(devis, Copie::Transfert);
    s.type_document = TypeDocument::CommandeClient;
    s.date = aujourd_hui();
    s
}

fn pour_livraison(commande: &DocumentDetail) -> Resultat<super::model::SaisieDocument> {
    let mut s = copie(commande, Copie::Transfert);
    s.type_document = TypeDocument::BonLivraison;
    s.date = aujourd_hui();
    // Une remise en montant serait fausse sur une livraison partielle ; un pourcentage reste juste.
    if matches!(s.remise_globale, RemiseGlobale::Montant(_)) {
        s.remise_globale = RemiseGlobale::Aucune;
    }
    // Marchandises encore disponibles ; l'éco-contribution suit (sa quantité est déduite).
    let lignes = rattachement::reprendre(&commande.lignes, Titres::SiSuivis, |l| match l.type_ligne {
        TypeLigne::Titre => Some(copie_ligne(l)),
        t if t.a_un_montant() => {
            let pilotee = SaisieLigne { ligne_source_id: Some(l.id), ligne_pilote_id: Some(l.id), ..copie_ligne(l) };
            if l.rattachement == Some(Rattachement::EcoContribution) {
                return Some(pilotee);
            }
            let suivi = commande.suivi.iter().find(|s| s.ligne_id == l.id)?;
            (suivi.livrable && suivi.disponible > 0).then_some(SaisieLigne { quantite: suivi.disponible, ..pilotee })
        }
        _ => None,
    });
    if !lignes.iter().any(|l| l.ligne_pilote_id.is_some() && l.rattachement != Some(Rattachement::EcoContribution)) {
        return erreur("action", tr!("Il ne reste rien à livrer sur la commande {numero}.", numero = commande.numero.clone().unwrap_or_default()));
    }
    s.lignes = lignes;
    Ok(s)
}

// ---------------------------------------------------------------------------
// Factures
// ---------------------------------------------------------------------------

/// Facture (brouillon) d'un devis ou d'une commande : quantités, acompte, situation ou solde.
pub fn facturer(conn: &mut Connection, contrat_id: i64, demande: DemandeFacture) -> Resultat<DocumentDetail> {
    let tx = conn.transaction()?;
    let id = facturer_dans(&tx, contrat_id, &demande)?;
    tx.commit()?;
    repo::lire(conn, id)
}

/// Même chose, dans une transaction (échéancier). Renvoie l'identifiant de la facture.
pub fn facturer_dans(tx: &Transaction<'_>, contrat_id: i64, demande: &DemandeFacture) -> Resultat<i64> {
    let contrat = repo::lire(tx, contrat_id)?;
    let action = match demande.nature {
        NatureFacture::Standard => Action::Facturer,
        NatureFacture::Acompte => Action::FacturerAcompte,
        NatureFacture::Situation => Action::FacturerSituation,
        NatureFacture::Solde => Action::FacturerSolde,
    };
    if !matches!(contrat.type_document, TypeDocument::Devis | TypeDocument::CommandeClient) {
        return erreur("type", tr!("Seuls un devis ou une commande se facturent ainsi."));
    }
    if !contrat.actions.contains(&action) {
        return erreur("action", tr!("Cette facture n'est pas possible sur ce document (déjà facturé, ou commande en cours pour ce devis)."));
    }
    if contrat.type_document == TypeDocument::Devis {
        accepter_au_passage(tx, &contrat)?;
    }
    let e = facturation::du_contrat(tx, contrat_id, None)?;
    let mut s = copie(&contrat, Copie::Transfert);
    s.type_document = TypeDocument::Facture;
    s.date = demande.date.clone().unwrap_or_else(aujourd_hui);
    s.nature = demande.nature;
    s.contrat_id = Some(contrat_id);
    s.date_livraison = None;
    s.date_validite = None;
    if demande.condition_paiement_id.is_some() {
        s.condition_paiement_id = demande.condition_paiement_id;
    }
    let mut lignes: Vec<SaisieLigne> = Vec::new();
    let avancement = demande.nature == NatureFacture::Situation
        || (demande.nature == NatureFacture::Solde && e.mode == ModeFacturation::Avancement);
    match demande.nature {
        NatureFacture::Acompte => {
            s.acompte_pourcent = demande.acompte_pourcent;
            s.acompte_montant_ttc = demande.acompte_montant_ttc;
            if s.acompte_pourcent.is_none() && s.acompte_montant_ttc.is_none() {
                return erreur("acomptePourcent", tr!("Indiquez le pourcentage ou le montant de l'acompte."));
            }
            s.retenue_pourcent = 0;
        }
        _ => {
            if avancement {
                s.situation_numero = Some(e.derniere_situation + 1);
            }
            lignes = rattachement::reprendre(&contrat.lignes, Titres::SiSuivis, |l| match l.type_ligne {
                TypeLigne::Titre => Some(copie_ligne(l)),
                t if t.a_un_montant() => {
                    let c = e.ligne(l.id)?;
                    let pilotee = SaisieLigne { ligne_source_id: Some(l.id), ligne_pilote_id: Some(l.id), ..copie_ligne(l) };
                    if avancement {
                        // Situation : les unités offertes (0 €) ne s'y facturent pas ; l'éco
                        // prend l'avancement de sa ligne.
                        if c.quantite <= 0 || l.rattachement == Some(Rattachement::QuantiteOfferte) {
                            return None;
                        }
                        let precedent = c.avancement_emis.unwrap_or(0);
                        let cible = if demande.nature == NatureFacture::Solde { 10_000 } else { demande.avancement.unwrap_or(precedent).max(precedent) };
                        Some(SaisieLigne { avancement: Some(cible), ..pilotee })
                    } else if c.derivee {
                        Some(pilotee)
                    } else {
                        let disponible = e.disponible(c);
                        (disponible > 0).then_some(SaisieLigne { quantite: disponible, ..pilotee })
                    }
                }
                _ => None,
            });
            if !lignes.iter().any(|l| l.ligne_pilote_id.is_some() && l.rattachement != Some(Rattachement::EcoContribution)) && demande.nature != NatureFacture::Solde {
                return erreur("action", tr!("Il ne reste rien à facturer sur ce document."));
            }
        }
    }
    s.lignes = lignes;
    repo::inserer(tx, s, Base::Transfert(std::slice::from_ref(&contrat)))
}

/// Une facture (brouillon) pour des bons de livraison validés du même client, non facturés.
pub fn facturer_livraisons(conn: &mut Connection, bons: &[i64]) -> Resultat<DocumentDetail> {
    if bons.is_empty() {
        return erreur("bons", tr!("Choisissez au moins un bon de livraison."));
    }
    let tx = conn.transaction()?;
    let mut sources: Vec<DocumentDetail> = Vec::new();
    for id in bons {
        let b = repo::lire(&tx, *id)?;
        if b.type_document != TypeDocument::BonLivraison || b.etat != Etat::Valide {
            return erreur("bons", tr!("{numero} n'est pas un bon de livraison validé.", numero = b.numero.clone().unwrap_or_default()));
        }
        if !b.actions.contains(&Action::Facturer) {
            return erreur("bons", tr!("Le bon de livraison {numero} est déjà facturé.", numero = b.numero.clone().unwrap_or_default()));
        }
        if sources.first().is_some_and(|p| p.client_id != b.client_id) {
            return erreur("bons", tr!("Les bons de livraison d'une facture doivent être du même client."));
        }
        sources.push(b);
    }
    // Commandes d'origine : une commande facturée à l'avancement ne se facture pas aux quantités.
    let mut commandes: Vec<i64> = Vec::new();
    for b in &sources {
        for l in b.liens.iter().filter(|l| l.sens == "source" && l.type_document == TypeDocument::CommandeClient) {
            if !commandes.contains(&l.id) {
                commandes.push(l.id);
            }
        }
    }
    for c in &commandes {
        if facturation::du_contrat(&tx, *c, None)?.mode == ModeFacturation::Avancement {
            return erreur("bons", tr!("Cette commande est facturée à l'avancement (situations) : facturez-la depuis la commande."));
        }
    }
    let premiere = &sources[0];
    let mut s: SaisieDocument = copie(premiere, Copie::Transfert);
    s.type_document = TypeDocument::Facture;
    s.date = aujourd_hui();
    s.date_livraison = sources.iter().map(|b| b.date.clone()).max();
    s.contrat_id = (commandes.len() == 1).then(|| commandes[0]);
    if let Some(c) = s.contrat_id {
        // Conditions de paiement et retenue de garantie : celles de la commande.
        let commande = repo::lire(&tx, c)?;
        s.condition_paiement_id = commande.condition_paiement_id;
        s.retenue_pourcent = commande.retenue_pourcent;
        s.remise_globale = commande.remise_globale;
        s.objet = commande.objet.clone();
        s.reference_client = commande.reference_client.clone();
    } else {
        let client = crate::clients::repo::lire(&tx, premiere.client_id)?;
        s.condition_paiement_id = client.condition_paiement_id;
    }
    s.lignes = rattachement::concatener(
        sources
            .iter()
            .map(|b| {
                rattachement::reprendre(&b.lignes, Titres::Tous, |l| {
                    (l.type_ligne != TypeLigne::SousTotal).then(|| SaisieLigne {
                        ligne_source_id: Some(l.id),
                        ligne_pilote_id: l.ligne_pilote_id,
                        ..copie_ligne(l)
                    })
                })
            })
            .collect(),
    );
    let id = repo::inserer(&tx, s, Base::Transfert(&sources))?;
    tx.commit()?;
    repo::lire(conn, id)
}

// ---------------------------------------------------------------------------
// Avoirs
// ---------------------------------------------------------------------------

/// Avoir (brouillon) d'une facture émise : annulation (toutes les lignes) ou partiel.
pub fn crediter(conn: &mut Connection, facture_id: i64, nature: NatureAvoir) -> Resultat<DocumentDetail> {
    let tx = conn.transaction()?;
    let f = repo::lire(&tx, facture_id)?;
    if f.type_document != TypeDocument::Facture || !f.actions.contains(&Action::CreerAvoir) {
        return erreur("action", tr!("Un avoir se crée depuis une facture émise et non annulée."));
    }
    let credite = facturation::credite_par_ligne(&tx, facture_id, None)?;
    let mut s = copie(&f, Copie::Transfert);
    s.type_document = TypeDocument::Avoir;
    s.date = aujourd_hui();
    s.nature = NatureFacture::Standard;
    s.nature_avoir = Some(nature);
    s.facture_origine_id = Some(facture_id);
    s.contrat_id = f.contrat_id;
    s.date_livraison = f.date_livraison.clone();
    s.acompte_pourcent = None;
    s.retenue_pourcent = f.retenue_pourcent;
    s.categorie_operation = f.categorie_operation.clone();
    match nature {
        NatureAvoir::Annulation => {
            if !credite.is_empty() {
                return erreur("action", tr!("Cette facture a déjà un avoir partiel : complétez-le par un autre avoir partiel."));
            }
            s.remise_globale = if f.totaux.remise_ht > 0 { RemiseGlobale::Montant(f.totaux.remise_ht) } else { RemiseGlobale::Aucune };
            s.lignes = rattachement::reprendre(&f.lignes, Titres::Tous, |l| {
                Some(SaisieLigne {
                    ligne_source_id: Some(l.id),
                    montant: l.montant,
                    tva: l.tva,
                    document_deduit_id: l.document_deduit_id,
                    taux_tva_fige: true,
                    ..copie_ligne(l)
                })
            });
        }
        NatureAvoir::Partiel => {
            if f.nature == NatureFacture::Acompte {
                return erreur("action", tr!("Une facture d'acompte s'annule entièrement (puis un nouvel acompte s'émet si besoin)."));
            }
            s.remise_globale = match f.remise_globale {
                RemiseGlobale::Pourcentage(p) => RemiseGlobale::Pourcentage(p),
                _ => RemiseGlobale::Aucune,
            };
            s.lignes = rattachement::reprendre(&f.lignes, Titres::Tous, |l| {
                if matches!(l.type_ligne, TypeLigne::Deduction | TypeLigne::SousTotal) {
                    return None;
                }
                let mut ligne = SaisieLigne { ligne_source_id: Some(l.id), taux_tva_fige: true, ..copie_ligne(l) };
                if !l.type_ligne.a_un_montant() {
                    return Some(ligne);
                }
                let deja = credite.get(&l.id).copied().unwrap_or_default();
                let total = l.total_ht.unwrap_or(0);
                if total == 0 && l.quantite > 0 {
                    // Ligne à 0 € (unités offertes) : ce qui reste, en quantité.
                    ligne.quantite = l.quantite - deja.quantite;
                    return (ligne.quantite > 0).then_some(ligne);
                }
                if total - deja.ht <= 0 {
                    return None;
                }
                if l.montant.is_some() || deja.ht > 0 {
                    // Ligne à montant imposé (situation) ou déjà en partie créditée : proposée
                    // comme 1 × ce qui reste à créditer, sous le plafond dès la création.
                    ligne.quantite = 1000;
                    ligne.prix_unitaire = (total - deja.ht) * 100;
                    ligne.remise = 0;
                }
                // L'éco-contribution est recalculée par facturation::completer_avoir.
                Some(ligne)
            });
            if !s.lignes.iter().any(|l| l.type_ligne.a_un_montant()) {
                return erreur("action", tr!("Tout est déjà crédité sur cette facture."));
            }
        }
    }
    let id = repo::inserer(&tx, s, Base::Transfert(std::slice::from_ref(&f)))?;
    tx.commit()?;
    repo::lire(conn, id)
}

