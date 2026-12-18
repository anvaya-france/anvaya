//! Suivi des réceptions (étape 7B) : quantités reçues et restant à recevoir, par ligne de
//! commande fournisseur.
//!
//! Rien n'est enregistré : tout se recalcule à partir des lignes des bons de réception qui
//! pointent vers la ligne de commande (`ligne_pilote_id`), comme les livraisons des ventes
//! (`ventes::suivi`). Une ligne de réception validée compte comme reçue, une ligne de réception
//! en brouillon comme « en préparation ». Seules les marchandises se reçoivent (`recevable_sql`).

use std::collections::HashMap;

use rusqlite::Connection;

use super::model::{ElementARecevoir, EtatReception, SuiviAchatVente, SuiviLigneAchat};
use crate::commun::calcul::{self, LigneCalcul, TypeLigne};
use crate::error::Resultat;

/// Condition SQL « la ligne d'achat `a` se reçoit » : quantité positive (pas un montant seul),
/// article de nature fourniture, produit ou ouvrage, ou ligne libre dont l'unité n'est ni une
/// durée ni un forfait. La sous-traitance, les prestations et les frais de port ne se reçoivent pas.
pub(crate) fn recevable_sql(a: &str) -> String {
    format!(
        "({a}.quantite > 0 AND {a}.montant IS NULL AND CASE {a}.type
            WHEN 'article' THEN coalesce({a}.nature, '') IN ('fourniture', 'produit', 'ouvrage')
            WHEN 'libre' THEN coalesce((SELECT u.grandeur FROM unites u WHERE u.code = {a}.unite), 'piece')
                              NOT IN ('temps', 'forfait')
            ELSE 0 END)"
    )
}

/// Reçu (réceptions validées) et en préparation (brouillons) sur les lignes pilotées par `c`.
// i18n-ignorer : SQL
const SOMMES: &str = "coalesce(sum(CASE WHEN b.etat = 'valide' THEN x.quantite END), 0),
                      coalesce(sum(CASE WHEN b.etat = 'brouillon' THEN x.quantite END), 0)";

/// Lignes de réception d'une ligne de commande `c` (les factures, en 7C, ne comptent pas).
// i18n-ignorer : SQL
const RECEPTIONS: &str = "LEFT JOIN documents_achat_lignes x ON x.ligne_pilote_id = c.id
           LEFT JOIN documents_achat b ON b.id = x.document_id AND b.type = 'bon_reception'";

/// Facturé sur la ligne de commande `c` : les lignes de factures fournisseurs qui la suivent.
pub(crate) const FACTURE: &str = "(SELECT coalesce(sum(f.quantite), 0) FROM documents_achat_lignes f
                          JOIN documents_achat fd ON fd.id = f.document_id AND fd.type = 'facture_fournisseur'
                         WHERE f.ligne_pilote_id = c.id)";

fn suivi(ligne_id: i64, commande: i64, recu: i64, en_preparation: i64, recevable: bool) -> SuiviLigneAchat {
    SuiviLigneAchat {
        ligne_id,
        commande,
        recu,
        en_preparation,
        reste: (commande - recu).max(0),
        disponible: commande - recu - en_preparation,
        recevable,
        facture: 0,
    }
}

fn lire_suivis(conn: &Connection, sql: &str, document_id: i64) -> Resultat<Vec<SuiviLigneAchat>> {
    let mut stmt = conn.prepare(sql)?;
    let liste = stmt
        .query_map([document_id], |r| Ok(SuiviLigneAchat { facture: r.get(5)?, ..suivi(r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?) }))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

/// Suivi de chaque ligne chiffrée d'une commande.
pub fn de_la_commande(conn: &Connection, commande_id: i64) -> Resultat<Vec<SuiviLigneAchat>> {
    let sql = format!(
        "SELECT c.id, c.quantite, {SOMMES}, {recevable}, {FACTURE}
           FROM documents_achat_lignes c
           {RECEPTIONS}
          WHERE c.document_id = ?1 AND c.type IN ('article', 'libre')
          GROUP BY c.id
          ORDER BY c.ordre",
        recevable = recevable_sql("c"),
    );
    lire_suivis(conn, &sql, commande_id)
}

/// Suivi des lignes d'une réception issues d'une commande : la ligne de commande reçue, toutes
/// réceptions comprises (celle-ci aussi).
pub fn du_bon(conn: &Connection, bon_id: i64) -> Resultat<Vec<SuiviLigneAchat>> {
    let sql = format!(
        "SELECT l.id, c.quantite, {SOMMES}, {recevable}, {FACTURE}
           FROM documents_achat_lignes l
           JOIN documents_achat_lignes c ON c.id = l.ligne_pilote_id
           {RECEPTIONS}
          WHERE l.document_id = ?1
          GROUP BY l.id
          ORDER BY l.ordre",
        recevable = recevable_sql("c"),
    );
    lire_suivis(conn, &sql, bon_id)
}

/// Avancement des réceptions d'après le suivi des lignes d'une commande.
pub fn etat_reception(suivis: &[SuiviLigneAchat]) -> EtatReception {
    let suivies: Vec<&SuiviLigneAchat> = suivis.iter().filter(|s| s.recevable).collect();
    if suivies.is_empty() {
        EtatReception::SansObjet
    } else if suivies.iter().all(|s| s.recu >= s.commande) {
        EtatReception::Complete
    } else if suivies.iter().any(|s| s.recu > 0) {
        EtatReception::Partielle
    } else {
        EtatReception::Aucune
    }
}

/// Avancement des réceptions de toutes les commandes (liste) ; absente : sans objet.
pub fn etats_des_commandes(conn: &Connection) -> Resultat<HashMap<i64, EtatReception>> {
    let sql = format!(
        "SELECT document_id, count(*), sum(recu >= quantite), sum(recu > 0)
           FROM (SELECT c.document_id, c.quantite,
                        coalesce(sum(CASE WHEN b.etat = 'valide' THEN x.quantite END), 0) AS recu
                   FROM documents_achat_lignes c
                   JOIN documents_achat d ON d.id = c.document_id AND d.type = 'commande_fournisseur'
                   {RECEPTIONS}
                  WHERE {recevable}
                  GROUP BY c.id)
          GROUP BY document_id",
        recevable = recevable_sql("c"),
    );
    let mut stmt = conn.prepare(&sql)?;
    let etats = stmt
        .query_map([], |r| {
            let (lignes, completes, entamees): (i64, i64, i64) = (r.get(1)?, r.get(2)?, r.get(3)?);
            let etat = if completes == lignes {
                EtatReception::Complete
            } else if entamees > 0 {
                EtatReception::Partielle
            } else {
                EtatReception::Aucune
            };
            Ok((r.get(0)?, etat))
        })?
        .collect::<rusqlite::Result<HashMap<_, _>>>()?;
    Ok(etats)
}

/// Lignes des commandes envoyées qui restent à recevoir, la livraison souhaitée la plus ancienne
/// d'abord ; `aujourd_hui` dit lesquelles sont en retard. Une commande clôturée n'attend plus rien.
pub fn elements_a_recevoir(conn: &Connection, aujourd_hui: &str) -> Resultat<Vec<ElementARecevoir>> {
    let sql = format!(
        "SELECT d.id, d.numero, d.date, d.date_livraison, d.fournisseur_id, d.fournisseur_nom, d.objet, v.numero,
                c.id, c.code, c.designation, c.unite, c.quantite, c.prix_unitaire, c.remise, {SOMMES}
           FROM documents_achat_lignes c
           JOIN documents_achat d ON d.id = c.document_id AND d.type = 'commande_fournisseur' AND d.etat = 'envoyee'
           LEFT JOIN documents_vente v ON v.id = d.document_vente_id
           {RECEPTIONS}
          WHERE {recevable}
          GROUP BY c.id
         HAVING c.quantite > coalesce(sum(CASE WHEN b.etat = 'valide' THEN x.quantite END), 0)
          ORDER BY coalesce(d.date_livraison, d.date), d.id, c.ordre",
        recevable = recevable_sql("c"),
    );
    let mut stmt = conn.prepare(&sql)?;
    let liste = stmt
        .query_map([], |r| {
            let (commande, prix, remise, recu, en_preparation): (i64, i64, i64, i64, i64) =
                (r.get(12)?, r.get(13)?, r.get(14)?, r.get(15)?, r.get(16)?);
            let reste = commande - recu;
            let montant = calcul::total_ligne(&LigneCalcul { type_ligne: TypeLigne::Libre, quantite: reste, prix_unitaire: prix, remise, ..Default::default() });
            let date_livraison: Option<String> = r.get(3)?;
            Ok(ElementARecevoir {
                commande_id: r.get(0)?,
                numero: r.get(1)?,
                date: r.get(2)?,
                en_retard: date_livraison.as_deref().is_some_and(|l| l < aujourd_hui),
                date_livraison,
                fournisseur_id: r.get(4)?,
                fournisseur_nom: r.get(5)?,
                objet: r.get(6)?,
                origine_vente: r.get(7)?,
                ligne_id: r.get(8)?,
                code: r.get(9)?,
                designation: r.get(10)?,
                unite: r.get(11)?,
                commande,
                recu,
                en_preparation,
                reste,
                montant_ht_restant: montant,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

/// Lignes de vente « de la même famille » que la ligne `l` (alias SQL) : elle-même, la ligne de
/// devis dont elle est issue, et les lignes issues d'elle (commande client tirée du devis). Une
/// fourniture commandée depuis le devis compte ainsi sur la commande client, et inversement.
pub(crate) fn famille_sql(l: &str) -> String {
    format!(
        "(SELECT {l}.id UNION SELECT {l}.ligne_source_id WHERE {l}.ligne_source_id IS NOT NULL
          UNION SELECT f.id FROM documents_vente_lignes f WHERE f.ligne_source_id = {l}.id)"
    )
}

/// Achats des lignes d'un devis ou d'une commande client : par ligne de vente et par article,
/// la quantité commandée (commandes non annulées) et reçue (réceptions validées).
pub fn de_la_vente(conn: &Connection, document_vente_id: i64) -> Resultat<Vec<SuiviAchatVente>> {
    let sql = format!(
        "SELECT l.id, c.article_id, c.code, c.designation, c.unite, c.quantite,
                coalesce((SELECT sum(x.quantite) FROM documents_achat_lignes x
                            JOIN documents_achat b ON b.id = x.document_id AND b.type = 'bon_reception' AND b.etat = 'valide'
                           WHERE x.ligne_pilote_id = c.id), 0)
           FROM documents_vente_lignes l
           JOIN documents_achat_lignes c ON c.ligne_vente_id IN {famille}
           JOIN documents_achat d ON d.id = c.document_id AND d.type = 'commande_fournisseur' AND d.etat <> 'annulee'
          WHERE l.document_id = ?1
          ORDER BY l.ordre, c.id",
        famille = famille_sql("l"),
    );
    let mut stmt = conn.prepare(&sql)?;
    let lignes = stmt
        .query_map([document_vente_id], |r| {
            Ok(SuiviAchatVente {
                ligne_vente_id: r.get(0)?,
                article_id: r.get(1)?,
                code: r.get(2)?,
                designation: r.get(3)?,
                unite: r.get(4)?,
                commande: r.get(5)?,
                recu: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    // Une entrée par ligne de vente et par article (plusieurs commandes s'additionnent).
    let mut liste: Vec<SuiviAchatVente> = Vec::new();
    for s in lignes {
        match liste.iter_mut().find(|x| x.ligne_vente_id == s.ligne_vente_id && x.article_id == s.article_id && (s.article_id.is_some() || x.designation == s.designation)) {
            Some(x) => {
                x.commande += s.commande;
                x.recu += s.recu;
            }
            None => liste.push(s),
        }
    }
    Ok(liste)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn etat_des_receptions() {
        let s = |commande, recu, recevable| suivi(1, commande, recu, 0, recevable);
        assert_eq!(etat_reception(&[]), EtatReception::SansObjet);
        assert_eq!(etat_reception(&[s(1000, 0, false)]), EtatReception::SansObjet, "sous-traitance seule");
        assert_eq!(etat_reception(&[s(3000, 0, true), s(1000, 0, false)]), EtatReception::Aucune);
        assert_eq!(etat_reception(&[s(3000, 2000, true), s(6000, 0, true)]), EtatReception::Partielle);
        assert_eq!(etat_reception(&[s(3000, 3500, true), s(1000, 0, false)]), EtatReception::Complete, "reçu en trop : complète");
        let reserve = suivi(1, 3000, 1000, 1500, true);
        assert_eq!((reserve.reste, reserve.disponible), (2000, 500));
        assert_eq!(suivi(1, 3000, 3500, 0, true).reste, 0);
    }
}
