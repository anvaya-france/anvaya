//! Commandes de Paramètres › Sociétés et du menu de la barre du haut.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::{Connection, OpenFlags};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use super::copie::BilanCopie;
use super::{
    actualiser_identite, ajouter_depuis_sauvegarde, creer, noter_ouverture, ouvrir_base, retirer, Emplacements, EntreeSociete,
    Registre, PRINCIPALE,
};
use crate::db::Db;
use crate::error::{AppError, Resultat};
use crate::sauvegarde::{dossier_sauvegardes, lister_sauvegardes};

/// Emplacements des sociétés et registre (une modification à la fois).
pub struct EtatSocietes {
    pub emplacements: Emplacements,
    verrou: Mutex<()>,
    /// Avertissement du démarrage (base de la dernière société introuvable), affiché une fois.
    avertissement: Mutex<Option<String>>,
}

impl EtatSocietes {
    pub fn new(emplacements: Emplacements, avertissement: Option<String>) -> Self {
        Self { emplacements, verrou: Mutex::new(()), avertissement: Mutex::new(avertissement) }
    }

    fn verrouiller(&self) -> std::sync::MutexGuard<'_, ()> {
        self.verrou.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn registre(&self) -> Registre {
        Registre::charger(&self.emplacements.dossier_donnees)
    }

    fn enregistrer(&self, registre: &Registre) -> Resultat<()> {
        registre.enregistrer(&self.emplacements.dossier_donnees)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InfoSociete {
    pub id: String,
    pub nom: String,
    pub siren: Option<String>,
    pub chemin_base: String,
    pub taille: u64,
    /// La base n'est plus à son emplacement (déplacée, supprimée à la main).
    pub introuvable: bool,
    pub ouverte: bool,
    pub principale: bool,
    pub creee_le: Option<String>,
    pub ouverte_le: Option<String>,
    pub dossier_sauvegardes: String,
    pub derniere_sauvegarde: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SocieteActive {
    pub id: String,
    pub nom: String,
    /// Nombre de sociétés de la liste.
    pub nombre: usize,
    pub avertissement: Option<String>,
}

/// Titre de la fenêtre : le nom de la société dès qu'il y en a plusieurs.
pub fn titre_fenetre(app: &AppHandle, registre: &Registre, nom: &str) {
    let titre = if registre.societes.len() > 1 {
        format!("{} — {nom}", crate::application::NOM)
    } else {
        crate::application::NOM.to_string()
    };
    if let Some(fenetre) = app.get_webview_window("main") {
        let _ = fenetre.set_title(&titre);
    }
}

fn info(emplacements: &Emplacements, entree: &EntreeSociete, ouverte: Option<&Connection>) -> InfoSociete {
    let societe = emplacements.societe(entree);
    let chemin = &societe.chemin_base;
    let introuvable = !chemin.is_file();
    // Le dossier des sauvegardes d'une autre société se lit dans sa base (préférence), en lecture seule.
    let dossier: PathBuf = match ouverte {
        Some(conn) => dossier_sauvegardes(conn, &societe.dossier_sauvegardes),
        None if !introuvable => Connection::open_with_flags(chemin, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map(|c| dossier_sauvegardes(&c, &societe.dossier_sauvegardes))
            .unwrap_or_else(|_| societe.dossier_sauvegardes.clone()),
        None => societe.dossier_sauvegardes.clone(),
    };
    InfoSociete {
        id: entree.id.clone(),
        nom: societe.nom.clone(),
        siren: entree.siren.clone(),
        chemin_base: chemin.to_string_lossy().into_owned(),
        taille: std::fs::metadata(chemin).map(|m| m.len()).unwrap_or(0),
        introuvable,
        ouverte: ouverte.is_some(),
        principale: entree.id == PRINCIPALE,
        creee_le: entree.creee_le.clone(),
        ouverte_le: entree.ouverte_le.clone(),
        derniere_sauvegarde: lister_sauvegardes(&dossier).into_iter().find_map(|s| s.date),
        dossier_sauvegardes: dossier.to_string_lossy().into_owned(),
    }
}

fn active(registre: &Registre, db: &Db, avertissement: Option<String>) -> SocieteActive {
    let societe = db.societe();
    SocieteActive { id: societe.id.clone(), nom: societe.nom.clone(), nombre: registre.societes.len(), avertissement }
}

/// Nom et SIREN de la société ouverte relus dans sa base (sa fiche a pu changer) ; le titre suit.
fn actualiser_ouverte(app: &AppHandle, db: &Db, etat: &EtatSocietes, registre: &mut Registre) -> Resultat<()> {
    let id = db.societe().id.clone();
    let change = actualiser_identite(registre, &id, &*db.connexion()?);
    if change {
        etat.enregistrer(registre)?;
        if let Some(entree) = registre.entree(&id) {
            let societe = etat.emplacements.societe(entree);
            titre_fenetre(app, registre, &societe.nom);
            db.courante().remplacer(societe);
        }
    }
    Ok(())
}

/// Après l'enregistrement de la fiche de l'entreprise : le registre et le titre suivent son nom.
pub fn apres_fiche(app: &AppHandle) {
    let (Some(db), Some(etat)) = (app.try_state::<Db>(), app.try_state::<EtatSocietes>()) else { return };
    let _verrou = etat.verrouiller();
    let mut registre = etat.registre();
    if let Err(e) = actualiser_ouverte(app, &db, &etat, &mut registre) {
        eprintln!("Registre des sociétés : {e}");
    }
}

#[tauri::command]
pub async fn lister_societes(app: AppHandle, db: State<'_, Db>, etat: State<'_, EtatSocietes>) -> Resultat<Vec<InfoSociete>> {
    let _verrou = etat.verrouiller();
    let mut registre = etat.registre();
    actualiser_ouverte(&app, &db, &etat, &mut registre)?;
    let ouverte = db.societe().id.clone();
    let conn = db.connexion()?;
    Ok(registre
        .societes
        .iter()
        .map(|e| info(&etat.emplacements, e, (e.id == ouverte).then_some(&*conn)))
        .collect())
}

/// La société ouverte ; l'avertissement du démarrage n'est donné qu'une fois.
#[tauri::command]
pub async fn societe_ouverte(db: State<'_, Db>, etat: State<'_, EtatSocietes>) -> Resultat<SocieteActive> {
    let avertissement = etat.avertissement.lock().unwrap_or_else(|e| e.into_inner()).take();
    let registre = {
        let _verrou = etat.verrouiller();
        etat.registre()
    };
    Ok(active(&registre, &db, avertissement))
}

/// Ouvre une autre société : la société ouverte est sauvegardée si elle a changé, la cible est
/// mise à jour et devient celle du prochain démarrage. L'interface se recharge ensuite.
pub fn ouvrir(app: &AppHandle, db: &Db, etat: &EtatSocietes, id: &str) -> Resultat<SocieteActive> {
    let _verrou = etat.verrouiller();
    let mut registre = etat.registre();
    let entree = registre.entree(id).cloned().ok_or_else(|| AppError::validation("societe", "Société inconnue."))?;
    if db.societe().id != id {
        let cible = etat.emplacements.societe(&entree);
        if !cible.chemin_base.is_file() {
            return Err(AppError::validation(
                "societe",
                format!("La base de « {} » est introuvable ({}).", cible.nom, cible.chemin_base.display()),
            ));
        }
        // Une société jamais ouverte (créée, ajoutée) n'a pas besoin d'une sauvegarde de démarrage.
        let demarrage = entree.ouverte_le.is_some() || id == PRINCIPALE;
        db.changer(cible, |s| ouvrir_base(s, demarrage), crate::sauvegarde::sauvegarde_de_fermeture)?;
    }
    noter_ouverture(&mut registre, id, &*db.connexion()?);
    if let Err(e) = etat.enregistrer(&registre) {
        eprintln!("Registre des sociétés : {e}");
    }
    if let Some(entree) = registre.entree(id) {
        let societe = etat.emplacements.societe(entree);
        titre_fenetre(app, &registre, &societe.nom);
        db.courante().remplacer(societe);
    }
    Ok(active(&registre, db, None))
}

#[tauri::command]
pub async fn ouvrir_societe(app: AppHandle, db: State<'_, Db>, etat: State<'_, EtatSocietes>, id: String) -> Resultat<SocieteActive> {
    ouvrir(&app, &db, &etat, &id)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SocieteCreee {
    pub societe: InfoSociete,
    /// Ce qui a été repris de la société ouverte (étape 14B).
    pub copie: Option<BilanCopie>,
}

/// Crée une société, vide ou (`catalogue`) avec le catalogue et les réglages de la société ouverte.
/// Elle n'est pas ouverte : `ouvrir_societe` ensuite ; l'assistant de démarrage demandera son identité.
#[tauri::command]
pub async fn creer_societe(
    app: AppHandle,
    db: State<'_, Db>,
    etat: State<'_, EtatSocietes>,
    nom: String,
    catalogue: bool,
) -> Resultat<SocieteCreee> {
    let _verrou = etat.verrouiller();
    let mut registre = etat.registre();
    let (entree, copie) = if catalogue {
        // Rien ne s'écrit dans la société ouverte pendant la copie.
        let _conn = db.connexion()?;
        let source = db.societe();
        creer(&etat.emplacements, &mut registre, &nom, Some((&source.chemin_base, &source.nom)))?
    } else {
        creer(&etat.emplacements, &mut registre, &nom, None)?
    };
    etat.enregistrer(&registre)?;
    titre_fenetre(&app, &registre, &db.societe().nom);
    Ok(SocieteCreee { societe: info(&etat.emplacements, &entree, None), copie })
}

/// Ajoute une société depuis une sauvegarde `.sqlite` (elle n'est pas ouverte).
#[tauri::command]
pub async fn ajouter_societe_sauvegarde(
    app: AppHandle,
    db: State<'_, Db>,
    etat: State<'_, EtatSocietes>,
    chemin: String,
) -> Resultat<InfoSociete> {
    let _verrou = etat.verrouiller();
    let mut registre = etat.registre();
    let entree = ajouter_depuis_sauvegarde(&etat.emplacements, &mut registre, Path::new(&chemin))?;
    etat.enregistrer(&registre)?;
    titre_fenetre(&app, &registre, &db.societe().nom);
    Ok(info(&etat.emplacements, &entree, None))
}

/// Retire une société de la liste (son dossier est mis de côté, rien n'est supprimé) : renvoie
/// l'emplacement du dossier mis de côté.
#[tauri::command]
pub async fn retirer_societe(app: AppHandle, db: State<'_, Db>, etat: State<'_, EtatSocietes>, id: String) -> Resultat<Option<String>> {
    let _verrou = etat.verrouiller();
    let mut registre = etat.registre();
    let destination = retirer(&etat.emplacements, &mut registre, &id, &db.societe().id)?;
    etat.enregistrer(&registre)?;
    titre_fenetre(&app, &registre, &db.societe().nom);
    Ok(destination.map(|d| d.to_string_lossy().into_owned()))
}
