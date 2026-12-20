//! Exports pour le comptable (étape 10F).
//!
//! - **FEC** (article A47 A-1 du LPF) d'un exercice : 18 colonnes dans l'ordre, tabulation, ligne
//!   d'en-tête, ISO-8859-15, dates `AAAAMMJJ`, virgule décimale, fichier `SIRENFECAAAAMMJJ.txt`
//!   (date de fin de l'exercice). Définitif : toutes les écritures validées, numéros continus ;
//!   provisoire : toutes, les pas encore validées numérotées `P000001…` (dit dans le nom).
//! - **EBP Pivot**, **Sage Ximport**, **Quadratus** (enregistrements « M »), **Cegid CCMX** :
//!   d'après les formats d'OpenConcerto (`ExportPanel`) ; écritures validées seulement ; comptes de
//!   tiers collectifs (411, 401) ou auxiliaires (code du client ou du fournisseur) ; « nouvelles
//!   seulement » d'après la date d'export, posée sur ce qui part.

use std::path::Path;

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{ascii, iso8859_15, tracer, windows_1252};
use crate::error::{AppError, Resultat};
use crate::tr;
use crate::commun::format;
use crate::i18n::langue_interface;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormatExport {
    Fec,
    FecProvisoire,
    EbpPivot,
    SageXimport,
    Quadratus,
    CegidCcmx,
}

impl FormatExport {
    pub fn code(self) -> &'static str {
        match self {
            Self::Fec => "fec",
            Self::FecProvisoire => "fec_provisoire",
            Self::EbpPivot => "ebp_pivot",
            Self::SageXimport => "sage_ximport",
            Self::Quadratus => "quadratus",
            Self::CegidCcmx => "cegid_ccmx",
        }
    }

    /// Nom du format (nom de logiciel), dans le nom du fichier exporté.
    fn nom(self) -> &'static str {
        // i18n-ignorer : format
        match self {
            Self::Fec | Self::FecProvisoire => "FEC",
            Self::EbpPivot => "EBP Pivot", // i18n-ignorer : format
            Self::SageXimport => "Sage Ximport", // i18n-ignorer : format
            Self::Quadratus => "Quadratus", // i18n-ignorer : format
            Self::CegidCcmx => "Cegid CCMX", // i18n-ignorer : format
        }
    }

    fn est_fec(self) -> bool {
        matches!(self, Self::Fec | Self::FecProvisoire)
    }
}

/// Comptes des lignes d'un client ou d'un fournisseur (formats du comptable).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComptesTiers {
    /// Le compte collectif (411, 401).
    #[default]
    Collectif,
    /// Le code du client ou du fournisseur.
    Auxiliaire,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DemandeExportCompta {
    pub format: FormatExport,
    /// FEC : l'exercice.
    #[serde(default)]
    pub exercice_id: Option<i64>,
    /// Formats du comptable : la période et le journal.
    #[serde(default)]
    pub du: Option<String>,
    #[serde(default)]
    pub au: Option<String>,
    #[serde(default)]
    pub journal: Option<String>,
    #[serde(default)]
    pub nouvelles_seulement: bool,
    #[serde(default)]
    pub comptes_tiers: ComptesTiers,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApercuExport {
    pub ecritures: i64,
    pub lignes: i64,
    /// Écritures de la période pas encore validées (non exportées, sauf FEC provisoire).
    pub non_validees: i64,
    pub du: String,
    pub au: String,
    pub nom_fichier: String,
    /// Ce qui empêche l'export.
    pub erreurs: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BilanExport {
    pub ecritures: i64,
    pub lignes: i64,
    pub fichier: String,
}

/// Une ligne à exporter, avec son écriture.
#[derive(Debug, Clone)]
struct Ligne {
    ecriture_id: i64,
    numero: String,
    journal: String,
    journal_libelle: String,
    date: String,
    piece_ref: String,
    piece_date: String,
    compte: String,
    compte_libelle: String,
    tiers_code: Option<String>,
    tiers_nom: Option<String>,
    libelle: String,
    debit: i64,
    credit: i64,
    echeance: Option<String>,
    lettrage: Option<String>,
    date_lettrage: Option<String>,
    validee_le: Option<String>,
}

/// Les écritures à exporter, leurs lignes, la période.
struct Selection {
    lignes: Vec<Ligne>,
    du: String,
    au: String,
    non_validees: i64,
}

fn erreur<T>(champ: &str, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

fn selection(conn: &mut Connection, d: &DemandeExportCompta) -> Resultat<Selection> {
    super::super::repo::actualiser(conn)?;
    let nom_client = "CASE cl.type WHEN 'particulier' THEN trim(coalesce(cl.prenom || ' ', '') || coalesce(cl.nom, '')) ELSE cl.raison_sociale END"; // i18n-ignorer : SQL
    let colonnes = format!(
        "SELECT e.id, coalesce(e.numero, ''), e.journal, j.libelle, e.date, e.piece_ref, e.piece_date, l.compte, c.libelle,
                coalesce(cl.code, fo.code), coalesce({nom_client}, fo.raison_sociale), l.libelle, l.debit, l.credit, l.echeance,
                CASE WHEN {partiel} THEN lower(l.lettrage) ELSE l.lettrage END, l.date_lettrage, e.validee_le
           FROM ecritures_lignes l
           JOIN ecritures e ON e.id = l.ecriture_id
           JOIN journaux j ON j.code = e.journal
           JOIN comptes c ON c.numero = l.compte
           LEFT JOIN clients cl ON cl.id = l.client_id
           LEFT JOIN fournisseurs fo ON fo.id = l.fournisseur_id",
        partiel = super::super::etats::PARTIEL
    );
    let lire = |r: &rusqlite::Row<'_>| -> rusqlite::Result<Ligne> {
        Ok(Ligne {
            ecriture_id: r.get(0)?,
            numero: r.get(1)?,
            journal: r.get(2)?,
            journal_libelle: r.get(3)?,
            date: r.get(4)?,
            piece_ref: r.get(5)?,
            piece_date: r.get(6)?,
            compte: r.get(7)?,
            compte_libelle: r.get(8)?,
            tiers_code: r.get(9)?,
            tiers_nom: r.get(10)?,
            libelle: r.get(11)?,
            debit: r.get(12)?,
            credit: r.get(13)?,
            echeance: r.get(14)?,
            lettrage: r.get(15)?,
            date_lettrage: r.get(16)?,
            validee_le: r.get(17)?,
        })
    };
    if d.format.est_fec() {
        let Some(exercice) = d.exercice_id else { return erreur("exerciceId", tr!("Choisissez l'exercice.")) };
        let (du, au): (String, String) = conn
            .query_row("SELECT date_debut, date_fin FROM exercices WHERE id = ?1", [exercice], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|_| AppError::validation("exerciceId", tr!("Exercice introuvable.")))?;
        let ordre = if d.format == FormatExport::Fec { "e.numero, e.id" } else { "e.date, e.journal, e.id" };
        let lignes = conn
            .prepare(&format!("{colonnes} WHERE e.exercice_id = ?1 ORDER BY {ordre}, l.ordre, l.id"))?
            .query_map([exercice], lire)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let non_validees: i64 = conn.query_row("SELECT count(*) FROM ecritures WHERE exercice_id = ?1 AND validee_le IS NULL", [exercice], |r| r.get(0))?;
        return Ok(Selection { lignes, du, au, non_validees });
    }
    let (Some(du), Some(au)) = (d.du.clone().filter(|x| !x.is_empty()), d.au.clone().filter(|x| !x.is_empty())) else {
        return erreur("du", tr!("Indiquez la période."));
    };
    if du > au {
        return erreur("au", tr!("La fin de la période précède son début."));
    }
    let journal = d.journal.clone().filter(|j| !j.trim().is_empty());
    let lignes = conn
        .prepare(&format!(
            "{colonnes} WHERE e.validee_le IS NOT NULL AND e.date BETWEEN ?1 AND ?2 AND (?3 IS NULL OR e.journal = ?3)
                AND (?4 = 0 OR e.exportee_le IS NULL)
              ORDER BY e.journal, e.date, e.numero, e.id, l.ordre, l.id"
        ))?
        .query_map(params![du, au, journal, d.nouvelles_seulement], lire)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let non_validees: i64 = conn.query_row(
        "SELECT count(*) FROM ecritures WHERE validee_le IS NULL AND date BETWEEN ?1 AND ?2 AND (?3 IS NULL OR journal = ?3)",
        params![du, au, journal],
        |r| r.get(0),
    )?;
    Ok(Selection { lignes, du, au, non_validees })
}

fn nombre_ecritures(lignes: &[Ligne]) -> i64 {
    let mut ids: Vec<i64> = lignes.iter().map(|l| l.ecriture_id).collect();
    ids.sort_unstable();
    ids.dedup();
    ids.len() as i64
}

pub(crate) fn siren(conn: &Connection) -> Resultat<String> {
    let siret: Option<String> = conn.query_row("SELECT siret FROM societe WHERE id = 1", [], |r| r.get(0)).unwrap_or(None);
    // Les 9 premiers chiffres, comptés en caractères (audit : un SIRET avec un accent ou une
    // espace insécable faisait planter le découpage en octets).
    let chiffres: String = siret.unwrap_or_default().chars().filter(char::is_ascii_digit).take(9).collect();
    match Some(chiffres).filter(|s| s.len() == 9) {
        Some(s) => Ok(s),
        None => erreur("format", tr!("Le SIREN de l'entreprise manque (Préférences › Société) : il nomme le fichier FEC.")),
    }
}

fn nom_fichier(conn: &Connection, d: &DemandeExportCompta, du: &str, au: &str) -> Resultat<String> {
    let compact = |x: &str| x.replace('-', "");
    Ok(match d.format {
        FormatExport::Fec => format!("{}FEC{}.txt", siren(conn)?, compact(au)),
        FormatExport::FecProvisoire => format!("{}FEC{}_provisoire.txt", siren(conn)?, compact(au)),
        f => format!("Export {} {}-{}.txt", f.nom(), compact(du), compact(au)),
    })
}

/// Contrôles du FEC : équilibre de chaque écriture, dates dans l'exercice, numéros (définitif :
/// toutes validées, continus depuis 000001), libellés et pièces renseignés.
fn controles_fec(s: &Selection, definitif: bool) -> Vec<String> {
    let mut erreurs = Vec::new();
    if definitif && s.non_validees > 0 {
        erreurs.push(if s.non_validees == 1 {
            tr!(
                "{nombre} écriture de l'exercice n'est pas validée : validez-la (Comptabilité › Contrôle › Validation) ou exportez un FEC provisoire.",
                nombre = s.non_validees
            )
        } else {
            tr!(
                "{nombre} écritures de l'exercice ne sont pas validées : validez-les (Comptabilité › Contrôle › Validation) ou exportez un FEC provisoire.",
                nombre = s.non_validees
            )
        });
    }
    let mut ecritures: Vec<(i64, &str, &str, i64, usize)> = Vec::new();
    for l in &s.lignes {
        match ecritures.last_mut() {
            Some(e) if e.0 == l.ecriture_id => {
                e.3 += l.debit - l.credit;
                e.4 += 1;
            }
            _ => ecritures.push((l.ecriture_id, &l.numero, &l.date, l.debit - l.credit, 1)),
        }
        if l.compte_libelle.trim().is_empty() || l.journal_libelle.trim().is_empty() || l.piece_ref.trim().is_empty() {
            erreurs.push(tr!("Écriture {id} : compte, journal ou pièce sans libellé.", id = l.ecriture_id));
        }
    }
    for (id, numero, date, solde, n) in &ecritures {
        if *solde != 0 || *n < 2 {
            erreurs.push(tr!("Écriture {id} (n° {numero}) déséquilibrée.", id = id, numero = numero));
        }
        if *date < s.du.as_str() || *date > s.au.as_str() {
            erreurs.push(tr!("Écriture {id} datée du {date} hors de l'exercice.", id = id, date = format::date(langue_interface(), date)));
        }
    }
    if definitif && s.non_validees == 0 {
        for (i, (_, numero, _, _, _)) in ecritures.iter().enumerate() {
            if numero.parse::<usize>().ok() != Some(i + 1) {
                erreurs.push(tr!("Numérotation interrompue : n° {numero} à la place de {attendu}.", numero = numero, attendu = format!("{:06}", i + 1)));
                break;
            }
        }
    }
    erreurs.truncate(20);
    erreurs
}

pub fn apercu(conn: &mut Connection, d: &DemandeExportCompta) -> Resultat<ApercuExport> {
    let s = selection(conn, d)?;
    let erreurs = match d.format {
        FormatExport::Fec => controles_fec(&s, true),
        FormatExport::FecProvisoire => controles_fec(&s, false),
        _ => Vec::new(),
    };
    Ok(ApercuExport {
        ecritures: nombre_ecritures(&s.lignes),
        lignes: s.lignes.len() as i64,
        non_validees: s.non_validees,
        nom_fichier: nom_fichier(conn, d, &s.du, &s.au)?,
        du: s.du,
        au: s.au,
        erreurs,
    })
}

/// Le fichier à écrire et ce qu'il contient.
#[derive(Debug)]
pub struct Contenu {
    pub octets: Vec<u8>,
    pub ecritures: i64,
    pub lignes: i64,
    pub du: String,
    pub au: String,
    ids: Vec<i64>,
}

/// Le contenu du fichier, après les contrôles.
pub fn contenu(conn: &mut Connection, d: &DemandeExportCompta) -> Resultat<Contenu> {
    let s = selection(conn, d)?;
    let erreurs = match d.format {
        FormatExport::Fec => controles_fec(&s, true),
        FormatExport::FecProvisoire => controles_fec(&s, false),
        _ => Vec::new(),
    };
    if let Some(e) = erreurs.first() {
        return erreur("format", e.clone());
    }
    if s.lignes.is_empty() {
        let message = if d.format.est_fec() {
            tr!("Cet exercice n'a aucune écriture.")
        } else if s.non_validees == 1 {
            tr!("Aucune écriture validée à exporter ; {nombre} ne l'est pas encore (Comptabilité › Contrôle › Validation).", nombre = s.non_validees)
        } else if s.non_validees > 0 {
            tr!("Aucune écriture validée à exporter ; {nombre} ne le sont pas encore (Comptabilité › Contrôle › Validation).", nombre = s.non_validees)
        } else {
            tr!("Aucune écriture à exporter sur cette période.")
        };
        return erreur("du", message);
    }
    let octets = match d.format {
        FormatExport::Fec => fec(&s.lignes, false),
        FormatExport::FecProvisoire => fec(&s.lignes, true),
        FormatExport::EbpPivot => ebp_pivot(&s.lignes, d.comptes_tiers),
        FormatExport::SageXimport => sage_ximport(&s.lignes, d.comptes_tiers),
        FormatExport::Quadratus => quadratus(&s.lignes, d.comptes_tiers),
        FormatExport::CegidCcmx => cegid_ccmx(&s.lignes, d.comptes_tiers),
    };
    let mut ids: Vec<i64> = s.lignes.iter().map(|l| l.ecriture_id).collect();
    ids.sort_unstable();
    ids.dedup();
    Ok(Contenu { octets, ecritures: ids.len() as i64, lignes: s.lignes.len() as i64, du: s.du, au: s.au, ids })
}

/// Écrit le fichier `chemin` ; les formats du comptable posent la date d'export.
pub fn exporter(conn: &mut Connection, d: &DemandeExportCompta, chemin: &Path) -> Resultat<BilanExport> {
    let c = contenu(conn, d)?;
    std::fs::write(chemin, &c.octets).map_err(|e| AppError::validation("chemin", tr!("Fichier impossible à écrire : {erreur}", erreur = e)))?;
    let fichier = chemin.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tx = conn.transaction()?;
    if !d.format.est_fec() {
        let mut maj = tx.prepare("UPDATE ecritures SET exportee_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1 AND exportee_le IS NULL")?;
        for id in &c.ids {
            maj.execute([id])?;
        }
    }
    let details = json!({
        "journal": d.journal,
        "nouvellesSeulement": d.nouvelles_seulement,
        "comptesTiers": d.comptes_tiers,
        "exerciceId": d.exercice_id,
        "chemin": chemin.to_string_lossy(),
    });
    tracer(&tx, "export", d.format.code(), Some(&c.du), Some(&c.au), &fichier, None, c.ecritures, c.lignes, &details)?;
    tx.commit()?;
    Ok(BilanExport { ecritures: c.ecritures, lignes: c.lignes, fichier })
}

// ---------------------------------------------------------------------------
// Formats
// ---------------------------------------------------------------------------

fn aaaammjj(d: &str) -> String {
    d.get(..10).unwrap_or(d).replace('-', "")
}

fn jjmmaa(d: &str) -> String {
    match (d.get(..4), d.get(5..7), d.get(8..10)) {
        (Some(a), Some(m), Some(j)) => format!("{j}{m}{}", &a[2..]),
        _ => String::new(),
    }
}

/// Centimes en « 1234.56 » (point) ou « 1234,56 » (virgule).
fn montant(centimes: i64, virgule: bool) -> String {
    let t = format!("{}.{:02}", centimes.abs() / 100, centimes.abs() % 100);
    let t = if centimes < 0 { format!("-{t}") } else { t };
    if virgule { t.replace('.', ",") } else { t }
}

/// Le compte et son libellé, selon les comptes de tiers choisis.
fn compte_de(l: &Ligne, tiers: ComptesTiers) -> (String, String) {
    match (tiers, &l.tiers_code) {
        (ComptesTiers::Auxiliaire, Some(code)) => (code.clone(), l.tiers_nom.clone().unwrap_or_default()),
        _ => (l.compte.clone(), l.compte_libelle.clone()),
    }
}

/// Coupe à `n` caractères (une zone ne porte ni tabulation ni retour à la ligne).
fn couper(t: &str, n: usize) -> String {
    t.chars().map(|c| if c.is_control() { ' ' } else { c }).take(n).collect()
}

/// À gauche sur `n` caractères (coupé ou complété d'espaces).
fn gauche(t: &str, n: usize) -> String {
    format!("{:<n$}", couper(t, n))
}

/// À droite sur `n` caractères (les derniers gardés).
fn droite(t: &str, n: usize, remplissage: char) -> String {
    let c: Vec<char> = t.chars().collect();
    let garde: String = c[c.len().saturating_sub(n)..].iter().collect();
    let manque = n - garde.chars().count();
    format!("{}{garde}", remplissage.to_string().repeat(manque))
}

/// FEC : en-tête, 18 colonnes séparées par des tabulations, ISO-8859-15, CRLF.
fn fec(lignes: &[Ligne], provisoire: bool) -> Vec<u8> {
    const COLONNES: [&str; 18] = [
        "JournalCode", "JournalLib", "EcritureNum", "EcritureDate", "CompteNum", "CompteLib", "CompAuxNum", "CompAuxLib", "PieceRef", "PieceDate", "EcritureLib", "Debit", // i18n-ignorer : format
        "Credit", "EcritureLet", "DateLet", "ValidDate", "Montantdevise", "Idevise", // i18n-ignorer : format
    ];
    let propre = |t: &str| t.replace(['\t', '\r', '\n', '|'], " ").trim().to_string();
    let mut texte = String::new();
    texte.push_str(&COLONNES.join("\t"));
    texte.push_str("\r\n");
    let mut provisoires = 0;
    let mut courant: Option<(i64, String)> = None;
    for l in lignes {
        let numero = match &courant {
            Some((id, n)) if *id == l.ecriture_id => n.clone(),
            _ => {
                let n = if l.numero.is_empty() || (provisoire && l.validee_le.is_none()) {
                    provisoires += 1;
                    format!("P{provisoires:06}")
                } else {
                    l.numero.clone()
                };
                courant = Some((l.ecriture_id, n.clone()));
                n
            }
        };
        let libelle = if l.libelle.trim().is_empty() { "Sans libellé".to_string() } else { l.libelle.clone() }; // i18n-ignorer : FEC
        let champs = [
            propre(&l.journal),
            propre(&l.journal_libelle),
            numero,
            aaaammjj(&l.date),
            propre(&l.compte),
            propre(&l.compte_libelle),
            propre(l.tiers_code.as_deref().unwrap_or("")),
            propre(l.tiers_nom.as_deref().unwrap_or("")),
            propre(&l.piece_ref),
            aaaammjj(&l.piece_date),
            propre(&libelle),
            montant(l.debit, true),
            montant(l.credit, true),
            propre(l.lettrage.as_deref().unwrap_or("")),
            l.lettrage.as_ref().and(l.date_lettrage.as_deref()).map(aaaammjj).unwrap_or_default(),
            l.validee_le.as_deref().map(aaaammjj).unwrap_or_default(),
            String::new(),
            String::new(),
        ];
        texte.push_str(&champs.join("\t"));
        texte.push_str("\r\n");
    }
    iso8859_15(&texte)
}

/// EBP Pivot : `###EBPPivotV1` puis, par ligne : n°, date JJMMAA, journal, compte, vide,
/// "libellé", "pièce", montant, D ou C, échéance JJMMAA, EUR ; ASCII, CRLF.
fn ebp_pivot(lignes: &[Ligne], tiers: ComptesTiers) -> Vec<u8> {
    let guillemets = |t: &str| format!("\"{}\"", ascii(t).replace('"', "'"));
    let mut texte = String::from("###EBPPivotV1\r\n");
    for (i, l) in lignes.iter().enumerate() {
        let (compte, _) = compte_de(l, tiers);
        let (m, sens) = if l.credit > 0 { (l.credit, 'C') } else { (l.debit, 'D') };
        texte.push_str(&format!(
            "{},{},{},{},,{},{},{},{},{},EUR\r\n",
            i + 1,
            jjmmaa(&l.date),
            ascii(&l.journal),
            ascii(&compte).replace(',', " "),
            guillemets(&l.libelle),
            guillemets(&l.piece_ref),
            montant(m, false),
            sens,
            l.echeance.as_deref().map(jjmmaa).unwrap_or_default(),
        ));
    }
    texte.into_bytes()
}

/// Sage Ximport : largeur fixe (137 caractères), ASCII, CRLF : n° de mouvement (5, à droite),
/// journal (2), date AAAAMMJJ (8), échéance (8), pièce (12), compte (11), libellé (25), montant
/// (13, à droite), sens (1), pointage (12), analytique (6), libellé du compte (34).
fn sage_ximport(lignes: &[Ligne], tiers: ComptesTiers) -> Vec<u8> {
    let mut texte = String::new();
    for l in lignes {
        let (compte, libelle_compte) = compte_de(l, tiers);
        let (m, sens) = if l.credit > 0 { (l.credit, 'C') } else { (l.debit, 'D') };
        let mouvement = l.numero.trim_start_matches('0');
        texte.push_str(&droite(&ascii(if mouvement.is_empty() { "0" } else { mouvement }), 5, ' '));
        texte.push_str(&gauche(&ascii(&l.journal), 2));
        texte.push_str(&aaaammjj(&l.date));
        texte.push_str(&gauche(&l.echeance.as_deref().map(aaaammjj).unwrap_or_default(), 8));
        texte.push_str(&gauche(&ascii(&l.piece_ref), 12));
        texte.push_str(&gauche(&ascii(&compte), 11));
        texte.push_str(&gauche(&ascii(&l.libelle), 25));
        texte.push_str(&droite(&montant(m, false), 13, ' '));
        texte.push(sens);
        texte.push_str(&" ".repeat(12 + 6));
        texte.push_str(&gauche(&ascii(&libelle_compte), 34));
        texte.push_str("\r\n");
    }
    texte.into_bytes()
}

/// Quadratus (QuadraCompta, enregistrements « M ») : compte (8, complété de zéros), journal (2),
/// folio 000, date JJMMAA, code libellé, libellé court (20), sens, signe, montant en centimes (12),
/// 44 espaces, pièce (8, à droite), EUR, journal (3), libellé (30), 12 espaces ; Windows-1252, CRLF.
fn quadratus(lignes: &[Ligne], tiers: ComptesTiers) -> Vec<u8> {
    let mut texte = String::new();
    for l in lignes {
        let (compte, _) = compte_de(l, tiers);
        let compte = if compte.chars().all(|c| c.is_ascii_digit()) { format!("{:0<8}", couper(&compte, 8)) } else { gauche(&compte, 8) };
        let (m, sens) = if l.credit > 0 { (l.credit, 'C') } else { (l.debit, 'D') };
        texte.push('M');
        texte.push_str(&compte);
        texte.push_str(&droite(&couper(&l.journal, 6), 2, ' '));
        texte.push_str("000");
        texte.push_str(&jjmmaa(&l.date));
        texte.push(' ');
        texte.push_str(&" ".repeat(20));
        texte.push(sens);
        texte.push('+');
        texte.push_str(&droite(&m.to_string(), 12, '0'));
        texte.push_str(&" ".repeat(44));
        texte.push_str(&droite(&couper(&l.piece_ref, 200), 8, ' '));
        texte.push_str("EUR");
        texte.push_str(&gauche(&l.journal, 3));
        texte.push_str(&gauche(&l.libelle, 30));
        texte.push_str(&" ".repeat(12));
        texte.push_str("\r\n");
    }
    windows_1252(&texte)
}

/// Cegid CCMX : n° de ligne, date JJMMAA, journal, compte, libellé du compte (34), libellé (39),
/// vide, débit, crédit, vide ; virgules (aucune dans les zones), Windows-1252, CRLF.
fn cegid_ccmx(lignes: &[Ligne], tiers: ComptesTiers) -> Vec<u8> {
    let sans_virgule = |t: &str| t.replace(',', " ");
    let mut texte = String::new();
    for (i, l) in lignes.iter().enumerate() {
        let (compte, libelle_compte) = compte_de(l, tiers);
        texte.push_str(&format!(
            "{},{},{},{},{},{},,{},{},\r\n",
            i + 1,
            jjmmaa(&l.date),
            sans_virgule(&l.journal),
            sans_virgule(&compte),
            couper(&sans_virgule(&libelle_compte), 34),
            couper(&sans_virgule(&l.libelle), 39),
            montant(l.debit, false),
            montant(l.credit, false),
        ));
    }
    windows_1252(&texte)
}
