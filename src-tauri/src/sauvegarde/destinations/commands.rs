//! Commandes Tauri des destinations hors site. Le réseau se fait hors du verrou de la base.

use std::fs;

use tauri::State;

use super::model::{BilanEnvoi, EtatDestination, ResultatTest, SaisieDestination, SauvegardeDistante};
use super::transport::Reseau;
use crate::commun::hors_verrou;
use crate::db::Db;
use crate::error::{AppError, Resultat};
use crate::sauvegarde::{chiffrement, dossier_sauvegardes, restaurer_trace, sauvegarde_automatique, EtatSauvegarde};
use crate::tr;

fn introuvable() -> AppError {
    AppError::base(tr!("Destination introuvable."))
}

#[tauri::command]
pub async fn destinations_lister(db: State<'_, Db>, etat: State<'_, EtatSauvegarde>) -> Resultat<Vec<EtatDestination>> {
    super::etats(&*db.connexion()?, &etat.chemin_base())
}

#[tauri::command]
pub async fn destination_enregistrer(db: State<'_, Db>, etat: State<'_, EtatSauvegarde>, saisie: SaisieDestination) -> Resultat<EtatDestination> {
    super::enregistrer(&*db.connexion()?, &etat.chemin_base(), &saisie)
}

#[tauri::command]
pub async fn destination_supprimer(db: State<'_, Db>, etat: State<'_, EtatSauvegarde>, id: String) -> Resultat<()> {
    super::supprimer(&*db.connexion()?, &etat.chemin_base(), &id)
}

/// « Tester la connexion » avec la saisie en cours (rien n'est enregistré) : l'empreinte du
/// serveur est renvoyée pour que l'utilisateur la confirme.
#[tauri::command]
pub async fn destination_tester(db: State<'_, Db>, etat: State<'_, EtatSauvegarde>, saisie: SaisieDestination) -> Resultat<ResultatTest> {
    let chemin_base = etat.chemin_base();
    let (d, mut secrets) = {
        let conn = db.connexion()?;
        let existante = saisie.id.as_deref().and_then(|id| super::lire(&conn).ok()?.into_iter().find(|d| d.id == id));
        let d = super::depuis_saisie(&saisie, existante.as_ref(), true)?;
        (d.clone(), super::lire_secrets(&chemin_base, &d.id)?)
    };
    if let Some(m) = saisie.mot_de_passe.filter(|m| !m.is_empty()) {
        secrets.mot_de_passe = Some(m);
    }
    if let Some(p) = saisie.phrase_cle.filter(|p| !p.is_empty()) {
        secrets.phrase_cle = Some(p);
    }
    let societe = db.societe().nom.clone();
    let tmp = etat.dossier_donnees.clone();
    hors_verrou(move || super::tester(&Reseau, &d, &secrets, &societe, &tmp)).await?
}

/// Envoie ce qui attend, pour toutes les destinations (au démarrage, après une archive).
#[tauri::command]
pub async fn destinations_envoyer_en_attente(db: State<'_, Db>, etat: State<'_, EtatSauvegarde>) -> Resultat<BilanEnvoi> {
    envoyer(&db, &etat, None).await
}

/// « Envoyer maintenant » : une sauvegarde du moment (si la destination reçoit les sauvegardes),
/// puis tout ce qui attend pour cette destination.
#[tauri::command]
pub async fn destination_envoyer(db: State<'_, Db>, etat: State<'_, EtatSauvegarde>, id: String) -> Resultat<BilanEnvoi> {
    let _operation = db.operation();
    {
        let conn = db.connexion()?;
        let d = super::lire(&conn)?.into_iter().find(|d| d.id == id).ok_or_else(introuvable)?;
        if d.sauvegardes {
            let chemin = sauvegarde_automatique(&conn, &etat.sauvegardes_defaut())?;
            super::mettre_en_attente(&conn, &etat.chemin_base(), &chemin)?;
        }
    }
    envoyer(&db, &etat, Some(&id)).await
}

async fn envoyer(db: &State<'_, Db>, etat: &State<'_, EtatSauvegarde>, seulement: Option<&str>) -> Resultat<BilanEnvoi> {
    let chemin_base = etat.chemin_base();
    let envois = {
        let conn = db.connexion()?;
        let mut e = super::a_envoyer(&conn, &chemin_base)?;
        e.retain(|x| seulement.is_none_or(|id| x.destination.id == id));
        e
    };
    if envois.is_empty() {
        return Ok(BilanEnvoi::default());
    }
    let phrase = super::phrase_hors_site(&chemin_base);
    let societe = db.societe().nom.clone();
    let tmp = etat.dossier_donnees.clone();
    let resultats = hors_verrou(move || {
        envois.iter().map(|e| super::executer(&Reseau, e, phrase.as_deref(), &societe, &tmp, super::DELAI)).collect::<Vec<_>>()
    })
    .await?;
    super::noter(&*db.connexion()?, &resultats)
}

#[tauri::command]
pub async fn destination_lister_distantes(db: State<'_, Db>, etat: State<'_, EtatSauvegarde>, id: String) -> Resultat<Vec<SauvegardeDistante>> {
    let (d, s) = {
        let conn = db.connexion()?;
        let d = super::lire(&conn)?.into_iter().find(|d| d.id == id).ok_or_else(introuvable)?;
        let s = super::lire_secrets(&etat.chemin_base(), &d.id)?;
        (d, s)
    };
    let societe = db.societe().nom.clone();
    hors_verrou(move || super::lister_distantes(&Reseau, &d, &s, &societe)).await?
}

/// Restaure une sauvegarde de la destination : téléchargement, déchiffrement, puis la restauration
/// tracée habituelle (même société, motif si des pièces seraient écartées).
#[tauri::command]
pub async fn destination_restaurer(
    db: State<'_, Db>,
    etat: State<'_, EtatSauvegarde>,
    id: String,
    nom: String,
    phrase_secrete: Option<String>,
    motif: Option<String>,
) -> Resultat<String> {
    let _operation = db.operation();
    let chemin_base = etat.chemin_base();
    let (d, s) = {
        let conn = db.connexion()?;
        let d = super::lire(&conn)?.into_iter().find(|d| d.id == id).ok_or_else(introuvable)?;
        let s = super::lire_secrets(&chemin_base, &d.id)?;
        (d, s)
    };
    let societe = db.societe().nom.clone();
    let horodatage = chrono::Local::now().format("%Y%m%d%H%M%S");
    let tmp = etat.dossier_donnees.join(format!(".destination-restauration-{}-{horodatage}", std::process::id()));
    let tmp_bg = tmp.clone();
    let nom_bg = nom.clone();
    let telecharge = hors_verrou(move || super::telecharger(&Reseau, &d, &s, &societe, &nom_bg, &tmp_bg)).await?;
    if let Err(e) = telecharge {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    let nettoyer = |chemins: &[&std::path::Path]| {
        for c in chemins {
            let _ = fs::remove_file(c);
        }
    };
    let clair = etat.dossier_donnees.join(format!(".destination-restauration-clair-{}-{horodatage}.sqlite", std::process::id()));
    let a_restaurer = match chiffrement::est_fichier_chiffre(&tmp) {
        Ok(true) => {
            let phrase = phrase_secrete.map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).or_else(|| super::phrase_hors_site(&chemin_base));
            let Some(phrase) = phrase else {
                nettoyer(&[&tmp]);
                return Err(AppError::validation(
                    "chiffrement",
                    tr!("Cette sauvegarde est chiffrée : saisissez votre phrase secrète ou clé de récupération pour la restaurer."),
                ));
            };
            let (src, dst) = (tmp.clone(), clair.clone());
            if let Err(e) = hors_verrou(move || chiffrement::dechiffrer_fichier(&src, &dst, &phrase)).await.and_then(|r| r) {
                nettoyer(&[&tmp, &clair]);
                return Err(e);
            }
            clair.clone()
        }
        Ok(false) => tmp.clone(),
        Err(e) => {
            nettoyer(&[&tmp]);
            return Err(e);
        }
    };
    let resultat = {
        let mut conn = db.connexion()?;
        let dossier = dossier_sauvegardes(&conn, &etat.sauvegardes_defaut());
        restaurer_trace(&mut conn, &a_restaurer, &dossier, motif.as_deref(), Some(&chemin_base))
    };
    nettoyer(&[&tmp, &clair]);
    Ok(resultat?.to_string_lossy().into_owned())
}
