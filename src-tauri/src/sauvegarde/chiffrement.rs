//! Chiffrement Zéro-Connaissance des sauvegardes au format ouvert `age` (`age-encryption.org/v1`).
//!
//! - Standard open source (ChaCha20-Poly1305 authentifié AEAD + scrypt), déchiffrable même en dehors
//!   d'anvaya avec les outils libres `age` / `rage`.
//! - Chiffrement et déchiffrement en streaming (faible empreinte mémoire, adapté aux grosses bases).

use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::Path;

use age::secrecy::SecretString;

use crate::error::{AppError, Resultat};

pub const EXTENSION_CHIFFREE: &str = ".sqlite.age";
pub const LONGUEUR_MIN_PHRASE: usize = 12;
const ENTETE_AGE: &[u8] = b"age-encryption.org/v1\n";
const ALPHABET_CLE: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// Indique si le nom de fichier correspond à une sauvegarde chiffrée `age`.
pub fn est_nom_chiffre(nom: &str) -> bool {
    nom.to_ascii_lowercase().ends_with(".age")
}

/// Vérifie la présence de l'en-tête magique `age` au début d'un fichier.
pub fn est_fichier_chiffre(chemin: &Path) -> Resultat<bool> {
    let mut f = File::open(chemin)
        .map_err(|e| AppError::base(crate::tr!("Lecture du fichier de sauvegarde impossible : {erreur}", erreur = e)))?;
    let mut debut = [0u8; 22];
    let n = f
        .read(&mut debut)
        .map_err(|e| AppError::base(crate::tr!("Lecture de l'en-tête du fichier impossible : {erreur}", erreur = e)))?;
    Ok(n == ENTETE_AGE.len() && &debut == ENTETE_AGE)
}

/// Valide une phrase secrète / clé de récupération (minimum 12 caractères).
pub fn valider_phrase(phrase: &str) -> Resultat<String> {
    let propre = phrase.trim();
    if propre.chars().count() < LONGUEUR_MIN_PHRASE {
        return Err(AppError::validation(
            "chiffrement",
            crate::tr!(
                "La phrase secrète doit contenir au moins {nombre} caractères (ou utilisez le bouton « Générer une clé »).",
                nombre = LONGUEUR_MIN_PHRASE
            ),
        ));
    }
    Ok(propre.to_string())
}

/// Génère une clé de récupération lisible à haute entropie (120 bits, 6 blocs de 4 caractères).
pub fn generer_cle_recuperation() -> Resultat<String> {
    let mut octets = [0u8; 24];
    getrandom::fill(&mut octets)
        .map_err(|e| AppError::base(crate::tr!("Génération aléatoire impossible : {erreur}", erreur = e)))?;
    let mut blocs = Vec::with_capacity(6);
    for chunk in octets.chunks(4) {
        let mut bloc = String::with_capacity(4);
        for &b in chunk {
            bloc.push(ALPHABET_CLE[(b as usize) % ALPHABET_CLE.len()] as char);
        }
        blocs.push(bloc);
    }
    Ok(format!("ANVAYA-{}", blocs.join("-")))
}

/// Chiffre `source` vers `destination` au format binaire standard `age` (streaming AEAD).
pub fn chiffrer_fichier(source: &Path, destination: &Path, phrase: &str) -> Resultat<()> {
    let secret = valider_phrase(phrase)?;
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| AppError::base(crate::tr!("Création du dossier temporaire impossible : {erreur}", erreur = e)))?;
    }

    let entree = File::open(source)
        .map_err(|e| AppError::base(crate::tr!("Ouverture de la copie locale à chiffrer impossible : {erreur}", erreur = e)))?;
    let sortie = File::create(destination)
        .map_err(|e| AppError::base(crate::tr!("Création du fichier chiffré impossible : {erreur}", erreur = e)))?;

    let mut lecteur = BufReader::new(entree);
    let mut ecrivain_fichier = BufWriter::new(sortie);

    let encryptor = age::Encryptor::with_user_passphrase(SecretString::from(secret));
    let mut flux = encryptor
        .wrap_output(&mut ecrivain_fichier)
        .map_err(|e| AppError::base(crate::tr!("Initialisation du chiffrement impossible : {erreur}", erreur = e)))?;

    io::copy(&mut lecteur, &mut flux)
        .map_err(|e| AppError::base(crate::tr!("Erreur pendant le chiffrement de la sauvegarde : {erreur}", erreur = e)))?;

    flux.finish()
        .map_err(|e| AppError::base(crate::tr!("Finalisation du chiffrement impossible : {erreur}", erreur = e)))?;
    ecrivain_fichier
        .flush()
        .map_err(|e| AppError::base(crate::tr!("Écriture du fichier chiffré impossible : {erreur}", erreur = e)))?;
    Ok(())
}

/// Déchiffre `source` (format `age`) vers `destination`.
/// Renvoie une erreur de validation sur le champ `chiffrement` si la phrase est mauvaise ou le fichier altéré.
pub fn dechiffrer_fichier(source: &Path, destination: &Path, phrase: &str) -> Resultat<()> {
    let propre = phrase.trim();
    if propre.is_empty() {
        return Err(AppError::validation(
            "chiffrement",
            crate::tr!("Cette sauvegarde est chiffrée : saisissez votre phrase secrète ou clé de récupération pour la restaurer."),
        ));
    }
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| AppError::base(crate::tr!("Création du dossier temporaire impossible : {erreur}", erreur = e)))?;
    }

    let entree = File::open(source)
        .map_err(|e| AppError::base(crate::tr!("Ouverture de la sauvegarde chiffrée impossible : {erreur}", erreur = e)))?;
    let lecteur_buf = BufReader::new(entree);

    let decryptor = age::Decryptor::new(lecteur_buf).map_err(|_| {
        AppError::validation(
            "chiffrement",
            crate::tr!("Ce fichier chiffré est invalide ou endommagé."),
        )
    })?;

    let identite = age::scrypt::Identity::new(SecretString::from(propre.to_string()));
    let mut flux = decryptor
        .decrypt(std::iter::once(&identite as &dyn age::Identity))
        .map_err(|_| {
            AppError::validation(
                "chiffrement",
                crate::tr!("Phrase secrète incorrecte : impossible de déchiffrer cette sauvegarde."),
            )
        })?;

    let sortie = File::create(destination)
        .map_err(|e| AppError::base(crate::tr!("Création du fichier déchiffré impossible : {erreur}", erreur = e)))?;
    let mut ecrivain = BufWriter::new(sortie);

    if let Err(_) = io::copy(&mut flux, &mut ecrivain) {
        let _ = fs::remove_file(destination);
        return Err(AppError::validation(
            "chiffrement",
            crate::tr!("Impossible de déchiffrer la sauvegarde : fichier corrompu ou phrase secrète incorrecte."),
        ));
    }
    ecrivain
        .flush()
        .map_err(|e| AppError::base(crate::tr!("Écriture du fichier déchiffré impossible : {erreur}", erreur = e)))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::sauvegarde::{sauvegarder_vers, verifier_sauvegarde};

    #[test]
    fn chiffre_et_dechiffre_une_base_sqlite_sans_fuite_en_clair() {
        let dir = std::env::temp_dir().join(format!("anvaya-crypto-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let base = dir.join("anvaya.db");
        let conn = db::ouvrir(&base).unwrap();
        conn.execute(
            "INSERT INTO clients (code, type, nom, compte_collectif) VALUES ('CLI-SECRET', 'particulier', 'Entreprise Confidentielle XYZ', '411')",
            [],
        )
        .unwrap();

        let copie = dir.join("copie.sqlite");
        sauvegarder_vers(&conn, &copie).unwrap();

        let cle = generer_cle_recuperation().unwrap();
        assert!(cle.starts_with("ANVAYA-"));
        assert!(cle.len() >= 30);

        let chiffree = dir.join("copie.sqlite.age");
        chiffrer_fichier(&copie, &chiffree, &cle).unwrap();

        assert!(!est_fichier_chiffre(&copie).unwrap());
        assert!(est_fichier_chiffre(&chiffree).unwrap());
        assert!(est_nom_chiffre("anvaya-2026-12-13.sqlite.age"));
        assert!(!est_nom_chiffre("anvaya-2026-12-13.sqlite"));

        // Le fichier chiffré ne doit contenir ni l'en-tête SQLite ni les données métier en clair.
        let brut = fs::read(&chiffree).unwrap();
        assert!(!brut.windows(15).any(|w| w == b"SQLite format 3"));
        assert!(!brut.windows(29).any(|w| w == b"Entreprise Confidentielle XYZ"));

        // Mauvaise phrase → erreur claire sur le champ "chiffrement"
        let dechiffree = dir.join("restaurer.sqlite");
        let err = dechiffrer_fichier(&chiffree, &dechiffree, "mauvaise-phrase-secrete").unwrap_err();
        assert!(err.to_string().contains("Phrase secrète incorrecte"), "{err}");

        // Bonne phrase → fichier identique octet pour octet et base SQLite valide
        dechiffrer_fichier(&chiffree, &dechiffree, &cle).unwrap();
        assert_eq!(fs::read(&copie).unwrap(), fs::read(&dechiffree).unwrap());
        verifier_sauvegarde(&dechiffree).unwrap();

        // Fichier altéré → rejeté par AEAD
        let mut altere = fs::read(&chiffree).unwrap();
        let dernier = altere.len() - 1;
        altere[dernier] ^= 0xFF;
        let chemin_altere = dir.join("altere.sqlite.age");
        fs::write(&chemin_altere, &altere).unwrap();
        assert!(dechiffrer_fichier(&chemin_altere, &dechiffree, &cle).is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn refuse_une_phrase_trop_courte() {
        let err = valider_phrase("tropcourt").unwrap_err();
        assert!(err.to_string().contains("12 caractères"), "{err}");
    }
}
