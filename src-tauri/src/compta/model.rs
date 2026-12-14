//! Structures de la comptabilité (phase 10).

use serde::{Deserialize, Serialize};

/// Ligne d'une écriture automatique calculée (montants en centimes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LigneCalculee {
    pub compte: String,
    pub client_id: Option<i64>,
    pub fournisseur_id: Option<i64>,
    pub libelle: String,
    pub debit: i64,
    pub credit: i64,
    pub echeance: Option<String>,
}

/// Écriture automatique calculée depuis sa source.
#[derive(Debug, Clone)]
pub struct EcritureCalculee {
    /// Clé de l'écriture dans sa source (`vente:12`, `reglement:5:rejet`…).
    pub cle: String,
    pub journal: String,
    /// Date de la pièce (la date de l'écriture la suit, sauf période verrouillée).
    pub date: String,
    pub piece_ref: String,
    pub libelle: String,
    pub lignes: Vec<LigneCalculee>,
}

/// Compte, client, fournisseur, échéance et libellé d'une ligne : deux montants de même clé
/// s'additionnent.
type CleMouvement = (String, Option<i64>, Option<i64>, Option<String>, String);

/// Montants d'une écriture en construction, positifs au débit.
#[derive(Debug, Default)]
pub struct Mouvements {
    lignes: Vec<(CleMouvement, i64)>,
}

/// Le tiers d'une ligne : client ou fournisseur.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tiers {
    pub client_id: Option<i64>,
    pub fournisseur_id: Option<i64>,
}

impl Tiers {
    pub const AUCUN: Tiers = Tiers { client_id: None, fournisseur_id: None };

    pub fn client(id: i64) -> Self {
        Tiers { client_id: Some(id), fournisseur_id: None }
    }

    pub fn fournisseur(id: i64) -> Self {
        Tiers { client_id: None, fournisseur_id: Some(id) }
    }
}

impl Mouvements {
    pub fn ajouter(&mut self, compte: &str, tiers: Tiers, echeance: Option<&str>, libelle: &str, montant: i64) {
        if montant == 0 {
            return;
        }
        let cle = (compte.to_string(), tiers.client_id, tiers.fournisseur_id, echeance.map(str::to_string), libelle.to_string());
        match self.lignes.iter_mut().find(|(c, _)| *c == cle) {
            Some((_, m)) => *m += montant,
            None => self.lignes.push((cle, montant)),
        }
    }

    pub fn debit(&mut self, compte: &str, tiers: Tiers, echeance: Option<&str>, libelle: &str, montant: i64) {
        self.ajouter(compte, tiers, echeance, libelle, montant);
    }

    pub fn credit(&mut self, compte: &str, tiers: Tiers, echeance: Option<&str>, libelle: &str, montant: i64) {
        self.ajouter(compte, tiers, echeance, libelle, -montant);
    }

    /// Débit moins crédit : zéro pour une écriture équilibrée.
    pub fn solde(&self) -> i64 {
        self.lignes.iter().map(|(_, m)| m).sum()
    }

    pub fn est_vide(&self) -> bool {
        self.lignes.iter().all(|(_, m)| *m == 0)
    }

    /// Les lignes, débits d'abord (dans l'ordre d'ajout), sans montant nul.
    pub fn en_lignes(self) -> Vec<LigneCalculee> {
        let mut debits = Vec::new();
        let mut credits = Vec::new();
        for ((compte, client_id, fournisseur_id, echeance, libelle), m) in self.lignes {
            let ligne = LigneCalculee { compte, client_id, fournisseur_id, libelle, debit: m.max(0), credit: (-m).max(0), echeance };
            match m.signum() {
                1 => debits.push(ligne),
                -1 => credits.push(ligne),
                _ => {}
            }
        }
        debits.extend(credits);
        debits
    }
}

/// Lien vers la source d'une écriture automatique.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LienSource {
    pub route: String,
    pub libelle: String,
}

/// Ligne de la liste des écritures.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EcritureResume {
    pub id: i64,
    pub journal: String,
    pub date: String,
    pub piece_ref: String,
    pub piece_date: String,
    pub libelle: String,
    pub origine: String,
    pub source: Option<String>,
    /// `normale` ou `contrepassation`.
    pub role: String,
    pub numero: Option<String>,
    pub validee: bool,
    /// Total des débits (égal à celui des crédits).
    pub total: i64,
    pub lien: Option<LienSource>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneEcriture {
    pub id: i64,
    pub compte: String,
    pub compte_libelle: String,
    pub client_id: Option<i64>,
    pub fournisseur_id: Option<i64>,
    /// Compte auxiliaire : le code du client ou du fournisseur, et son nom.
    pub tiers_code: Option<String>,
    pub tiers_nom: Option<String>,
    pub libelle: String,
    pub debit: i64,
    pub credit: i64,
    pub echeance: Option<String>,
    /// Code de lettrage (étape 10D) ; `partiel` si son groupe ne se solde pas.
    pub lettrage: Option<String>,
    pub lettrage_partiel: bool,
}

/// Fiche d'une écriture.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ecriture {
    #[serde(flatten)]
    pub resume: EcritureResume,
    pub exercice: String,
    pub contrepassation_de: Option<i64>,
    pub validee_le: Option<String>,
    pub cree_le: String,
    pub modifie_le: String,
    pub lignes: Vec<LigneEcriture>,
}

/// Ce qui empêche ou fausse une écriture automatique.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Anomalie {
    pub source: String,
    /// `erreur` : l'écriture n'est pas faite ; `avertissement` : elle est faite, à vérifier.
    pub gravite: String,
    pub message: String,
    pub lien: Option<LienSource>,
}

/// Page « Écritures ».
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableauEcritures {
    pub ecritures: Vec<EcritureResume>,
    pub anomalies: Vec<Anomalie>,
    pub actualisation: Actualisation,
}

/// Ce que l'actualisation a changé.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Actualisation {
    pub creees: usize,
    pub modifiees: usize,
    pub supprimees: usize,
    pub contrepassations: usize,
    /// Exercices créés pour des pièces datées après le dernier (« du … au … »).
    pub exercices_crees: Vec<String>,
}

/// Préférences › Comptabilité.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParametresCompta {
    /// Début de la comptabilité dans anvaya.
    pub debut: String,
    /// Comptabilité validée jusqu'à ce jour (étape 10D) ; lecture seule ici.
    #[serde(default)]
    pub date_verrouillage: Option<String>,
    pub journal_ventes: String,
    pub journal_achats: String,
    pub journal_banque: String,
    pub journal_caisse: String,
    pub journal_od: String,
    pub journal_ouverture: String,
    /// Une écriture est validée : le début ne change plus.
    #[serde(default)]
    pub debut_fige: bool,
}

// ---------------------------------------------------------------------------
// Écritures manuelles (étape 10C)
// ---------------------------------------------------------------------------

/// Ligne d'une écriture saisie (montants en centimes : un débit ou un crédit).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieLigneEcriture {
    #[serde(default)]
    pub compte: String,
    #[serde(default)]
    pub client_id: Option<i64>,
    #[serde(default)]
    pub fournisseur_id: Option<i64>,
    /// Vide : le libellé de l'écriture.
    #[serde(default)]
    pub libelle: String,
    #[serde(default)]
    pub debit: i64,
    #[serde(default)]
    pub credit: i64,
    #[serde(default)]
    pub echeance: Option<String>,
}

/// Écriture saisie : formulaire « Écriture comptable », ou une pièce de la saisie au kilomètre.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieEcriture {
    pub journal: String,
    pub date: String,
    pub piece_ref: String,
    pub libelle: String,
    pub lignes: Vec<SaisieLigneEcriture>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompteRef {
    pub numero: String,
    pub libelle: String,
    pub actif: bool,
    /// Compte collectif des clients ou des fournisseurs : le tiers y est obligatoire.
    pub collectif: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TiersRef {
    /// `client` ou `fournisseur`.
    pub genre: String,
    pub id: i64,
    pub code: String,
    pub nom: String,
    pub collectif: String,
    pub archive: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JournalRef {
    pub code: String,
    pub libelle: String,
    #[serde(rename = "type")]
    pub type_journal: String,
    pub actif: bool,
}

/// Ce que la saisie et les états proposent : comptes, tiers, journaux, période ouverte.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Referentiel {
    pub comptes: Vec<CompteRef>,
    pub tiers: Vec<TiersRef>,
    pub journaux: Vec<JournalRef>,
    pub debut: String,
    pub date_verrouillage: Option<String>,
    /// Exercice en cours (« début|fin »), pour les périodes proposées.
    pub exercice: Option<String>,
    pub journal_od: String,
}

// ---------------------------------------------------------------------------
// États (étape 10C)
// ---------------------------------------------------------------------------

/// Comptes généraux, ou comptes auxiliaires des clients ou des fournisseurs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GenreEtat {
    #[default]
    Generale,
    Clients,
    Fournisseurs,
}

/// Période et périmètre d'un état.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FiltreEtat {
    pub du: String,
    pub au: String,
    /// Écritures validées seulement.
    #[serde(default)]
    pub validees: bool,
    #[serde(default)]
    pub genre: GenreEtat,
    /// Plage de comptes (« 4 » à « 5 » : tous les comptes commençant par 4 ou 5).
    #[serde(default)]
    pub compte_de: Option<String>,
    #[serde(default)]
    pub compte_a: Option<String>,
    /// Un compte précis (consultation).
    #[serde(default)]
    pub compte: Option<String>,
    #[serde(default)]
    pub client_id: Option<i64>,
    #[serde(default)]
    pub fournisseur_id: Option<i64>,
    #[serde(default)]
    pub journal: Option<String>,
}

/// Ligne d'un compte du grand livre ou de la consultation.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MouvementCompte {
    pub ecriture_id: i64,
    pub date: String,
    pub journal: String,
    pub piece_ref: String,
    pub compte: String,
    pub tiers_code: Option<String>,
    pub libelle: String,
    pub debit: i64,
    pub credit: i64,
    /// Solde progressif (débit − crédit), report compris.
    pub solde: i64,
    pub echeance: Option<String>,
    pub validee: bool,
    /// Code de lettrage (étape 10D) ; `partiel` si son groupe ne se solde pas.
    pub lettrage: Option<String>,
    pub lettrage_partiel: bool,
}

/// Un compte (général ou auxiliaire) et ses mouvements de la période.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompteMouvemente {
    /// Numéro du compte, ou code du client ou du fournisseur.
    pub numero: String,
    pub libelle: String,
    pub client_id: Option<i64>,
    pub fournisseur_id: Option<i64>,
    /// Solde au début de la période (débit − crédit).
    pub report: i64,
    pub mouvements: Vec<MouvementCompte>,
    pub debit: i64,
    pub credit: i64,
    /// Solde à la fin de la période.
    pub solde: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GrandLivre {
    pub comptes: Vec<CompteMouvemente>,
    pub debit: i64,
    pub credit: i64,
}

/// Soldes d'ouverture et de clôture, du côté où ils tombent.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MontantsBalance {
    pub ouverture_debit: i64,
    pub ouverture_credit: i64,
    pub debit: i64,
    pub credit: i64,
    pub solde_debit: i64,
    pub solde_credit: i64,
}

impl MontantsBalance {
    pub fn ajouter(&mut self, autre: &MontantsBalance) {
        self.ouverture_debit += autre.ouverture_debit;
        self.ouverture_credit += autre.ouverture_credit;
        self.debit += autre.debit;
        self.credit += autre.credit;
        self.solde_debit += autre.solde_debit;
        self.solde_credit += autre.solde_credit;
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneBalance {
    pub numero: String,
    pub libelle: String,
    pub client_id: Option<i64>,
    pub fournisseur_id: Option<i64>,
    #[serde(flatten)]
    pub montants: MontantsBalance,
}

/// Sous-total d'une classe (balance générale).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TotalClasse {
    pub classe: String,
    pub libelle: String,
    #[serde(flatten)]
    pub montants: MontantsBalance,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Balance {
    pub genre: GenreEtat,
    pub lignes: Vec<LigneBalance>,
    pub classes: Vec<TotalClasse>,
    pub total: MontantsBalance,
}

/// Une ligne du journal centralisateur : un journal, un mois.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneCentralisateur {
    pub journal: String,
    pub journal_libelle: String,
    /// `AAAA-MM`.
    pub mois: String,
    pub ecritures: i64,
    pub debit: i64,
    pub credit: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Centralisateur {
    pub lignes: Vec<LigneCentralisateur>,
    pub ecritures: i64,
    pub debit: i64,
    pub credit: i64,
}

/// Ligne du détail d'un journal.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneJournal {
    pub ecriture_id: i64,
    pub date: String,
    pub piece_ref: String,
    pub numero: Option<String>,
    pub compte: String,
    pub compte_libelle: String,
    pub tiers_code: Option<String>,
    pub libelle: String,
    pub debit: i64,
    pub credit: i64,
    pub validee: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DetailJournal {
    pub journal: String,
    pub libelle: String,
    pub lignes: Vec<LigneJournal>,
    pub debit: i64,
    pub credit: i64,
}

// ---------------------------------------------------------------------------
// Lettrage (étape 10D)
// ---------------------------------------------------------------------------

/// Lignes montrées par la page « Lettrage ».
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VueLettrage {
    /// Non lettrées et lettrées en partie.
    #[default]
    ALettrer,
    Toutes,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FiltreLettrage {
    pub compte: String,
    #[serde(default)]
    pub client_id: Option<i64>,
    #[serde(default)]
    pub fournisseur_id: Option<i64>,
    #[serde(default)]
    pub vue: VueLettrage,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LigneLettrage {
    pub id: i64,
    pub ecriture_id: i64,
    pub date: String,
    pub journal: String,
    pub piece_ref: String,
    pub libelle: String,
    pub client_id: Option<i64>,
    pub fournisseur_id: Option<i64>,
    pub tiers_code: Option<String>,
    pub debit: i64,
    pub credit: i64,
    pub echeance: Option<String>,
    pub lettrage: Option<String>,
    /// Le groupe de ce code ne se solde pas (lettrage partiel).
    pub partiel: bool,
    /// Lettrée par l'utilisateur (sinon d'après les affectations).
    pub manuel: bool,
    pub date_lettrage: Option<String>,
    pub validee: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableauLettrage {
    pub compte: String,
    pub compte_libelle: String,
    pub lignes: Vec<LigneLettrage>,
    /// Solde (débit − crédit) des lignes non lettrées du compte (et du tiers choisi).
    pub solde_non_lettre: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultatLettrage {
    pub code: String,
    pub partiel: bool,
    pub lignes: usize,
}

// ---------------------------------------------------------------------------
// Validation et concordance (étape 10D)
// ---------------------------------------------------------------------------

/// Écart entre le compte d'un client (ou d'un fournisseur) et ce que la gestion en dit.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EcartTiers {
    pub id: i64,
    pub code: String,
    pub nom: String,
    /// Solde en comptabilité, débiteur positif.
    pub comptabilite: i64,
    /// Ce que disent les factures non payées, avoirs et règlements libres, débiteur positif.
    pub gestion: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Concordance {
    pub clients: Vec<EcartTiers>,
    pub fournisseurs: Vec<EcartTiers>,
    /// Totaux, débiteurs positifs : comptes des clients, et la gestion.
    pub clients_comptabilite: i64,
    pub clients_gestion: i64,
    pub fournisseurs_comptabilite: i64,
    pub fournisseurs_gestion: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationJournal {
    pub journal: String,
    pub libelle: String,
    pub ecritures: i64,
    pub debit: i64,
}

/// Ce que « Valider jusqu'au » ferait.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApercuValidation {
    pub jusqu_au: String,
    pub date_verrouillage: Option<String>,
    pub a_valider: i64,
    pub journaux: Vec<ValidationJournal>,
    /// Écritures non faites (compte manquant…) : la validation attend qu'elles le soient.
    pub bloquantes: Vec<Anomalie>,
    pub avertissements: Vec<Anomalie>,
    pub concordance: Concordance,
    /// Écritures pas encore validées, plus anciennes que deux mois (tous exercices).
    pub en_retard: i64,
    /// Banques avec des relevés : écart de rapprochement, opérations à pointer (10E).
    pub banques: Vec<RapprochementBanque>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RapprochementBanque {
    pub banque_id: i64,
    pub nom: String,
    pub au: String,
    pub ecart: Option<i64>,
    pub a_pointer: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NumerotationExercice {
    pub exercice: String,
    pub premier: String,
    pub dernier: String,
    pub ecritures: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BilanValidation {
    pub validees: i64,
    pub numeros: Vec<NumerotationExercice>,
    pub date_verrouillage: Option<String>,
    /// Copie de la base faite juste avant.
    pub sauvegarde: Option<String>,
}

/// Un exercice et ses écritures (Préférences › Exercice).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExerciceCompta {
    pub id: i64,
    pub date_debut: String,
    pub date_fin: String,
    pub cloture: bool,
    pub ecritures: i64,
    pub validees: i64,
    pub dernier_numero: Option<String>,
}
