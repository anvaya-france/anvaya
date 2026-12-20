/** Miroir des types Rust du catalogue (src-tauri/src/catalogue). */

export type Nature = "fourniture" | "produit" | "main_oeuvre" | "prestation" | "sous_traitance" | "ouvrage";
export type ModePrix = "fixe" | "coefficient" | "composants";
export type Grandeur = "piece" | "longueur" | "surface" | "volume" | "masse" | "contenance" | "temps" | "forfait";

export interface Unite {
  id: number | null;
  code: string;
  libelle: string;
  grandeur: Grandeur;
  /** Code UN/ECE (recommandation 20) pour la facture électronique : C62, HUR, MTK… */
  codeCefact: string | null;
  actif: boolean;
  ordre: number;
  articles: number;
}

/** Codes d'unité UN/ECE usuels (facture électronique), proposés dans la fiche d'une unité. */
export const CODES_UNECE: [string, string][] = [
  ["C62", $localize`:Nom d'une unité UN/ECE:unité`],
  ["H87", $localize`:Nom d'une unité UN/ECE:pièce`],
  ["PR", $localize`:Nom d'une unité UN/ECE:paire`],
  ["XBX", $localize`:Nom d'une unité UN/ECE:boîte`],
  ["LO", $localize`:Nom d'une unité UN/ECE:lot`],
  ["SET", $localize`:Nom d'une unité UN/ECE:ensemble`],
  ["MTR", $localize`:Nom d'une unité UN/ECE:mètre`],
  ["LM", $localize`:Nom d'une unité UN/ECE:mètre linéaire`],
  ["MTK", $localize`:Nom d'une unité UN/ECE:mètre carré`],
  ["MTQ", $localize`:Nom d'une unité UN/ECE:mètre cube`],
  ["KGM", $localize`:Nom d'une unité UN/ECE:kilogramme`],
  ["TNE", $localize`:Nom d'une unité UN/ECE:tonne`],
  ["LTR", $localize`:Nom d'une unité UN/ECE:litre`],
  ["HUR", $localize`:Nom d'une unité UN/ECE:heure`],
  ["DAY", $localize`:Nom d'une unité UN/ECE:jour`],
  ["LS", $localize`:Nom d'une unité UN/ECE:forfait`],
];

/** Cycle de vie d'un article : seul un article actif se propose dans les documents. */
export type StatutArticle = "brouillon" | "actif" | "archive";

export interface FamilleArticle {
  id: number | null;
  parentId: number | null;
  /** Unique dans le catalogue ; vide à l'enregistrement : construit à partir du nom. */
  code: string | null;
  nom: string;
  /** Mode des articles qui n'en fixent pas (fixe ou coefficient) ; vide : celui de la famille parente. */
  modePrix: ModePrix | null;
  compteVente: string | null;
  compteAchat: string | null;
  tauxTvaId: number | null;
  /** Millièmes (1,35 → 1350). */
  coefficient: number | null;
  actif: boolean;
  ordre: number;
  articles: number;
  enfants: number;
  /** Propriétés attendues sur les articles de la famille et de ses sous-familles. */
  proprietes?: ProprieteAttendue[];
}

export interface ProprieteAttendue {
  proprieteId: number;
  obligatoire: boolean;
}

// --- Données d'articles (étape C4a) -----------------------------------------------

export type TypeDonnee = "texte" | "nombre" | "booleen" | "date" | "liste";

export const LIBELLES_TYPE_DONNEE: Record<TypeDonnee, string> = {
  texte: $localize`:Type de donnée d'une propriété:Texte`,
  nombre: $localize`:Type de donnée d'une propriété:Nombre`,
  booleen: $localize`:Type de donnée d'une propriété:Oui / non`,
  date: $localize`:Type de donnée d'une propriété:Date`,
  liste: $localize`:Type de donnée d'une propriété:Liste de valeurs`,
};

export interface ValeurPropriete {
  id: number | null;
  /** Vide : construit à partir du libellé (« Chêne » → chene). */
  code: string | null;
  libelle: string;
  articles: number;
}

/** Définition d'une propriété (Bibliothèque › Référentiel › Propriétés des articles). */
export interface Propriete {
  id: number | null;
  /** Vide : construit à partir du nom ; se lit dans les formules (article.<code>). */
  code: string | null;
  nom: string;
  groupe: string | null;
  typeDonnee: TypeDonnee;
  uniteId: number | null;
  obligatoire: boolean;
  filtrable: boolean;
  valeurMin: number | null;
  valeurMax: number | null;
  regexValidation: string | null;
  valeurDefaut: string | null;
  ordre: number;
  valeurs: ValeurPropriete[];
  unite: string | null;
  articles: number;
  familles: number;
}

/** Valeur saisie : texte (nombre à la française, true/false, date ISO), ou id pour une liste. */
export interface SaisieProprieteArticle {
  proprieteId: number | null;
  valeur: string | null;
  valeurId: number | null;
}

export interface ProprieteArticle {
  proprieteId: number;
  code: string;
  nom: string;
  groupe: string | null;
  typeDonnee: TypeDonnee;
  unite: string | null;
  /** Écriture canonique : 18.5, true/false, date ISO, code de la valeur d'une liste. */
  valeur: string | null;
  valeurId: number | null;
  libelle: string | null;
}

export type TypeReference = "fabricant" | "ancien_code" | "ean_secondaire" | "autre";

export const LIBELLES_TYPE_REFERENCE: Record<TypeReference, string> = {
  fabricant: $localize`:Type de référence d'un article:Fabricant`,
  ancien_code: $localize`:Type de référence d'un article:Ancien code`,
  ean_secondaire: $localize`:Type de référence d'un article:EAN secondaire`,
  autre: $localize`:Type de référence d'un article:Autre`,
};

export interface ReferenceArticle {
  type: TypeReference;
  reference: string;
}

export interface SaisieReference {
  type: TypeReference;
  reference: string | null;
}

export type TypeAssociation =
  | "vente_croisee"
  | "montee_en_gamme"
  | "associe"
  | "accessoire"
  | "piece_detachee"
  | "substitut"
  | "obligatoire";

export const LIBELLES_TYPE_ASSOCIATION: Record<TypeAssociation, string> = {
  associe: $localize`:Type de lien entre articles:Associé`,
  accessoire: $localize`:Type de lien entre articles:Accessoire`,
  obligatoire: $localize`:Type de lien entre articles, article à vendre avec:Obligatoire`,
  vente_croisee: $localize`:Type de lien entre articles:Vente croisée`,
  montee_en_gamme: $localize`:Type de lien entre articles:Montée en gamme`,
  piece_detachee: $localize`:Type de lien entre articles:Pièce détachée`,
  substitut: $localize`:Type de lien entre articles:Substitut`,
};

export interface SaisieAssociation {
  articleId: number | null;
  type: TypeAssociation;
  /** Millièmes ; vide : 1. */
  quantite: number | null;
}

export interface AssociationArticle {
  articleId: number;
  code: string;
  designation: string;
  unite: string;
  statut: StatutArticle;
  type: TypeAssociation;
  quantite: number;
}

export type Filiere = "ameublement" | "pmcb" | "deee" | "autre";

export const LIBELLES_FILIERE: Record<Filiere, string> = {
  ameublement: $localize`:Filière d'éco-contribution:Ameublement`,
  pmcb: $localize`:Filière d'éco-contribution:Produits et matériaux du bâtiment (PMCB)`,
  deee: $localize`:Filière d'éco-contribution:Équipements électriques (DEEE)`,
  autre: $localize`:Filière d'éco-contribution:Autre`,
};

/** Ligne du barème d'éco-contribution (Bibliothèque › Référentiel › Barème éco-contribution). */
export interface EcoContribution {
  id: number | null;
  filiere: Filiere;
  code: string;
  libelle: string;
  /** 1/10 000 € HT par unité. */
  montant: number;
  actif: boolean;
  ordre: number;
  articles: number;
}

/** Éco-contribution d'une filière sur un article : une ligne du barème, un montant ou une formule. */
export interface SaisieEcoArticle {
  filiere: Filiere | null;
  ecoContributionId: number | null;
  montant: number | null;
  expressionMontant: string | null;
}

export interface EcoArticle {
  filiere: Filiere;
  ecoContributionId: number | null;
  code: string | null;
  libelle: string | null;
  actif: boolean;
  montantBareme: number | null;
  montant: number | null;
  expressionMontant: string | null;
}

export type RoleMedia =
  | "principal"
  | "galerie"
  | "fiche_technique"
  | "notice"
  | "guide_pose"
  | "certificat"
  | "marketing"
  | "vignette"
  | "nuancier";

export const LIBELLES_ROLE_MEDIA: Record<RoleMedia, string> = {
  principal: $localize`:Rôle d'un média d'article:Image principale`,
  galerie: $localize`:Rôle d'un média d'article:Galerie`,
  fiche_technique: $localize`:Rôle d'un média d'article:Fiche technique`,
  notice: $localize`:Rôle d'un média d'article, mode d'emploi:Notice`,
  guide_pose: $localize`:Rôle d'un média d'article:Guide d'installation`,
  certificat: $localize`:Rôle d'un média d'article:Certificat`,
  marketing: $localize`:Rôle d'un média d'article:Marketing`,
  vignette: $localize`:Rôle d'un média d'article, petite image:Vignette`,
  nuancier: $localize`:Rôle d'un média d'article, échantillons de couleurs:Nuancier`,
};

/** Rôles qui demandent une image embarquée. */
export const ROLES_IMAGE: readonly RoleMedia[] = ["principal", "vignette", "nuancier"];

export interface MediaArticle {
  mediaId: number;
  code: string;
  type: "image" | "video" | "document" | "audio" | "modele_3d" | "cao" | "archive" | "autre";
  nomFichier: string;
  typeMime: string;
  /** Lien web ; vide : fichier copié dans la base. */
  url: string | null;
  texteAlternatif: string | null;
  /** Octets. */
  taille: number;
  role: RoleMedia;
  ordre: number;
  creeLe: string;
}

export interface Marge {
  /** 1/10 000 €. */
  montant: number;
  /** Centièmes de %. */
  tauxMarge: number | null;
  tauxMarque: number | null;
}

export interface Evaluation {
  coutsLignes: number[];
  prixLignes: number[];
  cout: number;
  prixComposants: number;
  prixVente: number;
  marge: Marge;
  /** « Prix sur demande » : pas de prix fixe, ou un composant sans prix (prixVente vaut 0). */
  surDemande?: boolean;
  /** Éco-contribution HT par unité (1/10 000 €), hors prix et hors marge. */
  ecoContribution?: number;
}

export interface ArticleResume {
  id: number;
  code: string;
  designation: string;
  nature: Nature;
  familleId: number | null;
  famille: string | null;
  unite: string;
  /** Centièmes de %. */
  tauxTva: number;
  cout: number;
  prixVente: number;
  marge: Marge;
  modePrix: ModePrix;
  fournisseurPrincipal: string | null;
  codeBarre: string | null;
  statut: StatutArticle;
  creeLe: string;
  /** « Prix sur demande » : prixVente vaut 0. */
  surDemande?: boolean;
  /** Références en plus du code-barres (recherche). */
  references?: string[];
  /** Valeurs des propriétés filtrables, par code (écriture canonique). */
  proprietes?: Record<string, string>;
  /** Image principale (média embarqué). */
  imageId?: number;
  /** Article d'un catalogue fournisseur (étape C5b) : son catalogue. */
  catalogueId?: number;
  catalogue?: string;
  /** Article configurable (étape C6) : il se chiffre par le configurateur. */
  configurable?: boolean;
}

export interface SaisieComposant {
  articleId: number | null;
  /** Millièmes. */
  quantite: number | null;
  perte: number;
}

export interface SaisieFournisseurArticle {
  fournisseurId: number | null;
  reference: string | null;
  prixAchat: number | null;
  remise: number;
  conditionnement: number | null;
  delaiJours: number | null;
  datePrix: string | null;
  principal: boolean;
}

export interface SaisiePrixParticulier {
  tarifId: number | null;
  quantiteMin: number;
  prix: number | null;
  remise: number | null;
  debut: string | null;
  fin: string | null;
  libelle: string | null;
}

export interface SaisieArticle {
  code: string | null;
  /** Modèle de configuration (étape C6b) : l'article se chiffre par le configurateur. */
  modeleConfigurationId?: number | null;
  designation: string | null;
  description: string | null;
  nature: Nature;
  familleId: number | null;
  uniteId: number | null;
  /** Vide : celui de la famille. */
  tauxTvaId: number | null;
  prixAchat: number | null;
  /** Vide : celui de la famille (fixe par défaut). */
  modePrix: ModePrix | null;
  /** Vide en mode coefficient : celui de la famille. */
  coefficient: number | null;
  /** Vide en prix fixe : « Prix sur demande » (sauf barème). */
  prixVente: number | null;
  compteVente: string | null;
  compteAchat: string | null;
  codeBarre: string | null;
  longueur: number | null;
  largeur: number | null;
  epaisseur: number | null;
  perteDefaut: number | null;
  notes: string | null;
  composants: SaisieComposant[];
  fournisseurs: SaisieFournisseurArticle[];
  prixParticuliers: SaisiePrixParticulier[];
  baremes: SaisieBareme[];
  proprietes: SaisieProprieteArticle[];
  references: SaisieReference[];
  associations: SaisieAssociation[];
  ecoContributions: SaisieEcoArticle[];
}

export type SorteBareme = "vente" | "achat";
export type TypeBareme = "public" | "promotion" | "autre";

/** Palier « à partir de N » : quantité en millièmes, prix (1/10 000 €) ou remise (centièmes de %). */
export interface Palier {
  quantiteMin: number;
  prix: number | null;
  remise: number | null;
}

/** Barème saisi : un prix (pour prixPour unités), un % du prix de base, ou des paliers. */
export interface SaisieBareme {
  id: number | null;
  nom: string | null;
  sorte: SorteBareme;
  type: TypeBareme;
  prix: number | null;
  remise: number | null;
  /** Millièmes ; 1 unité par défaut. */
  prixPour: number | null;
  prixMin: number | null;
  debut: string | null;
  fin: string | null;
  priorite: number;
  paliers: Palier[];
  /** Grille à conditions (exclusive des paliers). */
  lignes: LigneGrille[];
}

export type OperateurCondition = "egal" | "different" | "sup" | "sup_egal" | "inf" | "inf_egal" | "entre" | "dans";

export const LIBELLES_OPERATEUR: Record<OperateurCondition, string> = {
  egal: $localize`:Opérateur d'une condition de barème:égal à`,
  different: $localize`:Opérateur d'une condition de barème:différent de`,
  sup: ">",
  sup_egal: "≥",
  inf: "<",
  inf_egal: "≤",
  entre: $localize`:Opérateur d'une condition de barème, entre deux valeurs:entre`,
  dans: $localize`:Opérateur d'une condition de barème:dans la liste`,
};

/** Condition d'une ligne de grille : valeur en unités courantes ; « dans » : tableau JSON. */
export interface ConditionGrille {
  operande: string;
  operateur: OperateurCondition;
  valeur: string;
  valeurMax: string | null;
}

/** Ligne de grille : un prix, un % du prix de base, ou une formule (qui lit le prix en `prix_base`). */
export interface LigneGrille {
  prix: number | null;
  remise: number | null;
  formule: string | null;
  priorite: number;
  conditions: ConditionGrille[];
}

export interface BaremeDetail extends Omit<SaisieBareme, "id" | "nom" | "prixPour"> {
  id: number;
  nom: string;
  prixPour: number;
  enCours: boolean;
  /** Sert aussi à d'autres articles. */
  partage: boolean;
}

export type ActionPrix = "fixer_prix" | "remise_pourcent" | "remise_montant" | "quantite_offerte";

export const LIBELLES_ACTION_PRIX: Record<ActionPrix, string> = {
  fixer_prix: $localize`:Action d'une règle de prix:Fixer le prix (€)`,
  remise_pourcent: $localize`:remise de prix|Action d'une règle de prix:Remise (%)`,
  remise_montant: $localize`:remise de prix|Action d'une règle de prix:Remise (€)`,
  quantite_offerte: $localize`:Action d'une règle de prix:Quantité offerte (unités)`,
};

/** Règle de prix (Bibliothèque › Référentiel › Règles de prix et de devis) ; expressions en unités courantes. */
export interface RegleDePrix {
  id: number | null;
  nom: string;
  priorite: number;
  actif: boolean;
  condition: string | null;
  action: ActionPrix;
  expression: string | null;
  baremeId: number | null;
}

/** Règle de validation des devis (étape C7b) : bloquer la finalisation, ou avertir. */
export type ActionValidation = "bloquer" | "avertir";

export const LIBELLES_ACTION_VALIDATION: Record<ActionValidation, string> = {
  bloquer: $localize`:Action d'une règle de validation des devis:Bloquer la finalisation`,
  avertir: $localize`:Action d'une règle de validation des devis:Avertir`,
};

/** Règle de validation des devis : une condition (ligne.…, document.…, article, client, réponses) et un message avec des {formules}. */
export interface RegleValidation {
  id: number | null;
  nom: string;
  priorite: number;
  actif: boolean;
  condition: string | null;
  action: ActionValidation;
  message: string;
}

/** Un candidat examiné (« Pourquoi ce prix ? »). */
export interface CandidatDetail {
  libelle: string;
  origine: OriginePrix;
  prixUnitaire: number;
  remise: number;
  prixNet: number;
  retenu: boolean;
}

export interface DetailPrix {
  propose: PrixPropose;
  candidats: CandidatDetail[];
  regles: string[];
  /** Éco-contribution HT par unité (1/10 000 €), sur une ligne à part et sans remise. */
  ecoContribution?: number;
  /** Unités offertes (millièmes) par une règle « quantité offerte » : ligne à 0 €. */
  quantiteOfferte?: number;
}

/** Mode, coefficient et TVA effectifs, et ce qui vient de la famille. */
export interface Reglages {
  mode: ModePrix;
  modeHerite: boolean;
  coefficient: number | null;
  coefficientHerite: boolean;
  tauxTvaId: number | null;
  tauxHerite: boolean;
}

export type SourceCout = "prix_achat" | "fournisseur" | "bareme" | "composants";

export const LIBELLES_SOURCE_COUT: Record<SourceCout, string> = {
  prix_achat: $localize`:Origine du coût d'un article:prix d'achat saisi`,
  fournisseur: $localize`:Origine du coût d'un article:fournisseur principal`,
  bareme: $localize`:Origine du coût d'un article:barème d'achat`,
  composants: $localize`:Origine du coût d'un article:somme des composants`,
};

export interface ComposantDetail {
  articleId: number;
  quantite: number;
  perte: number;
  code: string;
  designation: string;
  unite: string;
  nature: Nature;
  statut: StatutArticle;
  coutUnitaire: number;
  prixUnitaire: number;
  cout: number;
  prix: number;
  /** Composant d'un catalogue fournisseur (étape C5b) : son catalogue. */
  catalogueId?: number;
  catalogue?: string;
}

export interface FournisseurArticle extends Omit<SaisieFournisseurArticle, "fournisseurId" | "prixAchat"> {
  fournisseurId: number;
  fournisseurCode: string;
  fournisseurNom: string;
  fournisseurArchive: boolean;
  prixAchat: number;
  prixNet: number;
}

export interface PrixParticulier extends SaisiePrixParticulier {
  tarif: string | null;
  tarifActif: boolean;
}

export interface CompteEffectif {
  numero: string;
  libelle: string | null;
  origine: "article" | "famille" | "defaut";
  source: string | null;
}

export interface ArticleDetail {
  id: number;
  code: string;
  designation: string;
  /** Modèle de configuration (étape C6) : l'article se chiffre par le configurateur. */
  modeleConfigurationId?: number;
  description: string | null;
  nature: Nature;
  familleId: number | null;
  uniteId: number;
  /** Taux propre ; vide : hérité (voir reglages). */
  tauxTvaId: number | null;
  prixAchat: number | null;
  /** Mode propre ; vide : hérité (voir reglages). */
  modePrix: ModePrix | null;
  coefficient: number | null;
  prixVente: number | null;
  compteVente: string | null;
  compteAchat: string | null;
  codeBarre: string | null;
  longueur: number | null;
  largeur: number | null;
  epaisseur: number | null;
  perteDefaut: number;
  notes: string | null;
  composants: ComposantDetail[];
  fournisseurs: FournisseurArticle[];
  prixParticuliers: PrixParticulier[];
  statut: StatutArticle;
  creeLe: string;
  modifieLe: string;
  evaluation: Evaluation;
  compteVenteEffectif: CompteEffectif | null;
  compteAchatEffectif: CompteEffectif | null;
  utiliseDans: { id: number; code: string; designation: string; quantite: number; statut: StatutArticle }[];
  libelles: { famille: string | null; unite: string | null; tauxTva: string | null };
  tauxTva: number;
  baremes: BaremeDetail[];
  reglages: Reglages;
  sourceCout: SourceCout;
  proprietes: ProprieteArticle[];
  references: ReferenceArticle[];
  associations: AssociationArticle[];
  ecoContributions: EcoArticle[];
  /** Articles qui désignent celui-ci dans leurs articles liés. */
  lieesDepuis: AssociationArticle[];
  medias: MediaArticle[];
  /** Montant de chaque ligne d'éco-contribution (1/10 000 €), dans l'ordre de ecoContributions. */
  ecoMontants: (number | null)[];
}

export interface ArticleDuFournisseur {
  articleId: number;
  code: string;
  designation: string;
  unite: string;
  reference: string | null;
  prixAchat: number;
  remise: number;
  prixNet: number;
  datePrix: string | null;
  principal: boolean;
  statut: StatutArticle;
}

export type OriginePrix = "base" | "tarif" | "quantite" | "promotion" | "remise_client" | "bareme" | "regle";

export interface PrixPropose {
  prixUnitaire: number;
  remise: number;
  prixNet: number;
  prixBase: number;
  origine: OriginePrix;
  libelle: string;
  /** « Prix sur demande » : ni prix de base ni barème. */
  surDemande?: boolean;
}

export interface PrixDuCatalogue {
  articleId: number;
  code: string;
  designation: string;
  unite: string;
  tarifId: number | null;
  tarif: string | null;
  quantiteMin: number;
  prix: number | null;
  remise: number | null;
  debut: string | null;
  fin: string | null;
  libelle: string | null;
  prixBase: number;
  prixNet: number;
  enCours: boolean;
  statut: StatutArticle;
  /** Barème (prix pour tous les clients) ; vide pour une ligne de liste de prix. */
  baremeId: number | null;
  typeBareme: TypeBareme | null;
}

export interface RemiseClient {
  articleId: number | null;
  familleId: number | null;
  /** Centièmes de %. */
  remise: number;
  libelle?: string | null;
}

// --- Libellés --------------------------------------------------------------------

export const NATURES: readonly { valeur: Nature; libelle: string; pluriel: string; badge: string }[] = [
  { valeur: "fourniture", libelle: $localize`:Nature d'article:Fourniture`, pluriel: $localize`:Nature d'article, au pluriel:Fournitures`, badge: "bg-amber-50 text-amber-800" },
  { valeur: "produit", libelle: $localize`:Nature d'article:Produit fabriqué`, pluriel: $localize`:produits fabriqués|Nature d'article « produit fabriqué », au pluriel:Produits`, badge: "bg-orange-50 text-orange-800" },
  { valeur: "main_oeuvre", libelle: $localize`:Nature d'article:Main-d'œuvre`, pluriel: $localize`:Nature d'article, au pluriel:Main-d'œuvre`, badge: "bg-sky-50 text-sky-800" },
  { valeur: "prestation", libelle: $localize`:Nature d'article:Prestation`, pluriel: $localize`:Nature d'article, au pluriel:Prestations`, badge: "bg-violet-50 text-violet-800" },
  { valeur: "sous_traitance", libelle: $localize`:Nature d'article:Sous-traitance`, pluriel: $localize`:Nature d'article, au pluriel:Sous-traitance`, badge: "bg-zinc-100 text-zinc-700" },
  { valeur: "ouvrage", libelle: $localize`:Nature d'article, article composé de fournitures et de main-d'œuvre:Ouvrage`, pluriel: $localize`:Nature d'article, article composé de fournitures et de main-d'œuvre, au pluriel:Ouvrages`, badge: "bg-brand-100 text-brand-800" },
];
export const INFO_NATURE = Object.fromEntries(NATURES.map((n) => [n.valeur, n])) as Record<Nature, (typeof NATURES)[number]>;

export const LIBELLES_MODE_PRIX: Record<ModePrix, string> = {
  fixe: $localize`:Mode de prix d'un article:Prix fixé`,
  coefficient: $localize`:Mode de prix d'un article:Coût × coefficient`,
  composants: $localize`:Mode de prix d'un article:Somme des composants`,
};

export const LIBELLES_GRANDEUR: Record<Grandeur, string> = {
  piece: $localize`:unité de comptage|Grandeur d'une unité, compte à la pièce:Pièce`,
  longueur: $localize`:Grandeur d'une unité:Longueur`,
  surface: $localize`:Grandeur d'une unité:Surface`,
  volume: $localize`:Grandeur d'une unité:Volume`,
  masse: $localize`:Grandeur d'une unité:Masse`,
  contenance: $localize`:Grandeur d'une unité:Contenance`,
  temps: $localize`:Grandeur d'une unité:Temps`,
  forfait: $localize`:Grandeur d'une unité:Forfait`,
};

export const LIBELLES_ORIGINE_PRIX: Record<OriginePrix, string> = {
  base: $localize`:Origine d'un prix proposé:Prix de base`,
  tarif: $localize`:Origine d'un prix proposé:Liste de prix`,
  quantite: $localize`:Origine d'un prix proposé:Prix par quantité`,
  promotion: $localize`:Origine d'un prix proposé:Promotion`,
  remise_client: $localize`:remise de prix|Origine d'un prix proposé:Remise client`,
  bareme: $localize`:Origine d'un prix proposé:Barème`,
  regle: $localize`:Origine d'un prix proposé:Règle de prix`,
};

/** Noms des champs d'un article, pour l'historique. */
export const LIBELLES_CHAMPS_ARTICLE: Record<string, string> = {
  code: $localize`:Champ d'un article, historique:Code`,
  designation: $localize`:Champ d'un article, historique:Désignation`,
  description: $localize`:Champ d'un article, historique:Description`,
  nature: $localize`:Champ d'un article, historique:Nature`,
  familleId: $localize`:Champ d'un article, historique:Famille`,
  uniteId: $localize`:Champ d'un article, historique:Unité`,
  tauxTvaId: $localize`:Champ d'un article, historique:TVA`,
  prixAchat: $localize`:Champ d'un article, historique:Prix d'achat`,
  modePrix: $localize`:Champ d'un article, historique:Mode de prix`,
  coefficient: $localize`:Champ d'un article, historique:Coefficient`,
  prixVente: $localize`:Champ d'un article, historique:Prix de vente`,
  compteVente: $localize`:Champ d'un article, historique:Compte de vente`,
  compteAchat: $localize`:Champ d'un article, historique:Compte d'achat`,
  codeBarre: $localize`:Champ d'un article, historique:Code-barres`,
  longueur: $localize`:Champ d'un article, historique:Longueur`,
  largeur: $localize`:Champ d'un article, historique:Largeur`,
  epaisseur: $localize`:Champ d'un article, historique:Épaisseur`,
  perteDefaut: $localize`:Champ d'un article, historique:Perte`,
  notes: $localize`:Champ d'un article, historique:Notes`,
  composants: $localize`:Champ d'un article, historique:Composition`,
  fournisseurs: $localize`:Champ d'un article, historique:Fournisseurs`,
  prixParticuliers: $localize`:Champ d'un article, historique:Listes de prix`,
  baremes: $localize`:Champ d'un article, historique:Barèmes`,
  proprietes: $localize`:Champ d'un article, historique:Propriétés`,
  references: $localize`:Champ d'un article, historique:Références`,
  associations: $localize`:Champ d'un article, historique:Articles liés`,
  ecoContributions: $localize`:Champ d'un article, historique:Éco-contribution`,
  medias: $localize`:Champ d'un article, historique:Médias`,
};
