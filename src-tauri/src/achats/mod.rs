//! Documents d'achat (phase 7, docs/achats.md) : demandes de prix et commandes fournisseurs
//! (7A), bons de réception et reste à recevoir (7B), factures et avoirs fournisseurs (7C),
//! paiements et virements SEPA (7D).
//!
//! Un moteur commun (en-tête + lignes, totaux par `commun::calcul`, états), dans les mêmes
//! tables pour les cinq types (migration 0028), comme les ventes.

pub mod commands;
pub mod envoi;
pub mod etats;
pub mod factures;
pub mod impression;
pub mod model;
pub mod paiements;
pub mod repo;
pub mod sepa;
pub mod suivi;
pub mod transferts;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use crate::commun::saisie::texte_sql;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypeAchat {
    DemandePrix,
    #[default]
    CommandeFournisseur,
    BonReception,
    FactureFournisseur,
    AvoirFournisseur,
}

impl TypeAchat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DemandePrix => "demande_prix",
            Self::CommandeFournisseur => "commande_fournisseur",
            Self::BonReception => "bon_reception",
            Self::FactureFournisseur => "facture_fournisseur",
            Self::AvoirFournisseur => "avoir_fournisseur",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "demande_prix" => Self::DemandePrix,
            "commande_fournisseur" => Self::CommandeFournisseur,
            "bon_reception" => Self::BonReception,
            "facture_fournisseur" => Self::FactureFournisseur,
            "avoir_fournisseur" => Self::AvoirFournisseur,
            _ => return None,
        })
    }

    /// « Demande de prix », « Commande fournisseur »…
    pub fn libelle(self) -> &'static str {
        match self {
            Self::DemandePrix => "Demande de prix",
            Self::CommandeFournisseur => "Commande fournisseur",
            Self::BonReception => "Bon de réception",
            Self::FactureFournisseur => "Facture fournisseur",
            Self::AvoirFournisseur => "Avoir fournisseur",
        }
    }

    pub fn avec_article(self) -> &'static str {
        match self {
            Self::DemandePrix => "cette demande de prix",
            Self::CommandeFournisseur => "cette commande",
            Self::BonReception => "ce bon de réception",
            Self::FactureFournisseur => "cette facture",
            Self::AvoirFournisseur => "cet avoir",
        }
    }

    /// Numérotés à la création (les factures et avoirs le sont à l'enregistrement, étape 7C).
    pub fn numerote_a_la_creation(self) -> bool {
        matches!(self, Self::DemandePrix | Self::CommandeFournisseur | Self::BonReception)
    }

    /// Le prix figure sur le document imprimé (pas sur une demande de prix ni un bon de réception).
    pub fn avec_prix(self) -> bool {
        !matches!(self, Self::DemandePrix | Self::BonReception)
    }
}
texte_sql!(TypeAchat);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EtatAchat {
    Brouillon,
    Envoyee,
    Acceptee,
    Refusee,
    Cloturee,
    Annulee,
    Valide,
    Enregistree,
}

impl EtatAchat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Brouillon => "brouillon",
            Self::Envoyee => "envoyee",
            Self::Acceptee => "acceptee",
            Self::Refusee => "refusee",
            Self::Cloturee => "cloturee",
            Self::Annulee => "annulee",
            Self::Valide => "valide",
            Self::Enregistree => "enregistree",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "brouillon" => Self::Brouillon,
            "envoyee" => Self::Envoyee,
            "acceptee" => Self::Acceptee,
            "refusee" => Self::Refusee,
            "cloturee" => Self::Cloturee,
            "annulee" => Self::Annulee,
            "valide" => Self::Valide,
            "enregistree" => Self::Enregistree,
            _ => return None,
        })
    }
}
texte_sql!(EtatAchat);

/// Ce qu'on peut faire d'un document d'achat (boutons de la fiche).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionAchat {
    Modifier,
    Supprimer,
    Dupliquer,
    /// Marquer comme envoyé au fournisseur (sans email).
    MarquerEnvoyee,
    /// Repasser en brouillon pour le modifier.
    Rouvrir,
    /// Demande de prix acceptée : la commande est créée.
    Accepter,
    Refuser,
    Cloturer,
    Annuler,
    EnvoyerEmail,
    /// Commande envoyée : créer une réception de ce qui reste à recevoir (7B).
    Receptionner,
    /// Réception en brouillon : la valider (les quantités comptent comme reçues).
    Valider,
    /// Réception validée ou commande : créer la facture fournisseur de ce qui n'est pas facturé (7C).
    Facturer,
    /// Facture ou avoir fournisseur en brouillon : l'enregistrer (notre numéro, comptes figés).
    Enregistrer,
    /// Facture fournisseur enregistrée : créer un avoir à partir de ses lignes.
    CreerAvoir,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LieuLivraison {
    /// À l'adresse de l'entreprise (par défaut).
    #[default]
    Entreprise,
    /// Sur le chantier du client (adresse du devis ou de la commande client).
    Chantier,
    Autre,
}

impl LieuLivraison {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Entreprise => "entreprise",
            Self::Chantier => "chantier",
            Self::Autre => "autre",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "entreprise" => Self::Entreprise,
            "chantier" => Self::Chantier,
            "autre" => Self::Autre,
            _ => return None,
        })
    }
}
texte_sql!(LieuLivraison);
