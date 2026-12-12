//! Modèle des articles et ouvrages : saisie du formulaire, ligne de liste et fiche.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::calcul::{Evaluation, Marge};
use super::proprietes::TypeDonnee;
use crate::commun::saisie::texte_sql;
use super::heritage::Reglages;
use super::tarification::{SorteBareme, TypeBareme};
use super::{ModePrix, Nature, Statut};

/// Données saisies dans le formulaire article (création ou modification).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieArticle {
    /// Vide : code attribué automatiquement (compteur « article »).
    pub code: Option<String>,
    /// Modèle de configuration (étape C6b) : l'article se chiffre par le configurateur.
    #[serde(default)]
    pub modele_configuration_id: Option<i64>,
    pub designation: Option<String>,
    pub description: Option<String>,
    #[serde(default)]
    pub nature: Nature,
    pub famille_id: Option<i64>,
    pub unite_id: Option<i64>,
    /// Vide : celui de la famille (ou d'une famille parente).
    pub taux_tva_id: Option<i64>,
    /// 1/10 000 € ; ignoré pour un ouvrage et quand un fournisseur principal est indiqué.
    pub prix_achat: Option<i64>,
    /// Vide : celui de la famille (fixe par défaut).
    #[serde(default)]
    pub mode_prix: Option<ModePrix>,
    /// Millièmes (1,35 → 1350) ; vide en mode coefficient : celui de la famille.
    pub coefficient: Option<i64>,
    /// Vide en prix fixe : « Prix sur demande » (sauf barème).
    pub prix_vente: Option<i64>,
    pub compte_vente: Option<String>,
    pub compte_achat: Option<String>,
    pub code_barre: Option<String>,
    pub longueur: Option<i64>,
    pub largeur: Option<i64>,
    pub epaisseur: Option<i64>,
    /// Perte proposée dans les compositions, en centièmes de %.
    pub perte_defaut: Option<i64>,
    pub notes: Option<String>,
    #[serde(default)]
    pub composants: Vec<SaisieComposant>,
    #[serde(default)]
    pub fournisseurs: Vec<SaisieFournisseurArticle>,
    #[serde(default)]
    pub prix_particuliers: Vec<SaisiePrixParticulier>,
    /// Barèmes de vente (prix pour tous les clients) et d'achat ; enregistrés par id.
    #[serde(default)]
    pub baremes: Vec<SaisieBareme>,
    /// Valeurs des propriétés (étape C4a) ; une ligne sans valeur est ignorée.
    #[serde(default)]
    pub proprietes: Vec<SaisieProprieteArticle>,
    /// Références en plus du code-barres ; une ligne vide est ignorée.
    #[serde(default)]
    pub references: Vec<SaisieReference>,
    /// Articles liés ; une ligne sans article est ignorée.
    #[serde(default)]
    pub associations: Vec<SaisieAssociation>,
    /// Éco-contribution, une ligne par filière.
    #[serde(default)]
    pub eco_contributions: Vec<SaisieEcoArticle>,
}

/// Valeur d'une propriété : texte saisi (nombre à la française, oui/non, date ISO), ou id de
/// la valeur choisie pour une liste.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieProprieteArticle {
    pub propriete_id: Option<i64>,
    pub valeur: Option<String>,
    pub valeur_id: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypeReference {
    #[default]
    Fabricant,
    AncienCode,
    EanSecondaire,
    Autre,
}

impl TypeReference {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fabricant => "fabricant",
            Self::AncienCode => "ancien_code",
            Self::EanSecondaire => "ean_secondaire",
            Self::Autre => "autre",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "fabricant" => Self::Fabricant,
            "ancien_code" => Self::AncienCode,
            "ean_secondaire" => Self::EanSecondaire,
            "autre" => Self::Autre,
            _ => return None,
        })
    }
}
texte_sql!(TypeReference);

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieReference {
    #[serde(default, rename = "type")]
    pub type_reference: TypeReference,
    pub reference: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypeAssociation {
    VenteCroisee,
    MonteeEnGamme,
    #[default]
    Associe,
    Accessoire,
    PieceDetachee,
    Substitut,
    Obligatoire,
}

impl TypeAssociation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VenteCroisee => "vente_croisee",
            Self::MonteeEnGamme => "montee_en_gamme",
            Self::Associe => "associe",
            Self::Accessoire => "accessoire",
            Self::PieceDetachee => "piece_detachee",
            Self::Substitut => "substitut",
            Self::Obligatoire => "obligatoire",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "vente_croisee" => Self::VenteCroisee,
            "montee_en_gamme" => Self::MonteeEnGamme,
            "associe" => Self::Associe,
            "accessoire" => Self::Accessoire,
            "piece_detachee" => Self::PieceDetachee,
            "substitut" => Self::Substitut,
            "obligatoire" => Self::Obligatoire,
            _ => return None,
        })
    }
}
texte_sql!(TypeAssociation);

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieAssociation {
    pub article_id: Option<i64>,
    #[serde(default, rename = "type")]
    pub type_association: TypeAssociation,
    /// Millièmes ; vide : 1.
    pub quantite: Option<i64>,
}

/// Éco-contribution d'une filière : une ligne du barème, un montant ou une formule.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieEcoArticle {
    pub filiere: Option<String>,
    pub eco_contribution_id: Option<i64>,
    /// 1/10 000 € HT par unité de vente.
    pub montant: Option<i64>,
    /// En euros par unité (unités courantes).
    pub expression_montant: Option<String>,
}

/// Barème saisi dans la fiche article : un prix (pour `prix_pour` unités), un % du prix
/// de base, ou des paliers par quantité.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieBareme {
    /// Vide : nouveau barème.
    pub id: Option<i64>,
    pub nom: Option<String>,
    #[serde(default)]
    pub sorte: SorteBareme,
    #[serde(default, rename = "type")]
    pub type_bareme: TypeBareme,
    /// 1/10 000 € HT pour `prix_pour` unités.
    pub prix: Option<i64>,
    /// Centièmes de %, sur le prix de base de l'article (vente) ou son prix d'achat (achat).
    pub remise: Option<i64>,
    /// Millièmes ; 1 unité par défaut (100 000 : « le cent »).
    pub prix_pour: Option<i64>,
    /// Prix unitaire minimal, 1/10 000 €.
    pub prix_min: Option<i64>,
    pub debut: Option<String>,
    pub fin: Option<String>,
    #[serde(default)]
    pub priorite: i64,
    /// Prix par quantité (« à partir de N ») ; renseignés, ils remplacent prix et remise.
    #[serde(default)]
    pub paliers: Vec<SaisiePalier>,
    /// Grille à conditions (exclusive des paliers) : la ligne de plus grande priorité dont
    /// toutes les conditions sont vraies.
    #[serde(default)]
    pub lignes: Vec<SaisieLigneGrille>,
}

/// Ligne de grille : un prix (pour `prix_pour` unités), un % du prix de base, ou une
/// formule (qui peut lire `prix` en euros sous le nom `prix_base`).
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SaisieLigneGrille {
    pub prix: Option<i64>,
    pub remise: Option<i64>,
    pub formule: Option<String>,
    #[serde(default)]
    pub priorite: i64,
    #[serde(default)]
    pub conditions: Vec<SaisieConditionGrille>,
}

/// Condition d'une ligne de grille : une référence du langage, un opérateur, une valeur en
/// unités courantes (« dans » : tableau JSON).
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SaisieConditionGrille {
    pub operande: String,
    pub operateur: String,
    pub valeur: String,
    pub valeur_max: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SaisiePalier {
    /// Millièmes.
    #[serde(default)]
    pub quantite_min: i64,
    pub prix: Option<i64>,
    pub remise: Option<i64>,
}

/// Barème de la fiche article.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BaremeDetail {
    pub id: i64,
    pub nom: String,
    pub sorte: SorteBareme,
    #[serde(rename = "type")]
    pub type_bareme: TypeBareme,
    pub prix: Option<i64>,
    pub remise: Option<i64>,
    pub prix_pour: i64,
    pub prix_min: Option<i64>,
    pub debut: Option<String>,
    pub fin: Option<String>,
    pub priorite: i64,
    pub paliers: Vec<SaisiePalier>,
    /// Grille à conditions (vide si le barème est un prix, une remise ou des paliers).
    pub lignes: Vec<SaisieLigneGrille>,
    /// Les dates encadrent aujourd'hui (ou il n'y a pas de dates).
    pub en_cours: bool,
    /// Le barème sert aussi à d'autres articles.
    pub partage: bool,
}

/// D'où vient le coût unitaire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceCout {
    #[default]
    PrixAchat,
    Fournisseur,
    Bareme,
    Composants,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieComposant {
    pub article_id: Option<i64>,
    /// Pour une unité de l'ouvrage, en millièmes.
    pub quantite: Option<i64>,
    #[serde(default)]
    pub perte: i64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieFournisseurArticle {
    pub fournisseur_id: Option<i64>,
    pub reference: Option<String>,
    pub prix_achat: Option<i64>,
    #[serde(default)]
    pub remise: i64,
    pub conditionnement: Option<i64>,
    pub delai_jours: Option<i64>,
    pub date_prix: Option<String>,
    #[serde(default)]
    pub principal: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisiePrixParticulier {
    /// Liste de prix (obligatoire ; les prix pour tous les clients sont des barèmes).
    pub tarif_id: Option<i64>,
    #[serde(default)]
    pub quantite_min: i64,
    pub prix: Option<i64>,
    pub remise: Option<i64>,
    pub debut: Option<String>,
    pub fin: Option<String>,
    pub libelle: Option<String>,
}

/// Ligne de la liste des articles.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArticleResume {
    pub id: i64,
    pub code: String,
    pub designation: String,
    pub nature: Nature,
    pub famille_id: Option<i64>,
    pub famille: Option<String>,
    pub unite: String,
    pub taux_tva: i64,
    /// Coût unitaire effectif (prix d'achat ou déboursé sec).
    pub cout: i64,
    /// Prix de vente unitaire HT effectif (0 si « sur demande »).
    pub prix_vente: i64,
    pub marge: Marge,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sur_demande: bool,
    /// Mode effectif (hérité de la famille si l'article n'en fixe pas).
    pub mode_prix: ModePrix,
    pub fournisseur_principal: Option<String>,
    pub code_barre: Option<String>,
    pub statut: Statut,
    pub cree_le: String,
    /// Références en plus du code-barres (recherche).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub references: Vec<String>,
    /// Valeurs des propriétés filtrables, par code (écriture canonique).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub proprietes: BTreeMap<String, String>,
    /// Image principale (média embarqué).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_id: Option<i64>,
    /// Article configurable (étape C6) : il se chiffre par le configurateur.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub configurable: bool,
}

/// Valeur d'une propriété sur la fiche article.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProprieteArticle {
    pub propriete_id: i64,
    pub code: String,
    pub nom: String,
    pub groupe: Option<String>,
    pub type_donnee: TypeDonnee,
    pub unite: Option<String>,
    /// Écriture canonique : 18.5, true/false, date ISO, code de la valeur d'une liste.
    pub valeur: Option<String>,
    pub valeur_id: Option<i64>,
    /// Libellé de la valeur d'une liste.
    pub libelle: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceArticle {
    #[serde(rename = "type")]
    pub type_reference: TypeReference,
    pub reference: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssociationArticle {
    pub article_id: i64,
    pub code: String,
    pub designation: String,
    pub unite: String,
    pub statut: Statut,
    #[serde(rename = "type")]
    pub type_association: TypeAssociation,
    pub quantite: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EcoArticle {
    pub filiere: String,
    pub eco_contribution_id: Option<i64>,
    /// Ligne du barème : code, libellé, actif, montant (1/10 000 €).
    pub code: Option<String>,
    pub libelle: Option<String>,
    pub actif: bool,
    pub montant_bareme: Option<i64>,
    pub montant: Option<i64>,
    pub expression_montant: Option<String>,
}

/// Média d'un article (sans son contenu).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaArticle {
    pub media_id: i64,
    pub code: String,
    #[serde(rename = "type")]
    pub type_media: String,
    pub nom_fichier: String,
    pub type_mime: String,
    /// Adresse web (lien) ; vide : fichier embarqué.
    pub url: Option<String>,
    pub texte_alternatif: Option<String>,
    pub taille: i64,
    pub role: String,
    pub ordre: i64,
    pub cree_le: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComposantDetail {
    pub article_id: i64,
    pub quantite: i64,
    pub perte: i64,
    pub code: String,
    pub designation: String,
    pub unite: String,
    pub nature: Nature,
    pub statut: Statut,
    /// Valeurs unitaires du composant, puis montants de la ligne.
    pub cout_unitaire: i64,
    pub prix_unitaire: i64,
    pub cout: i64,
    pub prix: i64,
    /// Composant d'un catalogue fournisseur (étape C5b) : son catalogue.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub catalogue_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub catalogue: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FournisseurArticle {
    pub fournisseur_id: i64,
    pub fournisseur_code: String,
    pub fournisseur_nom: String,
    pub fournisseur_archive: bool,
    pub reference: Option<String>,
    pub prix_achat: i64,
    pub remise: i64,
    pub prix_net: i64,
    pub conditionnement: Option<i64>,
    pub delai_jours: Option<i64>,
    pub date_prix: Option<String>,
    pub principal: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrixParticulier {
    pub tarif_id: Option<i64>,
    pub tarif: Option<String>,
    pub tarif_actif: bool,
    pub quantite_min: i64,
    pub prix: Option<i64>,
    pub remise: Option<i64>,
    pub debut: Option<String>,
    pub fin: Option<String>,
    pub libelle: Option<String>,
}

/// Compte effectivement utilisé, et d'où il vient.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompteEffectif {
    pub numero: String,
    pub libelle: Option<String>,
    /// `article`, `famille` ou `defaut`.
    pub origine: &'static str,
    /// Famille d'où vient le compte, ou clé des comptes par défaut.
    pub source: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OuvrageUtilisateur {
    pub id: i64,
    pub code: String,
    pub designation: String,
    pub quantite: i64,
    pub statut: Statut,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibellesArticle {
    pub famille: Option<String>,
    pub unite: Option<String>,
    pub taux_tva: Option<String>,
}

/// Fiche complète d'un article.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArticleDetail {
    pub id: i64,
    pub code: String,
    pub designation: String,
    /// Modèle de configuration (étape C6) : l'article se chiffre par le configurateur.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modele_configuration_id: Option<i64>,
    pub description: Option<String>,
    pub nature: Nature,
    pub famille_id: Option<i64>,
    pub unite_id: i64,
    /// Taux propre à l'article ; vide : hérité (voir `reglages`).
    pub taux_tva_id: Option<i64>,
    /// Prix d'achat saisi (ou repris du fournisseur principal) ; vide pour un ouvrage.
    pub prix_achat: Option<i64>,
    /// Mode propre à l'article ; vide : hérité (voir `reglages`).
    pub mode_prix: Option<ModePrix>,
    pub coefficient: Option<i64>,
    pub prix_vente: Option<i64>,
    pub compte_vente: Option<String>,
    pub compte_achat: Option<String>,
    pub code_barre: Option<String>,
    pub longueur: Option<i64>,
    pub largeur: Option<i64>,
    pub epaisseur: Option<i64>,
    pub perte_defaut: i64,
    pub notes: Option<String>,
    pub composants: Vec<ComposantDetail>,
    pub fournisseurs: Vec<FournisseurArticle>,
    pub prix_particuliers: Vec<PrixParticulier>,
    pub baremes: Vec<BaremeDetail>,
    pub proprietes: Vec<ProprieteArticle>,
    pub references: Vec<ReferenceArticle>,
    pub associations: Vec<AssociationArticle>,
    pub eco_contributions: Vec<EcoArticle>,
    pub statut: Statut,
    pub cree_le: String,
    pub modifie_le: String,
    // --- Valeurs calculées (ignorées pour détecter une modification) ---
    pub evaluation: Evaluation,
    /// Mode, coefficient et TVA effectifs, et ce qui vient de la famille.
    pub reglages: Reglages,
    pub source_cout: SourceCout,
    pub compte_vente_effectif: Option<CompteEffectif>,
    pub compte_achat_effectif: Option<CompteEffectif>,
    pub utilise_dans: Vec<OuvrageUtilisateur>,
    pub libelles: LibellesArticle,
    pub taux_tva: i64,
    /// Articles qui désignent celui-ci dans leurs articles liés.
    pub liees_depuis: Vec<AssociationArticle>,
    /// Médias (sans leur contenu ; ajoutés et retirés à part).
    pub medias: Vec<MediaArticle>,
    /// Montant de chaque ligne d'éco-contribution (1/10 000 € par unité ; vide si la formule
    /// ne donne pas de valeur), dans l'ordre de `eco_contributions`.
    pub eco_montants: Vec<Option<i64>>,
}

/// Prix d'un fournisseur pour la fiche fournisseur (onglet Articles).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArticleDuFournisseur {
    pub article_id: i64,
    pub code: String,
    pub designation: String,
    pub unite: String,
    pub reference: Option<String>,
    pub prix_achat: i64,
    pub remise: i64,
    pub prix_net: i64,
    pub date_prix: Option<String>,
    pub principal: bool,
    pub statut: Statut,
}
