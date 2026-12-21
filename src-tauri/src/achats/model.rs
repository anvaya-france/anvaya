//! Structures des documents d'achat (étapes 7A, 7B et 7C).

use serde::{Deserialize, Serialize};

use super::{ActionAchat, EtatAchat, LieuLivraison, TypeAchat};
use crate::commun::calcul::TypeLigne;
use crate::i18n::Langue;

/// Ligne enregistrée.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneAchat {
    pub id: i64,
    #[serde(rename = "type")]
    pub type_ligne: TypeLigne,
    pub article_id: Option<i64>,
    /// Référence du fournisseur.
    pub code: Option<String>,
    pub designation: String,
    pub description: Option<String>,
    pub unite: Option<String>,
    pub nature: Option<String>,
    pub quantite: i64,
    pub prix_unitaire: i64,
    pub remise: i64,
    pub taux_tva_id: Option<i64>,
    pub taux_tva: i64,
    pub montant: Option<i64>,
    pub total_ht: Option<i64>,
    pub compte_achat: Option<String>,
    pub ligne_source_id: Option<i64>,
    pub ligne_pilote_id: Option<i64>,
    pub ligne_vente_id: Option<i64>,
}

/// Ligne envoyée par le formulaire.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieLigneAchat {
    #[serde(default)]
    pub id: Option<i64>,
    #[serde(rename = "type", default)]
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
    #[serde(default)]
    pub quantite: i64,
    #[serde(default)]
    pub prix_unitaire: i64,
    #[serde(default)]
    pub remise: i64,
    #[serde(default)]
    pub taux_tva_id: Option<i64>,
    #[serde(default)]
    pub montant: Option<i64>,
    #[serde(default)]
    pub compte_achat: Option<String>,
    /// Ligne copiée (transfert) : la ligne d'origine.
    #[serde(default)]
    pub ligne_source_id: Option<i64>,
    #[serde(default)]
    pub ligne_pilote_id: Option<i64>,
    /// Ligne de devis ou de commande client pour laquelle on commande.
    #[serde(default)]
    pub ligne_vente_id: Option<i64>,
}

#[cfg(test)]
impl SaisieLigneAchat {
    pub fn libre(designation: &str, quantite: i64, prix_unitaire: i64, taux_tva_id: i64) -> Self {
        Self { type_ligne: TypeLigne::Libre, designation: designation.into(), quantite, prix_unitaire, taux_tva_id: Some(taux_tva_id), ..Default::default() }
    }
}

/// En-tête et lignes envoyés par le formulaire.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieAchat {
    #[serde(rename = "type")]
    pub type_document: TypeAchat,
    pub fournisseur_id: Option<i64>,
    pub date: String,
    #[serde(default)]
    pub contact_id: Option<i64>,
    #[serde(default)]
    pub objet: Option<String>,
    #[serde(default)]
    pub reference_fournisseur: Option<String>,
    #[serde(default)]
    pub date_livraison: Option<String>,
    #[serde(default)]
    pub lieu_livraison: LieuLivraison,
    #[serde(default)]
    pub adresse_livraison: Option<String>,
    #[serde(default)]
    pub introduction: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub notes_internes: Option<String>,
    #[serde(default)]
    pub document_vente_id: Option<i64>,
    /// Facture ou avoir : son numéro chez le fournisseur (obligatoire pour l'enregistrer).
    #[serde(default)]
    pub numero_fournisseur: Option<String>,
    /// Facture ou avoir : reçu le.
    #[serde(default)]
    pub date_reception: Option<String>,
    /// Facture : à payer le ; vide : calculée d'après les conditions du fournisseur.
    #[serde(default)]
    pub date_echeance: Option<String>,
    /// Langue du document (PDF, e-mails). Absente : celle du fournisseur pour un nouveau document,
    /// inchangée pour une modification.
    #[serde(default)]
    pub langue: Option<Langue>,
    #[serde(default)]
    pub lignes: Vec<SaisieLigneAchat>,
}


/// Récapitulatif de TVA (TVA déductible).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TvaAchat {
    pub taux_tva_id: Option<i64>,
    pub taux_tva: i64,
    pub base_ht: i64,
    pub tva: i64,
}

/// Document lié (demande de prix d'une commande, commande d'une réception…).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LienAchat {
    /// `source` : ce document en est issu ; `suite` : créé à partir de ce document.
    pub sens: String,
    #[serde(rename = "type")]
    pub type_document: TypeAchat,
    pub id: i64,
    pub numero: Option<String>,
    pub date: String,
    pub etat: EtatAchat,
    pub total_ht: i64,
}

/// Devis ou commande client d'origine.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrigineVente {
    pub id: i64,
    #[serde(rename = "type")]
    pub type_document: crate::ventes::TypeDocument,
    pub numero: Option<String>,
    pub client_nom: String,
}

/// Fichier archivé (PDF envoyé au fournisseur…).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FichierAchat {
    pub id: i64,
    pub version: i64,
    pub origine: String,
    pub nom_fichier: String,
    pub mime: String,
    pub taille: i64,
    pub cree_le: String,
}

/// Avancement des réceptions d'une commande, calculé d'après les réceptions validées (rien
/// n'est enregistré, comme les livraisons des ventes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EtatReception {
    /// Rien à recevoir (prestations, sous-traitance, forfaits).
    SansObjet,
    Aucune,
    Partielle,
    Complete,
}

/// Suivi d'une ligne de commande (ou, sur une réception, de la ligne de commande reçue).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SuiviLigneAchat {
    pub ligne_id: i64,
    /// Quantité commandée.
    pub commande: i64,
    /// Reçue (réceptions validées).
    pub recu: i64,
    /// Sur des réceptions en brouillon.
    pub en_preparation: i64,
    /// Commandé − reçu (jamais négatif).
    pub reste: i64,
    /// Reste − en préparation : ce qu'une nouvelle réception reprend.
    pub disponible: i64,
    /// La ligne se reçoit (marchandise ; pas une prestation ni un forfait).
    pub recevable: bool,
    /// Facturé (lignes de factures fournisseurs, brouillons compris) (7C).
    pub facture: i64,
}

/// Ce qu'une ligne de facture fournisseur dit d'anormal face à la commande : facturé plus que
/// reçu (ou commandé), prix différent de la commande. Un signal, pas un refus.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ControleLigne {
    pub ligne_id: i64,
    pub message: String,
}

/// Ligne d'article d'une facture enregistrée dont le prix net diffère du prix connu chez ce
/// fournisseur (au-delà de l'écart toléré) : « Mettre à jour le prix d'achat ».
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EcartPrix {
    pub ligne_id: i64,
    pub article_id: i64,
    pub code: Option<String>,
    pub designation: String,
    /// Prix connu chez ce fournisseur (absent : il ne vendait pas encore l'article).
    pub ancien_prix: Option<i64>,
    pub ancienne_remise: Option<i64>,
    pub ancien_net: Option<i64>,
    pub nouveau_prix: i64,
    pub nouvelle_remise: i64,
    pub nouveau_net: i64,
    /// Fournisseur principal de l'article : son prix d'achat suivra.
    pub principal: bool,
}

/// Ligne de commande qui reste à recevoir (page « Éléments à recevoir »).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementARecevoir {
    pub commande_id: i64,
    pub numero: Option<String>,
    pub date: String,
    pub date_livraison: Option<String>,
    /// La livraison souhaitée est passée.
    pub en_retard: bool,
    pub fournisseur_id: i64,
    pub fournisseur_nom: String,
    pub objet: Option<String>,
    /// Devis ou commande client pour lequel on a commandé.
    pub origine_vente: Option<String>,
    pub ligne_id: i64,
    pub code: Option<String>,
    pub designation: String,
    pub unite: Option<String>,
    pub commande: i64,
    pub recu: i64,
    pub en_preparation: i64,
    pub reste: i64,
    pub montant_ht_restant: i64,
}

/// Achats d'une ligne de devis ou de commande client : commandé et reçu, par article.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SuiviAchatVente {
    pub ligne_vente_id: i64,
    pub article_id: Option<i64>,
    pub code: Option<String>,
    pub designation: String,
    pub unite: Option<String>,
    /// Commandé (commandes non annulées).
    pub commande: i64,
    /// Reçu (réceptions validées).
    pub recu: i64,
}

/// Document complet.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentAchat {
    pub id: i64,
    #[serde(rename = "type")]
    pub type_document: TypeAchat,
    pub numero: Option<String>,
    pub date: String,
    pub etat: EtatAchat,
    pub fournisseur_id: i64,
    pub fournisseur_code: String,
    pub fournisseur_nom: String,
    pub fournisseur_siret: Option<String>,
    /// Numéro d'identification d'un fournisseur établi hors de France (CUI, numéro BCE…).
    pub fournisseur_identifiant: Option<String>,
    pub fournisseur_tva: Option<String>,
    pub fournisseur_adresse: Option<String>,
    pub notre_numero_client: Option<String>,
    pub contact_id: Option<i64>,
    pub contact: Option<String>,
    pub objet: Option<String>,
    pub reference_fournisseur: Option<String>,
    pub date_livraison: Option<String>,
    pub lieu_livraison: LieuLivraison,
    pub adresse_livraison: Option<String>,
    pub categorie_comptable_id: Option<i64>,
    pub condition_paiement_id: Option<i64>,
    pub condition_paiement: Option<String>,
    pub document_vente_id: Option<i64>,
    pub origine_vente: Option<OrigineVente>,
    /// Facture ou avoir : son numéro chez le fournisseur, reçu le, à payer le, enregistré le.
    pub numero_fournisseur: Option<String>,
    pub date_reception: Option<String>,
    pub date_echeance: Option<String>,
    pub enregistre_le: Option<String>,
    /// Facture : lignes qui s'écartent de la commande (quantité, prix).
    pub controles: Vec<ControleLigne>,
    /// Facture enregistrée : prix d'achat à mettre à jour.
    pub ecarts_prix: Vec<EcartPrix>,
    /// Facture ou avoir enregistré : ce qui est payé (imputé) et ce qui reste (7D).
    pub reglement: Option<ReglementAchat>,
    pub motif: Option<String>,
    pub introduction: Option<String>,
    pub notes: Option<String>,
    pub notes_internes: Option<String>,
    /// Langue du document (PDF, e-mails), copiée du fournisseur à la création.
    pub langue: Langue,
    pub total_ht: i64,
    pub total_tva: i64,
    pub total_ttc: i64,
    pub tva: Vec<TvaAchat>,
    pub lignes: Vec<LigneAchat>,
    /// Commande : suivi de ses lignes ; réception : suivi des lignes de commande reçues.
    pub suivi: Vec<SuiviLigneAchat>,
    /// Commande : avancement des réceptions.
    pub reception: Option<EtatReception>,
    pub liens: Vec<LienAchat>,
    pub fichiers: Vec<FichierAchat>,
    pub actions: Vec<ActionAchat>,
    pub envoye_le: Option<String>,
    pub cree_le: String,
    pub modifie_le: String,
}

/// Ligne des listes.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentAchatResume {
    pub id: i64,
    #[serde(rename = "type")]
    pub type_document: TypeAchat,
    pub numero: Option<String>,
    pub date: String,
    pub etat: EtatAchat,
    pub fournisseur_id: i64,
    pub fournisseur_code: String,
    pub fournisseur_nom: String,
    pub objet: Option<String>,
    pub reference_fournisseur: Option<String>,
    pub date_livraison: Option<String>,
    pub total_ht: i64,
    pub total_ttc: i64,
    /// Numéro du devis ou de la commande client d'origine.
    pub origine_vente: Option<String>,
    /// Numéro du document d'achat d'origine (la commande d'une réception).
    pub source_numero: Option<String>,
    /// Facture ou avoir : son numéro chez le fournisseur et son échéance.
    pub numero_fournisseur: Option<String>,
    pub date_echeance: Option<String>,
    /// Facture ou avoir enregistré : reste à payer (à imputer pour un avoir) (7D).
    pub reste: Option<i64>,
    /// Commande : avancement des réceptions.
    pub reception: Option<EtatReception>,
    pub modifiable: bool,
    pub supprimable: bool,
    /// Réception validée pas encore facturée (« Facturer la sélection »).
    pub facturable: bool,
}

/// Article choisi dans une ligne : ce que le fournisseur en dit (référence, prix net,
/// conditionnement) et ce que l'article en dit (désignation, unité, TVA, compte d'achat).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneAchatPreparee {
    pub article_id: i64,
    pub code: Option<String>,
    pub designation: String,
    pub description: Option<String>,
    pub unite: Option<String>,
    pub nature: Option<String>,
    pub prix_unitaire: i64,
    pub remise: i64,
    pub taux_tva_id: Option<i64>,
    pub taux_tva: i64,
    pub compte_achat: Option<String>,
    /// Multiple de commande du fournisseur (millièmes).
    pub conditionnement: Option<i64>,
    /// Le prix vient de ce fournisseur (sinon : le prix d'achat de l'article, ou rien).
    pub prix_du_fournisseur: bool,
}

/// « Commander aux fournisseurs » : une ligne du devis ou de la commande client à commander.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneACommander {
    /// Ligne de vente (pour un composant d'ouvrage : la ligne de l'ouvrage).
    pub ligne_vente_id: i64,
    pub article_id: i64,
    pub code: String,
    pub designation: String,
    pub unite: Option<String>,
    /// Quantité vendue (composants : quantité de l'ouvrage × quantité du composant).
    pub quantite_vendue: i64,
    /// Déjà commandée pour cette ligne (commandes non annulées).
    pub quantite_commandee: i64,
    /// Proposée : le reste, arrondi au conditionnement du fournisseur proposé.
    pub quantite_proposee: i64,
    pub fournisseur_id: Option<i64>,
    /// Les fournisseurs de l'article, le principal d'abord.
    pub fournisseurs: Vec<FournisseurPropose>,
    /// Composant d'un ouvrage : la désignation de l'ouvrage.
    pub ouvrage: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FournisseurPropose {
    pub fournisseur_id: i64,
    pub nom: String,
    pub reference: Option<String>,
    pub prix_net: i64,
    pub conditionnement: Option<i64>,
    pub principal: bool,
}

/// Ce que « Commander aux fournisseurs » propose pour un devis ou une commande client.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PropositionCommandes {
    pub document_vente_id: i64,
    pub numero: Option<String>,
    pub client_nom: String,
    /// Adresse du chantier du document de vente (livraison sur le chantier), s'il y en a une.
    pub adresse_chantier: Option<String>,
    pub lignes: Vec<LigneACommander>,
    /// Lignes qui ne se commandent pas ici (ouvrage aux composants calculés…).
    pub avertissements: Vec<String>,
}

/// Une ligne choisie dans « Commander aux fournisseurs ».
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChoixCommande {
    pub ligne_vente_id: i64,
    pub article_id: i64,
    pub fournisseur_id: i64,
    pub quantite: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DemandeCommandes {
    pub document_vente_id: i64,
    pub lieu_livraison: LieuLivraison,
    pub date_livraison: Option<String>,
    pub lignes: Vec<ChoixCommande>,
}

// ---------------------------------------------------------------------------
// Paiements fournisseurs (étape 7D)
// ---------------------------------------------------------------------------

/// Échéance d'une facture fournisseur enregistrée, avec ce qui reste à payer.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EcheanceFournisseur {
    pub id: i64,
    pub document_id: i64,
    /// Notre numéro (FF…) et celui du fournisseur.
    pub numero: Option<String>,
    pub numero_fournisseur: Option<String>,
    pub fournisseur_id: i64,
    pub fournisseur_nom: String,
    pub date_facture: String,
    pub date_echeance: String,
    pub montant: i64,
    pub reste: i64,
    pub moyen_prevu: Option<String>,
    pub en_retard: bool,
    /// Le fournisseur a un IBAN valide : l'échéance peut partir par virement SEPA.
    pub iban: bool,
}

/// Avoir du fournisseur encore à imputer (crédit chez lui).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AvoirDisponible {
    pub id: i64,
    pub numero: Option<String>,
    pub numero_fournisseur: Option<String>,
    pub date: String,
    pub montant: i64,
    pub libre: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieAffectationFournisseur {
    pub echeance_id: i64,
    pub montant: i64,
}

/// Avoir imputé sur une échéance en payant.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieImputationAvoir {
    pub avoir_id: i64,
    pub echeance_id: i64,
    pub montant: i64,
}

/// « Payer » : un paiement (montant nul si les avoirs suffisent), ce qu'il solde, et les avoirs
/// imputés d'abord.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisiePaiement {
    pub fournisseur_id: Option<i64>,
    pub date: String,
    pub moyen: String,
    #[serde(default)]
    pub montant: i64,
    #[serde(default)]
    pub banque_id: Option<i64>,
    #[serde(default)]
    pub reference: Option<String>,
    /// Traite : son échéance (débitée ce jour-là).
    #[serde(default)]
    pub date_debit: Option<String>,
    #[serde(default)]
    pub remarque: Option<String>,
    #[serde(default)]
    pub affectations: Vec<SaisieAffectationFournisseur>,
    #[serde(default)]
    pub avoirs: Vec<SaisieImputationAvoir>,
}

/// Remboursement reçu du fournisseur sur un avoir.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieRemboursement {
    pub avoir_id: i64,
    pub date: String,
    pub moyen: String,
    pub montant: i64,
    #[serde(default)]
    pub banque_id: Option<i64>,
    #[serde(default)]
    pub reference: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaiementResume {
    pub id: i64,
    pub numero: String,
    /// `paiement` ou `remboursement` (reçu du fournisseur).
    pub sens: String,
    pub fournisseur_id: i64,
    pub fournisseur_nom: String,
    pub date: String,
    pub moyen: String,
    pub moyen_libelle: String,
    pub montant: i64,
    /// Ce qui en est affecté à des factures (ou, pour un remboursement, à un avoir).
    pub affecte: i64,
    pub banque: Option<String>,
    pub reference: Option<String>,
    pub date_debit: Option<String>,
    pub virement_id: Option<i64>,
    pub virement_numero: Option<String>,
    /// Chèque émis pas encore débité.
    pub a_debiter: bool,
}

/// Ce qu'un paiement solde (ou un avoir imputé en payant).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AffectationFournisseur {
    pub id: i64,
    /// `paiement` ou `avoir`.
    pub credit_type: String,
    pub paiement_id: Option<i64>,
    pub paiement_numero: Option<String>,
    pub avoir_id: Option<i64>,
    pub avoir_numero: Option<String>,
    /// La facture soldée (absente pour un remboursement reçu).
    pub document_id: Option<i64>,
    pub facture_numero: Option<String>,
    pub numero_fournisseur: Option<String>,
    pub montant: i64,
    pub date: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaiementDetail {
    #[serde(flatten)]
    pub resume: PaiementResume,
    pub banque_id: Option<i64>,
    pub remarque: Option<String>,
    pub affectations: Vec<AffectationFournisseur>,
    /// Pas dans un virement SEPA exporté.
    pub supprimable: bool,
    /// Le virement SEPA est déjà exporté (le fichier est à la banque).
    pub virement_exporte: bool,
}

/// Résultat de « Payer » : le paiement créé (aucun si les avoirs suffisaient) et le nombre
/// d'imputations d'avoirs.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultatPaiement {
    pub paiement: Option<PaiementDetail>,
    pub avoirs_imputes: usize,
}

/// Paiements d'une facture ou imputations d'un avoir (fiche du document).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReglementAchat {
    pub montant: i64,
    /// Payé (facture) ou imputé et remboursé (avoir).
    pub regle: i64,
    pub reste: i64,
    pub date_echeance: Option<String>,
    pub affectations: Vec<AffectationFournisseur>,
}

/// Un virement SEPA à préparer : notre banque, sa date d'exécution, les échéances à payer.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieVirement {
    pub banque_id: Option<i64>,
    pub date_execution: String,
    pub echeances: Vec<SaisieAffectationFournisseur>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VirementSepa {
    pub id: i64,
    pub numero: String,
    pub banque_id: i64,
    pub banque_nom: String,
    pub date_execution: String,
    pub format: String,
    /// `prepare` ou `exporte`.
    pub etat: String,
    pub nombre: i64,
    pub total: i64,
    pub nom_fichier: String,
    pub cree_le: String,
    pub exporte_le: Option<String>,
    /// Fiche seulement : les paiements du virement.
    pub paiements: Vec<PaiementResume>,
}

/// Mouvement du compte d'un fournisseur : une facture (ce qu'on lui doit), un avoir, un paiement
/// ou un remboursement reçu.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MouvementFournisseur {
    pub date: String,
    /// `facture`, `avoir`, `paiement`, `remboursement`.
    #[serde(rename = "type")]
    pub type_mouvement: String,
    pub id: i64,
    pub numero: Option<String>,
    pub libelle: String,
    /// Ce qu'on lui doit de plus (facture, remboursement reçu).
    pub du: i64,
    /// Ce qui le règle (paiement, avoir).
    pub regle: i64,
    /// Ce qu'on lui doit après ce mouvement (négatif : crédit chez lui).
    pub solde: i64,
}

/// Compte d'un fournisseur à une date.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompteFournisseur {
    pub fournisseur_id: i64,
    pub au: String,
    /// Factures restant à payer, en retard, avoirs à imputer, solde (ce qu'on lui doit).
    pub a_payer: i64,
    pub en_retard: i64,
    pub avoirs: i64,
    pub solde: i64,
    pub mouvements: Vec<MouvementFournisseur>,
}
