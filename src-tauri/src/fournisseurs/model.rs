use serde::{Deserialize, Serialize};

use crate::i18n::Langue;
use crate::tiers::adresses::Adresse;
use crate::tiers::contacts::Contact;
use crate::tiers::LibellesTiers;

/// Données saisies dans le formulaire fournisseur (création ou modification).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieFournisseur {
    /// Pays d'établissement (code ISO) ; absent : la France. Il décide des champs d'identité.
    pub pays: Option<String>,
    pub raison_sociale: Option<String>,
    pub forme_juridique: Option<String>,
    pub siret: Option<String>,
    /// Numéro d'identification de l'entreprise hors de France (CUI, numéro BCE…).
    pub identifiant_entreprise: Option<String>,
    pub tva_intracom: Option<String>,

    pub email: Option<String>,
    pub telephone: Option<String>,
    pub mobile: Option<String>,
    pub site_web: Option<String>,
    pub adresse: Option<Adresse>,
    #[serde(default)]
    pub autres_adresses: Vec<Adresse>,
    #[serde(default)]
    pub contacts: Vec<Contact>,

    pub condition_paiement_id: Option<i64>,
    pub categorie_comptable_id: Option<i64>,
    pub compte_collectif: Option<String>,
    /// Compte de charge proposé pour les achats (classe 6, ou 2 pour les immobilisations).
    pub compte_charge: Option<String>,
    pub iban: Option<String>,
    pub bic: Option<String>,
    /// Le fournisseur a opté pour la TVA sur les débits : la TVA de ses services se déduit à la
    /// facture (comptabilité, phase 10).
    #[serde(default)]
    pub tva_sur_debits: bool,

    pub conditions_port: Option<String>,
    pub notre_numero_client: Option<String>,
    pub notes: Option<String>,
    /// Langue des demandes de prix, commandes et e-mails envoyés au fournisseur (français si absente).
    #[serde(default)]
    pub langue: Langue,
}

/// Ligne de la liste des fournisseurs.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FournisseurResume {
    pub id: i64,
    pub code: String,
    pub raison_sociale: String,
    pub contact_principal: Option<String>,
    pub email: Option<String>,
    pub telephone: Option<String>,
    pub ville: Option<String>,
    /// Pays d'établissement (code ISO).
    pub pays: String,
    pub categorie: Option<String>,
    pub cree_le: String,
    pub archive: bool,
}

/// Fiche complète d'un fournisseur.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FournisseurDetail {
    pub id: i64,
    pub code: String,
    pub raison_sociale: String,
    /// Pays d'établissement (code ISO ; un nom non reconnu, saisi avant les codes, reste tel quel).
    pub pays: String,
    pub forme_juridique: Option<String>,
    pub siret: Option<String>,
    pub identifiant_entreprise: Option<String>,
    pub tva_intracom: Option<String>,
    pub email: Option<String>,
    pub telephone: Option<String>,
    pub mobile: Option<String>,
    pub site_web: Option<String>,
    pub adresse: Option<Adresse>,
    pub autres_adresses: Vec<Adresse>,
    pub contacts: Vec<Contact>,
    pub condition_paiement_id: Option<i64>,
    pub categorie_comptable_id: Option<i64>,
    pub compte_collectif: String,
    pub compte_charge: Option<String>,
    pub iban: Option<String>,
    pub bic: Option<String>,
    pub tva_sur_debits: bool,
    pub conditions_port: Option<String>,
    pub notre_numero_client: Option<String>,
    pub notes: Option<String>,
    pub langue: Langue,
    pub archive: bool,
    pub cree_le: String,
    pub modifie_le: String,
    pub libelles: LibellesTiers,
}
