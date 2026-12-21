//! Assistant de démarrage : identité et métier, coordonnées, TVA et exercice, banque principale.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::{AppHandle, State};

use super::banques::{self, Banque};
use super::metiers::metier_de;
use super::societe::{self, MentionManquante, Societe};
use super::{erreur, exercices};
use crate::commun::preferences;
use crate::db::Db;
use crate::error::Resultat;
use crate::tr;

const CLE_IGNORE: &str = "assistant.ignore";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EtatConfiguration {
    pub configuree: bool,
    pub ignoree: bool,
    /// Nom à afficher (avec « EI » pour un entrepreneur individuel).
    pub nom_legal: String,
    pub mentions_manquantes: Vec<MentionManquante>,
    /// Activité de l'entreprise (étape G2) : vocabulaire et mentions des écrans.
    pub activite: String,
    /// Métier principal (étape G3).
    pub metier: Option<String>,
    /// Métier d'intervention (électricité, plomberie…) : « adresse d'intervention » à l'écran.
    pub intervention: bool,
    /// « Mes articles » est vide : l'assistant propose un catalogue de départ (une société créée avec
    /// le catalogue d'une autre l'a déjà, étape 14B).
    pub catalogue_vide: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieAssistant {
    pub societe: Societe,
    pub date_debut_exercice: String,
    pub date_fin_exercice: String,
    pub banque: Option<Banque>,
    /// Horodatage du journal chez un tiers (conformité, étape F7) : la case de l'assistant.
    #[serde(default)]
    pub horodatage: Option<bool>,
}

pub fn etat(conn: &Connection) -> Resultat<EtatConfiguration> {
    let s = societe::lire(conn)?;
    let ignoree = preferences::lire(conn, CLE_IGNORE)?.and_then(|v| v.as_bool()).unwrap_or(false);
    Ok(EtatConfiguration {
        configuree: s.configuree,
        ignoree,
        nom_legal: societe::nom_legal(&s),
        mentions_manquantes: societe::mentions_manquantes(&s),
        activite: s.activite.clone(),
        intervention: s.metier.as_deref().and_then(metier_de).is_some_and(|m| m.adresse_intervention),
        metier: s.metier,
        catalogue_vide: !conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM articles a JOIN catalogues c ON c.id = a.catalogue_id WHERE c.type = 'propre')",
            [],
            |r| r.get::<_, bool>(0),
        )?,
    })
}

/// Enregistre l'entreprise, l'exercice et la banque éventuelle en une seule transaction.
pub fn terminer(conn: &mut Connection, saisie: SaisieAssistant) -> Resultat<EtatConfiguration> {
    let tx = conn.transaction()?;
    let horodatage = saisie.horodatage;
    let metier = saisie.societe.metier.as_deref().and_then(metier_de).filter(|_| saisie.societe.travaux());
    societe::enregistrer_dans(&tx, saisie.societe, Some(true))?;
    // Le texte type de gestion des déchets du métier, si les préférences n'en ont pas encore.
    if let Some(m) = metier {
        tx.execute("UPDATE parametres_documents SET mention_dechets = ?1 WHERE trim(mention_dechets) = ''", [m.dechets])?;
    }
    let Some(exercice) = exercices::courant(&tx)? else {
        return erreur("dateDebutExercice", tr!("Aucun exercice ouvert."));
    };
    exercices::modifier_dans(&tx, exercice.id, &saisie.date_debut_exercice, &saisie.date_fin_exercice)?;
    if let Some(banque) = saisie.banque.filter(|b| !b.nom.trim().is_empty()) {
        banques::enregistrer_dans(&tx, Banque { par_defaut: true, ..banque }, true)?;
    }
    if let Some(actif) = horodatage {
        crate::conformite::horodatage::definir(&tx, actif, "assistant", None)?;
    }
    tx.commit()?;
    // Le texte type de gestion des déchets a sa traduction standard, comme à l'ouverture.
    if let Err(e) = crate::commun::textes_standard::mettre_en_place(conn) {
        eprintln!("Traductions des textes standard non posées : {e}");
    }
    etat(conn)
}

pub fn ignorer(conn: &Connection) -> Resultat<()> {
    preferences::ecrire(conn, CLE_IGNORE, &json!(true))
}

#[tauri::command]
pub async fn etat_configuration(db: State<'_, Db>) -> Resultat<EtatConfiguration> {
    etat(&*db.connexion()?)
}

#[tauri::command]
pub async fn terminer_assistant(app: AppHandle, db: State<'_, Db>, saisie: SaisieAssistant) -> Resultat<EtatConfiguration> {
    let etat = terminer(&mut *db.connexion()?, saisie)?;
    crate::societes::commands::apres_fiche(&app);
    Ok(etat)
}

#[tauri::command]
pub async fn ignorer_assistant(db: State<'_, Db>) -> Resultat<()> {
    ignorer(&*db.connexion()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::ouvrir_en_memoire;

    fn saisie() -> SaisieAssistant {
        SaisieAssistant {
            societe: Societe {
                forme_juridique: "EI".into(),
                raison_sociale: "Jean Martin".into(),
                siret: Some("73282932000074".into()),
                ..Default::default()
            },
            date_debut_exercice: "2026-07-01".into(),
            date_fin_exercice: "2027-06-30".into(),
            banque: Some(Banque {
                id: None,
                nom: "Crédit Agricole".into(),
                domiciliation: None,
                iban: Some("FR7630006000011234567890189".into()),
                bic: None,
                compte: None,
                journal: None,
                par_defaut: false,
                actif: true,
                format_sepa: "pain.001.001.09".into(),
            }),
            horodatage: None,
        }
    }

    #[test]
    fn terminer_enregistre_tout() {
        let mut conn = ouvrir_en_memoire();
        let avant = etat(&conn).unwrap();
        assert!(!avant.configuree && !avant.ignoree);

        let apres = terminer(&mut conn, saisie()).unwrap();
        assert!(apres.configuree);
        assert_eq!(apres.nom_legal, "Jean Martin EI");
        let exercice = exercices::courant(&conn).unwrap().unwrap();
        assert_eq!((exercice.date_debut.as_str(), exercice.date_fin.as_str()), ("2026-07-01", "2027-06-30"));
        let b = banques::lister(&conn).unwrap();
        assert_eq!(b.len(), 1);
        assert!(b[0].par_defaut && b[0].compte.as_deref() == Some("51211"));
        assert_eq!((apres.metier.as_deref(), apres.intervention), (None, false));
        assert_eq!(crate::parametres::documents::lire(&conn).unwrap().mention_dechets, "", "sans métier, pas de texte");
    }

    /// Étape G3 : le métier donne le vocabulaire et le texte type des déchets, sans écraser
    /// celui des préférences.
    #[test]
    fn metier_et_texte_des_dechets() {
        let mut conn = ouvrir_en_memoire();
        let mut s = saisie();
        s.societe.metier = Some("electricite".into());
        let etat = terminer(&mut conn, s.clone()).unwrap();
        assert_eq!((etat.metier.as_deref(), etat.intervention), (Some("electricite"), true));
        let texte = crate::parametres::documents::lire(&conn).unwrap().mention_dechets;
        assert!(texte.contains("DEEE"), "{texte}");

        s.societe.metier = Some("maconnerie".into());
        assert!(!terminer(&mut conn, s).unwrap().intervention);
        assert_eq!(crate::parametres::documents::lire(&conn).unwrap().mention_dechets, texte, "texte déjà là : gardé");
    }

    #[test]
    fn une_erreur_n_enregistre_rien() {
        let mut conn = ouvrir_en_memoire();
        let mauvaise_banque = SaisieAssistant {
            banque: Some(Banque { iban: Some("FR00".into()), ..saisie().banque.unwrap() }),
            ..saisie()
        };
        assert!(terminer(&mut conn, mauvaise_banque).is_err());
        assert!(!societe::lire(&conn).unwrap().configuree);
        assert_eq!(societe::lire(&conn).unwrap().raison_sociale, "");

        ignorer(&conn).unwrap();
        assert!(etat(&conn).unwrap().ignoree);
    }
}
