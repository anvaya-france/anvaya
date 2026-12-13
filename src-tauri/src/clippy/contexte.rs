//! Compteurs et indicateurs booléens anonymisés de la base locale pour donner à Clippy la
//! conscience de l'état d'avancement (ex. aucun devis accepté pour un acompte, Super PDP ou
//! Outlook non configuré), sans jamais lire ni transmettre aucune donnée personnelle ni secret
//! (zéro nom, zéro SIRET, zéro montant, zéro email).

use std::path::Path;

use rusqlite::{Connection, OptionalExtension};

use super::model::ContexteBase;

fn compter(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap_or(0)
}

pub fn lire(conn: &Connection, chemin_base: &Path) -> ContexteBase {
    let societe_siret_renseigne = conn
        .query_row("SELECT siret FROM societe WHERE id = 1", [], |r| {
            r.get::<_, Option<String>>(0)
        })
        .optional()
        .ok()
        .flatten()
        .flatten()
        .map(|s| s.chars().filter(char::is_ascii_digit).count() >= 9)
        .unwrap_or(false);

    let email_mode = match crate::email::parametres::lire(conn, chemin_base) {
        Ok(p) if p.configure => p.mode_envoi,
        _ => "aucun".to_string(),
    };

    let (pdp_configure, pdp_environnement) = match crate::pdp::parametres::lire(conn, chemin_base) {
        Ok(p) => (p.configure, p.societe.map(|s| s.environnement)),
        Err(_) => (false, None),
    };

    let gdrive_configure = crate::sauvegarde::gdrive::coffre::lire_secrets(chemin_base)
        .map(|s| s.refresh_token.is_some())
        .unwrap_or(false);

    ContexteBase {
        nb_clients: compter(conn, "SELECT COUNT(*) FROM clients WHERE archive = 0"),
        nb_fournisseurs: compter(conn, "SELECT COUNT(*) FROM fournisseurs WHERE archive = 0"),
        nb_articles: compter(conn, "SELECT COUNT(*) FROM articles WHERE statut = 'actif'"),
        nb_devis: compter(conn, "SELECT COUNT(*) FROM documents_vente WHERE type = 'devis'"),
        nb_devis_acceptes: compter(
            conn,
            "SELECT COUNT(*) FROM documents_vente WHERE type = 'devis' AND etat = 'accepte'",
        ),
        nb_commandes_en_cours: compter(
            conn,
            "SELECT COUNT(*) FROM documents_vente WHERE type = 'commande_client' AND etat = 'en_cours'",
        ),
        nb_factures: compter(conn, "SELECT COUNT(*) FROM documents_vente WHERE type = 'facture'"),
        nb_factures_emises: compter(
            conn,
            "SELECT COUNT(*) FROM documents_vente WHERE type = 'facture' AND etat = 'emis'",
        ),
        nb_avoirs: compter(conn, "SELECT COUNT(*) FROM documents_vente WHERE type = 'avoir'"),
        nb_reglements: compter(conn, "SELECT COUNT(*) FROM reglements_clients WHERE sens = 'encaissement'"),
        nb_echeances_en_retard: compter(
            conn,
            "SELECT COUNT(*) FROM echeances_restes WHERE reste > 0 AND date_echeance < date('now', 'localtime')",
        ),
        nb_catalogues_fournisseurs: compter(
            conn,
            "SELECT COUNT(*) FROM catalogues WHERE code <> 'MES_ARTICLES' AND actif = 1",
        ),
        nb_modeles_configurateur: compter(
            conn,
            "SELECT COUNT(*) FROM modeles_configuration WHERE actif = 1",
        ),
        societe_siret_renseigne,
        email_mode,
        pdp_configure,
        pdp_environnement,
        gdrive_configure,
    }
}
