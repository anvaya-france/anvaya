//! Compteurs anonymisés de la base locale pour donner à Clippy la conscience de l'état
//! d'avancement (ex. aucun devis accepté pour un acompte), sans jamais lire ni transmettre
//! aucune donnée personnelle (zéro nom, zéro montant, zéro email).

use rusqlite::Connection;

use super::model::ContexteBase;

fn compter(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap_or(0)
}

pub fn lire(conn: &Connection) -> ContexteBase {
    ContexteBase {
        nb_clients: compter(conn, "SELECT COUNT(*) FROM clients WHERE archive = 0"),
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
        nb_catalogues_fournisseurs: compter(
            conn,
            "SELECT COUNT(*) FROM catalogues WHERE code <> 'MES_ARTICLES' AND actif = 1",
        ),
        nb_modeles_configurateur: compter(
            conn,
            "SELECT COUNT(*) FROM modeles_configuration WHERE actif = 1",
        ),
    }
}
