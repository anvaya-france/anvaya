//! Relevés bancaires (étape 10E) : lecture des fichiers OFX (SGML 1.x et XML 2.x), CAMT.053
//! (ISO 20022), CFONB 120 et CSV (colonnes choisies, retenues par banque), puis import.
//!
//! À l'import : le compte lu doit être celui de la banque ; le relevé s'équilibre (solde initial +
//! opérations = solde final, quand le fichier donne les deux) ; une opération déjà importée (même
//! identifiant, sinon même date, montant, libellé et rang) est écartée ; le même fichier est refusé.
//! Montants en centimes, positifs pour une entrée d'argent.

pub mod camt;
pub mod cfonb;
pub mod ofx;
pub mod tableur;

use std::collections::HashMap;
use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;

use self::tableur::CorrespondanceCsv;
use crate::commun::audit::{self, ActionAudit};
use crate::error::{AppError, Resultat};
use crate::tr;
use crate::impression::fichiers::empreinte;
use crate::commun::format;
use crate::i18n::langue_interface;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FormatReleve {
    Ofx,
    Camt053,
    Cfonb120,
    Csv,
}

impl FormatReleve {
    pub fn code(self) -> &'static str {
        match self {
            Self::Ofx => "ofx",
            Self::Camt053 => "camt053",
            Self::Cfonb120 => "cfonb120",
            Self::Csv => "csv",
        }
    }
}

/// Opération lue dans un relevé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationLue {
    pub date: String,
    pub date_valeur: Option<String>,
    pub montant: i64,
    pub libelle: String,
    pub reference: Option<String>,
    pub identifiant: Option<String>,
}

/// Un relevé lu (un fichier CAMT ou CFONB peut en contenir plusieurs).
#[derive(Debug, Clone, Default)]
pub struct ReleveLu {
    pub identifiant: Option<String>,
    /// IBAN ou numéro de compte lu dans le fichier.
    pub compte: Option<String>,
    pub date_debut: Option<String>,
    pub date_fin: Option<String>,
    pub solde_debut: Option<i64>,
    pub solde_fin: Option<i64>,
    pub operations: Vec<OperationLue>,
}

/// Texte d'un fichier : UTF-8 (sans BOM), sinon Windows-1252 (fichiers des banques françaises).
pub fn decoder(octets: &[u8]) -> String {
    let sans_bom = octets.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(octets);
    match std::str::from_utf8(sans_bom) {
        Ok(t) => t.to_string(),
        Err(_) => encoding_rs::WINDOWS_1252.decode(sans_bom).0.into_owned(),
    }
}

/// Le format d'un fichier, d'après son contenu (le nom départage un CSV).
pub fn detecter(texte: &str, nom: &str) -> Option<FormatReleve> {
    let debut: String = texte.chars().take(4000).collect::<String>().to_uppercase();
    if debut.contains("OFXHEADER") || debut.contains("<OFX>") {
        return Some(FormatReleve::Ofx);
    }
    if debut.contains("BKTOCSTMRSTMT") {
        return Some(FormatReleve::Camt053);
    }
    if cfonb::ressemble(texte) {
        return Some(FormatReleve::Cfonb120);
    }
    let extension = Path::new(nom).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let separateurs = texte.lines().take(5).any(|l| l.contains(';') || l.contains(',') || l.contains('\t'));
    (["csv", "txt", "tsv"].contains(&extension.as_str()) || separateurs).then_some(FormatReleve::Csv)
}

/// Montant écrit (« 1 234,56 », « -1234.56 », « 1.234,56 », « +12,00 € ») en centimes.
pub fn montant_texte(texte: &str) -> Option<i64> {
    let mut t: String = texte.chars().filter(|c| !c.is_whitespace() && *c != '\u{a0}' && *c != '\u{202f}' && *c != '€' && *c != '\'').collect();
    if t.is_empty() {
        return None;
    }
    let mut negatif = false;
    if let Some(r) = t.strip_prefix('-') {
        negatif = true;
        t = r.to_string();
    } else if let Some(r) = t.strip_suffix('-') {
        negatif = true;
        t = r.to_string();
    } else if let Some(r) = t.strip_prefix('+') {
        t = r.to_string();
    }
    // Le dernier séparateur suivi d'un ou deux chiffres est la virgule décimale.
    let (entiers, decimales) = match t.rfind([',', '.']) {
        Some(i) if t.len() - i - 1 <= 2 && t.len() - i > 1 => (t[..i].to_string(), t[i + 1..].to_string()),
        _ => (t.clone(), String::new()),
    };
    let entiers: String = entiers.chars().filter(|c| *c != '.' && *c != ',').collect();
    if entiers.is_empty() && decimales.is_empty() {
        return None;
    }
    if !entiers.chars().all(|c| c.is_ascii_digit()) || !decimales.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let e: i64 = if entiers.is_empty() { 0 } else { entiers.parse().ok()? };
    let d: i64 = format!("{decimales:0<2}").parse().ok()?;
    let v = e.checked_mul(100)?.checked_add(d)?;
    Some(if negatif { -v } else { v })
}

/// `AAAA-MM-JJ` d'après jour, mois et année (année sur deux chiffres : 20xx).
pub fn date_iso(jour: u32, mois: u32, annee: i32) -> Option<String> {
    let annee = if annee < 100 { 2000 + annee } else { annee };
    chrono::NaiveDate::from_ymd_opt(annee, mois, jour).map(|d| d.format("%Y-%m-%d").to_string())
}

/// `AAAAMMJJ…` (OFX) ou `AAAA-MM-JJ…` (ISO) → `AAAA-MM-JJ`.
pub fn date_compacte(texte: &str) -> Option<String> {
    let chiffres: String = texte.trim().chars().take_while(|c| c.is_ascii_digit() || *c == '-').filter(|c| c.is_ascii_digit()).take(8).collect();
    if chiffres.len() < 8 {
        return None;
    }
    date_iso(chiffres[6..8].parse().ok()?, chiffres[4..6].parse().ok()?, chiffres[..4].parse().ok()?)
}

/// IBAN ou numéro de compte, sans espaces, en majuscules.
fn compte_normalise(c: &str) -> String {
    c.chars().filter(|x| x.is_ascii_alphanumeric()).collect::<String>().to_uppercase()
}

/// Le compte lu dans un fichier est-il celui de cet IBAN ? Un IBAN se compare entier ; un numéro
/// (CFONB : banque, guichet, compte ; OFX : numéro de compte) doit s'y retrouver.
pub fn compte_correspond(iban: &str, compte: &str) -> bool {
    let (i, c) = (compte_normalise(iban), compte_normalise(compte));
    if c.is_empty() || i.is_empty() {
        return true;
    }
    if c.len() >= 2 && c[..2].chars().all(|x| x.is_ascii_alphabetic()) {
        return i == c;
    }
    let sans_zeros = c.trim_start_matches('0');
    i.contains(&c) || (sans_zeros.len() >= 6 && i.contains(sans_zeros))
}

/// Lit un fichier de relevé.
pub fn lire(format: FormatReleve, texte: &str, correspondance: Option<&CorrespondanceCsv>) -> Resultat<Vec<ReleveLu>> {
    let releves = match format {
        FormatReleve::Ofx => ofx::lire(texte)?,
        FormatReleve::Camt053 => camt::lire(texte)?,
        FormatReleve::Cfonb120 => cfonb::lire(texte)?,
        FormatReleve::Csv => {
            let c = correspondance.ok_or_else(|| AppError::validation("correspondance", tr!("Indiquez les colonnes du fichier CSV.")))?;
            vec![tableur::lire(texte, c)?]
        }
    };
    Ok(releves)
}

// ---------------------------------------------------------------------------
// Analyse et import
// ---------------------------------------------------------------------------

/// Aperçu d'un fichier CSV : ses colonnes, ses premières lignes, la correspondance proposée.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApercuCsv {
    pub entetes: Vec<String>,
    pub lignes: Vec<Vec<String>>,
    pub correspondance: CorrespondanceCsv,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyseReleve {
    pub format: FormatReleve,
    pub fichier: String,
    pub csv: Option<ApercuCsv>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BilanImport {
    pub releves: usize,
    pub operations: usize,
    /// Opérations déjà importées, écartées.
    pub doublons: usize,
    /// Opérations pointées tout de suite (rapprochement automatique).
    pub pointees: usize,
    pub date_debut: Option<String>,
    pub date_fin: Option<String>,
    pub avertissements: Vec<String>,
}

fn nom_fichier(chemin: &Path) -> String {
    chemin.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn lire_fichier(chemin: &Path) -> Resultat<Vec<u8>> {
    std::fs::read(chemin).map_err(|e| AppError::validation("fichier", tr!("Fichier illisible : {erreur}", erreur = e)))
}

fn format_de(texte: &str, nom: &str) -> Resultat<FormatReleve> {
    detecter(texte, nom).ok_or_else(|| AppError::validation("fichier", tr!("Format inconnu : un relevé OFX, CAMT.053, CFONB 120 ou CSV est attendu.")))
}

/// Correspondance retenue pour les fichiers CSV d'une banque.
fn correspondance_retenue(conn: &Connection, banque_id: i64) -> Resultat<Option<CorrespondanceCsv>> {
    let texte: Option<String> = conn.query_row("SELECT correspondance FROM releves_csv WHERE banque_id = ?1", [banque_id], |r| r.get(0)).optional()?;
    Ok(texte.and_then(|t| serde_json::from_str(&t).ok()))
}

/// Ce qu'un fichier contient avant de l'importer (format ; pour un CSV, l'aperçu et les colonnes).
pub fn analyser(conn: &Connection, banque_id: i64, chemin: &Path) -> Resultat<AnalyseReleve> {
    let octets = lire_fichier(chemin)?;
    let texte = decoder(&octets);
    let fichier = nom_fichier(chemin);
    let format = format_de(&texte, &fichier)?;
    let csv = if format == FormatReleve::Csv {
        let (entetes, lignes) = tableur::apercu(&texte, 8);
        let correspondance = correspondance_retenue(conn, banque_id)?
            .filter(|c| c.colonnes_max() < entetes.len().max(1))
            .unwrap_or_else(|| tableur::deviner(&entetes, &lignes));
        Some(ApercuCsv { entetes, lignes, correspondance })
    } else {
        None
    };
    Ok(AnalyseReleve { format, fichier, csv })
}

/// Importe le fichier `chemin` pour la banque ; puis le rapprochement automatique.
pub fn importer(conn: &mut Connection, banque_id: i64, chemin: &Path, correspondance: Option<CorrespondanceCsv>) -> Resultat<BilanImport> {
    let octets = lire_fichier(chemin)?;
    importer_octets(conn, banque_id, &nom_fichier(chemin), &octets, correspondance)
}

/// Clé d'une opération pour écarter les doublons.
fn cle_doublon(o: &OperationLue, rang: usize) -> String {
    match &o.identifiant {
        Some(id) if !id.trim().is_empty() => format!("id:{}", id.trim()),
        _ => {
            let libelle: String = o.libelle.split_whitespace().collect::<Vec<_>>().join(" ").to_uppercase();
            format!("{}|{}|{}|{rang}", o.date, o.montant, libelle)
        }
    }
}

pub fn importer_octets(conn: &mut Connection, banque_id: i64, fichier: &str, octets: &[u8], correspondance: Option<CorrespondanceCsv>) -> Resultat<BilanImport> {
    let banque: Option<(String, Option<String>, bool)> =
        conn.query_row("SELECT nom, iban, actif FROM banques WHERE id = ?1", [banque_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?;
    let Some((nom_banque, iban, actif)) = banque else {
        return Err(AppError::validation("banqueId", tr!("Banque introuvable.")));
    };
    if !actif {
        return Err(AppError::validation("banqueId", tr!("Cette banque est désactivée.")));
    }
    let empreinte = empreinte(octets);
    let deja: Option<String> =
        conn.query_row("SELECT importe_le FROM releves_bancaires WHERE banque_id = ?1 AND empreinte = ?2", params![banque_id, empreinte], |r| r.get(0)).optional()?;
    if let Some(le) = deja {
        return Err(AppError::validation("fichier", tr!("Ce fichier est déjà importé (le {date}).", date = format::date(langue_interface(), le.get(..10).unwrap_or_default()))));
    }
    let texte = decoder(octets);
    let format = format_de(&texte, fichier)?;
    let mut releves = lire(format, &texte, correspondance.as_ref())?;

    // Le compte du fichier doit être celui de la banque.
    if let Some(iban) = iban.as_deref().filter(|i| !i.trim().is_empty()) {
        let comptes: Vec<String> = releves.iter().filter_map(|r| r.compte.clone()).collect();
        if !comptes.is_empty() {
            releves.retain(|r| r.compte.as_deref().is_none_or(|c| compte_correspond(iban, c)));
            if releves.is_empty() {
                let autres: Vec<(String, String)> = conn
                    .prepare("SELECT nom, iban FROM banques WHERE id <> ?1 AND actif = 1 AND iban IS NOT NULL")?
                    .query_map([banque_id], |r| Ok((r.get(0)?, r.get(1)?)))?
                    .collect::<rusqlite::Result<_>>()?;
                let autre = autres.iter().find(|(_, i)| comptes.iter().any(|c| compte_correspond(i, c)));
                return Err(AppError::validation(
                    "fichier",
                    match autre {
                        Some((nom, _)) => tr!("Ce relevé est celui de la banque « {nom} », pas de « {nom_banque} ».", nom = nom, nom_banque = nom_banque),
                        None => tr!("Ce relevé est celui du compte {compte}, pas de « {nom_banque} » ({iban}).", compte = comptes[0], nom_banque = nom_banque, iban = iban),
                    },
                ));
            }
        }
    } else if releves.iter().filter_map(|r| r.compte.as_deref()).collect::<std::collections::BTreeSet<_>>().len() > 1 {
        return Err(AppError::validation("fichier", tr!("Ce fichier contient plusieurs comptes : indiquez l'IBAN de la banque (Trésorerie › Banque › Banques).")));
    }

    let mut bilan = BilanImport::default();
    for r in &releves {
        let total: i64 = r.operations.iter().map(|o| o.montant).sum();
        if let (Some(d), Some(f)) = (r.solde_debut, r.solde_fin)
            && d + total != f
        {
            return Err(AppError::validation(
                "fichier",
                tr!(
                    "Le relevé ne s'équilibre pas : solde initial {initial} + opérations {operations} ≠ solde final {fin}. Le fichier est peut-être incomplet.",
                    initial = format::euros(langue_interface(), d),
                    operations = format::euros(langue_interface(), total),
                    fin = format::euros(langue_interface(), f)
                ),
            ));
        }
    }
    if releves.iter().all(|r| r.operations.is_empty()) {
        return Err(AppError::validation("fichier", tr!("Ce relevé ne contient aucune opération.")));
    }

    let tx = conn.transaction()?;
    for r in &releves {
        let dates: Vec<&str> = r.operations.iter().map(|o| o.date.as_str()).collect();
        let date_debut = r.date_debut.clone().or_else(|| dates.iter().min().map(|d| d.to_string())).unwrap_or_default();
        let date_fin = r.date_fin.clone().or_else(|| dates.iter().max().map(|d| d.to_string())).unwrap_or_default();
        // Un solde initial qui ne suit pas le relevé précédent : un relevé manque peut-être.
        let precedent: Option<(String, Option<i64>)> = tx
            .query_row(
                "SELECT date_fin, solde_fin FROM releves_bancaires WHERE banque_id = ?1 AND date_fin <= ?2 ORDER BY date_fin DESC, id DESC LIMIT 1",
                params![banque_id, date_debut],
                |x| Ok((x.get(0)?, x.get(1)?)),
            )
            .optional()?;
        if let (Some((date, Some(fin))), Some(debut)) = (&precedent, r.solde_debut)
            && *fin != debut
        {
            bilan.avertissements.push(tr!(
                "Le solde initial ({initial}) ne suit pas le solde final du relevé précédent du {date} ({fin}) : un relevé manque peut-être.",
                initial = format::euros(langue_interface(), debut),
                date = format::date(langue_interface(), date),
                fin = format::euros(langue_interface(), *fin)
            ));
        }
        tx.execute(
            "INSERT INTO releves_bancaires (banque_id, format, fichier, empreinte, identifiant, compte, date_debut, date_fin, solde_debut, solde_fin)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![banque_id, format.code(), fichier, empreinte, r.identifiant, r.compte, date_debut, date_fin, r.solde_debut, r.solde_fin],
        )?;
        let releve_id = tx.last_insert_rowid();
        let mut rangs: HashMap<(String, i64, String), usize> = HashMap::new();
        let (mut ajoutees, mut doublons) = (0usize, 0usize);
        for (ordre, o) in r.operations.iter().enumerate() {
            let rang = rangs.entry((o.date.clone(), o.montant, o.libelle.to_uppercase())).or_default();
            *rang += 1;
            let cle = cle_doublon(o, *rang);
            let existe: bool = tx.query_row("SELECT EXISTS (SELECT 1 FROM releves_lignes WHERE banque_id = ?1 AND cle_doublon = ?2)", params![banque_id, cle], |x| x.get(0))?;
            if existe {
                doublons += 1;
                continue;
            }
            tx.execute(
                "INSERT INTO releves_lignes (releve_id, banque_id, ordre, date, date_valeur, montant, libelle, reference, identifiant, cle_doublon)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![releve_id, banque_id, ordre as i64, o.date, o.date_valeur, o.montant, o.libelle, o.reference, o.identifiant, cle],
            )?;
            ajoutees += 1;
        }
        bilan.releves += 1;
        bilan.operations += ajoutees;
        bilan.doublons += doublons;
        bilan.date_debut = Some(bilan.date_debut.take().map_or(date_debut.clone(), |d| d.min(date_debut.clone())));
        bilan.date_fin = Some(bilan.date_fin.take().map_or(date_fin.clone(), |d| d.max(date_fin.clone())));
        audit::tracer(
            &tx,
            "releve",
            releve_id,
            ActionAudit::Creation,
            Some(&json!({ "fichier": fichier, "format": format.code(), "operations": ajoutees, "doublons": doublons, "du": date_debut, "au": date_fin })),
        )?;
    }
    if bilan.operations == 0 {
        return Err(AppError::validation("fichier", tr!("Toutes les opérations de ce relevé sont déjà importées.")));
    }
    if let (FormatReleve::Csv, Some(c)) = (format, &correspondance) {
        tx.execute(
            "INSERT INTO releves_csv (banque_id, correspondance) VALUES (?1, ?2) ON CONFLICT (banque_id) DO UPDATE SET correspondance = excluded.correspondance",
            params![banque_id, serde_json::to_string(c).unwrap_or_default()],
        )?;
    }
    tx.commit()?;
    bilan.pointees = super::rapprochement::automatique(conn, banque_id)?;
    Ok(bilan)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn montants_ecrits_de_plusieurs_facons() {
        assert_eq!(montant_texte("1 234,56"), Some(123_456));
        assert_eq!(montant_texte("-1234.56"), Some(-123_456));
        assert_eq!(montant_texte("1.234,56"), Some(123_456));
        assert_eq!(montant_texte("+12,5 €"), Some(1_250));
        assert_eq!(montant_texte("12"), Some(1_200));
        assert_eq!(montant_texte("45,00-"), Some(-4_500));
        assert_eq!(montant_texte(""), None);
        assert_eq!(montant_texte("abc"), None);
    }

    #[test]
    fn comptes_comparés() {
        assert!(compte_correspond("FR76 3000 6000 0112 3456 7890 189", "FR7630006000011234567890189"));
        assert!(compte_correspond("FR7630006000011234567890189", "30006000011234567890189"));
        assert!(compte_correspond("FR7630006000011234567890189", "00012345678"));
        assert!(!compte_correspond("FR7630006000011234567890189", "FR7610107001011234567890129"));
        assert!(!compte_correspond("FR7630006000011234567890189", "99999999999"));
    }
}
