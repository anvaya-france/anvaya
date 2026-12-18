//! Commandes Tauri des relances.

use serde::Serialize;
use tauri::State;

use super::model::{DemandeRelance, Proposition, RelanceDetail, RelanceResume, ReglagesRelances, ResultatRelance, SaisieSuiviEcheance, SuspensionClient};
use super::{lettres, parametres, propositions, repo};
use crate::commun::hors_verrou;
use crate::db::Db;
use crate::email::commands::EtatEmail;
use crate::email::envoi;
use crate::error::{AppError, Resultat};
use crate::impression::commands::{copier_piece_si_demande, Apercu, EtatImpression};
use crate::impression::pieces::TypePiece;
use crate::ventes::repo::aujourd_hui;

#[derive(Debug, Serialize)]
pub struct Variable {
    pub nom: &'static str,
    pub description: String,
}

#[tauri::command]
pub async fn variables_relances() -> Resultat<Vec<Variable>> {
    Ok(parametres::variables().into_iter().map(|(nom, description)| Variable { nom, description }).collect())
}

#[tauri::command]
pub async fn lire_reglages_relances(db: State<'_, Db>) -> Resultat<ReglagesRelances> {
    parametres::lire_reglages(&*db.connexion()?)
}

#[tauri::command]
pub async fn enregistrer_reglages_relances(db: State<'_, Db>, reglages: ReglagesRelances) -> Resultat<ReglagesRelances> {
    parametres::enregistrer(&mut *db.connexion()?, reglages)
}

/// Relances à faire aujourd'hui (délais atteints).
#[tauri::command]
pub async fn relances_a_faire(db: State<'_, Db>) -> Resultat<Vec<Proposition>> {
    propositions::a_faire(&*db.connexion()?, &aujourd_hui())
}

/// Relance d'un client à la demande, au niveau choisi (ou au niveau suivant).
#[tauri::command]
pub async fn proposition_relance(db: State<'_, Db>, client_id: i64, niveau: Option<i64>) -> Resultat<Proposition> {
    propositions::pour_client(&*db.connexion()?, &aujourd_hui(), client_id, niveau)
}

/// Aperçu de la lettre d'une relance proposée (sans numéro, rien n'est enregistré).
#[tauri::command]
pub async fn apercu_proposition_relance(db: State<'_, Db>, etat: State<'_, EtatImpression>, client_id: i64, niveau: i64) -> Resultat<Apercu> {
    let conn = db.connexion()?;
    let jour = aujourd_hui();
    let prop = propositions::pour_client(&conn, &jour, client_id, Some(niveau))?;
    let n = parametres::niveau(&conn, niveau)?;
    let p = parametres::lire(&conn)?;
    let e = crate::impression::emetteur::actuel(&conn)?;
    let t = lettres::textes(&conn, &prop, &n, &p, &e)?;
    let donnees = lettres::donnees_lettre(&conn, &prop, &n, &p, &t, None, &jour)?;
    let (octets, avertissements) = lettres::rendre_lettre(&conn, donnees, &format!("anvaya/relance/apercu/{client_id}"), &jour, t.langue)?;
    // i18n-ignorer : nom de fichier (phase 4)
    Ok(Apercu { jeton: etat.garder(client_id, octets), nom: format!("Relance {} (aperçu).pdf", prop.client_nom), fige: false, avertissements })
}

/// Fait les relances demandées (une par client), puis envoie celles par email : chaque relance
/// est faite ou refusée seule ; un email qui échoue reste à renvoyer.
#[tauri::command]
pub async fn generer_relances(
    db: State<'_, Db>,
    email: State<'_, EtatEmail>,
    impression: State<'_, EtatImpression>,
    demandes: Vec<DemandeRelance>,
) -> Resultat<Vec<ResultatRelance>> {
    let _operation = db.operation();
    let jour = aujourd_hui();
    let mut resultats: Vec<ResultatRelance> = Vec::new();
    let mut a_envoyer = Vec::new();
    {
        let mut conn = db.connexion()?;
        let email_regle = crate::email::parametres::lire(&conn, &email.chemin_base()).map(|p| p.configure).unwrap_or(false);
        for d in &demandes {
            let client_nom: String = conn
                .query_row(
                    &format!("SELECT {} FROM clients c WHERE c.id = ?1", crate::reglements::statut::nom_client_sql("c")),
                    [d.client_id],
                    |r| r.get(0),
                )
                .unwrap_or_default();
            match repo::creer(&mut conn, d, &jour, email_regle) {
                Ok(id) => {
                    let mut erreur = None;
                    if d.canal != "telephone" {
                        erreur = copier_piece_si_demande(&conn, &impression, TypePiece::Relance, id);
                    }
                    if d.canal == "email" {
                        match repo::preparer_email(&conn, &email.chemin_base(), id) {
                            Ok(pret) => a_envoyer.push((resultats.len(), pret)),
                            Err(e) => erreur = Some(e.to_string()),
                        }
                    }
                    resultats.push(ResultatRelance { client_id: d.client_id, client_nom, relance: Some(repo::resume_de(&conn, id)?), erreur });
                }
                Err(e) => resultats.push(ResultatRelance { client_id: d.client_id, client_nom, relance: None, erreur: Some(e.to_string()) }),
            }
        }
    }
    for (i, pret) in a_envoyer {
        let canal = pret.canal.clone();
        let resultat = hors_verrou(move || envoi::envoyer(&canal)).await?;
        let mut conn = db.connexion()?;
        repo::journaliser(&mut conn, &pret, resultat.as_ref().err().map(String::as_str))?;
        resultats[i].relance = Some(repo::resume_de(&conn, pret.relance_id)?);
        if let Err(message) = resultat {
            resultats[i].erreur = Some(message);
        }
    }
    Ok(resultats)
}

/// Renvoie l'email d'une relance (après un échec).
#[tauri::command]
pub async fn renvoyer_relance(db: State<'_, Db>, email: State<'_, EtatEmail>, id: i64) -> Resultat<RelanceResume> {
    let _operation = db.operation();
    let pret = repo::preparer_email(&*db.connexion()?, &email.chemin_base(), id)?;
    let canal = pret.canal.clone();
    let resultat = hors_verrou(move || envoi::envoyer(&canal)).await?;
    let mut conn = db.connexion()?;
    repo::journaliser(&mut conn, &pret, resultat.as_ref().err().map(String::as_str))?;
    match resultat {
        Ok(()) => repo::resume_de(&conn, id),
        Err(message) => Err(AppError::validation("envoi", message)),
    }
}

#[tauri::command]
pub async fn lister_relances(db: State<'_, Db>, client_id: Option<i64>, document_id: Option<i64>) -> Resultat<Vec<RelanceResume>> {
    repo::lister(&*db.connexion()?, client_id, document_id)
}

#[tauri::command]
pub async fn lire_relance(db: State<'_, Db>, id: i64) -> Resultat<RelanceDetail> {
    repo::lire(&*db.connexion()?, id)
}

/// Les lettres choisies dans un seul PDF, pour les imprimer ensemble.
#[tauri::command]
pub async fn imprimer_relances(db: State<'_, Db>, etat: State<'_, EtatImpression>, ids: Vec<i64>) -> Resultat<Apercu> {
    let octets = lettres::imprimer(&*db.connexion()?, &ids)?;
    // i18n-ignorer : nom de fichier (phase 4)
    Ok(Apercu { jeton: etat.garder(0, octets), nom: format!("Lettres de relance du {}.pdf", aujourd_hui()), fige: false, avertissements: Vec::new() })
}

#[tauri::command]
pub async fn modifier_suivi_echeance(db: State<'_, Db>, id: i64, saisie: SaisieSuiviEcheance) -> Resultat<()> {
    repo::modifier_suivi(&mut *db.connexion()?, id, saisie)
}

#[tauri::command]
pub async fn lire_suspension_relances(db: State<'_, Db>, client_id: i64) -> Resultat<SuspensionClient> {
    repo::suspension(&*db.connexion()?, client_id)
}

#[tauri::command]
pub async fn suspendre_relances_client(db: State<'_, Db>, client_id: i64, suspendues: bool, motif: Option<String>) -> Resultat<SuspensionClient> {
    repo::suspendre(&mut *db.connexion()?, client_id, suspendues, motif)
}
