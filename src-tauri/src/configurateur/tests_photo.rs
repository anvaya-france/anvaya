//! Photo d'un produit configuré : la photo principale de son article, quand son modèle n'a pas
//! de dessin (une porte, un vélo photographiés par le fabricant).

use rusqlite::Connection;

use super::exemple::{self, Exemple};
use super::{evaluer, DemandeConfiguration};
use crate::catalogue::medias;
use crate::db::ouvrir_en_memoire;

/// Petite image PNG (1 × 1), valide (somme de contrôle de ses données comprise).
pub(crate) const PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08,
    0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xCF, 0xC0, 0xF0, 0x1F, 0x00,
    0x05, 0x00, 0x01, 0xFF, 0x89, 0x99, 0x3D, 0x1D, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

/// Donne une photo principale à l'article ; renvoie le média.
pub(crate) fn photographier(conn: &mut Connection, article_id: i64) -> i64 {
    let tx = conn.transaction().unwrap();
    let f = medias::depuis_octets("photo.png", PNG.to_vec()).unwrap();
    let media = medias::stocker(&tx, &f).unwrap();
    tx.execute("INSERT INTO articles_medias (article_id, media_id, role) VALUES (?1, ?2, 'principal')", [article_id, media]).unwrap();
    tx.commit().unwrap();
    media
}

#[test]
fn photo_de_l_article_sans_dessin() {
    let mut conn = ouvrir_en_memoire();
    crate::catalogue::exemple::installer(&mut conn).unwrap();
    let velo = exemple::installer_exemple(&mut conn, Exemple::Velo).unwrap().article_id;
    let e = evaluer(&conn, &DemandeConfiguration { article_id: velo, ..Default::default() }).unwrap();
    assert_eq!((e.photo, e.configuration["photo"].clone()), (None, serde_json::Value::Null), "sans photo : rien");
    let media = photographier(&mut conn, velo);
    let e = evaluer(&conn, &DemandeConfiguration { article_id: velo, ..Default::default() }).unwrap();
    assert_eq!(e.photo, Some(media));
    assert_eq!(e.configuration["photo"].as_i64(), Some(media), "la copie de la ligne la garde");
}

#[test]
fn le_dessin_de_menuiserie_l_emporte() {
    let mut conn = ouvrir_en_memoire();
    crate::catalogue::exemple::installer(&mut conn).unwrap();
    let fenetre = exemple::installer_exemple(&mut conn, Exemple::Fenetre).unwrap().article_id;
    photographier(&mut conn, fenetre);
    let e = evaluer(&conn, &DemandeConfiguration { article_id: fenetre, ..Default::default() }).unwrap();
    assert_eq!(e.photo, None);
}
