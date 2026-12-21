//! Le « monde » Typst d'anvaya : bibliothèque standard, polices embarquées dans
//! l'application et fichiers virtuels (modèles, données du document, logo). Rien n'est lu sur le
//! disque et l'horloge n'est pas exposée : un même document donne toujours le même PDF.

use std::collections::HashMap;
use std::sync::OnceLock;

use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};

/// Polices embarquées (Inter, licence SIL OFL 1.1 : `polices/OFL.txt`).
const POLICES: [&[u8]; 4] = [
    include_bytes!("../../polices/Inter-Regular.ttf"),
    include_bytes!("../../polices/Inter-Italic.ttf"),
    include_bytes!("../../polices/Inter-SemiBold.ttf"),
    include_bytes!("../../polices/Inter-Bold.ttf"),
];

/// Modèles d'impression, compilés dans l'application.
pub const MODELES: [(&str, &str); 7] = [
    ("/modeles/commun.typ", include_str!("../../modeles/commun.typ")),
    ("/modeles/document.typ", include_str!("../../modeles/document.typ")),
    ("/modeles/lettre.typ", include_str!("../../modeles/lettre.typ")),
    ("/modeles/bordereau.typ", include_str!("../../modeles/bordereau.typ")),
    ("/modeles/lettres.typ", include_str!("../../modeles/lettres.typ")),
    ("/modeles/etat.typ", include_str!("../../modeles/etat.typ")),
    ("/modeles/attestation.typ", include_str!("../../modeles/attestation.typ")),
];

/// Bibliothèque et polices, préparées une seule fois.
struct Socle {
    bibliotheque: LazyHash<Library>,
    livre: LazyHash<FontBook>,
    polices: Vec<Font>,
}

fn socle() -> &'static Socle {
    static SOCLE: OnceLock<Socle> = OnceLock::new();
    SOCLE.get_or_init(|| {
        let polices: Vec<Font> = POLICES.iter().flat_map(|octets| Font::iter(Bytes::new(*octets))).collect();
        Socle {
            bibliotheque: LazyHash::new(Library::builder().build()),
            livre: LazyHash::new(FontBook::from_fonts(&polices)),
            polices,
        }
    })
}

/// Identifiant Typst d'un chemin virtuel du projet (`/main.typ`, `/donnees.json`…).
pub fn identifiant(chemin: &str) -> FileId {
    FileId::new(RootedPath::new(VirtualRoot::Project, VirtualPath::new(chemin).expect("chemin virtuel valide")))
}

/// Un rendu : le fichier principal et les fichiers virtuels qu'il peut lire.
pub struct Monde {
    principal: FileId,
    sources: HashMap<FileId, Source>,
    fichiers: HashMap<FileId, Bytes>,
}

impl Monde {
    /// `principal` : le source Typst à compiler ; `fichiers` : données lues par `json()`/`image()`.
    pub fn nouveau(principal: &str, fichiers: Vec<(&str, Vec<u8>)>) -> Self {
        let id = identifiant("/main.typ");
        let mut sources = HashMap::new();
        sources.insert(id, Source::new(id, principal.to_string()));
        for (chemin, texte) in MODELES {
            let fid = identifiant(chemin);
            sources.insert(fid, Source::new(fid, texte.to_string()));
        }
        let fichiers = fichiers.into_iter().map(|(chemin, octets)| (identifiant(chemin), Bytes::new(octets))).collect();
        Self { principal: id, sources, fichiers }
    }
}

impl World for Monde {
    fn library(&self) -> &LazyHash<Library> {
        &socle().bibliotheque
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &socle().livre
    }

    fn main(&self) -> FileId {
        self.principal
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        self.sources.get(&id).cloned().ok_or(FileError::NotSource)
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if let Some(octets) = self.fichiers.get(&id) {
            return Ok(octets.clone());
        }
        match self.sources.get(&id) {
            Some(source) => Ok(Bytes::from_string(source.text().to_string())),
            None => Err(FileError::AccessDenied),
        }
    }

    fn font(&self, index: usize) -> Option<Font> {
        socle().polices.get(index).cloned()
    }

    /// Pas d'horloge : les dates viennent toujours des données du document.
    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        None
    }
}

/// Polices embarquées (couverture des caractères : les données du PDF n'apportent que des
/// caractères dessinables).
pub fn polices() -> &'static [Font] {
    &socle().polices
}
