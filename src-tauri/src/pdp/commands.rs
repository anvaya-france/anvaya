//! Commandes Tauri pour l'intégration PDP (Super PDP).
//! Tous les appels réseau sont exécutés hors du verrou SQLite via `commun::hors_verrou`.

use std::path::PathBuf;
use std::sync::Arc;

use tauri::State;

use super::envois;
use super::model::{
    ParametresPdp, PreparationEnvoiPdp, RapportValidationPdp, ResultatAnnuairePdp, ResultatTestPdp,
    SaisieParametresPdp, TransmissionPdp, extraire_siren,
};
use super::parametres;
use super::superpdp::{self, CacheJeton, PointsAccesSuperPdp};
use crate::commun::hors_verrou;
use crate::db::Db;
use crate::error::{AppError, Resultat};
use crate::ventes::repo;

pub struct EtatPdp {
    pub chemin_base: PathBuf,
    pub cache_jeton: Arc<CacheJeton>,
    pub points_acces: PointsAccesSuperPdp,
}

impl EtatPdp {
    pub fn nouveau(chemin_base: PathBuf, url_api_override: Option<String>) -> Self {
        let points_acces = match url_api_override {
            Some(url) => PointsAccesSuperPdp::avec_base(url),
            None => PointsAccesSuperPdp::default(),
        };
        Self {
            chemin_base,
            cache_jeton: Arc::new(CacheJeton::default()),
            points_acces,
        }
    }
}

#[tauri::command]
pub async fn lire_parametres_pdp(db: State<'_, Db>, etat: State<'_, EtatPdp>) -> Resultat<ParametresPdp> {
    parametres::lire(&*db.connexion()?, &etat.chemin_base)
}

#[tauri::command]
pub async fn enregistrer_parametres_pdp(
    db: State<'_, Db>,
    etat: State<'_, EtatPdp>,
    saisie: SaisieParametresPdp,
) -> Resultat<ParametresPdp> {
    etat.cache_jeton.invalider();
    parametres::enregistrer(&*db.connexion()?, &etat.chemin_base, saisie)
}

#[tauri::command]
pub async fn effacer_secret_pdp(db: State<'_, Db>, etat: State<'_, EtatPdp>) -> Resultat<ParametresPdp> {
    etat.cache_jeton.invalider();
    parametres::effacer_secret(&*db.connexion()?, &etat.chemin_base)
}

#[tauri::command]
pub async fn tester_connexion_pdp(db: State<'_, Db>, etat: State<'_, EtatPdp>) -> Resultat<ResultatTestPdp> {
    let (client_id, client_secret, siren_local) = {
        let conn = db.connexion()?;
        let (id, secret) = parametres::identifiants(&conn, &etat.chemin_base)?;
        let siren = parametres::siren_societe_locale(&conn)?;
        (id, secret, siren)
    };

    let points = etat.points_acces.clone();
    let cache = Arc::clone(&etat.cache_jeton);
    // Force un contrôle frais des identifiants.
    cache.invalider();
    let societe = hors_verrou(move || superpdp::societe_courante(&points, &cache, &client_id, &client_secret)).await??;

    {
        let conn = db.connexion()?;
        parametres::enregistrer_societe_verifiee(&conn, societe.clone())?;
    }

    let siren_concordant = siren_local.as_deref().is_some_and(|s| s == societe.siren);
    let avertissement = match &siren_local {
        None => Some(
            "Votre SIRET n'est pas encore renseigné dans Préférences › Société : impossible de vérifier la concordance avec Super PDP."
                .to_string(),
        ),
        Some(local) if local != &societe.siren => Some(format!(
            "Le SIREN Super PDP ({}) diffère du SIREN de votre société ({local}). C'est normal en bac à sable avec une entreprise fictive, mais vérifiez avant toute mise en production.",
            societe.siren
        )),
        _ => None,
    };

    Ok(ResultatTestPdp {
        societe,
        siren_local,
        siren_concordant,
        avertissement,
    })
}

#[tauri::command]
pub async fn preparer_envoi_pdp(
    db: State<'_, Db>,
    etat: State<'_, EtatPdp>,
    document_id: i64,
) -> Resultat<PreparationEnvoiPdp> {
    envois::preparer(&*db.connexion()?, &etat.chemin_base, document_id)
}

#[tauri::command]
pub async fn verifier_annuaire_pdp(
    db: State<'_, Db>,
    etat: State<'_, EtatPdp>,
    document_id: i64,
) -> Resultat<ResultatAnnuairePdp> {
    let (client_id, client_secret, siren) = {
        let conn = db.connexion()?;
        let (id, secret) = parametres::identifiants(&conn, &etat.chemin_base)?;
        let d = repo::lire(&conn, document_id)?;
        let siren = extraire_siren(d.client_siret.as_deref()).ok_or_else(|| {
            AppError::validation(
                "client",
                "Le client n'a pas de SIRET/SIREN renseigné sur ce document : impossible d'interroger l'annuaire français.",
            )
        })?;
        (id, secret, siren)
    };
    let points = etat.points_acces.clone();
    let cache = Arc::clone(&etat.cache_jeton);
    hors_verrou(move || superpdp::rechercher_annuaire(&points, &cache, &client_id, &client_secret, &siren)).await?
}

#[tauri::command]
pub async fn valider_facturx_pdp(
    db: State<'_, Db>,
    etat: State<'_, EtatPdp>,
    document_id: i64,
) -> Resultat<RapportValidationPdp> {
    let (client_id, client_secret, nom_fichier, octets) = {
        let conn = db.connexion()?;
        let (id, secret) = parametres::identifiants(&conn, &etat.chemin_base)?;
        let (_, _, fichier, octets) = envois::charger_facturx_fige(&conn, document_id)?;
        (id, secret, fichier.nom_fichier, octets)
    };
    let points = etat.points_acces.clone();
    let cache = Arc::clone(&etat.cache_jeton);
    hors_verrou(move || superpdp::valider_facturx(&points, &cache, &client_id, &client_secret, &nom_fichier, &octets)).await?
}

#[tauri::command]
pub async fn envoyer_document_pdp(
    db: State<'_, Db>,
    etat: State<'_, EtatPdp>,
    document_id: i64,
    forcer_doublon: Option<bool>,
    desactiver_precontrole: Option<bool>,
) -> Resultat<TransmissionPdp> {
    let (client_id, client_secret, numero, type_doc, fichier, octets, env_connu, precontrole_off) = {
        let conn = db.connexion()?;
        let (id, secret) = parametres::identifiants(&conn, &etat.chemin_base)?;
        let pref = parametres::lire_pref(&conn)?;
        let existantes = envois::lister(&conn, document_id)?;
        if envois::a_deja_transmission_active(&existantes) && !forcer_doublon.unwrap_or(false) {
            return Err(AppError::validation(
                "doublon",
                "Ce document a déjà été transmis au PDP. Cochez la confirmation de renvoi si vous souhaitez réellement l'émettre à nouveau.",
            ));
        }
        let (numero, type_doc, fichier, octets) = envois::charger_facturx_fige(&conn, document_id)?;
        let env_connu = pref.societe.as_ref().map(|s| s.environnement.clone());
        let precontrole_off = desactiver_precontrole.unwrap_or(pref.desactiver_precontrole);
        (id, secret, numero, type_doc, fichier, octets, env_connu, precontrole_off)
    };

    let ref_ext = envois::reference_externe(document_id, &numero);
    let points = etat.points_acces.clone();
    let cache = Arc::clone(&etat.cache_jeton);
    let ref_ext_req = ref_ext.clone();
    let detecter_env = env_connu.is_none();
    let (resultat, societe_decouverte) = hors_verrou(move || {
        // Si l'environnement n'est pas encore connu (l'utilisateur n'a pas cliqué « Tester »), on le détecte une fois.
        let soc = if detecter_env {
            superpdp::societe_courante(&points, &cache, &client_id, &client_secret).ok()
        } else {
            None
        };
        let res = superpdp::envoyer_facturx(
            &points,
            &cache,
            &client_id,
            &client_secret,
            &octets,
            &ref_ext_req,
            precontrole_off,
        );
        (res, soc)
    })
    .await?;

    let env = societe_decouverte
        .as_ref()
        .map(|s| s.environnement.clone())
        .or(env_connu)
        .unwrap_or_else(|| "sandbox".to_string());

    let mut conn = db.connexion()?;
    if let Some(soc) = societe_decouverte {
        let _ = parametres::enregistrer_societe_verifiee(&conn, soc);
    }

    match resultat {
        Ok(creee) => envois::enregistrer_succes(&mut conn, document_id, type_doc, fichier.id, &env, &ref_ext, &creee),
        Err(err) => {
            let _ = envois::enregistrer_echec(&mut conn, document_id, fichier.id, &env, &ref_ext, &err.to_string());
            Err(err)
        }
    }
}

#[tauri::command]
pub async fn actualiser_statut_pdp(
    db: State<'_, Db>,
    etat: State<'_, EtatPdp>,
    transmission_id: i64,
) -> Resultat<TransmissionPdp> {
    let (client_id, client_secret, invoice_id) = {
        let conn = db.connexion()?;
        let (id, secret) = parametres::identifiants(&conn, &etat.chemin_base)?;
        let t = envois::lire_une(&conn, transmission_id)?;
        let ext = t.identifiant_pdp.ok_or_else(|| {
            AppError::validation(
                "pdp",
                "Cette tentative n'a pas d'identifiant Super PDP (échec avant dépôt) et ne peut pas être actualisée.",
            )
        })?;
        let invoice_id: i64 = ext.parse().map_err(|_| {
            AppError::base(format!("Identifiant Super PDP inattendu : « {ext} »."))
        })?;
        (id, secret, invoice_id)
    };

    let points = etat.points_acces.clone();
    let cache = Arc::clone(&etat.cache_jeton);
    let evenements = hors_verrou(move || {
        superpdp::lister_evenements(&points, &cache, &client_id, &client_secret, invoice_id)
    })
    .await??;

    let conn = db.connexion()?;
    envois::mettre_a_jour_evenements(&conn, transmission_id, &evenements)
}

#[tauri::command]
pub async fn lister_transmissions_pdp(db: State<'_, Db>, document_id: i64) -> Resultat<Vec<TransmissionPdp>> {
    envois::lister(&*db.connexion()?, document_id)
}
