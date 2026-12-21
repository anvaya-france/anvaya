//! Opérateur : qui enregistre. Un nom choisi dans anvaya (réglage du poste, commun aux sociétés,
//! dans le registre `societes.json` ; par défaut le compte Windows), le compte Windows et le
//! nom du poste. Ils sont notés dans chaque enregistrement scellé et au journal d'audit. Les
//! comptes avec mot de passe viendront avec les utilisateurs (phase 14).

use std::sync::RwLock;

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Operateur {
    /// Nom choisi dans anvaya.
    pub nom: String,
    /// Compte Windows de la session.
    pub compte: String,
    /// Nom de l'ordinateur.
    pub poste: String,
    /// Le nom a été choisi dans anvaya (sinon, c'est le compte Windows : anvaya le demande).
    pub choisi: bool,
}

static NOM: RwLock<Option<String>> = RwLock::new(None);

fn variable(noms: &[&str]) -> String {
    noms.iter()
        .find_map(|n| std::env::var(n).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()))
        .unwrap_or_else(|| "?".into()) // i18n-ignorer : valeur technique
}

pub fn compte_windows() -> String {
    variable(&["USERNAME", "USER", "LOGNAME"])
}

pub fn poste() -> String {
    variable(&["COMPUTERNAME", "HOSTNAME"])
}

/// Nom nettoyé : 60 caractères au plus ; vide, le compte Windows.
pub fn normaliser(nom: Option<&str>) -> Option<String> {
    nom.map(|n| n.trim().chars().take(60).collect::<String>()).filter(|n| !n.is_empty())
}

/// Nom choisi (vide : le compte Windows).
pub fn definir(nom: Option<&str>) {
    *NOM.write().unwrap_or_else(|e| e.into_inner()) = normaliser(nom);
}

pub fn actuel() -> Operateur {
    let compte = compte_windows();
    let choisi = NOM.read().unwrap_or_else(|e| e.into_inner()).clone();
    Operateur { choisi: choisi.is_some(), nom: choisi.unwrap_or_else(|| compte.clone()), compte, poste: poste() }
}
