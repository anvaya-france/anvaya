//! États des documents de vente et actions possibles.
//!
//! - Devis : « En cours » (en préparation) → « En attente » (finalisé, envoyé au client)
//!   → « Accepté » ou « Refusé ». « Expiré » n'est pas un état enregistré : c'est un devis
//!   encore en attente après sa date de validité. Un devis en attente ou accepté devient une
//!   commande (une seule commande active par devis).
//! - Commande : « En cours » → « Clôturée » (les quantités restant à livrer sont abandonnées)
//!   ou « Annulée » (rien n'a été livré). L'avancement des livraisons est calculé (suivi.rs).
//! - Bon de livraison : « Brouillon » → « Validé » (la livraison a eu lieu) ; un bon validé
//!   peut être dévalidé tant qu'il n'est pas facturé.
//! - Facture, avoir : « Brouillon » (sans numéro) → « Émis » (numéroté, inaltérable, voir
//!   emission.rs). Une facture émise annulée par un avoir d'annulation s'affiche « Annulée ».

use super::facturation::ModeFacturation;
use super::{Action, Etat, TypeDocument};

/// Facturation d'un contrat (devis ou commande), pour les actions « Facturer… ».
#[derive(Debug, Clone, Copy, Default)]
pub struct ResumeFacturation {
    pub mode: ModeFacturation,
    pub a_facturer: bool,
    pub solde_existant: bool,
}

/// Ce qui, en dehors de l'état, décide des actions possibles.
#[derive(Debug, Clone, Copy, Default)]
pub struct Contexte {
    /// Un autre document a été créé à partir de celui-ci (commande, livraison, facture…).
    pub a_des_suites: bool,
    /// Devis : une commande non annulée en est issue.
    pub commande_active: bool,
    /// Commande : au moins une ligne suivie a encore une quantité disponible à livrer.
    pub a_livrer: bool,
    /// Suites hors factures annulées et commandes annulées.
    pub suites_actives: bool,
    /// Devis facturé directement, bon de livraison facturé (facture non annulée).
    pub facturee: bool,
    /// Devis ou commande : ce qui peut être facturé.
    pub facturation: Option<ResumeFacturation>,
    /// Facture annulée par un avoir d'annulation émis.
    pub annulee: bool,
    /// Facture émise sans avoir d'annulation : un avoir reste possible.
    pub a_crediter: bool,
    /// Facture émise avec un reste à payer (phase 6).
    pub a_encaisser: bool,
    /// Avoir d'annulation d'une facture refusée ou rejetée par la plateforme : annulation
    /// comptable interne, qui ne se transmet pas (phase 12).
    pub avoir_interne: bool,
}

/// Actions « Facturer… » d'un contrat, selon son mode de facturation.
fn facturer(c: &Contexte) -> Vec<Option<Action>> {
    let Some(f) = c.facturation else { return Vec::new() };
    vec![
        (f.mode != ModeFacturation::Avancement && f.a_facturer).then_some(Action::Facturer),
        (!f.solde_existant && f.a_facturer).then_some(Action::FacturerAcompte),
        (f.mode != ModeFacturation::Quantites && f.a_facturer).then_some(Action::FacturerSituation),
        (!f.solde_existant && f.a_facturer).then_some(Action::FacturerSolde),
    ]
}

/// Le contenu du document peut-il encore être modifié ?
pub fn modifiable(type_document: TypeDocument, etat: Etat) -> bool {
    match type_document {
        TypeDocument::Devis => matches!(etat, Etat::EnCours | Etat::EnAttente),
        TypeDocument::CommandeClient => etat == Etat::EnCours,
        TypeDocument::BonLivraison => etat == Etat::Brouillon,
        TypeDocument::Facture | TypeDocument::Avoir => etat == Etat::Brouillon,
    }
}

/// Actions possibles maintenant.
pub fn actions(type_document: TypeDocument, etat: Etat, c: &Contexte) -> Vec<Action> {
    use Action::*;
    let sans_suite = |a: Action| (!c.a_des_suites).then_some(a);
    // Un devis devient une commande, ou se facture directement : jamais les deux.
    let creer_commande = (!c.commande_active && !c.facturee).then_some(CreerCommande);
    let facturer_devis = if c.commande_active { Vec::new() } else { facturer(c) };
    let liste: Vec<Option<Action>> = match (type_document, etat) {
        (TypeDocument::Devis, Etat::EnCours) => vec![Some(Modifier), Some(Finaliser), Some(Dupliquer), sans_suite(Supprimer)],
        (TypeDocument::Devis, Etat::EnAttente) => [
            vec![Some(Accepter), Some(Refuser), creer_commande],
            facturer_devis,
            vec![Some(EncaisserAcompte), Some(Modifier), sans_suite(Reouvrir), Some(Dupliquer), sans_suite(Supprimer)],
        ]
        .concat(),
        (TypeDocument::Devis, Etat::Accepte) => {
            [vec![creer_commande], facturer_devis, vec![Some(EncaisserAcompte), Some(Dupliquer), sans_suite(Reouvrir)]].concat()
        }
        (TypeDocument::Devis, Etat::Refuse) => vec![sans_suite(Reouvrir), Some(Dupliquer), sans_suite(Supprimer)],

        (TypeDocument::CommandeClient, Etat::EnCours) => [
            vec![Some(Modifier), c.a_livrer.then_some(CreerLivraison)],
            facturer(c),
            vec![
                Some(EncaisserAcompte),
                Some(Cloturer),
                (!c.suites_actives).then_some(Annuler),
                Some(Dupliquer),
                sans_suite(Supprimer),
            ],
        ]
        .concat(),
        (TypeDocument::CommandeClient, Etat::Cloturee) => {
            let mut liste: Vec<Option<Action>> =
                facturer(c).into_iter().filter(|a| matches!(a, Some(Facturer | FacturerSolde))).collect();
            liste.extend([Some(Reouvrir), Some(Dupliquer)]);
            liste
        }
        (TypeDocument::CommandeClient, Etat::Annulee) => vec![Some(Reouvrir), Some(Dupliquer), sans_suite(Supprimer)],

        (TypeDocument::BonLivraison, Etat::Brouillon) => vec![Some(Modifier), Some(Valider), Some(Supprimer)],
        // Un bon facturé (facture non annulée) ne se dévalide plus.
        (TypeDocument::BonLivraison, Etat::Valide) => {
            vec![(!c.facturee).then_some(Facturer), (!c.suites_actives).then_some(Devalider)]
        }

        (TypeDocument::Facture | TypeDocument::Avoir, Etat::Brouillon) => vec![Some(Modifier), Some(Emettre), Some(Supprimer)],
        (TypeDocument::Facture, Etat::Emis) => {
            vec![(!c.annulee && c.a_encaisser).then_some(Encaisser), (!c.annulee && c.a_crediter).then_some(CreerAvoir)]
        }
        _ => vec![],
    };
    // Envoi par email : un document remis au client (pas un brouillon, pas une facture annulée).
    let envoyable = match (type_document, etat) {
        (TypeDocument::Devis, Etat::EnAttente | Etat::Accepte)
        | (TypeDocument::CommandeClient, Etat::EnCours | Etat::Cloturee)
        | (TypeDocument::BonLivraison, Etat::Valide)
        | (TypeDocument::Avoir, Etat::Emis) => true,
        (TypeDocument::Facture, Etat::Emis) => !c.annulee,
        _ => false,
    };
    let mut actions: Vec<Action> = liste.into_iter().flatten().collect();
    if envoyable {
        actions.push(EnvoyerEmail);
    }
    // Transmission électronique (PDP) : uniquement une facture émise non annulée ou un avoir émis
    // (sauf un avoir interne).
    let envoyable_pdp = match (type_document, etat) {
        (TypeDocument::Facture, Etat::Emis) => !c.annulee,
        (TypeDocument::Avoir, Etat::Emis) => !c.avoir_interne,
        _ => false,
    };
    if envoyable_pdp {
        actions.push(EnvoyerPdp);
    }
    actions
}

/// État atteint par une action de changement d'état.
pub fn transition(type_document: TypeDocument, etat: Etat, action: Action) -> Option<Etat> {
    use TypeDocument::*;
    match (type_document, etat, action) {
        (Devis, Etat::EnCours, Action::Finaliser) => Some(Etat::EnAttente),
        (Devis, Etat::EnAttente, Action::Accepter) => Some(Etat::Accepte),
        (Devis, Etat::EnAttente, Action::Refuser) => Some(Etat::Refuse),
        (Devis, Etat::EnAttente, Action::Reouvrir) => Some(Etat::EnCours),
        (Devis, Etat::Accepte | Etat::Refuse, Action::Reouvrir) => Some(Etat::EnAttente),
        (CommandeClient, Etat::EnCours, Action::Cloturer) => Some(Etat::Cloturee),
        (CommandeClient, Etat::EnCours, Action::Annuler) => Some(Etat::Annulee),
        (CommandeClient, Etat::Cloturee | Etat::Annulee, Action::Reouvrir) => Some(Etat::EnCours),
        (BonLivraison, Etat::Brouillon, Action::Valider) => Some(Etat::Valide),
        (BonLivraison, Etat::Valide, Action::Devalider) => Some(Etat::Brouillon),
        _ => None,
    }
}

/// État affiché : « expire » pour un devis en attente dont la validité est dépassée,
/// « annulee » pour une facture émise annulée par un avoir.
pub fn etat_affiche(type_document: TypeDocument, etat: Etat, date_validite: Option<&str>, aujourd_hui: &str, annulee: bool) -> &'static str {
    if type_document == TypeDocument::Devis && etat == Etat::EnAttente && date_validite.is_some_and(|d| d < aujourd_hui) {
        "expire"
    } else if type_document == TypeDocument::Facture && etat == Etat::Emis && annulee {
        "annulee"
    } else {
        etat.as_str()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIBRE: Contexte = Contexte {
        a_des_suites: false,
        commande_active: false,
        a_livrer: false,
        suites_actives: false,
        facturee: false,
        facturation: None,
        annulee: false,
        a_crediter: false,
        a_encaisser: false,
        avoir_interne: false,
    };

    #[test]
    fn cycle_de_vie_d_un_devis() {
        let d = TypeDocument::Devis;
        assert_eq!(transition(d, Etat::EnCours, Action::Finaliser), Some(Etat::EnAttente));
        assert_eq!(transition(d, Etat::EnAttente, Action::Accepter), Some(Etat::Accepte));
        assert_eq!(transition(d, Etat::EnCours, Action::Accepter), None, "un devis non finalisé ne s'accepte pas");
        assert!(modifiable(d, Etat::EnAttente));
        assert!(!modifiable(d, Etat::Accepte));
        assert!(actions(d, Etat::Refuse, &LIBRE).contains(&Action::Supprimer));
        let commande = Contexte { a_des_suites: true, commande_active: true, ..LIBRE };
        assert!(!actions(d, Etat::Accepte, &commande).contains(&Action::Reouvrir), "commande déjà créée");
        assert!(!actions(d, Etat::Accepte, &commande).contains(&Action::CreerCommande));
        let annulee = Contexte { a_des_suites: true, ..LIBRE };
        assert!(actions(d, Etat::Accepte, &annulee).contains(&Action::CreerCommande), "commande annulée : le devis est libre");
        assert_eq!(etat_affiche(d, Etat::EnAttente, Some("2026-01-31"), "2026-02-01", false), "expire");
        assert_eq!(etat_affiche(d, Etat::EnAttente, Some("2026-02-01"), "2026-02-01", false), "en_attente");
        assert_eq!(etat_affiche(d, Etat::EnCours, Some("2026-01-31"), "2026-02-01", false), "en_cours");
        assert_eq!(etat_affiche(TypeDocument::Facture, Etat::Emis, None, "2026-02-01", true), "annulee");
    }

    #[test]
    fn commandes_et_bons_de_livraison() {
        let c = TypeDocument::CommandeClient;
        let a_livrer = Contexte { a_livrer: true, ..LIBRE };
        assert_eq!(
            actions(c, Etat::EnCours, &a_livrer),
            [
                Action::Modifier,
                Action::CreerLivraison,
                Action::EncaisserAcompte,
                Action::Cloturer,
                Action::Annuler,
                Action::Dupliquer,
                Action::Supprimer,
                Action::EnvoyerEmail
            ]
        );
        let livree = Contexte { a_des_suites: true, suites_actives: true, ..LIBRE };
        assert_eq!(
            actions(c, Etat::EnCours, &livree),
            [Action::Modifier, Action::EncaisserAcompte, Action::Cloturer, Action::Dupliquer, Action::EnvoyerEmail]
        );
        assert_eq!(actions(c, Etat::Cloturee, &livree), [Action::Reouvrir, Action::Dupliquer, Action::EnvoyerEmail], "rouvrir malgré les livraisons");
        assert_eq!(transition(c, Etat::Annulee, Action::Reouvrir), Some(Etat::EnCours));
        assert!(modifiable(c, Etat::EnCours) && !modifiable(c, Etat::Cloturee));

        let b = TypeDocument::BonLivraison;
        assert_eq!(actions(b, Etat::Brouillon, &LIBRE), [Action::Modifier, Action::Valider, Action::Supprimer]);
        assert_eq!(actions(b, Etat::Valide, &LIBRE), [Action::Facturer, Action::Devalider, Action::EnvoyerEmail]);
        let facture = Contexte { facturee: true, ..livree };
        assert_eq!(actions(b, Etat::Valide, &facture), [Action::EnvoyerEmail], "facturé : ni refacturé, ni dévalidé");
        assert!(!actions(b, Etat::Brouillon, &LIBRE).contains(&Action::Dupliquer));
        assert_eq!(transition(b, Etat::Valide, Action::Devalider), Some(Etat::Brouillon));
    }

    #[test]
    fn factures_et_avoirs() {
        use super::ResumeFacturation;
        let f = TypeDocument::Facture;
        assert_eq!(actions(f, Etat::Brouillon, &LIBRE), [Action::Modifier, Action::Emettre, Action::Supprimer]);
        assert_eq!(actions(f, Etat::Emis, &Contexte { a_crediter: true, ..LIBRE }), [Action::CreerAvoir, Action::EnvoyerEmail, Action::EnvoyerPdp]);
        assert_eq!(
            actions(f, Etat::Emis, &Contexte { a_crediter: true, a_encaisser: true, ..LIBRE }),
            [Action::Encaisser, Action::CreerAvoir, Action::EnvoyerEmail, Action::EnvoyerPdp],
            "reste à payer : encaisser"
        );
        assert!(
            !actions(f, Etat::Emis, &Contexte { a_encaisser: true, annulee: true, ..LIBRE }).contains(&Action::Encaisser),
            "facture annulée : rien à encaisser"
        );
        assert!(actions(TypeDocument::Devis, Etat::Accepte, &LIBRE).contains(&Action::EncaisserAcompte));
        assert!(!actions(TypeDocument::Devis, Etat::EnCours, &LIBRE).contains(&Action::EncaisserAcompte), "devis à finaliser d'abord");
        assert!(actions(f, Etat::Emis, &Contexte { a_crediter: true, annulee: true, ..LIBRE }).is_empty(), "facture annulée : ni avoir, ni envoi");
        assert_eq!(actions(TypeDocument::Avoir, Etat::Emis, &LIBRE), [Action::EnvoyerEmail, Action::EnvoyerPdp]);
        assert_eq!(actions(TypeDocument::Avoir, Etat::Emis, &Contexte { avoir_interne: true, ..LIBRE }), [Action::EnvoyerEmail], "avoir interne : pas de PDP");
        assert!(!actions(TypeDocument::Devis, Etat::EnCours, &LIBRE).contains(&Action::EnvoyerEmail), "devis à finaliser d'abord");
        assert!(!actions(TypeDocument::Devis, Etat::Accepte, &LIBRE).contains(&Action::EnvoyerPdp), "un devis ne passe pas par le PDP");
        assert!(modifiable(f, Etat::Brouillon) && !modifiable(f, Etat::Emis));

        // Commande facturée à l'avancement : plus de facture aux quantités ; solde unique.
        let avancement = ResumeFacturation { mode: ModeFacturation::Avancement, a_facturer: true, solde_existant: false };
        let c = Contexte { facturation: Some(avancement), ..LIBRE };
        let commande = actions(TypeDocument::CommandeClient, Etat::EnCours, &c);
        assert!(!commande.contains(&Action::Facturer) && commande.contains(&Action::FacturerSituation));
        let solde = Contexte { facturation: Some(ResumeFacturation { solde_existant: true, ..avancement }), ..LIBRE };
        assert!(!actions(TypeDocument::CommandeClient, Etat::EnCours, &solde).contains(&Action::FacturerSolde));
        // Devis facturé directement : plus de commande.
        let devis = Contexte { facturee: true, facturation: Some(avancement), ..LIBRE };
        assert!(!actions(TypeDocument::Devis, Etat::Accepte, &devis).contains(&Action::CreerCommande));
        let commande_active = Contexte { commande_active: true, facturation: Some(avancement), ..LIBRE };
        assert!(!actions(TypeDocument::Devis, Etat::Accepte, &commande_active).contains(&Action::FacturerSituation));
    }
}
