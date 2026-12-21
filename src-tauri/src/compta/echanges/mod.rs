//! Échanges avec le comptable (étape 10F) : exports (FEC, EBP Pivot, Sage Ximport, Quadratus,
//! Cegid CCMX) et imports d'écritures (FEC, CSV ou Excel), leur historique.

pub mod export;
pub mod import;

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Value};

use crate::commun::audit::{self, ActionAudit};
use crate::error::{AppError, Resultat};
use crate::tr;

/// Un échange de l'historique.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Echange {
    pub id: i64,
    pub sens: String,
    pub format: String,
    pub du: Option<String>,
    pub au: Option<String>,
    pub fichier: String,
    pub ecritures: i64,
    pub lignes: i64,
    pub details: Value,
    pub annule_le: Option<String>,
    pub cree_le: String,
    /// Import dont les écritures existent encore et ne sont pas validées : il s'annule.
    pub annulable: bool,
}

pub fn historique(conn: &Connection) -> Resultat<Vec<Echange>> {
    let liste = conn
        .prepare(
            "SELECT x.id, x.sens, x.format, x.du, x.au, x.fichier, x.ecritures, x.lignes, x.details, x.annule_le, x.cree_le,
                    x.sens = 'import' AND x.annule_le IS NULL
                    AND NOT EXISTS (SELECT 1 FROM ecritures e WHERE e.echange_id = x.id AND e.validee_le IS NOT NULL)
               FROM echanges_comptables x ORDER BY x.id DESC",
        )?
        .query_map([], |r| {
            let details: Option<String> = r.get(8)?;
            Ok(Echange {
                id: r.get(0)?,
                sens: r.get(1)?,
                format: r.get(2)?,
                du: r.get(3)?,
                au: r.get(4)?,
                fichier: r.get(5)?,
                ecritures: r.get(6)?,
                lignes: r.get(7)?,
                details: details.and_then(|d| serde_json::from_str(&d).ok()).unwrap_or(Value::Null),
                annule_le: r.get(9)?,
                cree_le: r.get(10)?,
                annulable: r.get(11)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(liste)
}

/// Annule un import : ses écritures (aucune validée) sont supprimées ; le nombre supprimé.
pub fn annuler_import(conn: &mut Connection, id: i64) -> Resultat<usize> {
    let x: Option<(String, Option<String>)> =
        conn.query_row("SELECT sens, annule_le FROM echanges_comptables WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    match x {
        Some((sens, None)) if sens == "import" => {}
        Some((_, Some(_))) => return Err(AppError::validation("id", tr!("Cet import est déjà annulé."))),
        _ => return Err(AppError::validation("id", tr!("Import introuvable."))),
    }
    let validees: i64 = conn.query_row("SELECT count(*) FROM ecritures WHERE echange_id = ?1 AND validee_le IS NOT NULL", [id], |r| r.get(0))?;
    if validees > 0 {
        let message = if validees == 1 {
            tr!("{nombre} écriture de cet import est validée : il ne s'annule plus.", nombre = validees)
        } else {
            tr!("{nombre} écritures de cet import sont validées : il ne s'annule plus.", nombre = validees)
        };
        return Err(AppError::validation("id", message));
    }
    let tx = conn.transaction()?;
    let n = tx.execute("DELETE FROM ecritures WHERE echange_id = ?1", [id])?;
    tx.execute("UPDATE echanges_comptables SET annule_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1", [id])?;
    audit::tracer(&tx, "echange_comptable", id, ActionAudit::Suppression, Some(&json!({ "ecritures": n })))?;
    tx.commit()?;
    Ok(n)
}

/// Ajoute un échange à l'historique (et au journal d'audit) ; son identifiant.
#[allow(clippy::too_many_arguments)]
pub(crate) fn tracer(
    conn: &Connection,
    sens: &str,
    format: &str,
    du: Option<&str>,
    au: Option<&str>,
    fichier: &str,
    empreinte: Option<&str>,
    ecritures: i64,
    lignes: i64,
    details: &Value,
) -> Resultat<i64> {
    conn.execute(
        "INSERT INTO echanges_comptables (sens, format, du, au, fichier, empreinte, ecritures, lignes, details)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![sens, format, du, au, fichier, empreinte, ecritures, lignes, details.to_string()],
    )?;
    let id = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO journal_audit (entite, entite_id, action, details, operateur) VALUES ('echange_comptable', ?1, 'creation', ?2, ?3)",
        params![id, json!({ "sens": sens, "format": format, "fichier": fichier, "ecritures": ecritures }).to_string(), crate::conformite::operateur::actuel().nom],
    )?;
    Ok(id)
}

// ---------------------------------------------------------------------------
// Encodages des fichiers
// ---------------------------------------------------------------------------

/// Équivalent sans accent d'une lettre accentuée (exports en ASCII).
fn sans_accent(c: char) -> Option<&'static str> {
    Some(match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => "a",
        'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' => "A",
        'ç' => "c",
        'Ç' => "C",
        'è' | 'é' | 'ê' | 'ë' => "e",
        'È' | 'É' | 'Ê' | 'Ë' => "E",
        'ì' | 'í' | 'î' | 'ï' => "i",
        'Ì' | 'Í' | 'Î' | 'Ï' => "I",
        'ñ' => "n",
        'Ñ' => "N",
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' => "o",
        'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' => "O",
        'ù' | 'ú' | 'û' | 'ü' => "u",
        'Ù' | 'Ú' | 'Û' | 'Ü' => "U",
        'ý' | 'ÿ' => "y",
        'Ý' | 'Ÿ' => "Y",
        'œ' => "oe",
        'Œ' => "OE",
        'æ' => "ae",
        'Æ' => "AE",
        '€' => "EUR",
        _ => return None,
    })
}

/// Ponctuation typographique et espaces insécables ramenées à l'ASCII. Tabulations et retours à la
/// ligne séparent zones et enregistrements : les zones en sont débarrassées avant l'encodage.
fn typographie(c: char) -> Option<&'static str> {
    Some(match c {
        '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{2032}' => "'",
        '\u{201C}' | '\u{201D}' | '\u{201E}' | '«' | '»' => "\"",
        '\u{2013}' | '\u{2014}' | '\u{2212}' => "-",
        '\u{2026}' => "...",
        '\u{a0}' | '\u{202f}' | '\u{2009}' => " ",
        _ => return None,
    })
}

/// Zone en ASCII imprimable (EBP Pivot, Sage Ximport) : sans accents, sans tabulation ni retour.
pub fn ascii(texte: &str) -> String {
    let mut s = String::with_capacity(texte.len());
    for c in texte.chars() {
        if (' '..='~').contains(&c) {
            s.push(c);
        } else if let Some(r) = sans_accent(c).or_else(|| typographie(c)) {
            s.push_str(r);
        } else {
            s.push(' ');
        }
    }
    s
}

/// Texte en ISO-8859-15 (FEC) : les lettres accentuées du français restent.
pub fn iso8859_15(texte: &str) -> Vec<u8> {
    let mut o = Vec::with_capacity(texte.len());
    for c in texte.chars() {
        if let Some(r) = typographie(c) {
            o.extend_from_slice(r.as_bytes());
            continue;
        }
        let b = match c {
            '€' => Some(0xA4),
            'Š' => Some(0xA6),
            'š' => Some(0xA8),
            'Ž' => Some(0xB4),
            'ž' => Some(0xB8),
            'Œ' => Some(0xBC),
            'œ' => Some(0xBD),
            'Ÿ' => Some(0xBE),
            // Les caractères de Latin-1 que l'ISO-8859-15 a remplacés.
            '¤' | '¦' | '¨' | '´' | '¸' | '¼' | '½' | '¾' => None,
            '\t' | '\r' | '\n' => Some(c as u8),
            c if (c as u32) < 0x20 => Some(b' '),
            c if (c as u32) <= 0xFF => Some(c as u32 as u8),
            _ => None,
        };
        match b {
            Some(b) => o.push(b),
            None => o.extend_from_slice(sans_accent(c).unwrap_or("?").as_bytes()),
        }
    }
    o
}

/// Texte en Windows-1252 (Quadratus, Cegid).
pub fn windows_1252(texte: &str) -> Vec<u8> {
    let mut o = Vec::with_capacity(texte.len());
    let mut tampon = [0u8; 4];
    for c in texte.chars() {
        let (octets, _, erreur) = encoding_rs::WINDOWS_1252.encode(c.encode_utf8(&mut tampon));
        if erreur {
            o.extend_from_slice(sans_accent(c).or_else(|| typographie(c)).unwrap_or("?").as_bytes());
        } else {
            o.extend_from_slice(&octets);
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodages() {
        assert_eq!(ascii("Pénalité « été »\tœuvre…"), "Penalite \" ete \" oeuvre...");
        assert_eq!(iso8859_15("a\tb\r\n"), b"a\tb\r\n".to_vec(), "séparateurs gardés");
        assert_eq!(iso8859_15("é€œ’"), vec![0xE9, 0xA4, 0xBD, b'\'']);
        assert_eq!(iso8859_15("ж"), b"?".to_vec());
        assert_eq!(windows_1252("é€’"), vec![0xE9, 0x80, 0x92]);
    }
}
