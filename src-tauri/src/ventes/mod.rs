//! Documents de vente : devis, commandes clients, bons de livraison, factures et avoirs.
//!
//! Un moteur commun (en-tête + lignes, calcul des totaux, états, mentions) sert aux cinq
//! types, enregistrés dans les mêmes tables (migration 0007). Étape 4A : devis ; 4B : commandes
//! et bons de livraison (transferts, suivi des livraisons, reliquats) ; 4C : factures (acompte,
//! situation, solde, retenue de garantie, échéancier) et avoirs, émission et inaltérabilité.

pub mod commands;
pub mod controles;
pub mod echeancier;
pub mod emission;
pub mod etats;
pub mod facturation;
pub mod mentions;
pub mod model;
pub mod prix;
pub mod rattachement;
pub mod repo;
pub mod suivi;
pub mod tableau;
pub mod transferts;
pub mod validation;

#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod tests_configures;

use serde::{Deserialize, Serialize};

use crate::commun::saisie::texte_sql;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypeDocument {
    #[default]
    Devis,
    CommandeClient,
    BonLivraison,
    Facture,
    Avoir,
}

impl TypeDocument {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Devis => "devis",
            Self::CommandeClient => "commande_client",
            Self::BonLivraison => "bon_livraison",
            Self::Facture => "facture",
            Self::Avoir => "avoir",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "devis" => Self::Devis,
            "commande_client" => Self::CommandeClient,
            "bon_livraison" => Self::BonLivraison,
            "facture" => Self::Facture,
            "avoir" => Self::Avoir,
            _ => return None,
        })
    }

    /// Libellé avec article défini (« le devis », « la facture »), pour les messages.
    pub fn avec_article(self) -> &'static str {
        match self {
            Self::Devis => "ce devis",
            Self::CommandeClient => "cette commande",
            Self::BonLivraison => "ce bon de livraison",
            Self::Facture => "cette facture",
            Self::Avoir => "cet avoir",
        }
    }

    /// Nom féminin (« la commande », « la facture ») : accord des participes dans les messages.
    pub fn feminin(self) -> bool {
        matches!(self, Self::CommandeClient | Self::Facture)
    }

    /// Accorde un participe passé : « repris » → « reprise » pour une commande.
    pub fn accorder(self, participe: &str) -> String {
        if self.feminin() {
            format!("{participe}e")
        } else {
            participe.to_string()
        }
    }

    /// Le document porte-t-il des mentions légales (devis, factures, avoirs) ?
    pub fn a_des_mentions(self) -> bool {
        matches!(self, Self::Devis | Self::Facture | Self::Avoir)
    }

    pub fn etat_initial(self) -> Etat {
        match self {
            Self::Devis | Self::CommandeClient => Etat::EnCours,
            Self::BonLivraison | Self::Facture | Self::Avoir => Etat::Brouillon,
        }
    }

    /// Numéroté dès la création ; une facture ou un avoir l'est à l'émission.
    pub fn numerote_a_la_creation(self) -> bool {
        !matches!(self, Self::Facture | Self::Avoir)
    }
}
texte_sql!(TypeDocument);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Etat {
    /// Devis en préparation, commande en cours.
    EnCours,
    /// Devis envoyé, en attente de la réponse du client.
    EnAttente,
    Accepte,
    Refuse,
    Cloturee,
    Annulee,
    Brouillon,
    Valide,
    Emis,
}

impl Etat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::EnCours => "en_cours",
            Self::EnAttente => "en_attente",
            Self::Accepte => "accepte",
            Self::Refuse => "refuse",
            Self::Cloturee => "cloturee",
            Self::Annulee => "annulee",
            Self::Brouillon => "brouillon",
            Self::Valide => "valide",
            Self::Emis => "emis",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "en_cours" => Self::EnCours,
            "en_attente" => Self::EnAttente,
            "accepte" => Self::Accepte,
            "refuse" => Self::Refuse,
            "cloturee" => Self::Cloturee,
            "annulee" => Self::Annulee,
            "brouillon" => Self::Brouillon,
            "valide" => Self::Valide,
            "emis" => Self::Emis,
            _ => return None,
        })
    }
}
texte_sql!(Etat);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NatureFacture {
    #[default]
    Standard,
    Acompte,
    Situation,
    Solde,
}

impl NatureFacture {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Acompte => "acompte",
            Self::Situation => "situation",
            Self::Solde => "solde",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "standard" => Self::Standard,
            "acompte" => Self::Acompte,
            "situation" => Self::Situation,
            "solde" => Self::Solde,
            _ => return None,
        })
    }
}
texte_sql!(NatureFacture);

/// Avoir : annulation de toute la facture, ou avoir partiel (quantités, prix).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NatureAvoir {
    Annulation,
    Partiel,
}

impl NatureAvoir {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Annulation => "annulation",
            Self::Partiel => "partiel",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "annulation" => Self::Annulation,
            "partiel" => Self::Partiel,
            _ => return None,
        })
    }
}
texte_sql!(NatureAvoir);

/// Actions proposées sur un document, selon son type et son état (voir `etats`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Modifier,
    /// Devis prêt à envoyer : mentions et émetteur figés.
    Finaliser,
    Accepter,
    Refuser,
    /// Revenir à l'état précédent (devis finalisé, accepté ou refusé par erreur).
    Reouvrir,
    Supprimer,
    Dupliquer,
    /// Devis → commande (le devis en attente est accepté au passage).
    CreerCommande,
    /// Commande → bon de livraison des quantités restant à livrer.
    CreerLivraison,
    /// Bon de livraison : livraison effectuée.
    Valider,
    Devalider,
    /// Commande : les quantités restant à livrer sont abandonnées.
    Cloturer,
    Annuler,
    /// Facture, avoir : numéro définitif, mentions figées, document inaltérable.
    Emettre,
    /// Facturer les quantités (commande, devis, bon de livraison).
    Facturer,
    FacturerAcompte,
    FacturerSituation,
    FacturerSolde,
    /// Facture émise → avoir (annulation ou partiel).
    CreerAvoir,
    /// Envoyer le document et son PDF par email (devis envoyé, commande, bon validé, facture ou avoir émis).
    EnvoyerEmail,
    /// Transmettre la facture ou l'avoir électronique Factur-X via une Plateforme Agréée (PDP).
    EnvoyerPdp,
    /// Facture émise avec un reste à payer : enregistrer un règlement (phase 6).
    Encaisser,
    /// Devis ou commande : acompte reçu avant sa facture (phase 6).
    EncaisserAcompte,
}
