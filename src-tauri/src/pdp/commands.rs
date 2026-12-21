//! Commandes Tauri pour l'intégration PDP (Super PDP).
//! Tous les appels réseau sont exécutés hors du verrou SQLite via `commun::hors_verrou`.

use std::path::PathBuf;
use std::sync::Arc;

use tauri::State;

use super::envois;
use super::ereporting::{self, ElementEreporting, Regime, ResultatDeclaration, TableauEreporting};
use super::model::{
    ParametresPdp, PreparationEnvoiPdp, RapportValidationPdp, ResultatAnnuairePdp, ResultatTestPdp,
    SaisieParametresPdp, TransmissionPdp, extraire_siren,
};
use super::parametres;
use super::reception::{self, FactureRecue, FactureRecueResume, FournisseurPropose, ReceptionPdp, SaisieReponse};
use super::suivi::{self, ActualisationPdp, SuiviPlateforme};
use super::superpdp::{self, CacheJeton, PointsAccesSuperPdp};
use crate::commun::hors_verrou;
use crate::db::Db;
use crate::societes::Courante;
use crate::error::{AppError, Resultat};
use crate::tr;
use crate::ventes::repo;

pub struct EtatPdp {
    /// La société ouverte : le chemin de sa base distingue son secret Super PDP dans le coffre.
    pub courante: Courante,
    pub cache_jeton: Arc<CacheJeton>,
    pub points_acces: PointsAccesSuperPdp,
}

impl EtatPdp {
    pub fn chemin_base(&self) -> PathBuf {
        self.courante.chemin_base()
    }

    pub fn nouveau(courante: Courante, url_api_override: Option<String>) -> Self {
        let points_acces = match url_api_override {
            Some(url) => PointsAccesSuperPdp::avec_base(url),
            None => PointsAccesSuperPdp::default(),
        };
        Self {
            courante,
            cache_jeton: Arc::new(CacheJeton::default()),
            points_acces,
        }
    }
}

#[tauri::command]
pub async fn lire_parametres_pdp(db: State<'_, Db>, etat: State<'_, EtatPdp>) -> Resultat<ParametresPdp> {
    parametres::lire(&*db.connexion()?, &etat.chemin_base())
}

#[tauri::command]
pub async fn enregistrer_parametres_pdp(
    db: State<'_, Db>,
    etat: State<'_, EtatPdp>,
    saisie: SaisieParametresPdp,
) -> Resultat<ParametresPdp> {
    etat.cache_jeton.invalider();
    parametres::enregistrer(&*db.connexion()?, &etat.chemin_base(), saisie)
}

#[tauri::command]
pub async fn effacer_secret_pdp(db: State<'_, Db>, etat: State<'_, EtatPdp>) -> Resultat<ParametresPdp> {
    etat.cache_jeton.invalider();
    parametres::effacer_secret(&*db.connexion()?, &etat.chemin_base())
}

#[tauri::command]
pub async fn tester_connexion_pdp(db: State<'_, Db>, etat: State<'_, EtatPdp>) -> Resultat<ResultatTestPdp> {
    let _operation = db.operation();
    let (client_id, client_secret, siren_local) = {
        let conn = db.connexion()?;
        let (id, secret) = parametres::identifiants(&conn, &etat.chemin_base())?;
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
        None => Some(tr!(
            "Votre SIRET n'est pas encore renseigné dans Préférences › Société : impossible de vérifier la concordance avec Super PDP."
        )),
        Some(local) if local != &societe.siren => Some(tr!(
            "Le SIREN Super PDP ({siren_pdp}) diffère du SIREN de votre société ({local}). C'est normal en bac à sable avec une entreprise fictive, mais vérifiez avant toute mise en production.",
            siren_pdp = societe.siren,
            local = local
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
    envois::preparer(&*db.connexion()?, &etat.chemin_base(), document_id)
}

#[tauri::command]
pub async fn verifier_annuaire_pdp(
    db: State<'_, Db>,
    etat: State<'_, EtatPdp>,
    document_id: i64,
) -> Resultat<ResultatAnnuairePdp> {
    let _operation = db.operation();
    let (client_id, client_secret, siren) = {
        let conn = db.connexion()?;
        let (id, secret) = parametres::identifiants(&conn, &etat.chemin_base())?;
        let d = repo::lire(&conn, document_id)?;
        let siren = extraire_siren(d.client_siret.as_deref()).ok_or_else(|| {
            AppError::validation(
                "client",
                tr!("Le client n'a pas de SIRET/SIREN renseigné sur ce document : impossible d'interroger l'annuaire français."),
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
    let _operation = db.operation();
    let (client_id, client_secret, nom_fichier, octets) = {
        let conn = db.connexion()?;
        let (id, secret) = parametres::identifiants(&conn, &etat.chemin_base())?;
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
    let _operation = db.operation();
    let (client_id, client_secret, numero, type_doc, fichier, octets, env_connu, precontrole_off) = {
        let conn = db.connexion()?;
        refuser_si_essai(&conn)?;
        let (id, secret) = parametres::identifiants(&conn, &etat.chemin_base())?;
        let pref = parametres::lire_pref(&conn)?;
        let existantes = envois::lister(&conn, document_id)?;
        if envois::a_deja_transmission_active(&existantes) && !forcer_doublon.unwrap_or(false) {
            return Err(AppError::validation(
                "doublon",
                tr!("Ce document a déjà été transmis au PDP. Cochez la confirmation de renvoi si vous souhaitez réellement l'émettre à nouveau."),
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
    let _operation = db.operation();
    let (client_id, client_secret, invoice_id) = {
        let conn = db.connexion()?;
        let (id, secret) = parametres::identifiants(&conn, &etat.chemin_base())?;
        let t = envois::lire_une(&conn, transmission_id)?;
        let ext = t.identifiant_pdp.ok_or_else(|| {
            AppError::validation(
                "pdp",
                tr!("Cette tentative n'a pas d'identifiant Super PDP (échec avant dépôt) et ne peut pas être actualisée."),
            )
        })?;
        let invoice_id: i64 = ext.parse().map_err(|_| {
            AppError::base(tr!("Identifiant Super PDP inattendu : « {identifiant} ».", identifiant = ext))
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

/// Environnement du compte Super PDP vérifié ; le bac à sable par défaut, comme à l'envoi.
fn environnement(conn: &rusqlite::Connection) -> Resultat<String> {
    Ok(parametres::lire_pref(conn)?.societe.map(|s| s.environnement).unwrap_or_else(|| "sandbox".into()))
}

/// Comptabilité › États › « E-reporting » : ce qui est à déclarer entre ces deux jours.
#[tauri::command]
pub async fn lister_ereporting_pdp(db: State<'_, Db>, du: String, au: String) -> Resultat<TableauEreporting> {
    let conn = db.connexion()?;
    let environnement = environnement(&conn)?;
    ereporting::tableau(&conn, &environnement, &du, &au)
}

/// Fiche d'une facture : ses déclarations (transaction, paiements, statut « Encaissée »).
#[tauri::command]
pub async fn ereporting_document_pdp(db: State<'_, Db>, document_id: i64) -> Resultat<Vec<ElementEreporting>> {
    let conn = db.connexion()?;
    let environnement = environnement(&conn)?;
    ereporting::elements(&conn, &environnement, ereporting::Portee::Document(document_id))
}

/// « Transmettre » : un élément après l'autre, hors du verrou de la base ; chaque tentative est
/// gardée avec ses données. Un élément déjà transmis ne repart pas.
#[tauri::command]
pub async fn transmettre_ereporting_pdp(db: State<'_, Db>, etat: State<'_, EtatPdp>, cles: Vec<String>) -> Resultat<Vec<ResultatDeclaration>> {
    let _operation = db.operation();
    let (client_id, client_secret, environnement, envois) = {
        let conn = db.connexion()?;
        refuser_si_essai(&conn)?;
        let (id, secret) = parametres::identifiants(&conn, &etat.chemin_base())?;
        let environnement = environnement(&conn)?;
        let envois = ereporting::a_envoyer(&conn, &environnement, &cles)?;
        (id, secret, environnement, envois)
    };
    let points = etat.points_acces.clone();
    let cache = Arc::clone(&etat.cache_jeton);
    let resultats = hors_verrou(move || {
        envois
            .into_iter()
            .map(|e| {
                let r = superpdp::declarer(&points, &cache, &client_id, &client_secret, e.nature, &e.donnees).map_err(|x| x.to_string());
                (e, r)
            })
            .collect::<Vec<_>>()
    })
    .await?;
    let conn = db.connexion()?;
    resultats.iter().map(|(e, r)| ereporting::enregistrer(&conn, &environnement, e, r)).collect()
}

/// Régime de TVA déclaré : enregistré, puis transmis à Super PDP s'il est configuré (le
/// calendrier de l'e-reporting en dépend). `None` : seulement retransmettre (franchise).
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultatRegime {
    pub regime: Option<Regime>,
    /// Transmis à Super PDP.
    pub synchronise: bool,
    pub message: Option<String>,
}

#[tauri::command]
pub async fn enregistrer_regime_pdp(db: State<'_, Db>, etat: State<'_, EtatPdp>, regime: Option<Regime>) -> Resultat<ResultatRegime> {
    let _operation = db.operation();
    let (effectif, debits, identifiants) = {
        let conn = db.connexion()?;
        if let Some(r) = regime {
            ereporting::enregistrer_regime(&conn, r)?;
        }
        (ereporting::regime(&conn)?, ereporting::tva_sur_debits(&conn)?, parametres::identifiants(&conn, &etat.chemin_base()).ok())
    };
    let (Some(r), Some((client_id, client_secret))) = (effectif, identifiants) else {
        return Ok(ResultatRegime { regime: effectif, synchronise: false, message: None });
    };
    let points = etat.points_acces.clone();
    let cache = Arc::clone(&etat.cache_jeton);
    let envoi = hors_verrou(move || superpdp::appliquer_regime(&points, &cache, &client_id, &client_secret, r.superpdp(), debits)).await?;
    Ok(ResultatRegime { regime: effectif, synchronise: envoi.is_ok(), message: envoi.err().map(|e| e.to_string()) })
}

/// Préférences › Facture électronique : le régime de TVA déclaré et l'option sur les débits.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegimeActuel {
    pub regime: Option<Regime>,
    pub tva_sur_debits: bool,
}

#[tauri::command]
pub async fn lire_regime_pdp(db: State<'_, Db>) -> Resultat<RegimeActuel> {
    let conn = db.connexion()?;
    Ok(RegimeActuel { regime: ereporting::regime(&conn)?, tva_sur_debits: ereporting::tva_sur_debits(&conn)? })
}

/// Préférences › Facture électronique : l'adresse de réception de l'entreprise (0225:SIREN) est-elle
/// inscrite à l'annuaire ? Les factures des fournisseurs y arrivent ; elles se lisent sur le
/// portail Super PDP jusqu'à la phase 7.
#[tauri::command]
pub async fn verifier_reception_pdp(db: State<'_, Db>, etat: State<'_, EtatPdp>) -> Resultat<ResultatAnnuairePdp> {
    let _operation = db.operation();
    let (client_id, client_secret, siren) = {
        let conn = db.connexion()?;
        let (id, secret) = parametres::identifiants(&conn, &etat.chemin_base())?;
        let siren = parametres::siren_societe_locale(&conn)?
            .ok_or_else(|| AppError::validation("siret", tr!("Renseignez le SIRET de votre entreprise dans Préférences › Société.")))?;
        (id, secret, siren)
    };
    let points = etat.points_acces.clone();
    let cache = Arc::clone(&etat.cache_jeton);
    hors_verrou(move || superpdp::rechercher_annuaire(&points, &cache, &client_id, &client_secret, &siren)).await?
}

/// « Aperçu de la plateforme » : ce que Super PDP enverra pour la période de cette date (XML) ;
/// `role_code` : `SE` nos ventes (par défaut), `BY` nos achats à l'étranger (7E).
#[tauri::command]
pub async fn apercu_ereporting_pdp(db: State<'_, Db>, etat: State<'_, EtatPdp>, date: String, kind: String, role_code: Option<String>) -> Resultat<String> {
    let _operation = db.operation();
    let (client_id, client_secret) = parametres::identifiants(&*db.connexion()?, &etat.chemin_base())?;
    if kind != "transaction" && kind != "payment" {
        return Err(AppError::validation("kind", tr!("Aperçu : « transaction » ou « payment ».")));
    }
    let role = role_code.unwrap_or_else(|| "SE".into());
    if role != "SE" && role != "BY" {
        return Err(AppError::validation("roleCode", tr!("Aperçu : « SE » (ventes) ou « BY » (achats).")));
    }
    let points = etat.points_acces.clone();
    let cache = Arc::clone(&etat.cache_jeton);
    hors_verrou(move || superpdp::apercu_ereporting(&points, &cache, &client_id, &client_secret, &date, &kind, &role)).await?
}

/// Ventes › Suivi › « Factures à transmettre ».
#[tauri::command]
pub async fn lister_a_transmettre_pdp(db: State<'_, Db>) -> Resultat<SuiviPlateforme> {
    suivi::a_transmettre(&*db.connexion()?)
}

/// « Actualiser les statuts » : les événements de toutes les factures depuis le dernier lu, en un
/// appel (sans tâche de fond : seulement quand l'utilisateur ouvre ces écrans ou le demande).
#[tauri::command]
pub async fn actualiser_statuts_pdp(db: State<'_, Db>, etat: State<'_, EtatPdp>) -> Resultat<ActualisationPdp> {
    let _operation = db.operation();
    let (client_id, client_secret, environnement, curseur) = {
        let conn = db.connexion()?;
        let (id, secret) = parametres::identifiants(&conn, &etat.chemin_base())?;
        let environnement = environnement(&conn)?;
        let curseur = suivi::curseur(&conn, &id, &environnement)?;
        (id, secret, environnement, curseur)
    };
    let points = etat.points_acces.clone();
    let cache = Arc::clone(&etat.cache_jeton);
    let id = client_id.clone();
    let (evenements, dernier) = hors_verrou(move || superpdp::evenements_depuis(&points, &cache, &id, &client_secret, curseur)).await??;
    let nombre = evenements.len();
    let applique = {
        let mut conn = db.connexion()?;
        let applique = suivi::appliquer_evenements(&mut conn, &environnement, evenements)?;
        if let Some(dernier) = dernier.filter(|d| Some(*d) != curseur) {
            suivi::memoriser_curseur(&conn, &client_id, &environnement, dernier)?;
        }
        applique
    };
    // Un événement d'une facture inconnue : une facture reçue pas encore lue (7E).
    let recues = if applique.inconnues.is_empty() { None } else { Some(synchroniser_recues(&db, &etat).await?) };
    Ok(ActualisationPdp { evenements: nombre, changements: applique.changements, recues })
}

// ---------------------------------------------------------------------------
// Factures reçues des fournisseurs (7E)
// ---------------------------------------------------------------------------

/// Lit les nouvelles factures reçues (données, événements) après le curseur, télécharge le fichier
/// d'origine et son rendu PDF des nouvelles, hors du verrou, puis les garde.
async fn synchroniser_recues(db: &Db, etat: &EtatPdp) -> Resultat<ReceptionPdp> {
    let _operation = db.operation();
    let (client_id, client_secret, environnement, curseur) = {
        let conn = db.connexion()?;
        let (id, secret) = parametres::identifiants(&conn, &etat.chemin_base())?;
        let environnement = environnement(&conn)?;
        let curseur = reception::curseur(&conn, &id, &environnement)?;
        (id, secret, environnement, curseur)
    };
    let (points, cache, id, secret) = (etat.points_acces.clone(), Arc::clone(&etat.cache_jeton), client_id.clone(), client_secret.clone());
    let (factures, dernier) = hors_verrou(move || superpdp::factures_recues(&points, &cache, &id, &secret, curseur)).await??;
    let ids: Vec<i64> = factures.iter().map(|f| f.id).collect();
    let connues = reception::connues(&*db.connexion()?, &environnement, &ids)?;
    let (points, cache, id) = (etat.points_acces.clone(), Arc::clone(&etat.cache_jeton), client_id.clone());
    let a_importer = hors_verrou(move || reception::telecharger_fichiers(&points, &cache, &id, &client_secret, factures, &connues)).await??;
    let mut conn = db.connexion()?;
    let resultat = reception::importer(&mut conn, &environnement, a_importer)?;
    if let Some(dernier) = dernier.filter(|d| Some(*d) != curseur) {
        reception::memoriser_curseur(&conn, &client_id, &environnement, dernier)?;
    }
    Ok(resultat)
}

/// Achats › Documents › Factures reçues › « Actualiser » (et à l'ouverture des pages d'achat).
#[tauri::command]
pub async fn synchroniser_factures_recues_pdp(db: State<'_, Db>, etat: State<'_, EtatPdp>) -> Resultat<ReceptionPdp> {
    let _operation = db.operation();
    synchroniser_recues(&db, &etat).await
}

#[tauri::command]
pub async fn lister_factures_recues_pdp(db: State<'_, Db>) -> Resultat<Vec<FactureRecueResume>> {
    let conn = db.connexion()?;
    let environnement = environnement(&conn)?;
    reception::lister(&conn, &environnement)
}

#[tauri::command]
pub async fn lire_facture_recue_pdp(db: State<'_, Db>, id: i64) -> Resultat<FactureRecue> {
    let conn = db.connexion()?;
    let environnement = environnement(&conn)?;
    reception::lire(&conn, id, &environnement)
}

/// Le rendu PDF (ou le fichier d'origine) d'une facture reçue, pour l'afficher.
#[tauri::command]
pub async fn apercu_fichier_recu_pdp(
    db: State<'_, Db>,
    etat: State<'_, crate::impression::commands::EtatImpression>,
    fichier_id: i64,
) -> Resultat<crate::impression::commands::Apercu> {
    let (nom, mime, octets) = reception::fichier(&*db.connexion()?, fichier_id)?;
    let extension = if mime == "application/pdf" { "pdf" } else { "xml" };
    Ok(crate::impression::commands::Apercu { jeton: etat.garder_fichier(fichier_id, octets, extension), nom, fige: true, avertissements: Vec::new() })
}

/// « Enregistrer le fichier » d'une facture reçue là où l'utilisateur l'a choisi.
#[tauri::command]
pub async fn enregistrer_fichier_recu_pdp(db: State<'_, Db>, fichier_id: i64, chemin: String) -> Resultat<()> {
    let (_, _, octets) = reception::fichier(&*db.connexion()?, fichier_id)?;
    std::fs::write(&chemin, octets).map_err(|e| AppError::base(tr!("Écriture de « {chemin} » impossible : {e}", chemin = chemin, e = e)))
}

/// « Créer le fournisseur » : sa fiche préremplie d'après la facture reçue.
#[tauri::command]
pub async fn fournisseur_propose_pdp(db: State<'_, Db>, id: i64) -> Resultat<FournisseurPropose> {
    reception::fournisseur_propose(&*db.connexion()?, id)
}

/// Le fournisseur créé (ou choisi) pour une facture reçue.
#[tauri::command]
pub async fn lier_fournisseur_recu_pdp(db: State<'_, Db>, id: i64, fournisseur_id: i64) -> Resultat<FactureRecue> {
    let mut conn = db.connexion()?;
    reception::lier_fournisseur(&mut conn, id, fournisseur_id)?;
    let environnement = environnement(&conn)?;
    reception::lire(&conn, id, &environnement)
}

/// « Enregistrer la facture d'achat » : la facture fournisseur préremplie, en brouillon.
#[tauri::command]
pub async fn enregistrer_facture_recue_pdp(db: State<'_, Db>, id: i64) -> Resultat<crate::achats::model::DocumentAchat> {
    reception::enregistrer_facture_achat(&mut *db.connexion()?, id)
}

/// Approuver, mettre en litige, refuser, signaler le paiement : envoyé à la plateforme sur ce seul clic.
#[tauri::command]
pub async fn repondre_facture_recue_pdp(db: State<'_, Db>, etat: State<'_, EtatPdp>, id: i64, saisie: SaisieReponse) -> Resultat<FactureRecue> {
    let _operation = db.operation();
    let (client_id, client_secret, corps) = {
        let conn = db.connexion()?;
        let environnement = environnement(&conn)?;
        let (_, corps) = reception::preparer_reponse(&conn, id, &environnement, &saisie)?;
        let (client_id, client_secret) = parametres::identifiants(&conn, &etat.chemin_base())?;
        (client_id, client_secret, corps)
    };
    let (points, cache) = (etat.points_acces.clone(), Arc::clone(&etat.cache_jeton));
    let evenement = hors_verrou(move || superpdp::creer_evenement(&points, &cache, &client_id, &client_secret, &corps)).await??;
    let mut conn = db.connexion()?;
    reception::memoriser_reponse(&mut conn, id, &saisie, evenement)?;
    let environnement = environnement(&conn)?;
    reception::lire(&conn, id, &environnement)
}

/// Une société d'essai (conformité, « mode école ») n'envoie rien à la plateforme.
fn refuser_si_essai(conn: &rusqlite::Connection) -> Resultat<()> {
    if crate::conformite::scellement::essai(conn)? {
        return Err(crate::error::AppError::validation(
            "essai",
            crate::tr!("Société d'essai : rien n'est envoyé à la plateforme de facturation électronique."),
        ));
    }
    Ok(())
}
