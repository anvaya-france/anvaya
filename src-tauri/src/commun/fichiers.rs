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

/// Nom de fichier sans caractère interdit sous Windows.
pub fn nom_sur(nom: &str) -> String {
    let propre: String = nom.chars().map(|c| if r#"<>:"/\|?*"#.contains(c) || c.is_control() { '_' } else { c }).collect();
    let propre = propre.trim().trim_end_matches('.').to_string();
    if propre.is_empty() {
        "fichier".into()
    } else {
        propre
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
