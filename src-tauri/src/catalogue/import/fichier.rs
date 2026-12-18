//! Lecture d'un fichier de tarifs : format reconnu à sa signature (un « .xls » qui est en
//! fait un CSV est lu comme un CSV), encodage et séparateur d'un CSV détectés, feuille d'un
//! classeur Excel (xlsx lu en flux, sans charger toute la feuille).

use std::io::Read;
use std::path::Path;

use calamine::{open_workbook, Data, DataRef, Reader, Xls, Xlsx};
use serde::{Deserialize, Serialize};

use super::valeurs::Cellule;
use crate::error::{AppError, Resultat};

/// 200 Mo au plus.
pub const TAILLE_MAX: u64 = 200 * 1024 * 1024;

/// Lignes lues au plus (un tarif en compte quelques centaines de milliers) : au-delà, la mémoire
/// ne suffirait plus (sixième audit : 200 Mo de lignes « x » demandaient plus de 10 Go).
pub const LIGNES_MAX: usize = 1_000_000;

/// Cellules d'un classeur .xls au plus : il lit chaque feuille en entier, cellules vides
/// comprises (sixième audit : deux cellules éloignées allouaient 3 Go).
const CELLULES_XLS_MAX: usize = 5_000_000;

/// Taille décompressée d'un classeur .xlsx au plus (sixième audit : quelques Mo de chaînes
/// répétées se décompressaient en Go).
const DECOMPRESSE_MAX: u64 = 1024 * 1024 * 1024;

fn trop_de_lignes() -> AppError {
    AppError::validation("fichier", crate::tr!("Plus de {nombre} lignes : découpez le fichier.", nombre = LIGNES_MAX))
}

/// Colonnes lues au plus : une seule cellule en colonne XFD faisait allouer 16 384 cellules à
/// chaque ligne (audit).
pub const COLONNES_MAX: usize = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    Csv,
    Xlsx,
    Xls,
}

impl Format {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Xlsx => "xlsx",
            Self::Xls => "xls",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Encodage {
    Utf8,
    Utf16Le,
    Utf16Be,
    Windows1252,
}

/// Réglages de lecture ; vides : détectés.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lecture {
    #[serde(default)]
    pub feuille: Option<String>,
    #[serde(default)]
    pub encodage: Option<Encodage>,
    /// « ; », « , », « \t » ou « | ».
    #[serde(default)]
    pub separateur: Option<String>,
    /// Numéro (à partir de 1) de la ligne d'en-tête.
    #[serde(default)]
    pub ligne_entete: Option<usize>,
    #[serde(default)]
    pub virgule_decimale: Option<bool>,
}

/// Les lignes lues d'un fichier, avec ce qui a été détecté.
#[derive(Debug, Clone, PartialEq)]
pub struct Feuille {
    pub format: Format,
    pub feuilles: Vec<String>,
    pub feuille: Option<String>,
    pub encodage: Option<Encodage>,
    pub separateur: Option<char>,
    /// (numéro de ligne dans le fichier, cellules).
    pub lignes: Vec<(usize, Vec<Cellule>)>,
}

fn erreur<T>(message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation("fichier", message))
}

/// Erreur d'ouverture en français (fichier ouvert dans Excel : erreur 32 de Windows).
fn erreur_ouverture(e: &std::io::Error) -> AppError {
    match e.kind() {
        std::io::ErrorKind::NotFound => AppError::validation("fichier", crate::tr!("Fichier introuvable.")),
        _ if e.raw_os_error() == Some(32) || e.raw_os_error() == Some(33) => {
            AppError::validation("fichier", crate::tr!("Le fichier est ouvert dans une autre application : fermez-le puis réessayez."))
        }
        _ => AppError::validation("fichier", crate::tr!("Lecture du fichier impossible : {erreur}", erreur = e)),
    }
}

/// Format d'après les premiers octets.
pub fn format_de(chemin: &Path) -> Resultat<Format> {
    let meta = std::fs::metadata(chemin).map_err(|e| erreur_ouverture(&e))?;
    if meta.len() > TAILLE_MAX {
        return erreur(crate::tr!("Fichier trop volumineux (plus de 200 Mo)."));
    }
    if meta.len() == 0 {
        return erreur(crate::tr!("Ce fichier est vide."));
    }
    let mut debut = [0u8; 8];
    let mut f = std::fs::File::open(chemin).map_err(|e| erreur_ouverture(&e))?;
    let n = f.read(&mut debut).map_err(|e| erreur_ouverture(&e))?;
    Ok(match &debut[..n] {
        [0x50, 0x4B, 0x03, 0x04, ..] => Format::Xlsx,
        [0xD0, 0xCF, 0x11, 0xE0, ..] => Format::Xls,
        _ => Format::Csv,
    })
}

/// Lit le fichier : toutes les lignes, ou les `limite` premières.
pub fn lire(chemin: &Path, lecture: &Lecture, limite: Option<usize>) -> Resultat<Feuille> {
    match format_de(chemin)? {
        Format::Csv => lire_csv(chemin, lecture, limite),
        Format::Xlsx => lire_xlsx(chemin, lecture, limite),
        Format::Xls => lire_xls(chemin, lecture, limite),
    }
}

// --- CSV -----------------------------------------------------------------------------

/// Encodage d'un texte : BOM, sinon UTF-8 valide, sinon Windows-1252.
pub fn detecter_encodage(octets: &[u8]) -> Encodage {
    match octets {
        [0xEF, 0xBB, 0xBF, ..] => Encodage::Utf8,
        [0xFF, 0xFE, ..] => Encodage::Utf16Le,
        [0xFE, 0xFF, ..] => Encodage::Utf16Be,
        _ if std::str::from_utf8(octets).is_ok() => Encodage::Utf8,
        _ => Encodage::Windows1252,
    }
}

pub fn decoder(octets: &[u8], encodage: Encodage) -> String {
    let codage = match encodage {
        Encodage::Utf8 => encoding_rs::UTF_8,
        Encodage::Utf16Le => encoding_rs::UTF_16LE,
        Encodage::Utf16Be => encoding_rs::UTF_16BE,
        Encodage::Windows1252 => encoding_rs::WINDOWS_1252,
    };
    // `decode` retire le BOM de l'encodage choisi.
    codage.decode(octets).0.into_owned()
}

/// Nombre de séparateurs hors guillemets, par ligne.
fn compter(ligne: &str, sep: char) -> usize {
    let mut dedans = false;
    ligne
        .chars()
        .filter(|&c| {
            if c == '"' {
                dedans = !dedans;
            }
            c == sep && !dedans
        })
        .count()
}

/// Séparateur : celui qui donne le plus souvent le même nombre (non nul) de colonnes sur les
/// 50 premières lignes non vides.
pub fn detecter_separateur(texte: &str) -> char {
    let lignes: Vec<&str> = texte.lines().filter(|l| !l.trim().is_empty()).take(50).collect();
    let mut meilleur = (';', 0usize, 0usize);
    for sep in [';', ',', '\t', '|'] {
        let mut frequences: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
        for l in &lignes {
            let n = compter(l, sep);
            if n > 0 {
                *frequences.entry(n).or_default() += 1;
            }
        }
        if let Some((&colonnes, &lignes_ok)) = frequences.iter().max_by_key(|(n, f)| (**f, **n)) {
            if lignes_ok > meilleur.1 || (lignes_ok == meilleur.1 && colonnes > meilleur.2) {
                meilleur = (sep, lignes_ok, colonnes);
            }
        }
    }
    meilleur.0
}

fn separateur_choisi(lecture: &Lecture) -> Option<char> {
    lecture.separateur.as_deref().and_then(|s| match s {
        "\\t" | "tab" | "tabulation" => Some('\t'),
        s => s.chars().next(),
    })
}

fn lire_csv(chemin: &Path, lecture: &Lecture, limite: Option<usize>) -> Resultat<Feuille> {
    let octets = std::fs::read(chemin).map_err(|e| erreur_ouverture(&e))?;
    let encodage = lecture.encodage.unwrap_or_else(|| detecter_encodage(&octets));
    let texte = decoder(&octets, encodage);
    if texte.bytes().filter(|&b| b == b'\n').count() > LIGNES_MAX {
        return Err(trop_de_lignes());
    }
    let separateur = separateur_choisi(lecture).unwrap_or_else(|| detecter_separateur(&texte));
    let mut lecteur = csv::ReaderBuilder::new()
        .delimiter(separateur as u8)
        .has_headers(false)
        .flexible(true)
        .from_reader(texte.as_bytes());
    // Numéro de ligne d'un enregistrement d'après sa position (les lignes vides comptent).
    let debuts_de_ligne: Vec<usize> = std::iter::once(0).chain(texte.match_indices('\n').map(|(i, _)| i + 1)).collect();
    // La position d'un enregistrement peut précéder les lignes vides sautées avant lui.
    let octets_texte = texte.as_bytes();
    let numero_de = |mut octet: usize| {
        while octet < octets_texte.len() && matches!(octets_texte[octet], b'\n' | b'\r') {
            octet += 1;
        }
        debuts_de_ligne.partition_point(|&d| d <= octet)
    };
    let mut lignes = Vec::new();
    for enregistrement in lecteur.records() {
        let enregistrement = enregistrement.map_err(|e| AppError::validation("fichier", crate::tr!("Fichier CSV illisible : {erreur}", erreur = e)))?;
        let numero = enregistrement.position().map(|p| numero_de(p.byte() as usize)).unwrap_or(lignes.len() + 1);
        let cellules: Vec<Cellule> = enregistrement
            .iter()
            .take(COLONNES_MAX)
            .map(|c| if c.trim().is_empty() { Cellule::Vide } else { Cellule::Texte(c.to_string()) })
            .collect();
        lignes.push((numero, cellules));
        if limite.is_some_and(|l| lignes.len() >= l) {
            break;
        }
    }
    Ok(Feuille { format: Format::Csv, feuilles: Vec::new(), feuille: None, encodage: Some(encodage), separateur: Some(separateur), lignes })
}

// --- Excel ---------------------------------------------------------------------------

/// Feuille commerce d'un classeur FAB-DIS : (nom, version).
pub fn feuille_fabdis(feuilles: &[String]) -> Option<(String, &'static str)> {
    feuilles.iter().find_map(|f| match f.trim().to_ascii_uppercase().as_str() {
        "B01_COMMERCE" => Some((f.clone(), "3.0")),
        "01_COMMERCE" => Some((f.clone(), "2.3")),
        _ => None,
    })
}

fn feuille_a_lire(feuilles: &[String], lecture: &Lecture) -> Resultat<String> {
    if let Some(f) = &lecture.feuille {
        if let Some(trouvee) = feuilles.iter().find(|x| x.eq_ignore_ascii_case(f)) {
            return Ok(trouvee.clone());
        }
        return erreur(crate::tr!("La feuille « {feuille} » n'est plus dans ce classeur.", feuille = f));
    }
    feuille_fabdis(feuilles)
        .map(|(f, _)| f)
        .or_else(|| feuilles.first().cloned())
        .ok_or_else(|| AppError::validation("fichier", crate::tr!("Ce classeur n'a aucune feuille.")))
}

fn cellule_data(d: &Data) -> Cellule {
    match d {
        Data::Int(i) => Cellule::Nombre(*i as f64),
        Data::Float(f) => Cellule::Nombre(*f),
        Data::String(s) | Data::DateTimeIso(s) | Data::DurationIso(s) => {
            if s.trim().is_empty() {
                Cellule::Vide
            } else {
                Cellule::Texte(s.clone())
            }
        }
        Data::Bool(b) => Cellule::Booleen(*b),
        Data::DateTime(dt) if dt.is_datetime() => {
            let (a, m, j, ..) = dt.to_ymd_hms_milli();
            Cellule::Texte(format!("{a:04}-{m:02}-{j:02}"))
        }
        Data::DateTime(dt) => Cellule::Nombre(dt.as_f64()),
        Data::Error(_) | Data::Empty => Cellule::Vide,
    }
}

fn cellule_ref(d: &DataRef<'_>) -> Cellule {
    match d {
        DataRef::SharedString(s) => {
            if s.trim().is_empty() {
                Cellule::Vide
            } else {
                Cellule::Texte((*s).to_string())
            }
        }
        autre => cellule_data(&Data::from(autre.clone())),
    }
}

fn ouvrir_excel_erreur(e: impl std::fmt::Display) -> AppError {
    let message = e.to_string();
    if message.contains("os error 32") || message.contains("os error 33") {
        AppError::validation("fichier", crate::tr!("Le fichier est ouvert dans une autre application : fermez-le puis réessayez."))
    } else {
        AppError::validation("fichier", crate::tr!("Classeur Excel illisible : {message}", message = message))
    }
}

/// Lignes lues d'un classeur, dans l'ordre, cellules vides comblées.
fn ajouter(lignes: &mut Vec<(usize, Vec<Cellule>)>, ligne: u32, colonne: u32, cellule: Cellule) {
    let numero = ligne as usize + 1;
    if lignes.last().is_none_or(|(n, _)| *n != numero) {
        lignes.push((numero, Vec::new()));
    }
    let cellules = &mut lignes.last_mut().expect("ligne ajoutée").1;
    let colonne = colonne as usize;
    if colonne >= COLONNES_MAX {
        return;
    }
    if cellules.len() <= colonne {
        cellules.resize(colonne + 1, Cellule::Vide);
    }
    cellules[colonne] = cellule;
}

/// Taille décompressée annoncée par l'archive d'un classeur .xlsx, contrôlée avant de l'ouvrir.
fn verifier_archive(chemin: &Path) -> Resultat<()> {
    let fichier = std::fs::File::open(chemin).map_err(|e| erreur_ouverture(&e))?;
    let mut archive = zip::ZipArchive::new(std::io::BufReader::new(fichier)).map_err(ouvrir_excel_erreur)?;
    let mut total: u64 = 0;
    for i in 0..archive.len() {
        total = total.saturating_add(archive.by_index_raw(i).map_err(ouvrir_excel_erreur)?.size());
    }
    if total > DECOMPRESSE_MAX {
        return Err(AppError::validation("fichier", crate::tr!("Classeur trop volumineux une fois décompressé (1 Go au plus) : découpez-le.")));
    }
    Ok(())
}

fn lire_xlsx(chemin: &Path, lecture: &Lecture, limite: Option<usize>) -> Resultat<Feuille> {
    verifier_archive(chemin)?;
    let mut classeur: Xlsx<_> = open_workbook(chemin).map_err(ouvrir_excel_erreur)?;
    let feuilles = classeur.sheet_names();
    let feuille = feuille_a_lire(&feuilles, lecture)?;
    let mut lignes: Vec<(usize, Vec<Cellule>)> = Vec::new();
    {
        let mut lecteur = classeur.worksheet_cells_reader(&feuille).map_err(ouvrir_excel_erreur)?;
        while let Some(c) = lecteur.next_cell().map_err(ouvrir_excel_erreur)? {
            let (ligne, colonne) = c.get_position();
            if limite.is_some_and(|l| ligne as usize >= l) {
                break;
            }
            let cellule = cellule_ref(c.get_value());
            if cellule.est_vide() {
                continue;
            }
            // Une cellule vide mais mise en forme, tout en bas, ne compte pas (relecture).
            if ligne as usize >= LIGNES_MAX {
                return Err(trop_de_lignes());
            }
            ajouter(&mut lignes, ligne, colonne, cellule);
        }
    }
    Ok(Feuille { format: Format::Xlsx, feuilles, feuille: Some(feuille), encodage: None, separateur: None, lignes })
}

fn lire_xls(chemin: &Path, lecture: &Lecture, limite: Option<usize>) -> Resultat<Feuille> {
    let fichier = std::fs::File::open(chemin).map_err(|e| erreur_ouverture(&e))?;
    let mut options = calamine::XlsOptions::default();
    options.max_cells = CELLULES_XLS_MAX;
    let mut classeur = Xls::new_with_options(std::io::BufReader::new(fichier), options).map_err(ouvrir_excel_erreur)?;
    let feuilles = classeur.sheet_names();
    let feuille = feuille_a_lire(&feuilles, lecture)?;
    let plage = classeur.worksheet_range(&feuille).map_err(ouvrir_excel_erreur)?;
    let (debut_ligne, debut_colonne) = plage.start().unwrap_or((0, 0));
    let mut lignes: Vec<(usize, Vec<Cellule>)> = Vec::new();
    for (i, rang) in plage.rows().enumerate() {
        let ligne = debut_ligne + i as u32;
        if limite.is_some_and(|l| ligne as usize >= l) {
            break;
        }
        for (j, d) in rang.iter().enumerate() {
            let cellule = cellule_data(d);
            if !cellule.est_vide() {
                ajouter(&mut lignes, ligne, debut_colonne + j as u32, cellule);
            }
        }
    }
    Ok(Feuille { format: Format::Xls, feuilles, feuille: Some(feuille), encodage: None, separateur: None, lignes })
}
