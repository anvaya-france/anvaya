//! Clients : modèle, validation, accès à la base et commandes Tauri.

pub mod commands;
pub mod model;
pub(crate) mod repo;
mod validation;

/// Raccourcis pour les tests d'autres modules (catalogue : remises clients).
#[cfg(test)]
pub mod repo_pour_tests {
    use rusqlite::Connection;

    use super::model::{ClientDetail, SaisieClient};
    use super::repo;
    use crate::catalogue::remises::RemiseClient;

    pub fn creer_particulier(conn: &mut Connection, nom: &str) -> i64 {
        repo::creer(conn, SaisieClient { nom: Some(nom.into()), ..Default::default() }).unwrap().id
    }

    pub fn lire(conn: &Connection, id: i64) -> ClientDetail {
        repo::lire(conn, id).unwrap()
    }

    fn saisie_de(d: &ClientDetail) -> SaisieClient {
        SaisieClient {
            type_client: d.type_client,
            civilite: d.civilite,
            nom: d.nom.clone(),
            prenom: d.prenom.clone(),
            raison_sociale: d.raison_sociale.clone(),
            telephone: d.telephone.clone(),
            taux_tva_id: d.taux_tva_id,
            condition_paiement_id: d.condition_paiement_id,
            tarif_id: d.tarif_id,
            langue: d.langue,
            compte_collectif: Some(d.compte_collectif.clone()),
            ..Default::default()
        }
    }

    pub fn definir_remises(conn: &mut Connection, id: i64, remises: Vec<RemiseClient>) {
        let saisie = SaisieClient { remises: Some(remises), ..saisie_de(&lire(conn, id)) };
        repo::modifier(conn, id, saisie).unwrap();
    }

    pub fn modifier_sans_remises(conn: &mut Connection, id: i64) {
        let saisie = SaisieClient { telephone: Some("01 02 03 04 05".into()), remises: None, ..saisie_de(&lire(conn, id)) };
        repo::modifier(conn, id, saisie).unwrap();
    }
}
