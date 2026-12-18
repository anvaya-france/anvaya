//! Médias des articles (étape C4a, règles : docs/catalogue.md) : photos, fiches techniques,
//! notices… copiés dans la base (décision de l'utilisateur : les sauvegardes les contiennent,
//! rien ne casse si le fichier d'origine est déplacé), ou liens web.
//!
//! - 10 Mo au plus par fichier ; un même fichier (même empreinte) n'est stocké qu'une fois
//!   dans le catalogue, même attaché à plusieurs articles.
//! - Images (PNG, JPEG, WebP, GIF) et PDF reconnus à leur contenu, le reste à l'extension.
//! - Rôles : la première image devient l'image principale, les suivantes vont dans la
//!   galerie, les autres fichiers sont des fiches techniques. Image principale, vignette et
//!   nuancier : une image embarquée ; une seule image principale par article.
//! - Les liens (http, https) s'ouvrent dans le navigateur : jamais téléchargés.
//! - Ajouts, modifications et retraits sont tracés dans l'historique de l'article.

use std::path::Path;

use rusqlite::{Connection, OptionalExtension, Transaction};
use serde_json::json;
use tauri::http::{Request, Response};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;

use super::catalogue_propre;
use super::model::MediaArticle;
use super::repo::ENTITE;
use crate::commun::audit::{self, ActionAudit};
use crate::commun::fichiers::{nom_sur, type_media};
use crate::db::Db;
use crate::error::{AppError, Resultat};
use crate::tr;
use crate::impression::fichiers::empreinte;

/// Taille maximale d'un fichier.
pub const TAILLE_MAX: u64 = 10 * 1024 * 1024;

pub const ROLES: [&str; 9] =
    ["principal", "galerie", "fiche_technique", "notice", "guide_pose", "certificat", "marketing", "vignette", "nuancier"];

/// Rôles qui demandent une image embarquée.
const ROLES_IMAGE: [&str; 3] = ["principal", "vignette", "nuancier"];

fn erreur<T>(champ: &str, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

/// Médias d'un article, l'image principale d'abord, puis dans l'ordre choisi.
pub fn lister_article(conn: &Connection, article_id: i64) -> Resultat<Vec<MediaArticle>> {
    let mut stmt = conn.prepare(
        "SELECT m.id, m.code, m.type, m.nom_fichier, m.type_mime, m.chemin, m.texte_alternatif, m.taille, am.role,
                am.ordre, m.cree_le
           FROM articles_medias am JOIN medias m ON m.id = am.media_id
          WHERE am.article_id = ?1
          ORDER BY am.role <> 'principal', am.ordre, m.id",
    )?;
    let liste = stmt
        .query_map([article_id], |r| {
            Ok(MediaArticle {
                media_id: r.get(0)?,
                code: r.get(1)?,
                type_media: r.get(2)?,
                nom_fichier: r.get(3)?,
                type_mime: r.get(4)?,
                url: r.get(5)?,
                texte_alternatif: r.get(6)?,
                taille: r.get(7)?,
                role: r.get(8)?,
                ordre: r.get(9)?,
                cree_le: r.get(10)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

fn verifier_article(tx: &Transaction<'_>, article_id: i64) -> Resultat<()> {
    let existe: bool = tx.query_row("SELECT EXISTS (SELECT 1 FROM articles WHERE id = ?1)", [article_id], |r| r.get(0))?;
    if !existe {
        return erreur("id", tr!("Cet article n'existe pas ou plus."));
    }
    super::refuser_article_fournisseur(tx, article_id, "id")
}

/// Le média est-il une image embarquée ?
fn image_embarquee(tx: &Transaction<'_>, media_id: i64) -> Resultat<bool> {
    Ok(tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM medias WHERE id = ?1 AND type = 'image' AND contenu IS NOT NULL)",
        [media_id],
        |r| r.get(0),
    )?)
}

/// Rôle demandé (ou par défaut) et contrôlé pour ce média.
fn role_de(tx: &Transaction<'_>, article_id: i64, media_id: i64, demande: Option<&str>) -> Resultat<String> {
    let image = image_embarquee(tx, media_id)?;
    let role = match demande.map(str::trim).filter(|r| !r.is_empty()) {
        Some(r) if ROLES.contains(&r) => r.to_string(),
        Some(_) => return erreur("role", tr!("Rôle inconnu.")),
        None if image => {
            let principale: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM articles_medias WHERE article_id = ?1 AND role = 'principal')",
                [article_id],
                |r| r.get(0),
            )?;
            if principale { "galerie" } else { "principal" }.to_string()
        }
        None => "fiche_technique".to_string(),
    };
    if ROLES_IMAGE.contains(&role.as_str()) && !image {
        return erreur("role", tr!("Ce rôle demande une image embarquée (PNG, JPEG, WebP ou GIF)."));
    }
    Ok(role)
}

/// Une seule image principale : l'ancienne passe dans la galerie.
fn liberer_principal(tx: &Transaction<'_>, article_id: i64, sauf: i64) -> Resultat<()> {
    tx.execute(
        "UPDATE articles_medias SET role = 'galerie' WHERE article_id = ?1 AND role = 'principal' AND media_id <> ?2",
        [article_id, sauf],
    )?;
    Ok(())
}

fn tracer(tx: &Transaction<'_>, article_id: i64, details: serde_json::Value) -> Resultat<()> {
    tx.execute("UPDATE articles SET modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1", [article_id])?;
    audit::tracer(tx, ENTITE, article_id, ActionAudit::Modification, Some(&details))
}

fn lier(tx: &Transaction<'_>, article_id: i64, media_id: i64, role: Option<&str>) -> Resultat<()> {
    let deja: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM articles_medias WHERE article_id = ?1 AND media_id = ?2)",
        [article_id, media_id],
        |r| r.get(0),
    )?;
    if deja {
        return erreur("fichier", tr!("Ce fichier est déjà attaché à cet article."));
    }
    let role = role_de(tx, article_id, media_id, role)?;
    if role == "principal" {
        liberer_principal(tx, article_id, media_id)?;
    }
    tx.execute(
        "INSERT INTO articles_medias (article_id, media_id, role, ordre)
         VALUES (?1, ?2, ?3, (SELECT coalesce(max(ordre), 0) + 1 FROM articles_medias WHERE article_id = ?1))",
        rusqlite::params![article_id, media_id, role],
    )?;
    Ok(())
}

fn nouveau_code(tx: &Transaction<'_>) -> Resultat<String> {
    Ok(tx.query_row("SELECT 'M' || (coalesce(max(id), 0) + 1) FROM medias", [], |r| r.get(0))?)
}

/// Copie un fichier dans la base et l'attache à l'article (un fichier déjà stocké est repris).
/// Fichier lu et prêt à ranger dans la médiathèque (taille contrôlée : 10 Mo au plus).
pub struct FichierMedia {
    pub(crate) nom: String,
    pub(crate) octets: Vec<u8>,
    pub type_media: String,
    pub(crate) mime: String,
}

pub fn lire_fichier(chemin: &Path) -> Resultat<FichierMedia> {
    let illisible = |e: std::io::Error| AppError::validation("fichier", tr!("Fichier illisible : {e}", e = e));
    let taille = std::fs::metadata(chemin).map_err(illisible)?.len();
    if taille == 0 {
        return erreur("fichier", tr!("Le fichier est vide."));
    }
    if taille > TAILLE_MAX {
        return erreur("fichier", tr!("Le fichier dépasse 10 Mo : réduisez-le, ou ajoutez plutôt un lien."));
    }
    let octets = std::fs::read(chemin).map_err(illisible)?;
    let nom = chemin.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "fichier".into());
    depuis_octets(&nom, octets)
}

/// Fichier reçu autrement que par un chemin (import d'un modèle du configurateur).
pub fn depuis_octets(nom: &str, octets: Vec<u8>) -> Resultat<FichierMedia> {
    if octets.is_empty() {
        return erreur("fichier", tr!("Le fichier est vide."));
    }
    if octets.len() as u64 > TAILLE_MAX {
        return erreur("fichier", tr!("Le fichier dépasse 10 Mo : réduisez-le, ou ajoutez plutôt un lien."));
    }
    let (type_media, mime) = type_media(&octets, nom);
    if type_media == "image" {
        crate::commun::fichiers::controler_image(&octets).map_err(|m| AppError::validation("fichier", m))?;
    }
    // Nom nettoyé (caractères invisibles ou interdits, longueur) : il revient à l'écran, à
    // l'export et dans le nom des copies temporaires.
    Ok(FichierMedia { nom: nom_sur(nom), octets, type_media: type_media.to_string(), mime: mime.to_string() })
}

/// Range un fichier dans la médiathèque du catalogue propre, une seule fois par contenu
/// (empreinte sha256) : son identifiant.
pub fn stocker(tx: &Transaction<'_>, f: &FichierMedia) -> Resultat<i64> {
    let empreinte = empreinte(&f.octets);
    let catalogue = catalogue_propre(tx)?;
    let existant: Option<i64> = tx
        .query_row("SELECT id FROM medias WHERE catalogue_id = ?1 AND sha256 = ?2", rusqlite::params![catalogue, empreinte], |r| r.get(0))
        .optional()?;
    Ok(match existant {
        Some(id) => id,
        None => {
            tx.execute(
                "INSERT INTO medias (catalogue_id, code, type, nom_fichier, type_mime, taille, sha256, contenu)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                rusqlite::params![catalogue, nouveau_code(tx)?, f.type_media, f.nom, f.mime, f.octets.len() as i64, empreinte, f.octets],
            )?;
            tx.last_insert_rowid()
        }
    })
}

/// Supprime les médias qui ne servent plus (ni article, ni famille, ni réponse du configurateur,
/// ni version publiée d'un modèle).
pub fn supprimer_orphelins(tx: &Transaction<'_>, ids: &[i64]) -> Resultat<()> {
    for id in ids {
        tx.execute(
            "DELETE FROM medias WHERE id = ?1
               AND NOT EXISTS (SELECT 1 FROM articles_medias WHERE media_id = ?1)
               AND NOT EXISTS (SELECT 1 FROM familles_articles WHERE image_id = ?1)
               AND NOT EXISTS (SELECT 1 FROM questions_reponses WHERE media_id = ?1)
               AND NOT EXISTS (SELECT 1 FROM modeles_versions_medias WHERE media_id = ?1)",
            [id],
        )?;
    }
    Ok(())
}

pub fn ajouter_fichier(conn: &mut Connection, article_id: i64, chemin: &Path, role: Option<&str>) -> Resultat<Vec<MediaArticle>> {
    let fichier = lire_fichier(chemin)?;
    let nom = fichier.nom.clone();
    let tx = conn.transaction()?;
    verifier_article(&tx, article_id)?;
    let media_id = stocker(&tx, &fichier)?;
    lier(&tx, article_id, media_id, role)?;
    tracer(&tx, article_id, json!({ "champs": ["medias"], "media": nom, "action": "ajout" }))?;
    tx.commit()?;
    lister_article(conn, article_id)
}

/// Attache un lien web (fiche du fabricant, vidéo de pose…).
pub fn ajouter_lien(conn: &mut Connection, article_id: i64, url: &str, nom: Option<&str>, role: Option<&str>) -> Resultat<Vec<MediaArticle>> {
    let url = url.trim();
    let minuscules = url.to_lowercase();
    if !(minuscules.starts_with("https://") || minuscules.starts_with("http://")) || url.len() < 10 || url.contains(char::is_whitespace) {
        return erreur("url", tr!("Indiquez une adresse web complète (https://…)."));
    }
    let nom = nom.map(str::trim).filter(|n| !n.is_empty()).unwrap_or(url).to_string();
    let tx = conn.transaction()?;
    verifier_article(&tx, article_id)?;
    let deja: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM articles_medias am JOIN medias m ON m.id = am.media_id
                         WHERE am.article_id = ?1 AND m.chemin = ?2)",
        rusqlite::params![article_id, url],
        |r| r.get(0),
    )?;
    if deja {
        return erreur("url", tr!("Ce lien est déjà attaché à cet article."));
    }
    tx.execute(
        "INSERT INTO medias (catalogue_id, code, type, nom_fichier, type_mime, chemin) VALUES (?1, ?2, 'document', ?3, 'text/html', ?4)",
        rusqlite::params![catalogue_propre(&tx)?, nouveau_code(&tx)?, nom, url],
    )?;
    let media_id = tx.last_insert_rowid();
    lier(&tx, article_id, media_id, role)?;
    tracer(&tx, article_id, json!({ "champs": ["medias"], "media": nom, "action": "ajout" }))?;
    tx.commit()?;
    lister_article(conn, article_id)
}

/// Change le rôle et le texte de remplacement d'un média de l'article.
pub fn modifier(conn: &mut Connection, article_id: i64, media_id: i64, role: &str, texte_alternatif: Option<&str>) -> Resultat<Vec<MediaArticle>> {
    let tx = conn.transaction()?;
    let actuel: Option<String> = tx
        .query_row("SELECT role FROM articles_medias WHERE article_id = ?1 AND media_id = ?2", [article_id, media_id], |r| r.get(0))
        .optional()?;
    if actuel.is_none() {
        return erreur("id", tr!("Ce média n'est pas attaché à cet article."));
    }
    let role = role_de(&tx, article_id, media_id, Some(role))?;
    if role == "principal" {
        liberer_principal(&tx, article_id, media_id)?;
    }
    tx.execute("UPDATE articles_medias SET role = ?1 WHERE article_id = ?2 AND media_id = ?3", rusqlite::params![role, article_id, media_id])?;
    let texte = texte_alternatif.map(str::trim).filter(|t| !t.is_empty());
    tx.execute("UPDATE medias SET texte_alternatif = ?1 WHERE id = ?2", rusqlite::params![texte, media_id])?;
    let nom: String = tx.query_row("SELECT nom_fichier FROM medias WHERE id = ?1", [media_id], |r| r.get(0))?;
    tracer(&tx, article_id, json!({ "champs": ["medias"], "media": nom, "action": "modification", "role": role }))?;
    tx.commit()?;
    lister_article(conn, article_id)
}

/// Ordre des médias de l'article (ids dans l'ordre voulu).
pub fn ordonner(conn: &mut Connection, article_id: i64, ids: &[i64]) -> Resultat<Vec<MediaArticle>> {
    let tx = conn.transaction()?;
    for (ordre, id) in ids.iter().enumerate() {
        tx.execute(
            "UPDATE articles_medias SET ordre = ?1 WHERE article_id = ?2 AND media_id = ?3",
            rusqlite::params![ordre as i64 + 1, article_id, id],
        )?;
    }
    tx.commit()?;
    lister_article(conn, article_id)
}

/// Retire un média de l'article ; le fichier est supprimé quand plus rien ne l'utilise.
/// Une image principale retirée est remplacée par la première image de la galerie.
pub fn retirer(conn: &mut Connection, article_id: i64, media_id: i64) -> Resultat<Vec<MediaArticle>> {
    let tx = conn.transaction()?;
    let role: Option<String> = tx
        .query_row("SELECT role FROM articles_medias WHERE article_id = ?1 AND media_id = ?2", [article_id, media_id], |r| r.get(0))
        .optional()?;
    let Some(role) = role else { return erreur("id", tr!("Ce média n'est pas attaché à cet article.")) };
    let nom: String = tx.query_row("SELECT nom_fichier FROM medias WHERE id = ?1", [media_id], |r| r.get(0))?;
    tx.execute("DELETE FROM articles_medias WHERE article_id = ?1 AND media_id = ?2", [article_id, media_id])?;
    if role == "principal" {
        tx.execute(
            "UPDATE articles_medias SET role = 'principal'
              WHERE article_id = ?1 AND media_id = (
                    SELECT am.media_id FROM articles_medias am JOIN medias m ON m.id = am.media_id
                     WHERE am.article_id = ?1 AND am.role = 'galerie' AND m.type = 'image' AND m.contenu IS NOT NULL
                     ORDER BY am.ordre, am.media_id LIMIT 1)",
            [article_id],
        )?;
    }
    tx.execute(
        "DELETE FROM medias WHERE id = ?1
            AND NOT EXISTS (SELECT 1 FROM articles_medias WHERE media_id = ?1)
            AND NOT EXISTS (SELECT 1 FROM familles_articles WHERE image_id = ?1)
            AND NOT EXISTS (SELECT 1 FROM questions_reponses WHERE media_id = ?1)
            AND NOT EXISTS (SELECT 1 FROM modeles_versions_medias WHERE media_id = ?1)",
        [media_id],
    )?;
    tracer(&tx, article_id, json!({ "champs": ["medias"], "media": nom, "action": "retrait" }))?;
    tx.commit()?;
    lister_article(conn, article_id)
}

/// Contenu d'un média embarqué : octets, type MIME, nom de fichier.
pub fn contenu(conn: &Connection, media_id: i64) -> Resultat<Option<(Vec<u8>, String, String)>> {
    Ok(conn
        .query_row("SELECT contenu, type_mime, nom_fichier FROM medias WHERE id = ?1 AND contenu IS NOT NULL", [media_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()?)
}

/// Protocole `media` : le contenu d'un média embarqué, pour `<img>` (sans base64).
pub fn protocole_media(app: &AppHandle, requete: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let introuvable = || Response::builder().status(404).body(Vec::new()).unwrap_or_default();
    let Ok(id) = requete.uri().path().trim_start_matches('/').parse::<i64>() else { return introuvable() };
    let Some(db) = app.try_state::<Db>() else { return introuvable() };
    let Ok(conn) = db.connexion() else { return introuvable() };
    match contenu(&conn, id) {
        Ok(Some((octets, mime, _))) => Response::builder()
            .header("Content-Type", mime)
            // Un id peut être repris après une suppression : toujours revalider.
            .header("Cache-Control", "no-cache")
            .header("X-Content-Type-Options", "nosniff")
            // Ouvert comme une page (et non dans une <img>), un média ne lance aucun script.
            .header("Content-Security-Policy", "sandbox; default-src 'none'; img-src 'self' data:; style-src 'unsafe-inline'")
            .body(octets)
            .unwrap_or_default(),
        _ => introuvable(),
    }
}

// --- Commandes ---------------------------------------------------------------

#[tauri::command]
pub async fn ajouter_media_article(db: State<'_, Db>, article_id: i64, chemin: String, role: Option<String>) -> Resultat<Vec<MediaArticle>> {
    ajouter_fichier(&mut *db.connexion()?, article_id, Path::new(&chemin), role.as_deref())
}

#[tauri::command]
pub async fn ajouter_lien_article(
    db: State<'_, Db>,
    article_id: i64,
    url: String,
    nom: Option<String>,
    role: Option<String>,
) -> Resultat<Vec<MediaArticle>> {
    ajouter_lien(&mut *db.connexion()?, article_id, &url, nom.as_deref(), role.as_deref())
}

#[tauri::command]
pub async fn modifier_media_article(
    db: State<'_, Db>,
    article_id: i64,
    media_id: i64,
    role: String,
    texte_alternatif: Option<String>,
) -> Resultat<Vec<MediaArticle>> {
    modifier(&mut *db.connexion()?, article_id, media_id, &role, texte_alternatif.as_deref())
}

#[tauri::command]
pub async fn ordonner_medias_article(db: State<'_, Db>, article_id: i64, medias: Vec<i64>) -> Resultat<Vec<MediaArticle>> {
    ordonner(&mut *db.connexion()?, article_id, &medias)
}

#[tauri::command]
pub async fn retirer_media_article(db: State<'_, Db>, article_id: i64, media_id: i64) -> Resultat<Vec<MediaArticle>> {
    retirer(&mut *db.connexion()?, article_id, media_id)
}

/// Ouvre un média : un lien dans le navigateur, un fichier avec l'application de Windows
/// (copie dans le dossier temporaire).
#[tauri::command]
pub async fn ouvrir_media(app: AppHandle, db: State<'_, Db>, media_id: i64) -> Resultat<()> {
    let (lien, fichier) = {
        let conn = db.connexion()?;
        let lien: Option<Option<String>> =
            conn.query_row("SELECT chemin FROM medias WHERE id = ?1", [media_id], |r| r.get(0)).optional()?;
        let Some(lien) = lien else { return erreur("id", tr!("Média introuvable.")) };
        let fichier = match &lien {
            Some(_) => None,
            None => {
                let code: String = conn.query_row("SELECT code FROM medias WHERE id = ?1", [media_id], |r| r.get(0))?;
                contenu(&conn, media_id)?.map(|(octets, _, nom)| (format!("{code}-{}", nom_sur(&nom)), octets))
            }
        };
        (lien, fichier)
    };
    let ouvrir = |e: tauri_plugin_opener::Error| AppError::validation("media", tr!("Le média n'a pas pu être ouvert : {e}", e = e));
    if let Some(url) = lien {
        // Seulement une adresse web (audit : `file:` ou un protocole de Windows lancerait un programme).
        let minuscules = url.trim().to_lowercase();
        if !(minuscules.starts_with("https://") || minuscules.starts_with("http://")) {
            return erreur("media", tr!("Ce lien n'est pas une adresse web (https://…) : il ne s'ouvre pas."));
        }
        return app.opener().open_url(url, None::<&str>).map_err(ouvrir);
    }
    let Some((nom, octets)) = fichier else { return erreur("id", tr!("Média introuvable.")) };
    if !crate::commun::fichiers::ouvrable(&nom) {
        return erreur("media", crate::commun::fichiers::refus_ouverture(&nom));
    }
    let chemin = crate::commun::fichiers::copie_temporaire("Medias", &nom, &octets) // i18n-ignorer : nom de dossier (phase 4)
        .map_err(|e| AppError::validation("media", tr!("Copie impossible (le fichier est peut-être encore ouvert) : {e}", e = e)))?;
    app.opener().open_path(chemin.display().to_string(), None::<&str>).map_err(ouvrir)
}

/// Enregistre un média embarqué sous le chemin choisi.
#[tauri::command]
pub async fn enregistrer_media(db: State<'_, Db>, media_id: i64, chemin: String) -> Resultat<()> {
    let Some((octets, _, nom)) = contenu(&*db.connexion()?, media_id)? else { return erreur("id", tr!("Ce média est un lien : rien à enregistrer.")) };
    crate::commun::fichiers::meme_extension(&nom, &chemin).map_err(|m| AppError::validation("chemin", m))?;
    std::fs::write(&chemin, octets).map_err(|e| AppError::validation("chemin", tr!("Enregistrement impossible : {e}", e = e)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::ouvrir_en_memoire;

    fn article(conn: &Connection, code: &str) -> i64 {
        conn.execute(
            "INSERT INTO articles (catalogue_id, code, designation, nature, type, unite_id, prix_achat)
             VALUES (1, ?1, 'Essai', 'fourniture', 'simple', 1, 100)",
            [code],
        )
        .unwrap();
        conn.last_insert_rowid()
    }

    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3];

    #[test]
    fn medias_d_un_article() {
        let mut conn = ouvrir_en_memoire();
        let a = article(&conn, "A1");
        let b = article(&conn, "A2");
        let dossier = std::env::temp_dir().join(format!("anvaya-medias-{}", std::process::id()));
        std::fs::create_dir_all(&dossier).unwrap();
        let png = dossier.join("photo.png");
        std::fs::write(&png, PNG).unwrap();
        let autre = dossier.join("photo-2.png");
        std::fs::write(&autre, [PNG, b"x"].concat()).unwrap();
        let pdf = dossier.join("notice.pdf");
        std::fs::write(&pdf, b"%PDF-1.4 essai").unwrap();
        let vide = dossier.join("vide.txt");
        std::fs::write(&vide, b"").unwrap();

        // La première image devient l'image principale, le PDF une fiche technique.
        let m = ajouter_fichier(&mut conn, a, &png, None).unwrap();
        assert_eq!((m[0].type_media.as_str(), m[0].role.as_str(), m[0].taille), ("image", "principal", PNG.len() as i64));
        let m = ajouter_fichier(&mut conn, a, &pdf, None).unwrap();
        assert_eq!(m[1].role, "fiche_technique");
        assert_eq!(m[1].type_mime, "application/pdf");
        // Le même fichier deux fois : refusé ; sur un autre article : stocké une fois.
        assert!(ajouter_fichier(&mut conn, a, &png, None).unwrap_err().to_string().contains("déjà"));
        ajouter_fichier(&mut conn, b, &png, None).unwrap();
        let n: i64 = conn.query_row("SELECT count(*) FROM medias", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 2);
        assert!(ajouter_fichier(&mut conn, a, &vide, None).is_err());
        // Un PDF ne peut pas être l'image principale ; une nouvelle image principale fait
        // passer l'ancienne dans la galerie.
        let pdf_id = m[1].media_id;
        assert!(modifier(&mut conn, a, pdf_id, "principal", None).is_err());
        let m = ajouter_fichier(&mut conn, a, &autre, Some("principal")).unwrap();
        let principales: Vec<_> = m.iter().filter(|x| x.role == "principal").collect();
        assert_eq!(principales.len(), 1);
        assert_eq!(principales[0].nom_fichier, "photo-2.png");
        assert!(m.iter().any(|x| x.nom_fichier == "photo.png" && x.role == "galerie"));
        // Lien : http(s) seulement.
        assert!(ajouter_lien(&mut conn, a, "file:///c:/x.pdf", None, None).is_err());
        assert!(ajouter_lien(&mut conn, a, "javascript:alert(1)", None, None).is_err());
        let m = ajouter_lien(&mut conn, a, "https://exemple.fr/notice", Some("Notice du fabricant"), None).unwrap();
        let lien = m.iter().find(|x| x.url.is_some()).unwrap();
        assert!(modifier(&mut conn, a, lien.media_id, "vignette", None).is_err());
        // Retirer l'image principale : la première image de la galerie la remplace ; le
        // fichier reste tant qu'un autre article l'utilise.
        let principale = m.iter().find(|x| x.role == "principal").unwrap().media_id;
        let m = retirer(&mut conn, a, principale).unwrap();
        assert!(m.iter().any(|x| x.nom_fichier == "photo.png" && x.role == "principal"));
        let photo = m.iter().find(|x| x.nom_fichier == "photo.png").unwrap().media_id;
        retirer(&mut conn, a, photo).unwrap();
        assert!(contenu(&conn, photo).unwrap().is_some(), "encore utilisé par l'autre article");
        retirer(&mut conn, b, photo).unwrap();
        assert!(contenu(&conn, photo).unwrap().is_none(), "plus utilisé : supprimé");
        // Historique de l'article.
        let n: i64 = conn
            .query_row("SELECT count(*) FROM journal_audit WHERE entite = 'article' AND entite_id = ?1", [a], |r| r.get(0))
            .unwrap();
        assert!(n >= 6, "{n}");
        let _ = std::fs::remove_dir_all(&dossier);
    }
}
