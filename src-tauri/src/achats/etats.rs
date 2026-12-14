//! États des documents d'achat et actions permises (étapes 7A, 7B) :
//! - demande de prix : brouillon → envoyée → acceptée (la commande est créée) ou refusée ;
//! - commande fournisseur : brouillon → envoyée → clôturée (le reste à recevoir est abandonné)
//!   ou annulée ; « Rouvrir » repasse en brouillon tant que rien n'en est issu. Une commande
//!   envoyée se réceptionne ; « partiellement reçue » et « reçue » se calculent (`suivi`) ;
//! - bon de réception : brouillon → validé ; « Rouvrir » tant qu'aucune facture n'en est issue ;
//! - facture et avoir fournisseur : brouillon → enregistré(e) ; « Rouvrir » tant qu'aucun avoir,
//!   paiement (7D), statut envoyé à la plateforme (7E) ni export comptable (phase 10) n'en dépend.

use super::{ActionAchat, EtatAchat, TypeAchat};

/// Ce que l'état seul ne dit pas.
#[derive(Debug, Clone, Copy, Default)]
pub struct ContexteAchat {
    /// Un autre document d'achat a été créé à partir de celui-ci (commande, réception…).
    pub a_des_suites: bool,
    /// Des fichiers sont archivés (le document a été envoyé au fournisseur) : il ne se supprime plus.
    pub a_des_fichiers: bool,
    /// Commande : une ligne reste à recevoir, hors réceptions en brouillon.
    pub a_recevoir: bool,
    /// Commande : une réception validée ou une prestation n'est pas encore facturée.
    pub a_facturer: bool,
    /// Facture ou avoir qui a déjà reçu notre numéro (enregistré une fois) : il ne se supprime plus.
    pub numerote: bool,
    /// Facture payée (même en partie), avoir imputé ou remboursé (7D), ou reprise d'une facture
    /// reçue à laquelle on a répondu par la plateforme, ou déclarée en e-reporting (7E), ou dont
    /// l'écriture comptable est validée (10B) : ne se rouvre plus.
    pub regle: bool,
}

pub fn actions(type_document: TypeAchat, etat: EtatAchat, c: &ContexteAchat) -> Vec<ActionAchat> {
    use ActionAchat::*;
    let sans_suite = |a: ActionAchat| (!c.a_des_suites).then_some(a);
    let liste: Vec<Option<ActionAchat>> = match (type_document, etat) {
        (TypeAchat::DemandePrix | TypeAchat::CommandeFournisseur, EtatAchat::Brouillon) => {
            vec![Some(Modifier), Some(MarquerEnvoyee), Some(EnvoyerEmail), Some(Dupliquer), (!c.a_des_fichiers && !c.a_des_suites).then_some(Supprimer)]
        }
        (TypeAchat::DemandePrix, EtatAchat::Envoyee) => vec![Some(Accepter), Some(Refuser), Some(EnvoyerEmail), Some(Rouvrir), Some(Dupliquer)],
        (TypeAchat::DemandePrix, EtatAchat::Acceptee | EtatAchat::Refusee) => vec![Some(Dupliquer)],
        (TypeAchat::CommandeFournisseur, EtatAchat::Envoyee) => vec![
            c.a_recevoir.then_some(Receptionner),
            c.a_facturer.then_some(Facturer),
            Some(EnvoyerEmail),
            sans_suite(Rouvrir),
            Some(Cloturer),
            sans_suite(Annuler),
            Some(Dupliquer),
        ],
        (TypeAchat::CommandeFournisseur, EtatAchat::Cloturee) => vec![c.a_facturer.then_some(Facturer), Some(Dupliquer)],
        (TypeAchat::CommandeFournisseur, EtatAchat::Annulee) => vec![Some(Dupliquer)],
        (TypeAchat::BonReception, EtatAchat::Brouillon) => vec![Some(Modifier), Some(Valider), (!c.a_des_fichiers && !c.a_des_suites).then_some(Supprimer)],
        (TypeAchat::BonReception, EtatAchat::Valide) => vec![sans_suite(Facturer), sans_suite(Rouvrir)],
        (TypeAchat::FactureFournisseur | TypeAchat::AvoirFournisseur, EtatAchat::Brouillon) => {
            vec![Some(Modifier), Some(Enregistrer), (!c.numerote && !c.a_des_suites).then_some(Supprimer)]
        }
        (TypeAchat::FactureFournisseur, EtatAchat::Enregistree) => vec![Some(CreerAvoir), (!c.regle).then_some(()).and(sans_suite(Rouvrir))],
        (TypeAchat::AvoirFournisseur, EtatAchat::Enregistree) => vec![(!c.regle).then_some(()).and(sans_suite(Rouvrir))],
        _ => vec![],
    };
    liste.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_selon_l_etat() {
        use ActionAchat::*;
        let libre = ContexteAchat::default();
        let (dp, cf) = (TypeAchat::DemandePrix, TypeAchat::CommandeFournisseur);
        assert_eq!(actions(dp, EtatAchat::Brouillon, &libre), [Modifier, MarquerEnvoyee, EnvoyerEmail, Dupliquer, Supprimer]);
        assert_eq!(actions(dp, EtatAchat::Envoyee, &libre), [Accepter, Refuser, EnvoyerEmail, Rouvrir, Dupliquer]);
        assert_eq!(actions(dp, EtatAchat::Acceptee, &libre), [Dupliquer]);
        let envoyee = ContexteAchat { a_des_fichiers: true, ..libre };
        assert!(!actions(cf, EtatAchat::Brouillon, &envoyee).contains(&Supprimer), "déjà envoyée une fois : ne se supprime plus");
        assert_eq!(actions(cf, EtatAchat::Envoyee, &libre), [EnvoyerEmail, Rouvrir, Cloturer, Annuler, Dupliquer]);
        let recue = ContexteAchat { a_des_suites: true, ..libre };
        assert_eq!(actions(cf, EtatAchat::Envoyee, &recue), [EnvoyerEmail, Cloturer, Dupliquer], "une réception : ni rouvrir, ni annuler");
        let a_recevoir = ContexteAchat { a_des_suites: true, a_recevoir: true, ..libre };
        assert_eq!(actions(cf, EtatAchat::Envoyee, &a_recevoir)[0], Receptionner);
        assert!(!actions(cf, EtatAchat::Brouillon, &a_recevoir).contains(&Receptionner), "une commande se réceptionne une fois envoyée");
        let br = TypeAchat::BonReception;
        assert_eq!(actions(br, EtatAchat::Brouillon, &libre), [Modifier, Valider, Supprimer]);
        assert_eq!(actions(br, EtatAchat::Valide, &libre), [Facturer, Rouvrir]);
        assert!(actions(br, EtatAchat::Valide, &recue).is_empty(), "facturée : ne se rouvre plus");
        let a_facturer = ContexteAchat { a_facturer: true, ..recue };
        assert_eq!(actions(cf, EtatAchat::Cloturee, &a_facturer), [Facturer, Dupliquer]);
        let ff = TypeAchat::FactureFournisseur;
        assert_eq!(actions(ff, EtatAchat::Brouillon, &envoyee), [Modifier, Enregistrer, Supprimer], "la facture jointe ne bloque pas");
        let numerotee = ContexteAchat { numerote: true, ..libre };
        assert_eq!(actions(ff, EtatAchat::Brouillon, &numerotee), [Modifier, Enregistrer], "rouverte : son numéro reste");
        assert_eq!(actions(ff, EtatAchat::Enregistree, &libre), [CreerAvoir, Rouvrir]);
        assert_eq!(actions(ff, EtatAchat::Enregistree, &recue), [CreerAvoir], "un avoir en est issu");
        assert_eq!(actions(TypeAchat::AvoirFournisseur, EtatAchat::Enregistree, &libre), [Rouvrir]);
        let payee = ContexteAchat { regle: true, ..libre };
        assert_eq!(actions(ff, EtatAchat::Enregistree, &payee), [CreerAvoir], "payée : ne se rouvre plus");
        assert!(actions(TypeAchat::AvoirFournisseur, EtatAchat::Enregistree, &payee).is_empty(), "avoir imputé");
    }
}
