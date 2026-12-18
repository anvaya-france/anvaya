//! Réglages PDP (Super PDP) : données non sensibles dans la table `preferences` (`pdp.superpdp`)
//! et `client_secret` exclusivement dans le gestionnaire d'identifiants de Windows (`email::coffre`).

use std::path::Path;

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::model::{
    FOURNISSEUR_SUPERPDP, InfosSocietePdp, ParametresPdp, SaisieParametresPdp, extraire_siren,
};
use crate::commun::saisie::texte;
use crate::email::coffre;
use crate::error::{AppError, Resultat};
use crate::impression::fichiers::empreinte;
use crate::commun::preferences;

pub const CLE_PREFERENCE_PDP: &str = "pdp.superpdp";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrefPdp {
    #[serde(default = "fournisseur_defaut")]
    pub fournisseur: String,
    pub client_id: Option<String>,
    #[serde(default)]
    pub desactiver_precontrole: bool,
    pub societe: Option<InfosSocietePdp>,
}

fn fournisseur_defaut() -> String {
    FOURNISSEUR_SUPERPDP.to_string()
}

/// Clé du coffre Windows isolée par fichier de base de données (une base de test ne partage
/// jamais ses identifiants avec la base réelle).
pub fn cle_coffre_secret(chemin_base: &Path) -> String {
    let base = empreinte(chemin_base.to_string_lossy().as_bytes());
    format!("superpdp:secret#{}", &base[..8])
}

pub fn lire_pref(conn: &Connection) -> Resultat<PrefPdp> {
    let mut pref = match preferences::lire(conn, CLE_PREFERENCE_PDP)? {
        Some(v) => serde_json::from_value::<PrefPdp>(v).unwrap_or_default(),
        None => PrefPdp::default(),
    };
    if pref.fournisseur.trim().is_empty() {
        pref.fournisseur = FOURNISSEUR_SUPERPDP.to_string();
    }
    Ok(pref)
}

pub fn ecrire_pref(conn: &Connection, pref: &PrefPdp) -> Resultat<()> {
    let v = serde_json::to_value(pref)
        .map_err(|e| AppError::base(crate::tr!("Sérialisation des réglages PDP : {e}", e = e)))?;
    preferences::ecrire(conn, CLE_PREFERENCE_PDP, &v)
}

pub fn lire_secret(chemin_base: &Path) -> Resultat<Option<String>> {
    Ok(coffre::lire(&cle_coffre_secret(chemin_base))?.filter(|s| !s.trim().is_empty()))
}

pub fn ecrire_secret(chemin_base: &Path, secret: &str) -> Resultat<()> {
    let propre = secret.trim();
    if propre.is_empty() {
        coffre::effacer(&cle_coffre_secret(chemin_base))
    } else {
        coffre::ecrire(&cle_coffre_secret(chemin_base), propre)
    }
}

pub fn effacer_secret(conn: &Connection, chemin_base: &Path) -> Resultat<ParametresPdp> {
    coffre::effacer(&cle_coffre_secret(chemin_base))?;
    let mut pref = lire_pref(conn)?;
    pref.societe = None;
    ecrire_pref(conn, &pref)?;
    lire(conn, chemin_base)
}

pub fn siren_societe_locale(conn: &Connection) -> Resultat<Option<String>> {
    let siret: Option<String> = conn
        .query_row("SELECT siret FROM societe WHERE id = 1", [], |r| r.get(0))
        .optional()?
        .flatten();
    Ok(extraire_siren(siret.as_deref()))
}

pub fn lire(conn: &Connection, chemin_base: &Path) -> Resultat<ParametresPdp> {
    let pref = lire_pref(conn)?;
    let secret_enregistre = lire_secret(chemin_base)?.is_some();
    let client_id = texte(pref.client_id);
    let configure = client_id.is_some() && secret_enregistre;
    let siren_local = siren_societe_locale(conn)?;
    Ok(ParametresPdp {
        fournisseur: pref.fournisseur,
        client_id,
        secret_enregistre,
        configure,
        desactiver_precontrole: pref.desactiver_precontrole,
        societe: pref.societe,
        siren_local,
    })
}

pub fn enregistrer(
    conn: &Connection,
    chemin_base: &Path,
    saisie: SaisieParametresPdp,
) -> Resultat<ParametresPdp> {
    let mut pref = lire_pref(conn)?;
    let nouveau_client_id = texte(saisie.client_id);
    let nouveau_secret = texte(saisie.client_secret);

    if nouveau_secret.is_some() && nouveau_client_id.is_none() {
        return Err(AppError::validation(
            "clientId",
            crate::tr!("Indiquez le Client ID de votre application Super PDP."),
        ));
    }

    let client_change = pref.client_id != nouveau_client_id;
    pref.fournisseur = FOURNISSEUR_SUPERPDP.to_string();
    pref.client_id = nouveau_client_id;
    pref.desactiver_precontrole = saisie.desactiver_precontrole;

    if let Some(secret) = nouveau_secret {
        ecrire_secret(chemin_base, &secret)?;
        pref.societe = None;
    } else if client_change || pref.client_id.is_none() {
        pref.societe = None;
    }

    ecrire_pref(conn, &pref)?;
    lire(conn, chemin_base)
}

pub fn enregistrer_societe_verifiee(conn: &Connection, societe: InfosSocietePdp) -> Resultat<()> {
    let mut pref = lire_pref(conn)?;
    pref.societe = Some(societe);
    ecrire_pref(conn, &pref)
}

/// Retourne `(client_id, client_secret)` prêts pour OAuth 2.1, ou une erreur de validation claire.
pub fn identifiants(conn: &Connection, chemin_base: &Path) -> Resultat<(String, String)> {
    let pref = lire_pref(conn)?;
    let client_id = texte(pref.client_id).ok_or_else(|| {
        AppError::validation(
            "pdp",
            crate::tr!("Super PDP n'est pas configuré : renseignez votre Client ID dans Préférences › Facture électronique."),
        )
    })?;
    let client_secret = lire_secret(chemin_base)?.ok_or_else(|| {
        AppError::validation(
            "pdp",
            crate::tr!("Le Client Secret Super PDP est manquant : saisissez-le dans Préférences › Facture électronique."),
        )
    })?;
    Ok((client_id, client_secret))
}
