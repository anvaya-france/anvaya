//! « Mon Tableau » : indicateurs des devis, derniers devis et activité récente des ventes,
//! lus dans la base de la société ouverte (jamais de données d'exemple).

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::Value;

use super::{etats, repo, Etat, TypeDocument};
use crate::error::Resultat;

/// Devis affichés dans « Devis récents ».
const DEVIS_RECENTS: i64 = 5;
/// Événements affichés dans « Activité récente ».
const EVENEMENTS: i64 = 8;
/// Actions d'état retenues dans le fil (les autres, comme l'export PDF, le noieraient).
const ACTIONS_SUIVIES: &str =
    "'finaliser', 'accepter', 'refuser', 'reouvrir', 'valider', 'devalider', 'cloturer', 'annuler', 'emettre', 'envoyer_email'";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableauDeBord {
    /// Devis acceptés dans les 30 derniers jours (date d'acceptation), total HT en centimes.
    pub ca_signe_30j: i64,
    /// Même total sur les 30 jours d'avant (base de la variation).
    pub ca_signe_30j_precedents: i64,
    /// Devis envoyés en attente de réponse, validité non dépassée.
    pub devis_en_attente: i64,
    /// Leur total HT, en centimes.
    pub montant_en_attente: i64,
    /// Devis en attente dont la validité est dépassée (« Expiré » dans la liste).
    pub devis_expires: i64,
    pub devis_acceptes: i64,
    pub devis_refuses: i64,
    /// Clients ayant un document de vente daté des 90 derniers jours.
    pub clients_actifs: i64,
    /// Clients non archivés.
    pub clients: i64,
    pub devis_recents: Vec<DevisRecent>,
    pub activite: Vec<EvenementVente>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DevisRecent {
    pub id: i64,
    pub numero: Option<String>,
    pub date: String,
    pub client_nom: String,
    pub objet: Option<String>,
    /// Centimes.
    pub total_ttc: i64,
    pub etat_affiche: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EvenementVente {
    /// Horodatage du journal (UTC, `AAAA-MM-JJTHH:MM:SSZ`).
    pub date: String,
    pub type_document: TypeDocument,
    /// Absent si le document a été supprimé depuis.
    pub document_id: Option<i64>,
    pub numero: Option<String>,
    pub client_nom: Option<String>,
    /// `creation`, `suppression`, ou l'action d'état (`finaliser`, `accepter`, `emettre`…).
    pub action: String,
}

fn compter(conn: &Connection, sql: &str, p: impl rusqlite::Params) -> Resultat<i64> {
    Ok(conn.query_row(sql, p, |r| r.get(0))?)
}

fn texte(v: &Option<Value>, cle: &str) -> Option<String> {
    v.as_ref().and_then(|v| v.get(cle)).and_then(Value::as_str).map(str::to_owned)
}

pub fn lire(conn: &Connection) -> Resultat<TableauDeBord> {
    let jour = repo::aujourd_hui();

    let ca_signe = |de: &str, a: &str| {
        compter(
            conn,
            "SELECT coalesce(sum(total_ht), 0) FROM documents_vente
              WHERE type = 'devis' AND etat = 'accepte'
                AND date_acceptation > date(?1, ?2) AND date_acceptation <= date(?1, ?3)",
            params![jour, de, a],
        )
    };
    let ca_signe_30j = ca_signe("-30 days", "+0 days")?;
    let ca_signe_30j_precedents = ca_signe("-60 days", "-30 days")?;

    // Même règle que `etats::etat_affiche` : expiré si la validité est passée.
    let (devis_en_attente, montant_en_attente, devis_expires) = conn.query_row(
        "SELECT count(*) FILTER (WHERE date_validite IS NULL OR date_validite >= ?1),
                coalesce(sum(total_ht) FILTER (WHERE date_validite IS NULL OR date_validite >= ?1), 0),
                count(*) FILTER (WHERE date_validite < ?1)
           FROM documents_vente WHERE type = 'devis' AND etat = 'en_attente'",
        [&jour],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let devis_acceptes = compter(conn, "SELECT count(*) FROM documents_vente WHERE type = 'devis' AND etat = 'accepte'", [])?;
    let devis_refuses = compter(conn, "SELECT count(*) FROM documents_vente WHERE type = 'devis' AND etat = 'refuse'", [])?;
    let clients_actifs = compter(
        conn,
        "SELECT count(DISTINCT client_id) FROM documents_vente WHERE date > date(?1, '-90 days') AND date <= ?1",
        [&jour],
    )?;
    let clients = compter(conn, "SELECT count(*) FROM clients WHERE archive = 0", [])?;

    let mut stmt = conn.prepare(
        "SELECT id, numero, date, client_nom, objet, total_ttc, etat, date_validite
           FROM documents_vente WHERE type = 'devis'
          ORDER BY date DESC, id DESC LIMIT ?1",
    )?;
    let devis_recents = stmt
        .query_map([DEVIS_RECENTS], |r| {
            let etat: Etat = r.get(6)?;
            let validite: Option<String> = r.get(7)?;
            Ok(DevisRecent {
                id: r.get(0)?,
                numero: r.get(1)?,
                date: r.get(2)?,
                client_nom: r.get(3)?,
                objet: r.get(4)?,
                total_ttc: r.get(5)?,
                etat_affiche: etats::etat_affiche(TypeDocument::Devis, etat, validite.as_deref(), &jour, false).to_owned(),
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    Ok(TableauDeBord {
        ca_signe_30j,
        ca_signe_30j_precedents,
        devis_en_attente,
        montant_en_attente,
        devis_expires,
        devis_acceptes,
        devis_refuses,
        clients_actifs,
        clients,
        devis_recents,
        activite: activite(conn)?,
    })
}

/// Derniers événements du journal sur les documents de vente, du plus récent au plus ancien.
fn activite(conn: &Connection) -> Resultat<Vec<EvenementVente>> {
    let sql = format!(
        "SELECT j.id, j.date, j.entite, j.entite_id, j.action, j.details
           FROM journal_audit j
          WHERE j.entite IN ('devis', 'commande_client', 'bon_livraison', 'facture', 'avoir')
            AND (j.action IN ('creation', 'suppression')
                 OR (j.action = 'validation' AND json_extract(j.details, '$.action') IN ({ACTIONS_SUIVIES})))
          ORDER BY j.id DESC LIMIT ?1"
    );
    let mut stmt = conn.prepare(&sql)?;
    let lignes = stmt
        .query_map([EVENEMENTS], |r| {
            let details: Option<String> = r.get(5)?;
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?, r.get::<_, String>(4)?, details))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut evenements = Vec::with_capacity(lignes.len());
    for (journal_id, date, entite, entite_id, action, details) in lignes {
        let Some(type_document) = TypeDocument::parse(&entite) else { continue };
        let details: Option<Value> = details.and_then(|d| serde_json::from_str(&d).ok());
        // Supprimé depuis (ou par cet événement) : le numéro et le client viennent de la suppression,
        // et l'identifiant, qui peut avoir été repris par un autre document, n'est pas renvoyé.
        let suppression: Option<Option<String>> = conn
            .query_row(
                "SELECT details FROM journal_audit
                  WHERE entite = ?1 AND entite_id = ?2 AND action = 'suppression' AND id >= ?3
                  ORDER BY id LIMIT 1",
                params![entite, entite_id, journal_id],
                |r| r.get(0),
            )
            .optional()?;
        let (document_id, numero, client_nom) = match suppression {
            Some(sup) => {
                let sup: Option<Value> = sup.and_then(|d| serde_json::from_str(&d).ok());
                (None, texte(&details, "numero").or_else(|| texte(&sup, "numero")), texte(&sup, "client"))
            }
            None => {
                let document: Option<(Option<String>, String)> = conn
                    .query_row(
                        "SELECT numero, client_nom FROM documents_vente WHERE id = ?1 AND type = ?2",
                        params![entite_id, entite],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?;
                match document {
                    Some((numero, client)) => (Some(entite_id), numero.or_else(|| texte(&details, "numero")), Some(client)),
                    None => (None, texte(&details, "numero"), None),
                }
            }
        };
        let action = if action == "validation" { texte(&details, "action").unwrap_or(action) } else { action };
        evenements.push(EvenementVente { date, type_document, document_id, numero, client_nom, action });
    }
    Ok(evenements)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::ouvrir_en_memoire;
    use crate::ventes::model::{DetailsTransition, SaisieLigne};
    use crate::ventes::tests::{devis, particulier, taux};
    use crate::ventes::Action;

    fn changer(conn: &mut Connection, id: i64, action: Action) {
        repo::changer_etat(conn, id, action, DetailsTransition::default()).unwrap();
    }

    /// Devis d'une ligne libre de `ht` centimes HT (TVA 20 %).
    fn creer(conn: &mut Connection, client: i64, ht: i64) -> i64 {
        let t20 = taux(conn, 2000);
        repo::creer(conn, devis(client, vec![SaisieLigne::libre("Prestation", 1_000, ht * 100, t20)])).unwrap().id
    }

    #[test]
    fn societe_vide_sans_aucune_donnee() {
        let conn = ouvrir_en_memoire();
        let t = lire(&conn).unwrap();
        assert_eq!(
            t,
            TableauDeBord {
                ca_signe_30j: 0,
                ca_signe_30j_precedents: 0,
                devis_en_attente: 0,
                montant_en_attente: 0,
                devis_expires: 0,
                devis_acceptes: 0,
                devis_refuses: 0,
                clients_actifs: 0,
                clients: 0,
                devis_recents: vec![],
                activite: vec![],
            }
        );
    }

    #[test]
    fn indicateurs_devis_recents_et_activite() {
        let mut conn = ouvrir_en_memoire();
        let dupont = particulier(&mut conn, "Dupont", None);
        let martin = particulier(&mut conn, "Martin", None);

        // Accepté aujourd'hui : signé dans les 30 jours.
        let accepte = creer(&mut conn, dupont, 1_000_00);
        changer(&mut conn, accepte, Action::Finaliser);
        changer(&mut conn, accepte, Action::Accepter);
        // Accepté il y a 45 jours : période précédente.
        let ancien = creer(&mut conn, martin, 400_00);
        changer(&mut conn, ancien, Action::Finaliser);
        changer(&mut conn, ancien, Action::Accepter);
        conn.execute("UPDATE documents_vente SET date_acceptation = date(?1, '-45 days') WHERE id = ?2", params![repo::aujourd_hui(), ancien])
            .unwrap();
        // En attente, puis en attente expiré.
        let attente = creer(&mut conn, martin, 250_00);
        changer(&mut conn, attente, Action::Finaliser);
        let expire = creer(&mut conn, dupont, 90_00);
        changer(&mut conn, expire, Action::Finaliser);
        conn.execute("UPDATE documents_vente SET date = '2000-01-01', date_validite = '2000-01-31' WHERE id = ?1", [expire]).unwrap();
        // Refusé, puis un brouillon supprimé.
        let refuse = creer(&mut conn, martin, 70_00);
        changer(&mut conn, refuse, Action::Finaliser);
        changer(&mut conn, refuse, Action::Refuser);
        let supprime = creer(&mut conn, dupont, 10_00);
        let numero_supprime = repo::lire(&conn, supprime).unwrap().numero;
        repo::supprimer(&mut conn, supprime).unwrap();

        let t = lire(&conn).unwrap();
        assert_eq!((t.ca_signe_30j, t.ca_signe_30j_precedents), (1_000_00, 400_00));
        assert_eq!((t.devis_en_attente, t.montant_en_attente, t.devis_expires), (1, 250_00, 1));
        assert_eq!((t.devis_acceptes, t.devis_refuses), (2, 1));
        assert_eq!((t.clients_actifs, t.clients), (2, 2));

        // Les 5 derniers devis, le plus récent d'abord, avec l'état affiché.
        let etats: Vec<_> = t.devis_recents.iter().map(|d| (d.id, d.etat_affiche.as_str())).collect();
        // Le devis expiré, daté de 2000, passe après les autres.
        assert_eq!(etats, [(refuse, "refuse"), (attente, "en_attente"), (ancien, "accepte"), (accepte, "accepte"), (expire, "expire")]);
        assert_eq!(t.devis_recents[0].client_nom, repo::lire(&conn, refuse).unwrap().client_nom);

        // Activité : la suppression en premier (sans lien), puis le refus ; les modifications n'y sont pas.
        assert_eq!(t.activite.len(), 8);
        let premier = &t.activite[0];
        assert_eq!((premier.action.as_str(), premier.document_id), ("suppression", None));
        assert_eq!(premier.numero, numero_supprime);
        assert!(premier.client_nom.as_deref().is_some_and(|c| c.contains("Dupont")), "{:?}", premier.client_nom);
        // La création du devis supprimé n'a plus de lien non plus.
        assert_eq!((t.activite[1].action.as_str(), t.activite[1].document_id), ("creation", None));
        assert_eq!((t.activite[2].action.as_str(), t.activite[2].document_id), ("refuser", Some(refuse)));
        assert_eq!(t.activite[2].type_document, TypeDocument::Devis);
        assert!(t.activite.iter().all(|e| e.action != "modification"));
    }
}
