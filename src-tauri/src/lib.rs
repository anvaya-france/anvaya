mod ancien_nom;
mod application;
mod catalogue;
mod clients;
mod clippy;
mod commun;
mod configurateur;
mod db;
mod email;
mod error;
mod export;
mod expression;
mod fournisseurs;
mod impression;
mod parametres;
mod pdp;
mod reglements;
mod relances;
mod sauvegarde;
mod tiers;
mod ventes;

use std::path::PathBuf;

use tauri::Manager;

/// Fichier de la base, dans le dossier des données.
const BASE: &str = "anvaya.db";

/// Dossier des documents (PDF) par défaut : `Documents\anvaya` (celui du nom d'avant y est
/// renommé : `ancien_nom`). Avec `ANVAYA_DATA_DIR` (développement, tests), à côté de la base de test.
fn dossier_documents(app: &tauri::App, donnees: &std::path::Path) -> PathBuf {
    #[cfg(debug_assertions)]
    if std::env::var_os("ANVAYA_DATA_DIR").is_some() {
        return donnees.join("Documents");
    }
    match app.path().document_dir() {
        Ok(documents) => ancien_nom::dossier_documents(&documents, application::NOM),
        Err(_) => donnees.join("Documents"),
    }
}

/// Dossier des données : `%APPDATA%\com.anvaya.app` sous Windows (les données du nom d'avant y
/// sont reprises au premier lancement : `ancien_nom`). En développement, `ANVAYA_DATA_DIR`
/// permet de travailler sur une base séparée (tests de bout en bout) sans jamais toucher la base réelle.
fn dossier_donnees(app: &tauri::App) -> tauri::Result<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(dossier) = std::env::var_os("ANVAYA_DATA_DIR") {
        return Ok(PathBuf::from(dossier));
    }
    let dossier = app.path().app_data_dir()?;
    ancien_nom::migrer_donnees(&dossier, BASE)?;
    Ok(dossier)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .register_uri_scheme_protocol("apercu", |ctx, requete| impression::commands::protocole_apercu(ctx.app_handle(), &requete))
        // Médias des articles : lus dans la base hors du fil de l'interface.
        .register_asynchronous_uri_scheme_protocol("media", |ctx, requete, repondeur| {
            let app = ctx.app_handle().clone();
            std::thread::spawn(move || repondeur.respond(catalogue::medias::protocole_media(&app, &requete)));
        })
        .setup(|app| {
            let dossier = dossier_donnees(app)?;
            std::fs::create_dir_all(&dossier)?;
            let chemin_base = dossier.join(BASE);
            let existait = chemin_base.exists();
            let mut conn = db::connecter(&chemin_base)?;
            // Une copie est faite avant toute mise à jour du schéma d'une base existante.
            if existait && db::migration_en_attente(&conn)? {
                sauvegarde::sauvegarde_avant_migration(&conn, &dossier)?;
            }
            db::migrer(&mut conn)?;
            // Fichiers joints que plus aucune ligne ne désigne (étape C7b).
            if let Err(e) = configurateur::fichiers::nettoyer(&conn) {
                eprintln!("Nettoyage des fichiers joints impossible : {e}");
            }
            // Une base neuve démarre vide : l'assistant propose un catalogue de départ (étape G2).
            if existait {
                if let Err(e) = sauvegarde::sauvegarde_au_demarrage(&conn, &dossier) {
                    eprintln!("Sauvegarde au démarrage impossible : {e}");
                }
            }
            app.manage(impression::commands::EtatImpression::new(dossier_documents(app, &dossier)));
            // Mot de passe SMTP : gestionnaire d'identifiants de Windows ; coffre en mémoire pour
            // une base de test (ANVAYA_DATA_DIR en développement).
            let base_de_test = cfg!(debug_assertions) && std::env::var_os("ANVAYA_DATA_DIR").is_some();
            if let Err(e) = email::coffre::initialiser(base_de_test) {
                eprintln!("Coffre des mots de passe indisponible : {e}");
            }
            app.manage(email::commands::EtatEmail { chemin_base: chemin_base.clone() });
            let url_superpdp_override = if cfg!(debug_assertions) {
                std::env::var("ANVAYA_SUPERPDP_API_URL").ok().filter(|s| !s.trim().is_empty())
            } else {
                None
            };
            app.manage(pdp::commands::EtatPdp::nouveau(chemin_base.clone(), url_superpdp_override));
            let url_api_override = if cfg!(debug_assertions) {
                std::env::var("ANVAYA_CLIPPY_API_URL").ok().filter(|s| !s.trim().is_empty())
            } else {
                None
            };
            app.manage(clippy::commands::EtatClippy {
                chemin_base: chemin_base.clone(),
                url_api_override,
            });
            app.manage(catalogue::import::EtatImport::default());
            app.manage(commun::adresses::EtatAdresses::default());
            app.manage(sauvegarde::EtatSauvegarde {
                dossier_donnees: dossier,
                chemin_base,
                changements_initiaux: conn.total_changes(),
            });
            app.manage(db::Db::new(conn));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            clippy::commands::lire_parametres_clippy,
            clippy::commands::enregistrer_parametres_clippy,
            clippy::commands::tester_clippy,
            clippy::commands::clippy_discuter,
            configurateur::fichiers::ajouter_fichier_configuration,
            configurateur::fichiers::ouvrir_fichier_configuration,
            configurateur::fichiers::enregistrer_fichier_configuration,
            email::commands::lire_parametres_email,
            email::commands::enregistrer_parametres_email,
            email::commands::msgraph_enregistrer_config,
            email::commands::msgraph_connecter,
            email::commands::msgraph_deconnecter,
            email::commands::tester_email,
            email::commands::variables_modeles_email,
            email::commands::lister_modeles_email,
            email::commands::enregistrer_modele_email,
            email::commands::supprimer_modele_email,
            email::commands::preparer_envoi_document,
            email::commands::envoyer_document_vente,
            email::commands::lister_envois_document,
            expression::commands::verifier_expression,
            expression::commands::essayer_expression,
            impression::commands::apercu_document_vente,
            impression::commands::enregistrer_pdf_document_vente,
            impression::commands::ouvrir_pdf_document_vente,
            impression::commands::lister_fichiers_document,
            impression::commands::enregistrer_fichier_archive,
            impression::commands::lire_reglages_impression,
            impression::commands::enregistrer_reglages_impression,
            clients::commands::lister_clients,
            clients::commands::lire_client,
            clients::commands::creer_client,
            clients::commands::modifier_client,
            clients::commands::archiver_client,
            clients::commands::restaurer_client,
            fournisseurs::commands::lister_fournisseurs,
            fournisseurs::commands::lire_fournisseur,
            fournisseurs::commands::creer_fournisseur,
            fournisseurs::commands::modifier_fournisseur,
            fournisseurs::commands::archiver_fournisseur,
            fournisseurs::commands::restaurer_fournisseur,
            tiers::contacts::lister_contacts,
            catalogue::unites::lister_unites,
            catalogue::unites::enregistrer_unite,
            catalogue::unites::supprimer_unite,
            catalogue::catalogues::lister_catalogues_fournisseurs,
            catalogue::catalogues::lire_catalogue_fournisseur,
            catalogue::catalogues::enregistrer_catalogue_fournisseur,
            catalogue::catalogues::supprimer_catalogue_fournisseur,
            catalogue::catalogues::lister_imports_catalogue,
            catalogue::catalogues::lister_familles_catalogue,
            catalogue::catalogues::regler_famille_fournisseur,
            catalogue::articles_fournisseurs::chercher_articles_fournisseur,
            catalogue::articles_fournisseurs::chercher_articles_lignes,
            catalogue::articles_fournisseurs::lire_article_fournisseur,
            catalogue::import::analyser_fichier_catalogue,
            catalogue::import::apercu_import_catalogue,
            catalogue::import::importer_catalogue,
            catalogue::familles::lister_familles_articles,
            catalogue::familles::enregistrer_famille_article,
            catalogue::familles::supprimer_famille_article,
            ventes::commands::lister_documents_vente,
            ventes::commands::lire_document_vente,
            ventes::commands::preparer_document_vente,
            ventes::commands::infos_client_document,
            ventes::commands::preparer_lignes_vente,
            ventes::commands::creer_document_vente,
            ventes::commands::modifier_document_vente,
            ventes::commands::supprimer_document_vente,
            ventes::commands::changer_etat_document_vente,
            ventes::commands::dupliquer_document_vente,
            ventes::commands::transformer_document_vente,
            ventes::commands::lister_elements_a_livrer,
            ventes::commands::facturer_document_vente,
            ventes::commands::facturer_bons_livraison,
            ventes::commands::crediter_facture,
            ventes::commands::emettre_document_vente,
            ventes::commands::lister_a_facturer,
            ventes::commands::lire_echeancier,
            ventes::commands::enregistrer_echeancier,
            ventes::commands::generer_factures_previsionnelles,
            ventes::commands::lister_echeances_facturation,
            reglements::commands::lister_reglements,
            reglements::commands::lire_reglement,
            reglements::commands::creer_reglement,
            reglements::commands::modifier_reglement,
            reglements::commands::supprimer_reglement,
            reglements::commands::lister_echeances_ouvertes,
            reglements::commands::situation_client,
            reglements::commands::imputer_avoir,
            reglements::commands::lire_parametres_reglements,
            reglements::commands::enregistrer_parametres_reglements,
            reglements::commands::rejeter_reglement,
            reglements::commands::lister_cheques_a_remettre,
            reglements::commands::lister_remises_cheques,
            reglements::commands::lire_remise_cheques,
            reglements::commands::creer_remise_cheques,
            reglements::commands::modifier_remise_cheques,
            reglements::commands::supprimer_remise_cheques,
            reglements::commands::valider_remise_cheques,
            reglements::commands::lister_credits_clients,
            reglements::commands::lister_remboursements,
            reglements::commands::creer_remboursement,
            reglements::commands::supprimer_remboursement,
            reglements::commands::releve_client,
            reglements::commands::situation_compte,
            reglements::commands::apercu_releve,
            reglements::commands::preparer_envoi_releve,
            reglements::commands::envoyer_releve,
            reglements::commands::balance_agee,
            reglements::commands::apercu_balance_agee,
            reglements::commands::lister_debiteurs,
            reglements::commands::apercu_debiteurs,
            ventes::repo::definir_date_du_jour_de_test,
            relances::commands::variables_relances,
            relances::commands::lire_reglages_relances,
            relances::commands::enregistrer_reglages_relances,
            relances::commands::relances_a_faire,
            relances::commands::proposition_relance,
            relances::commands::apercu_proposition_relance,
            relances::commands::generer_relances,
            relances::commands::renvoyer_relance,
            relances::commands::lister_relances,
            relances::commands::lire_relance,
            relances::commands::imprimer_relances,
            relances::commands::modifier_suivi_echeance,
            relances::commands::lire_suspension_relances,
            relances::commands::suspendre_relances_client,
            impression::commands::apercu_piece,
            impression::commands::enregistrer_pdf_piece,
            impression::commands::enregistrer_apercu,
            impression::commands::ouvrir_pdf_piece,
            catalogue::commands::lister_articles,
            catalogue::commands::lire_article,
            catalogue::commands::creer_article,
            catalogue::commands::modifier_article,
            catalogue::commands::archiver_article,
            catalogue::commands::restaurer_article,
            catalogue::commands::lister_articles_fournisseur,
            catalogue::commands::proposer_prix,
            catalogue::commands::detailler_prix,
            catalogue::commands::lister_regles_prix,
            catalogue::commands::enregistrer_regle_prix,
            catalogue::commands::supprimer_regle_prix,
            catalogue::commands::lister_regles_validation,
            catalogue::commands::enregistrer_regle_validation,
            catalogue::commands::supprimer_regle_validation,
            catalogue::commands::lister_proprietes,
            catalogue::commands::enregistrer_propriete,
            catalogue::commands::supprimer_propriete,
            catalogue::commands::lister_eco_contributions,
            catalogue::commands::enregistrer_eco_contribution,
            catalogue::commands::supprimer_eco_contribution,
            catalogue::medias::ajouter_media_article,
            catalogue::medias::ajouter_lien_article,
            catalogue::medias::modifier_media_article,
            catalogue::medias::ordonner_medias_article,
            catalogue::medias::retirer_media_article,
            catalogue::medias::ouvrir_media,
            catalogue::medias::enregistrer_media,
            catalogue::commands::lister_prix_particuliers,
            catalogue::exemple::installer_catalogue_exemple,
            catalogue::depart::installer_catalogue_depart,
            configurateur::commands::evaluer_configuration,
            configurateur::commands::lister_produits_configurables,
            configurateur::commands::installer_exemple_configurateur,
            configurateur::commands::lister_exemples_configurateur,
            configurateur::commands::lister_questions,
            configurateur::commands::lire_question,
            configurateur::commands::enregistrer_question,
            configurateur::commands::supprimer_question,
            configurateur::commands::ajouter_image_reponse,
            configurateur::commands::lister_variables,
            configurateur::commands::enregistrer_variable,
            configurateur::commands::supprimer_variable,
            configurateur::commands::lister_modeles,
            configurateur::commands::lire_modele,
            configurateur::commands::enregistrer_modele,
            configurateur::commands::activer_modele,
            configurateur::commands::supprimer_modele,
            configurateur::commands::lire_reglages_article,
            configurateur::commands::enregistrer_reglages_article,
            configurateur::commands::lire_grille_article,
            configurateur::commands::enregistrer_grille_article,
            configurateur::commands::dupliquer_modele,
            configurateur::commands::exporter_modele,
            configurateur::commands::importer_modele,
            parametres::categories::lister_categories_comptables,
            parametres::categories::enregistrer_categorie_comptable,
            parametres::categories::supprimer_categorie_comptable,
            parametres::tarifs::lister_tarifs,
            parametres::tarifs::enregistrer_tarif,
            parametres::tarifs::supprimer_tarif,
            parametres::commerciaux::lister_commerciaux,
            parametres::commerciaux::enregistrer_commercial,
            parametres::commerciaux::supprimer_commercial,
            commun::commands::historique_entite,
            commun::commands::lire_preference,
            commun::commands::ecrire_preference,
            commun::adresses::rechercher_adresses_france,
            export::exporter_liste,
            commun::commands::lister_sequences,
            commun::commands::modifier_sequence,
            commun::commands::apercu_numero,
            parametres::metiers::lister_metiers,
            parametres::societe::lire_societe,
            parametres::societe::enregistrer_societe,
            parametres::societe::definir_logo_societe,
            parametres::societe::supprimer_logo_societe,
            parametres::societe::logo_societe,
            parametres::exercices::lister_exercices,
            parametres::exercices::modifier_exercice,
            parametres::tva::lister_taux_tva,
            parametres::tva::enregistrer_taux_tva,
            parametres::tva::definir_taux_tva_par_defaut,
            parametres::tva::supprimer_taux_tva,
            parametres::reglements::lister_moyens_paiement,
            parametres::reglements::modifier_moyen_paiement,
            parametres::reglements::lister_conditions_paiement,
            parametres::reglements::enregistrer_condition_paiement,
            parametres::reglements::supprimer_condition_paiement,
            parametres::banques::lister_banques,
            parametres::banques::enregistrer_banque,
            parametres::banques::supprimer_banque,
            parametres::comptes::lister_comptes,
            parametres::comptes::creer_compte,
            parametres::comptes::renommer_compte,
            parametres::comptes::changer_actif_compte,
            parametres::comptes::supprimer_compte,
            parametres::comptes::lister_journaux_comptables,
            parametres::comptes::enregistrer_journal_comptable,
            parametres::comptes::lister_comptes_defaut,
            parametres::comptes::enregistrer_comptes_defaut,
            parametres::documents::lire_parametres_documents,
            parametres::documents::enregistrer_parametres_documents,
            parametres::assistant::etat_configuration,
            parametres::assistant::terminer_assistant,
            parametres::assistant::ignorer_assistant,
            sauvegarde::infos_base,
            sauvegarde::sauvegarder,
            sauvegarde::sauvegarder_maintenant,
            sauvegarde::restaurer,
            sauvegarde::lister_sauvegardes_auto,
            sauvegarde::gdrive::commands::gdrive_etat,
            sauvegarde::gdrive::commands::gdrive_enregistrer_config,
            sauvegarde::gdrive::commands::gdrive_connecter,
            sauvegarde::gdrive::commands::gdrive_deconnecter,
            sauvegarde::gdrive::commands::gdrive_sauvegarder,
            sauvegarde::gdrive::commands::gdrive_lister,
            sauvegarde::gdrive::commands::gdrive_restaurer,
            sauvegarde::gdrive::commands::gdrive_supprimer,
            sauvegarde::gdrive::commands::gdrive_generer_cle_chiffrement,
            pdp::commands::lire_parametres_pdp,
            pdp::commands::enregistrer_parametres_pdp,
            pdp::commands::effacer_secret_pdp,
            pdp::commands::tester_connexion_pdp,
            pdp::commands::preparer_envoi_pdp,
            pdp::commands::verifier_annuaire_pdp,
            pdp::commands::valider_facturx_pdp,
            pdp::commands::envoyer_document_pdp,
            pdp::commands::actualiser_statut_pdp,
            pdp::commands::lister_transmissions_pdp,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, evenement| {
            if let tauri::RunEvent::Exit = evenement {
                sauvegarde::sauvegarde_a_la_fermeture(app);
            }
        });
}
