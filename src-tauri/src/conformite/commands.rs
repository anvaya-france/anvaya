//! Commandes Tauri de la conformité : état, vérification, journal scellé, opérateur.

use serde::Serialize;
use serde_json::{json, Value};
use tauri::State;

use super::operateur::{self, Operateur};
use super::scellement::{self, depuis_ligne, Totaux, COLONNES};
use super::verification::{self, Rapport};
use super::cles;
use crate::db::Db;
use crate::error::Resultat;
use crate::societes::commands::EtatSocietes;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EtatConformite {
    pub operateur: Operateur,
    /// Clé publique du poste, ou la raison de son absence.
    pub cle: Option<String>,
    pub erreur_cle: Option<String>,
    pub version: String,
    pub build: String,
    pub commit: Option<String>,
    /// Société d'essai (« mode école »).
    pub essai: bool,
    /// Version majeure installée depuis la dernière attestation (1.x → 2.x…) : une nouvelle
    /// attestation de l'éditeur est à demander. Rien avant la 1.0.0.
    pub nouvelle_attestation: Option<String>,
    /// Empreinte SHA-256 de l'attestation signée par l'éditeur, intégrée à cette version
    /// (src-tauri/attestation) ; absente : pas encore d'attestation signée.
    pub attestation_signee: Option<String>,
    /// Horodatage du journal chez un tiers (option, étape F7).
    pub horodatage: super::horodatage::EtatHorodatage,
    /// Vérification rapide : la chaîne, les signatures, les déclencheurs.
    pub rapport: Rapport,
}

#[tauri::command]
pub async fn etat_conformite(db: State<'_, Db>) -> Resultat<EtatConformite> {
    let rapport = verification::verifier(&*db.connexion()?, false)?;
    let (cle, erreur_cle) = match cles::etat() {
        Ok(c) => (Some(c), None),
        Err(e) => (None, Some(e)),
    };
    let essai = scellement::essai(&*db.connexion()?)?;
    let nouvelle_attestation = changement_majeur(&*db.connexion()?)?;
    let horodatage = super::horodatage::etat(&*db.connexion()?, false)?;
    Ok(EtatConformite {
        operateur: operateur::actuel(),
        cle,
        erreur_cle,
        version: scellement::version().into(),
        build: scellement::build().into(),
        commit: scellement::commit().map(String::from),
        essai,
        nouvelle_attestation,
        attestation_signee: super::impression::empreinte_attestation_signee(),
        horodatage,
        rapport,
    })
}

/// Vérification complète : la chaîne, puis chaque pièce face à son contenu scellé. Une erreur
/// trouvée est elle-même scellée (anomalie).
#[tauri::command]
pub async fn verifier_conformite(db: State<'_, Db>) -> Resultat<Rapport> {
    let (mut rapport, preuves) = {
        let conn = db.connexion()?;
        let rapport = verification::verifier(&conn, true)?;
        // Les preuves Bitcoin se revérifient en ligne, si l'option est active (étape F7).
        let en_ligne = super::horodatage::reseau_autorise() && super::horodatage::reglage(&conn)?.actif;
        (rapport, if en_ligne { super::horodatage::preuves_confirmees(&conn)? } else { Vec::new() })
    };
    if !preuves.is_empty() {
        let anomalies = crate::commun::hors_verrou(move || super::horodatage::controler_en_ligne(&preuves, &super::horodatage::Reseau::nouveau())).await?;
        rapport.anomalies.extend(anomalies);
        rapport.ok = !rapport.anomalies.iter().any(|a| a.gravite == verification::Gravite::Erreur);
    }
    let conn = db.connexion()?;
    let erreurs: Vec<&verification::Anomalie> = rapport.anomalies.iter().filter(|a| a.gravite == verification::Gravite::Erreur).collect();
    if !erreurs.is_empty() {
        let codes: Vec<&str> = erreurs.iter().map(|a| a.code.as_str()).collect();
        let numeros: Vec<Option<i64>> = erreurs.iter().map(|a| a.numero).collect();
        if let Err(e) = scellement::sceller(&conn, "anomalie", None, json!({ "codes": codes, "numeros": numeros, "nombre": erreurs.len() })) {
            eprintln!("Anomalie non scellée : {e}");
        }
    }
    Ok(rapport)
}

/// Une ligne du journal scellé, pour l'écran.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneJournal {
    pub numero: i64,
    pub horodatage: String,
    #[serde(rename = "type")]
    pub type_enregistrement: String,
    pub entite: Option<String>,
    pub entite_id: Option<i64>,
    /// Numéro de la pièce, s'il y en a une.
    pub piece: Option<String>,
    pub contenu: Value,
    pub operateur: String,
    pub compte: String,
    pub poste: String,
    pub version: String,
    pub build: String,
    pub totaux: Totaux,
    pub empreinte: String,
}

#[tauri::command]
pub async fn lister_journal_scelle(db: State<'_, Db>) -> Resultat<Vec<LigneJournal>> {
    let conn = db.connexion()?;
    let liste = conn
        .prepare(&format!("SELECT {COLONNES} FROM journal_scelle j JOIN cles_scellement c ON c.id = j.cle_id ORDER BY j.numero DESC"))?
        .query_map([], depuis_ligne)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste
        .into_iter()
        .map(|e| {
            let contenu: Value = serde_json::from_str(&e.contenu).unwrap_or(Value::Null);
            LigneJournal {
                numero: e.numero,
                horodatage: e.horodatage,
                type_enregistrement: e.type_enregistrement,
                entite: e.entite,
                entite_id: e.entite_id,
                piece: contenu.get("numero").and_then(Value::as_str).map(String::from),
                contenu,
                operateur: e.operateur,
                compte: e.compte,
                poste: e.poste,
                version: e.version,
                build: e.build,
                totaux: e.totaux,
                empreinte: e.empreinte,
            }
        })
        .collect())
}

/// Nom de l'opérateur de ce poste (vide : le compte Windows), pour toutes les sociétés.
#[tauri::command]
pub async fn definir_operateur(etat: State<'_, EtatSocietes>, nom: Option<String>) -> Resultat<Operateur> {
    let nom = operateur::normaliser(nom.as_deref());
    etat.modifier_registre(|registre| registre.operateur = nom.clone())?;
    operateur::definir(nom.as_deref());
    Ok(operateur::actuel())
}

// --- Étape F4 : totaux d'une période, archives fiscales ----------------------------------------

/// Totaux d'une période : `base` = `piece` (date des pièces) ou `enregistrement` (journal scellé).
#[tauri::command]
pub async fn totaux_periode(db: State<'_, Db>, du: String, au: String, base: Option<String>) -> Resultat<super::periodes::TotauxPeriode> {
    let conn = db.connexion()?;
    match base.as_deref() {
        Some("enregistrement") => super::periodes::par_date_d_enregistrement(&conn, &du, &au),
        _ => super::periodes::par_date_de_piece(&conn, &du, &au),
    }
}

/// Génère l'archive fiscale d'une période dans `Documents\anvaya\Archives fiscales` (ou le
/// dossier des documents choisi), avec une copie dans le dossier des sauvegardes.
#[tauri::command]
pub async fn generer_archive_fiscale(
    db: State<'_, Db>,
    impression: State<'_, crate::impression::commands::EtatImpression>,
    sauvegarde: State<'_, crate::sauvegarde::EtatSauvegarde>,
    du: String,
    au: String,
) -> Resultat<super::archives::ArchiveFiscale> {
    let conn = db.connexion()?;
    let reglages = crate::impression::commands::reglages(&conn, &impression)?;
    let racine = reglages.dossier.unwrap_or(reglages.dossier_defaut);
    let dossier = std::path::Path::new(&racine).join("Archives fiscales"); // i18n-ignorer : nom de dossier
    let archive = super::archives::generer(&conn, &du, &au, &dossier)?;
    // Destinations hors site (serveur du comptable…) : l'archive attend ; l'écran l'envoie ensuite.
    if let Err(e) = crate::sauvegarde::destinations::mettre_en_attente(&conn, &sauvegarde.chemin_base(), std::path::Path::new(&archive.chemin)) {
        eprintln!("Destinations hors site : {e}");
    }
    // Une copie avec les sauvegardes (elle part avec elles, sur Google Drive aussi).
    let sauvegardes = crate::sauvegarde::dossier_sauvegardes(&conn, &sauvegarde.sauvegardes_defaut());
    if std::fs::create_dir_all(&sauvegardes).and_then(|_| std::fs::copy(&archive.chemin, sauvegardes.join(&archive.fichier))).is_err() {
        eprintln!("Copie de l'archive fiscale dans le dossier des sauvegardes impossible.");
    }
    Ok(archive)
}

#[tauri::command]
pub async fn lister_archives_fiscales(db: State<'_, Db>) -> Resultat<Vec<super::archives::ArchiveFiscale>> {
    super::archives::lister(&*db.connexion()?)
}

/// Vérifie une archive fiscale (sans la base : signature, empreintes, chaîne).
/// Un exercice terminé qui a des ventes ou des encaissements, sans archive fiscale qui le couvre.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExerciceSansArchive {
    pub du: String,
    pub au: String,
}

/// Les exercices terminés à archiver (cloche « À traiter ») : au moins une archive par exercice.
pub fn exercices_sans_archive(conn: &rusqlite::Connection, aujourd_hui: &str) -> Resultat<Vec<ExerciceSansArchive>> {
    Ok(conn
        .prepare(
            "SELECT e.date_debut, e.date_fin FROM exercices e
              WHERE e.date_fin < ?1
                AND (EXISTS (SELECT 1 FROM documents_vente d WHERE d.type IN ('facture', 'avoir') AND d.etat = 'emis'
                                AND d.date BETWEEN e.date_debut AND e.date_fin)
                     OR EXISTS (SELECT 1 FROM reglements_clients r WHERE r.date BETWEEN e.date_debut AND e.date_fin))
                AND NOT EXISTS (SELECT 1 FROM archives_fiscales a WHERE a.du <= e.date_debut AND a.au >= e.date_fin)
              ORDER BY e.date_debut",
        )?
        .query_map([aujourd_hui], |r| Ok(ExerciceSansArchive { du: r.get(0)?, au: r.get(1)? }))?
        .collect::<rusqlite::Result<_>>()?)
}

#[tauri::command]
pub async fn lister_exercices_sans_archive(db: State<'_, Db>) -> Resultat<Vec<ExerciceSansArchive>> {
    exercices_sans_archive(&*db.connexion()?, &crate::ventes::repo::aujourd_hui())
}

#[tauri::command]
pub async fn verifier_archive_fiscale(chemin: String) -> Resultat<super::archives::RapportArchive> {
    super::archives::verifier(std::path::Path::new(&chemin))
}

// --- Étape F5 : société d'essai ------------------------------------------------------------------

/// Déclare la société ouverte comme société d'essai (« mode école ») : définitif, refusé si elle a
/// déjà des ventes ou des règlements scellés.
#[tauri::command]
pub async fn declarer_societe_essai(db: State<'_, Db>) -> Resultat<EtatConformite> {
    {
        let mut conn = db.connexion()?;
        let tx = conn.transaction()?;
        scellement::declarer_essai(&tx)?;
        tx.commit()?;
    }
    etat_conformite(db).await
}

// --- Documents imprimés : totaux, rapport de vérification, attestation ------------------------

use crate::impression::commands::{Apercu, EtatImpression};

fn apercu(etat: &EtatImpression, pdf: crate::impression::pieces::PdfPiece) -> Apercu {
    Apercu { jeton: etat.garder(0, pdf.octets), nom: pdf.nom, fige: false, avertissements: pdf.avertissements }
}

/// PDF des totaux d'une période.
#[tauri::command]
pub async fn apercu_totaux_periode(db: State<'_, Db>, etat: State<'_, EtatImpression>, du: String, au: String, base: Option<String>) -> Resultat<Apercu> {
    let conn = db.connexion()?;
    let t = match base.as_deref() {
        Some("enregistrement") => super::periodes::par_date_d_enregistrement(&conn, &du, &au)?,
        _ => super::periodes::par_date_de_piece(&conn, &du, &au)?,
    };
    let moyens: Vec<(String, String)> = conn
        .prepare("SELECT code, libelle FROM moyens_paiement")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let libelle = |code: &str| moyens.iter().find(|(c, _)| c == code).map(|(_, l)| l.clone()).unwrap_or_else(|| code.to_string());
    Ok(apercu(&etat, super::impression::pdf_totaux(&conn, &t, libelle)?))
}

/// PDF du rapport d'une vérification complète.
#[tauri::command]
pub async fn apercu_verification(db: State<'_, Db>, etat: State<'_, EtatImpression>) -> Resultat<Apercu> {
    let conn = db.connexion()?;
    let rapport = verification::verifier(&conn, true)?;
    Ok(apercu(&etat, super::impression::pdf_verification(&conn, &rapport)?))
}

/// PDF de l'attestation de l'éditeur complète (à faire signer par l'éditeur), volet 2 prérempli
/// pour la société ouverte.
#[tauri::command]
pub async fn apercu_attestation(db: State<'_, Db>, etat: State<'_, EtatImpression>) -> Resultat<Apercu> {
    Ok(apercu(&etat, super::impression::pdf_attestation(&*db.connexion()?, super::impression::ContenuAttestation::Complete)?))
}

/// PDF du volet 2 seul, prérempli pour la société ouverte, à signer par l'entreprise.
#[tauri::command]
pub async fn apercu_attestation_volet2(db: State<'_, Db>, etat: State<'_, EtatImpression>) -> Resultat<Apercu> {
    Ok(apercu(&etat, super::impression::pdf_attestation(&*db.connexion()?, super::impression::ContenuAttestation::Volet2)?))
}

/// L'attestation signée par l'éditeur, intégrée à cette version.
#[tauri::command]
pub async fn apercu_attestation_signee(etat: State<'_, EtatImpression>) -> Resultat<Apercu> {
    let pdf = super::impression::pdf_attestation_signee()?;
    Ok(Apercu { jeton: etat.garder(0, pdf.octets), nom: pdf.nom, fige: true, avertissements: pdf.avertissements })
}

/// Premier chiffre d'une version (`1.4.2` → 1).
fn majeure(version: &str) -> u64 {
    version.split('.').next().and_then(|m| m.parse().ok()).unwrap_or(0)
}

/// La version installée si une version majeure a changé depuis la première version attestable
/// vue par ce journal (`version` scellé : de, vers).
fn changement_majeur(conn: &rusqlite::Connection) -> Resultat<Option<String>> {
    let actuelle = scellement::version();
    if majeure(actuelle) == 0 {
        return Ok(None);
    }
    let changements: Vec<(String, String)> = conn
        .prepare("SELECT json_extract(contenu, '$.de'), json_extract(contenu, '$.vers') FROM journal_scelle WHERE type = 'version' ORDER BY numero DESC")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(changements
        .into_iter()
        .find(|(de, vers)| majeure(vers) == majeure(actuelle) && majeure(de) != majeure(vers) && majeure(de) >= 1)
        .map(|_| actuelle.to_string()))
}

// --- Étape F7 : horodatage du journal chez un tiers -------------------------------------------

#[tauri::command]
pub async fn horodatage_etat(db: State<'_, Db>) -> Resultat<super::horodatage::EtatHorodatage> {
    super::horodatage::etat(&*db.connexion()?, true)
}

/// Active ou coupe l'option, avec une autre autorité RFC 3161 éventuelle : décision scellée.
#[tauri::command]
pub async fn definir_horodatage(db: State<'_, Db>, actif: bool, autorite: Option<String>) -> Resultat<super::horodatage::EtatHorodatage> {
    let mut conn = db.connexion()?;
    let tx = conn.transaction()?;
    super::horodatage::definir(&tx, actif, "reglage", autorite.as_deref())?;
    tx.commit()?;
    super::horodatage::etat(&conn, true)
}

/// Envoie ce qui attend (au démarrage, après une archive) : le réseau hors du verrou de la base.
#[tauri::command]
pub async fn horodater_en_attente(db: State<'_, Db>) -> Resultat<super::horodatage::Bilan> {
    envoyer(&db).await
}

/// Horodate tout de suite la tête du journal, puis envoie ce qui attend.
#[tauri::command]
pub async fn horodater_maintenant(db: State<'_, Db>) -> Resultat<super::horodatage::Bilan> {
    super::horodatage::planifier_tete(&*db.connexion()?)?;
    envoyer(&db).await
}

async fn envoyer(db: &State<'_, Db>) -> Resultat<super::horodatage::Bilan> {
    use super::horodatage as h;
    let demandes = {
        let conn = db.connexion()?;
        if !h::reseau_autorise() || !h::reglage(&conn)?.actif {
            return Ok(h::Bilan { envoye: false, obtenus: 0, en_attente: h::compter_en_attente(&conn)? });
        }
        h::a_traiter(&conn)?
    };
    let reponses = crate::commun::hors_verrou(move || {
        let http = h::Reseau::nouveau();
        demandes.into_iter().map(|d| {
            let r = h::obtenir(&d, &http);
            (d, r)
        }).collect::<Vec<_>>()
    })
    .await?;
    let conn = db.connexion()?;
    let mut bilan = h::Bilan { envoye: true, ..h::Bilan::default() };
    for (d, r) in reponses {
        match h::enregistrer(&conn, &d, r) {
            Ok(true) => bilan.obtenus += 1,
            Ok(false) => {}
            Err(e) => eprintln!("Horodatage {} non enregistré : {e}", d.id),
        }
    }
    bilan.en_attente = h::compter_en_attente(&conn)?;
    Ok(bilan)
}

/// L'utilisateur a vu le message « horodatage activé par défaut ».
#[tauri::command]
pub async fn marquer_horodatage_informe(db: State<'_, Db>) -> Resultat<()> {
    super::horodatage::marquer_informe(&*db.connexion()?)
}
