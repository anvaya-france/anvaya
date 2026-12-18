//! Export des listes en CSV et en XLSX, dans la langue de l'interface.
//!
//! Le frontend envoie les colonnes visibles et les lignes filtrées ; les valeurs
//! sont déjà « brutes » : texte, nombre (montants en euros) ou date ISO.
//!
//! Le CSV suit les réglages d'Excel de la langue : séparateur « ; » et virgule décimale en
//! français et en espagnol, « , » et point décimal en anglais ; dates jj/mm/aaaa partout.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use rust_xlsxwriter::{Color, ExcelDateTime, Format, FormatBorder, Workbook};
use serde::Deserialize;
use serde_json::Value;

use crate::error::{AppError, Resultat};
use crate::i18n::Langue;
use crate::tr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormatExport {
    Csv,
    Xlsx,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypeColonne {
    Texte,
    Nombre,
    Montant,
    Date,
    Statut,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ColonneExport {
    pub libelle: String,
    #[serde(rename = "type")]
    pub type_colonne: TypeColonne,
    /// Décimales maximales d'un montant (2 par défaut, 4 pour un prix unitaire).
    #[serde(default)]
    pub decimales: Option<u32>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DemandeExport {
    pub format: FormatExport,
    pub chemin: String,
    pub titre: String,
    pub colonnes: Vec<ColonneExport>,
    pub lignes: Vec<Vec<Value>>,
}

pub fn exporter(demande: &DemandeExport) -> Resultat<()> {
    exporter_dans(demande, crate::i18n::langue_interface())
}

/// Export dans une langue donnée (les tests la passent ici, sans changer la langue globale).
fn exporter_dans(demande: &DemandeExport, langue: Langue) -> Resultat<()> {
    let chemin = Path::new(&demande.chemin);
    match demande.format {
        FormatExport::Csv => ecrire_csv(chemin, demande, langue),
        FormatExport::Xlsx => ecrire_xlsx(chemin, demande, langue),
    }
}

#[tauri::command]
pub async fn exporter_liste(demande: DemandeExport) -> Resultat<()> {
    exporter(&demande)
}

fn erreur_fichier(chemin: &Path, e: impl std::fmt::Display) -> AppError {
    AppError::base(tr!("Impossible d'écrire le fichier « {fichier} » : {erreur}", fichier = chemin.display(), erreur = e))
}

/// `2026-12-10` (ou `2026-12-10T…`) → (2026, 12, 10).
fn date_iso(valeur: &str) -> Option<(u16, u8, u8)> {
    let annee = valeur.get(0..4)?.parse().ok()?;
    let mois = valeur.get(5..7)?.parse().ok()?;
    let jour = valeur.get(8..10)?.parse().ok()?;
    Some((annee, mois, jour))
}

// ---------------------------------------------------------------------------
// CSV : UTF-8 avec BOM, fins de ligne CRLF, séparateur et décimales comme les attend Excel
// dans la langue de l'interface.
// ---------------------------------------------------------------------------

/// Réglages du CSV pour une langue.
#[derive(Debug, Clone, Copy)]
struct FormatCsv {
    separateur: char,
    virgule_decimale: bool,
}

impl FormatCsv {
    fn pour(langue: Langue) -> Self {
        match langue {
            Langue::EnGb => FormatCsv { separateur: ',', virgule_decimale: false },
            Langue::Fr | Langue::EsEs | Langue::Pseudo => FormatCsv { separateur: ';', virgule_decimale: true },
        }
    }

    /// Un nombre écrit avec un point décimal, dans la notation de la langue.
    fn decimale(self, texte: String) -> String {
        if self.virgule_decimale { texte.replace('.', ",") } else { texte }
    }
}

/// Montant avec au moins 2 décimales et au plus `decimales` (zéros inutiles retirés), avec un
/// point décimal.
fn montant_point(n: f64, decimales: u32) -> String {
    let d = decimales.max(2) as usize;
    let mut texte = format!("{n:.d$}");
    while texte.len() > 3 && texte.ends_with('0') && texte.split('.').nth(1).is_some_and(|f| f.len() > 2) {
        texte.pop();
    }
    texte
}

fn cellule_csv(valeur: &Value, colonne: &ColonneExport, langue: Langue) -> String {
    let format = FormatCsv::pour(langue);
    match (valeur, colonne.type_colonne) {
        (Value::Null, _) => String::new(),
        (Value::Number(n), TypeColonne::Montant) => {
            format.decimale(montant_point(n.as_f64().unwrap_or(0.0), colonne.decimales.unwrap_or(2)))
        }
        (Value::Number(n), _) => format.decimale(n.as_f64().unwrap_or(0.0).to_string()),
        (Value::String(s), TypeColonne::Date) => match date_iso(s) {
            Some((a, m, j)) => format!("{j:02}/{m:02}/{a:04}"),
            None => sans_formule(s),
        },
        (Value::String(s), _) => sans_formule(s),
        (Value::Bool(b), _) => oui_non(*b, langue),
        (autre, _) => autre.to_string(),
    }
}

/// Valeur d'une case à cocher exportée.
fn oui_non(valeur: bool, langue: Langue) -> String {
    if valeur { tr!(langue; "Oui") } else { tr!(langue; "Non") }
}

/// Un texte qui commence comme une formule de tableur (= + - @, tabulation) est précédé d'une
/// apostrophe : Excel l'affiche au lieu de l'évaluer (audit : une désignation venue d'un tarif
/// fournisseur ou d'un modèle importé pouvait s'exécuter à l'ouverture du CSV).
pub(crate) fn sans_formule(s: &str) -> String {
    // Tout texte qui commence par = + - @ (ou une tabulation) : sans l'apostrophe, Excel le lit
    // comme une formule (« - Pose comprise » affichait #NOM?) ; elle reste visible dans un CSV
    // (relecture du sixième audit : risque accepté, cosmétique).
    if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{s}")
    } else {
        s.to_string()
    }
}

fn echapper_csv(texte: &str, separateur: char) -> String {
    if texte.contains([separateur, ';', '"', '\n', '\r']) {
        format!("\"{}\"", texte.replace('"', "\"\""))
    } else {
        texte.to_string()
    }
}

fn ecrire_csv(chemin: &Path, demande: &DemandeExport, langue: Langue) -> Resultat<()> {
    let fichier = File::create(chemin).map_err(|e| erreur_fichier(chemin, e))?;
    let mut sortie = BufWriter::new(fichier);
    let separateur = FormatCsv::pour(langue).separateur;
    let joint = separateur.to_string();
    let mut contenu = String::from("\u{FEFF}");
    let entetes: Vec<String> = demande.colonnes.iter().map(|c| echapper_csv(&c.libelle, separateur)).collect();
    contenu.push_str(&entetes.join(&joint));
    contenu.push_str("\r\n");
    for ligne in &demande.lignes {
        let cellules: Vec<String> = demande
            .colonnes
            .iter()
            .enumerate()
            .map(|(i, c)| echapper_csv(&cellule_csv(ligne.get(i).unwrap_or(&Value::Null), c, langue), separateur))
            .collect();
        contenu.push_str(&cellules.join(&joint));
        contenu.push_str("\r\n");
    }
    sortie
        .write_all(contenu.as_bytes())
        .and_then(|_| sortie.flush())
        .map_err(|e| erreur_fichier(chemin, e))
}

// ---------------------------------------------------------------------------
// XLSX : vrais nombres, montants en euros et dates, ligne d'en-tête figée avec filtre.
// ---------------------------------------------------------------------------

/// Nom d'onglet valide pour Excel : 31 caractères, sans `[]:*?/\`.
fn nom_onglet(titre: &str, langue: Langue) -> String {
    let nom: String = titre
        .chars()
        .filter(|c| !"[]:*?/\\".contains(*c))
        .take(31)
        .collect();
    if nom.trim().is_empty() { tr!(langue; "Export") } else { nom }
}

fn ecrire_xlsx(chemin: &Path, demande: &DemandeExport, langue: Langue) -> Resultat<()> {
    let erreur = |e: rust_xlsxwriter::XlsxError| erreur_fichier(chemin, e);
    let entete = Format::new()
        .set_bold()
        .set_background_color(Color::RGB(0xF4F4F5))
        .set_border_bottom(FormatBorder::Thin);
    // Le format monétaire et le format de date valent pour toutes les langues : Excel les
    // affiche selon les réglages du poste.
    let euros = Format::new().set_num_format("#,##0.00\\ \"€\"");
    // Prix unitaires : jusqu'à 4 décimales (12,3456 €), sans zéros inutiles.
    let euros_precis = Format::new().set_num_format("#,##0.00##\\ \"€\"");
    let date = Format::new().set_num_format("dd/mm/yyyy");

    let mut classeur = Workbook::new();
    let feuille = classeur.add_worksheet();
    feuille.set_name(nom_onglet(&demande.titre, langue)).map_err(erreur)?;

    for (c, colonne) in demande.colonnes.iter().enumerate() {
        feuille.write_string_with_format(0, c as u16, &colonne.libelle, &entete).map_err(erreur)?;
    }
    for (l, ligne) in demande.lignes.iter().enumerate() {
        let rang = (l + 1) as u32;
        for (c, colonne) in demande.colonnes.iter().enumerate() {
            let col = c as u16;
            match (ligne.get(c).unwrap_or(&Value::Null), colonne.type_colonne) {
                (Value::Null, _) => {}
                (Value::Number(n), TypeColonne::Montant) => {
                    let format = if colonne.decimales.unwrap_or(2) > 2 { &euros_precis } else { &euros };
                    feuille.write_number_with_format(rang, col, n.as_f64().unwrap_or(0.0), format).map_err(erreur)?;
                }
                (Value::Number(n), _) => {
                    feuille.write_number(rang, col, n.as_f64().unwrap_or(0.0)).map_err(erreur)?;
                }
                (Value::String(s), TypeColonne::Date) => match date_iso(s)
                    .and_then(|(a, m, j)| ExcelDateTime::from_ymd(a, m, j).ok())
                {
                    Some(d) => {
                        feuille.write_datetime_with_format(rang, col, &d, &date).map_err(erreur)?;
                    }
                    None => {
                        feuille.write_string(rang, col, s).map_err(erreur)?;
                    }
                },
                (Value::String(s), _) => {
                    feuille.write_string(rang, col, s).map_err(erreur)?;
                }
                (Value::Bool(b), _) => {
                    feuille.write_string(rang, col, oui_non(*b, langue)).map_err(erreur)?;
                }
                (autre, _) => {
                    feuille.write_string(rang, col, autre.to_string()).map_err(erreur)?;
                }
            }
        }
    }

    if !demande.colonnes.is_empty() {
        let derniere_colonne = (demande.colonnes.len() - 1) as u16;
        feuille.set_freeze_panes(1, 0).map_err(erreur)?;
        feuille.autofilter(0, 0, demande.lignes.len() as u32, derniere_colonne).map_err(erreur)?;
        feuille.autofit();
    }
    classeur.save(chemin).map_err(erreur)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Read;

    fn demande(format: FormatExport, chemin: &Path) -> DemandeExport {
        let colonne = |libelle: &str, t| ColonneExport { libelle: libelle.into(), type_colonne: t, decimales: None };
        DemandeExport {
            format,
            chemin: chemin.to_string_lossy().into_owned(),
            titre: "Clients : liste [test]".into(),
            colonnes: vec![
                colonne("Nom", TypeColonne::Texte),
                colonne("Ajouté le", TypeColonne::Date),
                colonne("Montant", TypeColonne::Montant),
                colonne("Quantité", TypeColonne::Nombre),
            ],
            lignes: vec![
                vec![json!("Hôtel du Lac"), json!("2026-12-10"), json!(1234.5), json!(3)],
                vec![json!("Dupont; \"Martin\""), json!("2026-01-02T09:00:00Z"), json!(null), json!(2.5)],
            ],
        }
    }

    fn fichier_temp(nom: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("anvaya-test-{}-{nom}", std::process::id()))
    }

    #[test]
    fn csv_pour_excel_francais() {
        let chemin = fichier_temp("export.csv");
        exporter(&demande(FormatExport::Csv, &chemin)).unwrap();
        let octets = std::fs::read(&chemin).unwrap();
        std::fs::remove_file(&chemin).ok();
        assert!(octets.starts_with(&[0xEF, 0xBB, 0xBF]), "BOM UTF-8");
        let texte = String::from_utf8(octets[3..].to_vec()).unwrap();
        let lignes: Vec<&str> = texte.split("\r\n").collect();
        assert_eq!(lignes[0], "Nom;Ajouté le;Montant;Quantité");
        assert_eq!(lignes[1], "Hôtel du Lac;10/12/2026;1234,50;3");
        assert_eq!(lignes[2], "\"Dupont; \"\"Martin\"\"\";02/01/2026;;2,5");
    }

    #[test]
    fn xlsx_lisible() {
        let chemin = fichier_temp("export.xlsx");
        exporter(&demande(FormatExport::Xlsx, &chemin)).unwrap();
        let fichier = File::open(&chemin).unwrap();
        let mut zip = zip::ZipArchive::new(fichier).unwrap();
        let mut classeur = String::new();
        zip.by_name("xl/workbook.xml").unwrap().read_to_string(&mut classeur).unwrap();
        let mut textes = String::new();
        zip.by_name("xl/sharedStrings.xml").unwrap().read_to_string(&mut textes).unwrap();
        let mut feuille = String::new();
        zip.by_name("xl/worksheets/sheet1.xml").unwrap().read_to_string(&mut feuille).unwrap();
        drop(zip);
        std::fs::remove_file(&chemin).ok();

        assert!(classeur.contains(r#"name="Clients  liste test""#), "onglet nettoyé : {classeur}");
        assert!(textes.contains("Hôtel du Lac") && textes.contains("Ajouté le"));
        assert!(feuille.contains("<v>1234.5</v>"), "montant numérique");
        assert!(feuille.contains("<v>46366</v>"), "date Excel du 10/12/2026");
        assert!(feuille.contains("<autoFilter"));
    }

    /// Montant au format français : `1234,50`.
    fn montant_fr(n: f64, decimales: u32) -> String {
        FormatCsv::pour(Langue::Fr).decimale(montant_point(n, decimales))
    }

    fn lignes_csv(langue: Langue, nom: &str) -> Vec<String> {
        let chemin = fichier_temp(nom);
        exporter_dans(&demande(FormatExport::Csv, &chemin), langue).unwrap();
        let octets = std::fs::read(&chemin).unwrap();
        std::fs::remove_file(&chemin).ok();
        assert!(octets.starts_with(&[0xEF, 0xBB, 0xBF]), "BOM UTF-8");
        String::from_utf8(octets[3..].to_vec()).unwrap().split("\r\n").map(String::from).collect()
    }

    #[test]
    fn csv_pour_excel_anglais() {
        let lignes = lignes_csv(Langue::EnGb, "export-en.csv");
        assert_eq!(lignes[0], "Nom,Ajouté le,Montant,Quantité");
        assert_eq!(lignes[1], "Hôtel du Lac,10/12/2026,1234.50,3");
        assert_eq!(lignes[2], "\"Dupont; \"\"Martin\"\"\",02/01/2026,,2.5");
    }

    #[test]
    fn csv_anglais_protege_les_virgules() {
        assert_eq!(echapper_csv("Martin, Dupont", ','), "\"Martin, Dupont\"");
        assert_eq!(echapper_csv("Martin, Dupont", ';'), "Martin, Dupont");
        let montant = ColonneExport { libelle: "Prix".into(), type_colonne: TypeColonne::Montant, decimales: Some(4) };
        assert_eq!(cellule_csv(&json!(1234.5678), &montant, Langue::EnGb), "1234.5678");
        assert_eq!(cellule_csv(&json!(1234.5678), &montant, Langue::EsEs), "1234,5678");
    }

    #[test]
    fn csv_pour_excel_espagnol() {
        let lignes = lignes_csv(Langue::EsEs, "export-es.csv");
        assert_eq!(lignes[0], "Nom;Ajouté le;Montant;Quantité");
        assert_eq!(lignes[1], "Hôtel du Lac;10/12/2026;1234,50;3");
        assert_eq!(lignes[2], "\"Dupont; \"\"Martin\"\"\";02/01/2026;;2,5");
    }

    #[test]
    fn xlsx_en_anglais() {
        let chemin = fichier_temp("export-en.xlsx");
        exporter_dans(&demande(FormatExport::Xlsx, &chemin), Langue::EnGb).unwrap();
        let mut zip = zip::ZipArchive::new(File::open(&chemin).unwrap()).unwrap();
        let mut feuille = String::new();
        zip.by_name("xl/worksheets/sheet1.xml").unwrap().read_to_string(&mut feuille).unwrap();
        drop(zip);
        std::fs::remove_file(&chemin).ok();
        assert!(feuille.contains("<v>1234.5</v>"), "montant numérique");
        assert!(feuille.contains("<v>46366</v>"), "date Excel du 10/12/2026");
    }

    #[test]
    fn montants_a_quatre_decimales() {
        assert_eq!(montant_fr(12.5, 2), "12,50");
        assert_eq!(montant_fr(90.234, 4), "90,234");
        assert_eq!(montant_fr(5.12, 4), "5,12");
        assert_eq!(montant_fr(0.3333, 4), "0,3333");
    }
}
