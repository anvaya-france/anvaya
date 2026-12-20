//! Imports d'écritures (étape 10F) : un FEC (colonnes par leur nom, tabulation ou `|`, débit et
//! crédit ou montant et sens) ou un tableau CSV ou Excel (journal, date, pièce, compte, libellé,
//! débit, crédit ; tiers et échéance facultatifs).
//!
//! - **Écritures** : chacune telle quelle (origine `import`), dans le journal d'anvaya choisi pour
//!   chaque journal du fichier ; datées à partir du début de la comptabilité, après le
//!   verrouillage ; un compte inconnu est créé avec son libellé (FEC) ; le tiers retrouvé par son
//!   code.
//! - **À-nouveaux** : une écriture d'ouverture au début de la comptabilité, d'après les soldes du
//!   fichier (le FEC de l'exercice précédent) : comptes de bilan tels quels, charges et produits
//!   en résultat (120 ou 129), comptes clients et fournisseurs en 890 (anvaya reprend le détail
//!   des factures ouvertes en à-nouveaux de son côté, contre 890).
//!
//! Tout ou rien ; refusé si une écriture ne s'équilibre pas ; le même fichier ne s'importe pas deux
//! fois ; un import dont rien n'est validé s'annule.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::tracer;
use crate::catalogue::import::fichier::{self, Lecture};
use crate::catalogue::import::valeurs::{self, Cellule};
use crate::compta::model::{Actualisation, LigneCalculee};
use crate::compta::parametres::{self, exercice_pour};
use crate::compta::releves::montant_texte;
use crate::error::{AppError, Resultat};
use crate::tr;
use crate::impression::fichiers::empreinte;
use crate::commun::format;
use crate::i18n::langue_interface;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormatImport {
    Fec,
    Tableur,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModeImport {
    #[default]
    Ecritures,
    ANouveaux,
}

#[derive(Debug, Clone)]
struct LigneLue {
    compte: String,
    compte_libelle: String,
    aux: Option<String>,
    libelle: String,
    debit: i64,
    credit: i64,
    echeance: Option<String>,
}

#[derive(Debug, Clone)]
struct EcritureLue {
    journal: String,
    journal_libelle: String,
    numero: String,
    date: String,
    piece: String,
    piece_date: String,
    libelle: String,
    /// Ligne du fichier de sa première ligne.
    ligne: usize,
    lignes: Vec<LigneLue>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JournalLu {
    pub code: String,
    pub libelle: String,
    pub ecritures: i64,
    /// Journal d'anvaya proposé.
    pub propose: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompteACreer {
    pub numero: String,
    pub libelle: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyseImport {
    pub format: FormatImport,
    pub fichier: String,
    pub ecritures: i64,
    pub lignes: i64,
    pub du: Option<String>,
    pub au: Option<String>,
    pub journaux: Vec<JournalLu>,
    pub comptes_a_creer: Vec<CompteACreer>,
    /// Codes de tiers inconnus : leurs lignes s'importent sans tiers.
    pub tiers_inconnus: Vec<String>,
    /// Ce qui empêche l'import.
    pub erreurs: Vec<String>,
    pub debut: String,
    /// Écritures datées d'avant le début de la comptabilité (à importer en à-nouveaux).
    pub avant_debut: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BilanImportCompta {
    pub ecritures: i64,
    pub lignes: i64,
    pub comptes_crees: i64,
    pub echange_id: i64,
}

fn erreur<T>(message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation("fichier", message))
}

/// Nom de colonne comparable : minuscules, sans accents, espaces ni ponctuation.
fn cle_colonne(t: &str) -> String {
    crate::commun::pays::sans_accents(t).chars().filter(char::is_ascii_alphanumeric).collect()
}

// En-têtes reconnus d'un tableau d'écritures, après `cle_colonne` (minuscules, sans accent ni
// espace) : français d'abord, puis anglais et espagnol. Les en-têtes officiels du FEC
// (JournalCode, EcritureNum…) restent ceux du FEC.
const COL_JOURNAL: &[&str] = &["journal", "codejournal", "journalcode", "diario", "codigodiario", "libro"];
const COL_DATE: &[&str] = &["date", "dateecriture", "entrydate", "postingdate", "fecha", "fechaasiento"];
const COL_COMPTE: &[&str] = &[
    "compte", "numerocompte", "ncompte", "comptegeneral", "account", "accountnumber", "accountno", "accountcode", "cuenta", "numerocuenta", "ncuenta",
    "cuentacontable", "subcuenta",
];
const COL_DEBIT: &[&str] = &["debit", "dr", "debe"];
const COL_CREDIT: &[&str] = &["credit", "cr", "haber"];
const COL_MONTANT: &[&str] = &["montant", "amount", "importe"];
const COL_SENS: &[&str] = &["sens", "direction", "debitcredit", "sentido", "debehaber"];
const COL_PIECE: &[&str] = &[
    "piece", "npiece", "numeropiece", "reference", "pieceref", "ref", "documentref", "voucher", "voucherno", "documento", "ndocumento",
    "numerodocumento", "referencia", "asiento", "nasiento", "numeroasiento",
];
const COL_LIBELLE: &[&str] = &["libelle", "label", "intitule", "description", "narrative", "concepto", "descripcion"];
const COL_TIERS: &[&str] = &["tiers", "auxiliaire", "codetiers", "compteauxiliaire", "thirdparty", "thirdpartycode", "party", "tercero", "codigotercero", "auxiliar"];
const COL_ECHEANCE: &[&str] = &["echeance", "dateecheance", "duedate", "vencimiento", "fechavencimiento"];

/// Débit et crédit d'un montant et de son sens : D / C (FEC), +1 / -1, Dr / Cr, Debe / Haber (D / H).
fn selon_sens(m: Option<i64>, sens: &str) -> (Option<i64>, Option<i64>) {
    match crate::commun::pays::sans_accents(sens).to_uppercase().as_str() {
        "D" | "+1" | "1" | "DR" | "DEBIT" | "DEBE" => (m, Some(0)),
        "C" | "-1" | "CR" | "CREDIT" | "H" | "HABER" => (Some(0), m),
        _ => (None, None),
    }
}

fn texte(c: Option<&Cellule>) -> String {
    c.map(|x| x.texte().trim().to_string()).unwrap_or_default()
}

fn montant(c: Option<&Cellule>) -> Option<i64> {
    match c {
        None | Some(Cellule::Vide) => Some(0),
        Some(Cellule::Nombre(n)) => Some((n * 100.0).round() as i64),
        Some(x) => {
            let t = x.texte();
            if t.trim().is_empty() { Some(0) } else { montant_texte(&t) }
        }
    }
}

/// Lit le fichier : FEC (d'après ses colonnes) ou tableau d'écritures.
fn lire(chemin: &Path) -> Resultat<(FormatImport, Vec<EcritureLue>)> {
    let feuille = fichier::lire(chemin, &Lecture::default(), None)?;
    let mut lignes = feuille.lignes.into_iter().filter(|(_, c)| c.iter().any(|x| !x.est_vide()));
    let Some((_, entete)) = lignes.next() else { return erreur(tr!("Ce fichier est vide.")) };
    let noms: Vec<String> = entete.iter().map(|c| cle_colonne(&c.texte())).collect();
    let col = |candidats: &[&str]| noms.iter().position(|n| candidats.contains(&n.as_str()));
    let lignes: Vec<(usize, Vec<Cellule>)> = lignes.collect();
    if col(&["journalcode"]).is_some() && col(&["ecriturenum"]).is_some() {
        lire_fec(&lignes, &col)
    } else {
        lire_tableur(&lignes, &col)
    }
}

type Colonne<'a> = dyn Fn(&[&str]) -> Option<usize> + 'a;

fn requise(col: &Colonne<'_>, candidats: &[&str], nom: &str) -> Resultat<usize> {
    col(candidats).ok_or_else(|| AppError::validation("fichier", tr!("Colonne « {nom} » introuvable.", nom = nom)))
}

fn lire_fec(lignes: &[(usize, Vec<Cellule>)], col: &Colonne<'_>) -> Resultat<(FormatImport, Vec<EcritureLue>)> {
    let (journal, journal_lib, numero, date) =
        (requise(col, &["journalcode"], "JournalCode")?, col(&["journallib"]), requise(col, &["ecriturenum"], "EcritureNum")?, requise(col, &["ecrituredate"], "EcritureDate")?);
    let (compte, compte_lib, aux) = (requise(col, &["comptenum"], "CompteNum")?, col(&["comptelib"]), col(&["compauxnum"]));
    let (piece, piece_date, libelle) = (col(&["pieceref"]), col(&["piecedate"]), col(&["ecriturelib"]));
    let (debit, credit, montant_col, sens) = (col(&["debit"]), col(&["credit"]), col(COL_MONTANT), col(COL_SENS));
    if (debit.is_none() || credit.is_none()) && (montant_col.is_none() || sens.is_none()) {
        return erreur(tr!("Colonnes « Debit » et « Credit » introuvables, ni « Montant » et « Sens » (ou leurs équivalents anglais « Amount » et « Direction », espagnols « Importe » et « Sentido »)."));
    }
    let mut ecritures: Vec<EcritureLue> = Vec::new();
    let mut index: HashMap<(String, String), usize> = HashMap::new();
    for (n, c) in lignes {
        let cell = |k: Option<usize>| k.and_then(|k| c.get(k));
        let d = valeurs::date(cell(Some(date)).unwrap_or(&Cellule::Vide)).ok_or_else(|| AppError::validation("fichier", tr!("Ligne {n} : date illisible.", n = n)))?;
        let (db, cr) = match (debit, credit) {
            (Some(a), Some(b)) => (montant(cell(Some(a))), montant(cell(Some(b)))),
            _ => selon_sens(montant(cell(montant_col)), &texte(cell(sens))),
        };
        let (Some(db), Some(cr)) = (db, cr) else { return erreur(tr!("Ligne {n} : montant illisible.", n = n)) };
        let cle = (texte(cell(Some(journal))), texte(cell(Some(numero))));
        let i = match index.get(&cle) {
            Some(i) => *i,
            None => {
                let pd = valeurs::date(cell(piece_date).unwrap_or(&Cellule::Vide)).unwrap_or_else(|| d.clone());
                ecritures.push(EcritureLue {
                    journal: cle.0.clone(),
                    journal_libelle: texte(cell(journal_lib)),
                    numero: cle.1.clone(),
                    date: d.clone(),
                    piece: texte(cell(piece)),
                    piece_date: pd,
                    libelle: texte(cell(libelle)),
                    ligne: *n,
                    lignes: Vec::new(),
                });
                index.insert(cle, ecritures.len() - 1);
                ecritures.len() - 1
            }
        };
        ecritures[i].lignes.push(LigneLue {
            compte: texte(cell(Some(compte))),
            compte_libelle: texte(cell(compte_lib)),
            aux: Some(texte(cell(aux))).filter(|a| !a.is_empty()),
            libelle: texte(cell(libelle)),
            debit: db,
            credit: cr,
            echeance: None,
        });
    }
    Ok((FormatImport::Fec, ecritures))
}

fn lire_tableur(lignes: &[(usize, Vec<Cellule>)], col: &Colonne<'_>) -> Resultat<(FormatImport, Vec<EcritureLue>)> {
    // Les noms des colonnes attendues dans le fichier (en-têtes), cités dans le message d'erreur
    // en français, anglais et espagnol.
    let journal = requise(col, COL_JOURNAL, "Journal / Diario")?; // i18n-ignorer : format
    let date = requise(col, COL_DATE, "Date / Fecha")?; // i18n-ignorer : format
    let compte = requise(col, COL_COMPTE, "Compte / Account / Cuenta")?; // i18n-ignorer : format
    // Débit et crédit, ou bien un montant et son sens.
    let (montant_col, sens) = (col(COL_MONTANT), col(COL_SENS));
    let (debit, credit) = match (col(COL_DEBIT), col(COL_CREDIT), montant_col, sens) {
        (Some(d), Some(c), _, _) => (Some(d), Some(c)),
        (_, _, Some(_), Some(_)) => (None, None),
        _ => (Some(requise(col, COL_DEBIT, "Débit / Debit / Debe")?), Some(requise(col, COL_CREDIT, "Crédit / Credit / Haber")?)), // i18n-ignorer : format
    };
    let piece = col(COL_PIECE);
    let libelle = col(COL_LIBELLE);
    let tiers = col(COL_TIERS);
    let echeance = col(COL_ECHEANCE);
    let mut ecritures: Vec<EcritureLue> = Vec::new();
    for (n, c) in lignes {
        let cell = |k: Option<usize>| k.and_then(|k| c.get(k));
        let d = valeurs::date(cell(Some(date)).unwrap_or(&Cellule::Vide)).ok_or_else(|| AppError::validation("fichier", tr!("Ligne {n} : date illisible.", n = n)))?;
        let (db, cr) = match (debit, credit) {
            (Some(a), Some(b)) => (montant(cell(Some(a))), montant(cell(Some(b)))),
            _ => selon_sens(montant(cell(montant_col)), &texte(cell(sens))),
        };
        let (Some(db), Some(cr)) = (db, cr) else {
            return erreur(tr!("Ligne {n} : montant illisible.", n = n));
        };
        let j = texte(cell(Some(journal))).to_uppercase();
        let p = Some(texte(cell(piece))).filter(|x| !x.is_empty()).unwrap_or_else(|| "IMPORT".into());
        let l = texte(cell(libelle));
        let nouvelle = !matches!(ecritures.last(), Some(e) if e.journal == j && e.date == d && e.piece == p);
        if nouvelle {
            ecritures.push(EcritureLue {
                journal: j.clone(),
                journal_libelle: String::new(),
                numero: format!("{}", ecritures.len() + 1),
                date: d.clone(),
                piece: p,
                piece_date: d.clone(),
                libelle: if l.is_empty() { "Import".into() } else { l.clone() }, // i18n-ignorer : FEC
                ligne: *n,
                lignes: Vec::new(),
            });
        }
        if let Some(e) = ecritures.last_mut() {
            e.lignes.push(LigneLue {
                compte: texte(cell(Some(compte))),
                compte_libelle: String::new(),
                aux: Some(texte(cell(tiers))).filter(|a| !a.is_empty()),
                libelle: l,
                debit: db,
                credit: cr,
                echeance: cell(echeance).and_then(valeurs::date),
            });
        }
    }
    Ok((FormatImport::Tableur, ecritures))
}

/// Un numéro de compte valable : 2 à 12 chiffres, commençant par 1 à 8.
fn numero_valide(n: &str) -> bool {
    (2..=12).contains(&n.len()) && n.chars().all(|c| c.is_ascii_digit()) && ('1'..='8').contains(&n.chars().next().unwrap_or('0'))
}

/// Journal d'anvaya proposé pour un journal du fichier.
fn proposer(conn: &Connection, code: &str, libelle: &str) -> Resultat<String> {
    let existe: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM journaux WHERE code = ?1 AND actif = 1)", [code], |r| r.get(0))?;
    if existe {
        return Ok(code.to_string());
    }
    let p = parametres::lire(conn)?;
    let t = format!("{} {}", code, libelle).to_lowercase();
    Ok(if t.contains("vente") || code.starts_with("VT") || code.starts_with("VE") {
        p.journal_ventes
    } else if t.contains("achat") || code.starts_with("HA") || code.starts_with("AC") {
        p.journal_achats
    } else if t.contains("banque") || code.starts_with("BQ") || code.starts_with("BN") {
        p.journal_banque
    } else if t.contains("caisse") || code.starts_with("CA") {
        p.journal_caisse
    } else if t.contains("nouveau") || t.contains("ouverture") || code == "AN" || code == "RAN" {
        p.journal_ouverture
    } else {
        p.journal_od
    })
}

fn deja_importe(conn: &Connection, empreinte: &str) -> Resultat<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT cree_le FROM echanges_comptables WHERE sens = 'import' AND empreinte = ?1 AND annule_le IS NULL ORDER BY id DESC LIMIT 1",
            [empreinte],
            |r| r.get(0),
        )
        .optional()?)
}

fn analyser_lu(conn: &Connection, fichier: &str, format: FormatImport, ecritures: &[EcritureLue]) -> Resultat<AnalyseImport> {
    let debut = parametres::lire(conn)?.debut;
    let mut journaux: BTreeMap<String, (String, i64)> = BTreeMap::new();
    let mut comptes: BTreeMap<String, String> = BTreeMap::new();
    let mut aux: BTreeSet<String> = BTreeSet::new();
    let mut erreurs = Vec::new();
    for e in ecritures {
        let j = journaux.entry(e.journal.clone()).or_insert((e.journal_libelle.clone(), 0));
        j.1 += 1;
        let (d, c): (i64, i64) = e.lignes.iter().fold((0, 0), |(d, c), l| (d + l.debit, c + l.credit));
        if d != c {
            erreurs.push(tr!(
                "Écriture {journal} {numero} (ligne {ligne}) déséquilibrée : débit {debit}, crédit {credit}.",
                journal = e.journal,
                numero = e.numero,
                ligne = e.ligne,
                debit = format::euros(langue_interface(), d),
                credit = format::euros(langue_interface(), c)
            ));
        }
        if e.lignes.iter().filter(|l| l.debit != l.credit).count() < 2 {
            erreurs.push(tr!("Écriture {journal} {numero} (ligne {ligne}) : moins de deux lignes.", journal = e.journal, numero = e.numero, ligne = e.ligne));
        }
        if e.journal.is_empty() {
            erreurs.push(tr!("Ligne {n} : journal manquant.", n = e.ligne));
        }
        for l in &e.lignes {
            comptes.entry(l.compte.clone()).or_insert_with(|| l.compte_libelle.clone());
            if let Some(a) = &l.aux {
                aux.insert(a.clone());
            }
        }
    }
    let mut comptes_a_creer = Vec::new();
    for (numero, libelle) in &comptes {
        let existe: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM comptes WHERE numero = ?1)", [numero], |r| r.get(0))?;
        if existe {
            continue;
        }
        if !numero_valide(numero) {
            erreurs.push(tr!("Compte « {numero} » invalide : 2 à 12 chiffres, commençant par 1 à 8.", numero = numero));
        } else if libelle.trim().is_empty() {
            erreurs.push(tr!("Compte {numero} inconnu : créez-le (Comptabilité › Paramétrage › Plan comptable) ou donnez son libellé.", numero = numero));
        } else {
            comptes_a_creer.push(CompteACreer { numero: numero.clone(), libelle: libelle.clone() });
        }
    }
    let mut tiers_inconnus = Vec::new();
    for a in aux {
        let connu: bool =
            conn.query_row("SELECT EXISTS (SELECT 1 FROM clients WHERE code = ?1) OR EXISTS (SELECT 1 FROM fournisseurs WHERE code = ?1)", [&a], |r| r.get(0))?;
        if !connu {
            tiers_inconnus.push(a);
        }
    }
    let mut liste_journaux = Vec::new();
    for (code, (libelle, n)) in journaux {
        liste_journaux.push(JournalLu { propose: proposer(conn, &code, &libelle)?, code, libelle, ecritures: n });
    }
    erreurs.truncate(30);
    Ok(AnalyseImport {
        format,
        fichier: fichier.to_string(),
        ecritures: ecritures.len() as i64,
        lignes: ecritures.iter().map(|e| e.lignes.len() as i64).sum(),
        du: ecritures.iter().map(|e| e.date.clone()).min(),
        au: ecritures.iter().map(|e| e.date.clone()).max(),
        journaux: liste_journaux,
        comptes_a_creer,
        tiers_inconnus,
        erreurs,
        avant_debut: ecritures.iter().filter(|e| e.date < debut).count() as i64,
        debut,
    })
}

fn nom(chemin: &Path) -> String {
    chemin.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Ce qu'un fichier contient, et ce qui empêcherait de l'importer.
pub fn analyser(conn: &Connection, chemin: &Path) -> Resultat<AnalyseImport> {
    let (format, ecritures) = lire(chemin)?;
    let mut a = analyser_lu(conn, &nom(chemin), format, &ecritures)?;
    let octets = std::fs::read(chemin).map_err(|e| AppError::validation("fichier", e.to_string()))?;
    if let Some(le) = deja_importe(conn, &empreinte(&octets))? {
        a.erreurs.insert(0, tr!("Ce fichier est déjà importé (le {date}).", date = format::date(langue_interface(), le.get(..10).unwrap_or_default())));
    }
    Ok(a)
}

/// Les tiers par code : client ou fournisseur.
fn tiers_par_code(conn: &Connection) -> Resultat<HashMap<String, (bool, i64)>> {
    let mut m = HashMap::new();
    for ligne in conn.prepare("SELECT code, id FROM clients")?.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))? {
        let (code, id) = ligne?;
        m.insert(code, (true, id));
    }
    for ligne in conn.prepare("SELECT code, id FROM fournisseurs")?.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))? {
        let (code, id) = ligne?;
        m.entry(code).or_insert((false, id));
    }
    Ok(m)
}

/// Vérifie qu'une écriture peut être datée de `date`.
fn date_ouverte(conn: &Connection, date: &str, debut: &str, verrou: Option<&str>) -> Resultat<()> {
    if date < debut {
        return erreur(tr!(
            "Une écriture est datée du {date}, avant le début de la comptabilité dans anvaya ({debut}) : importez ce fichier en à-nouveaux.",
            date = format::date(langue_interface(), date),
            debut = format::date(langue_interface(), debut)
        ));
    }
    if let Some(v) = verrou.filter(|v| date <= *v) {
        return erreur(tr!("Une écriture est datée du {date} : la comptabilité est validée jusqu'au {verrou}.", date = format::date(langue_interface(), date), verrou = format::date(langue_interface(), v)));
    }
    let cloture: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM exercices WHERE cloture = 1 AND ?1 BETWEEN date_debut AND date_fin)", [date], |r| r.get(0))?;
    if cloture {
        return erreur(tr!("Une écriture est datée du {date}, dans un exercice clôturé.", date = format::date(langue_interface(), date)));
    }
    let proche: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM exercices WHERE ?1 BETWEEN date_debut AND date_fin) OR ?1 <= date((SELECT max(date_fin) FROM exercices), '+12 months')",
        [date],
        |r| r.get(0),
    )?;
    if !proche {
        return erreur(tr!("Une écriture est datée du {date}, hors des exercices (Préférences › Exercice).", date = format::date(langue_interface(), date)));
    }
    Ok(())
}

/// Importe le fichier ; `journaux` : journal d'anvaya choisi pour chaque journal du fichier.
pub fn importer(conn: &mut Connection, chemin: &Path, mode: ModeImport, journaux: &HashMap<String, String>) -> Resultat<BilanImportCompta> {
    let octets = std::fs::read(chemin).map_err(|e| AppError::validation("fichier", e.to_string()))?;
    let empreinte = empreinte(&octets);
    if let Some(le) = deja_importe(conn, &empreinte)? {
        return erreur(tr!("Ce fichier est déjà importé (le {date}).", date = format::date(langue_interface(), le.get(..10).unwrap_or_default())));
    }
    let (format, ecritures) = lire(chemin)?;
    let fichier = nom(chemin);
    let a = analyser_lu(conn, &fichier, format, &ecritures)?;
    if let Some(e) = a.erreurs.first() {
        return erreur(e.clone());
    }
    if ecritures.is_empty() {
        return erreur(tr!("Ce fichier ne contient aucune écriture."));
    }
    let p = parametres::lire(conn)?;
    let creer: HashMap<String, String> = a.comptes_a_creer.iter().map(|c| (c.numero.clone(), c.libelle.clone())).collect();
    let tx = conn.transaction()?;
    let details = json!({ "mode": mode, "journaux": journaux, "format": format });
    let fmt = match format {
        FormatImport::Fec => "fec",
        FormatImport::Tableur => "tableur",
    };
    let mut comptes_crees = 0;
    let mut creer_compte = |tx: &Connection, numero: &str| -> Resultat<()> {
        if let Some(libelle) = creer.get(numero) {
            let n = tx.execute("INSERT OR IGNORE INTO comptes (numero, libelle, origine) VALUES (?1, ?2, 'utilisateur')", params![numero, libelle])?;
            comptes_crees += n as i64;
        }
        Ok(())
    };
    let mut bilan = Actualisation::default();
    let (nombre, lignes, echange_id) = match mode {
        ModeImport::Ecritures => {
            for e in &ecritures {
                date_ouverte(&tx, &e.date, &p.debut, p.date_verrouillage.as_deref())?;
            }
            for j in a.journaux.iter().map(|j| &j.code) {
                let cible = journaux.get(j).ok_or_else(|| AppError::validation("journaux", tr!("Choisissez le journal d'anvaya pour le journal « {journal} ».", journal = j)))?;
                let actif: bool = tx.query_row("SELECT EXISTS (SELECT 1 FROM journaux WHERE code = ?1 AND actif = 1)", [cible], |r| r.get(0))?;
                if !actif {
                    return Err(AppError::validation("journaux", tr!("Le journal « {journal} » n'existe pas ou est désactivé.", journal = cible)));
                }
            }
            let echange = tracer(&tx, "import", fmt, a.du.as_deref(), a.au.as_deref(), &fichier, Some(&empreinte), ecritures.len() as i64, a.lignes, &details)?;
            let tiers = tiers_par_code(&tx)?;
            for e in &ecritures {
                let journal = &journaux[&e.journal];
                let exercice = exercice_pour(&tx, &e.date, &mut bilan)?;
                let libelle = if e.libelle.is_empty() { format!("Import {} {}", e.journal, e.numero) } else { e.libelle.clone() }; // i18n-ignorer : FEC
                let piece = if e.piece.is_empty() { format!("{}-{}", e.journal, e.numero) } else { e.piece.clone() };
                tx.execute(
                    "INSERT INTO ecritures (journal, date, piece_ref, piece_date, libelle, origine, exercice_id, echange_id)
                     VALUES (?1, ?2, ?3, ?4, ?5, 'import', ?6, ?7)",
                    params![journal, e.date, piece, e.piece_date, libelle, exercice, echange],
                )?;
                let id = tx.last_insert_rowid();
                let mut calculees = Vec::new();
                for l in e.lignes.iter().filter(|l| l.debit != l.credit) {
                    creer_compte(&tx, &l.compte)?;
                    let (client_id, fournisseur_id) = match l.aux.as_ref().and_then(|a| tiers.get(a)) {
                        Some((true, id)) if l.compte.starts_with("41") => (Some(*id), None),
                        Some((false, id)) if l.compte.starts_with("40") => (None, Some(*id)),
                        _ => (None, None),
                    };
                    let net = l.debit - l.credit;
                    calculees.push(LigneCalculee {
                        compte: l.compte.clone(),
                        client_id,
                        fournisseur_id,
                        libelle: if l.libelle.is_empty() { libelle.clone() } else { l.libelle.clone() },
                        debit: net.max(0),
                        credit: (-net).max(0),
                        echeance: l.echeance.clone(),
                    });
                }
                crate::compta::repo::remplacer_lignes(&tx, id, &calculees)?;
            }
            (ecritures.len() as i64, a.lignes, echange)
        }
        ModeImport::ANouveaux => {
            let deja: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM echanges_comptables x WHERE x.sens = 'import' AND x.annule_le IS NULL AND x.details LIKE '%\"a_nouveaux\"%'
                                AND EXISTS (SELECT 1 FROM ecritures e WHERE e.echange_id = x.id))",
                [],
                |r| r.get(0),
            )?;
            if deja {
                return erreur(tr!("Des à-nouveaux sont déjà importés : annulez cet import (Historique) avant d'en importer d'autres."));
            }
            date_ouverte(&tx, &p.debut, &p.debut, p.date_verrouillage.as_deref())?;
            // S'il manque, le compte par défaut est cité par son libellé à l'écran.
            let defaut = |cle: &str| -> Resultat<String> {
                tx.query_row("SELECT compte FROM comptes_defaut WHERE cle = ?1", [cle], |r| r.get(0)).optional()?.ok_or_else(|| {
                    let libelle = crate::parametres::comptes::libelle_defaut(cle, crate::i18n::langue_interface());
                    AppError::validation("fichier", tr!("Compte par défaut « {libelle} » manquant (Préférences › Comptes par défaut).", libelle = libelle))
                })
            };
            let collectifs = crate::compta::saisie::collectifs(&tx)?;
            let mut soldes: BTreeMap<String, i64> = BTreeMap::new();
            let (mut resultat, mut tiers_total) = (0i64, 0i64);
            for l in ecritures.iter().flat_map(|e| &e.lignes) {
                let m = l.debit - l.credit;
                match l.compte.chars().next() {
                    Some('6') | Some('7') => resultat += m,
                    _ if collectifs.iter().any(|c| l.compte.starts_with(c.as_str())) => tiers_total += m,
                    _ => *soldes.entry(l.compte.clone()).or_default() += m,
                }
            }
            let ouverture = defaut("bilan_ouverture")?;
            if resultat > 0 {
                *soldes.entry(defaut("resultat_perte")?).or_default() += resultat;
            } else if resultat < 0 {
                *soldes.entry(defaut("resultat_benefice")?).or_default() += resultat;
            }
            *soldes.entry(ouverture).or_default() += tiers_total;
            soldes.retain(|_, v| *v != 0);
            if soldes.values().sum::<i64>() != 0 {
                return erreur(tr!("Les soldes du fichier ne s'équilibrent pas."));
            }
            let echange = tracer(&tx, "import", fmt, a.du.as_deref(), a.au.as_deref(), &fichier, Some(&empreinte), 1, soldes.len() as i64, &details)?;
            let exercice = exercice_pour(&tx, &p.debut, &mut bilan)?;
            let libelle = format!("À-nouveaux repris de {fichier}"); // i18n-ignorer : FEC
            tx.execute(
                "INSERT INTO ecritures (journal, date, piece_ref, piece_date, libelle, origine, exercice_id, echange_id)
                 VALUES (?1, ?2, 'AN', ?2, ?3, 'import', ?4, ?5)",
                params![p.journal_ouverture, p.debut, libelle, exercice, echange],
            )?;
            let id = tx.last_insert_rowid();
            let mut calculees = Vec::new();
            for (compte, solde) in &soldes {
                creer_compte(&tx, compte)?;
                calculees.push(LigneCalculee {
                    compte: compte.clone(),
                    client_id: None,
                    fournisseur_id: None,
                    libelle: libelle.clone(),
                    debit: (*solde).max(0),
                    credit: (-*solde).max(0),
                    echeance: None,
                });
            }
            crate::compta::repo::remplacer_lignes(&tx, id, &calculees)?;
            (1, soldes.len() as i64, echange)
        }
    };
    tx.commit()?;
    Ok(BilanImportCompta { ecritures: nombre, lignes, comptes_crees, echange_id })
}
