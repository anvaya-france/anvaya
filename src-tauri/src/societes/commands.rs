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

    /// Relit le registre, le modifie et l'enregistre, une modification à la fois.
    pub(crate) fn modifier_registre(&self, modifier: impl FnOnce(&mut Registre)) -> Resultat<()> {
        let _verrou = self.verrouiller();
        let mut registre = self.registre();
        modifier(&mut registre);
        self.enregistrer(&registre)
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
    /// Logo de la fiche entreprise (URL `data:`), pour le menu des sociétés.
    pub logo: Option<String>,
    /// Ajout depuis une sauvegarde : la société de la liste qui a déjà ce SIREN (deux bases pour
    /// une même société, conformité anti-fraude).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meme_siren_que: Option<String>,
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

pub(super) fn info(emplacements: &Emplacements, entree: &EntreeSociete, ouverte: Option<&Connection>) -> InfoSociete {
    let societe = emplacements.societe(entree);
    let chemin = &societe.chemin_base;
    let introuvable = !chemin.is_file();
    // Le dossier des sauvegardes et le logo d'une autre société se lisent dans sa base, en lecture
    // seule ; une base illisible (ou d'un schéma sans logo) garde le dossier par défaut, sans logo.
    let autre = match ouverte {
        None if !introuvable => Connection::open_with_flags(chemin, OpenFlags::SQLITE_OPEN_READ_ONLY).ok(),
        _ => None,
    };
    let (dossier, logo): (PathBuf, Option<String>) = match ouverte.or(autre.as_ref()) {
        Some(conn) => (dossier_sauvegardes(conn, &societe.dossier_sauvegardes), crate::parametres::societe::logo(conn).ok().flatten()),
        None => (societe.dossier_sauvegardes.clone(), None),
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
        logo,
        meme_siren_que: None,
    }
}

fn active(registre: &Registre, db: &Db, avertissement: Option<String>) -> SocieteActive {
    let societe = db.societe();
    SocieteActive { id: societe.id.clone(), nom: societe.nom.clone(), nombre: registre.societes.len(), avertissement }
}

/// Nom et SIREN de la société ouverte relus dans sa base (sa fiche a pu changer).
fn actualiser_ouverte(db: &Db, etat: &EtatSocietes, registre: &mut Registre) -> Resultat<()> {
    let id = db.societe().id.clone();
    let change = actualiser_identite(registre, &id, &*db.connexion()?);
    if change {
        etat.enregistrer(registre)?;
        if let Some(entree) = registre.entree(&id) {
            db.courante().remplacer(etat.emplacements.societe(entree));
        }
    }
    Ok(())
}

/// Après l'enregistrement de la fiche de l'entreprise : le registre suit son nom.
pub fn apres_fiche(app: &AppHandle) {
    let (Some(db), Some(etat)) = (app.try_state::<Db>(), app.try_state::<EtatSocietes>()) else { return };
    let _verrou = etat.verrouiller();
    let mut registre = etat.registre();
    if let Err(e) = actualiser_ouverte(&db, &etat, &mut registre) {
        eprintln!("Registre des sociétés : {e}");
    }
}

#[tauri::command]
pub async fn lister_societes(db: State<'_, Db>, etat: State<'_, EtatSocietes>) -> Resultat<Vec<InfoSociete>> {
    let _verrou = etat.verrouiller();
    let mut registre = etat.registre();
    actualiser_ouverte(&db, &etat, &mut registre)?;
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
pub fn ouvrir(db: &Db, etat: &EtatSocietes, id: &str) -> Resultat<SocieteActive> {
    let _verrou = etat.verrouiller();
    let mut registre = etat.registre();
    let entree = registre.entree(id).cloned().ok_or_else(|| AppError::validation("societe", crate::tr!(sens = "société de l'utilisateur"; "Société inconnue.")))?;
    if db.societe().id != id {
        let cible = etat.emplacements.societe(&entree);
        if !cible.chemin_base.is_file() {
            return Err(AppError::validation(
                "societe",
                crate::tr!(
                    "La base de « {nom} » est introuvable ({chemin}).",
                    nom = cible.nom,
                    chemin = cible.chemin_base.display()
                ),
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
        db.courante().remplacer(etat.emplacements.societe(entree));
    }
    Ok(active(&registre, db, None))
}

#[tauri::command]
pub async fn ouvrir_societe(db: State<'_, Db>, etat: State<'_, EtatSocietes>, id: String) -> Resultat<SocieteActive> {
    ouvrir(&db, &etat, &id)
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
    db: State<'_, Db>,
    etat: State<'_, EtatSocietes>,
    nom: String,
    catalogue: bool,
    essai: Option<bool>,
    horodatage: Option<bool>,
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
    {
        let conn = crate::db::connecter(&etat.emplacements.chemin_base(&entree))?;
        if essai == Some(true) {
            // Société d'essai dès la création (« mode école ») : définitif ; la mise en service, à
            // la première ouverture, en porte déjà la marque.
            conn.execute("UPDATE societe SET essai = 1 WHERE id = 1", [])?;
        }
        // Horodatage chez un tiers, coché par défaut ; jamais pour une société d'essai. Scellé à la
        // première ouverture.
        if let Some(h) = horodatage {
            crate::conformite::horodatage::noter_a_la_creation(&conn, h && essai != Some(true))?;
        }
    }
    etat.enregistrer(&registre)?;
    Ok(SocieteCreee { societe: info(&etat.emplacements, &entree, None), copie })
}

/// Ajoute une société depuis une sauvegarde `.sqlite` (elle n'est pas ouverte).
#[tauri::command]
pub async fn ajouter_societe_sauvegarde(etat: State<'_, EtatSocietes>, chemin: String) -> Resultat<InfoSociete> {
    let _verrou = etat.verrouiller();
    let mut registre = etat.registre();
    let entree = ajouter_depuis_sauvegarde(&etat.emplacements, &mut registre, Path::new(&chemin))?;
    etat.enregistrer(&registre)?;
    let mut ajoutee = info(&etat.emplacements, &entree, None);
    ajoutee.meme_siren_que = entree
        .siren
        .as_deref()
        .and_then(|s| registre.societes.iter().find(|e| e.id != entree.id && e.siren.as_deref() == Some(s)).map(|e| e.nom.clone()));
    Ok(ajoutee)
}

/// Retire une société de la liste (son dossier est mis de côté, rien n'est supprimé) : renvoie
/// l'emplacement du dossier mis de côté.
#[tauri::command]
pub async fn retirer_societe(db: State<'_, Db>, etat: State<'_, EtatSocietes>, id: String) -> Resultat<Option<String>> {
    let _verrou = etat.verrouiller();
    let mut registre = etat.registre();
    let destination = retirer(&etat.emplacements, &mut registre, &id, &db.societe().id)?;
    etat.enregistrer(&registre)?;
    Ok(destination.map(|d| d.to_string_lossy().into_owned()))
}
