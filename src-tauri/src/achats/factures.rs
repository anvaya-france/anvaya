//! Factures et avoirs fournisseurs (étape 7C, docs/achats.md).
//!
//! Une facture fournisseur se crée depuis des réceptions validées d'un même fournisseur, depuis
//! une commande (ses réceptions et ses prestations pas encore facturées), ou librement ; ses lignes
//! sont facultatives : une saisie rapide (un montant HT par compte et taux) suffit. « Enregistrer »
//! exige le numéro du fournisseur, refuse un doublon, donne notre numéro (FF…, AF…), fige le
//! compte d'achat de chaque ligne et verrouille le document. Une fois enregistrée, une ligne
//! d'article payée à un autre prix que celui connu propose « Mettre à jour le prix d'achat ».

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::json;

use super::model::{ControleLigne, DocumentAchat, EcartPrix, LigneAchat, SaisieAchat, SaisieLigneAchat};
use super::{envoi, repo, suivi, ActionAchat, EtatAchat, TypeAchat};
use crate::commun::audit::{self, ActionAudit};
use crate::commun::calcul::TypeLigne;
use crate::commun::liens::{self, RefDocument};
use crate::commun::numerotation;
use crate::tr;
use crate::error::{AppError, Resultat};
use crate::commun::format;
use crate::i18n::{langue_interface, Langue};
use crate::ventes::repo::aujourd_hui;

/// Taille maximale d'une facture jointe (PDF ou image).
pub const TAILLE_MAX_PIECE: usize = 20 * 1024 * 1024;

fn erreur<T>(champ: &str, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

fn est_facture(t: TypeAchat) -> bool {
    matches!(t, TypeAchat::FactureFournisseur | TypeAchat::AvoirFournisseur)
}

/// Ligne reprise d'un autre document d'achat (réception, commande, facture).
fn ligne_depuis(l: &LigneAchat, quantite: i64, pilote: Option<i64>) -> SaisieLigneAchat {
    SaisieLigneAchat {
        id: None,
        type_ligne: l.type_ligne,
        article_id: l.article_id,
        code: l.code.clone(),
        designation: l.designation.clone(),
        description: l.description.clone(),
        unite: l.unite.clone(),
        nature: l.nature.clone(),
        quantite,
        prix_unitaire: l.prix_unitaire,
        remise: l.remise,
        taux_tva_id: l.taux_tva_id,
        montant: l.montant,
        compte_achat: l.compte_achat.clone(),
        ligne_source_id: Some(l.id),
        ligne_pilote_id: pilote,
        ligne_vente_id: l.ligne_vente_id,
    }
}

fn titre(designation: String) -> SaisieLigneAchat {
    SaisieLigneAchat { type_ligne: TypeLigne::Titre, designation, ..Default::default() }
}

/// En-tête d'une facture (ou d'un avoir) tirée d'un autre document du même fournisseur.
fn saisie_depuis(d: &DocumentAchat, type_document: TypeAchat, lignes: Vec<SaisieLigneAchat>) -> SaisieAchat {
    SaisieAchat {
        type_document,
        fournisseur_id: Some(d.fournisseur_id),
        date: aujourd_hui(),
        contact_id: d.contact_id,
        objet: d.objet.clone(),
        lieu_livraison: d.lieu_livraison,
        adresse_livraison: d.adresse_livraison.clone(),
        document_vente_id: d.document_vente_id,
        date_reception: Some(aujourd_hui()),
        langue: Some(d.langue),
        lignes,
        ..Default::default()
    }
}

/// Réceptions validées et pas encore facturées d'une commande.
pub(crate) fn receptions_a_facturer(conn: &Connection, commande_id: i64) -> Resultat<Vec<i64>> {
    let mut stmt = conn.prepare(
        "SELECT b.id FROM liens_documents l
           JOIN documents_achat b ON b.id = l.cible_id AND b.type = 'bon_reception' AND b.etat = 'valide'
          WHERE l.source_type = 'commande_fournisseur' AND l.source_id = ?1 AND l.cible_type = 'bon_reception'
            AND NOT EXISTS (SELECT 1 FROM liens_documents f
                             WHERE f.source_type = 'bon_reception' AND f.source_id = b.id AND f.cible_type = 'facture_fournisseur')
          ORDER BY b.date, b.id",
    )?;
    let ids = stmt.query_map([commande_id], |r| r.get(0))?.collect::<rusqlite::Result<Vec<i64>>>()?;
    Ok(ids)
}

/// Lignes d'une commande qui ne se reçoivent pas (prestations, sous-traitance, port) et restent à
/// facturer : (ligne, quantité restante).
fn prestations_a_facturer(d: &DocumentAchat) -> Vec<(&LigneAchat, i64)> {
    d.lignes
        .iter()
        .filter_map(|l| {
            let s = d.suivi.iter().find(|s| s.ligne_id == l.id)?;
            (!s.recevable && l.montant.is_none() && s.commande > s.facture).then_some((l, s.commande - s.facture))
        })
        .collect()
}

/// Une commande envoyée ou clôturée a-t-elle quelque chose à facturer ?
pub(crate) fn a_facturer(conn: &Connection, d: &DocumentAchat) -> Resultat<bool> {
    if !matches!(d.etat, EtatAchat::Envoyee | EtatAchat::Cloturee) {
        return Ok(false);
    }
    Ok(!prestations_a_facturer(d).is_empty() || !receptions_a_facturer(conn, d.id)?.is_empty())
}

/// Crée la facture en brouillon et la relie à ses réceptions et à leurs commandes.
fn creer_facture(conn: &mut Connection, s: SaisieAchat, receptions: &[i64], commandes: &[i64]) -> Resultat<DocumentAchat> {
    let tx = conn.transaction()?;
    let id = repo::inserer(&tx, s, None)?;
    let facture = RefDocument::new(TypeAchat::FactureFournisseur.as_str(), id);
    for c in commandes {
        liens::lier(&tx, &RefDocument::new(TypeAchat::CommandeFournisseur.as_str(), *c), &facture)?;
    }
    for r in receptions {
        liens::lier(&tx, &RefDocument::new(TypeAchat::BonReception.as_str(), *r), &facture)?;
    }
    tx.commit()?;
    repo::lire(conn, id)
}

/// Lignes de réceptions, avec un titre par réception quand il y en a plusieurs.
fn lignes_des_receptions(receptions: &[DocumentAchat], avec_titres: bool) -> Vec<SaisieLigneAchat> {
    let mut lignes = Vec::new();
    for r in receptions {
        if avec_titres {
            let bl = r.reference_fournisseur.as_deref().map(|b| format!(", bon de livraison {b}")).unwrap_or_default();
            lignes.push(titre(format!("Réception {} du {}{bl}", r.numero.clone().unwrap_or_default(), format::date(Langue::Fr, &r.date))));
        }
        for l in r.lignes.iter().filter(|l| l.type_ligne.a_un_montant() && l.quantite > 0) {
            lignes.push(ligne_depuis(l, l.quantite, l.ligne_pilote_id));
        }
    }
    lignes
}

/// Commandes reçues par ces réceptions.
fn commandes_de(receptions: &[DocumentAchat]) -> Vec<i64> {
    let mut ids: Vec<i64> = Vec::new();
    for r in receptions {
        for l in r.liens.iter().filter(|l| l.sens == "source" && l.type_document == TypeAchat::CommandeFournisseur) {
            if !ids.contains(&l.id) {
                ids.push(l.id);
            }
        }
    }
    ids
}

/// « Facturer les réceptions » : une facture en brouillon reprend les réceptions validées, pas
/// encore facturées, d'un même fournisseur (quantités reçues, prix de la commande).
pub fn facturer_receptions(conn: &mut Connection, ids: &[i64]) -> Resultat<DocumentAchat> {
    if ids.is_empty() {
        return erreur("receptions", tr!("Choisissez au moins une réception à facturer."));
    }
    let mut receptions = ids.iter().map(|id| repo::lire(conn, *id)).collect::<Resultat<Vec<_>>>()?;
    for r in &receptions {
        if r.type_document != TypeAchat::BonReception || !r.actions.contains(&ActionAchat::Facturer) {
            return erreur("receptions", tr!("{numero} : seule une réception validée et pas encore facturée se facture.", numero = r.numero.clone().unwrap_or_default()));
        }
    }
    if receptions.iter().any(|r| r.fournisseur_id != receptions[0].fournisseur_id) {
        return erreur("receptions", tr!("Une facture reprend les réceptions d'un seul fournisseur."));
    }
    receptions.sort_by(|a, b| (a.date.as_str(), a.id).cmp(&(b.date.as_str(), b.id)));
    let lignes = lignes_des_receptions(&receptions, receptions.len() > 1);
    let mut s = saisie_depuis(&receptions[0], TypeAchat::FactureFournisseur, lignes);
    if receptions.iter().any(|r| r.document_vente_id != receptions[0].document_vente_id) {
        s.document_vente_id = None;
    }
    if receptions.iter().any(|r| r.objet != receptions[0].objet) {
        s.objet = None;
    }
    let commandes = commandes_de(&receptions);
    let ids: Vec<i64> = receptions.iter().map(|r| r.id).collect();
    creer_facture(conn, s, &ids, &commandes)
}

/// « Facturer » une commande : ses réceptions validées pas encore facturées et ses prestations
/// (lignes qui ne se reçoivent pas) restant à facturer.
pub fn facturer_commande(conn: &mut Connection, id: i64) -> Resultat<DocumentAchat> {
    let c = repo::lire(conn, id)?;
    if c.type_document != TypeAchat::CommandeFournisseur || !c.actions.contains(&ActionAchat::Facturer) {
        return erreur("action", tr!("Rien à facturer sur cette commande : réceptions déjà facturées, ou rien de reçu."));
    }
    let receptions = receptions_a_facturer(conn, id)?.into_iter().map(|r| repo::lire(conn, r)).collect::<Resultat<Vec<_>>>()?;
    let prestations = prestations_a_facturer(&c);
    let avec_titres = receptions.len() > 1 || (!receptions.is_empty() && !prestations.is_empty());
    let mut lignes = lignes_des_receptions(&receptions, avec_titres);
    if !prestations.is_empty() && avec_titres {
        lignes.push(titre(format!("Prestations de la commande {}", c.numero.clone().unwrap_or_default())));
    }
    for (l, reste) in prestations {
        lignes.push(ligne_depuis(l, reste, Some(l.id)));
    }
    let s = saisie_depuis(&c, TypeAchat::FactureFournisseur, lignes);
    let ids: Vec<i64> = receptions.iter().map(|r| r.id).collect();
    creer_facture(conn, s, &ids, &[id])
}

/// Compte d'achat d'une ligne, figé à l'enregistrement : celui choisi sur la ligne (saisie
/// rapide), sinon celui de l'article ou de sa famille, sinon le compte de charge du fournisseur,
/// sinon le compte par défaut de la nature (achats de matières, de marchandises, sous-traitance).
fn compte_de_ligne(conn: &Connection, l: &LigneAchat, compte_fournisseur: Option<&str>) -> Resultat<String> {
    if let Some(c) = &l.compte_achat {
        return Ok(c.clone());
    }
    if let Some(a) = l.article_id
        && let Some(c) = crate::catalogue::repo::compte_achat_propre(conn, a)?
    {
        return Ok(c);
    }
    if let Some(c) = compte_fournisseur {
        return Ok(c.to_string());
    }
    let cle = match l.nature.as_deref() {
        Some("sous_traitance") => "sous_traitance",
        Some("produit") => "achats_marchandises",
        _ => "achats_matieres",
    };
    let compte: Option<String> = conn.query_row("SELECT compte FROM comptes_defaut WHERE cle = ?1", [cle], |r| r.get(0)).optional()?;
    Ok(compte.unwrap_or_else(|| "601".into()))
}

/// Enregistre une facture ou un avoir fournisseur : numéro du fournisseur exigé, doublon refusé,
/// notre numéro donné (gardé s'il a déjà été enregistré puis rouvert), comptes figés, verrouillé.
pub fn enregistrer(conn: &mut Connection, id: i64) -> Resultat<DocumentAchat> {
    let d = repo::lire(conn, id)?;
    if !est_facture(d.type_document) || !d.actions.contains(&ActionAchat::Enregistrer) {
        return erreur("action", tr!("Seul un brouillon de facture ou d'avoir fournisseur s'enregistre."));
    }
    let Some(numero_fournisseur) = d.numero_fournisseur.clone() else {
        let message = if d.type_document == TypeAchat::AvoirFournisseur {
            tr!("Indiquez le numéro de l'avoir du fournisseur.")
        } else {
            tr!("Indiquez le numéro de la facture du fournisseur.")
        };
        return erreur("numeroFournisseur", message);
    };
    if !d.lignes.iter().any(|l| l.type_ligne.a_un_montant() && l.total_ht.unwrap_or(0) != 0) {
        return erreur("lignes", tr!("Ajoutez au moins une ligne ou un montant."));
    }
    if d.total_ttc <= 0 {
        return erreur("lignes", tr!("Le total doit être positif (un avoir se saisit comme un avoir)."));
    }
    repo::verifier_doublon(conn, d.type_document, d.fournisseur_id, &numero_fournisseur, &d.date, Some(id))?;
    let compte_fournisseur: Option<String> =
        conn.query_row("SELECT compte_charge FROM fournisseurs WHERE id = ?1", [d.fournisseur_id], |r| r.get(0)).optional()?.flatten();
    let mut comptes = Vec::new();
    for l in d.lignes.iter().filter(|l| l.type_ligne.a_un_montant()) {
        comptes.push((l.id, compte_de_ligne(conn, l, compte_fournisseur.as_deref())?));
    }
    let echeance = match d.date_echeance.clone() {
        Some(e) => e,
        None => crate::ventes::emission::echeance(conn, d.condition_paiement_id, &d.date)?.unwrap_or_else(|| d.date.clone()),
    };
    let tx = conn.transaction()?;
    let numero = match d.numero.clone() {
        Some(n) => n,
        None => numerotation::prochain_numero(&tx, d.type_document.as_str(), &d.date)?,
    };
    for (ligne, compte) in &comptes {
        tx.execute("UPDATE documents_achat_lignes SET compte_achat = ?2 WHERE id = ?1", params![ligne, compte])?;
    }
    tx.execute(
        "UPDATE documents_achat SET numero = ?2, date_echeance = ?3, etat = 'enregistree',
                enregistre_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
          WHERE id = ?1",
        params![id, numero, echeance],
    )?;
    // Une facture a son échéance : ce qui est à payer au fournisseur (7D).
    super::paiements::creer_echeance(&tx, id)?;
    audit::tracer(&tx, d.type_document.as_str(), id, ActionAudit::Validation, Some(&json!({ "action": "enregistrer", "numero": numero, "numeroFournisseur": numero_fournisseur })))?;
    tx.commit()?;
    repo::lire(conn, id)
}

/// « Créer un avoir » sur une facture enregistrée : un avoir en brouillon reprend ses lignes
/// (à ajuster : ce qui est rendu ou remis), avec le lien vers la facture.
pub fn crediter(conn: &mut Connection, id: i64) -> Resultat<DocumentAchat> {
    let f = repo::lire(conn, id)?;
    if f.type_document != TypeAchat::FactureFournisseur || !f.actions.contains(&ActionAchat::CreerAvoir) {
        return erreur("action", tr!("Un avoir se crée sur une facture fournisseur enregistrée."));
    }
    let lignes = f.lignes.iter().map(|l| ligne_depuis(l, l.quantite, None)).collect();
    let mut s = saisie_depuis(&f, TypeAchat::AvoirFournisseur, lignes);
    s.objet = Some(format!("Avoir sur la facture {} du fournisseur", f.numero_fournisseur.clone().unwrap_or_default()));
    let tx = conn.transaction()?;
    let avoir = repo::inserer(&tx, s, Some(RefDocument::new(f.type_document.as_str(), id)))?;
    tx.commit()?;
    repo::lire(conn, avoir)
}

/// Ce que les lignes d'une facture disent d'anormal face à leur commande : facturé plus que reçu
/// (ou que commandé, pour une prestation), prix différent de la commande.
pub fn controles(conn: &Connection, d: &DocumentAchat) -> Resultat<Vec<ControleLigne>> {
    let sql = format!(
        "SELECT c.quantite, c.prix_unitaire, c.remise, {recevable},
                coalesce((SELECT sum(x.quantite) FROM documents_achat_lignes x
                            JOIN documents_achat b ON b.id = x.document_id AND b.type = 'bon_reception' AND b.etat = 'valide'
                           WHERE x.ligne_pilote_id = c.id), 0),
                {facture}
           FROM documents_achat_lignes c WHERE c.id = ?1",
        recevable = suivi::recevable_sql("c"),
        facture = suivi::FACTURE,
    );
    let mut controles = Vec::new();
    for l in d.lignes.iter().filter(|l| l.type_ligne.a_un_montant() && l.montant.is_none()) {
        let Some(pilote) = l.ligne_pilote_id else { continue };
        let lu: Option<(i64, i64, i64, bool, i64, i64)> =
            conn.query_row(&sql, [pilote], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))).optional()?;
        let Some((commande, prix, remise, recevable, recu, facture)) = lu else { continue };
        let reference = if recevable { recu } else { commande };
        if facture > reference {
            let (facture, reference) = (format::quantite(langue_interface(), facture), format::quantite(langue_interface(), reference));
            let message = if recevable {
                tr!("Facturé {facture} en tout pour {quantite} reçu.", facture = facture, quantite = reference)
            } else {
                tr!("Facturé {facture} en tout pour {quantite} commandé.", facture = facture, quantite = reference)
            };
            controles.push(ControleLigne { ligne_id: l.id, message });
        }
        let (net_commande, net_facture) = (crate::catalogue::calcul::prix_net(prix, remise), crate::catalogue::calcul::prix_net(l.prix_unitaire, l.remise));
        if net_commande != net_facture {
            controles.push(ControleLigne { ligne_id: l.id, message: tr!("Prix de la commande : {prix} net.", prix = format::prix_imprime(langue_interface(), net_commande)) });
        }
    }
    Ok(controles)
}

/// Lignes d'article d'une facture enregistrée payées à un autre prix net que celui connu chez ce
/// fournisseur, au-delà de l'écart toléré (Préférences › Documents commerciaux) ; un fournisseur qui ne
/// vendait pas encore l'article est proposé aussi.
pub fn ecarts_prix(conn: &Connection, d: &DocumentAchat) -> Resultat<Vec<EcartPrix>> {
    let tolerance: i64 = conn.query_row("SELECT tolerance_prix_achat FROM parametres_documents WHERE id = 1", [], |r| r.get(0))?;
    let mut ecarts = Vec::new();
    for l in d.lignes.iter().filter(|l| l.type_ligne == TypeLigne::Article && l.montant.is_none() && l.quantite > 0) {
        let Some(article_id) = l.article_id else { continue };
        let connu: Option<(i64, i64, bool)> = conn
            .query_row(
                "SELECT prix_achat, remise, principal FROM articles_fournisseurs WHERE article_id = ?1 AND fournisseur_id = ?2",
                params![article_id, d.fournisseur_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let nouveau_net = crate::catalogue::calcul::prix_net(l.prix_unitaire, l.remise);
        let ancien_net = connu.map(|(p, r, _)| crate::catalogue::calcul::prix_net(p, r));
        let ecart = match ancien_net {
            None => true,
            Some(0) => nouveau_net != 0,
            Some(a) => (nouveau_net - a).abs() * 10_000 > tolerance * a,
        };
        if !ecart {
            continue;
        }
        ecarts.push(EcartPrix {
            ligne_id: l.id,
            article_id,
            code: l.code.clone(),
            designation: l.designation.lines().next().unwrap_or_default().to_string(),
            ancien_prix: connu.map(|c| c.0),
            ancienne_remise: connu.map(|c| c.1),
            ancien_net,
            nouveau_prix: l.prix_unitaire,
            nouvelle_remise: l.remise,
            nouveau_net,
            principal: connu.is_some_and(|c| c.2),
        });
    }
    Ok(ecarts)
}

/// « Mettre à jour le prix d'achat » des lignes cochées : le prix et la remise de la facture
/// deviennent ceux du fournisseur (et le prix d'achat de l'article s'il est son fournisseur
/// principal). Les devis, commandes et factures de vente déjà faits ne changent pas.
pub fn mettre_a_jour_prix(conn: &mut Connection, id: i64, lignes: &[i64]) -> Resultat<DocumentAchat> {
    let d = repo::lire(conn, id)?;
    if d.type_document != TypeAchat::FactureFournisseur || d.etat != EtatAchat::Enregistree {
        return erreur("action", tr!("Les prix se mettent à jour depuis une facture fournisseur enregistrée."));
    }
    if lignes.is_empty() {
        return erreur("lignes", tr!("Cochez au moins un prix à mettre à jour."));
    }
    let origine = format!("facture fournisseur {}", d.numero.clone().unwrap_or_default());
    let tx = conn.transaction()?;
    let mut mis_a_jour = Vec::new();
    for ligne in lignes {
        let Some(e) = d.ecarts_prix.iter().find(|e| e.ligne_id == *ligne) else {
            return erreur("lignes", tr!("Ce prix est déjà à jour, ou la ligne n'est pas un article de la facture."));
        };
        let prix = crate::catalogue::repo::NouveauPrixFournisseur { reference: e.code.as_deref(), prix_achat: e.nouveau_prix, remise: e.nouvelle_remise, date_prix: &d.date };
        crate::catalogue::repo::mettre_a_jour_prix_fournisseur(&tx, e.article_id, d.fournisseur_id, &prix, &origine)?;
        mis_a_jour.push(json!({ "article": e.article_id, "avant": e.ancien_net, "apres": e.nouveau_net }));
    }
    audit::tracer(&tx, d.type_document.as_str(), id, ActionAudit::Modification, Some(&json!({ "prixAchatMisAJour": mis_a_jour })))?;
    tx.commit()?;
    repo::lire(conn, id)
}

/// Type d'un fichier joint d'après son contenu : PDF, PNG ou JPEG.
pub fn type_piece(octets: &[u8]) -> Option<&'static str> {
    if octets.starts_with(b"%PDF-") {
        Some("application/pdf")
    } else if octets.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("image/png")
    } else if octets.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else {
        None
    }
}

/// « Joindre la facture du fournisseur » : le PDF ou l'image (scan, photo) est archivé, comme une
/// nouvelle version s'il y en avait déjà une ; il ne se modifie plus.
pub fn joindre_piece(conn: &mut Connection, id: i64, nom: &str, octets: &[u8]) -> Resultat<DocumentAchat> {
    let d = repo::lire(conn, id)?;
    if !est_facture(d.type_document) {
        return erreur("piece", tr!("Une pièce se joint à une facture ou à un avoir fournisseur."));
    }
    if octets.len() > TAILLE_MAX_PIECE {
        return erreur("piece", tr!("Fichier trop lourd : 20 Mo au plus."));
    }
    let Some(mime) = type_piece(octets) else { return erreur("piece", tr!("Joignez un PDF ou une image (PNG, JPEG).")) };
    let tx = conn.transaction()?;
    let version = envoi::archiver(&tx, id, "piece_fournisseur", nom, mime, octets)?;
    audit::tracer(&tx, d.type_document.as_str(), id, ActionAudit::Modification, Some(&json!({ "pieceJointe": nom, "version": version })))?;
    tx.commit()?;
    repo::lire(conn, id)
}

/// Échéance proposée pour une facture de ce fournisseur datée `date` (formulaire).
pub fn echeance(conn: &Connection, fournisseur_id: i64, date: &str) -> Resultat<Option<String>> {
    let propre: Option<i64> =
        conn.query_row("SELECT condition_paiement_id FROM fournisseurs WHERE id = ?1", [fournisseur_id], |r| r.get(0)).optional()?.flatten();
    let condition = match propre {
        Some(c) => Some(c),
        None => conn.query_row("SELECT condition_fournisseurs FROM parametres_documents WHERE id = 1", [], |r| r.get(0)).optional()?.flatten(),
    };
    crate::ventes::emission::echeance(conn, condition, date)
}
