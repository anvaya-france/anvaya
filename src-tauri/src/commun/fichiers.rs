//! Reconnaissance des fichiers à leur contenu, pas à leur extension (logo de la société,
//! médias des articles).

/// Image PNG, JPEG ou WebP reconnue à sa signature.
pub fn type_image(octets: &[u8]) -> Option<&'static str> {
    if octets.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("image/png")
    } else if octets.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if octets.len() > 12 && &octets[0..4] == b"RIFF" && &octets[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// Type de média (colonne `medias.type`) et type MIME d'un fichier : images et PDF reconnus
/// à leur contenu, le reste à l'extension du nom.
pub fn type_media(octets: &[u8], nom: &str) -> (&'static str, &'static str) {
    if let Some(mime) = type_image(octets) {
        return ("image", mime);
    }
    if octets.starts_with(b"GIF87a") || octets.starts_with(b"GIF89a") {
        return ("image", "image/gif");
    }
    if octets.starts_with(b"%PDF-") {
        return ("document", "application/pdf");
    }
    let extension = nom.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
    match extension.as_str() {
        "mp4" => ("video", "video/mp4"),
        "webm" => ("video", "video/webm"),
        "mov" => ("video", "video/quicktime"),
        "mp3" => ("audio", "audio/mpeg"),
        "wav" => ("audio", "audio/wav"),
        "ogg" => ("audio", "audio/ogg"),
        "dwg" => ("cao", "image/vnd.dwg"),
        "dxf" => ("cao", "image/vnd.dxf"),
        "stl" => ("modele_3d", "model/stl"),
        "obj" => ("modele_3d", "model/obj"),
        "step" | "stp" => ("modele_3d", "model/step"),
        "ifc" => ("modele_3d", "application/x-step"),
        "skp" => ("modele_3d", "application/vnd.sketchup.skp"),
        "zip" => ("archive", "application/zip"),
        "7z" => ("archive", "application/x-7z-compressed"),
        "rar" => ("archive", "application/vnd.rar"),
        "doc" => ("document", "application/msword"),
        "docx" => ("document", "application/vnd.openxmlformats-officedocument.wordprocessingml.document"),
        "odt" => ("document", "application/vnd.oasis.opendocument.text"),
        "xls" => ("document", "application/vnd.ms-excel"),
        "xlsx" => ("document", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"),
        "ods" => ("document", "application/vnd.oasis.opendocument.spreadsheet"),
        "txt" => ("document", "text/plain"),
        "csv" => ("document", "text/csv"),
        "rtf" => ("document", "application/rtf"),
        // Une image SVG peut contenir du script : jamais affichée dans l'application.
        "svg" => ("autre", "application/octet-stream"),
        _ => ("autre", "application/octet-stream"),
    }
}

/// Caractère de mise en forme invisible (sens d'écriture, largeur nulle…) : il permet de
/// déguiser un nom (« plan[U+202E]fdp.exe » s'affiche « planexe.pdf ») ; jamais gardé.
fn invisible(c: char) -> bool {
    matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}' | '\u{061C}' | '\u{180E}')
}

/// Longueur maximale d'un nom de fichier gardé (le préfixe d'une copie temporaire compris, le
/// chemin reste loin des 260 caractères de Windows).
const NOM_MAX: usize = 120;

/// Nom de fichier sans caractère interdit sous Windows ni caractère invisible, de longueur
/// bornée (l'extension est gardée).
pub fn nom_sur(nom: &str) -> String {
    let propre: String = nom
        .chars()
        .filter(|c| !invisible(*c))
        .map(|c| if r#"<>:"/\|?*"#.contains(c) || c.is_control() { '_' } else { c })
        .collect();
    let mut propre = propre.trim().trim_end_matches('.').to_string();
    if propre.chars().count() > NOM_MAX {
        let (base, extension) = match propre.rsplit_once('.') {
            Some((b, e)) if e.chars().count() <= 10 => (b.to_string(), format!(".{e}")),
            _ => (propre.clone(), String::new()),
        };
        let garde = NOM_MAX - extension.chars().count();
        propre = format!("{}{extension}", base.chars().take(garde).collect::<String>().trim_end());
    }
    if propre.is_empty() {
        "fichier".into()
    } else {
        propre
    }
}

/// Extensions qu'anvaya ouvre avec l'application de Windows : documents, images, plans et
/// médias, sans macros ni code. Un autre fichier (programme, script, archive, document à
/// macros…) se garde et s'enregistre, mais ne s'ouvre pas depuis anvaya : un fichier reçu d'un
/// client ne peut pas lancer un programme (audit de l'assistant).
pub const OUVRABLES: &[&str] = &[
    "pdf", "png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff", "txt", "csv", "rtf", "docx", "xlsx", "pptx", "odt", "ods", "odp", "dwg", "dxf", "stl",
    "obj", "step", "stp", "ifc", "skp", "mp4", "webm", "mov", "mp3", "wav", "ogg",
];

/// Extension d'un nom, en minuscules (vide sans extension).
pub fn extension(nom: &str) -> String {
    nom.rsplit_once('.').map(|(_, e)| e.trim().to_lowercase()).unwrap_or_default()
}

/// Le fichier de ce nom s'ouvre depuis anvaya (voir `OUVRABLES`).
pub fn ouvrable(nom: &str) -> bool {
    OUVRABLES.contains(&extension(&nom_sur(nom)).as_str())
}

/// Message quand un fichier ne s'ouvre pas depuis anvaya.
pub fn refus_ouverture(nom: &str) -> String {
    let e = extension(nom);
    if e.is_empty() {
        crate::tr!("Un fichier sans extension ne s'ouvre pas depuis anvaya (il pourrait lancer un programme) : utilisez « Enregistrer sous… » et ouvrez-le en connaissance de cause.")
    } else {
        crate::tr!(
            "Un fichier .{extension} ne s'ouvre pas depuis anvaya (il pourrait lancer un programme) : utilisez « Enregistrer sous… » et ouvrez-le en connaissance de cause.",
            extension = e
        )
    }
}

/// Copie temporaire d'un fichier gardé, pour l'ouvrir : marquée « venant d'Internet » sous
/// Windows (Word et Excel l'ouvrent en mode protégé), les copies de plus d'un jour sont
/// d'abord retirées du dossier.
pub fn copie_temporaire(sous_dossier: &str, nom: &str, octets: &[u8]) -> std::io::Result<std::path::PathBuf> {
    let dossier = std::env::temp_dir().join("anvaya").join(sous_dossier);
    std::fs::create_dir_all(&dossier)?;
    if let Ok(entrees) = std::fs::read_dir(&dossier) {
        let limite = std::time::SystemTime::now() - std::time::Duration::from_secs(24 * 3600);
        for e in entrees.flatten() {
            if e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t < limite) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    let chemin = dossier.join(nom);
    std::fs::write(&chemin, octets)?;
    #[cfg(windows)]
    {
        let mut ads = chemin.clone().into_os_string();
        ads.push(":Zone.Identifier");
        let _ = std::fs::write(std::path::PathBuf::from(ads), "[ZoneTransfer]\r\nZoneId=3\r\n");
    }
    Ok(chemin)
}

/// Le chemin d'enregistrement garde l'extension du fichier gardé : un fichier ne s'enregistre
/// pas sous un autre type (un .pdf en .bat…).
pub fn meme_extension(nom: &str, chemin: &str) -> Result<(), String> {
    let attendue = extension(nom);
    let choisie = extension(std::path::Path::new(chemin).file_name().and_then(|n| n.to_str()).unwrap_or_default());
    if attendue == choisie {
        Ok(())
    } else if attendue.is_empty() {
        Err(crate::tr!("Ce fichier n'a pas d'extension : enregistrez-le sans extension."))
    } else {
        Err(crate::tr!("Gardez l'extension .{extension} du fichier.", extension = attendue))
    }
}

/// Largeur et hauteur d'une image PNG, GIF, JPEG ou WebP lues dans son en-tête (sans la
/// décoder) ; `None` si l'en-tête ne les donne pas.
pub fn dimensions_image(o: &[u8]) -> Option<(u32, u32)> {
    let be16 = |i: usize| o.get(i..i + 2).map(|b| u16::from_be_bytes([b[0], b[1]]) as u32);
    let le16 = |i: usize| o.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as u32);
    let le24 = |i: usize| o.get(i..i + 3).map(|b| b[0] as u32 | (b[1] as u32) << 8 | (b[2] as u32) << 16);
    if o.starts_with(&[0x89, b'P', b'N', b'G']) {
        let be32 = |i: usize| o.get(i..i + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
        return Some((be32(16)?, be32(20)?));
    }
    if o.starts_with(b"GIF8") {
        return Some((le16(6)?, le16(8)?));
    }
    if o.starts_with(&[0xFF, 0xD8]) {
        let mut i = 2;
        while i + 4 <= o.len() {
            // Octets de remplissage entre deux segments : on se recale sur le marqueur suivant
            // (audit : un tel JPEG échappait au contrôle de taille).
            if o[i] != 0xFF {
                i += 1;
                continue;
            }
            let m = o[i + 1];
            if m == 0xFF {
                i += 1;
                continue;
            }
            if (0xD0..=0xD9).contains(&m) || m == 0x01 {
                i += 2;
                continue;
            }
            if (0xC0..=0xCF).contains(&m) && ![0xC4, 0xC8, 0xCC].contains(&m) {
                return Some((be16(i + 7)?, be16(i + 5)?));
            }
            i += 2 + be16(i + 2)? as usize;
        }
        return None;
    }
    if o.len() > 30 && &o[0..4] == b"RIFF" && &o[8..12] == b"WEBP" {
        return match &o[12..16] {
            b"VP8 " => Some((le16(26)? & 0x3FFF, le16(28)? & 0x3FFF)),
            b"VP8L" => {
                let b = o.get(21..25)?;
                let l = 1 + ((((b[1] & 0x3F) as u32) << 8) | b[0] as u32);
                let h = 1 + ((((b[3] & 0x0F) as u32) << 10) | ((b[2] as u32) << 2) | ((b[1] & 0xC0) as u32 >> 6));
                Some((l, h))
            }
            b"VP8X" => Some((1 + le24(24)?, 1 + le24(27)?)),
            _ => None,
        };
    }
    None
}

/// Plus grand côté et nombre de pixels acceptés pour une image : au-delà, l'impression et
/// l'écran la décompresseraient en des centaines de Mo (une image de 10 Mo peut annoncer
/// 100 000 × 100 000 pixels).
pub const IMAGE_COTE_MAX: u32 = 16_384;
pub const IMAGE_PIXELS_MAX: u64 = 64_000_000;

/// Refus d'une image trop grande, en clair.
pub fn controler_image(octets: &[u8]) -> Result<(), String> {
    let Some((l, h)) = dimensions_image(octets) else { return Ok(()) };
    if l == 0 || h == 0 {
        return Err(crate::tr!("Image illisible (dimensions nulles)."));
    }
    if l > IMAGE_COTE_MAX || h > IMAGE_COTE_MAX || l as u64 * h as u64 > IMAGE_PIXELS_MAX {
        return Err(crate::tr!(
            "Image trop grande ({largeur} × {hauteur} pixels) : réduisez-la à moins de {cote_max} pixels de côté et 64 millions de pixels.",
            largeur = l,
            hauteur = h,
            cote_max = IMAGE_COTE_MAX
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dimensions_et_bombes() {
        let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13, b'I', b'H', b'D', b'R'];
        png.extend(100_000u32.to_be_bytes());
        png.extend(100_000u32.to_be_bytes());
        assert_eq!(dimensions_image(&png), Some((100_000, 100_000)));
        assert!(controler_image(&png).unwrap_err().contains("100000 × 100000"));
        let gif = [b'G', b'I', b'F', b'8', b'9', b'a', 0x20, 0x03, 0x58, 0x02];
        assert_eq!(dimensions_image(&gif), Some((800, 600)));
        assert!(controler_image(&gif).is_ok());
        // JPEG : APP0 de 16 octets, puis SOF0 (hauteur 480, largeur 640).
        let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
        jpeg.extend([0u8; 14]);
        jpeg.extend([0xFF, 0xC0, 0x00, 0x11, 0x08, 0x01, 0xE0, 0x02, 0x80]);
        assert_eq!(dimensions_image(&jpeg), Some((640, 480)));
        assert_eq!(dimensions_image(b"abc"), None);
    }

    #[test]
    fn liste_blanche_et_noms() {
        assert!(ouvrable("Plan.PDF") && ouvrable("photo.jpeg") && ouvrable("devis.xlsx"));
        assert!(!ouvrable("facture.pdf.exe") && !ouvrable("outil.bat") && !ouvrable("macro.docm") && !ouvrable("lien.lnk") && !ouvrable("sans_extension"));
        assert!(refus_ouverture("x.exe").contains(".exe") && refus_ouverture("x.exe").contains("Enregistrer sous"));
        // Le caractère de renversement (U+202E) ferait lire « plan.exe.pdf » à l'écran.
        assert_eq!(nom_sur("plan\u{202E}fdp.exe"), "planfdp.exe");
        assert!(!ouvrable(&nom_sur("plan\u{202E}fdp.exe")));
        let long = format!("{}.pdf", "a".repeat(500));
        assert_eq!(nom_sur(&long).chars().count(), NOM_MAX);
        assert!(nom_sur(&long).ends_with(".pdf"));
        assert!(meme_extension("plan.pdf", "C:/x/plan copie.PDF").is_ok());
        assert!(meme_extension("plan.pdf", "C:/x/plan.exe").is_err());
        assert!(meme_extension("lisez-moi", "C:/x/lisez-moi.bat").is_err());
    }

    #[test]
    fn reconnaissance() {
        assert_eq!(type_media(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0], "x.jpg"), ("image", "image/png"));
        assert_eq!(type_media(b"GIF89a....", "x"), ("image", "image/gif"));
        assert_eq!(type_media(b"%PDF-1.7", "notice.txt"), ("document", "application/pdf"));
        assert_eq!(type_media(b"abc", "plan.DWG"), ("cao", "image/vnd.dwg"));
        assert_eq!(type_media(b"<svg>", "logo.svg"), ("autre", "application/octet-stream"));
        assert_eq!(nom_sur("a/b:c?.pdf"), "a_b_c_.pdf");
    }
}
