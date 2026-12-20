//! Langues d'anvaya : le français est la langue source, traduit en anglais (en-GB) et en espagnol
//! (es-ES). Règles et guide de style : docs/i18n.md.
//!
//! - La langue de l'interface vaut pour toutes les sociétés (registre `societes.json`) : messages
//!   d'erreur, exports, Clippy. Elle est lue au démarrage et changée par `definir_langue_interface`.
//! - Un document (devis, facture, relance…) a sa propre langue, celle du client : `tr!(langue; …)`.
//! - Les catalogues `src-tauri/i18n/<langue>.json` ont pour clé le texte français (avec son sens,
//!   s'il en a un) ; une traduction absente retombe sur le français : on ne plante jamais.

pub mod commands;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

/// Sépare le sens du texte dans une clé de catalogue (comme `msgctxt` de gettext).
pub const SEPARATEUR_SENS: char = '\u{4}';

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Langue {
    #[default]
    #[serde(rename = "fr")]
    Fr,
    #[serde(rename = "en-GB")]
    EnGb,
    #[serde(rename = "es-ES")]
    EsEs,
    /// Pseudo-langue de test (`qps`, développement seulement) : chaque texte traduit est encadré
    /// de `⟦…⟧` et allongé, pour voir à l'écran ce qui n'est pas balisé et ce qui déborde.
    #[serde(rename = "qps")]
    Pseudo,
}

impl Langue {
    pub fn code(self) -> &'static str {
        match self {
            Langue::Fr => "fr",
            Langue::EnGb => "en-GB",
            Langue::EsEs => "es-ES",
            Langue::Pseudo => "qps",
        }
    }

    /// Une langue depuis son code : `fr`, `en-GB`, `es-ES` ; les variantes courantes (`fr-FR`,
    /// `en`, `en-US`, `es`, `es-MX`…) donnent la langue la plus proche. `qps` en développement.
    pub fn depuis_code(code: &str) -> Option<Langue> {
        let code = code.trim().to_ascii_lowercase().replace('_', "-");
        let principale = code.split('-').next().unwrap_or_default();
        match principale {
            "fr" => Some(Langue::Fr),
            "en" => Some(Langue::EnGb),
            "es" => Some(Langue::EsEs),
            "qps" if cfg!(debug_assertions) => Some(Langue::Pseudo),
            _ => None,
        }
    }

    /// Langue d'un document (devis, facture, relance…), d'un client ou d'un fournisseur : la
    /// pseudo-langue est réservée à l'interface de développement. `champ` est le nom du champ du
    /// formulaire qui porte l'erreur.
    pub fn verifier_pour_documents(self, champ: &str) -> crate::error::Resultat<()> {
        if self == Langue::Pseudo {
            return Err(crate::error::AppError::validation(champ, crate::tr!("Cette langue n'est pas proposée pour les documents.")));
        }
        Ok(())
    }

    fn index(self) -> u8 {
        match self {
            Langue::Fr => 0,
            Langue::EnGb => 1,
            Langue::EsEs => 2,
            Langue::Pseudo => 3,
        }
    }

    fn depuis_index(i: u8) -> Langue {
        match i {
            1 => Langue::EnGb,
            2 => Langue::EsEs,
            3 => Langue::Pseudo,
            _ => Langue::Fr,
        }
    }
}

/// En base, une langue s'écrit avec son code (`fr`, `en-GB`, `es-ES`) : colonnes `langue` des
/// clients, fournisseurs, documents et relances (migration 0043).
impl rusqlite::types::ToSql for Langue {
    fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
        Ok(rusqlite::types::ToSqlOutput::from(self.code()))
    }
}

impl rusqlite::types::FromSql for Langue {
    fn column_result(v: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
        match v.as_str()? {
            "fr" => Ok(Langue::Fr),
            "en-GB" => Ok(Langue::EnGb),
            "es-ES" => Ok(Langue::EsEs),
            _ => Err(rusqlite::types::FromSqlError::InvalidType),
        }
    }
}

// ---------------------------------------------------------------------------
// Langue du système (premier lancement)
// ---------------------------------------------------------------------------

/// Langue d'affichage du système, si c'est le français, l'anglais ou l'espagnol : sous Windows,
/// la langue d'interface de l'utilisateur (pas le format régional : un anglophone installé en
/// France a souvent un Windows en anglais avec des formats français). Sert de langue de
/// l'interface au tout premier lancement (`societes::langue_de_demarrage`).
pub fn langue_systeme() -> Option<Langue> {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            // Sans argument ni pointeur : sûre à appeler.
            safe fn GetUserDefaultUILanguage() -> u16;
        }
        depuis_langid(GetUserDefaultUILanguage())
    }
    #[cfg(not(windows))]
    {
        ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .filter_map(|v| std::env::var(v).ok())
            .find(|v| !v.trim().is_empty())
            .and_then(|v| Langue::depuis_code(&v))
            .filter(|l| *l != Langue::Pseudo)
    }
}

/// Une langue depuis un identifiant de langue Windows (`LANGID`) : sa langue principale (10 bits
/// de poids faible), quelle que soit la variante régionale.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn depuis_langid(langid: u16) -> Option<Langue> {
    match langid & 0x3ff {
        0x0c => Some(Langue::Fr),
        0x09 => Some(Langue::EnGb),
        0x0a => Some(Langue::EsEs),
        _ => None,
    }
}

static LANGUE_INTERFACE: AtomicU8 = AtomicU8::new(0);

/// Langue de l'interface (français tant qu'elle n'est pas lue dans le registre).
pub fn langue_interface() -> Langue {
    Langue::depuis_index(LANGUE_INTERFACE.load(Ordering::Relaxed))
}

pub fn definir_langue_interface(langue: Langue) {
    LANGUE_INTERFACE.store(langue.index(), Ordering::Relaxed);
}

// ---------------------------------------------------------------------------
// Catalogues
// ---------------------------------------------------------------------------

const CATALOGUE_EN_GB: &str = include_str!("../../i18n/en-GB.json");
const CATALOGUE_ES_ES: &str = include_str!("../../i18n/es-ES.json");

type Catalogue = HashMap<String, String>;

/// Un catalogue : objet JSON `{ "texte français": "traduction" }` ; les traductions vides comptent
/// comme absentes. Un catalogue illisible est une erreur de développement (testé par `cargo test`) ;
/// à l'exécution, il est ignoré et l'interface reste en français.
fn lire_catalogue(json: &str) -> Catalogue {
    match serde_json::from_str::<Catalogue>(json) {
        Ok(mut c) => {
            c.retain(|_, v| !v.trim().is_empty());
            c
        }
        Err(e) => {
            eprintln!("Catalogue de traduction illisible : {e}");
            Catalogue::new()
        }
    }
}

fn catalogue(langue: Langue) -> Option<&'static Catalogue> {
    static EN_GB: OnceLock<Catalogue> = OnceLock::new();
    static ES_ES: OnceLock<Catalogue> = OnceLock::new();
    match langue {
        Langue::EnGb => Some(EN_GB.get_or_init(|| lire_catalogue(CATALOGUE_EN_GB))),
        Langue::EsEs => Some(ES_ES.get_or_init(|| lire_catalogue(CATALOGUE_ES_ES))),
        Langue::Fr | Langue::Pseudo => None,
    }
}

/// Clé de catalogue d'un texte : le texte, précédé de son sens s'il en a un.
pub fn cle(sens: Option<&str>, source: &str) -> String {
    match sens {
        Some(sens) => format!("{sens}{SEPARATEUR_SENS}{source}"),
        None => source.to_string(),
    }
}

/// Le texte `source` (français) dans `langue`, sans remplacer ses `{noms}`.
pub fn traduire(langue: Langue, sens: Option<&str>, source: &'static str) -> String {
    match langue {
        Langue::Fr => source.to_string(),
        Langue::Pseudo => pseudo(source),
        _ => catalogue(langue)
            .and_then(|c| c.get(&cle(sens, source)))
            .map(String::clone)
            .unwrap_or_else(|| source.to_string()),
    }
}

/// Un texte français connu seulement à l'exécution, sans sens : le message d'un déclencheur SQL
/// (`RAISE(ABORT, '…')` des migrations, que `scripts/i18n.mjs extraire` relève aussi).
pub fn traduire_texte(langue: Langue, source: &str) -> String {
    match langue {
        Langue::Fr => source.to_string(),
        Langue::Pseudo => pseudo(source),
        _ => catalogue(langue).and_then(|c| c.get(source)).cloned().unwrap_or_else(|| source.to_string()),
    }
}

/// Remplace chaque `{nom}` du modèle par la valeur nommée ; une accolade sans valeur reste telle
/// quelle (`{AAAA}` d'un format de numérotation cité dans un message).
pub fn formater(modele: &str, valeurs: &[(&str, &dyn Display)]) -> String {
    if valeurs.is_empty() {
        return modele.to_string();
    }
    let mut sortie = String::with_capacity(modele.len() + 16);
    let mut reste = modele;
    while let Some(debut) = reste.find('{') {
        sortie.push_str(&reste[..debut]);
        let apres = &reste[debut + 1..];
        let remplace = apres.find('}').and_then(|fin| {
            let nom = &apres[..fin];
            valeurs.iter().find(|(n, _)| *n == nom).map(|(_, v)| (fin, v.to_string()))
        });
        match remplace {
            Some((fin, valeur)) => {
                sortie.push_str(&valeur);
                reste = &apres[fin + 1..];
            }
            None => {
                sortie.push('{');
                reste = apres;
            }
        }
    }
    sortie.push_str(reste);
    sortie
}

/// Texte de la pseudo-langue : encadré de `⟦…⟧` et allongé d'un tiers (les `{noms}` restent intacts).
pub fn pseudo(source: &str) -> String {
    let allonge = source.chars().filter(|c| c.is_alphanumeric()).count().div_ceil(3);
    format!("⟦{source}{}⟧", "·".repeat(allonge))
}

/// Traduit un texte français (littéral : l'outil `scripts/i18n.mjs` les extrait du code).
///
/// ```ignore
/// tr!("Le nom est obligatoire.")                            // langue de l'interface
/// tr!("Ligne {numero} : article archivé.", numero = i + 1)  // valeurs nommées
/// tr!(langue; "Facture d'acompte")                          // langue d'un document
/// tr!(sens = "remise bancaire"; "Remise")                   // sens d'un mot ambigu
/// tr!(langue, sens = "remise bancaire"; "Remise")
/// ```
#[macro_export]
macro_rules! tr {
    (sens = $sens:literal; $texte:literal $(, $nom:ident = $valeur:expr)* $(,)?) => {
        $crate::tr!($crate::i18n::langue_interface(), sens = $sens; $texte $(, $nom = $valeur)*)
    };
    ($langue:expr, sens = $sens:literal; $texte:literal $(, $nom:ident = $valeur:expr)* $(,)?) => {
        $crate::i18n::formater(
            &$crate::i18n::traduire($langue, Some($sens), $texte),
            &[$((stringify!($nom), &$valeur as &dyn ::std::fmt::Display)),*],
        )
    };
    ($langue:expr; $texte:literal $(, $nom:ident = $valeur:expr)* $(,)?) => {
        $crate::i18n::formater(
            &$crate::i18n::traduire($langue, None, $texte),
            &[$((stringify!($nom), &$valeur as &dyn ::std::fmt::Display)),*],
        )
    };
    ($texte:literal $(, $nom:ident = $valeur:expr)* $(,)?) => {
        $crate::tr!($crate::i18n::langue_interface(); $texte $(, $nom = $valeur)*)
    };
}
