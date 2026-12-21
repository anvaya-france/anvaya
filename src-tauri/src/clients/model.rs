use serde::{Deserialize, Serialize};

use crate::catalogue::remises::RemiseClient;
use crate::commun::saisie::texte_sql;
use crate::i18n::Langue;
pub use crate::tiers::Civilite;
use crate::tiers::adresses::Adresse;
use crate::tiers::contacts::Contact;
use crate::tiers::LibellesTiers;

/// Les types de client gérés. Le type décide des champs obligatoires et autorisés.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypeClient {
    #[default]
    Particulier,
    Entreprise,
    Collectivite,
    Association,
    Copropriete,
}

impl TypeClient {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Particulier => "particulier",
            Self::Entreprise => "entreprise",
            Self::Collectivite => "collectivite",
            Self::Association => "association",
            Self::Copropriete => "copropriete",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "particulier" => Self::Particulier,
            "entreprise" => Self::Entreprise,
            "collectivite" => Self::Collectivite,
            "association" => Self::Association,
            "copropriete" => Self::Copropriete,
            _ => return None,
        })
    }
}
texte_sql!(TypeClient);

/// Données saisies dans le formulaire client (création ou modification).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieClient {
    #[serde(rename = "type", default)]
    pub type_client: TypeClient,

    // Particulier
    pub civilite: Option<Civilite>,
    pub nom: Option<String>,
    pub prenom: Option<String>,

    /// Pays d'établissement (code ISO) ; absent : la France. Il décide des champs d'identité.
    pub pays: Option<String>,

    // Personnes morales
    pub raison_sociale: Option<String>,
    pub forme_juridique: Option<String>,
    pub siret: Option<String>,
    /// Numéro d'identification de l'entreprise hors de France (CUI, numéro BCE…).
    pub identifiant_entreprise: Option<String>,
    pub tva_intracom: Option<String>,
    pub rna: Option<String>,
    pub code_service: Option<String>,
    pub immatriculation_copro: Option<String>,
    pub syndic: Option<String>,

    // Coordonnées
    pub email: Option<String>,
    pub telephone: Option<String>,
    pub mobile: Option<String>,
    pub site_web: Option<String>,
    pub adresse: Option<Adresse>,
    #[serde(default)]
    pub autres_adresses: Vec<Adresse>,
    #[serde(default)]
    pub contacts: Vec<Contact>,

    // Conditions commerciales
    pub taux_tva_id: Option<i64>,
    pub condition_paiement_id: Option<i64>,
    pub categorie_comptable_id: Option<i64>,
    pub tarif_id: Option<i64>,
    pub commercial_id: Option<i64>,
    /// Plafond d'encours, en centimes.
    pub encours_max: Option<i64>,
    /// Langue des devis, factures, relances et e-mails envoyés au client (français si absente).
    #[serde(default)]
    pub langue: Langue,

    // Comptabilité et banque
    pub compte_collectif: Option<String>,
    pub iban: Option<String>,
    pub bic: Option<String>,

    // Blocage
    #[serde(default)]
    pub bloque: bool,
    pub motif_blocage: Option<String>,
    pub alerte: Option<String>,

    pub notes: Option<String>,

    /// Remises sur le catalogue ; absent : inchangées.
    #[serde(default)]
    pub remises: Option<Vec<RemiseClient>>,
}

/// Ligne de la liste des clients.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientResume {
    pub id: i64,
    pub code: String,
    #[serde(rename = "type")]
    pub type_client: TypeClient,
    pub nom_affiche: String,
    pub contact_principal: Option<String>,
    pub email: Option<String>,
    pub telephone: Option<String>,
    pub ville: Option<String>,
    /// Pays d'établissement (code ISO).
    pub pays: String,
    pub categorie: Option<String>,
    pub commercial: Option<String>,
    pub encours_max: Option<i64>,
    pub bloque: bool,
    pub cree_le: String,
    pub archive: bool,
}

/// Fiche complète d'un client.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientDetail {
    pub id: i64,
    pub code: String,
    #[serde(rename = "type")]
    pub type_client: TypeClient,
    pub civilite: Option<Civilite>,
    pub nom: Option<String>,
    pub prenom: Option<String>,
    /// Pays d'établissement (code ISO ; un nom non reconnu, saisi avant les codes, reste tel quel).
    pub pays: String,
    pub raison_sociale: Option<String>,
    pub forme_juridique: Option<String>,
    pub siret: Option<String>,
    pub identifiant_entreprise: Option<String>,
    pub tva_intracom: Option<String>,
    pub rna: Option<String>,
    pub code_service: Option<String>,
    pub immatriculation_copro: Option<String>,
    pub syndic: Option<String>,
    pub email: Option<String>,
    pub telephone: Option<String>,
    pub mobile: Option<String>,
    pub site_web: Option<String>,
    pub adresse: Option<Adresse>,
    pub autres_adresses: Vec<Adresse>,
    pub contacts: Vec<Contact>,
    pub taux_tva_id: Option<i64>,
    pub condition_paiement_id: Option<i64>,
    pub categorie_comptable_id: Option<i64>,
    pub tarif_id: Option<i64>,
    pub commercial_id: Option<i64>,
    pub encours_max: Option<i64>,
    pub langue: Langue,
    pub compte_collectif: String,
    pub iban: Option<String>,
    pub bic: Option<String>,
    pub bloque: bool,
    pub motif_blocage: Option<String>,
    pub alerte: Option<String>,
    pub notes: Option<String>,
    pub remises: Vec<RemiseClient>,
    pub archive: bool,
    pub cree_le: String,
    pub modifie_le: String,
    pub nom_affiche: String,
    pub libelles: LibellesTiers,
}

/// Nom affiché d'un client : raison sociale, ou « [M. et Mme] Prénom Nom ».
pub fn nom_affiche(
    type_client: TypeClient,
    civilite: Option<Civilite>,
    nom: Option<&str>,
    prenom: Option<&str>,
    raison_sociale: Option<&str>,
) -> String {
    match type_client {
        TypeClient::Particulier => {
            let mut parties = Vec::new();
            // « M. et Mme Dupont » se lit mieux qu'un prénom seul pour un couple.
            if civilite == Some(Civilite::MonsieurEtMadame) {
                parties.push("M. et Mme"); // i18n-ignorer : donnée (civilité)
            }
            parties.extend(prenom);
            parties.extend(nom);
            parties.join(" ")
        }
        _ => raison_sociale.unwrap_or_default().to_string(),
    }
}
