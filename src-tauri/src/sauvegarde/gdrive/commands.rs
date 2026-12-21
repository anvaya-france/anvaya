use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};

use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use super::api;
use super::coffre::{self, PrefGdrive, SecretsGdrive};
use super::model::{ConfigGoogleDriveSaisie, EtatGoogleDrive, PointsAcces, SauvegardeDrive};
use super::oauth;
use crate::db::Db;
use crate::error::{AppError, Resultat};
use crate::sauvegarde::chiffrement;
use crate::sauvegarde::{EtatSauvegarde, dossier_sauvegardes, horodatage, restaurer_trace, sauvegarder_vers};

fn fichier_temp(dossier_donnees: &Path, etiquette: &str) -> PathBuf {
    let ts = oauth::maintenant_unix();
    dossier_donnees.join(format!(".gdrive-tmp-{etiquette}-{}-{ts}.sqlite", std::process::id()))
}

fn horodatage_iso_now() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

fn nom_distant_effectif(nom_base: &str, chiffrement_actif: bool) -> String {
    if !chiffrement_actif || chiffrement::est_nom_chiffre(nom_base) {
        return nom_base.to_string();
    }
    if let Some(sans_ext) = nom_base.strip_suffix(".sqlite") {
        format!("{sans_ext}{}", chiffrement::EXTENSION_CHIFFREE)
    } else {
        format!("{nom_base}.age")
    }
}

/// Envoie un fichier SQLite déjà généré sur Google Drive (utilisé par la commande manuelle et l'auto-sync).
/// Si le chiffrement Zéro-Connaissance est activé, le fichier est chiffré localement au format `age` avant l'envoi.
pub fn envoyer_copie_vers_drive(
    points: &PointsAcces,
    pref: &PrefGdrive,
    secrets: &SecretsGdrive,
    chemin_local: &Path,
    nom_distant: &str,
    nom_dossier: &str,
    delai_sec: u64,
) -> Resultat<(SauvegardeDrive, String, Option<SecretsGdrive>)> {
    let (client_id, _, _) = coffre::client_effectif(pref, secrets).ok_or_else(|| {
        AppError::validation(
            "googleDrive",
            crate::tr!("Configurez d'abord vos identifiants Google Cloud OAuth dans la section Google Drive."),
        )
    })?;

    let (chemin_a_envoyer, nom_final, tmp_chiffre) = if pref.chiffrement_actif {
        let phrase = secrets
            .phrase_chiffrement
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                AppError::validation(
                    "chiffrement",
                    crate::tr!("Le chiffrement Google Drive est activé mais aucune phrase secrète n'est enregistrée dans le coffre Windows."),
                )
            })?;
        let parent = chemin_local.parent().unwrap_or_else(|| Path::new("."));
        let tmp_enc = parent.join(format!(
            ".gdrive-enc-{}-{}.sqlite.age",
            std::process::id(),
            oauth::maintenant_unix()
        ));
        chiffrement::chiffrer_fichier(chemin_local, &tmp_enc, phrase)?;
        let nom_enc = nom_distant_effectif(nom_distant, true);
        (tmp_enc.clone(), nom_enc, Some(tmp_enc))
    } else {
        (chemin_local.to_path_buf(), nom_distant.to_string(), None)
    };

    let resultat = (|| {
        let agent = oauth::agent_http(delai_sec);
        let (token, secrets_maj) = oauth::obtenir_access_token_valide(&agent, points, &client_id, secrets)?;
        let folder_id = api::assurer_dossier(&agent, points, &token, pref.folder_id.as_deref(), nom_dossier)?;
        let creee = api::televerser_sauvegarde(&agent, points, &token, &folder_id, &chemin_a_envoyer, &nom_final)?;
        let _ = api::appliquer_rotation(&agent, points, &token, &folder_id, pref.conserver);
        Ok((creee, folder_id, secrets_maj))
    })();

    if let Some(tmp_enc) = tmp_chiffre {
        let _ = fs::remove_file(&tmp_enc);
    }
    resultat
}

/// Synchronisation best-effort après une sauvegarde automatique (ex. fermeture avec délai court).
pub fn synchroniser_auto_si_active(
    conn: &rusqlite::Connection,
    chemin_base: &Path,
    fichier_local: &Path,
    delai_sec: u64,
    nom_dossier: &str,
) {
    let Ok(mut pref) = coffre::lire_pref(conn) else { return };
    if !pref.auto_sync {
        return;
    }
    let Ok(secrets) = coffre::lire_secrets(chemin_base) else { return };
    if secrets.refresh_token.is_none() {
        return;
    }
    let nom_distant = fichier_local
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| format!("anvaya-{}.sqlite", oauth::maintenant_unix()));

    let points = PointsAcces::default();
    match envoyer_copie_vers_drive(&points, &pref, &secrets, fichier_local, &nom_distant, nom_dossier, delai_sec) {
        Ok((_, folder_id, secrets_maj)) => {
            if let Some(maj) = secrets_maj {
                let _ = coffre::ecrire_secrets(chemin_base, &maj);
            }
            pref.folder_id = Some(folder_id);
            pref.derniere_synchro = Some(horodatage_iso_now());
            let _ = coffre::ecrire_pref(conn, &pref);
        }
        Err(e) => {
            eprintln!("Synchronisation Google Drive ignorée : {e}");
        }
    }
}

/// État affiché : avec le nom du dossier Drive de la société ouverte.
fn etat_drive(pref: &PrefGdrive, secrets: &SecretsGdrive, etat: &EtatSauvegarde) -> EtatGoogleDrive {
    let mut resultat = coffre::construire_etat(pref, secrets);
    resultat.dossier_nom = etat.nom_dossier_drive();
    resultat
}

#[tauri::command]
pub async fn gdrive_etat(db: State<'_, Db>, etat: State<'_, EtatSauvegarde>) -> Resultat<EtatGoogleDrive> {
    let conn = db.connexion()?;
    let pref = coffre::lire_pref(&conn)?;
    let secrets = coffre::lire_secrets(&etat.chemin_base())?;
    Ok(etat_drive(&pref, &secrets, &etat))
}

#[tauri::command]
pub async fn gdrive_enregistrer_config(
    db: State<'_, Db>,
    etat: State<'_, EtatSauvegarde>,
    config: ConfigGoogleDriveSaisie,
) -> Resultat<EtatGoogleDrive> {
    let conn = db.connexion()?;
    let mut resultat = coffre::enregistrer_config(&conn, &etat.chemin_base(), &config)?;
    resultat.dossier_nom = etat.nom_dossier_drive();
    Ok(resultat)
}

#[tauri::command]
pub async fn gdrive_connecter(
    app: AppHandle,
    db: State<'_, Db>,
    etat: State<'_, EtatSauvegarde>,
) -> Resultat<EtatGoogleDrive> {
    let _operation = db.operation();
    let (mut pref, mut secrets) = {
        let conn = db.connexion()?;
        (coffre::lire_pref(&conn)?, coffre::lire_secrets(&etat.chemin_base())?)
    };
    let (client_id, client_secret, _) = coffre::client_effectif(&pref, &secrets).ok_or_else(|| {
        AppError::validation(
            "googleDrive",
            crate::tr!("Saisissez d'abord votre Client ID Google Cloud (type Application de bureau) pour connecter Google Drive."),
        )
    })?;

    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| AppError::base(crate::tr!("Impossible d'ouvrir le port local OAuth : {erreur}", erreur = e)))?;
    let port = listener
        .local_addr()
        .map_err(|e| AppError::base(crate::tr!("Adresse locale OAuth illisible : {erreur}", erreur = e)))?
        .port();
    let redirect_uri = format!("http://127.0.0.1:{port}/callback");
    let (verifier, challenge) = oauth::generer_pkce()?;
    let state = oauth::generer_state()?;
    let points = PointsAcces::default();
    let auth_url = oauth::construire_url_auth(&points, &client_id, &redirect_uri, &state, &challenge);

    app.opener()
        .open_url(&auth_url, None::<&str>)
        .map_err(|e| AppError::base(crate::tr!("Impossible d'ouvrir le navigateur système : {erreur}", erreur = e)))?;

    let client_id_bg = client_id.clone();
    let client_secret_bg = client_secret.clone();
    let nom_dossier = etat.nom_dossier_drive();
    let (jeton, profil, folder_id) = tauri::async_runtime::spawn_blocking(move || {
        let code = oauth::attendre_callback(listener, &state, oauth::TIMEOUT_OAUTH)?;
        let agent = oauth::agent_http(30);
        let jeton = oauth::echanger_code(
            &agent,
            &points,
            &client_id_bg,
            client_secret_bg.as_deref(),
            &code,
            &redirect_uri,
            &verifier,
        )?;
        let profil = api::lire_utilisateur(&agent, &points, &jeton.access_token).unwrap_or((None, None));
        let folder_id = api::assurer_dossier(&agent, &points, &jeton.access_token, None, &nom_dossier)?;
        Ok::<_, AppError>((jeton, profil, folder_id))
    })
    .await
    .map_err(|e| AppError::base(crate::tr!("Connexion Google Drive interrompue : {erreur}", erreur = e)))??;

    let refresh = jeton.refresh_token.or_else(|| secrets.refresh_token.clone()).ok_or_else(|| {
        AppError::validation(
            "googleDrive",
            crate::tr!("Google n'a pas renvoyé de jeton permanent (refresh_token). Révoquez l'accès dans votre compte Google puis réessayez."),
        )
    })?;
    secrets.refresh_token = Some(refresh);
    secrets.access_token = Some(jeton.access_token);
    secrets.expire_le = Some(oauth::maintenant_unix() + jeton.expires_in.unwrap_or(3600));

    pref.folder_id = Some(folder_id);
    pref.compte_nom = profil.0;
    pref.compte_email = profil.1;

    coffre::ecrire_secrets(&etat.chemin_base(), &secrets)?;
    let conn = db.connexion()?;
    coffre::ecrire_pref(&conn, &pref)?;
    Ok(etat_drive(&pref, &secrets, &etat))
}

#[tauri::command]
pub async fn gdrive_deconnecter(
    db: State<'_, Db>,
    etat: State<'_, EtatSauvegarde>,
) -> Resultat<EtatGoogleDrive> {
    let _operation = db.operation();
    let (mut pref, mut secrets) = {
        let conn = db.connexion()?;
        (coffre::lire_pref(&conn)?, coffre::lire_secrets(&etat.chemin_base())?)
    };
    let token_a_revoquer = secrets.refresh_token.clone().or_else(|| secrets.access_token.clone());

    secrets.refresh_token = None;
    secrets.access_token = None;
    secrets.expire_le = None;
    pref.folder_id = None;
    pref.compte_nom = None;
    pref.compte_email = None;

    coffre::ecrire_secrets(&etat.chemin_base(), &secrets)?;
    {
        let conn = db.connexion()?;
        coffre::ecrire_pref(&conn, &pref)?;
    }

    if let Some(tok) = token_a_revoquer {
        let _ = tauri::async_runtime::spawn_blocking(move || {
            let agent = oauth::agent_http(5);
            oauth::revoquer_jeton(&agent, &PointsAcces::default(), &tok);
        })
        .await;
    }

    Ok(etat_drive(&pref, &secrets, &etat))
}

#[tauri::command]
pub async fn gdrive_sauvegarder(
    db: State<'_, Db>,
    etat: State<'_, EtatSauvegarde>,
) -> Resultat<SauvegardeDrive> {
    let _operation = db.operation();
    let nom_dossier = etat.nom_dossier_drive();
    let tmp = fichier_temp(&etat.dossier_donnees, "upload");
    let (mut pref, secrets, nom_distant) = {
        let conn = db.connexion()?;
        let pref = coffre::lire_pref(&conn)?;
        let secrets = coffre::lire_secrets(&etat.chemin_base())?;
        let nom = format!("anvaya-{}.sqlite", horodatage(&conn)?);
        sauvegarder_vers(&conn, &tmp)?;
        (pref, secrets, nom)
    };

    let tmp_bg = tmp.clone();
    let pref_bg = pref.clone();
    let res = tauri::async_runtime::spawn_blocking(move || {
        let out = envoyer_copie_vers_drive(
            &PointsAcces::default(),
            &pref_bg,
            &secrets,
            &tmp_bg,
            &nom_distant,
            &nom_dossier,
            90,
        );
        let _ = fs::remove_file(&tmp_bg);
        out
    })
    .await
    .map_err(|e| {
        let _ = fs::remove_file(&tmp);
        AppError::base(crate::tr!("Sauvegarde Google Drive interrompue : {erreur}", erreur = e))
    })??;

    let (creee, folder_id, secrets_maj) = res;
    if let Some(maj) = secrets_maj {
        coffre::ecrire_secrets(&etat.chemin_base(), &maj)?;
    }
    pref.folder_id = Some(folder_id);
    pref.derniere_synchro = Some(horodatage_iso_now());
    let conn = db.connexion()?;
    coffre::ecrire_pref(&conn, &pref)?;
    Ok(creee)
}

#[tauri::command]
pub async fn gdrive_lister(
    db: State<'_, Db>,
    etat: State<'_, EtatSauvegarde>,
) -> Resultat<Vec<SauvegardeDrive>> {
    let _operation = db.operation();
    let nom_dossier = etat.nom_dossier_drive();
    let (mut pref, secrets) = {
        let conn = db.connexion()?;
        (coffre::lire_pref(&conn)?, coffre::lire_secrets(&etat.chemin_base())?)
    };
    let (client_id, _, _) = match coffre::client_effectif(&pref, &secrets) {
        Some(c) if secrets.refresh_token.is_some() => c,
        _ => return Ok(Vec::new()),
    };

    let folder_existant = pref.folder_id.clone();
    let (liste, folder_id, secrets_maj) = tauri::async_runtime::spawn_blocking(move || {
        let points = PointsAcces::default();
        let agent = oauth::agent_http(30);
        let (token, secrets_maj) =
            oauth::obtenir_access_token_valide(&agent, &points, &client_id, &secrets)?;
        let folder_id = api::assurer_dossier(&agent, &points, &token, folder_existant.as_deref(), &nom_dossier)?;
        let liste = api::lister_sauvegardes(&agent, &points, &token, &folder_id)?;
        Ok::<_, AppError>((liste, folder_id, secrets_maj))
    })
    .await
    .map_err(|e| AppError::base(crate::tr!("Lecture de Google Drive interrompue : {erreur}", erreur = e)))??;

    if let Some(maj) = secrets_maj {
        coffre::ecrire_secrets(&etat.chemin_base(), &maj)?;
    }
    if pref.folder_id.as_deref() != Some(&folder_id) {
        pref.folder_id = Some(folder_id);
        let conn = db.connexion()?;
        coffre::ecrire_pref(&conn, &pref)?;
    }
    Ok(liste)
}

#[tauri::command]
pub fn gdrive_generer_cle_chiffrement() -> Resultat<String> {
    chiffrement::generer_cle_recuperation()
}

#[tauri::command]
pub async fn gdrive_restaurer(
    db: State<'_, Db>,
    etat: State<'_, EtatSauvegarde>,
    file_id: String,
    phrase_secrete: Option<String>,
    motif: Option<String>,
) -> Resultat<String> {
    let _operation = db.operation();
    let (pref, secrets) = {
        let conn = db.connexion()?;
        (coffre::lire_pref(&conn)?, coffre::lire_secrets(&etat.chemin_base())?)
    };
    let (client_id, _, _) = coffre::client_effectif(&pref, &secrets).ok_or_else(|| {
        AppError::validation("googleDrive", crate::tr!("Compte Google Drive non configuré."))
    })?;
    let phrase_coffre = secrets.phrase_chiffrement.clone();

    let tmp = fichier_temp(&etat.dossier_donnees, "restore");
    let tmp_bg = tmp.clone();
    let secrets_maj = tauri::async_runtime::spawn_blocking(move || {
        let points = PointsAcces::default();
        let agent = oauth::agent_http(90);
        let (token, secrets_maj) =
            oauth::obtenir_access_token_valide(&agent, &points, &client_id, &secrets)?;
        api::telecharger_sauvegarde(&agent, &points, &token, &file_id, &tmp_bg)?;
        Ok::<_, AppError>(secrets_maj)
    })
    .await
    .map_err(|e| {
        let _ = fs::remove_file(&tmp);
        AppError::base(crate::tr!("Téléchargement Google Drive interrompu : {erreur}", erreur = e))
    })??;

    if let Some(maj) = secrets_maj {
        coffre::ecrire_secrets(&etat.chemin_base(), &maj)?;
    }

    let est_chiffre = match chiffrement::est_fichier_chiffre(&tmp) {
        Ok(b) => b,
        Err(e) => {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
    };

    let (chemin_a_restaurer, tmp_dechiffre) = if est_chiffre {
        let phrase = phrase_secrete
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| phrase_coffre.as_deref().map(str::trim).filter(|s| !s.is_empty()));
        let Some(phrase) = phrase else {
            let _ = fs::remove_file(&tmp);
            return Err(AppError::validation(
                "chiffrement",
                crate::tr!("Cette sauvegarde est chiffrée : saisissez votre phrase secrète ou clé de récupération pour la restaurer."),
            ));
        };
        let plain = fichier_temp(&etat.dossier_donnees, "restore-plain");
        let tmp_in = tmp.clone();
        let plain_bg = plain.clone();
        let phrase_bg = phrase.to_string();
        let res_dec = tauri::async_runtime::spawn_blocking(move || {
            chiffrement::dechiffrer_fichier(&tmp_in, &plain_bg, &phrase_bg)
        })
        .await
        .map_err(|e| AppError::base(crate::tr!("Déchiffrement interrompu : {erreur}", erreur = e)));

        if let Err(e) = res_dec.and_then(|r| r) {
            let _ = fs::remove_file(&tmp);
            let _ = fs::remove_file(&plain);
            return Err(e);
        }
        (plain.clone(), Some(plain))
    } else {
        (tmp.clone(), None)
    };

    let resultat = {
        let mut conn = db.connexion()?;
        let dossier = dossier_sauvegardes(&conn, &etat.sauvegardes_defaut());
        restaurer_trace(&mut conn, &chemin_a_restaurer, &dossier, motif.as_deref(), Some(&etat.chemin_base()))
    };
    let _ = fs::remove_file(&tmp);
    if let Some(plain) = tmp_dechiffre {
        let _ = fs::remove_file(&plain);
    }
    Ok(resultat?.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn gdrive_supprimer(
    db: State<'_, Db>,
    etat: State<'_, EtatSauvegarde>,
    file_id: String,
) -> Resultat<()> {
    let _operation = db.operation();
    let (pref, secrets) = {
        let conn = db.connexion()?;
        (coffre::lire_pref(&conn)?, coffre::lire_secrets(&etat.chemin_base())?)
    };
    let (client_id, _, _) = coffre::client_effectif(&pref, &secrets).ok_or_else(|| {
        AppError::validation("googleDrive", crate::tr!("Compte Google Drive non configuré."))
    })?;

    let secrets_maj = tauri::async_runtime::spawn_blocking(move || {
        let points = PointsAcces::default();
        let agent = oauth::agent_http(30);
        let (token, secrets_maj) =
            oauth::obtenir_access_token_valide(&agent, &points, &client_id, &secrets)?;
        api::supprimer_sauvegarde(&agent, &points, &token, &file_id)?;
        Ok::<_, AppError>(secrets_maj)
    })
    .await
    .map_err(|e| AppError::base(crate::tr!("Suppression Google Drive interrompue : {erreur}", erreur = e)))??;

    if let Some(maj) = secrets_maj {
        coffre::ecrire_secrets(&etat.chemin_base(), &maj)?;
    }
    Ok(())
}
