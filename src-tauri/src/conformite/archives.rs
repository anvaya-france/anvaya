//! Archives fiscales (BOI-TVA-DECLA-30-10-30 § 220 à § 250) : pour une période (un exercice, ou
//! à la demande), un fichier ZIP en formats ouverts, lisible sans anvaya :
//! - `journal.jsonl` : les enregistrements scellés de la période, un objet JSON par ligne ;
//! - `cles.csv` : les clés publiques qui les ont signés ;
//! - `ventes.csv`, `reglements.csv` : les pièces de la période et leur contenu scellé ;
//! - `pdf/` : le PDF émis de chaque facture et avoir de la période ;
//! - `totaux.json` : les totaux de la période (date des pièces et date d'enregistrement) ;
//! - `NOTICE.txt` : la notice en français ;
//! - `manifeste.json` : la période, la société, l'empreinte SHA-256 de chaque fichier, le premier
//!   et le dernier enregistrement, la clé ; `manifeste.sig` : sa signature Ed25519.
//!
//! La génération est elle-même scellée (`archive`) et notée (`archives_fiscales`). Une archive se
//! vérifie avec `verifier` (anvaya), ou avec `scripts/verifier-archive.mjs` d'après la notice.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::Path;

use rusqlite::{params, Connection};
use serde::Serialize;
use serde_json::{json, Value};

use super::cles::{self, signature_valide};
use super::scellement::{self, canonique, depuis_ligne, Enregistrement, COLONNES};
use super::{contenus, periodes};
use crate::error::{AppError, Resultat};
use crate::impression::fichiers::empreinte;
use crate::tr;

/// Format des archives : à changer si leur contenu change (version majeure).
pub const FORMAT: &str = "anvaya-archive-fiscale-1";

const NOTICE: &str = include_str!("notice_archive.txt");

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveFiscale {
    pub id: i64,
    pub du: String,
    pub au: String,
    pub fichier: String,
    pub chemin: String,
    pub sha256: String,
    pub enregistrements: i64,
    pub creee_le: String,
}

fn erreur_fichier(chemin: &Path, e: impl std::fmt::Display) -> AppError {
    AppError::base(tr!("Fichier {chemin} : {erreur}", chemin = chemin.display().to_string(), erreur = e.to_string()))
}

/// Une ligne CSV (séparateur `;`, guillemets doublés), en UTF-8.
fn ligne_csv(champs: &[String]) -> String {
    champs
        .iter()
        .map(|c| if c.contains([';', '"', '\n', '\r']) { format!("\"{}\"", c.replace('"', "\"\"")) } else { c.clone() })
        .collect::<Vec<_>>()
        .join(";")
        + "\r\n"
}

fn enregistrement_json(e: &Enregistrement) -> Value {
    json!({
        "numero": e.numero,
        "horodatage": e.horodatage,
        "type": e.type_enregistrement,
        "entite": e.entite,
        "entiteId": e.entite_id,
        "contenu": serde_json::from_str::<Value>(&e.contenu).unwrap_or(Value::Null),
        "operateur": e.operateur,
        "compte": e.compte,
        "poste": e.poste,
        "version": e.version,
        "build": e.build,
        "essai": e.essai,
        "totalVentes": e.totaux.ventes,
        "totalVentesAbsolu": e.totaux.ventes_absolu,
        "totalEncaissements": e.totaux.encaissements,
        "totalEncaissementsAbsolu": e.totaux.encaissements_absolu,
        "precedente": e.precedente,
        "empreinte": e.empreinte,
        "cle": e.cle,
        "signature": e.signature,
    })
}

/// Génère l'archive de la période dans `dossier` ; renvoie son chemin.
pub fn generer(conn: &Connection, du: &str, au: &str, dossier: &Path) -> Resultat<ArchiveFiscale> {
    let totaux_pieces = periodes::par_date_de_piece(conn, du, au)?;
    let totaux_journal = periodes::par_date_d_enregistrement(conn, du, au)?;
    let cle = cles::active()?;
    let mut fichiers: BTreeMap<String, Vec<u8>> = BTreeMap::new();

    let journal: Vec<Enregistrement> = conn
        .prepare(&format!(
            "SELECT {COLONNES} FROM journal_scelle j JOIN cles_scellement c ON c.id = j.cle_id
              WHERE date(j.horodatage, 'localtime') BETWEEN ?1 AND ?2 ORDER BY j.numero"
        ))?
        .query_map(params![du, au], depuis_ligne)?
        .collect::<rusqlite::Result<_>>()?;
    let mut jsonl = String::new();
    for e in &journal {
        jsonl.push_str(&canonique(&enregistrement_json(e)));
        jsonl.push('\n');
    }
    fichiers.insert("journal.jsonl".into(), jsonl.into_bytes());

    let mut cles_csv = ligne_csv(&["id".into(), "cle_publique".into(), "poste".into(), "creee_le".into()]);
    let lignes: Vec<(i64, String, String, String)> = conn
        .prepare("SELECT id, cle_publique, poste, creee_le FROM cles_scellement ORDER BY id")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, publique, poste, creee) in lignes {
        cles_csv.push_str(&ligne_csv(&[id.to_string(), publique, poste, creee]));
    }
    fichiers.insert("cles.csv".into(), cles_csv.into_bytes());

    // Ventes de la période, et leur PDF émis.
    let mut ventes_csv = ligne_csv(&["numero".into(), "type".into(), "date".into(), "client".into(), "total_ht".into(), "total_tva".into(), "total_ttc".into(), "contenu".into()]);
    let ventes: Vec<i64> = conn
        .prepare("SELECT id FROM documents_vente WHERE type IN ('facture', 'avoir') AND etat = 'emis' AND date BETWEEN ?1 AND ?2 ORDER BY date, numero")?
        .query_map(params![du, au], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in ventes {
        let Some((type_document, c)) = contenus::vente(conn, id)? else { continue };
        let numero = c["numero"].as_str().unwrap_or("").to_string();
        ventes_csv.push_str(&ligne_csv(&[
            numero.clone(),
            type_document,
            c["date"].as_str().unwrap_or("").into(),
            c["client"].as_str().unwrap_or("").into(),
            c["totalHt"].to_string(),
            c["totalTva"].to_string(),
            c["totalTtc"].to_string(),
            canonique(&c),
        ]));
        let pdf: Option<Vec<u8>> = conn
            .query_row("SELECT contenu FROM documents_fichiers WHERE document_id = ?1 AND origine = 'emission' ORDER BY version LIMIT 1", [id], |r| r.get(0))
            .ok();
        if let Some(pdf) = pdf {
            let nom: String = numero.chars().map(|ch| if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' { ch } else { '_' }).collect();
            fichiers.insert(format!("pdf/{nom}.pdf"), pdf);
        }
    }
    fichiers.insert("ventes.csv".into(), ventes_csv.into_bytes());

    // Règlements de la période (et leur rejet ou annulation).
    let mut reglements_csv = ligne_csv(&["numero".into(), "sens".into(), "date".into(), "client".into(), "moyen".into(), "montant".into(), "annulation".into(), "contenu".into()]);
    let reglements: Vec<i64> = conn
        .prepare("SELECT id FROM reglements_clients WHERE date BETWEEN ?1 AND ?2 OR date_rejet BETWEEN ?1 AND ?2 ORDER BY date, numero")?
        .query_map(params![du, au], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in reglements {
        let Some((sens, c)) = contenus::reglement(conn, id)? else { continue };
        let annulation = contenus::annulation(conn, id)?.map(|(t, a)| json!({ "type": t, "contenu": a }));
        reglements_csv.push_str(&ligne_csv(&[
            c["numero"].as_str().unwrap_or("").into(),
            sens,
            c["date"].as_str().unwrap_or("").into(),
            c["client"].as_str().unwrap_or("").into(),
            c["moyen"].as_str().unwrap_or("").into(),
            c["montant"].to_string(),
            annulation.as_ref().map(canonique).unwrap_or_default(),
            canonique(&c),
        ]));
    }
    fichiers.insert("reglements.csv".into(), reglements_csv.into_bytes());

    fichiers.insert(
        "totaux.json".into(),
        serde_json::to_vec_pretty(&json!({ "datePieces": totaux_pieces, "dateEnregistrement": totaux_journal })).unwrap_or_default(),
    );
    fichiers.insert("NOTICE.txt".into(), NOTICE.replace('\n', "\r\n").into_bytes());
    // Horodatages obtenus chez des tiers pour les enregistrements de la période (étape F7).
    if let (Some(premier), Some(dernier)) = (journal.first(), journal.last()) {
        let jetons = super::horodatage::pour_archive(conn, premier.numero, dernier.numero)?;
        if !jetons.is_empty() {
            let liste: Vec<Value> = jetons.iter().map(|(_, _, d)| d.clone()).collect();
            fichiers.insert("horodatages.json".into(), serde_json::to_vec_pretty(&liste).unwrap_or_default());
            for (nom, octets, _) in jetons {
                fichiers.insert(nom, octets);
            }
        }
    }

    // Manifeste signé.
    let (raison, siret): (String, Option<String>) = conn.query_row("SELECT raison_sociale, siret FROM societe WHERE id = 1", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let maintenant: String = conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now')", [], |r| r.get(0))?;
    let manifeste = json!({
        "format": FORMAT,
        "societe": { "raisonSociale": raison, "siret": siret },
        "du": du,
        "au": au,
        "genereeLe": maintenant,
        "version": scellement::version(),
        "build": scellement::build(),
        "cle": cle.publique,
        "journal": {
            "enregistrements": journal.len(),
            "premier": journal.first().map(|e| json!({ "numero": e.numero, "precedente": e.precedente, "empreinte": e.empreinte })),
            "dernier": journal.last().map(|e| json!({ "numero": e.numero, "empreinte": e.empreinte })),
        },
        "fichiers": fichiers.iter().map(|(nom, octets)| json!({ "nom": nom, "sha256": empreinte(octets), "taille": octets.len() })).collect::<Vec<_>>(),
    });
    let manifeste_octets = serde_json::to_vec_pretty(&manifeste).unwrap_or_default();
    let empreinte_manifeste = empreinte(&manifeste_octets);
    let signature = cle.signer(empreinte_manifeste.as_bytes());

    fs::create_dir_all(dossier).map_err(|e| erreur_fichier(dossier, e))?;
    let chemin = dossier.join(format!("archive-fiscale-{du}-{au}.zip"));
    let chemin = if chemin.exists() { dossier.join(format!("archive-fiscale-{du}-{au}-{}.zip", maintenant.replace([':', '-'], "").replace('T', "-").trim_end_matches('Z'))) } else { chemin };
    {
        let f = fs::File::create(&chemin).map_err(|e| erreur_fichier(&chemin, e))?;
        let mut zip = zip::ZipWriter::new(f);
        let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut ecrire = |nom: &str, octets: &[u8]| -> Resultat<()> {
            zip.start_file(nom, options).map_err(|e| erreur_fichier(&chemin, e))?;
            zip.write_all(octets).map_err(|e| erreur_fichier(&chemin, e))
        };
        for (nom, octets) in &fichiers {
            ecrire(nom, octets)?;
        }
        ecrire("manifeste.json", &manifeste_octets)?;
        ecrire("manifeste.sig", signature.as_bytes())?;
        zip.finish().map_err(|e| erreur_fichier(&chemin, e))?;
    }
    let octets = fs::read(&chemin).map_err(|e| erreur_fichier(&chemin, e))?;
    let sha = empreinte(&octets);
    let nom = chemin.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    scellement::sceller(
        conn,
        "archive",
        None,
        json!({ "du": du, "au": au, "fichier": nom, "sha256": sha, "manifeste": empreinte_manifeste, "enregistrements": journal.len() }),
    )?;
    // Option : la génération de l'archive horodatée chez des tiers (étape F7).
    super::horodatage::planifier_tete(conn)?;
    conn.execute(
        "INSERT INTO archives_fiscales (du, au, fichier, chemin, sha256, enregistrements) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![du, au, nom, chemin.to_string_lossy(), sha, journal.len() as i64],
    )?;
    let id = conn.last_insert_rowid();
    Ok(lister(conn)?.into_iter().find(|a| a.id == id).ok_or_else(|| AppError::base(tr!("Archive introuvable.")))?)
}

pub fn lister(conn: &Connection) -> Resultat<Vec<ArchiveFiscale>> {
    Ok(conn
        .prepare("SELECT id, du, au, fichier, chemin, sha256, enregistrements, creee_le FROM archives_fiscales ORDER BY du DESC, id DESC")?
        .query_map([], |r| {
            Ok(ArchiveFiscale {
                id: r.get(0)?,
                du: r.get(1)?,
                au: r.get(2)?,
                fichier: r.get(3)?,
                chemin: r.get(4)?,
                sha256: r.get(5)?,
                enregistrements: r.get(6)?,
                creee_le: r.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RapportArchive {
    pub ok: bool,
    pub du: Option<String>,
    pub au: Option<String>,
    pub societe: Option<String>,
    pub enregistrements: i64,
    pub fichiers: i64,
    pub anomalies: Vec<String>,
}

/// Vérifie une archive sans la base : signature du manifeste, empreinte de chaque fichier,
/// chaîne et signatures des enregistrements du journal.
pub fn verifier(chemin: &Path) -> Resultat<RapportArchive> {
    let f = fs::File::open(chemin).map_err(|e| erreur_fichier(chemin, e))?;
    let mut zip = zip::ZipArchive::new(f).map_err(|_| AppError::validation("fichier", tr!("Ce fichier n'est pas une archive fiscale lisible.")))?;
    let mut lire = |nom: &str| -> Option<Vec<u8>> {
        let mut entree = zip.by_name(nom).ok()?;
        let mut octets = Vec::new();
        entree.read_to_end(&mut octets).ok()?;
        Some(octets)
    };
    let mut r = RapportArchive::default();
    let (Some(manifeste_octets), Some(signature)) = (lire("manifeste.json"), lire("manifeste.sig")) else {
        return Err(AppError::validation("fichier", tr!("Ce fichier n'est pas une archive fiscale lisible.")));
    };
    let manifeste: Value = serde_json::from_slice(&manifeste_octets).unwrap_or_default();
    r.du = manifeste["du"].as_str().map(String::from);
    r.au = manifeste["au"].as_str().map(String::from);
    r.societe = manifeste["societe"]["raisonSociale"].as_str().map(String::from);
    let cle = manifeste["cle"].as_str().unwrap_or("");
    if !signature_valide(cle, empreinte(&manifeste_octets).as_bytes(), String::from_utf8_lossy(&signature).trim()) {
        r.anomalies.push(tr!("Le manifeste n'est pas signé par la clé qu'il déclare : l'archive a été modifiée."));
    }
    for f in manifeste["fichiers"].as_array().into_iter().flatten() {
        let nom = f["nom"].as_str().unwrap_or("");
        r.fichiers += 1;
        match lire(nom) {
            Some(o) if empreinte(&o) == f["sha256"].as_str().unwrap_or("") => {}
            Some(_) => r.anomalies.push(tr!("{fichier} : modifié depuis la génération de l'archive.", fichier = nom)),
            None => r.anomalies.push(tr!("{fichier} : manquant.", fichier = nom)),
        }
    }
    let journal = String::from_utf8(lire("journal.jsonl").unwrap_or_default()).unwrap_or_default();
    let mut precedente: Option<String> = None;
    let mut empreintes: BTreeMap<i64, String> = BTreeMap::new();
    for ligne in journal.lines().filter(|l| !l.trim().is_empty()) {
        let v: Value = serde_json::from_str(ligne).unwrap_or_default();
        r.enregistrements += 1;
        let numero = v["numero"].as_i64().unwrap_or(0);
        let mut sans = v.clone();
        let (empreinte_lue, signature_lue) = (v["empreinte"].as_str().unwrap_or("").to_string(), v["signature"].as_str().unwrap_or("").to_string());
        if let Some(o) = sans.as_object_mut() {
            o.remove("empreinte");
            o.remove("signature");
        }
        if empreinte(canonique(&sans).as_bytes()) != empreinte_lue {
            r.anomalies.push(tr!("Enregistrement {numero} : son contenu ne correspond plus à son empreinte.", numero = numero));
        }
        if !signature_valide(v["cle"].as_str().unwrap_or(""), empreinte_lue.as_bytes(), &signature_lue) {
            r.anomalies.push(tr!("Enregistrement {numero} : signature invalide.", numero = numero));
        }
        if let Some(p) = &precedente
            && v["precedente"].as_str() != Some(p.as_str())
        {
            r.anomalies.push(tr!("Enregistrement {numero} : il ne suit pas l'enregistrement précédent.", numero = numero));
        }
        empreintes.insert(numero, empreinte_lue.clone());
        precedente = Some(empreinte_lue);
    }
    // Horodatages chez des tiers : chaque jeton porte sur l'empreinte de son enregistrement.
    if let Some(liste) = lire("horodatages.json").and_then(|o| serde_json::from_slice::<Vec<Value>>(&o).ok()) {
        for h in liste {
            let (fichier, numero, attendue) = (h["fichier"].as_str().unwrap_or(""), h["numero"].as_i64().unwrap_or(0), h["empreinte"].as_str().unwrap_or(""));
            let jeton = lire(fichier).unwrap_or_default();
            if !super::horodatage::jeton_porte_sur(h["service"].as_str().unwrap_or(""), &jeton, attendue) {
                r.anomalies.push(tr!("{fichier} : le jeton d'horodatage ne porte pas sur l'empreinte annoncée.", fichier = fichier));
            } else if empreintes.get(&numero).is_some_and(|e| e != attendue) {
                r.anomalies.push(tr!("Enregistrement {numero} : il n'est plus celui qu'un tiers a horodaté.", numero = numero));
            }
        }
    }
    r.ok = r.anomalies.is_empty();
    Ok(r)
}
