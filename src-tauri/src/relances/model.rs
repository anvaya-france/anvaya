//! Modèle des relances (phase 6C). Montants en centimes, dates ISO (AAAA-MM-JJ), taux en
//! centièmes de pourcent.

use serde::{Deserialize, Serialize};

use crate::reglements::model::NatureEcheance;

/// Réglages généraux des relances (Préférences › Relances).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParametresRelances {
    /// Taux annuel des pénalités de retard (825 : 8,25 %).
    pub taux_penalites: i64,
    /// Indemnité forfaitaire de 40 € par facture (clients professionnels).
    pub indemnite: bool,
    /// Délai laissé au client : date limite = date de la relance + ce délai.
    pub delai_paiement_jours: i64,
    /// Pas de relance en dessous de ce reste dû.
    pub montant_minimum: i64,
    /// Écart minimal entre deux relances d'un même client.
    pub intervalle_min_jours: i64,
    /// Email du relevé de compte (étape 6D).
    pub objet_releve: String,
    pub corps_releve: String,
}

/// Un niveau de relance : délai, canal, textes de la lettre et de l'email.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NiveauRelance {
    pub niveau: i64,
    pub libelle: String,
    /// Jours de retard à partir desquels ce niveau est proposé.
    pub delai_jours: i64,
    /// `email` ou `lettre`.
    pub canal: String,
    pub objet_lettre: String,
    pub corps_lettre: String,
    pub objet_email: String,
    pub corps_email: String,
    pub joindre_factures: bool,
    pub penalites: bool,
    pub recommande: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReglagesRelances {
    pub parametres: ParametresRelances,
    pub niveaux: Vec<NiveauRelance>,
}

/// Une échéance en retard dans une relance (proposée ou faite).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EcheanceRelancee {
    pub echeance_id: i64,
    pub document_id: i64,
    pub numero: Option<String>,
    pub date_document: String,
    pub nature: NatureEcheance,
    /// Date d'échéance retenue (la date convenue avec le client, sinon celle de la facture).
    pub date_echeance: String,
    pub montant: i64,
    pub regle: i64,
    pub reste: i64,
    pub jours_retard: i64,
    /// Dernier niveau de relance de cette échéance (0 : jamais relancée).
    pub niveau_precedent: i64,
    pub penalites: i64,
    pub indemnite: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DerniereRelance {
    pub id: i64,
    pub numero: String,
    pub date: String,
    pub niveau: i64,
    pub canal: String,
}

/// Relance proposée à un client (« Relances à faire »).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposition {
    pub client_id: i64,
    pub client_code: String,
    pub client_nom: String,
    /// Client professionnel : pénalités et indemnité réclamées aux niveaux qui le prévoient.
    pub professionnel: bool,
    pub email: Option<String>,
    pub niveau: i64,
    pub libelle_niveau: String,
    /// Canal proposé (`email`, `lettre`).
    pub canal: String,
    pub echeances: Vec<EcheanceRelancee>,
    pub total_du: i64,
    pub penalites: i64,
    pub indemnites: i64,
    pub total_reclame: i64,
    pub date_limite: String,
    pub derniere_relance: Option<DerniereRelance>,
    /// Délais atteints : la relance est due (sinon, proposée à la demande).
    pub a_faire: bool,
    pub avertissements: Vec<String>,
}

/// Relance à faire, choisie dans les propositions.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DemandeRelance {
    pub client_id: i64,
    pub niveau: i64,
    /// `lettre`, `email` ou `telephone`.
    pub canal: String,
    /// Appel : ce qui a été convenu.
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelanceResume {
    pub id: i64,
    pub numero: String,
    pub date: String,
    pub client_id: i64,
    pub client_code: String,
    pub client_nom: String,
    pub niveau: i64,
    pub libelle_niveau: String,
    pub canal: String,
    pub destinataire: Option<String>,
    pub total_du: i64,
    pub penalites: i64,
    pub indemnites: i64,
    pub total_reclame: i64,
    /// Email : `a_envoyer`, `envoye`, `echec`.
    pub statut_envoi: Option<String>,
    pub erreur_envoi: Option<String>,
    pub factures: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneRelance {
    pub echeance_id: i64,
    pub document_id: i64,
    pub numero: Option<String>,
    pub nature: NatureEcheance,
    pub reste: i64,
    pub jours_retard: i64,
    pub penalites: i64,
    pub indemnite: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelanceDetail {
    #[serde(flatten)]
    pub resume: RelanceResume,
    pub objet: String,
    pub corps: String,
    pub note: Option<String>,
    pub date_limite: Option<String>,
    pub taux_penalites: i64,
    pub lignes: Vec<LigneRelance>,
}

/// Résultat d'une relance demandée : faite (et envoyée ou non), ou refusée.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultatRelance {
    pub client_id: i64,
    pub client_nom: String,
    pub relance: Option<RelanceResume>,
    pub erreur: Option<String>,
}

/// Suivi d'une échéance : litige, date convenue, commentaire.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieSuiviEcheance {
    #[serde(default)]
    pub litige: bool,
    #[serde(default)]
    pub motif_litige: Option<String>,
    #[serde(default)]
    pub date_report: Option<String>,
    #[serde(default)]
    pub motif_report: Option<String>,
    #[serde(default)]
    pub remarque: Option<String>,
}

/// Relances d'un client suspendues ou non.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SuspensionClient {
    pub suspendues: bool,
    pub motif: Option<String>,
}
