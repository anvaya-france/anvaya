//! Lecture et écriture des documents d'achat (étapes 7A, 7B) : en-tête avec le fournisseur figé,
//! lignes, totaux (`commun::calcul`, comme les ventes), récapitulatif de TVA déductible ; suivi
//! des réceptions des commandes.

use std::collections::HashSet;

use rusqlite::{named_params, params, Connection, OptionalExtension, Transaction};
use serde_json::json;

use super::etats::{self, ContexteAchat};
use super::model::{
    DocumentAchat, DocumentAchatResume, EtatReception, FichierAchat, LienAchat, LigneAchat, LigneAchatPreparee, OrigineVente, SaisieAchat,
    SaisieLigneAchat, TvaAchat,
};
use super::{suivi, ActionAchat, EtatAchat, LieuLivraison, TypeAchat};
use crate::commun::audit::{self, ActionAudit};
use crate::commun::calcul::{self, LigneCalcul, OptionsCalcul, ResultatCalcul, TypeLigne};
use crate::commun::liens::{self, RefDocument};
use crate::commun::numerotation;
use crate::commun::saisie::texte;
use crate::commun::textes;
use crate::i18n::Langue;
use crate::tr;
use crate::error::{AppError, Resultat};
use crate::tiers::contacts::Contact;
use crate::ventes::validation::date_valide;

fn erreur<T>(champ: &str, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

const COLONNES: &str = "d.id, d.type, d.numero, d.date, d.etat, d.fournisseur_id, d.fournisseur_code, d.fournisseur_nom,
    d.fournisseur_siret, d.fournisseur_tva, d.fournisseur_adresse, d.notre_numero_client, d.contact_id, d.contact, d.objet,
    d.reference_fournisseur, d.date_livraison, d.lieu_livraison, d.adresse_livraison, d.categorie_comptable_id,
    d.condition_paiement_id, d.condition_paiement, d.document_vente_id, d.motif, d.introduction, d.notes, d.notes_internes,
    d.total_ht, d.total_tva, d.total_ttc, d.envoye_le, d.cree_le, d.modifie_le, d.numero_fournisseur, d.date_reception,
    d.date_echeance, d.enregistre_le, d.langue, d.fournisseur_identifiant";

/// Le fournisseur tel qu'il est copié sur le document.
struct Instantane {
    code: String,
    nom: String,
    siret: Option<String>,
    identifiant: Option<String>,
    tva: Option<String>,
    adresse: Option<String>,
    pays: Option<String>,
    notre_numero_client: Option<String>,
    categorie_comptable_id: Option<i64>,
    condition_paiement_id: Option<i64>,
    condition_paiement: Option<String>,
    contact_id: Option<i64>,
    contact: Option<String>,
    archive: bool,
    langue: Langue,
}

fn nom_contact(c: &Contact) -> String {
    [c.civilite.map(|x| x.as_str()), c.prenom.as_deref(), c.nom.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(" ")
}

/// Le fournisseur et le contact choisi (à défaut, son contact principal).
fn instantane(conn: &Connection, fournisseur_id: i64, contact_id: Option<i64>) -> Resultat<Instantane> {
    let f = crate::fournisseurs::repo::lire(conn, fournisseur_id).map_err(|_| AppError::validation("fournisseurId", tr!("Fournisseur introuvable.")))?;
    let contact = match contact_id {
        Some(id) => Some(f.contacts.iter().find(|c| c.id == Some(id)).ok_or_else(|| AppError::validation("contactId", tr!("Ce contact n'est pas un contact du fournisseur.")))?),
        None => f.contacts.iter().find(|c| c.principal),
    };
    // Sans conditions propres au fournisseur : celles des fournisseurs (Préférences › Règlements).
    let condition_paiement_id = match f.condition_paiement_id {
        Some(id) => Some(id),
        None => conn.query_row("SELECT condition_fournisseurs FROM parametres_documents WHERE id = 1", [], |r| r.get(0)).optional()?.flatten(),
    };
    let condition_paiement: Option<String> = match condition_paiement_id {
        Some(id) => conn.query_row("SELECT libelle FROM conditions_paiement WHERE id = ?1", [id], |r| r.get(0)).optional()?,
        None => None,
    };
    Ok(Instantane {
        code: f.code,
        nom: f.raison_sociale,
        siret: f.siret,
        identifiant: f.identifiant_entreprise,
        tva: f.tva_intracom,
        adresse: f.adresse.as_ref().map(|a| crate::tiers::adresses::en_texte(a, f.langue)),
        pays: Some(f.pays),
        notre_numero_client: f.notre_numero_client,
        categorie_comptable_id: f.categorie_comptable_id,
        condition_paiement_id,
        condition_paiement,
        contact_id: contact.and_then(|c| c.id),
        contact: contact.map(nom_contact).filter(|n| !n.is_empty()),
        archive: f.archive,
        langue: f.langue,
    })
}

/// Libellé de la condition de paiement copié sur le document, dans sa langue.
fn condition_dans(conn: &Connection, f: &Instantane, langue: Langue) -> Option<String> {
    match (f.condition_paiement_id, f.condition_paiement.as_deref()) {
        (Some(id), Some(libelle)) => Some(textes::traduit(conn, "conditions_paiement", id, "libelle", langue, libelle)),
        (_, libelle) => libelle.map(str::to_string),
    }
}

/// Adresse de l'entreprise, pour une livraison à l'atelier.
pub(crate) fn adresse_entreprise(conn: &Connection) -> Resultat<String> {
    let s = crate::parametres::societe::lire(conn)?;
    let ville = [s.code_postal.clone(), s.ville.clone()].into_iter().flatten().collect::<Vec<_>>().join(" ");
    let pays = s.pays.clone().filter(|p| !crate::commun::saisie::est_france(Some(p.as_str())));
    Ok([Some(s.nom_commercial.clone().unwrap_or(s.raison_sociale.clone())), s.adresse_ligne1.clone(), s.adresse_ligne2.clone(), Some(ville), pays]
        .into_iter()
        .flatten()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n"))
}

/// Lignes contrôlées et leur taux de TVA, avec les totaux.
struct Prepare {
    lignes: Vec<(SaisieLigneAchat, i64)>,
    calcul: ResultatCalcul,
}

fn preparer(conn: &Connection, lignes: Vec<SaisieLigneAchat>) -> Resultat<Prepare> {
    let mut controlees = Vec::with_capacity(lignes.len());
    for (i, mut l) in lignes.into_iter().enumerate() {
        let n = i + 1;
        l.designation = l.designation.trim().to_string();
        l.code = texte(l.code);
        l.description = texte(l.description);
        l.unite = texte(l.unite);
        l.compte_achat = texte(l.compte_achat);
        let taux = match l.type_ligne {
            TypeLigne::Article | TypeLigne::Libre => {
                if l.type_ligne == TypeLigne::Article {
                    let Some(article) = l.article_id else { return erreur("lignes", tr!("Ligne {numero} : article manquant.", numero = n)) };
                    let existe: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM articles WHERE id = ?1)", [article], |r| r.get(0))?;
                    if !existe {
                        return erreur("lignes", tr!("Ligne {numero} : article introuvable.", numero = n));
                    }
                } else {
                    l.article_id = None;
                }
                if l.designation.is_empty() {
                    return erreur("lignes", tr!("Ligne {numero} : la désignation est obligatoire.", numero = n));
                }
                if l.montant.is_none() && l.quantite <= 0 {
                    return erreur("lignes", tr!("Ligne {numero} : la quantité doit être positive.", numero = n));
                }
                if l.prix_unitaire < 0 {
                    return erreur("lignes", tr!("Ligne {numero} : le prix ne peut pas être négatif.", numero = n));
                }
                if !(0..=calcul::CENT_POUR_CENT).contains(&l.remise) {
                    return erreur("lignes", tr!("Ligne {numero} : remise entre 0 et 100 %.", numero = n));
                }
                let Some(id) = l.taux_tva_id else { return erreur("lignes", tr!("Ligne {numero} : choisissez le taux de TVA.", numero = n)) };
                let taux: Option<i64> = conn.query_row("SELECT taux FROM taux_tva WHERE id = ?1", [id], |r| r.get(0)).optional()?;
                taux.ok_or_else(|| AppError::validation("lignes", tr!("Ligne {numero} : taux de TVA inconnu.", numero = n)))?
            }
            TypeLigne::Titre | TypeLigne::Texte => {
                if l.designation.is_empty() {
                    return erreur("lignes", tr!("Ligne {numero} : texte vide.", numero = n));
                }
                0
            }
            TypeLigne::SousTotal => 0,
            TypeLigne::Deduction => return erreur("lignes", tr!("Ligne {numero} : type de ligne impossible sur un achat.", numero = n)),
        };
        if !l.type_ligne.a_un_montant() {
            l.article_id = None;
            l.quantite = 0;
            l.prix_unitaire = 0;
            l.remise = 0;
            l.taux_tva_id = None;
            l.montant = None;
        }
        controlees.push((l, taux));
    }
    let a_calculer: Vec<LigneCalcul> = controlees
        .iter()
        .map(|(l, taux)| LigneCalcul {
            type_ligne: l.type_ligne,
            quantite: l.quantite,
            prix_unitaire: l.prix_unitaire,
            remise: l.remise,
            taux_tva: *taux,
            cle_tva: l.taux_tva_id,
            montant: l.montant,
            ..LigneCalcul::default()
        })
        .collect();
    let calcul = calcul::calculer(&a_calculer, &OptionsCalcul::default())?;
    Ok(Prepare { lignes: controlees, calcul })
}

/// Écrit les lignes (mises à jour sur place : leurs identifiants ne changent pas), le
/// récapitulatif de TVA et les totaux.
fn ecrire_lignes(tx: &Transaction<'_>, document_id: i64, p: &Prepare) -> Resultat<()> {
    let existantes: HashSet<i64> = {
        let mut stmt = tx.prepare("SELECT id FROM documents_achat_lignes WHERE document_id = ?1")?;
        stmt.query_map([document_id], |r| r.get::<_, i64>(0))?.collect::<rusqlite::Result<HashSet<_>>>()?
    };
    let gardees: HashSet<i64> = p.lignes.iter().filter_map(|(l, _)| l.id).collect();
    if let Some(inconnue) = gardees.iter().find(|id| !existantes.contains(id)) {
        return erreur("lignes", tr!("Ligne {ligne} inconnue sur ce document.", ligne = inconnue));
    }
    for id in existantes.difference(&gardees) {
        let reprise: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM documents_achat_lignes WHERE ligne_source_id = ?1 OR ligne_pilote_id = ?1)",
            [id],
            |r| r.get(0),
        )?;
        if reprise {
            return erreur("lignes", tr!("Une ligne reprise sur un autre document ne peut pas être supprimée."));
        }
        tx.execute("DELETE FROM documents_achat_lignes WHERE id = ?1", [id])?;
    }
    for (ordre, (l, taux)) in p.lignes.iter().enumerate() {
        let total = p.calcul.totaux_lignes.get(ordre).copied().flatten();
        let valeurs = named_params! {
            ":document": document_id, ":ordre": ordre as i64, ":type": l.type_ligne.code(), ":article": l.article_id,
            ":code": l.code, ":designation": l.designation, ":description": l.description, ":unite": l.unite,
            ":nature": l.nature, ":quantite": l.quantite, ":prix": l.prix_unitaire, ":remise": l.remise,
            ":taux_id": l.taux_tva_id, ":taux": taux, ":montant": l.montant, ":total": total, ":compte": l.compte_achat,
            ":source": l.ligne_source_id, ":pilote": l.ligne_pilote_id, ":vente": l.ligne_vente_id,
        };
        match l.id {
            Some(id) => {
                let mut avec_id: Vec<(&str, &dyn rusqlite::ToSql)> = valeurs.to_vec();
                avec_id.push((":id", &id));
                // Les liens (source, pilote, ligne de vente) restent ceux de la ligne enregistrée.
                tx.execute(
                    "UPDATE documents_achat_lignes SET ordre = :ordre, type = :type, article_id = :article, code = :code,
                            designation = :designation, description = :description, unite = :unite, nature = :nature,
                            quantite = :quantite, prix_unitaire = :prix, remise = :remise, taux_tva_id = :taux_id,
                            taux_tva = :taux, montant = :montant, total_ht = :total, compte_achat = :compte,
                            ligne_source_id = coalesce(:source, ligne_source_id), ligne_pilote_id = coalesce(:pilote, ligne_pilote_id),
                            ligne_vente_id = coalesce(:vente, ligne_vente_id)
                      WHERE id = :id AND document_id = :document",
                    avec_id.as_slice(),
                )?;
            }
            None => {
                tx.execute(
                    "INSERT INTO documents_achat_lignes (document_id, ordre, type, article_id, code, designation, description, unite,
                            nature, quantite, prix_unitaire, remise, taux_tva_id, taux_tva, montant, total_ht, compte_achat,
                            ligne_source_id, ligne_pilote_id, ligne_vente_id)
                     VALUES (:document, :ordre, :type, :article, :code, :designation, :description, :unite, :nature, :quantite,
                            :prix, :remise, :taux_id, :taux, :montant, :total, :compte, :source, :pilote, :vente)",
                    valeurs,
                )?;
            }
        }
    }
    tx.execute("DELETE FROM documents_achat_tva WHERE document_id = ?1", [document_id])?;
    for (ordre, t) in p.calcul.taux.iter().enumerate() {
        tx.execute(
            "INSERT INTO documents_achat_tva (document_id, ordre, taux_tva_id, taux_tva, base_ht, tva) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![document_id, ordre as i64, t.cle_tva, t.taux_tva, t.net_ht, t.tva],
        )?;
    }
    tx.execute(
        "UPDATE documents_achat SET total_ht = ?2, total_tva = ?3, total_ttc = ?4, modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
          WHERE id = ?1",
        params![document_id, p.calcul.total_ht, p.calcul.total_tva, p.calcul.total_ttc],
    )?;
    Ok(())
}

/// En-tête contrôlé : adresse de livraison (l'entreprise, sinon celle saisie) ; pour une facture
/// ou un avoir, son numéro chez le fournisseur et ses dates (échéance calculée si vide).
struct EnTete {
    date: String,
    date_livraison: Option<String>,
    adresse_livraison: String,
    numero_fournisseur: Option<String>,
    date_reception: Option<String>,
    date_echeance: Option<String>,
}

fn controler_en_tete(conn: &Connection, s: &SaisieAchat, condition_paiement_id: Option<i64>) -> Resultat<EnTete> {
    if !date_valide(&s.date) {
        return erreur("date", tr!("Date invalide."));
    }
    let facture = matches!(s.type_document, TypeAchat::FactureFournisseur | TypeAchat::AvoirFournisseur);
    let (numero_fournisseur, date_reception, date_echeance) = if facture {
        let reception = texte(s.date_reception.clone());
        if reception.as_deref().is_some_and(|d| !date_valide(d)) {
            return erreur("dateReception", tr!("Date de réception invalide."));
        }
        let echeance = match texte(s.date_echeance.clone()) {
            Some(d) if !date_valide(&d) => return erreur("dateEcheance", tr!("Date d'échéance invalide.")),
            Some(d) if d < s.date => return erreur("dateEcheance", tr!("L'échéance ne peut pas précéder la date de la facture.")),
            Some(d) => Some(d),
            None => crate::ventes::emission::echeance(conn, condition_paiement_id, &s.date)?,
        };
        (texte(s.numero_fournisseur.clone()), reception, echeance)
    } else {
        (None, None, None)
    };
    let date_livraison = texte(s.date_livraison.clone());
    if let Some(d) = &date_livraison {
        if !date_valide(d) {
            return erreur("dateLivraison", tr!("Date de livraison invalide."));
        }
        if d.as_str() < s.date.as_str() {
            return erreur("dateLivraison", tr!("La livraison ne peut pas précéder la date du document."));
        }
    }
    let adresse_livraison = match s.lieu_livraison {
        LieuLivraison::Entreprise => adresse_entreprise(conn)?,
        LieuLivraison::Chantier | LieuLivraison::Autre => match texte(s.adresse_livraison.clone()) {
            Some(a) => a,
            None => return erreur("adresseLivraison", tr!("Indiquez l'adresse de livraison.")),
        },
    };
    Ok(EnTete { date: s.date.clone(), date_livraison, adresse_livraison, numero_fournisseur, date_reception, date_echeance })
}

/// Doublon (règle DGFiP G1.42) : même fournisseur (ou même SIREN), même numéro, même année.
pub(crate) fn verifier_doublon(conn: &Connection, type_document: TypeAchat, fournisseur_id: i64, numero: &str, date: &str, sauf: Option<i64>) -> Resultat<()> {
    let siren: Option<String> = conn
        .query_row("SELECT substr(replace(siret, ' ', ''), 1, 9) FROM fournisseurs WHERE id = ?1 AND siret IS NOT NULL", [fournisseur_id], |r| r.get(0))
        .optional()?;
    let existant: Option<(Option<String>, String)> = conn
        .query_row(
            "SELECT numero, date FROM documents_achat
              WHERE type = ?1 AND upper(trim(numero_fournisseur)) = upper(trim(?2)) AND substr(date, 1, 4) = substr(?3, 1, 4)
                AND id IS NOT ?4
                AND (fournisseur_id = ?5 OR (?6 IS NOT NULL AND substr(replace(fournisseur_siret, ' ', ''), 1, 9) = ?6))
              LIMIT 1",
            params![type_document, numero, date, sauf, fournisseur_id, siren],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    match existant {
        Some((notre, date)) => {
            let date = crate::commun::format::date(crate::i18n::langue_interface(), &date);
            let avoir = type_document == TypeAchat::AvoirFournisseur;
            let message = match notre {
                Some(numero) if avoir => tr!("Déjà saisie : l'avoir {numero} du {date} porte ce numéro du fournisseur.", numero = numero, date = date),
                Some(numero) => tr!("Déjà saisie : la facture {numero} du {date} porte ce numéro du fournisseur.", numero = numero, date = date),
                None if avoir => tr!("Déjà saisie : l'avoir en brouillon du {date} porte ce numéro du fournisseur.", date = date),
                None => tr!("Déjà saisie : la facture en brouillon du {date} porte ce numéro du fournisseur.", date = date),
            };
            erreur("numeroFournisseur", message)
        }
        None => Ok(()),
    }
}

/// Insère un nouveau document (et ses lignes) ; `source` : le document d'achat dont il est issu.
pub(crate) fn inserer(tx: &Transaction<'_>, s: SaisieAchat, source: Option<RefDocument>) -> Resultat<i64> {
    let Some(fournisseur_id) = s.fournisseur_id else { return erreur("fournisseurId", tr!("Choisissez le fournisseur.")) };
    let f = instantane(tx, fournisseur_id, s.contact_id)?;
    if f.archive {
        return erreur("fournisseurId", tr!("Ce fournisseur est archivé."));
    }
    let e = controler_en_tete(tx, &s, f.condition_paiement_id)?;
    if let Some(n) = &e.numero_fournisseur {
        verifier_doublon(tx, s.type_document, fournisseur_id, n, &e.date, None)?;
    }
    // Un nouveau document parle au fournisseur dans sa langue, sauf langue choisie.
    let langue = s.langue.unwrap_or(f.langue);
    langue.verifier_pour_documents("langue")?;
    let condition = condition_dans(tx, &f, langue);
    let p = preparer(tx, s.lignes.clone())?;
    let numero = if s.type_document.numerote_a_la_creation() { Some(numerotation::prochain_numero(tx, s.type_document.as_str(), &e.date)?) } else { None };
    tx.execute(
        "INSERT INTO documents_achat (type, numero, date, etat, fournisseur_id, fournisseur_code, fournisseur_nom, fournisseur_siret,
                fournisseur_tva, fournisseur_adresse, fournisseur_pays, notre_numero_client, contact_id, contact, objet,
                reference_fournisseur, date_livraison, lieu_livraison, adresse_livraison, categorie_comptable_id,
                condition_paiement_id, condition_paiement, document_vente_id, introduction, notes, notes_internes,
                numero_fournisseur, date_reception, date_echeance, langue, fournisseur_identifiant)
         VALUES (:type, :numero, :date, 'brouillon', :fournisseur, :code, :nom, :siret, :tva, :adresse, :pays, :client, :contact_id,
                :contact, :objet, :reference, :livraison, :lieu, :adresse_livraison, :categorie, :condition_id, :condition, :vente,
                :introduction, :notes, :internes, :numero_fournisseur, :date_reception, :date_echeance, :langue, :identifiant)",
        named_params! {
            ":type": s.type_document, ":numero": numero, ":date": e.date, ":fournisseur": fournisseur_id, ":code": f.code,
            ":nom": f.nom, ":siret": f.siret, ":identifiant": f.identifiant, ":tva": f.tva, ":adresse": f.adresse, ":pays": f.pays, ":client": f.notre_numero_client,
            ":contact_id": f.contact_id, ":contact": f.contact, ":objet": texte(s.objet), ":reference": texte(s.reference_fournisseur),
            ":livraison": e.date_livraison, ":lieu": s.lieu_livraison, ":adresse_livraison": e.adresse_livraison,
            ":categorie": f.categorie_comptable_id, ":condition_id": f.condition_paiement_id, ":condition": condition,
            ":vente": s.document_vente_id, ":introduction": texte(s.introduction), ":notes": texte(s.notes),
            ":internes": texte(s.notes_internes), ":numero_fournisseur": e.numero_fournisseur,
            ":date_reception": e.date_reception, ":date_echeance": e.date_echeance, ":langue": langue,
        },
    )?;
    let id = tx.last_insert_rowid();
    ecrire_lignes(tx, id, &p)?;
    if let Some(src) = source {
        liens::lier(tx, &src, &RefDocument::new(s.type_document.as_str(), id))?;
    }
    audit::tracer(tx, s.type_document.as_str(), id, ActionAudit::Creation, Some(&json!({ "numero": numero, "fournisseur": f.code })))?;
    Ok(id)
}

pub fn creer(conn: &mut Connection, s: SaisieAchat) -> Resultat<DocumentAchat> {
    let tx = conn.transaction()?;
    let id = inserer(&tx, s, None)?;
    tx.commit()?;
    lire(conn, id)
}

pub fn modifier(conn: &mut Connection, id: i64, s: SaisieAchat) -> Resultat<DocumentAchat> {
    let avant = lire(conn, id)?;
    if !avant.actions.contains(&ActionAchat::Modifier) {
        return erreur("etat", plus_modifiable(avant.type_document));
    }
    let Some(fournisseur_id) = s.fournisseur_id else { return erreur("fournisseurId", tr!("Choisissez le fournisseur.")) };
    if avant.type_document == TypeAchat::BonReception {
        verifier_reception(&avant, fournisseur_id, &s.lignes)?;
    }
    // Facture des réceptions d'une commande, avoir d'une facture : le fournisseur ne change pas.
    if matches!(avant.type_document, TypeAchat::FactureFournisseur | TypeAchat::AvoirFournisseur)
        && avant.lignes.iter().any(|l| l.ligne_source_id.is_some())
        && fournisseur_id != avant.fournisseur_id
    {
        return erreur("fournisseurId", tr!("Ce document reprend les lignes d'un autre : son fournisseur ne change pas."));
    }
    let tx = conn.transaction()?;
    let f = instantane(&tx, fournisseur_id, s.contact_id)?;
    if f.archive && fournisseur_id != avant.fournisseur_id {
        return erreur("fournisseurId", tr!("Ce fournisseur est archivé."));
    }
    let s = SaisieAchat { type_document: avant.type_document, ..s };
    let e = controler_en_tete(&tx, &s, f.condition_paiement_id)?;
    if let Some(n) = &e.numero_fournisseur {
        verifier_doublon(&tx, s.type_document, fournisseur_id, n, &e.date, Some(id))?;
    }
    let langue = s.langue.unwrap_or(avant.langue);
    langue.verifier_pour_documents("langue")?;
    let condition = condition_dans(&tx, &f, langue);
    let p = preparer(&tx, s.lignes.clone())?;
    tx.execute(
        "UPDATE documents_achat SET date = :date, fournisseur_id = :fournisseur, fournisseur_code = :code, fournisseur_nom = :nom,
                fournisseur_siret = :siret, fournisseur_identifiant = :identifiant, fournisseur_tva = :tva,
                fournisseur_adresse = :adresse, fournisseur_pays = :pays,
                notre_numero_client = :client, contact_id = :contact_id, contact = :contact, objet = :objet,
                reference_fournisseur = :reference, date_livraison = :livraison, lieu_livraison = :lieu,
                adresse_livraison = :adresse_livraison, categorie_comptable_id = :categorie, condition_paiement_id = :condition_id,
                condition_paiement = :condition, introduction = :introduction, notes = :notes, notes_internes = :internes,
                numero_fournisseur = :numero_fournisseur, date_reception = :date_reception, date_echeance = :date_echeance,
                langue = :langue
          WHERE id = :id",
        named_params! {
            ":id": id, ":date": e.date, ":fournisseur": fournisseur_id, ":code": f.code, ":nom": f.nom, ":siret": f.siret, ":identifiant": f.identifiant,
            ":tva": f.tva, ":adresse": f.adresse, ":pays": f.pays, ":client": f.notre_numero_client, ":contact_id": f.contact_id,
            ":contact": f.contact, ":objet": texte(s.objet), ":reference": texte(s.reference_fournisseur),
            ":livraison": e.date_livraison, ":lieu": s.lieu_livraison, ":adresse_livraison": e.adresse_livraison,
            ":categorie": f.categorie_comptable_id, ":condition_id": f.condition_paiement_id, ":condition": condition,
            ":introduction": texte(s.introduction), ":notes": texte(s.notes), ":internes": texte(s.notes_internes),
            ":numero_fournisseur": e.numero_fournisseur, ":date_reception": e.date_reception, ":date_echeance": e.date_echeance,
            ":langue": langue,
        },
    )?;
    ecrire_lignes(&tx, id, &p)?;
    audit::tracer(&tx, avant.type_document.as_str(), id, ActionAudit::Modification, Some(&json!({ "numero": avant.numero })))?;
    tx.commit()?;
    lire(conn, id)
}

/// Modification d'une réception : celle issue d'une commande garde le fournisseur de la
/// commande ; une ligne reçue de la commande garde son article, et sa quantité est positive
/// (retirer la ligne pour ne pas la recevoir). Recevoir plus que commandé se confirme à la
/// validation (`transferts::valider_reception`).
fn verifier_reception(avant: &DocumentAchat, fournisseur_id: i64, lignes: &[SaisieLigneAchat]) -> Resultat<()> {
    let pilotees: Vec<&LigneAchat> = avant.lignes.iter().filter(|l| l.ligne_pilote_id.is_some()).collect();
    if !pilotees.is_empty() && fournisseur_id != avant.fournisseur_id {
        return erreur("fournisseurId", tr!("Cette réception vient d'une commande : son fournisseur ne change pas."));
    }
    for (i, l) in lignes.iter().enumerate() {
        let Some(ancienne) = l.id.and_then(|id| pilotees.iter().find(|x| x.id == id)) else { continue };
        if l.type_ligne != ancienne.type_ligne || l.article_id != ancienne.article_id {
            return erreur("lignes", tr!("Ligne {numero} : reçue de la commande, son article ne peut pas changer.", numero = i + 1));
        }
        if l.quantite <= 0 {
            return erreur("lignes", tr!("Ligne {numero} : quantité reçue positive (retirez la ligne si rien n'est arrivé).", numero = i + 1));
        }
    }
    Ok(())
}

/// « Cette commande n'est plus modifiable. » : une phrase entière par type.
fn plus_modifiable(t: TypeAchat) -> String {
    match t {
        TypeAchat::DemandePrix => tr!("Cette demande de prix n'est plus modifiable."),
        TypeAchat::CommandeFournisseur => tr!("Cette commande n'est plus modifiable."),
        TypeAchat::BonReception => tr!("Ce bon de réception n'est plus modifiable."),
        TypeAchat::FactureFournisseur => tr!("Cette facture n'est plus modifiable."),
        TypeAchat::AvoirFournisseur => tr!("Cet avoir n'est plus modifiable."),
    }
}

fn lire_ligne(r: &rusqlite::Row<'_>) -> rusqlite::Result<LigneAchat> {
    let type_ligne: String = r.get(1)?;
    Ok(LigneAchat {
        id: r.get(0)?,
        type_ligne: TypeLigne::depuis_code(&type_ligne).unwrap_or_default(),
        article_id: r.get(2)?,
        code: r.get(3)?,
        designation: r.get(4)?,
        description: r.get(5)?,
        unite: r.get(6)?,
        nature: r.get(7)?,
        quantite: r.get(8)?,
        prix_unitaire: r.get(9)?,
        remise: r.get(10)?,
        taux_tva_id: r.get(11)?,
        taux_tva: r.get(12)?,
        montant: r.get(13)?,
        total_ht: r.get(14)?,
        compte_achat: r.get(15)?,
        ligne_source_id: r.get(16)?,
        ligne_pilote_id: r.get(17)?,
        ligne_vente_id: r.get(18)?,
    })
}

/// L'écriture comptable de cette facture ou de cet avoir est validée (phase 10) : il ne se
/// rouvre plus ; on le corrige par un avoir.
fn ecriture_validee(conn: &Connection, id: i64) -> Resultat<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM ecritures WHERE source = 'achat:' || ?1 AND validee_le IS NOT NULL)",
        [id],
        |r| r.get(0),
    )?)
}

pub fn lire(conn: &Connection, id: i64) -> Resultat<DocumentAchat> {
    let mut d = conn
        .query_row(&format!("SELECT {COLONNES} FROM documents_achat d WHERE d.id = ?1"), [id], |r| {
            Ok(DocumentAchat {
                id: r.get(0)?,
                type_document: r.get(1)?,
                numero: r.get(2)?,
                date: r.get(3)?,
                etat: r.get(4)?,
                fournisseur_id: r.get(5)?,
                fournisseur_code: r.get(6)?,
                fournisseur_nom: r.get(7)?,
                fournisseur_siret: r.get(8)?,
                fournisseur_tva: r.get(9)?,
                fournisseur_adresse: r.get(10)?,
                notre_numero_client: r.get(11)?,
                contact_id: r.get(12)?,
                contact: r.get(13)?,
                objet: r.get(14)?,
                reference_fournisseur: r.get(15)?,
                date_livraison: r.get(16)?,
                lieu_livraison: r.get(17)?,
                adresse_livraison: r.get(18)?,
                categorie_comptable_id: r.get(19)?,
                condition_paiement_id: r.get(20)?,
                condition_paiement: r.get(21)?,
                document_vente_id: r.get(22)?,
                origine_vente: None,
                motif: r.get(23)?,
                introduction: r.get(24)?,
                notes: r.get(25)?,
                notes_internes: r.get(26)?,
                langue: r.get(37)?,
                fournisseur_identifiant: r.get(38)?,
                total_ht: r.get(27)?,
                total_tva: r.get(28)?,
                total_ttc: r.get(29)?,
                tva: Vec::new(),
                lignes: Vec::new(),
                suivi: Vec::new(),
                reception: None,
                liens: Vec::new(),
                fichiers: Vec::new(),
                actions: Vec::new(),
                envoye_le: r.get(30)?,
                cree_le: r.get(31)?,
                modifie_le: r.get(32)?,
                numero_fournisseur: r.get(33)?,
                date_reception: r.get(34)?,
                date_echeance: r.get(35)?,
                enregistre_le: r.get(36)?,
                controles: Vec::new(),
                ecarts_prix: Vec::new(),
                reglement: None,
            })
        })
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Document d'achat introuvable.")))?;

    let mut stmt = conn.prepare(
        "SELECT id, type, article_id, code, designation, description, unite, nature, quantite, prix_unitaire, remise, taux_tva_id,
                taux_tva, montant, total_ht, compte_achat, ligne_source_id, ligne_pilote_id, ligne_vente_id
           FROM documents_achat_lignes WHERE document_id = ?1 ORDER BY ordre, id",
    )?;
    d.lignes = stmt.query_map([id], lire_ligne)?.collect::<rusqlite::Result<Vec<_>>>()?;
    let mut stmt = conn.prepare("SELECT taux_tva_id, taux_tva, base_ht, tva FROM documents_achat_tva WHERE document_id = ?1 ORDER BY ordre")?;
    d.tva = stmt
        .query_map([id], |r| Ok(TvaAchat { taux_tva_id: r.get(0)?, taux_tva: r.get(1)?, base_ht: r.get(2)?, tva: r.get(3)? }))?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    // Liens entre documents d'achat (les liens vers les ventes passent par document_vente_id).
    let moi = RefDocument::new(d.type_document.as_str(), id);
    let mut liens_achat = Vec::new();
    for (sens, refs) in [("source", liens::sources(conn, &moi)?), ("suite", liens::cibles(conn, &moi)?)] {
        for r in refs {
            if TypeAchat::parse(&r.type_doc).is_none() {
                continue;
            }
            let lien = conn
                .query_row("SELECT type, numero, date, etat, total_ht FROM documents_achat WHERE id = ?1", [r.id], |x| {
                    Ok(LienAchat { sens: sens.into(), type_document: x.get(0)?, id: r.id, numero: x.get(1)?, date: x.get(2)?, etat: x.get(3)?, total_ht: x.get(4)? })
                })
                .optional()?;
            liens_achat.extend(lien);
        }
    }
    d.liens = liens_achat;
    if let Some(vente) = d.document_vente_id {
        d.origine_vente = conn
            .query_row("SELECT id, type, numero, client_nom FROM documents_vente WHERE id = ?1", [vente], |r| {
                Ok(OrigineVente { id: r.get(0)?, type_document: r.get(1)?, numero: r.get(2)?, client_nom: r.get(3)? })
            })
            .optional()?;
    }
    let mut stmt = conn.prepare(
        "SELECT id, version, origine, nom_fichier, mime, taille, cree_le FROM documents_achat_fichiers WHERE document_id = ?1 ORDER BY version DESC",
    )?;
    d.fichiers = stmt
        .query_map([id], |r| {
            Ok(FichierAchat { id: r.get(0)?, version: r.get(1)?, origine: r.get(2)?, nom_fichier: r.get(3)?, mime: r.get(4)?, taille: r.get(5)?, cree_le: r.get(6)? })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    match d.type_document {
        TypeAchat::CommandeFournisseur => {
            d.suivi = suivi::de_la_commande(conn, id)?;
            d.reception = Some(suivi::etat_reception(&d.suivi));
        }
        TypeAchat::BonReception => d.suivi = suivi::du_bon(conn, id)?,
        TypeAchat::FactureFournisseur => {
            d.controles = super::factures::controles(conn, &d)?;
            if d.etat == EtatAchat::Enregistree {
                d.ecarts_prix = super::factures::ecarts_prix(conn, &d)?;
            }
            d.reglement = super::paiements::reglement_du_document(conn, &d)?;
        }
        TypeAchat::AvoirFournisseur => d.reglement = super::paiements::reglement_du_document(conn, &d)?,
        _ => {}
    }
    let contexte = ContexteAchat {
        a_des_suites: d.liens.iter().any(|l| l.sens == "suite"),
        a_des_fichiers: !d.fichiers.is_empty(),
        a_recevoir: d.type_document == TypeAchat::CommandeFournisseur && d.suivi.iter().any(|s| s.recevable && s.disponible > 0),
        a_facturer: d.type_document == TypeAchat::CommandeFournisseur && super::factures::a_facturer(conn, &d)?,
        numerote: d.numero.is_some(),
        regle: d.reglement.as_ref().is_some_and(|r| r.regle > 0)
            || (d.numero.is_some()
                && (crate::pdp::reception::repondue(conn, d.id)?
                    || crate::pdp::ereporting::achat_declare(conn, d.id)?
                    || ecriture_validee(conn, d.id)?)),
    };
    d.actions = etats::actions(d.type_document, d.etat, &contexte);
    Ok(d)
}

pub fn lister(conn: &Connection, type_document: TypeAchat) -> Resultat<Vec<DocumentAchatResume>> {
    let receptions = if type_document == TypeAchat::CommandeFournisseur { suivi::etats_des_commandes(conn)? } else { Default::default() };
    let mut stmt = conn.prepare(
        "SELECT d.id, d.type, d.numero, d.date, d.etat, d.fournisseur_id, d.fournisseur_code, d.fournisseur_nom, d.objet,
                d.reference_fournisseur, d.date_livraison, d.total_ht, d.total_ttc, v.numero,
                EXISTS (SELECT 1 FROM liens_documents l WHERE l.source_type = d.type AND l.source_id = d.id),
                EXISTS (SELECT 1 FROM documents_achat_fichiers f WHERE f.document_id = d.id),
                (SELECT group_concat(s.numero, ', ') FROM liens_documents l JOIN documents_achat s ON s.id = l.source_id
                  WHERE l.cible_type = d.type AND l.cible_id = d.id
                    AND l.source_type IN ('demande_prix', 'commande_fournisseur', 'bon_reception', 'facture_fournisseur')),
                d.numero_fournisseur, d.date_echeance,
                CASE WHEN d.etat <> 'enregistree' THEN NULL
                     WHEN d.type = 'facture_fournisseur' THEN (SELECT e.reste FROM echeances_fournisseurs_restes e WHERE e.document_id = d.id)
                     WHEN d.type = 'avoir_fournisseur' THEN d.total_ttc - coalesce((SELECT sum(a.montant) FROM affectations_fournisseurs a
                                                                                   WHERE a.avoir_id = d.id), 0)
                END
           FROM documents_achat d
           LEFT JOIN documents_vente v ON v.id = d.document_vente_id
          WHERE d.type = ?1
          ORDER BY d.date DESC, d.id DESC",
    )?;
    let liste = stmt
        .query_map([type_document], |r| {
            let (type_document, etat): (TypeAchat, EtatAchat) = (r.get(1)?, r.get(4)?);
            let id: i64 = r.get(0)?;
            let numero: Option<String> = r.get(2)?;
            let contexte = ContexteAchat { a_des_suites: r.get(14)?, a_des_fichiers: r.get(15)?, numerote: numero.is_some(), ..Default::default() };
            let actions = etats::actions(type_document, etat, &contexte);
            Ok(DocumentAchatResume {
                id,
                type_document,
                numero,
                date: r.get(3)?,
                etat,
                fournisseur_id: r.get(5)?,
                fournisseur_code: r.get(6)?,
                fournisseur_nom: r.get(7)?,
                objet: r.get(8)?,
                reference_fournisseur: r.get(9)?,
                date_livraison: r.get(10)?,
                total_ht: r.get(11)?,
                total_ttc: r.get(12)?,
                origine_vente: r.get(13)?,
                source_numero: r.get(16)?,
                numero_fournisseur: r.get(17)?,
                date_echeance: r.get(18)?,
                reste: r.get(19)?,
                reception: (type_document == TypeAchat::CommandeFournisseur).then(|| receptions.get(&id).copied().unwrap_or(EtatReception::SansObjet)),
                modifiable: actions.contains(&ActionAchat::Modifier),
                supprimable: actions.contains(&ActionAchat::Supprimer),
                facturable: type_document == TypeAchat::BonReception && actions.contains(&ActionAchat::Facturer),
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

pub fn supprimer(conn: &mut Connection, id: i64) -> Resultat<()> {
    let d = lire(conn, id)?;
    if !d.actions.contains(&ActionAchat::Supprimer) {
        return erreur("etat", non_supprimable(d.type_document));
    }
    let tx = conn.transaction()?;
    tx.execute(
        "DELETE FROM liens_documents WHERE (source_type = ?1 AND source_id = ?2) OR (cible_type = ?1 AND cible_id = ?2)",
        params![d.type_document.as_str(), id],
    )?;
    // Facture saisie en double : la facture du fournisseur jointe s'en va avec le brouillon, comme
    // les copies d'une facture reçue par la plateforme (l'original reste avec elle, 7E).
    if matches!(d.type_document, TypeAchat::FactureFournisseur | TypeAchat::AvoirFournisseur) {
        tx.execute(
            "DELETE FROM documents_achat_fichiers WHERE document_id = ?1 AND origine IN ('piece_fournisseur', 'original_pdp', 'lisible_pdp')",
            [id],
        )?;
    }
    tx.execute("DELETE FROM documents_achat WHERE id = ?1", [id])?;
    audit::tracer(&tx, d.type_document.as_str(), id, ActionAudit::Suppression, Some(&json!({ "numero": d.numero })))?;
    tx.commit()?;
    Ok(())
}

/// « Cette commande ne peut pas être supprimée. » : une phrase entière par type.
fn non_supprimable(t: TypeAchat) -> String {
    match t {
        TypeAchat::DemandePrix => tr!("Cette demande de prix ne peut pas être supprimée."),
        TypeAchat::CommandeFournisseur => tr!("Cette commande ne peut pas être supprimée."),
        TypeAchat::BonReception => tr!("Ce bon de réception ne peut pas être supprimé."),
        TypeAchat::FactureFournisseur => tr!("Cette facture ne peut pas être supprimée."),
        TypeAchat::AvoirFournisseur => tr!("Cet avoir ne peut pas être supprimé."),
    }
}

/// Change l'état : marquer envoyé, rouvrir, refuser, clôturer, annuler (avec un motif pour les
/// trois derniers).
pub fn changer_etat(conn: &mut Connection, id: i64, action: ActionAchat, motif: Option<String>) -> Resultat<DocumentAchat> {
    let d = lire(conn, id)?;
    if !d.actions.contains(&action) {
        return erreur("action", tr!("Cette action n'est pas possible sur ce document."));
    }
    let motif = texte(motif);
    let (etat, avec_motif) = match action {
        ActionAchat::MarquerEnvoyee => (EtatAchat::Envoyee, false),
        ActionAchat::Rouvrir => (EtatAchat::Brouillon, false),
        ActionAchat::Refuser => (EtatAchat::Refusee, true),
        ActionAchat::Cloturer => (EtatAchat::Cloturee, true),
        ActionAchat::Annuler => (EtatAchat::Annulee, true),
        _ => return erreur("action", tr!("Cette action ne change pas l'état.")),
    };
    let tx = conn.transaction()?;
    // Facture rouverte : son échéance s'en va (la base refuse si elle est payée).
    if action == ActionAchat::Rouvrir && d.type_document == TypeAchat::FactureFournisseur {
        super::paiements::retirer_echeance(&tx, id)?;
    }
    tx.execute(
        "UPDATE documents_achat SET etat = ?2, motif = CASE WHEN ?3 THEN ?4 ELSE motif END,
                envoye_le = CASE WHEN ?2 = 'envoyee' THEN coalesce(envoye_le, strftime('%Y-%m-%dT%H:%M:%SZ', 'now')) ELSE envoye_le END,
                enregistre_le = CASE WHEN ?2 = 'brouillon' THEN NULL ELSE enregistre_le END,
                modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
          WHERE id = ?1",
        params![id, etat, avec_motif, motif],
    )?;
    audit::tracer(&tx, d.type_document.as_str(), id, ActionAudit::Validation, Some(&json!({ "action": action, "etat": etat, "motif": motif })))?;
    tx.commit()?;
    lire(conn, id)
}

/// Taux de TVA d'un achat : celui que la catégorie comptable du fournisseur impose aux achats
/// (intracommunautaire, autoliquidation), sinon le taux par défaut. Le taux de vente de
/// l'article ne compte pas : on vend souvent à 10 % ce qu'on achète à 20 %.
fn taux_achat(conn: &Connection, fournisseur_id: Option<i64>) -> Resultat<(Option<i64>, i64)> {
    if let Some(f) = fournisseur_id {
        let impose: Option<(i64, i64)> = conn
            .query_row(
                "SELECT t.id, t.taux FROM fournisseurs f JOIN categories_comptables c ON c.id = f.categorie_comptable_id
                   JOIN taux_tva t ON t.id = c.taux_tva_achat_id WHERE f.id = ?1",
                [f],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((id, taux)) = impose {
            return Ok((Some(id), taux));
        }
    }
    let defaut: Option<(i64, i64)> =
        conn.query_row("SELECT id, taux FROM taux_tva WHERE par_defaut = 1", [], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    Ok(defaut.map_or((None, 0), |(id, taux)| (Some(id), taux)))
}

/// Article choisi sur une ligne d'achat : la référence, le prix et le conditionnement du
/// fournisseur s'il le vend (`articles_fournisseurs`), sinon le prix d'achat de l'article.
pub fn preparer_ligne(conn: &Connection, fournisseur_id: Option<i64>, article_id: i64) -> Resultat<LigneAchatPreparee> {
    type Article = (String, String, Option<String>, Option<String>, String, Option<String>, Option<i64>);
    let (code, designation, description, unite, nature, compte_achat, prix_article): Article = conn
        .query_row(
            "SELECT a.code, a.designation, a.description, u.code, a.nature, a.compte_achat, a.prix_achat
               FROM articles a LEFT JOIN unites u ON u.id = a.unite_id WHERE a.id = ?1",
            [article_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::validation("articleId", tr!("Article introuvable.")))?;
    let du_fournisseur: Option<(Option<String>, i64, i64, Option<i64>)> = match fournisseur_id {
        Some(f) => conn
            .query_row(
                "SELECT reference, prix_achat, remise, conditionnement FROM articles_fournisseurs WHERE article_id = ?1 AND fournisseur_id = ?2",
                params![article_id, f],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?,
        None => None,
    };
    let (taux_tva_id, taux_tva) = taux_achat(conn, fournisseur_id)?;
    let (reference, prix, remise, conditionnement, prix_du_fournisseur) = match du_fournisseur {
        Some((reference, prix, remise, conditionnement)) => (reference, prix, remise, conditionnement, true),
        None => (None, prix_article.unwrap_or(0), 0, None, false),
    };
    Ok(LigneAchatPreparee {
        article_id,
        code: reference.or(Some(code)),
        designation,
        description,
        unite,
        nature: Some(nature),
        prix_unitaire: prix,
        remise,
        taux_tva_id,
        taux_tva,
        compte_achat,
        conditionnement,
        prix_du_fournisseur,
    })
}
