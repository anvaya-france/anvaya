//! Nouvelle société avec le catalogue et les réglages de la société ouverte (étape 14B).
//!
//! Chaque table du schéma est classée dans `TABLES` : copiée (toutes ses lignes, ou celles d'un
//! filtre), copiée à part (colonnes changées), ou pas copiée, avec la raison. Une table absente de
//! la liste arrête la copie (et le test `chaque_table_est_classee`) : une nouvelle migration doit
//! décider ce qu'elle devient.
//!
//! La copie se fait sur une connexion à la nouvelle base, déjà à jour, la base de la société ouverte
//! attachée en lecture seule (`source`) : clés étrangères suspendues, les lignes posées par les
//! migrations remplacées par celles de la source (identifiants gardés), tout ou rien, puis
//! `foreign_key_check` avant la validation.

use std::path::Path;

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use serde_json::json;

use crate::commun::audit::{self, ActionAudit};
use crate::db;
use crate::error::{AppError, Resultat};

/// Ce que devient une table à la copie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Regle {
    /// Toutes ses lignes ; celles de la migration sont remplacées.
    Toutes,
    /// Les lignes de la source qui satisfont la condition (sur `source.`).
    Filtre(&'static str),
    /// Copiée à part, colonnes changées (`copier_a_part`).
    APart,
    /// Pas copiée : la raison.
    Non(&'static str),
}

use Regle::{APart, Filtre, Non, Toutes};

/// Fournisseurs repris : ceux des catalogues fournisseurs et des références d'achat des articles.
macro_rules! fournisseurs_repris {
    () => {
        "(SELECT fournisseur_id FROM source.catalogues WHERE fournisseur_id IS NOT NULL
          UNION SELECT fournisseur_id FROM source.articles_fournisseurs)"
    };
}

/// Préférences reprises : l'affichage et les réglages sans emplacement ni connexion.
// i18n-ignorer : SQL
const PREFERENCES_REPRISES: &str = "cle LIKE 'ui.%' OR cle LIKE 'liste.%'
     OR cle IN ('impression.copieAutomatique', 'clippy.parametres', 'sauvegarde.conserver', 'exports-comptables')";

const IDENTITE: &str = "identité de la société : l'assistant de démarrage la demande"; // i18n-ignorer : documentation interne
const TIERS: &str = "tiers de la société ouverte"; // i18n-ignorer : documentation interne
const ACTIVITE: &str = "activité de la société ouverte"; // i18n-ignorer : documentation interne
const COMPTA: &str = "comptabilité de la société ouverte"; // i18n-ignorer : documentation interne

/// Toutes les tables du schéma, classées.
pub(crate) const TABLES: &[(&str, Regle)] = &[
    // Catalogue : « Mes articles » et les catalogues fournisseurs, avec ce qui en dépend.
    ("catalogues", Toutes),
    ("familles_articles", Toutes),
    ("familles_proprietes", Toutes),
    ("proprietes", Toutes),
    ("proprietes_valeurs", Toutes),
    ("articles", Toutes),
    ("articles_associations", Toutes),
    ("articles_baremes", Toutes),
    ("articles_composants", Toutes),
    ("articles_eco_contributions", Toutes),
    ("articles_fournisseurs", Toutes),
    ("articles_importes", Toutes),
    ("articles_medias", Toutes),
    ("articles_proprietes", Toutes),
    ("articles_questions", Toutes),
    ("articles_questions_reponses", Toutes),
    ("articles_references", Toutes),
    ("articles_variables", Toutes),
    ("medias", Toutes),
    ("unites", Toutes),
    ("eco_contributions", Toutes),
    ("remises_fournisseurs", Toutes),
    ("catalogues_imports", Non("historique des imports de la société ouverte")), // i18n-ignorer : documentation interne
    // Prix.
    ("baremes", Toutes),
    ("grilles_prix", Toutes),
    ("grilles_prix_lignes", Toutes),
    ("grilles_prix_conditions", Toutes),
    ("tarifs", Toutes),
    ("prix_particuliers", Toutes),
    ("regles", Toutes),
    // Configurateur.
    ("modeles_configuration", Toutes),
    ("modeles_etapes", Toutes),
    ("modeles_etapes_questions", Toutes),
    ("modeles_sous_produits", Toutes),
    ("questions", Toutes),
    ("questions_reponses", Toutes),
    ("questions_reponses_variables", Toutes),
    ("variables", Toutes),
    // Versions publiées et cas de test (étape U2) : ils vont avec les modèles.
    ("modeles_versions", Toutes),
    ("modeles_versions_articles", Toutes),
    ("modeles_versions_medias", Toutes),
    ("modeles_cas_test", Toutes),
    // Opérations sur les prix (étape U6) : elles vont avec le catalogue (les programmées aussi).
    ("operations_prix", Toutes),
    ("operations_prix_lignes", Toutes),
    // Fournisseurs des catalogues et des références d'achat : leur fiche et ses adresses.
    ("fournisseurs", Filtre(concat!("id IN ", fournisseurs_repris!()))),
    ("adresses", Filtre(concat!("fournisseur_id IN ", fournisseurs_repris!()))),
    ("contacts", Non(TIERS)),
    ("clients", Non(TIERS)),
    ("remises_clients", Non(TIERS)),
    // Réglages.
    ("taux_tva", Toutes),
    ("moyens_paiement", Toutes),
    ("conditions_paiement", Toutes),
    ("comptes", Toutes),
    ("comptes_defaut", Toutes),
    ("journaux", Toutes),
    ("categories_comptables", Toutes),
    ("parametres_documents", Toutes),
    ("modeles_email", Toutes),
    // Modèles d'impression et charte (couleur, labels) : avec les réglages.
    ("modeles_impression", Toutes),
    ("modeles_impression_defauts", Toutes),
    ("charte_impression", Toutes),
    ("charte_labels", Toutes),
    ("niveaux_relance", Toutes),
    ("parametres_relances", Toutes),
    ("parametres_reglements", Toutes),
    // Traductions des textes réglables ci-dessus (e-mails, relances, mentions) : elles les suivent,
    // identifiants compris ; sauf la signature, puisque les réglages d'e-mail ne sont pas repris.
    ("textes_traduits", Filtre("table_nom <> 'parametres_email'")),
    ("parametres_comptabilite", APart),
    ("sequences", APart),
    ("preferences", Filtre(PREFERENCES_REPRISES)),
    ("parametres_email", Non("connexion propre à chaque société")), // i18n-ignorer : documentation interne
    // Identité.
    ("societe", Non(IDENTITE)),
    ("societe_qualifications", Non(IDENTITE)),
    ("exercices", Non(IDENTITE)),
    ("banques", Non(IDENTITE)),
    ("commerciaux", Non("équipe de la société ouverte")), // i18n-ignorer : documentation interne
    // Activité.
    ("documents_vente", Non(ACTIVITE)),
    ("documents_vente_lignes", Non(ACTIVITE)),
    ("documents_vente_tva", Non(ACTIVITE)),
    ("documents_fichiers", Non(ACTIVITE)),
    ("documents_achat", Non(ACTIVITE)),
    ("documents_achat_lignes", Non(ACTIVITE)),
    ("documents_achat_tva", Non(ACTIVITE)),
    ("documents_achat_fichiers", Non(ACTIVITE)),
    ("liens_documents", Non(ACTIVITE)),
    // Fichiers joints : ceux que citent les cas de test copiés (audit de l'assistant).
    ("fichiers_configuration", Filtre("id IN (SELECT j.value FROM source.modeles_cas_test c, json_tree(c.saisie) j WHERE j.key = 'fichier' AND j.type = 'integer')")),
    ("fichiers_pieces", Non(ACTIVITE)),
    ("echeances_facturation", Non(ACTIVITE)),
    ("echeances_clients", Non(ACTIVITE)),
    ("echeances_fournisseurs", Non(ACTIVITE)),
    ("reglements_clients", Non(ACTIVITE)),
    ("affectations", Non(ACTIVITE)),
    ("affectations_tva", Non(ACTIVITE)),
    ("affectations_fournisseurs", Non(ACTIVITE)),
    ("remises_cheques", Non(ACTIVITE)),
    ("paiements_fournisseurs", Non(ACTIVITE)),
    ("virements_sepa", Non(ACTIVITE)),
    ("relances", Non(ACTIVITE)),
    ("relances_lignes", Non(ACTIVITE)),
    ("envois_email", Non(ACTIVITE)),
    ("transmissions_pdp", Non(ACTIVITE)),
    ("declarations_pdp", Non(ACTIVITE)),
    ("factures_recues_pdp", Non(ACTIVITE)),
    ("factures_recues_fichiers", Non(ACTIVITE)),
    ("journal_audit", Non("journal de la société ouverte ; la nouvelle note sa création")), // i18n-ignorer : documentation interne
    ("journal_scelle", Non("journal scellé de la société ouverte ; la nouvelle a sa mise en service")), // i18n-ignorer : documentation interne
    ("cles_scellement", Non("clés qui ont signé le journal de la société ouverte")), // i18n-ignorer : documentation interne
    ("pieces_ecartees", Non(ACTIVITE)),
    ("archives_fiscales", Non("archives de la société ouverte")), // i18n-ignorer : documentation interne
    ("horodatages", Non("horodatages du journal de la société ouverte")), // i18n-ignorer : documentation interne
    // Comptabilité.
    ("ecritures", Non(COMPTA)),
    ("ecritures_lignes", Non(COMPTA)),
    ("compta_a_recalculer", Non(COMPTA)),
    ("compta_anomalies", Non(COMPTA)),
    ("echanges_comptables", Non(COMPTA)),
    ("releves_bancaires", Non(COMPTA)),
    ("releves_lignes", Non(COMPTA)),
    ("releves_csv", Non("réglages des banques de la société ouverte")), // i18n-ignorer : documentation interne
    ("releves_contreparties", Non("réglages des banques de la société ouverte")), // i18n-ignorer : documentation interne
    ("pointages", Non(COMPTA)),
];

/// Ce qui a été repris, pour le message.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BilanCopie {
    pub articles: i64,
    pub catalogues_fournisseurs: i64,
    pub fournisseurs: i64,
    pub produits_configurables: i64,
}

/// Tables du schéma (de `schema` : `main` ou `source`) absentes de `TABLES`.
pub(crate) fn tables_non_classees(conn: &Connection, schema: &str) -> Resultat<Vec<String>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT name FROM {schema}.sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name"
    ))?;
    let noms = stmt.query_map([], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(noms.into_iter().filter(|n| !TABLES.iter().any(|(t, _)| t == n)).collect())
}

/// URI SQLite en lecture seule d'un fichier (caractères réservés échappés).
fn uri_lecture_seule(chemin: &Path) -> String {
    let texte = chemin.to_string_lossy().replace('\\', "/");
    let mut uri = String::from("file:");
    if !texte.starts_with('/') {
        uri.push_str("///");
    }
    for octet in texte.bytes() {
        if octet.is_ascii_alphanumeric() || b"/._-~:".contains(&octet) {
            uri.push(octet as char);
        } else {
            uri.push_str(&format!("%{octet:02X}"));
        }
    }
    uri.push_str("?mode=ro");
    uri
}

fn colonnes(conn: &Connection, table: &str) -> Resultat<String> {
    let mut stmt = conn.prepare(&format!("PRAGMA main.table_info(\"{table}\")"))?;
    let noms = stmt.query_map([], |r| r.get::<_, String>(1))?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(noms.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(", "))
}

/// Numérotation : formats repris ; compteurs repartis de 1, sauf ceux des codes repris (articles,
/// fournisseurs) qui continuent après eux. Comptabilité : journaux repris, début et verrouillage de
/// la nouvelle société.
fn copier_a_part(tx: &rusqlite::Transaction<'_>, table: &str) -> Resultat<()> {
    match table {
        "sequences" => {
            tx.execute_batch(
                "DELETE FROM main.sequences;
                 INSERT INTO main.sequences (cle, format, remise_a_zero, periode, prochain)
                 SELECT cle, format, remise_a_zero,
                        CASE WHEN cle IN ('article', 'fournisseur') THEN periode END,
                        CASE WHEN cle IN ('article', 'fournisseur') THEN prochain ELSE 1 END
                   FROM source.sequences;",
            )?;
        }
        "parametres_comptabilite" => {
            tx.execute_batch(
                "UPDATE main.parametres_comptabilite
                    SET (journal_ventes, journal_achats, journal_banque, journal_caisse, journal_od, journal_ouverture) =
                        (SELECT journal_ventes, journal_achats, journal_banque, journal_caisse, journal_od, journal_ouverture
                           FROM source.parametres_comptabilite WHERE id = 1)
                  WHERE id = 1;",
            )?;
        }
        _ => return Err(AppError::base(crate::tr!("Copie de la table {table} non prévue.", table = table))),
    }
    Ok(())
}

/// Copie le catalogue et les réglages de la base `source` dans `conn` (une base neuve, à jour),
/// tout ou rien. `nom_source` : pour le journal d'audit de la nouvelle base.
pub fn copier(conn: &mut Connection, source: &Path, nom_source: &str) -> Resultat<BilanCopie> {
    conn.execute("ATTACH DATABASE ?1 AS source", [uri_lecture_seule(source)])?;
    let resultat = copier_attachee(conn, nom_source);
    let _ = conn.pragma_update(None, "foreign_keys", "ON");
    let _ = conn.execute("DETACH DATABASE source", []);
    resultat
}

fn copier_attachee(conn: &mut Connection, nom_source: &str) -> Resultat<BilanCopie> {
    let version: i64 = conn.query_row("PRAGMA source.user_version", [], |r| r.get(0))?;
    if version != db::version_schema() {
        return Err(AppError::base(crate::tr!("La base de la société ouverte n'est pas à jour : rouvrez-la avant de la copier.")));
    }
    let inconnues = tables_non_classees(conn, "source")?;
    if !inconnues.is_empty() {
        return Err(AppError::base(crate::tr!("Copie impossible : table(s) non classée(s) {tables}.", tables = inconnues.join(", "))));
    }
    conn.pragma_update(None, "foreign_keys", "OFF")?;
    let tx = conn.transaction()?;
    for (table, regle) in TABLES {
        match regle {
            Non(_) => {}
            APart => copier_a_part(&tx, table)?,
            Toutes | Filtre(_) => {
                let colonnes = colonnes(&tx, table)?;
                let filtre = match regle {
                    Filtre(condition) => format!(" WHERE {condition}"),
                    _ => String::new(),
                };
                tx.execute(&format!("DELETE FROM main.\"{table}\""), [])?;
                tx.execute(&format!("INSERT INTO main.\"{table}\" ({colonnes}) SELECT {colonnes} FROM source.\"{table}\"{filtre}"), [])?;
            }
        }
    }
    let violation: Option<String> = tx.query_row("PRAGMA main.foreign_key_check", [], |r| r.get(0)).optional()?;
    if let Some(table) = violation {
        return Err(AppError::base(crate::tr!("Copie impossible : lien rompu dans la table {table}.", table = table)));
    }
    let compter = |sql: &str| -> Resultat<i64> { Ok(tx.query_row(sql, [], |r| r.get(0))?) };
    let bilan = BilanCopie {
        articles: compter("SELECT count(*) FROM main.articles a JOIN main.catalogues c ON c.id = a.catalogue_id WHERE c.type = 'propre'")?,
        catalogues_fournisseurs: compter("SELECT count(*) FROM main.catalogues WHERE type = 'fournisseur'")?,
        fournisseurs: compter("SELECT count(*) FROM main.fournisseurs")?,
        produits_configurables: compter("SELECT count(*) FROM main.modeles_configuration")?,
    };
    audit::tracer(
        &tx,
        "societe",
        1,
        ActionAudit::Creation,
        Some(&json!({ "origine": "copie", "societe": nom_source, "articles": bilan.articles })),
    )?;
    tx.commit()?;
    Ok(bilan)
}
