//! Données échangées avec l'écran : saisie, liste, document complet.

use crate::reglements::model::{AcompteRecu, CreditAvoir, PaiementDocument, PaiementResume};
use serde::{Deserialize, Serialize};

use super::mentions::Mention;
use super::rattachement::Rattachement;
use super::{Action, Etat, NatureAvoir, NatureFacture, TypeDocument};
use crate::catalogue::prix::OriginePrix;
use crate::clients::model::TypeClient;
use crate::i18n::Langue;
use crate::commun::calcul::{RemiseGlobale, TypeLigne};
use crate::tiers::adresses::TypeAdresse;

/// Ligne saisie dans la grille. Unités entières (voir commun::calcul).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieLigne {
    /// Ligne déjà enregistrée ; absent pour une nouvelle ligne.
    #[serde(default)]
    pub id: Option<i64>,
    #[serde(rename = "type")]
    pub type_ligne: TypeLigne,
    #[serde(default)]
    pub article_id: Option<i64>,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub designation: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub unite: Option<String>,
    #[serde(default)]
    pub nature: Option<String>,
    /// Millièmes.
    #[serde(default)]
    pub quantite: i64,
    /// 1/10 000 € HT.
    #[serde(default)]
    pub prix_unitaire: i64,
    /// Centièmes de %.
    #[serde(default)]
    pub remise: i64,
    #[serde(default)]
    pub taux_tva_id: Option<i64>,
    /// 1/10 000 € (marge).
    #[serde(default)]
    pub cout_unitaire: Option<i64>,
    /// Ligne d'origine (transfert) : posée par le serveur, jamais reçue de l'écran.
    #[serde(skip)]
    pub ligne_source_id: Option<i64>,
    /// Ligne de commande suivie (livraison) : posée par le serveur, jamais reçue de l'écran.
    #[serde(skip)]
    pub ligne_pilote_id: Option<i64>,
    /// Situation : avancement cumulé de la ligne (centièmes de %), saisi par l'utilisateur.
    #[serde(default)]
    pub avancement: Option<i64>,
    /// Montant HT imposé (acompte, situation, déduction), centimes : calculé par le serveur.
    #[serde(skip)]
    pub montant: Option<i64>,
    /// TVA imposée (déduction d'acompte), centimes.
    #[serde(skip)]
    pub tva: Option<i64>,
    /// Facture d'acompte déduite par cette ligne.
    #[serde(skip)]
    pub document_deduit_id: Option<i64>,
    /// Taux repris d'un autre document (acompte, déduction, avoir) : accepté tel quel.
    #[serde(skip)]
    pub taux_tva_fige: bool,
    /// Sous-ligne (étape C4b) : éco-contribution, unités offertes, article obligatoire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rattachement: Option<Rattachement>,
    /// Position, dans les lignes saisies, de la ligne à laquelle la sous-ligne se rattache.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rattachee_a: Option<usize>,
    /// Produit configuré (étape C7a) : copie de la configuration (JSON, version 1), jamais
    /// recalculée ; voir configurateur::configuration_json.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub configuration: Option<serde_json::Value>,
}

/// En-tête et lignes saisis (création ou modification).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieDocument {
    /// Ignoré en modification.
    #[serde(rename = "type", default)]
    pub type_document: TypeDocument,
    pub client_id: Option<i64>,
    pub date: String,
    #[serde(default)]
    pub adresse_facturation_id: Option<i64>,
    #[serde(default)]
    pub adresse_chantier_id: Option<i64>,
    #[serde(default)]
    pub contact_id: Option<i64>,
    #[serde(default)]
    pub objet: Option<String>,
    #[serde(default)]
    pub reference_client: Option<String>,
    #[serde(default)]
    pub commercial_id: Option<i64>,
    #[serde(default)]
    pub tarif_id: Option<i64>,
    #[serde(default)]
    pub condition_paiement_id: Option<i64>,
    #[serde(default)]
    pub date_validite: Option<String>,
    #[serde(default)]
    pub date_debut_travaux: Option<String>,
    #[serde(default)]
    pub duree_travaux: Option<String>,
    /// Commande : livraison prévue le ; facture : date de livraison ou d'exécution.
    #[serde(default)]
    pub date_livraison: Option<String>,
    #[serde(default)]
    pub hors_etablissement: bool,
    /// Retenue de garantie (centièmes de %, 5 % au plus) : devis, commande, facture.
    #[serde(default)]
    pub retenue_pourcent: i64,
    /// Retenue libérable le (facture) ; à défaut, un an après l'émission.
    #[serde(default)]
    pub date_echeance_retenue: Option<String>,
    /// Facture : catégorie de l'opération imposée (biens, services, mixte) ; à défaut, déduite des lignes.
    #[serde(default)]
    pub categorie_operation: Option<String>,
    /// Facture d'acompte d'un montant TTC fixe (centimes) ; sinon `acompte_pourcent`.
    #[serde(default)]
    pub acompte_montant_ttc: Option<i64>,
    /// Posés par le serveur (transferts), jamais reçus de l'écran.
    #[serde(skip)]
    pub nature: NatureFacture,
    #[serde(skip)]
    pub contrat_id: Option<i64>,
    #[serde(skip)]
    pub facture_origine_id: Option<i64>,
    #[serde(skip)]
    pub nature_avoir: Option<NatureAvoir>,
    #[serde(skip)]
    pub situation_numero: Option<i64>,
    #[serde(default)]
    pub gestion_dechets: Option<String>,
    /// Centièmes de %.
    #[serde(default)]
    pub acompte_pourcent: Option<i64>,
    #[serde(default)]
    pub remise_globale: RemiseGlobale,
    #[serde(default)]
    pub introduction: Option<String>,
    #[serde(default)]
    pub pied: Option<String>,
    #[serde(default)]
    pub notes_internes: Option<String>,
    /// Langue du document (PDF, e-mails) : celle du client à la création ; français si absente.
    #[serde(default)]
    pub langue: Langue,
    #[serde(default)]
    pub lignes: Vec<SaisieLigne>,
}

/// Ligne enregistrée.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ligne {
    pub id: i64,
    #[serde(rename = "type")]
    pub type_ligne: TypeLigne,
    pub article_id: Option<i64>,
    pub code: Option<String>,
    pub designation: String,
    pub description: Option<String>,
    pub unite: Option<String>,
    pub nature: Option<String>,
    pub quantite: i64,
    pub prix_unitaire: i64,
    pub remise: i64,
    pub taux_tva_id: Option<i64>,
    /// Centièmes de %, figé sur la ligne.
    pub taux_tva: i64,
    pub cout_unitaire: Option<i64>,
    pub montant: Option<i64>,
    pub tva: Option<i64>,
    pub avancement: Option<i64>,
    /// Centimes ; vide pour un titre ou un texte.
    pub total_ht: Option<i64>,
    pub ligne_source_id: Option<i64>,
    pub ligne_pilote_id: Option<i64>,
    pub document_deduit_id: Option<i64>,
    pub compte_vente: Option<String>,
    /// Sous-ligne (étape C4b) et la ligne à laquelle elle se rattache.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rattachement: Option<Rattachement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ligne_rattachee_id: Option<i64>,
    /// Copie de la configuration d'un produit configuré (étape C7a).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub configuration: Option<serde_json::Value>,
}

/// Ligne du récapitulatif de TVA.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneTva {
    pub taux_tva_id: Option<i64>,
    pub taux_tva: i64,
    pub libelle: Option<String>,
    pub base_ht: i64,
    pub remise: i64,
    pub deduction_ht: i64,
    pub deduction_tva: i64,
    pub net_ht: i64,
    pub tva: i64,
}

/// Totaux en centimes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Totaux {
    pub total_brut_ht: i64,
    pub remise_ht: i64,
    pub total_deductions_ht: i64,
    pub total_ht: i64,
    pub total_tva: i64,
    pub total_ttc: i64,
    pub retenue_garantie: i64,
    pub net_a_payer: i64,
    pub total_cout: i64,
    /// Total HT − coût des lignes qui ont un coût.
    pub marge: i64,
    /// « dont éco-contribution » : HT des lignes d'éco-contribution, et TTC (TVA par taux).
    #[serde(skip_serializing_if = "est_nul")]
    pub eco_contribution_ht: i64,
    #[serde(skip_serializing_if = "est_nul")]
    pub eco_contribution_ttc: i64,
}

fn est_nul(v: &i64) -> bool {
    *v == 0
}

/// Document lié (créé à partir de celui-ci, ou dont celui-ci est issu).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LienDocument {
    /// `source` (ce document en est issu) ou `suite` (créé à partir de ce document).
    pub sens: &'static str,
    #[serde(rename = "type")]
    pub type_document: TypeDocument,
    pub id: i64,
    pub numero: Option<String>,
    pub date: String,
    pub etat: Etat,
    pub total_ttc: i64,
    /// Facture annulée par un avoir d'annulation émis.
    pub annulee: bool,
}

/// Noms des éléments référencés, pour l'affichage.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibellesDocument {
    pub commercial: Option<String>,
    pub tarif: Option<String>,
    pub categorie_comptable: Option<String>,
}

/// Ligne de la liste des documents.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentResume {
    pub id: i64,
    #[serde(rename = "type")]
    pub type_document: TypeDocument,
    pub nature: NatureFacture,
    pub numero: Option<String>,
    pub date: String,
    pub etat: Etat,
    /// État affiché (« expire » pour un devis en attente dont la validité est dépassée).
    pub etat_affiche: String,
    pub client_id: i64,
    pub client_code: String,
    pub client_nom: String,
    pub objet: Option<String>,
    pub commercial: Option<String>,
    pub date_validite: Option<String>,
    pub date_echeance: Option<String>,
    pub date_livraison: Option<String>,
    pub total_ht: i64,
    pub total_ttc: i64,
    pub net_a_payer: i64,
    pub cree_le: String,
    /// Commande : avancement des livraisons.
    pub livraison: Option<EtatLivraison>,
    /// Numéro du document d'origine (la commande d'un bon de livraison, la facture d'un avoir).
    pub origine: Option<String>,
    pub situation_numero: Option<i64>,
    pub nature_avoir: Option<NatureAvoir>,
    /// Facture annulée par un avoir d'annulation émis.
    pub annulee: bool,
    /// Facture prévisionnelle : brouillon créé par l'échéancier.
    pub previsionnelle: bool,
    /// Facture émise non annulée : réglé, reste, retard (phase 6).
    pub paiement: Option<PaiementResume>,
    /// Facture, avoir : plateforme agréée ou e-reporting (phase 12).
    pub circuit: Option<crate::pdp::circuit::Circuit>,
    /// Facture, avoir émis par la plateforme (`b2b`, `b2g`) : où en est sa transmission.
    pub plateforme: Option<crate::pdp::circuit::EtatPlateforme>,
    pub modifiable: bool,
    pub supprimable: bool,
    pub dupliquable: bool,
}

/// Document complet.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentDetail {
    pub id: i64,
    #[serde(rename = "type")]
    pub type_document: TypeDocument,
    pub nature: NatureFacture,
    pub numero: Option<String>,
    pub date: String,
    pub etat: Etat,
    pub etat_affiche: String,
    pub client_id: i64,
    pub client_code: String,
    pub client_nom: String,
    pub client_type: TypeClient,
    pub client_siret: Option<String>,
    pub client_tva: Option<String>,
    /// Pays d'établissement du client (code ISO), figé ; absent sur les documents d'avant 0053.
    pub client_pays: Option<String>,
    /// Numéro d'identification d'un client établi hors de France (CUI, numéro BCE…).
    pub client_identifiant: Option<String>,
    pub adresse_facturation_id: Option<i64>,
    pub adresse_facturation: Option<String>,
    pub adresse_chantier_id: Option<i64>,
    pub adresse_chantier: Option<String>,
    pub contact_id: Option<i64>,
    pub contact: Option<String>,
    pub objet: Option<String>,
    pub reference_client: Option<String>,
    pub commercial_id: Option<i64>,
    pub tarif_id: Option<i64>,
    pub categorie_comptable_id: Option<i64>,
    pub taux_tva_defaut_id: Option<i64>,
    pub condition_paiement_id: Option<i64>,
    pub condition_paiement: Option<String>,
    pub date_echeance: Option<String>,
    pub date_validite: Option<String>,
    pub date_debut_travaux: Option<String>,
    pub duree_travaux: Option<String>,
    pub date_livraison: Option<String>,
    pub hors_etablissement: bool,
    pub gestion_dechets: Option<String>,
    pub acompte_pourcent: Option<i64>,
    pub date_acceptation: Option<String>,
    pub motif_refus: Option<String>,
    pub remise_globale: RemiseGlobale,
    pub retenue_pourcent: i64,
    pub date_echeance_retenue: Option<String>,
    pub categorie_operation: Option<String>,
    pub acompte_montant_ttc: Option<i64>,
    pub situation_numero: Option<i64>,
    pub contrat_id: Option<i64>,
    pub facture_origine_id: Option<i64>,
    pub nature_avoir: Option<NatureAvoir>,
    /// Facture annulée par un avoir d'annulation émis.
    pub annulee: bool,
    pub introduction: Option<String>,
    pub pied: Option<String>,
    pub notes_internes: Option<String>,
    /// Langue du document (PDF, e-mails), copiée du client à la création.
    pub langue: Langue,
    pub lignes: Vec<Ligne>,
    pub tva: Vec<LigneTva>,
    pub totaux: Totaux,
    /// Mentions figées (devis finalisé, facture émise) ou calculées pour un brouillon.
    pub mentions: Vec<Mention>,
    pub mentions_figees: bool,
    /// Points d'attention (non bloquants).
    pub avertissements: Vec<String>,
    /// Règles de validation des devis qui bloquent la finalisation (étape C7b).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub blocages: Vec<String>,
    pub actions: Vec<Action>,
    pub liens: Vec<LienDocument>,
    /// Suivi des livraisons, par ligne (commande, ou bon de livraison issu d'une commande).
    pub suivi: Vec<SuiviLigne>,
    /// Commande : avancement des livraisons.
    pub livraison: Option<EtatLivraison>,
    /// Facture, avoir : suivi de chaque ligne reprise (contrat facturé, facture créditée).
    pub facturation: Vec<SuiviFacture>,
    pub libelles: LibellesDocument,
    /// Facture émise non annulée : échéances et règlements (phase 6).
    pub paiement: Option<PaiementDocument>,
    /// Avoir émis : imputations et crédit restant au client.
    pub credit: Option<CreditAvoir>,
    /// Devis ou commande : acomptes reçus avant facture.
    pub acomptes_recus: Vec<AcompteRecu>,
    /// Facture, avoir : circuit de la facturation électronique (plateforme ou e-reporting, phase 12).
    pub circuit: Option<crate::pdp::circuit::Circuit>,
    /// Facture, avoir émis par la plateforme (`b2b`, `b2g`) : où en est sa transmission.
    pub plateforme: Option<crate::pdp::circuit::EtatPlateforme>,
    pub emis_le: Option<String>,
    pub cree_le: String,
    pub modifie_le: String,
}

/// Avancement des livraisons d'une commande (lignes suivies seulement).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EtatLivraison {
    /// Rien n'est encore livré.
    Aucune,
    Partielle,
    Complete,
    /// Aucune ligne à livrer (main-d'œuvre, services…).
    SansObjet,
}

/// Quantités livrées pour une ligne de commande (millièmes).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SuiviLigne {
    /// Ligne du document lu (ligne de commande, ou ligne du bon de livraison).
    pub ligne_id: i64,
    /// Quantité commandée.
    pub commande: i64,
    /// Livrée par les bons de livraison validés.
    pub livre: i64,
    /// Sur des bons de livraison en préparation (brouillons).
    pub en_preparation: i64,
    /// Reste à livrer : commandé − livré (0 au moins).
    pub reste: i64,
    /// Encore disponible pour un nouveau bon : commandé − livré − en préparation.
    pub disponible: i64,
    /// Ligne suivie par les livraisons (marchandises, ouvrages, lignes libres hors temps et forfaits).
    pub livrable: bool,
    /// Commande : déjà facturée (facture émise ou en brouillon) ; sa configuration est figée
    /// (sixième audit : « Configurer » restait proposé, puis l'enregistrement échouait).
    #[serde(default)]
    pub facturee: bool,
}

/// Suivi d'une ligne de facture (par rapport à sa ligne de contrat) ou d'avoir (par rapport à
/// la ligne de facture créditée). Montants en centimes, quantités en millièmes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SuiviFacture {
    pub ligne_id: i64,
    /// Montant HT de la ligne de référence (marché, ou ligne facturée).
    pub reference: i64,
    pub quantite_reference: i64,
    /// Déjà facturé (ou crédité) ailleurs : émis et brouillons antérieurs.
    pub montant_deja: i64,
    pub quantite_deja: i64,
    /// Situation : avancement cumulé déjà facturé.
    pub avancement_precedent: Option<i64>,
    /// Quantité que la ligne peut atteindre.
    pub quantite_max: i64,
    /// Montant HT que la ligne peut atteindre (avoir).
    pub montant_max: i64,
    /// Avoir : prix unitaire et remise de la ligne facturée, et montant imposé (situation) ;
    /// l'écran en déduit l'éco-contribution reprise (docs/calculs.md, règle 14).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prix_reference: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remise_reference: Option<i64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub forfait: bool,
}

/// Facture demandée sur un devis ou une commande.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DemandeFacture {
    #[serde(default)]
    pub nature: NatureFacture,
    /// Acompte : pourcentage (centièmes de %).
    #[serde(default)]
    pub acompte_pourcent: Option<i64>,
    /// Acompte : montant TTC fixe (centimes).
    #[serde(default)]
    pub acompte_montant_ttc: Option<i64>,
    /// Situation : avancement cumulé proposé pour toutes les lignes.
    #[serde(default)]
    pub avancement: Option<i64>,
    /// Date de la facture prévisionnelle (échéancier) ; aujourd'hui par défaut.
    #[serde(default)]
    pub date: Option<String>,
    #[serde(default)]
    pub condition_paiement_id: Option<i64>,
}

/// Bon de livraison validé à facturer (« + Nouveau › Facture »).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BonAFacturer {
    pub id: i64,
    pub numero: Option<String>,
    pub date: String,
    pub client_id: i64,
    pub client_nom: String,
    pub commande: Option<String>,
    pub total_ht: i64,
}

/// Devis ou commande à facturer, avec les factures possibles.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContratAFacturer {
    pub id: i64,
    #[serde(rename = "type")]
    pub type_document: TypeDocument,
    pub numero: Option<String>,
    pub date: String,
    pub client_nom: String,
    pub objet: Option<String>,
    pub total_ttc: i64,
    pub actions: Vec<Action>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AFacturer {
    pub bons: Vec<BonAFacturer>,
    pub contrats: Vec<ContratAFacturer>,
}

/// Échéance de facturation saisie (échéancier d'un devis ou d'une commande).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Echeance {
    #[serde(default)]
    pub id: Option<i64>,
    pub libelle: String,
    pub nature: NatureFacture,
    #[serde(default)]
    pub pourcent: Option<i64>,
    #[serde(default)]
    pub montant_ttc: Option<i64>,
    pub date_prevue: String,
    #[serde(default)]
    pub condition_paiement_id: Option<i64>,
    /// Lecture seule : facture créée pour cette échéance.
    #[serde(default)]
    pub facture_id: Option<i64>,
    #[serde(default)]
    pub facture_numero: Option<String>,
    #[serde(default)]
    pub facture_etat: Option<Etat>,
}

/// Échéance de la liste « Échéancier de commandes clients ».
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EcheanceListe {
    #[serde(flatten)]
    pub echeance: Echeance,
    pub document_id: i64,
    #[serde(rename = "typeDocument")]
    pub type_document: TypeDocument,
    pub document_numero: Option<String>,
    pub client_nom: String,
}

/// Ligne de commande restant à livrer (Liste des éléments en attente de livraison).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementALivrer {
    pub commande_id: i64,
    pub numero: Option<String>,
    pub date: String,
    pub date_livraison: Option<String>,
    pub client_id: i64,
    pub client_nom: String,
    pub objet: Option<String>,
    pub ligne_id: i64,
    pub code: Option<String>,
    pub designation: String,
    pub unite: Option<String>,
    pub commande: i64,
    pub livre: i64,
    pub en_preparation: i64,
    pub reste: i64,
    pub disponible: i64,
    /// Montant HT du reste à livrer (hors remise globale), en centimes.
    pub montant_ht_restant: i64,
}

/// Adresse proposée pour un document.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdresseDocument {
    pub id: i64,
    #[serde(rename = "type")]
    pub type_adresse: TypeAdresse,
    pub libelle: Option<String>,
    pub texte: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContactDocument {
    pub id: i64,
    pub nom: String,
    pub principal: bool,
}

/// Ce que l'écran doit savoir du client choisi : valeurs proposées, TVA imposée, blocage.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InfosClientDocument {
    pub id: i64,
    pub code: String,
    pub nom: String,
    #[serde(rename = "type")]
    pub type_client: TypeClient,
    pub bloque: bool,
    pub motif_blocage: Option<String>,
    pub alerte: Option<String>,
    pub archive: bool,
    pub adresses: Vec<AdresseDocument>,
    pub contacts: Vec<ContactDocument>,
    pub adresse_facturation_id: Option<i64>,
    pub adresse_chantier_id: Option<i64>,
    pub contact_id: Option<i64>,
    pub commercial_id: Option<i64>,
    pub tarif_id: Option<i64>,
    pub condition_paiement_id: Option<i64>,
    pub categorie_comptable_id: Option<i64>,
    pub categorie_comptable: Option<String>,
    /// Taux proposé pour une ligne libre (catégorie, sinon client, sinon taux par défaut).
    pub taux_tva_id: Option<i64>,
    /// Taux par défaut du client (ex. 10 % rénovation), appliqué à toutes les lignes.
    pub taux_client_id: Option<i64>,
    /// Taux imposé par la catégorie comptable : la TVA des lignes est verrouillée.
    pub taux_impose_id: Option<i64>,
    /// Franchise en base de TVA : pas de TVA sur les lignes.
    pub franchise: bool,
    /// Langue des documents du client, proposée pour le document.
    pub langue: Langue,
}

/// Article à ajouter dans la grille.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DemandeLigne {
    pub article_id: i64,
    /// Millièmes ; 1 par défaut.
    #[serde(default)]
    pub quantite: Option<i64>,
    /// Article configurable : les réponses saisies dans l'assistant (étape C7a).
    #[serde(default)]
    pub configuration: Option<crate::configurateur::etat::SaisieConfiguration>,
}

/// Contexte de prix et de TVA d'un document en cours de saisie.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContexteLignes {
    pub client_id: Option<i64>,
    pub tarif_id: Option<i64>,
    pub date: Option<String>,
    /// Langue du document (textes écrits dans les lignes : éco-contribution, unités offertes) ;
    /// à défaut, celle du client.
    #[serde(default)]
    pub langue: Option<Langue>,
}

/// Ligne prête à insérer : article, prix proposé (meilleur prix) et TVA selon la règle.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LignePreparee {
    pub ligne: SaisieLigne,
    /// Centièmes de %.
    pub taux_tva: i64,
    pub origine_prix: OriginePrix,
    pub libelle_prix: String,
    /// « Prix sur demande » : le prix de la ligne est à saisir.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sur_demande: bool,
    /// Sous-lignes à insérer après la ligne (éco-contribution, unités offertes, articles
    /// obligatoires avec leur propre éco-contribution), `rattachee_a` relatif à la ligne : vide.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sous_lignes: Vec<LignePreparee>,
    /// Autres articles liés, proposés (« Ajouter ») : jamais ajoutés d'office.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub suggestions: Vec<crate::catalogue::model::AssociationArticle>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub avertissements: Vec<String>,
}

/// Précisions d'un changement d'état (date d'acceptation, motif de refus).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetailsTransition {
    #[serde(default)]
    pub date: Option<String>,
    #[serde(default)]
    pub motif: Option<String>,
}

#[cfg(test)]
impl SaisieLigne {
    pub fn libre(designation: &str, quantite: i64, prix: i64, taux_tva_id: i64) -> Self {
        Self {
            type_ligne: TypeLigne::Libre,
            designation: designation.into(),
            quantite,
            prix_unitaire: prix,
            taux_tva_id: Some(taux_tva_id),
            ..Default::default()
        }
    }
}

impl SaisieDocument {
    /// Saisie d'un document existant, lignes comprises (identifiants et champs du serveur conservés).
    pub fn depuis(d: &DocumentDetail) -> Self {
        Self {
            type_document: d.type_document,
            client_id: Some(d.client_id),
            date: d.date.clone(),
            adresse_facturation_id: d.adresse_facturation_id,
            adresse_chantier_id: d.adresse_chantier_id,
            contact_id: d.contact_id,
            objet: d.objet.clone(),
            reference_client: d.reference_client.clone(),
            commercial_id: d.commercial_id,
            tarif_id: d.tarif_id,
            condition_paiement_id: d.condition_paiement_id,
            date_validite: d.date_validite.clone(),
            date_debut_travaux: d.date_debut_travaux.clone(),
            duree_travaux: d.duree_travaux.clone(),
            date_livraison: d.date_livraison.clone(),
            hors_etablissement: d.hors_etablissement,
            gestion_dechets: d.gestion_dechets.clone(),
            acompte_pourcent: d.acompte_pourcent,
            remise_globale: d.remise_globale,
            introduction: d.introduction.clone(),
            pied: d.pied.clone(),
            notes_internes: d.notes_internes.clone(),
            retenue_pourcent: d.retenue_pourcent,
            date_echeance_retenue: d.date_echeance_retenue.clone(),
            categorie_operation: d.categorie_operation.clone(),
            acompte_montant_ttc: d.acompte_montant_ttc,
            nature: d.nature,
            contrat_id: d.contrat_id,
            facture_origine_id: d.facture_origine_id,
            nature_avoir: d.nature_avoir,
            situation_numero: d.situation_numero,
            langue: d.langue,
            lignes: super::rattachement::saisies_depuis(&d.lignes),
        }
    }
}

impl SaisieLigne {
    /// Ligne enregistrée, avec son identifiant et ses champs posés par le serveur.
    pub fn depuis(l: &Ligne) -> Self {
        Self {
            id: Some(l.id),
            type_ligne: l.type_ligne,
            article_id: l.article_id,
            code: l.code.clone(),
            designation: l.designation.clone(),
            description: l.description.clone(),
            unite: l.unite.clone(),
            nature: l.nature.clone(),
            quantite: l.quantite,
            prix_unitaire: l.prix_unitaire,
            remise: l.remise,
            taux_tva_id: l.taux_tva_id,
            cout_unitaire: l.cout_unitaire,
            ligne_source_id: l.ligne_source_id,
            ligne_pilote_id: l.ligne_pilote_id,
            avancement: l.avancement,
            montant: l.montant,
            tva: l.tva,
            document_deduit_id: l.document_deduit_id,
            taux_tva_fige: false,
            rattachement: l.rattachement,
            // Position : posée par rattachement::saisies_depuis, qui voit toutes les lignes.
            rattachee_a: None,
            configuration: l.configuration.clone(),
        }
    }
}


