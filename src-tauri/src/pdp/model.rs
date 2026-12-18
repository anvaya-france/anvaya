//! Modèles de données et correspondance des statuts officiels du cycle de vie
//! de la facturation électronique française (AFNOR XP Z12-012 / Super PDP).

use serde::{Deserialize, Serialize};

use crate::i18n::{Langue, langue_interface};
use crate::tr;

pub const FOURNISSEUR_SUPERPDP: &str = "superpdp";

/// Informations société retournées par `GET /v1.beta/companies/me` et mises en cache dans les préférences.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InfosSocietePdp {
    pub id: i64,
    pub nom_legal: String,
    pub nom_commercial: Option<String>,
    pub siren: String,
    pub referentiel: String,
    /// `"sandbox"` ou `"production"`.
    pub environnement: String,
    pub pays: String,
    pub verifie_le: String,
}

/// Préférences PDP renvoyées au frontend (le secret n'est jamais exposé).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParametresPdp {
    pub fournisseur: String,
    pub client_id: Option<String>,
    pub secret_enregistre: bool,
    pub configure: bool,
    pub desactiver_precontrole: bool,
    pub societe: Option<InfosSocietePdp>,
    /// SIREN de la société configurée dans Préférences › Société (9 chiffres), pour comparaison.
    pub siren_local: Option<String>,
}

/// Saisie depuis Préférences › Facture électronique.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieParametresPdp {
    pub client_id: Option<String>,
    /// `Some(s)` non vide met à jour le secret dans le coffre Windows ; `None` conserve l'existant.
    pub client_secret: Option<String>,
    #[serde(default)]
    pub desactiver_precontrole: bool,
}

/// Résultat du bouton « Tester la connexion » dans Préférences › Facture électronique.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultatTestPdp {
    pub societe: InfosSocietePdp,
    pub siren_local: Option<String>,
    pub siren_concordant: bool,
    pub avertissement: Option<String>,
}

/// Entrée active ou inactive de l'annuaire français des entreprises (`GET /v1.beta/french_directory/entries`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntreeAnnuairePdp {
    pub identifiant: String,
    pub actif: bool,
    pub raison_sociale: Option<String>,
    pub code_postal: Option<String>,
    pub ville: Option<String>,
}

/// Résultat de la vérification de l'acheteur dans l'annuaire français.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultatAnnuairePdp {
    pub siren: String,
    pub adresse_attendue: String,
    pub trouve: bool,
    pub actif: bool,
    pub entrees: Vec<EntreeAnnuairePdp>,
}

/// Une anomalie ou un avertissement remonté par le validateur Schematron Super PDP.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnomalieValidationPdp {
    pub validateur: String,
    pub code: Option<String>,
    pub message: String,
    pub emplacement: Option<String>,
}

/// Résultat de `POST /v1.beta/validation_reports`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RapportValidationPdp {
    pub valide: bool,
    pub format: String,
    pub profil: String,
    pub duree_ms: i64,
    pub controles_effectues: i64,
    pub erreur: Option<String>,
    pub anomalies: Vec<AnomalieValidationPdp>,
}

/// Un événement de cycle de vie retourné par Super PDP (`invoice_events`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EvenementPdp {
    pub id: i64,
    pub code: String,
    pub libelle: String,
    pub categorie: String,
    pub texte_brut: String,
    pub date: String,
    pub motif: Option<String>,
    pub notes: Vec<String>,
}

/// Une transmission PDP enregistrée dans `transmissions_pdp`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransmissionPdp {
    pub id: i64,
    pub document_id: i64,
    pub fichier_id: Option<i64>,
    pub fournisseur: String,
    pub environnement: String,
    pub identifiant_pdp: Option<String>,
    pub reference_externe: Option<String>,
    pub regle_traitement: Option<String>,
    pub statut_code: String,
    pub statut_libelle: String,
    pub statut_categorie: String,
    pub evenements: Vec<EvenementPdp>,
    pub erreur: Option<String>,
    pub envoye_le: String,
    pub mis_a_jour_le: String,
}

/// Contexte préparé pour la boîte d'envoi électronique d'une facture ou d'un avoir.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparationEnvoiPdp {
    pub document_id: i64,
    pub numero: String,
    pub client_nom: String,
    pub client_siret: Option<String>,
    pub client_siren: Option<String>,
    pub adresse_acheteur: Option<String>,
    pub vendeur_siren: Option<String>,
    pub fichier_nom: String,
    pub fichier_taille: i64,
    pub facturx_present: bool,
    pub configure: bool,
    pub environnement: Option<String>,
    pub societe_pdp: Option<String>,
    pub desactiver_precontrole: bool,
    pub deja_transmis: bool,
    pub derniere_transmission: Option<TransmissionPdp>,
    pub avertissements: Vec<String>,
}

/// Extrait les 9 premiers chiffres (SIREN) d'un SIRET ou SIREN saisi.
pub fn extraire_siren(siret: Option<&str>) -> Option<String> {
    let chiffres: String = siret?.chars().filter(char::is_ascii_digit).collect();
    (chiffres.len() >= 9).then(|| chiffres[..9].to_string())
}

/// Catégorie visuelle (`en_cours`, `succes`, `avertissement`, `erreur`) correspondant à un code de
/// statut Super PDP / AFNOR XP Z12-012.
pub fn categorie_statut(code: &str) -> &'static str {
    match code {
        "api:accepted" | "fr:205" | "fr:206" | "fr:211" | "fr:212" => "succes",
        "api:invalid" | "api:rejected" | "fr:210" | "fr:213" | "fr:501" | "local:erreur" => "erreur",
        "fr:207" | "fr:208" => "avertissement",
        other if other.starts_with("ppf:") => {
            if other.ends_with("-ack-error") || other.ends_with("-rejected") {
                "erreur"
            } else if other.ends_with("-response-ok") || other.ends_with("-ack") {
                "succes"
            } else {
                "en_cours"
            }
        }
        _ => "en_cours",
    }
}

/// Libellé d'un code de statut dans `langue`.
fn libelle_statut_en(langue: Langue, code: &str) -> String {
    match code {
        // Codes internes Super PDP (api:*)
        "api:uploaded" => tr!(langue, sens = "accord avec « facture »"; "Déposée sur le PDP"),
        "api:validated" => tr!(langue, sens = "accord avec « facture »"; "Validée par le PDP"),
        "api:sent" => tr!(langue, sens = "accord avec « facture »"; "Transmise au réseau"),
        "api:received" => tr!(langue, sens = "accord avec « facture »"; "Reçue"),
        "api:acknowledged" => tr!(langue; "Accusé de réception"),
        "api:accepted" => tr!(langue, sens = "accord avec « facture »"; "Acceptée"),
        "api:invalid" => tr!(langue, sens = "accord avec « facture »"; "Invalide (règles métier)"),
        "api:rejected" => tr!(langue, sens = "accord avec « facture »"; "Rejetée par le réseau"),
        // Codes officiels français (fr:*)
        "fr:200" => tr!(langue, sens = "accord avec « facture »"; "Déposée"),
        "fr:201" => tr!(langue, sens = "accord avec « facture »"; "Émise"),
        "fr:202" => tr!(langue, sens = "accord avec « facture »"; "Reçue"),
        "fr:203" => tr!(langue, sens = "accord avec « facture »"; "Mise à disposition"),
        "fr:204" => tr!(langue, sens = "accord avec « facture »"; "Prise en charge"),
        "fr:205" => tr!(langue, sens = "accord avec « facture »"; "Approuvée"),
        "fr:206" => tr!(langue, sens = "accord avec « facture »"; "Approuvée partiellement"),
        "fr:207" => tr!(langue; "En litige"),
        "fr:208" => tr!(langue, sens = "accord avec « facture »"; "Suspendue"),
        "fr:209" => tr!(langue, sens = "accord avec « facture »"; "Complétée"),
        "fr:210" => tr!(langue, sens = "accord avec « facture »"; "Refusée"),
        "fr:211" => tr!(langue; "Paiement transmis"),
        "fr:212" => tr!(langue, sens = "accord avec « facture »"; "Encaissée"),
        "fr:213" => tr!(langue, sens = "accord avec « facture »"; "Rejetée"),
        "fr:501" => tr!(langue, sens = "accord avec « facture »"; "Irrecevable"),
        // Échec local avant dépôt
        "local:erreur" => tr!(langue; "Échec de l'envoi"),
        other => {
            if other.starts_with("ppf:") {
                match categorie_statut(other) {
                    "erreur" => tr!(langue, sens = "accord avec « facture »"; "Rejetée par le PPF"),
                    "succes" => tr!(langue, sens = "accord avec « facture »"; "Confirmée par le PPF"),
                    _ => tr!(langue; "Flux PPF en cours"),
                }
            } else {
                tr!(langue; "Statut PDP")
            }
        }
    }
}

/// Libellé (dans la langue de l'interface) et catégorie visuelle (`en_cours`, `succes`,
/// `avertissement`, `erreur`) correspondant à un code de statut Super PDP / AFNOR XP Z12-012.
/// Le libellé affiché se calcule toujours depuis le code, à la lecture.
pub fn info_statut(code: &str) -> (String, &'static str) {
    (libelle_statut_en(langue_interface(), code), categorie_statut(code))
}

/// Libellé français d'un code de statut, enregistré en base (`statut_libelle`, `evenements_json`)
/// comme donnée : il ne sert jamais à l'affichage, recalculé depuis le code par `info_statut`.
pub fn libelle_statut_enregistre(code: &str) -> String {
    libelle_statut_en(Langue::Fr, code)
}

/// Remplace le libellé enregistré de chaque événement par celui de son code, dans la langue de
/// l'interface (à la lecture, avant de rendre les événements au front).
pub fn traduire_libelles(evenements: &mut [EvenementPdp]) {
    for e in evenements {
        e.libelle = info_statut(&e.code).0;
    }
}

/// Sélectionne le statut principal à afficher sur la facture parmi une liste chronologique d'événements.
/// Privilégie les statuts métier `fr:*` et `api:*` par rapport aux accusés techniques `ppf:*`
/// (sauf si un événement `ppf:*` signale un rejet).
pub fn statut_principal(evenements: &[EvenementPdp]) -> (String, String) {
    if evenements.is_empty() {
        return ("api:uploaded".to_string(), libelle_statut_enregistre("api:uploaded"));
    }
    // Dernier événement métier (fr:* ou api:*) ou erreur PPF.
    if let Some(ev) = evenements.iter().rev().find(|e| {
        e.code.starts_with("fr:")
            || e.code.starts_with("api:")
            || e.categorie == "erreur"
    }) {
        return (ev.code.clone(), ev.libelle.clone());
    }
    let dernier = evenements.last().expect("non vide");
    (dernier.code.clone(), dernier.libelle.clone())
}
