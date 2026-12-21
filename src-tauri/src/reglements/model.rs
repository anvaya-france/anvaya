//! Modèle des règlements clients (phase 6A). Montants en centimes, dates ISO (AAAA-MM-JJ).

use serde::{Deserialize, Serialize};

use crate::commun::saisie::texte_sql;

/// Où en est le paiement d'une facture émise (calculé, jamais enregistré).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EtatPaiement {
    NonPayee,
    Partielle,
    Payee,
    /// Tout est réglé sauf la retenue de garantie, pas encore libérable.
    Retenue,
}

/// Échéance d'une facture : le net à payer, ou la retenue de garantie.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NatureEcheance {
    Net,
    Retenue,
}

impl NatureEcheance {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Net => "net",
            Self::Retenue => "retenue",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "net" => Self::Net,
            "retenue" => Self::Retenue,
            _ => return None,
        })
    }
}
texte_sql!(NatureEcheance);

/// Paiement d'une facture, pour les listes.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaiementResume {
    pub regle: i64,
    pub reste: i64,
    pub etat: EtatPaiement,
    /// Jours de retard de la plus ancienne échéance non réglée (0 : rien d'échu).
    pub jours_retard: i64,
}

/// Une échéance d'une facture et ce qui en est réglé.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EcheanceDocument {
    pub id: i64,
    pub nature: NatureEcheance,
    pub date_echeance: String,
    pub montant: i64,
    pub regle: i64,
    pub reste: i64,
    /// Compté depuis la date convenue avec le client s'il y en a une.
    pub jours_retard: i64,
    /// Suivi (phase 6C) : nouvelle date convenue, litige, commentaire.
    pub date_report: Option<String>,
    pub motif_report: Option<String>,
    pub litige: bool,
    pub motif_litige: Option<String>,
    pub remarque: Option<String>,
}

/// Ce qui a réglé une facture : un encaissement, un avoir ou un écart.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AffectationDocument {
    pub id: i64,
    pub date: String,
    /// `reglement`, `avoir` ou `ecart`.
    pub origine: String,
    /// Le règlement (encaissement ou règlement porteur de l'écart) ou l'avoir.
    pub piece_id: Option<i64>,
    pub piece_numero: Option<String>,
    /// Moyen de paiement (libellé) d'un encaissement.
    pub moyen: Option<String>,
    pub nature: NatureEcheance,
    pub montant: i64,
}

/// Paiement d'une facture émise, sur sa fiche.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaiementDocument {
    pub regle: i64,
    pub reste: i64,
    pub etat: EtatPaiement,
    pub jours_retard: i64,
    pub echeances: Vec<EcheanceDocument>,
    pub affectations: Vec<AffectationDocument>,
}

/// Une imputation d'avoir (sur une facture) ou d'un crédit (remboursement, à l'étape 6B).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImputationAvoir {
    pub id: i64,
    pub date: String,
    pub echeance_id: i64,
    pub facture_id: i64,
    pub facture_numero: Option<String>,
    pub nature: NatureEcheance,
    pub montant: i64,
}

/// Avoir émis : ce qui en est imputé, et le crédit qu'il laisse au client.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreditAvoir {
    pub montant: i64,
    pub impute: i64,
    pub libre: i64,
    pub imputations: Vec<ImputationAvoir>,
}

/// Acompte reçu sur un devis ou une commande (règlement lié).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AcompteRecu {
    pub id: i64,
    pub numero: String,
    pub date: String,
    pub montant: i64,
    /// Encore non affecté à une facture.
    pub libre: i64,
}

/// Une échéance restant à payer (liste des factures non payées, saisie d'un règlement).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EcheanceOuverte {
    pub id: i64,
    pub document_id: i64,
    pub numero: Option<String>,
    pub date_document: String,
    pub nature: NatureEcheance,
    pub date_echeance: String,
    pub montant: i64,
    pub regle: i64,
    pub reste: i64,
    pub jours_retard: i64,
    pub moyen_prevu: Option<String>,
    pub client_id: i64,
    pub client_code: String,
    pub client_nom: String,
    pub objet: Option<String>,
    /// Suivi (phase 6C) : nouvelle date convenue, litige, commentaire, dernière relance.
    pub date_report: Option<String>,
    pub litige: bool,
    pub motif_litige: Option<String>,
    pub remarque: Option<String>,
    pub derniere_relance_niveau: Option<i64>,
    pub derniere_relance_date: Option<String>,
}

/// Crédit encore libre du client : encaissement non affecté, avoir non imputé.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreditLibre {
    /// `reglement` ou `avoir`.
    #[serde(rename = "type")]
    pub type_credit: String,
    pub id: i64,
    pub numero: Option<String>,
    pub date: String,
    pub montant: i64,
    pub libre: i64,
    pub client_id: i64,
    pub client_code: String,
    pub client_nom: String,
}

/// Compte d'un client : ce qu'il doit, ce qui est échu, ses crédits libres.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SituationClient {
    pub client_id: i64,
    pub echeances: Vec<EcheanceOuverte>,
    pub credits: Vec<CreditLibre>,
    /// Reste dû sur les échéances.
    pub total_du: i64,
    /// Dont échu (date d'échéance passée).
    pub echu: i64,
    pub credit_libre: i64,
    /// Solde : total dû − crédits libres.
    pub solde: i64,
    pub encours_max: Option<i64>,
    pub derniers_reglements: Vec<ReglementResume>,
}

/// Montant affecté à une échéance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieAffectation {
    pub echeance_id: i64,
    pub montant: i64,
}

/// Formulaire d'un encaissement.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieReglement {
    pub client_id: Option<i64>,
    pub date: String,
    pub moyen: String,
    pub montant: i64,
    #[serde(default)]
    pub banque_id: Option<i64>,
    #[serde(default)]
    pub reference: Option<String>,
    #[serde(default)]
    pub tireur: Option<String>,
    #[serde(default)]
    pub banque_emettrice: Option<String>,
    #[serde(default)]
    pub deposer_apres_le: Option<String>,
    #[serde(default)]
    pub document_lie_id: Option<i64>,
    #[serde(default)]
    pub remarque: Option<String>,
    #[serde(default)]
    pub affectations: Vec<SaisieAffectation>,
    /// Écarts qui soldent une échéance payée un peu moins (charge, 658).
    #[serde(default)]
    pub ecarts: Vec<SaisieAffectation>,
    /// Trop-perçu passé en produit (758) plutôt que laissé au crédit du client.
    #[serde(default)]
    pub ecart_excedent: i64,
}

/// Ligne de la liste des encaissements.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReglementResume {
    pub id: i64,
    pub numero: String,
    pub date: String,
    pub client_id: i64,
    pub client_code: String,
    pub client_nom: String,
    pub moyen: String,
    pub moyen_libelle: String,
    pub montant: i64,
    /// Affecté à des échéances (et écarts).
    pub affecte: i64,
    /// Au crédit du client.
    pub libre: i64,
    pub banque: Option<String>,
    pub reference: Option<String>,
    pub document_lie_numero: Option<String>,
    /// Numéros des factures réglées.
    pub factures: Vec<String>,
    /// Ne compte plus : rejeté (impayé) ou annulé (erreur de saisie).
    pub rejete: bool,
    /// Annulé pour une erreur de saisie : il n'a jamais compté.
    pub annule: bool,
    pub date_rejet: Option<String>,
    /// Chèque : tireur, banque du chèque, date avant laquelle il ne se remet pas en banque.
    pub tireur: Option<String>,
    pub banque_emettrice: Option<String>,
    pub deposer_apres_le: Option<String>,
    /// Bordereau de remise du chèque (brouillon ou validé).
    pub remise_id: Option<i64>,
    pub remise_numero: Option<String>,
    pub remise_validee: bool,
    pub date_remise: Option<String>,
}

/// Une affectation d'un encaissement, sur sa fiche.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AffectationReglement {
    pub id: i64,
    /// Échéance réglée (vide : trop-perçu passé en produit).
    pub echeance_id: Option<i64>,
    pub document_id: Option<i64>,
    pub numero: Option<String>,
    pub nature: Option<NatureEcheance>,
    pub date: String,
    pub montant: i64,
    /// Écart de règlement (charge sur une échéance, ou produit pour un trop-perçu).
    pub ecart: bool,
}

/// Encaissement complet.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReglementDetail {
    #[serde(flatten)]
    pub resume: ReglementResume,
    pub banque_id: Option<i64>,
    pub document_lie_id: Option<i64>,
    pub remarque: Option<String>,
    pub affectations: Vec<AffectationReglement>,
    /// Motif du rejet ou de l'annulation.
    pub motif_rejet: Option<String>,
    /// Quand le rejet ou l'annulation a été saisi (UTC).
    pub rejet_enregistre_le: Option<String>,
    /// Règlement annulé que celui-ci corrige.
    pub remplace_id: Option<i64>,
    pub remplace_numero: Option<String>,
    /// Règlement qui corrige celui-ci (annulé).
    pub remplace_par_id: Option<i64>,
    pub remplace_par_numero: Option<String>,
    /// Peut encore être corrigé ou annulé (pas rejeté, pas remis en banque, exercice ouvert).
    pub modifiable: bool,
    /// Sa répartition sur les factures peut changer (pas rejeté, exercice ouvert), même remis en banque.
    pub affectable: bool,
    /// Chèque remis en banque (bordereau validé).
    pub depose: bool,
    /// Montant remboursé au client sur ce règlement (crédit rendu).
    pub rembourse: i64,
    pub avertissements: Vec<String>,
    pub cree_le: String,
    pub modifie_le: String,
}

/// Réglages des règlements (Préférences › Règlements).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParametresReglements {
    /// Écart de règlement toléré, en centimes.
    pub ecart_max: i64,
}

/// Bordereau de remise de chèques.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemiseResume {
    pub id: i64,
    /// Attribué à la validation.
    pub numero: Option<String>,
    pub date: String,
    pub banque_id: i64,
    pub banque: String,
    /// `brouillon` ou `validee`.
    pub etat: String,
    pub nombre: i64,
    pub total: i64,
    pub valide_le: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemiseDetail {
    #[serde(flatten)]
    pub resume: RemiseResume,
    pub remarque: Option<String>,
    pub cheques: Vec<ReglementResume>,
    pub avertissements: Vec<String>,
}

/// Formulaire d'un bordereau (brouillon).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieRemise {
    pub date: String,
    pub banque_id: Option<i64>,
    #[serde(default)]
    pub remarque: Option<String>,
    pub cheques: Vec<i64>,
}

/// Crédit remboursé : un encaissement non affecté ou un avoir non imputé.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieCredit {
    /// `reglement` ou `avoir`.
    #[serde(rename = "type")]
    pub type_credit: String,
    pub id: i64,
    pub montant: i64,
}

/// Formulaire d'un remboursement au client.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieRemboursement {
    pub client_id: Option<i64>,
    pub date: String,
    pub moyen: String,
    pub montant: i64,
    #[serde(default)]
    pub banque_id: Option<i64>,
    #[serde(default)]
    pub reference: Option<String>,
    #[serde(default)]
    pub remarque: Option<String>,
    pub credits: Vec<SaisieCredit>,
}

/// Remboursement fait au client (chèque d'avoir, virement, espèces).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemboursementResume {
    pub id: i64,
    pub numero: String,
    pub date: String,
    pub client_id: i64,
    pub client_code: String,
    pub client_nom: String,
    pub moyen: String,
    pub moyen_libelle: String,
    pub montant: i64,
    pub banque: Option<String>,
    pub reference: Option<String>,
    /// Numéros des avoirs et règlements remboursés.
    pub credits: Vec<String>,
    pub remarque: Option<String>,
    /// Annulé (erreur de saisie) : le crédit est redevenu libre.
    pub annule: bool,
    pub motif_annulation: Option<String>,
    /// Peut encore être annulé (pas déjà annulé, exercice ouvert).
    pub modifiable: bool,
}

// ---------------------------------------------------------------------------
// États (étape 6D) : relevé de compte, situation, balance âgée, débiteurs. Tout est calculé
// « à une date » : les factures et règlements de ce jour ou d'avant, les affectations en
// vigueur ce jour-là.
// ---------------------------------------------------------------------------

/// Une ligne du relevé de compte d'un client.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MouvementReleve {
    pub date: String,
    /// facture, avoir, reglement, rejet, remboursement, ecart, ecart_annule.
    pub nature: &'static str,
    /// Facture ou avoir (`documents_vente`), règlement ou remboursement (`reglements_clients`).
    pub piece_id: Option<i64>,
    pub numero: Option<String>,
    pub libelle: String,
    /// Facture : sa date d'échéance.
    pub echeance: Option<String>,
    pub debit: i64,
    pub credit: i64,
    /// Solde après ce mouvement (positif : le client doit).
    pub solde: i64,
}

/// Relevé de compte d'un client sur une période : solde au début, mouvements, solde à la fin.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleveClient {
    pub client_id: i64,
    pub client_code: String,
    pub client_nom: String,
    pub du: String,
    pub au: String,
    pub solde_initial: i64,
    pub mouvements: Vec<MouvementReleve>,
    pub total_debit: i64,
    pub total_credit: i64,
    pub solde_final: i64,
}

/// Un élément ouvert du compte à une date : échéance restant due, ou crédit libre (avoir non
/// imputé, règlement non affecté).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementSituation {
    /// echeance, avoir, reglement.
    pub type_element: &'static str,
    /// Échéance, avoir ou règlement.
    pub id: i64,
    /// Facture (échéance) ou avoir.
    pub document_id: Option<i64>,
    pub numero: Option<String>,
    pub date: String,
    pub nature: Option<NatureEcheance>,
    /// Échéance (reportée s'il y a lieu).
    pub date_echeance: Option<String>,
    pub montant: i64,
    /// Reste dû (échéance) ou crédit libre (en négatif).
    pub reste: i64,
    pub jours_retard: i64,
    pub litige: bool,
}

/// Situation du compte d'un client à une date : ce qui reste dû et ses crédits.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SituationCompte {
    pub client_id: i64,
    pub client_code: String,
    pub client_nom: String,
    pub au: String,
    pub elements: Vec<ElementSituation>,
    /// Reste dû dont l'échéance est passée.
    pub echu: i64,
    pub a_echoir: i64,
    /// Crédits libres (positif).
    pub credits: i64,
    /// Échu + à échoir − crédits.
    pub solde: i64,
}

/// Balance âgée d'un client (ou total) : reste dû par ancienneté du retard.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneBalanceAgee {
    pub client_id: i64,
    pub client_code: String,
    pub client_nom: String,
    pub non_echu: i64,
    pub de1a30: i64,
    pub de31a60: i64,
    pub de61a90: i64,
    pub plus90: i64,
    /// Total dû (toutes tranches).
    pub du: i64,
    /// Crédits libres (positif).
    pub credits: i64,
    /// Total dû − crédits.
    pub solde: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BalanceAgee {
    pub au: String,
    pub lignes: Vec<LigneBalanceAgee>,
    pub total: LigneBalanceAgee,
}

/// Un client qui doit de l'argent à une date.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Debiteur {
    pub client_id: i64,
    pub client_code: String,
    pub client_nom: String,
    pub telephone: Option<String>,
    pub email: Option<String>,
    /// Reste dû sur les échéances.
    pub du: i64,
    pub echu: i64,
    pub credits: i64,
    pub solde: i64,
    pub nombre_factures: i64,
    pub plus_ancienne_echeance: Option<String>,
    pub retard_max: i64,
    /// Délai moyen de paiement des 12 derniers mois (jours entre la facture et le règlement,
    /// pondérés par les montants) ; aucun règlement : rien.
    pub delai_moyen: Option<i64>,
    pub dernier_reglement: Option<String>,
    pub derniere_relance_niveau: Option<i64>,
    pub derniere_relance_date: Option<String>,
    pub encours_max: Option<i64>,
    pub relances_suspendues: bool,
    /// Au moins une échéance ouverte en litige.
    pub litige: bool,
}

/// Relevé (mouvements d'une période) ou situation (éléments ouverts à une date).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModeReleve {
    Releve,
    Situation,
}
