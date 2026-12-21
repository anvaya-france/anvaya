//! Impression : rendu PDF/A-3b des documents de vente avec Typst, archivage des fichiers produits.

pub mod commands;
pub mod donnees;
pub mod emetteur;
pub mod exemples;
pub mod facturx;
pub mod fichiers;
pub mod libelles;
pub mod modeles;
pub mod monde;
pub mod pieces;
pub mod qr_paiement;
pub mod rendu;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_langue;
#[cfg(test)]
mod tests_modeles;

use rusqlite::{Connection, OptionalExtension};

use crate::error::{AppError, Resultat};
use crate::tr;
use crate::parametres::documents;
use crate::ventes::model::DocumentDetail;
use crate::ventes::{repo, Etat, TypeDocument};
use emetteur::EmetteurFige;
use fichiers::Origine;
use rendu::Rendu;

/// Version des modèles d'impression, conservée avec chaque fichier archivé.
pub const VERSION_MODELES: &str = "2026.12-4";

/// Plus grand côté du dessin d'un produit configuré sur le PDF (mm).
const DESSIN_COTE_MAX: f64 = 45.0;

const PRINCIPAL: &str = "#import \"/modeles/document.typ\": document\n#document(json(\"/donnees.json\"))\n";

/// Logo de l'entreprise : (chemin virtuel, octets).
pub(crate) fn logo(conn: &Connection) -> Resultat<Option<(&'static str, Vec<u8>)>> {
    let ligne: Option<(Option<Vec<u8>>, Option<String>)> = conn
        .query_row("SELECT logo, logo_type FROM societe WHERE id = 1", [], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    Ok(match ligne {
        Some((Some(octets), Some(mime))) => {
            let chemin = match mime.as_str() {
                "image/png" => "/logo.png",
                "image/jpeg" => "/logo.jpg",
                "image/webp" => "/logo.webp",
                _ => return Ok(None),
            };
            Some((chemin, octets))
        }
        _ => None,
    })
}

/// Dessin d'un produit configuré sous sa ligne (étape C7b) : (identifiant de ligne, chemin
/// virtuel, SVG, largeur imprimée en mm).
type DessinLigne = (i64, String, Vec<u8>, f64);

/// Dessins des produits configurés à imprimer : devis et commandes, si le réglage le veut ;
/// lignes de premier niveau dont la copie de configuration a un dessin dessinable, ou la photo
/// de l'article (modèle sans dessin) quand elle est encore là.
fn dessins(conn: &Connection, d: &DocumentDetail, parametres: &documents::ParametresDocuments) -> Vec<DessinLigne> {
    if !parametres.dessin_configures || !matches!(d.type_document, TypeDocument::Devis | TypeDocument::CommandeClient) {
        return Vec::new();
    }
    d.lignes
        .iter()
        .filter(|l| l.rattachement.is_none())
        .filter_map(|l| {
            let copie = l.configuration.as_ref()?;
            if let Some(dessin) = copie.get("dessin").and_then(|v| serde_json::from_value::<crate::configurateur::dessin::Dessin>(v.clone()).ok()) {
                let svg = crate::configurateur::dessin_svg::svg(&dessin)?;
                let largeur = crate::configurateur::dessin_svg::largeur_imprimee(&dessin, DESSIN_COTE_MAX);
                return Some((l.id, format!("/dessins/{}.svg", l.id), svg.into_bytes(), largeur));
            }
            photo_imprimee(conn, l.id, copie.get("photo")?.as_i64()?)
        })
        .collect()
}

/// Largeur imprimée de la photo d'un produit configuré (mm).
const PHOTO_LARGEUR: f64 = 35.0;

/// La photo d'un produit configuré, si son média existe encore et que l'impression sait la lire.
fn photo_imprimee(conn: &Connection, ligne: i64, media: i64) -> Option<DessinLigne> {
    let (octets, type_mime, _) = crate::catalogue::medias::contenu(conn, media).ok()??;
    let extension = match type_mime.as_str() {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        _ => return None,
    };
    Some((ligne, format!("/photos/{ligne}.{extension}"), octets, PHOTO_LARGEUR))
}

/// Rend le PDF d'un document avec l'émetteur donné (figé ou actuel), dans son modèle
/// d'impression (celui du document, de son client, du type de document, ou « Standard »).
pub fn rendre_document(conn: &Connection, d: &DocumentDetail, e: &EmetteurFige) -> Resultat<Rendu> {
    let modele = match modeles::pour_document(conn, modeles::Cible::Vente, d.id) {
        Ok(m) => m,
        Err(_) => modeles::par_defaut(conn, d.type_document.as_str())?,
    };
    let habillage = modeles::habillage(conn, &modele.reglages, None, d.langue)?;
    rendre_document_habille(conn, d, e, &habillage)
}

/// Rend le PDF d'un document avec un habillage donné (aperçu d'un modèle en cours d'édition).
pub fn rendre_document_habille(conn: &Connection, d: &DocumentDetail, e: &EmetteurFige, habillage: &modeles::Habillage) -> Resultat<Rendu> {
    // Les CGV dans la langue du document.
    let parametres = documents::lire_dans(conn, d.langue)?;
    let logo = logo(conn)?;
    let dessins = dessins(conn, d, &parametres);
    let ident = format!("anvaya/{}/{}", d.type_document.as_str(), d.id);
    let date = d.emis_le.clone().unwrap_or_else(|| d.modifie_le.clone());
    let moyen = moyen_paiement(conn, d)?;
    // Conformité anti-fraude : « FACTICE » pour une société d'essai (sauf brouillon ou projet,
    // déjà marqués), repère du journal scellé sur une facture ou un avoir émis.
    let essai = crate::conformite::impression::filigrane_essai(conn, d.langue)?;
    let repere = crate::conformite::impression::repere(conn, d)?;
    let rendre = |logo: Option<&(&'static str, Vec<u8>)>, dessins: &[DessinLigne], h: &modeles::Habillage| -> Resultat<Rendu> {
        let carte: donnees::Dessins = dessins.iter().map(|(id, chemin, _, largeur)| (*id, (chemin.clone(), *largeur))).collect();
        let mut donnees = donnees::construire(d, e, &parametres, moyen.as_deref(), logo.map(|(chemin, _)| chemin.to_string()), &carte);
        modeles::appliquer_colonnes(&mut donnees.colonnes, &h.reglages, d.type_document.as_str());
        donnees::appliquer_paiement(&mut donnees, d, e, &parametres, moyen.as_deref(), &h.reglages);
        donnees.style = h.style.clone();
        if donnees.filigrane.is_none() {
            donnees.filigrane = essai.clone();
        }
        donnees.repere = repere.clone();
        let json = serde_json::to_vec(&donnees).map_err(|err| AppError::base(err.to_string()))?;
        let mut fichiers = vec![("/donnees.json", json)];
        if let Some((chemin, octets)) = logo {
            fichiers.push((chemin, octets.clone()));
        }
        fichiers.extend(dessins.iter().map(|(_, chemin, svg, _)| (chemin.as_str(), svg.clone())));
        fichiers.extend(h.fichiers.iter().map(|(chemin, octets)| (chemin.as_str(), octets.clone())));
        rendu::rendre(PRINCIPAL, fichiers, &ident, &date)
    };
    // Un dessin, un label, un QR code ou un logo illisible ne doit jamais empêcher d'imprimer
    // (ni de finaliser ou d'émettre) : rendu sans les dessins, les labels ni le QR code, puis
    // sans le logo.
    let erreur = match rendre(logo.as_ref(), &dessins, habillage) {
        Ok(r) => return Ok(r),
        Err(e) => e,
    };
    let sans_labels = habillage.sans_labels();
    let mut retires: Vec<String> = Vec::new();
    if !dessins.is_empty() {
        retires.push(tr!("Les dessins des produits configurés n'ont pas pu être imprimés."));
    }
    if !habillage.fichiers.is_empty() {
        retires.push(modeles::avertissement_labels());
    }
    if habillage.reglages.paiement_qr && d.type_document == TypeDocument::Facture {
        retires.push(tr!("Le QR code de paiement n'a pas pu être imprimé."));
    }
    if !retires.is_empty() {
        match rendre(logo.as_ref(), &[], &sans_labels) {
            Ok(mut r) => {
                r.avertissements.extend(retires);
                return Ok(r);
            }
            Err(_) if logo.is_some() => {}
            Err(_) => return Err(erreur),
        }
    }
    if logo.is_some() {
        let mut r = rendre(None, &[], &sans_labels)?;
        r.avertissements.extend(retires);
        r.avertissements.push(tr!("Le logo de l'entreprise n'a pas pu être imprimé : vérifiez l'image dans Préférences › Société."));
        return Ok(r);
    }
    Err(erreur)
}

/// Code du moyen de paiement prévu par la condition de paiement d'un document.
fn moyen_paiement(conn: &Connection, d: &DocumentDetail) -> Resultat<Option<String>> {
    let Some(id) = d.condition_paiement_id else { return Ok(None) };
    Ok(conn.query_row("SELECT moyen FROM conditions_paiement WHERE id = ?1", [id], |r| r.get(0)).optional()?.flatten())
}

/// Le PDF d'un document, prêt à afficher ou à enregistrer.
pub struct PdfDocument {
    pub octets: Vec<u8>,
    pub nom: String,
    /// Original figé d'une facture ou d'un avoir émis.
    pub fige: bool,
    pub avertissements: Vec<String>,
}

/// PDF d'un document : l'original archivé pour une facture ou un avoir émis, un rendu à jour
/// sinon. Un document émis avant l'impression est rendu une fois depuis ses données figées,
/// puis archivé (« reconstitution ») et toujours servi tel quel ensuite.
pub fn pdf_du_document(conn: &Connection, id: i64) -> Resultat<PdfDocument> {
    let d = repo::lire(conn, id)?;
    let nom = fichiers::nom_fichier(&d);
    let emis = matches!(d.type_document, TypeDocument::Facture | TypeDocument::Avoir) && d.etat == Etat::Emis;
    if emis {
        if let Some((_, octets)) = fichiers::fige(conn, id)? {
            return Ok(PdfDocument { octets, nom, fige: true, avertissements: Vec::new() });
        }
    }
    let e = emetteur::du_document(conn, id)?;
    let r = rendre_document(conn, &d, &e)?;
    if emis {
        fichiers::stocker(conn, id, Origine::Reconstitution, &nom, &r.pdf, false)?;
    }
    Ok(PdfDocument { octets: r.pdf, nom, fige: emis, avertissements: r.avertissements })
}
