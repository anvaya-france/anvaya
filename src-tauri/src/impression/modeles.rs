//! Modèles d'impression : la charte graphique de tous les PDF (couleur, texte de pied, labels)
//! et des modèles nommés de mise en page pour les documents de vente et d'achat.
//!
//! Un modèle se choisit sur un document, sinon sur son client ou son fournisseur, sinon par
//! défaut pour le type de document, sinon « Standard » (la mise en page d'origine). Les factures
//! et avoirs émis gardent leur PDF figé : un modèle ne change que ce qui s'imprime ensuite.

use std::path::Path;

use base64::Engine;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use tauri::State;

use super::donnees::Colonnes;
use crate::commun::fichiers::type_image;
use crate::commun::textes;
use crate::db::Db;
use crate::i18n::Langue;
use crate::error::{AppError, Resultat};
use crate::tr;

/// Le modèle « Standard » : jamais supprimé ni archivé.
pub const STANDARD: i64 = 1;
pub const COULEUR_DEFAUT: &str = "#d97706";
pub const LABELS_MAX: i64 = 4;
const LABEL_OCTETS_MAX: u64 = 1024 * 1024;
const NOM_MAX: usize = 60;
const TITRE_MAX: usize = 30;
const TEXTE_PIED_MAX: usize = 200;
/// Marge du bas sans pied de page enrichi (mm), et ce qu'ajoutent les labels et le texte libre.
const MARGE_BAS: f64 = 22.0;
const MARGE_LABELS: f64 = 13.0;
const MARGE_TEXTE_PIED: f64 = 4.0;
/// Avertissement affiché quand les labels de la charte n'ont pas pu être imprimés.
pub fn avertissement_labels() -> String {
    tr!("Les labels de la charte n'ont pas pu être imprimés : vérifiez leurs images dans Paramètres › Modèles d'impression.")
}

/// Types de document qui ont un modèle par défaut (ventes, puis achats).
pub const TYPES: [&str; 8] = [
    "devis",
    "commande_client",
    "bon_livraison",
    "facture",
    "avoir",
    "demande_prix",
    "commande_fournisseur",
    "bon_reception",
];

fn erreur<T>(champ: &str, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

// --- Réglages d'un modèle ------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PositionLogo {
    /// Au-dessus du nom de l'entreprise.
    #[default]
    Dessus,
    /// À gauche du nom et des coordonnées.
    Cote,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TailleLogo {
    Petit,
    #[default]
    Moyen,
    Grand,
}

impl TailleLogo {
    pub fn mm(self) -> f64 {
        match self {
            Self::Petit => 12.0,
            Self::Moyen => 15.0,
            Self::Grand => 22.0,
        }
    }
}

/// Côté de la fenêtre de l'enveloppe.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoteAdresse {
    #[default]
    Droite,
    Gauche,
    /// Fenêtre à droite, l'entreprise en face, à gauche sur la même ligne (intitulés
    /// « Émetteur » et « Client » au-dessus des deux blocs).
    Face,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnteteTableau {
    /// Fond de la couleur, texte blanc.
    #[default]
    Plein,
    /// Fond clair de la couleur, texte foncé.
    Clair,
    /// Sans fond, un filet de la couleur dessous.
    Filet,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Quadrillage {
    /// Un filet sous chaque ligne.
    #[default]
    Lignes,
    /// Toutes les cellules encadrées.
    Complet,
    Aucun,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TailleTexte {
    Petite,
    #[default]
    Normale,
    Grande,
}

impl TailleTexte {
    pub fn pt(self) -> f64 {
        match self {
            Self::Petite => 8.0,
            Self::Normale => 8.5,
            Self::Grande => 9.5,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Marges {
    Etroites,
    #[default]
    Normales,
    Larges,
}

impl Marges {
    pub fn mm(self) -> f64 {
        match self {
            Self::Etroites => 12.0,
            Self::Normales => 15.0,
            Self::Larges => 20.0,
        }
    }
}

/// Présentation du bloc de paiement des factures.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StylePaiement {
    /// Quelques lignes avec un filet de la couleur à gauche (la mise en page d'origine).
    #[default]
    Filet,
    /// Un encadré titré « Paiement » : libellés et valeurs, consigne, QR code éventuel.
    Encadre,
}

/// Colonnes facultatives du tableau des lignes (Désignation, Qté et Total HT sont toujours là).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ColonnesModele {
    pub code: bool,
    pub unite: bool,
    /// Prix unitaire HT.
    pub prix: bool,
    pub remise: bool,
    pub tva: bool,
}

impl Default for ColonnesModele {
    fn default() -> Self {
        Self { code: true, unite: true, prix: true, remise: true, tva: true }
    }
}

/// Titres des colonnes ; vide : le titre d'origine.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Titres {
    pub code: Option<String>,
    pub designation: Option<String>,
    pub quantite: Option<String>,
    pub unite: Option<String>,
    pub prix: Option<String>,
    pub remise: Option<String>,
    pub tva: Option<String>,
    pub total: Option<String>,
}

/// Réglages de mise en page d'un modèle. Un réglage absent prend la valeur de « Standard » :
/// de nouveaux réglages s'ajoutent sans migration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ReglagesModele {
    /// Couleur propre au modèle (`#rrggbb`) ; sinon celle de la charte.
    pub couleur: Option<String>,
    pub logo_position: PositionLogo,
    pub logo_taille: TailleLogo,
    /// Nom de l'entreprise à côté du logo (à masquer si le logo l'écrit déjà).
    pub nom_emetteur: bool,
    /// Titre du document dans la couleur (sinon en noir).
    pub titre_couleur: bool,
    pub adresse: CoteAdresse,
    pub entete_tableau: EnteteTableau,
    /// Une ligne sur deux sur fond gris clair.
    pub zebre: bool,
    pub quadrillage: Quadrillage,
    pub colonnes: ColonnesModele,
    pub titres: Titres,
    pub taille_texte: TailleTexte,
    pub marges: Marges,
    /// Références sous l'en-tête (client, contact, validité…).
    pub references: bool,
    /// Cadre à signer des devis et des bons de livraison.
    pub signature: bool,
    pub pagination: bool,
    /// Bloc de paiement des factures : filet d'origine ou encadré.
    pub paiement: StylePaiement,
    /// QR code de paiement SEPA (virement) dans le bloc de paiement.
    pub paiement_qr: bool,
    /// Échéance, pénalités, indemnité et escompte imprimés sous le bloc de paiement.
    pub paiement_mentions: bool,
}

impl Default for ReglagesModele {
    fn default() -> Self {
        Self {
            couleur: None,
            logo_position: PositionLogo::default(),
            logo_taille: TailleLogo::default(),
            nom_emetteur: true,
            titre_couleur: true,
            adresse: CoteAdresse::default(),
            entete_tableau: EnteteTableau::default(),
            zebre: false,
            quadrillage: Quadrillage::default(),
            colonnes: ColonnesModele::default(),
            titres: Titres::default(),
            taille_texte: TailleTexte::default(),
            marges: Marges::default(),
            references: true,
            signature: true,
            pagination: true,
            paiement: StylePaiement::default(),
            paiement_qr: false,
            paiement_mentions: false,
        }
    }
}

/// `#rrggbb` en minuscules, ou une erreur sur `champ`.
fn couleur_valide(champ: &str, couleur: &str) -> Resultat<String> {
    let c = couleur.trim().to_ascii_lowercase();
    let c = if c.starts_with('#') { c } else { format!("#{c}") };
    if c.len() == 7 && c[1..].chars().all(|x| x.is_ascii_hexdigit()) {
        Ok(c)
    } else {
        erreur(champ, tr!("Couleur attendue au format #RRGGBB (par exemple #1D4E89)."))
    }
}

/// Réglages nettoyés : couleur normalisée, titres sans espaces superflus (vides : d'origine).
pub fn valider_reglages(mut r: ReglagesModele) -> Resultat<ReglagesModele> {
    r.couleur = match r.couleur.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
        Some(c) => Some(couleur_valide("couleur", c)?),
        None => None,
    };
    let t = &mut r.titres;
    for (cle, titre) in [
        ("code", &mut t.code),
        ("designation", &mut t.designation),
        ("quantite", &mut t.quantite),
        ("unite", &mut t.unite),
        ("prix", &mut t.prix),
        ("remise", &mut t.remise),
        ("tva", &mut t.tva),
        ("total", &mut t.total),
    ] {
        *titre = titre.as_deref().map(str::trim).filter(|x| !x.is_empty()).map(String::from);
        if titre.as_ref().is_some_and(|x| x.chars().count() > TITRE_MAX) {
            return erreur(&format!("titres.{cle}"), tr!("Un titre de colonne fait {maximum} caractères au plus.", maximum = TITRE_MAX));
        }
    }
    Ok(r)
}

// --- Charte ---------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieCharte {
    pub couleur: String,
    pub texte_pied: Option<String>,
}

impl Default for SaisieCharte {
    fn default() -> Self {
        Self { couleur: COULEUR_DEFAUT.into(), texte_pied: None }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Label {
    pub id: i64,
    pub nom: String,
    /// Image affichable (`data:`).
    pub image: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Charte {
    pub couleur: String,
    pub texte_pied: Option<String>,
    pub labels: Vec<Label>,
}

fn saisie_charte(conn: &Connection) -> Resultat<SaisieCharte> {
    Ok(conn
        .query_row("SELECT couleur, texte_pied FROM charte_impression WHERE id = 1", [], |r| {
            Ok(SaisieCharte { couleur: r.get(0)?, texte_pied: r.get(1)? })
        })
        .optional()?
        .unwrap_or_default())
}

pub fn lire_charte(conn: &Connection) -> Resultat<Charte> {
    let s = saisie_charte(conn)?;
    let mut stmt = conn.prepare("SELECT id, nom, type, contenu FROM charte_labels ORDER BY ordre, id")?;
    let labels = stmt
        .query_map([], |r| {
            let (id, nom, mime, octets): (i64, String, String, Vec<u8>) = (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?);
            Ok(Label { id, nom, image: format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(octets)) })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(Charte { couleur: s.couleur, texte_pied: s.texte_pied, labels })
}

pub(crate) fn valider_charte(s: SaisieCharte) -> Resultat<SaisieCharte> {
    let couleur = couleur_valide("couleur", &s.couleur)?;
    let texte_pied = s.texte_pied.as_deref().map(str::trim).filter(|t| !t.is_empty()).map(String::from);
    if let Some(t) = &texte_pied {
        if t.contains(['\n', '\r']) {
            return erreur("textePied", tr!("Le texte du pied de page tient sur une ligne."));
        }
        if t.chars().count() > TEXTE_PIED_MAX {
            return erreur("textePied", tr!("Le texte du pied de page fait {maximum} caractères au plus.", maximum = TEXTE_PIED_MAX));
        }
    }
    Ok(SaisieCharte { couleur, texte_pied })
}

pub fn enregistrer_charte(conn: &Connection, s: SaisieCharte) -> Resultat<Charte> {
    let s = valider_charte(s)?;
    conn.execute("UPDATE charte_impression SET couleur = ?1, texte_pied = ?2 WHERE id = 1", params![s.couleur, s.texte_pied])?;
    lire_charte(conn)
}

pub fn ajouter_label(conn: &Connection, chemin: &Path) -> Resultat<Charte> {
    let nombre: i64 = conn.query_row("SELECT count(*) FROM charte_labels", [], |r| r.get(0))?;
    if nombre >= LABELS_MAX {
        return erreur("labels", tr!("{maximum} labels au plus : retirez-en un d'abord.", maximum = LABELS_MAX));
    }
    let taille = std::fs::metadata(chemin).map_err(|e| AppError::validation("labels", tr!("Fichier illisible : {erreur}", erreur = e)))?.len();
    if taille > LABEL_OCTETS_MAX {
        return erreur("labels", tr!("Un label ne doit pas dépasser 1 Mo."));
    }
    let octets = std::fs::read(chemin).map_err(|e| AppError::validation("labels", tr!("Fichier illisible : {erreur}", erreur = e)))?;
    let Some(mime) = type_image(&octets) else {
        return erreur("labels", tr!("Un label doit être une image PNG, JPEG ou WebP."));
    };
    let nom = chemin.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Label".into());
    conn.execute(
        "INSERT INTO charte_labels (ordre, nom, contenu, type) VALUES ((SELECT coalesce(max(ordre), 0) + 1 FROM charte_labels), ?1, ?2, ?3)",
        params![nom, octets, mime],
    )?;
    lire_charte(conn)
}

pub fn retirer_label(conn: &Connection, id: i64) -> Resultat<Charte> {
    conn.execute("DELETE FROM charte_labels WHERE id = ?1", [id])?;
    lire_charte(conn)
}

/// Les labels à imprimer : (chemin virtuel, octets), dans l'ordre.
pub(crate) fn labels_imprimes(conn: &Connection) -> Resultat<Vec<(String, Vec<u8>)>> {
    let mut stmt = conn.prepare("SELECT type, contenu FROM charte_labels ORDER BY ordre, id")?;
    let labels = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(labels
        .into_iter()
        .enumerate()
        .map(|(i, (mime, octets))| {
            let extension = match mime.as_str() {
                "image/jpeg" => "jpg",
                "image/webp" => "webp",
                _ => "png",
            };
            (format!("/labels/{i}.{extension}"), octets)
        })
        .collect())
}

// --- Style imprimé ---------------------------------------------------------------------------

/// Titres des colonnes choisis dans le modèle d'impression. Un titre absent n'est pas envoyé :
/// le gabarit imprime alors le titre par défaut dans la langue du document (`libelles`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct TitresImprimes {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub designation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quantite: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unite: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prix: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remise: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tva: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<String>,
}

/// Ce que reçoit le gabarit Typst (clé `style`) : charte, modèle et règles imposées réunis.
/// Les valeurs par défaut sont celles de la mise en page d'origine.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StyleImprime {
    pub accent: String,
    pub logo_position: PositionLogo,
    /// mm.
    pub logo_hauteur: f64,
    pub nom_emetteur: bool,
    pub titre_accent: bool,
    pub adresse_gauche: bool,
    /// Entreprise et destinataire face à face, sur la même ligne.
    pub entete_face: bool,
    pub entete_tableau: EnteteTableau,
    pub zebre: bool,
    pub quadrillage: Quadrillage,
    /// pt.
    pub taille: f64,
    /// mm.
    pub marge: f64,
    /// mm.
    pub marge_bas: f64,
    pub references: bool,
    pub signature: bool,
    pub pagination: bool,
    /// Bloc de paiement des factures.
    pub paiement: StylePaiement,
    pub titres: TitresImprimes,
    pub texte_pied: Option<String>,
    /// Chemins virtuels des labels.
    pub labels: Vec<String>,
}

impl Default for StyleImprime {
    fn default() -> Self {
        style(&ReglagesModele::default(), &SaisieCharte::default(), Vec::new())
    }
}

/// Facture et avoir : quantité, prix unitaire HT, remise et taux de TVA de chaque ligne sont
/// des mentions obligatoires (CGI, annexe II, art. 242 nonies A) : leurs colonnes restent.
pub fn colonnes_imposees(type_document: &str) -> bool {
    matches!(type_document, "facture" | "avoir")
}

/// Applique les colonnes du modèle (et les règles imposées) aux colonnes calculées d'après les lignes.
pub fn appliquer_colonnes(c: &mut Colonnes, r: &ReglagesModele, type_document: &str) {
    let impose = colonnes_imposees(type_document);
    c.code &= r.colonnes.code;
    c.unite = r.colonnes.unite;
    c.pu = impose || r.colonnes.prix;
    c.remise &= impose || r.colonnes.remise;
    c.tva &= impose || r.colonnes.tva;
}

pub fn style(r: &ReglagesModele, charte: &SaisieCharte, labels: Vec<String>) -> StyleImprime {
    let t = &r.titres;
    let texte_pied = charte.texte_pied.clone().filter(|t| !t.trim().is_empty());
    let marge_bas = MARGE_BAS
        + if labels.is_empty() { 0.0 } else { MARGE_LABELS }
        + if texte_pied.is_some() { MARGE_TEXTE_PIED } else { 0.0 };
    StyleImprime {
        accent: r.couleur.clone().unwrap_or_else(|| charte.couleur.clone()),
        logo_position: r.logo_position,
        logo_hauteur: r.logo_taille.mm(),
        nom_emetteur: r.nom_emetteur,
        titre_accent: r.titre_couleur,
        adresse_gauche: r.adresse == CoteAdresse::Gauche,
        entete_face: r.adresse == CoteAdresse::Face,
        entete_tableau: r.entete_tableau,
        zebre: r.zebre,
        quadrillage: r.quadrillage,
        taille: r.taille_texte.pt(),
        marge: r.marges.mm(),
        marge_bas,
        references: r.references,
        signature: r.signature,
        pagination: r.pagination,
        paiement: r.paiement,
        titres: TitresImprimes {
            code: t.code.clone(),
            designation: t.designation.clone(),
            quantite: t.quantite.clone(),
            unite: t.unite.clone(),
            prix: t.prix.clone(),
            remise: t.remise.clone(),
            tva: t.tva.clone(),
            total: t.total.clone(),
        },
        texte_pied,
        labels,
    }
}

/// Style d'un rendu, réglages du modèle (colonnes) et fichiers à lui fournir (labels).
pub struct Habillage {
    pub style: StyleImprime,
    pub reglages: ReglagesModele,
    pub fichiers: Vec<(String, Vec<u8>)>,
}

impl Habillage {
    /// Le même habillage sans les labels ni le QR code de paiement (une image illisible ne
    /// bloque jamais l'impression).
    pub fn sans_labels(&self) -> Self {
        let mut style = self.style.clone();
        if !style.labels.is_empty() {
            style.labels.clear();
            style.marge_bas -= MARGE_LABELS;
        }
        let reglages = ReglagesModele { paiement_qr: false, ..self.reglages.clone() };
        Self { style, reglages, fichiers: Vec::new() }
    }
}

/// Le style JSON d'un rendu, sans ses labels (et sans la marge qu'ils demandent).
pub fn retirer_labels_json(style: &mut serde_json::Value) {
    let avait = style["labels"].as_array().is_some_and(|l| !l.is_empty());
    if avait {
        style["labels"] = serde_json::Value::Array(Vec::new());
        if let Some(m) = style["margeBas"].as_f64() {
            style["margeBas"] = serde_json::json!(m - MARGE_LABELS);
        }
    }
}

/// Habillage d'un modèle avec la charte donnée (aperçu, telle que saisie) ou celle de la base,
/// son texte de pied dans `langue` (celle du document).
pub fn habillage(conn: &Connection, r: &ReglagesModele, charte: Option<&SaisieCharte>, langue: Langue) -> Resultat<Habillage> {
    let enregistree;
    let charte = match charte {
        Some(c) => c,
        None => {
            let mut c = saisie_charte(conn)?;
            c.texte_pied = textes::traduit_option(conn, "charte_impression", 1, "texte_pied", langue, c.texte_pied.as_deref());
            enregistree = c;
            &enregistree
        }
    };
    let fichiers = labels_imprimes(conn)?;
    let chemins = fichiers.iter().map(|(c, _)| c.clone()).collect();
    Ok(Habillage { style: style(r, charte, chemins), reglages: r.clone(), fichiers })
}

/// Habillage des courriers (lettres, relevés, reçus, bordereaux, états) : la charte seule, dans
/// la langue du courrier.
pub fn habillage_charte(conn: &Connection, langue: Langue) -> Resultat<Habillage> {
    habillage(conn, &ReglagesModele::default(), None, langue)
}

// --- Modèles enregistrés ------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModeleResume {
    pub id: i64,
    pub nom: String,
    pub archive: bool,
    pub standard: bool,
    /// Types de document dont c'est le modèle par défaut.
    pub defauts: Vec<String>,
    /// Documents qui l'ont choisi.
    pub documents: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModeleImpression {
    pub id: i64,
    pub nom: String,
    pub archive: bool,
    pub standard: bool,
    pub defauts: Vec<String>,
    pub documents: i64,
    pub reglages: ReglagesModele,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieModele {
    pub nom: String,
    pub reglages: ReglagesModele,
    /// Types de document dont il devient le modèle par défaut (les autres ne le sont plus).
    pub defauts: Vec<String>,
}

fn defauts_de(conn: &Connection, id: i64) -> Resultat<Vec<String>> {
    let mut stmt = conn.prepare("SELECT type_document FROM modeles_impression_defauts WHERE modele_id = ?1")?;
    let mut types = stmt.query_map([id], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
    types.sort_by_key(|t| TYPES.iter().position(|x| x == t));
    Ok(types)
}

fn documents_de(conn: &Connection, id: i64) -> Resultat<i64> {
    Ok(conn.query_row(
        "SELECT (SELECT count(*) FROM documents_vente WHERE modele_impression_id = ?1)
              + (SELECT count(*) FROM documents_achat WHERE modele_impression_id = ?1)",
        [id],
        |r| r.get(0),
    )?)
}

/// Réglages enregistrés (un JSON illisible donne ceux de « Standard »).
fn reglages_json(json: &str) -> ReglagesModele {
    serde_json::from_str(json).unwrap_or_default()
}

pub fn lister(conn: &Connection) -> Resultat<Vec<ModeleResume>> {
    let mut stmt = conn.prepare("SELECT id, nom, archive FROM modeles_impression ORDER BY id <> 1, nom COLLATE NOCASE")?;
    let lignes = stmt
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, bool>(2)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    lignes
        .into_iter()
        .map(|(id, nom, archive)| {
            Ok(ModeleResume { id, nom, archive, standard: id == STANDARD, defauts: defauts_de(conn, id)?, documents: documents_de(conn, id)? })
        })
        .collect()
}

pub fn lire(conn: &Connection, id: i64) -> Resultat<ModeleImpression> {
    let (nom, archive, reglages): (String, bool, String) = conn
        .query_row("SELECT nom, archive, reglages FROM modeles_impression WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Modèle d'impression introuvable.")))?;
    Ok(ModeleImpression {
        id,
        nom,
        archive,
        standard: id == STANDARD,
        defauts: defauts_de(conn, id)?,
        documents: documents_de(conn, id)?,
        reglages: reglages_json(&reglages),
    })
}

fn nom_valide(conn: &Connection, nom: &str, id: Option<i64>) -> Resultat<String> {
    let nom = nom.trim().to_string();
    if nom.is_empty() {
        return erreur("nom", tr!("Donnez un nom au modèle."));
    }
    if nom.chars().count() > NOM_MAX {
        return erreur("nom", tr!("Le nom fait {maximum} caractères au plus.", maximum = NOM_MAX));
    }
    let pris: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM modeles_impression WHERE nom = ?1 COLLATE NOCASE AND id IS NOT ?2)",
        params![nom, id],
        |r| r.get(0),
    )?;
    if pris {
        return erreur("nom", tr!("Un modèle s'appelle déjà « {nom} ».", nom = nom));
    }
    Ok(nom)
}

/// Un nouveau modèle, vide (comme « Standard ») ou copié d'un autre (`depuis`).
pub fn creer(conn: &Connection, nom: &str, depuis: Option<i64>) -> Resultat<ModeleImpression> {
    let nom = nom_valide(conn, nom, None)?;
    let reglages = match depuis {
        Some(source) => serde_json::to_string(&lire(conn, source)?.reglages).map_err(|e| AppError::base(e.to_string()))?,
        None => "{}".to_string(),
    };
    conn.execute("INSERT INTO modeles_impression (nom, reglages) VALUES (?1, ?2)", params![nom, reglages])?;
    lire(conn, conn.last_insert_rowid())
}

pub fn enregistrer(conn: &mut Connection, id: i64, s: SaisieModele) -> Resultat<ModeleImpression> {
    let modele = lire(conn, id)?;
    let nom = nom_valide(conn, &s.nom, Some(id))?;
    if id == STANDARD && nom != modele.nom {
        return erreur("nom", tr!("Le modèle « Standard » garde son nom."));
    }
    let reglages = valider_reglages(s.reglages)?;
    for t in &s.defauts {
        if !TYPES.contains(&t.as_str()) {
            return erreur("defauts", tr!("Type de document inconnu : {type_document}.", type_document = t));
        }
    }
    if modele.archive && !s.defauts.is_empty() {
        return erreur("defauts", tr!("Un modèle archivé n'est le modèle par défaut d'aucun document."));
    }
    let json = serde_json::to_string(&reglages).map_err(|e| AppError::base(e.to_string()))?;
    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE modeles_impression SET nom = ?1, reglages = ?2, modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?3",
        params![nom, json, id],
    )?;
    tx.execute("DELETE FROM modeles_impression_defauts WHERE modele_id = ?1", [id])?;
    for t in &s.defauts {
        tx.execute(
            "INSERT INTO modeles_impression_defauts (type_document, modele_id) VALUES (?1, ?2)
             ON CONFLICT (type_document) DO UPDATE SET modele_id = excluded.modele_id",
            params![t, id],
        )?;
    }
    tx.commit()?;
    lire(conn, id)
}

pub fn archiver(conn: &Connection, id: i64, archive: bool) -> Resultat<ModeleImpression> {
    let modele = lire(conn, id)?;
    if id == STANDARD {
        return erreur("id", tr!("Le modèle « Standard » ne s'archive pas."));
    }
    if archive && !modele.defauts.is_empty() {
        return erreur("id", tr!("C'est un modèle par défaut : choisissez-en un autre pour ces documents avant de l'archiver."));
    }
    conn.execute("UPDATE modeles_impression SET archive = ?1 WHERE id = ?2", params![archive, id])?;
    lire(conn, id)
}

pub fn supprimer(conn: &Connection, id: i64) -> Resultat<()> {
    lire(conn, id)?;
    if id == STANDARD {
        return erreur("id", tr!("Le modèle « Standard » ne se supprime pas."));
    }
    let documents = documents_de(conn, id)?;
    if documents > 0 {
        let message = if documents > 1 {
            tr!("Ce modèle est choisi sur {nombre} documents : archivez-le plutôt, ils le garderont.", nombre = documents)
        } else {
            tr!("Ce modèle est choisi sur {nombre} document : archivez-le plutôt, ils le garderont.", nombre = documents)
        };
        return erreur("id", message);
    }
    conn.execute("DELETE FROM modeles_impression WHERE id = ?1", [id])?;
    Ok(())
}

// --- Modèle d'un document ------------------------------------------------------------------

/// D'où vient le modèle d'un document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Document,
    Client,
    Fournisseur,
    Defaut,
    Standard,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModeleEffectif {
    pub id: i64,
    pub nom: String,
    pub source: Source,
    #[serde(skip)]
    pub reglages: ReglagesModele,
}

fn modele_si_present(conn: &Connection, id: Option<i64>) -> Resultat<Option<(i64, String, ReglagesModele)>> {
    let Some(id) = id else { return Ok(None) };
    Ok(conn
        .query_row("SELECT nom, reglages FROM modeles_impression WHERE id = ?1", [id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })
        .optional()?
        .map(|(nom, json)| (id, nom, reglages_json(&json))))
}

/// Le modèle retenu : celui du document, sinon du client ou du fournisseur, sinon le modèle par
/// défaut du type de document, sinon « Standard ».
pub fn effectif(conn: &Connection, type_document: &str, document: Option<i64>, tiers: Option<(Source, i64)>) -> Resultat<ModeleEffectif> {
    let defaut: Option<i64> =
        conn.query_row("SELECT modele_id FROM modeles_impression_defauts WHERE type_document = ?1", [type_document], |r| r.get(0)).optional()?;
    let candidats = [(Source::Document, document), (tiers.map(|t| t.0).unwrap_or(Source::Client), tiers.map(|t| t.1)), (Source::Defaut, defaut)];
    for (source, id) in candidats {
        if let Some((id, nom, reglages)) = modele_si_present(conn, id)? {
            return Ok(ModeleEffectif { id, nom, source, reglages });
        }
    }
    let (id, nom, reglages) = modele_si_present(conn, Some(STANDARD))?.unwrap_or((STANDARD, "Standard".into(), ReglagesModele::default()));
    Ok(ModeleEffectif { id, nom, source: Source::Standard, reglages })
}

/// Document de vente ou d'achat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cible {
    Vente,
    Achat,
    Client,
    Fournisseur,
}

impl Cible {
    fn table(self) -> &'static str {
        match self {
            Self::Vente => "documents_vente",
            Self::Achat => "documents_achat",
            Self::Client => "clients",
            Self::Fournisseur => "fournisseurs",
        }
    }
}

/// Le modèle d'un document enregistré (de vente ou d'achat).
pub fn pour_document(conn: &Connection, cible: Cible, id: i64) -> Resultat<ModeleEffectif> {
    let sql = match cible {
        Cible::Vente => {
            "SELECT d.type, d.modele_impression_id, c.modele_impression_id
               FROM documents_vente d LEFT JOIN clients c ON c.id = d.client_id WHERE d.id = ?1"
        }
        Cible::Achat => {
            "SELECT d.type, d.modele_impression_id, f.modele_impression_id
               FROM documents_achat d LEFT JOIN fournisseurs f ON f.id = d.fournisseur_id WHERE d.id = ?1"
        }
        _ => return erreur("cible", tr!("Document de vente ou d'achat attendu.")),
    };
    let (type_document, document, tiers): (String, Option<i64>, Option<i64>) = conn
        .query_row(sql, [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Document introuvable.")))?;
    let source_tiers = if cible == Cible::Vente { Source::Client } else { Source::Fournisseur };
    effectif(conn, &type_document, document, tiers.map(|t| (source_tiers, t)))
}

/// Modèle d'un document qui n'est pas (encore) enregistré : celui du type de document.
pub fn par_defaut(conn: &Connection, type_document: &str) -> Resultat<ModeleEffectif> {
    effectif(conn, type_document, None, None)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChoixModele {
    /// Modèle choisi sur ce document, ce client ou ce fournisseur ; aucun : selon le type.
    pub choisi: Option<i64>,
    /// Document : le modèle qui s'imprimera, et d'où il vient.
    pub effectif: Option<ModeleEffectif>,
    /// Facture ou avoir émis : son PDF est figé, le modèle ne change plus.
    pub fige: bool,
}

pub fn choix(conn: &Connection, cible: Cible, id: i64) -> Resultat<ChoixModele> {
    let choisi: Option<i64> = conn
        .query_row(&format!("SELECT modele_impression_id FROM {} WHERE id = ?1", cible.table()), [id], |r| r.get(0))
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Élément introuvable.")))?;
    let (effectif, fige) = match cible {
        Cible::Vente | Cible::Achat => (Some(pour_document(conn, cible, id)?), cible == Cible::Vente && vente_figee(conn, id)?),
        _ => (None, false),
    };
    Ok(ChoixModele { choisi, effectif, fige })
}

fn vente_figee(conn: &Connection, id: i64) -> Resultat<bool> {
    Ok(conn.query_row("SELECT type IN ('facture', 'avoir') AND etat = 'emis' FROM documents_vente WHERE id = ?1", [id], |r| r.get(0))?)
}

/// Choisit le modèle d'un document, d'un client ou d'un fournisseur (`None` : selon le type).
pub fn choisir(conn: &Connection, cible: Cible, id: i64, modele: Option<i64>) -> Resultat<ChoixModele> {
    if let Some(m) = modele {
        let archive: bool = conn
            .query_row("SELECT archive FROM modeles_impression WHERE id = ?1", [m], |r| r.get(0))
            .optional()?
            .ok_or_else(|| AppError::validation("modele", tr!("Modèle d'impression introuvable.")))?;
        let actuel = choix(conn, cible, id)?.choisi;
        if archive && actuel != Some(m) {
            return erreur("modele", tr!("Ce modèle est archivé : choisissez-en un autre."));
        }
    }
    if cible == Cible::Vente && vente_figee(conn, id)? {
        return erreur("modele", tr!("Une facture ou un avoir émis garde son PDF d'origine : son modèle ne change plus."));
    }
    let n = conn.execute(&format!("UPDATE {} SET modele_impression_id = ?1 WHERE id = ?2", cible.table()), params![modele, id])?;
    if n == 0 {
        return erreur("id", tr!("Élément introuvable."));
    }
    choix(conn, cible, id)
}

// --- Commandes ---------------------------------------------------------------------------------

#[tauri::command]
pub async fn lister_modeles_impression(db: State<'_, Db>) -> Resultat<Vec<ModeleResume>> {
    lister(&*db.connexion()?)
}

#[tauri::command]
pub async fn lire_modele_impression(db: State<'_, Db>, id: i64) -> Resultat<ModeleImpression> {
    lire(&*db.connexion()?, id)
}

#[tauri::command]
pub async fn creer_modele_impression(db: State<'_, Db>, nom: String, depuis: Option<i64>) -> Resultat<ModeleImpression> {
    creer(&*db.connexion()?, &nom, depuis)
}

#[tauri::command]
pub async fn enregistrer_modele_impression(db: State<'_, Db>, id: i64, modele: SaisieModele) -> Resultat<ModeleImpression> {
    enregistrer(&mut *db.connexion()?, id, modele)
}

#[tauri::command]
pub async fn archiver_modele_impression(db: State<'_, Db>, id: i64, archive: bool) -> Resultat<ModeleImpression> {
    archiver(&*db.connexion()?, id, archive)
}

#[tauri::command]
pub async fn supprimer_modele_impression(db: State<'_, Db>, id: i64) -> Resultat<()> {
    supprimer(&*db.connexion()?, id)
}

#[tauri::command]
pub async fn lire_charte_impression(db: State<'_, Db>) -> Resultat<Charte> {
    lire_charte(&*db.connexion()?)
}

#[tauri::command]
pub async fn enregistrer_charte_impression(db: State<'_, Db>, charte: SaisieCharte) -> Resultat<Charte> {
    enregistrer_charte(&*db.connexion()?, charte)
}

#[tauri::command]
pub async fn ajouter_label_charte(db: State<'_, Db>, chemin: String) -> Resultat<Charte> {
    ajouter_label(&*db.connexion()?, Path::new(&chemin))
}

#[tauri::command]
pub async fn retirer_label_charte(db: State<'_, Db>, id: i64) -> Resultat<Charte> {
    retirer_label(&*db.connexion()?, id)
}

#[tauri::command]
pub async fn lire_choix_modele_impression(db: State<'_, Db>, cible: Cible, id: i64) -> Resultat<ChoixModele> {
    choix(&*db.connexion()?, cible, id)
}

#[tauri::command]
pub async fn choisir_modele_impression(db: State<'_, Db>, cible: Cible, id: i64, modele: Option<i64>) -> Resultat<ChoixModele> {
    choisir(&*db.connexion()?, cible, id, modele)
}
