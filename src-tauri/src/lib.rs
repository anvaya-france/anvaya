mod achats;
mod ancien_nom;
mod application;
mod catalogue;
mod clients;
mod clippy;
mod commun;
mod compta;
mod configurateur;
mod conformite;
mod db;
mod email;
mod error;
mod export;
mod expression;
mod fournisseurs;
mod i18n;
mod impression;
mod parametres;
mod pdp;
mod reglements;
mod relances;
mod sauvegarde;
mod societes;
mod tiers;
mod ventes;

use std::path::PathBuf;

use tauri::Manager;

/// Fichier de la base de la société principale, dans le dossier des données.
const BASE: &str = societes::BASE;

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
        // Mises à jour signées (latest.json de la dernière release GitHub), puis redémarrage.
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .register_uri_scheme_protocol("apercu", |ctx, requete| impression::commands::protocole_apercu(ctx.app_handle(), &requete))
        // Médias des articles : lus dans la base hors du fil de l'interface.
        .register_asynchronous_uri_scheme_protocol("media", |ctx, requete, repondeur| {
            let app = ctx.app_handle().clone();
            std::thread::spawn(move || repondeur.respond(catalogue::medias::protocole_media(&app, &requete)));
        })
        .setup(|app| {
            let dossier = dossier_donnees(app)?;
            std::fs::create_dir_all(&dossier)?;
            // Mot de passe SMTP : gestionnaire d'identifiants de Windows ; coffre en mémoire pour
            // une base de test (ANVAYA_DATA_DIR en développement).
            let base_de_test = cfg!(debug_assertions) && std::env::var_os("ANVAYA_DATA_DIR").is_some();
            if let Err(e) = email::coffre::initialiser(base_de_test) {
                eprintln!("Coffre des mots de passe indisponible : {e}");
            }
            // Plusieurs sociétés (phase 14) : la dernière ouverte, sinon la principale (`anvaya.db`).
            let emplacements = societes::Emplacements { documents: dossier_documents(app, &dossier), dossier_donnees: dossier.clone() };
            let mut registre = societes::Registre::charger(&dossier);
            // Conformité anti-fraude : la clé qui signe le journal scellé (une par poste) et
            // l'opérateur, avant l'ouverture de toute base.
            conformite::cles::charger(&dossier);
            conformite::operateur::definir(registre.operateur.as_deref());
            // Langue de l'interface (docs/i18n.md) : avant tout message ou document, et avant la
            // création de la toute première base (celle du système au premier lancement). Une base
            // de test démarre en français, sauf langue imposée par ANVAYA_LANGUE_SYSTEME (e2e).
            let langue_systeme = move || {
                if base_de_test {
                    std::env::var("ANVAYA_LANGUE_SYSTEME").ok().and_then(|code| i18n::Langue::depuis_code(&code))
                } else {
                    i18n::langue_systeme()
                }
            };
            i18n::definir_langue_interface(societes::langue_de_demarrage(&emplacements, &mut registre, langue_systeme));
            let (entree, avertissement) = societes::societe_de_demarrage(&emplacements, &registre);
            let conn = societes::ouvrir_base(&emplacements.societe(&entree), entree.ouverte_le.is_some() || entree.id == societes::PRINCIPALE)?;
            societes::noter_ouverture(&mut registre, &entree.id, &conn);
            if let Err(e) = registre.enregistrer(&dossier) {
                eprintln!("Registre des sociétés : {e}");
            }
            let societe = emplacements.societe(registre.entree(&entree.id).unwrap_or(&entree));
            clippy::parametres::reprendre_ancienne_cle(&dossier, &dossier.join(BASE));
            let courante = societes::Courante::new(societe);

            app.manage(impression::commands::EtatImpression::new(courante.clone()));
            app.manage(email::commands::EtatEmail { courante: courante.clone() });
            let url_superpdp_override = if cfg!(debug_assertions) {
                std::env::var("ANVAYA_SUPERPDP_API_URL").ok().filter(|s| !s.trim().is_empty())
            } else {
                None
            };
            app.manage(pdp::commands::EtatPdp::nouveau(courante.clone(), url_superpdp_override));
            let url_api_override = if cfg!(debug_assertions) {
                std::env::var("ANVAYA_CLIPPY_API_URL").ok().filter(|s| !s.trim().is_empty())
            } else {
                None
            };
            app.manage(clippy::commands::EtatClippy {
                courante: courante.clone(),
                dossier_donnees: dossier.clone(),
                url_api_override,
            });
            app.manage(catalogue::import::EtatImport::default());
            app.manage(commun::adresses::EtatAdresses::default());
            app.manage(sauvegarde::EtatSauvegarde { dossier_donnees: dossier, courante: courante.clone() });
            app.manage(societes::commands::EtatSocietes::new(emplacements, avertissement));
            app.manage(db::Db::new(conn, courante));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            clippy::commands::lire_parametres_clippy,
            clippy::commands::enregistrer_parametres_clippy,
            clippy::commands::tester_clippy,
            clippy::commands::clippy_discuter,
            clippy::commands::lister_modeles_clippy,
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
            impression::commands::apercu_modele_impression,
            impression::commands::documents_apercu_modele,
            impression::modeles::lister_modeles_impression,
            impression::modeles::lire_modele_impression,
            impression::modeles::creer_modele_impression,
            impression::modeles::enregistrer_modele_impression,
            impression::modeles::archiver_modele_impression,
            impression::modeles::supprimer_modele_impression,
            impression::modeles::lire_charte_impression,
            impression::modeles::enregistrer_charte_impression,
            impression::modeles::ajouter_label_charte,
            impression::modeles::retirer_label_charte,
            impression::modeles::lire_choix_modele_impression,
            impression::modeles::choisir_modele_impression,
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
            ventes::commands::lire_tableau_de_bord,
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
            conformite::commands::etat_conformite,
            conformite::commands::verifier_conformite,
            conformite::commands::lister_journal_scelle,
            conformite::commands::definir_operateur,
            conformite::commands::totaux_periode,
            conformite::commands::generer_archive_fiscale,
            conformite::commands::lister_archives_fiscales,
            conformite::commands::verifier_archive_fiscale,
            conformite::commands::lister_exercices_sans_archive,
            conformite::commands::horodatage_etat,
            conformite::commands::definir_horodatage,
            conformite::commands::horodater_en_attente,
            conformite::commands::horodater_maintenant,
            conformite::commands::marquer_horodatage_informe,
            conformite::commands::declarer_societe_essai,
            conformite::commands::apercu_totaux_periode,
            conformite::commands::apercu_verification,
            conformite::commands::apercu_attestation,
            conformite::commands::apercu_attestation_volet2,
            conformite::commands::apercu_attestation_signee,
            sauvegarde::analyser_restauration,
            sauvegarde::lister_pieces_ecartees,
            reglements::commands::lister_reglements,
            reglements::commands::lire_reglement,
            reglements::commands::creer_reglement,
            reglements::commands::repartir_reglement,
            reglements::commands::corriger_reglement,
            reglements::commands::annuler_reglement,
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
            reglements::commands::annuler_remboursement,
            reglements::commands::releve_client,
            reglements::commands::situation_compte,
            reglements::commands::apercu_releve,
            reglements::commands::preparer_envoi_releve,
            reglements::commands::envoyer_releve,
            reglements::commands::balance_agee,
            reglements::commands::apercu_balance_agee,
            reglements::commands::lister_debiteurs,
            reglements::commands::apercu_debiteurs,
            #[cfg(debug_assertions)]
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
            configurateur::commands::debloquer_configuration,
            configurateur::commands::lire_code_configuration,
            catalogue::commands::apercu_operation_prix,
            catalogue::commands::creer_operation_prix,
            catalogue::commands::lister_operations_prix,
            catalogue::commands::lire_operation_prix,
            catalogue::commands::appliquer_operation_prix,
            catalogue::commands::annuler_operation_prix,
            configurateur::commands::preparer_lignes_codes,
            configurateur::commands::etat_publication_modele,
            configurateur::commands::publier_modele,
            configurateur::commands::republier_version_modele,
            configurateur::commands::annuler_version_modele,
            configurateur::commands::lister_cas_test,
            configurateur::commands::enregistrer_cas_test,
            configurateur::commands::supprimer_cas_test,
            configurateur::commands::accepter_prix_cas_test,
            configurateur::commands::lancer_cas_test,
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
            commun::textes::lire_textes_traduits,
            commun::textes::enregistrer_textes_traduits,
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
            i18n::commands::lire_langue_interface,
            i18n::commands::changer_langue_interface,
            societes::commands::lister_societes,
            societes::commands::societe_ouverte,
            societes::commands::ouvrir_societe,
            societes::commands::creer_societe,
            societes::commands::ajouter_societe_sauvegarde,
            societes::commands::retirer_societe,
            sauvegarde::gdrive::commands::gdrive_etat,
            sauvegarde::gdrive::commands::gdrive_enregistrer_config,
            sauvegarde::gdrive::commands::gdrive_connecter,
            sauvegarde::gdrive::commands::gdrive_deconnecter,
            sauvegarde::gdrive::commands::gdrive_sauvegarder,
            sauvegarde::gdrive::commands::gdrive_lister,
            sauvegarde::gdrive::commands::gdrive_restaurer,
            sauvegarde::gdrive::commands::gdrive_supprimer,
            sauvegarde::gdrive::commands::gdrive_generer_cle_chiffrement,
            sauvegarde::destinations::commands::destinations_lister,
            sauvegarde::destinations::commands::destination_enregistrer,
            sauvegarde::destinations::commands::destination_supprimer,
            sauvegarde::destinations::commands::destination_tester,
            sauvegarde::destinations::commands::destinations_envoyer_en_attente,
            sauvegarde::destinations::commands::destination_envoyer,
            sauvegarde::destinations::commands::destination_lister_distantes,
            sauvegarde::destinations::commands::destination_restaurer,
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
            achats::commands::lister_documents_achat,
            achats::commands::lire_document_achat,
            achats::commands::creer_document_achat,
            achats::commands::modifier_document_achat,
            achats::commands::supprimer_document_achat,
            achats::commands::changer_etat_document_achat,
            achats::commands::accepter_demande_prix,
            achats::commands::dupliquer_document_achat,
            achats::commands::preparer_ligne_achat,
            achats::commands::proposer_commandes_fournisseurs,
            achats::commands::creer_commandes_fournisseurs,
            achats::commands::commandes_du_document_vente,
            achats::commands::receptionner_commande,
            achats::commands::valider_reception,
            achats::commands::elements_a_recevoir,
            achats::commands::suivi_achats_vente,
            achats::commands::facturer_receptions,
            achats::commands::facturer_commande_fournisseur,
            achats::commands::enregistrer_facture_achat,
            achats::commands::crediter_facture_achat,
            achats::commands::mettre_a_jour_prix_achat,
            achats::commands::joindre_piece_achat,
            achats::commands::echeance_facture_achat,
            achats::commands::echeances_fournisseurs_ouvertes,
            achats::commands::avoirs_fournisseur_disponibles,
            achats::commands::payer_fournisseur,
            achats::commands::lister_paiements_fournisseurs,
            achats::commands::lire_paiement_fournisseur,
            achats::commands::supprimer_paiement_fournisseur,
            achats::commands::debiter_paiement_fournisseur,
            achats::commands::rembourser_avoir_fournisseur,
            achats::commands::compte_fournisseur,
            achats::commands::preparer_virement_sepa,
            achats::commands::lister_virements_sepa,
            achats::commands::lire_virement_sepa,
            achats::commands::enregistrer_fichier_virement,
            achats::commands::marquer_virement_exporte,
            achats::commands::supprimer_virement_sepa,
            achats::commands::apercu_document_achat,
            achats::commands::apercu_fichier_achat,
            achats::commands::preparer_envoi_achat,
            achats::commands::envoyer_document_achat,
            achats::commands::lister_envois_achat,
            pdp::commands::lister_a_transmettre_pdp,
            pdp::commands::actualiser_statuts_pdp,
            pdp::commands::synchroniser_factures_recues_pdp,
            pdp::commands::lister_factures_recues_pdp,
            pdp::commands::lire_facture_recue_pdp,
            pdp::commands::apercu_fichier_recu_pdp,
            pdp::commands::enregistrer_fichier_recu_pdp,
            pdp::commands::fournisseur_propose_pdp,
            pdp::commands::lier_fournisseur_recu_pdp,
            pdp::commands::enregistrer_facture_recue_pdp,
            pdp::commands::repondre_facture_recue_pdp,
            compta::commands::tableau_ecritures,
            compta::commands::lire_ecriture,
            compta::commands::ecritures_source,
            compta::commands::recalculer_compta,
            compta::commands::lire_parametres_compta,
            compta::commands::enregistrer_parametres_compta,
            compta::commands::referentiel_compta,
            compta::commands::creer_ecritures,
            compta::commands::modifier_ecriture,
            compta::commands::supprimer_ecriture,
            compta::commands::consultation_compte,
            compta::commands::grand_livre,
            compta::commands::balance_comptable,
            compta::commands::journal_centralisateur,
            compta::commands::detail_journal,
            compta::commands::apercu_etat_comptable,
            compta::commands::lettrage_compte,
            compta::commands::lettrer_lignes,
            compta::commands::delettrer_lignes,
            compta::commands::lettrer_par_montant,
            compta::commands::apercu_validation,
            compta::commands::valider_ecritures,
            compta::commands::concordance_compta,
            compta::commands::exercices_compta,
            compta::commands::creer_exercice_suivant,
            compta::commands::avertissement_restauration,
            compta::commands::derniere_validation_compta,
            compta::commands::analyser_releve,
            compta::commands::importer_releve,
            compta::commands::releves_banque,
            compta::commands::supprimer_releve,
            compta::commands::tableau_rapprochement,
            compta::commands::pointer_rapprochement,
            compta::commands::depointer_rapprochement,
            compta::commands::pointer_automatiquement,
            compta::commands::pointer_anterieures,
            compta::commands::pointer_operation,
            compta::commands::suggestion_releve,
            compta::commands::creer_ecriture_releve,
            compta::commands::creer_ecritures_connues,
            compta::commands::etat_rapprochement,
            compta::commands::apercu_etat_rapprochement,
            compta::commands::apercu_export_compta,
            compta::commands::exporter_compta,
            compta::commands::analyser_import_compta,
            compta::commands::importer_compta,
            compta::commands::echanges_comptables,
            compta::commands::annuler_import_compta,
            pdp::commands::lister_ereporting_pdp,
            pdp::commands::ereporting_document_pdp,
            pdp::commands::transmettre_ereporting_pdp,
            pdp::commands::enregistrer_regime_pdp,
            pdp::commands::apercu_ereporting_pdp,
            pdp::commands::lire_regime_pdp,
            pdp::commands::verifier_reception_pdp,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, evenement| {
            if let tauri::RunEvent::Exit = evenement {
                sauvegarde::sauvegarde_a_la_fermeture(app);
            }
        });
}
