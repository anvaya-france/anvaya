//! Suivi des livraisons : quantités livrées et restant à livrer, par ligne de commande.
//!
//! Rien n'est enregistré : tout est recalculé à partir des lignes des bons de livraison qui
//! pointent vers la ligne de commande (`ligne_pilote_id`). Une ligne de bon validé compte
//! comme livrée, une ligne de bon en brouillon comme « en préparation » (elle réserve sa
//! quantité). Seules les marchandises sont suivies (voir `livrable_sql`).

use std::collections::HashMap;

use rusqlite::Connection;

use super::model::{DocumentDetail, ElementALivrer, EtatLivraison, SaisieLigne, SuiviLigne};
use crate::commun::calcul::{self, LigneCalcul, TypeLigne};
use crate::error::{AppError, Resultat};
use crate::tr;

/// Condition SQL « la ligne `a` est suivie par les livraisons » : quantité positive, et
/// article de nature fourniture, produit ou ouvrage, ou ligne libre dont l'unité n'est ni une
/// durée (h, j) ni un forfait (unité vide ou inconnue : marchandise). La main-d'œuvre, les
/// prestations et la sous-traitance ne se livrent pas, ni l'éco-contribution (une sous-ligne
/// qui suit sa ligne).
pub(crate) fn livrable_sql(a: &str) -> String {
    format!(
        "({a}.quantite > 0 AND coalesce({a}.rattachement, '') <> 'eco_contribution' AND CASE {a}.type
            WHEN 'article' THEN coalesce({a}.nature, '') IN ('fourniture', 'produit', 'ouvrage')
            WHEN 'libre' THEN coalesce((SELECT u.grandeur FROM unites u WHERE u.code = {a}.unite), 'piece')
                              NOT IN ('temps', 'forfait')
            ELSE 0 END)"
    )
}

/// Sommes livrées (bons validés) et en préparation (brouillons) sur les lignes pilotées par `c`.
// i18n-ignorer : SQL
const SOMMES: &str = "coalesce(sum(CASE WHEN b.etat = 'valide' THEN x.quantite END), 0),
                      coalesce(sum(CASE WHEN b.etat = 'brouillon' THEN x.quantite END), 0)";

fn suivi(ligne_id: i64, commande: i64, livre: i64, en_preparation: i64, livrable: bool) -> SuiviLigne {
    SuiviLigne {
        ligne_id,
        commande,
        livre,
        en_preparation,
        reste: (commande - livre).max(0),
        disponible: commande - livre - en_preparation,
        livrable,
        facturee: false,
    }
}

fn lire_suivis(conn: &Connection, sql: &str, document_id: i64) -> Resultat<Vec<SuiviLigne>> {
    let mut stmt = conn.prepare(sql)?;
    let liste = stmt
        .query_map([document_id], |r| Ok(suivi(r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

/// Suivi de chaque ligne chiffrée d'une commande.
pub fn de_la_commande(conn: &Connection, commande_id: i64) -> Resultat<Vec<SuiviLigne>> {
    let sql = format!(
        "SELECT c.id, c.quantite, {SOMMES}, {livrable}
           FROM documents_vente_lignes c
           LEFT JOIN documents_vente_lignes x ON x.ligne_pilote_id = c.id
           LEFT JOIN documents_vente b ON b.id = x.document_id AND b.type = 'bon_livraison'
          WHERE c.document_id = ?1 AND c.type IN ('article', 'libre')
          GROUP BY c.id
          ORDER BY c.ordre",
        livrable = livrable_sql("c"),
    );
    lire_suivis(conn, &sql, commande_id)
}

/// Suivi des lignes d'un bon de livraison issues d'une commande (sa propre quantité comprise).
pub fn du_bon(conn: &Connection, bon_id: i64) -> Resultat<Vec<SuiviLigne>> {
    let sql = format!(
        "SELECT l.id, c.quantite, {SOMMES}, {livrable}
           FROM documents_vente_lignes l
           JOIN documents_vente_lignes c ON c.id = l.ligne_pilote_id
           LEFT JOIN documents_vente_lignes x ON x.ligne_pilote_id = c.id
           LEFT JOIN documents_vente b ON b.id = x.document_id AND b.type = 'bon_livraison'
          WHERE l.document_id = ?1
          GROUP BY l.id
          ORDER BY l.ordre",
        livrable = livrable_sql("c"),
    );
    lire_suivis(conn, &sql, bon_id)
}

/// Avancement des livraisons d'après le suivi des lignes d'une commande.
pub fn etat_livraison(suivis: &[SuiviLigne]) -> EtatLivraison {
    let suivies: Vec<&SuiviLigne> = suivis.iter().filter(|s| s.livrable).collect();
    if suivies.is_empty() {
        EtatLivraison::SansObjet
    } else if suivies.iter().all(|s| s.livre >= s.commande) {
        EtatLivraison::Complete
    } else if suivies.iter().any(|s| s.livre > 0) {
        EtatLivraison::Partielle
    } else {
        EtatLivraison::Aucune
    }
}

/// Avancement des livraisons de toutes les commandes (liste) ; absente : sans objet.
pub fn etats_des_commandes(conn: &Connection) -> Resultat<HashMap<i64, EtatLivraison>> {
    let sql = format!(
        "SELECT document_id, count(*), sum(livre >= quantite), sum(livre > 0)
           FROM (SELECT c.document_id, c.quantite,
                        coalesce(sum(CASE WHEN b.etat = 'valide' THEN x.quantite END), 0) AS livre
                   FROM documents_vente_lignes c
                   JOIN documents_vente d ON d.id = c.document_id AND d.type = 'commande_client'
                   LEFT JOIN documents_vente_lignes x ON x.ligne_pilote_id = c.id
                   LEFT JOIN documents_vente b ON b.id = x.document_id AND b.type = 'bon_livraison'
                  WHERE {livrable}
                  GROUP BY c.id)
          GROUP BY document_id",
        livrable = livrable_sql("c"),
    );
    let mut stmt = conn.prepare(&sql)?;
    let etats = stmt
        .query_map([], |r| {
            let (lignes, completes, entamees): (i64, i64, i64) = (r.get(1)?, r.get(2)?, r.get(3)?);
            let etat = if completes == lignes {
                EtatLivraison::Complete
            } else if entamees > 0 {
                EtatLivraison::Partielle
            } else {
                EtatLivraison::Aucune
            };
            Ok((r.get(0)?, etat))
        })?
        .collect::<rusqlite::Result<HashMap<_, _>>>()?;
    Ok(etats)
}

/// Lignes des commandes en cours qui restent à livrer, par date de livraison prévue.
pub fn elements_a_livrer(conn: &Connection) -> Resultat<Vec<ElementALivrer>> {
    let sql = format!(
        "SELECT d.id, d.numero, d.date, d.date_livraison, d.client_id, d.client_nom, d.objet,
                c.id, c.code, c.designation, c.unite, c.quantite, c.prix_unitaire, c.remise, {SOMMES}
           FROM documents_vente_lignes c
           JOIN documents_vente d ON d.id = c.document_id AND d.type = 'commande_client' AND d.etat = 'en_cours'
           LEFT JOIN documents_vente_lignes x ON x.ligne_pilote_id = c.id
           LEFT JOIN documents_vente b ON b.id = x.document_id AND b.type = 'bon_livraison'
          WHERE {livrable}
          GROUP BY c.id
         HAVING c.quantite > coalesce(sum(CASE WHEN b.etat = 'valide' THEN x.quantite END), 0)
          ORDER BY coalesce(d.date_livraison, d.date), d.id, c.ordre",
        livrable = livrable_sql("c"),
    );
    let mut stmt = conn.prepare(&sql)?;
    let liste = stmt
        .query_map([], |r| {
            let (commande, prix, remise, livre, en_preparation): (i64, i64, i64, i64, i64) =
                (r.get(11)?, r.get(12)?, r.get(13)?, r.get(14)?, r.get(15)?);
            let reste = commande - livre;
            let montant = calcul::total_ligne(&LigneCalcul {
                type_ligne: TypeLigne::Libre,
                quantite: reste,
                prix_unitaire: prix,
                remise,
                ..Default::default()
            });
            Ok(ElementALivrer {
                commande_id: r.get(0)?,
                numero: r.get(1)?,
                date: r.get(2)?,
                date_livraison: r.get(3)?,
                client_id: r.get(4)?,
                client_nom: r.get(5)?,
                objet: r.get(6)?,
                ligne_id: r.get(7)?,
                code: r.get(8)?,
                designation: r.get(9)?,
                unite: r.get(10)?,
                commande,
                livre,
                en_preparation,
                reste,
                disponible: reste - en_preparation,
                montant_ht_restant: montant,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

fn erreur<T>(champ: String, message: String) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

/// Modification d'une commande : une ligne déjà livrée (ou en préparation) garde son article
/// et son unité, et sa quantité ne descend pas sous ce qui est livré ou en préparation.
pub fn verifier_commande(avant: &DocumentDetail, lignes: &[SaisieLigne]) -> Resultat<()> {
    for (i, l) in lignes.iter().enumerate() {
        let Some(id) = l.id else { continue };
        let Some(s) = avant.suivi.iter().find(|s| s.ligne_id == id) else { continue };
        let engage = s.livre + s.en_preparation;
        if engage == 0 {
            continue;
        }
        let Some(ancienne) = avant.lignes.iter().find(|x| x.id == id) else { continue };
        if l.type_ligne != ancienne.type_ligne || l.article_id != ancienne.article_id || l.unite != ancienne.unite {
            return erreur(
                format!("lignes.{i}.code"),
                tr!("Ligne {numero} : déjà livrée ou en préparation, son article et son unité ne peuvent plus changer.", numero = i + 1),
            );
        }
        if l.quantite < engage {
            return erreur(
                format!("lignes.{i}.quantite"),
                tr!(
                    "Ligne {numero} : {quantite} au moins (déjà livré ou en préparation sur un bon de livraison).",
                    numero = i + 1,
                    quantite = crate::commun::format::quantite(crate::i18n::langue_interface(), engage)
                ),
            );
        }
    }
    Ok(())
}

/// Modification d'un bon de livraison : une ligne issue de la commande garde son article,
/// et sa quantité, positive, ne dépasse pas ce qui reste à livrer.
pub fn verifier_bon(avant: &DocumentDetail, lignes: &[SaisieLigne]) -> Resultat<()> {
    for (i, l) in lignes.iter().enumerate() {
        let Some(id) = l.id else { continue };
        // L'éco-contribution suit sa ligne (quantité déduite) : rien à vérifier pour elle.
        if l.rattachement == Some(super::rattachement::Rattachement::EcoContribution) {
            continue;
        }
        let Some(ancienne) = avant.lignes.iter().find(|x| x.id == id && x.ligne_pilote_id.is_some()) else { continue };
        let Some(s) = avant.suivi.iter().find(|s| s.ligne_id == id) else { continue };
        if l.type_ligne != ancienne.type_ligne || l.article_id != ancienne.article_id {
            return erreur(
                format!("lignes.{i}.code"),
                tr!("Ligne {numero} : issue de la commande, son article ne peut pas changer.", numero = i + 1),
            );
        }
        if l.quantite <= 0 {
            return erreur(
                format!("lignes.{i}.quantite"),
                tr!("Ligne {numero} : quantité livrée positive (retirez la ligne pour ne pas la livrer).", numero = i + 1),
            );
        }
        let maximum = ancienne.quantite + s.disponible;
        if l.quantite > maximum {
            return erreur(
                format!("lignes.{i}.quantite"),
                tr!(
                    "Ligne {numero} : {quantite} au plus restent à livrer sur la commande.",
                    numero = i + 1,
                    quantite = crate::commun::format::quantite(crate::i18n::langue_interface(), maximum.max(0))
                ),
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn etat_des_livraisons() {
        let s = |commande, livre, livrable| suivi(1, commande, livre, 0, livrable);
        assert_eq!(etat_livraison(&[]), EtatLivraison::SansObjet);
        assert_eq!(etat_livraison(&[s(8000, 0, false)]), EtatLivraison::SansObjet, "main-d'œuvre seule");
        assert_eq!(etat_livraison(&[s(3000, 0, true), s(8000, 0, false)]), EtatLivraison::Aucune);
        assert_eq!(etat_livraison(&[s(3000, 2000, true), s(6000, 0, true)]), EtatLivraison::Partielle);
        assert_eq!(etat_livraison(&[s(3000, 3000, true), s(8000, 0, false)]), EtatLivraison::Complete);
        let reserve = suivi(1, 3000, 1000, 1500, true);
        assert_eq!((reserve.reste, reserve.disponible), (2000, 500));
        assert_eq!(crate::commun::format::quantite(crate::i18n::Langue::Fr, 2500), "2,5");
        assert_eq!(crate::commun::format::quantite(crate::i18n::Langue::Fr, 3000), "3");
    }
}
