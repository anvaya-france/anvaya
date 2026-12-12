//! Modèles de données et correspondance des statuts officiels du cycle de vie
//! de la facturation électronique française (AFNOR XP Z12-012 / Super PDP).

use serde::{Deserialize, Serialize};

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

/// Libellé français et catégorie visuelle (`en_cours`, `succes`, `avertissement`, `erreur`)
/// correspondant à un code de statut Super PDP / AFNOR XP Z12-012.
pub fn info_statut(code: &str) -> (&'static str, &'static str) {
    match code {
        // Codes internes Super PDP (api:*)
        "api:uploaded" => ("Déposée sur le PDP", "en_cours"),
        "api:validated" => ("Validée par le PDP", "en_cours"),
        "api:sent" => ("Transmise au réseau", "en_cours"),
        "api:received" => ("Reçue", "en_cours"),
        "api:acknowledged" => ("Accusé de réception", "en_cours"),
        "api:accepted" => ("Acceptée", "succes"),
        "api:invalid" => ("Invalide (règles métier)", "erreur"),
        "api:rejected" => ("Rejetée par le réseau", "erreur"),
        // Codes officiels français (fr:*)
        "fr:200" => ("Déposée", "en_cours"),
        "fr:201" => ("Émise", "en_cours"),
        "fr:202" => ("Reçue", "en_cours"),
        "fr:203" => ("Mise à disposition", "en_cours"),
        "fr:204" => ("Prise en charge", "en_cours"),
        "fr:205" => ("Approuvée", "succes"),
        "fr:206" => ("Approuvée partiellement", "succes"),
        "fr:207" => ("En litige", "avertissement"),
        "fr:208" => ("Suspendue", "avertissement"),
        "fr:209" => ("Complétée", "en_cours"),
        "fr:210" => ("Refusée", "erreur"),
        "fr:211" => ("Paiement transmis", "succes"),
        "fr:212" => ("Encaissée", "succes"),
        "fr:213" => ("Rejetée", "erreur"),
        "fr:501" => ("Irrecevable", "erreur"),
        // Échec local avant dépôt
        "local:erreur" => ("Échec de l'envoi", "erreur"),
        other => {
            if other.starts_with("ppf:") {
                if other.ends_with("-ack-error") || other.ends_with("-rejected") {
                    ("Rejetée par le PPF", "erreur")
                } else if other.ends_with("-response-ok") || other.ends_with("-ack") {
                    ("Confirmée par le PPF", "succes")
                } else {
                    ("Flux PPF en cours", "en_cours")
                }
            } else {
                ("Statut PDP", "en_cours")
            }
        }
    }
}

/// Sélectionne le statut principal à afficher sur la facture parmi une liste chronologique d'événements.
/// Privilégie les statuts métier `fr:*` et `api:*` par rapport aux accusés techniques `ppf:*`
/// (sauf si un événement `ppf:*` signale un rejet).
pub fn statut_principal(evenements: &[EvenementPdp]) -> (String, String) {
    if evenements.is_empty() {
        let (lib, _) = info_statut("api:uploaded");
        return ("api:uploaded".to_string(), lib.to_string());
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
