//! Relevé CSV : séparateur détecté (`;`, tabulation, `,`), lignes d'en-tête, colonnes choisies
//! (date, libellé, montant ou débit et crédit, référence, date de valeur), retenues par banque.
//! Une ligne sans date est ignorée (soldes, totaux) ; une date illisible arrête l'import.

use serde::{Deserialize, Serialize};

use super::{date_iso, montant_texte, OperationLue, ReleveLu};
use crate::error::{AppError, Resultat};
use crate::tr;

fn un() -> usize {
    1
}

/// Les colonnes d'un relevé CSV (numérotées à partir de 0).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CorrespondanceCsv {
    /// `;`, `,` ou `\t` ; vide : détecté.
    #[serde(default)]
    pub separateur: String,
    #[serde(default = "un")]
    pub lignes_entete: usize,
    pub colonne_date: usize,
    /// `JJ/MM/AAAA`, `AAAA-MM-JJ`, `JJ/MM/AA` ; vide : reconnu.
    #[serde(default)]
    pub format_date: String,
    pub colonne_libelle: usize,
    #[serde(default)]
    pub colonne_libelle2: Option<usize>,
    /// Un montant signé, ou bien deux colonnes débit et crédit.
    #[serde(default)]
    pub colonne_montant: Option<usize>,
    #[serde(default)]
    pub colonne_debit: Option<usize>,
    #[serde(default)]
    pub colonne_credit: Option<usize>,
    #[serde(default)]
    pub colonne_reference: Option<usize>,
    #[serde(default)]
    pub colonne_date_valeur: Option<usize>,
}

impl CorrespondanceCsv {
    /// La plus grande colonne utilisée.
    pub fn colonnes_max(&self) -> usize {
        [Some(self.colonne_date), Some(self.colonne_libelle), self.colonne_libelle2, self.colonne_montant, self.colonne_debit, self.colonne_credit, self.colonne_reference, self.colonne_date_valeur]
            .into_iter()
            .flatten()
            .max()
            .unwrap_or(0)
    }
}

/// Séparateur le plus régulier sur les premières lignes.
fn separateur(texte: &str, choisi: &str) -> u8 {
    match choisi {
        ";" => return b';',
        "," => return b',',
        "\t" | "\\t" | "tab" => return b'\t',
        _ => {}
    }
    let lignes: Vec<&str> = texte.lines().filter(|l| !l.trim().is_empty()).take(8).collect();
    let mut meilleur = (b';', 0usize);
    for sep in [b';', b'\t', b','] {
        let comptes: Vec<usize> = lignes.iter().map(|l| l.bytes().filter(|b| *b == sep).count()).collect();
        let min = comptes.iter().copied().min().unwrap_or(0);
        if min > meilleur.1 {
            meilleur = (sep, min);
        }
    }
    meilleur.0
}

fn rangees(texte: &str, sep: u8) -> Vec<Vec<String>> {
    let mut lecteur = csv::ReaderBuilder::new().has_headers(false).flexible(true).delimiter(sep).from_reader(texte.as_bytes());
    lecteur
        .records()
        .filter_map(Result::ok)
        .map(|r| r.iter().map(|c| c.trim().to_string()).collect::<Vec<_>>())
        .filter(|r| r.iter().any(|c| !c.is_empty()))
        .collect()
}

/// En-têtes (première ligne) et `n` lignes suivantes.
pub fn apercu(texte: &str, n: usize) -> (Vec<String>, Vec<Vec<String>>) {
    let mut r = rangees(texte, separateur(texte, ""));
    if r.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let entetes = r.remove(0);
    r.truncate(n);
    (entetes, r)
}

/// Une date de cellule (format donné, ou reconnu).
pub fn date_cellule(t: &str, format: &str) -> Option<String> {
    let t = t.trim();
    let morceaux: Vec<&str> = t.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).collect();
    if morceaux.len() < 3 {
        return None;
    }
    let (a, b, c) = (morceaux[0], morceaux[1], morceaux[2]);
    let iso = format.starts_with("AAAA") || (format.is_empty() && a.len() == 4);
    if iso {
        date_iso(c.parse().ok()?, b.parse().ok()?, a.parse().ok()?)
    } else {
        date_iso(a.parse().ok()?, b.parse().ok()?, c.parse().ok()?)
    }
}

fn normaliser(t: &str) -> String {
    t.to_lowercase()
        .chars()
        .map(|c| match c {
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'à' | 'â' => 'a',
            'ô' => 'o',
            'û' | 'ù' => 'u',
            'î' | 'ï' => 'i',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// Correspondance proposée d'après les en-têtes (ou, sans en-tête reconnu, les valeurs).
pub fn deviner(entetes: &[String], lignes: &[Vec<String>]) -> CorrespondanceCsv {
    let noms: Vec<String> = entetes.iter().map(|e| normaliser(e)).collect();
    let trouver = |cles: &[&str], sauf: &[&str]| noms.iter().position(|n| cles.iter().any(|c| n.contains(c)) && !sauf.iter().any(|s| n.contains(s)));
    let date = trouver(&["date"], &["valeur"]);
    let libelle = trouver(&["libelle", "label", "designation", "description", "intitule", "operation", "nature"], &["date"]);
    let montant = trouver(&["montant", "amount", "somme"], &[]);
    let debit = trouver(&["debit"], &[]);
    let credit = trouver(&["credit"], &[]);
    let mut c = CorrespondanceCsv {
        separateur: String::new(),
        lignes_entete: 1,
        colonne_date: date.unwrap_or(0),
        format_date: String::new(),
        colonne_libelle: libelle.unwrap_or(1),
        colonne_libelle2: None,
        colonne_montant: if debit.is_some() && credit.is_some() { None } else { montant.or(Some(entetes.len().saturating_sub(1))) },
        colonne_debit: debit.filter(|_| credit.is_some()),
        colonne_credit: credit.filter(|_| debit.is_some()),
        colonne_reference: trouver(&["reference", "ref."], &[]),
        colonne_date_valeur: trouver(&["valeur"], &[]),
    };
    if date.is_none() {
        // Pas d'en-tête reconnu : la première colonne qui porte une date, la dernière un montant,
        // la plus longue un libellé.
        let premiere = std::iter::once(entetes.to_vec()).chain(lignes.iter().cloned()).next().unwrap_or_default();
        c.lignes_entete = if premiere.iter().any(|v| date_cellule(v, "").is_some()) { 0 } else { 1 };
        let exemple = if c.lignes_entete == 0 { premiere } else { lignes.first().cloned().unwrap_or_default() };
        c.colonne_date = exemple.iter().position(|v| date_cellule(v, "").is_some()).unwrap_or(0);
        c.colonne_montant = exemple.iter().rposition(|v| montant_texte(v).is_some()).or(c.colonne_montant);
        c.colonne_libelle = exemple
            .iter()
            .enumerate()
            .filter(|(i, v)| Some(*i) != c.colonne_montant && *i != c.colonne_date && montant_texte(v).is_none())
            .max_by_key(|(_, v)| v.len())
            .map_or(c.colonne_libelle, |(i, _)| i);
    }
    c
}

pub fn lire(texte: &str, c: &CorrespondanceCsv) -> Resultat<ReleveLu> {
    if c.colonne_montant.is_none() && (c.colonne_debit.is_none() || c.colonne_credit.is_none()) {
        return Err(AppError::validation("correspondance", tr!("Indiquez la colonne du montant, ou celles du débit et du crédit.")));
    }
    let toutes = rangees(texte, separateur(texte, &c.separateur));
    let mut operations = Vec::new();
    for (i, r) in toutes.iter().enumerate().skip(c.lignes_entete) {
        let cellule = |k: Option<usize>| k.and_then(|k| r.get(k)).map(String::as_str).unwrap_or("");
        let brute = cellule(Some(c.colonne_date));
        if brute.is_empty() {
            continue;
        }
        let Some(date) = date_cellule(brute, &c.format_date) else {
            return Err(AppError::validation("fichier", tr!("Ligne {ligne} : date « {brute} » illisible.", ligne = i + 1, brute = brute)));
        };
        let montant = match c.colonne_montant {
            Some(k) => montant_texte(cellule(Some(k))),
            None => {
                let d = montant_texte(cellule(c.colonne_debit)).map(|x| -x.abs());
                let cr = montant_texte(cellule(c.colonne_credit)).map(i64::abs);
                match (d, cr) {
                    (None, None) => None,
                    (d, cr) => Some(d.unwrap_or(0) + cr.unwrap_or(0)),
                }
            }
        };
        let Some(montant) = montant.filter(|m| *m != 0) else { continue };
        let libelle = [cellule(Some(c.colonne_libelle)), cellule(c.colonne_libelle2)].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" ");
        let reference = cellule(c.colonne_reference);
        operations.push(OperationLue {
            date,
            date_valeur: date_cellule(cellule(c.colonne_date_valeur), &c.format_date),
            montant,
            libelle: if libelle.is_empty() { "Opération".into() } else { libelle.split_whitespace().collect::<Vec<_>>().join(" ") }, // i18n-ignorer : donnée
            reference: (!reference.is_empty()).then(|| reference.to_string()),
            identifiant: None,
        });
    }
    if operations.is_empty() {
        return Err(AppError::validation("fichier", tr!("Aucune opération lue : vérifiez les colonnes et les lignes d'en-tête.")));
    }
    Ok(ReleveLu { operations, ..Default::default() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_debit_credit_et_entete_devinee() {
        let texte = "Date;Libellé;Débit;Crédit;Date de valeur\n05/12/2026;VIR SEPA DUPONT FA2026-00012;;1 200,00;06/12/2026\n\
                     10/12/2026;FRAIS TENUE DE COMPTE;12,50;;10/12/2026\n;Solde au 31/12;;;\n";
        let (entetes, lignes) = apercu(texte, 5);
        assert_eq!(entetes.len(), 5);
        let c = deviner(&entetes, &lignes);
        assert_eq!((c.colonne_date, c.colonne_libelle, c.colonne_debit, c.colonne_credit, c.colonne_date_valeur), (0, 1, Some(2), Some(3), Some(4)));
        let r = lire(texte, &c).unwrap();
        assert_eq!(r.operations.len(), 2, "la ligne de solde sans date est ignorée");
        assert_eq!((r.operations[0].date.as_str(), r.operations[0].montant), ("2026-12-05", 120_000));
        assert_eq!(r.operations[1].montant, -1_250);
        assert_eq!(r.operations[0].date_valeur.as_deref(), Some("2026-12-06"));
    }

    #[test]
    fn csv_montant_signe_virgules_et_date_iso() {
        let texte = "date,label,amount\n2026-12-03,\"PRLV EDF, contrat 12\",-45.90\n";
        let (entetes, lignes) = apercu(texte, 5);
        let c = deviner(&entetes, &lignes);
        let r = lire(texte, &c).unwrap();
        assert_eq!((r.operations[0].libelle.as_str(), r.operations[0].montant), ("PRLV EDF, contrat 12", -4_590));
        let mauvaise = CorrespondanceCsv { format_date: "JJ/MM/AAAA".into(), ..c };
        assert!(lire("date,label,amount\n32/13/2026,X,1\n", &mauvaise).is_err());
    }
}
