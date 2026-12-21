//! Numérotation des documents (devis, factures…).
//!
//! Un format combine du texte et des jetons : `{AAAA}` (année), `{AA}`, `{MM}` (mois)
//! et le compteur `{N}` ou `{N:5}` (sur 5 chiffres). Exemple : `FA-{AAAA}-{N:5}` → `FA-2026-00042`.
//!
//! Le numéro est pris dans la même transaction que l'enregistrement du document :
//! si l'enregistrement échoue, le compteur n'avance pas et la suite reste sans trou,
//! comme l'exige la réglementation pour les factures.

use std::fmt::Write;

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::Serialize;

use crate::error::{AppError, Resultat};
use crate::tr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemiseAZero {
    Jamais,
    Annuelle,
    Mensuelle,
}

impl RemiseAZero {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Jamais => "jamais",
            Self::Annuelle => "annuelle",
            Self::Mensuelle => "mensuelle",
        }
    }

    fn parse(s: &str) -> Resultat<Self> {
        match s {
            "jamais" => Ok(Self::Jamais),
            "annuelle" => Ok(Self::Annuelle),
            "mensuelle" => Ok(Self::Mensuelle),
            autre => Err(AppError::base(tr!("Remise à zéro inconnue : {valeur}", valeur = autre))),
        }
    }

    /// Période du compteur pour une date : `None`, `"2026"` ou `"2026-12"`.
    fn periode(self, date_iso: &str) -> Resultat<Option<String>> {
        let (annee, mois) = annee_mois(date_iso)?;
        Ok(match self {
            Self::Jamais => None,
            Self::Annuelle => Some(format!("{annee:04}")),
            Self::Mensuelle => Some(format!("{annee:04}-{mois:02}")),
        })
    }
}

/// Lit l'année et le mois d'une date ISO `AAAA-MM-JJ`.
fn annee_mois(date_iso: &str) -> Resultat<(u32, u32)> {
    let annee = date_iso.get(0..4).and_then(|s| s.parse::<u32>().ok());
    let mois = date_iso.get(5..7).and_then(|s| s.parse::<u32>().ok());
    match (annee, mois, date_iso.as_bytes().get(4)) {
        (Some(a), Some(m), Some(b'-')) if (1..=12).contains(&m) => Ok((a, m)),
        _ => Err(AppError::validation("date", tr!("Date invalide : « {date} ».", date = date_iso))),
    }
}

/// Ce qui rend un format de numérotation inutilisable.
enum DefautFormat<'a> {
    Compteurs,
    Accolade,
    Largeur,
    Jeton(&'a str),
}

fn format_invalide(format: &str, defaut: DefautFormat<'_>) -> AppError {
    let message = match defaut {
        DefautFormat::Compteurs => {
            tr!("Format de numérotation « {format} » invalide : il doit contenir un seul compteur {N} ou {N:5}.", format = format)
        }
        DefautFormat::Accolade => tr!("Format de numérotation « {format} » invalide : accolade non fermée.", format = format),
        DefautFormat::Largeur => tr!(
            "Format de numérotation « {format} » invalide : la largeur du compteur doit aller de 1 à 12.",
            format = format
        ),
        DefautFormat::Jeton(jeton) => tr!(
            "Format de numérotation « {format} » invalide : jeton {jeton} inconnu.",
            format = format,
            jeton = format!("{{{jeton}}}")
        ),
    };
    AppError::validation("format", message)
}

/// Vérifie qu'un format est utilisable : jetons connus et exactement un compteur.
pub fn valider_format(format: &str) -> Resultat<()> {
    let compteurs = format.matches("{N").count();
    if compteurs != 1 {
        return Err(format_invalide(format, DefautFormat::Compteurs));
    }
    formater(format, 1, "2000-01-01").map(|_| ())
}

/// Produit le numéro `n` selon le format, pour un document daté `date_iso`.
pub fn formater(format: &str, n: i64, date_iso: &str) -> Resultat<String> {
    let (annee, mois) = annee_mois(date_iso)?;
    let mut sortie = String::with_capacity(format.len() + 8);
    let mut reste = format;
    while let Some(debut) = reste.find('{') {
        sortie.push_str(&reste[..debut]);
        let fin = reste[debut..]
            .find('}')
            .map(|i| i + debut)
            .ok_or_else(|| format_invalide(format, DefautFormat::Accolade))?;
        let jeton = &reste[debut + 1..fin];
        // L'écriture dans une String ne peut pas échouer.
        let _ = match jeton {
            "AAAA" => write!(sortie, "{annee:04}"),
            "AA" => write!(sortie, "{:02}", annee % 100),
            "MM" => write!(sortie, "{mois:02}"),
            "N" => write!(sortie, "{n}"),
            j if j.starts_with("N:") => {
                let largeur: usize = j[2..]
                    .parse()
                    .ok()
                    .filter(|l| (1..=12).contains(l))
                    .ok_or_else(|| format_invalide(format, DefautFormat::Largeur))?;
                write!(sortie, "{n:0largeur$}")
            }
            autre => return Err(format_invalide(format, DefautFormat::Jeton(autre))),
        };
        reste = &reste[fin + 1..];
    }
    sortie.push_str(reste);
    Ok(sortie)
}

/// Aperçu d'un numéro, pour l'écran de paramétrage.
pub fn apercu(format: &str, n: i64, date_iso: &str) -> Resultat<String> {
    valider_format(format)?;
    formater(format, n, date_iso)
}

/// Crée ou modifie un compteur (le prochain numéro n'est pas changé).
#[cfg_attr(not(test), allow(dead_code))] // pour les compteurs ajoutés par les prochains modules
pub fn definir_sequence(conn: &Connection, cle: &str, format: &str, remise: RemiseAZero) -> Resultat<()> {
    valider_format(format)?;
    conn.execute(
        "INSERT INTO sequences (cle, format, remise_a_zero) VALUES (?1, ?2, ?3)
         ON CONFLICT (cle) DO UPDATE SET format = excluded.format, remise_a_zero = excluded.remise_a_zero",
        params![cle, format, remise.as_str()],
    )?;
    Ok(())
}

/// Compteurs des codes de tiers et d'articles (comptes auxiliaires) : jamais remis à zéro.
pub const SEQUENCES_DE_CODES: &[&str] = &["client", "fournisseur", "article"];

/// Compteur de numérotation, pour l'écran Préférences › Numérotation.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sequence {
    pub cle: String,
    pub format: String,
    pub remise_a_zero: String,
    pub prochain: i64,
    pub periode: Option<String>,
}

pub fn lister_sequences(conn: &Connection) -> Resultat<Vec<Sequence>> {
    let mut stmt = conn.prepare("SELECT cle, format, remise_a_zero, prochain, periode FROM sequences ORDER BY cle")?;
    let liste = stmt
        .query_map([], |r| {
            Ok(Sequence { cle: r.get(0)?, format: r.get(1)?, remise_a_zero: r.get(2)?, prochain: r.get(3)?, periode: r.get(4)? })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

/// Modifie un compteur. Le prochain numéro ne peut jamais diminuer : la numérotation
/// des factures doit rester continue, sans réutiliser un numéro.
pub fn modifier_sequence(conn: &Connection, cle: &str, format: &str, remise: &str, prochain: i64) -> Resultat<()> {
    valider_format(format)?;
    let remise = RemiseAZero::parse(remise)?;
    if SEQUENCES_DE_CODES.contains(&cle) && remise != RemiseAZero::Jamais {
        return Err(AppError::validation(
            "remiseAZero",
            tr!("Les codes clients, fournisseurs et articles ne sont jamais remis à zéro : chacun doit rester unique."),
        ));
    }
    let actuel: i64 = conn
        .query_row("SELECT prochain FROM sequences WHERE cle = ?1", [cle], |r| r.get(0))
        .optional()?
        .ok_or_else(|| AppError::validation("cle", tr!("Numérotation inconnue.")))?;
    if prochain < actuel {
        return Err(AppError::validation(
            "prochain",
            tr!("Le prochain numéro ne peut pas être inférieur à {numero} : la numérotation doit rester continue.", numero = actuel),
        ));
    }
    let (ancien_format, ancienne_remise): (String, String) =
        conn.query_row("SELECT format, remise_a_zero FROM sequences WHERE cle = ?1", [cle], |r| Ok((r.get(0)?, r.get(1)?)))?;
    conn.execute(
        "UPDATE sequences SET format = ?1, remise_a_zero = ?2, prochain = ?3 WHERE cle = ?4",
        params![format, remise.as_str(), prochain, cle],
    )?;
    // Numérotation des ventes et des règlements (conformité anti-fraude) : tout changement est scellé.
    if ["facture", "avoir", "reglement_client", "remboursement_client"].contains(&cle)
        && (ancien_format.as_str(), ancienne_remise.as_str(), actuel) != (format, remise.as_str(), prochain)
    {
        crate::conformite::sceller_reglage(
            conn,
            "numerotation",
            serde_json::json!({
                "sequence": cle, "format": format, "remiseAZero": remise.as_str(), "prochain": prochain,
                "ancienFormat": ancien_format, "ancienneRemise": ancienne_remise, "ancienProchain": actuel,
            }),
        )?;
    }
    Ok(())
}

/// Attribue le prochain numéro du compteur `cle` à un document daté `date_iso`.
/// À appeler dans la transaction qui enregistre le document.
pub fn prochain_numero(tx: &Transaction<'_>, cle: &str, date_iso: &str) -> Resultat<String> {
    let (format, remise, periode, prochain): (String, String, Option<String>, i64) = tx
        .query_row(
            "SELECT format, remise_a_zero, periode, prochain FROM sequences WHERE cle = ?1",
            [cle],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::base(tr!("Aucune numérotation n'est définie pour « {cle} ».", cle = cle)))?;

    let periode_document = RemiseAZero::parse(&remise)?.periode(date_iso)?;
    let n = match (&periode_document, &periode) {
        (Some(doc), Some(courante)) if doc < courante => {
            return Err(AppError::validation(
                "date",
                tr!(
                    "Ce document est daté de {periode_document}, avant la période en cours ({periode_courante}) : la numérotation doit rester chronologique.",
                    periode_document = doc,
                    periode_courante = courante
                ),
            ));
        }
        (doc, courante) if doc != courante => 1,
        _ => prochain,
    };

    let numero = formater(&format, n, date_iso)?;
    tx.execute(
        "UPDATE sequences SET prochain = ?1, periode = ?2 WHERE cle = ?3",
        params![n + 1, periode_document, cle],
    )?;
    Ok(numero)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::ouvrir_en_memoire;

    fn numero(conn: &mut Connection, cle: &str, date: &str) -> Resultat<String> {
        let tx = conn.transaction().unwrap();
        let n = prochain_numero(&tx, cle, date)?;
        tx.commit().unwrap();
        Ok(n)
    }

    #[test]
    fn formats() {
        assert_eq!(formater("FA-{AAAA}-{N:5}", 42, "2026-12-10").unwrap(), "FA-2026-00042");
        assert_eq!(formater("{AA}{MM}-{N}", 7, "2026-03-01").unwrap(), "2603-7");
        assert_eq!(formater("D{N:3}", 1234, "2026-01-01").unwrap(), "D1234");
        assert!(valider_format("FA-{AAAA}").is_err(), "sans compteur");
        assert!(valider_format("{N}-{N}").is_err(), "deux compteurs");
        assert!(valider_format("FA-{JJ}-{N}").is_err(), "jeton inconnu");
        assert!(valider_format("FA-{N:0}").is_err(), "largeur nulle");
        assert!(formater("FA-{N", 1, "2026-01-01").is_err(), "accolade non fermée");
        assert!(formater("{N}", 1, "10/12/2026").is_err(), "date non ISO");
    }

    #[test]
    fn compteur_qui_avance() {
        let mut conn = ouvrir_en_memoire();
        definir_sequence(&conn, "devis", "DE{N:4}", RemiseAZero::Jamais).unwrap();
        assert_eq!(numero(&mut conn, "devis", "2026-01-05").unwrap(), "DE0001");
        assert_eq!(numero(&mut conn, "devis", "2027-06-01").unwrap(), "DE0002");
        assert!(numero(&mut conn, "inconnu", "2026-01-05").is_err());
    }

    #[test]
    fn remise_a_zero_annuelle_et_chronologie() {
        let mut conn = ouvrir_en_memoire();
        definir_sequence(&conn, "facture", "FA-{AAAA}-{N:3}", RemiseAZero::Annuelle).unwrap();
        assert_eq!(numero(&mut conn, "facture", "2026-11-30").unwrap(), "FA-2026-001");
        assert_eq!(numero(&mut conn, "facture", "2026-12-31").unwrap(), "FA-2026-002");
        assert_eq!(numero(&mut conn, "facture", "2027-01-02").unwrap(), "FA-2027-001");
        // Revenir sur l'année précédente produirait un doublon : refusé.
        assert!(numero(&mut conn, "facture", "2026-12-31").is_err());
    }

    #[test]
    fn remise_a_zero_mensuelle() {
        let mut conn = ouvrir_en_memoire();
        definir_sequence(&conn, "bl", "BL{AA}{MM}-{N}", RemiseAZero::Mensuelle).unwrap();
        assert_eq!(numero(&mut conn, "bl", "2026-11-03").unwrap(), "BL2611-1");
        assert_eq!(numero(&mut conn, "bl", "2026-11-28").unwrap(), "BL2611-2");
        assert_eq!(numero(&mut conn, "bl", "2026-12-01").unwrap(), "BL2612-1");
    }

    #[test]
    fn pas_de_trou_apres_annulation() {
        let mut conn = ouvrir_en_memoire();
        definir_sequence(&conn, "facture", "F{N}", RemiseAZero::Jamais).unwrap();
        {
            let tx = conn.transaction().unwrap();
            assert_eq!(prochain_numero(&tx, "facture", "2026-01-01").unwrap(), "F1");
            // Enregistrement du document en échec : la transaction est annulée.
            tx.rollback().unwrap();
        }
        assert_eq!(numero(&mut conn, "facture", "2026-01-01").unwrap(), "F1");
    }

    #[test]
    fn compteurs_initiaux_et_modification() {
        let mut conn = ouvrir_en_memoire();
        let liste = lister_sequences(&conn).unwrap();
        assert!(liste.len() >= 13);
        assert!(liste.iter().any(|s| s.cle == "facture" && s.format == "F{AAAA}-{N:5}" && s.remise_a_zero == "annuelle"));

        modifier_sequence(&conn, "facture", "FA{AA}-{N:4}", "annuelle", 120).unwrap();
        assert_eq!(numero(&mut conn, "facture", "2026-03-01").unwrap(), "FA26-0001", "nouvelle période");
        assert!(modifier_sequence(&conn, "facture", "FA{AA}-{N:4}", "annuelle", 1).is_err(), "le compteur ne recule pas");
        assert!(modifier_sequence(&conn, "facture", "FA", "annuelle", 5).is_err(), "format sans compteur");
        assert!(modifier_sequence(&conn, "facture", "FA{N}", "hebdomadaire", 5).is_err());
        assert!(modifier_sequence(&conn, "inconnu", "X{N}", "jamais", 5).is_err());
    }

    #[test]
    fn modifier_le_format_garde_le_compteur() {
        let mut conn = ouvrir_en_memoire();
        definir_sequence(&conn, "devis", "D{N}", RemiseAZero::Jamais).unwrap();
        numero(&mut conn, "devis", "2026-01-01").unwrap();
        definir_sequence(&conn, "devis", "DEV-{N:3}", RemiseAZero::Jamais).unwrap();
        assert_eq!(numero(&mut conn, "devis", "2026-01-01").unwrap(), "DEV-002");
        assert_eq!(apercu("DEV-{AAAA}-{N:3}", 5, "2026-12-10").unwrap(), "DEV-2026-005");
    }
}
