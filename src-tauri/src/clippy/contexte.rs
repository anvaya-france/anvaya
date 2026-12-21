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

    // Facture électronique (phase 12) : des nombres et une date, jamais un numéro ni un montant.
    let nb_factures_a_transmettre = crate::pdp::suivi::a_transmettre(conn)
        .map(|s| s.factures.iter().filter(|f| f.etat.a_traiter() && !(f.annulee && f.etat.refusee_ou_rejetee())).count() as i64)
        .unwrap_or(0);
    let (nb_ereporting_a_transmettre, prochaine_limite_ereporting) = ereporting_a_transmettre(conn);
    let regime_ereporting_choisi = crate::pdp::ereporting::regime(conn).ok().flatten().is_some();
    // Paiements fournisseurs (phase 7D) : des nombres, jamais un fournisseur ni un montant.
    let (nb_factures_fournisseurs_en_retard, nb_factures_fournisseurs_7_jours) =
        crate::achats::paiements::compteurs(conn, &crate::ventes::repo::aujourd_hui());
    // Factures reçues par la plateforme (phase 7E), dans l'environnement configuré.
    let nb_factures_recues_a_traiter = crate::pdp::reception::a_traiter(conn, pdp_environnement.as_deref().unwrap_or("sandbox")).unwrap_or(0);
    // Comptabilité (phase 10D) : des nombres, sans actualiser (la file est traitée à l'ouverture des pages).
    let nb_ecritures_a_valider = crate::compta::validation::en_retard(conn).unwrap_or(0);
    let nb_anomalies_compta: i64 = conn.query_row("SELECT count(*) FROM compta_anomalies WHERE gravite = 'erreur'", [], |r| r.get(0)).unwrap_or(0);
    let nb_operations_a_pointer = crate::compta::rapprochement::a_pointer(conn).unwrap_or(0);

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
        nb_reglements: compter(conn, "SELECT COUNT(*) FROM reglements_clients WHERE sens = 'encaissement' AND nature_rejet IS NOT 'erreur'"),
        // Date convenue avec le client prise en compte, comme partout ailleurs (horloge de test comprise).
        nb_echeances_en_retard: conn
            .query_row(
                "SELECT COUNT(*) FROM echeances_restes WHERE reste > 0 AND coalesce(date_report, date_echeance) < ?1",
                [crate::ventes::repo::aujourd_hui()],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(0),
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
        nb_factures_a_transmettre,
        nb_ereporting_a_transmettre,
        prochaine_limite_ereporting,
        regime_ereporting_choisi,
        nb_factures_fournisseurs_en_retard,
        nb_factures_fournisseurs_7_jours,
        nb_factures_recues_a_traiter,
        nb_ecritures_a_valider,
        nb_anomalies_compta,
        nb_operations_a_pointer,
        // Le nombre de sociétés est ajouté par la commande (registre du dossier des données).
        nb_societes: 1,
    }
}

/// Éléments d'e-reporting à transmettre du mois précédent à aujourd'hui, et la prochaine date
/// limite à venir.
fn ereporting_a_transmettre(conn: &Connection) -> (i64, Option<String>) {
    use crate::pdp::ereporting::{self, EtatDeclaration, Portee};
    use chrono::{Datelike, NaiveDate};
    let aujourd_hui = crate::ventes::repo::aujourd_hui();
    let Ok(jour) = NaiveDate::parse_from_str(&aujourd_hui, "%Y-%m-%d") else { return (0, None) };
    let (a, m) = if jour.month() == 1 { (jour.year() - 1, 12) } else { (jour.year(), jour.month() - 1) };
    let debut = format!("{a:04}-{m:02}-01");
    let environnement = crate::pdp::parametres::lire_pref(conn).ok().and_then(|p| p.societe.map(|s| s.environnement)).unwrap_or_else(|| "sandbox".into());
    let elements = ereporting::elements(conn, &environnement, Portee::Periode(&debut, &aujourd_hui)).unwrap_or_default();
    let restants: Vec<_> = elements.iter().filter(|e| matches!(e.etat, EtatDeclaration::ATransmettre | EtatDeclaration::Erreur)).collect();
    let limite = restants.iter().filter_map(|e| e.periode.as_ref().map(|p| p.limite.clone())).filter(|l| *l >= aujourd_hui).min();
    (restants.len() as i64, limite)
}
