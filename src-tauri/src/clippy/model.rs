use serde::{Deserialize, Deserializer, Serialize};

pub const MODELE_DEFAUT: &str = "gemini-2.5-flash";
pub const VITESSES_AUTORISEES: &[&str] = &["normale", "rapide", "manuel"];

/// Identifiant de modèle Gemini acceptable (`gemini-2.5-flash`, `gemini-3-pro-preview`…) : la liste
/// des modèles change chez Google, on n'impose que la forme.
pub fn modele_valide(id: &str) -> bool {
    let reste = match id.strip_prefix("gemini-") {
        Some(r) => r,
        None => return false,
    };
    !reste.is_empty() && id.len() <= 64 && reste.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-')
}

/// Modèle proposé dans Préférences › Assistant (lu auprès de l'API pour la clé).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ModeleGemini {
    pub valeur: String,
    pub libelle: String,
}

/// Désérialise `null` comme `T::default()` (Gemini renvoie parfois `null` au lieu de `[]` ou `false`).
fn null_ou_defaut<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

/// Réglages de Clippy renvoyés au front (la clé API n'est jamais renvoyée en clair).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ParametresClippy {
    pub modele: String,
    pub cle_enregistree: bool,
    pub vitesse: String,
}

/// Sauvegarde des réglages depuis Préférences › Assistant (Clippy).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParametresClippySaisie {
    pub modele: String,
    pub vitesse: String,
    pub cle_api: Option<String>,
    #[serde(default)]
    pub effacer_cle: bool,
}

/// Message de l'historique de conversation envoyé à Gemini.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MessageClippy {
    pub role: String,
    pub texte: String,
}

/// Élément interactif ou repère visible sur l'écran actuel, observé par le front.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ElementEcran {
    /// Référence temporaire (`e1`, `e2`…) injectée dans le DOM par l'observateur.
    pub ref_id: String,
    pub balise: String,
    #[serde(default)]
    pub type_champ: Option<String>,
    pub libelle: String,
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(default)]
    pub route: Option<String>,
    /// True si le champ contient déjà une saisie (sans transmettre de donnée sensible).
    #[serde(default)]
    pub rempli: bool,
    /// True si le champ est actuellement en erreur de validation (`aria-invalid="true"`).
    #[serde(default)]
    pub invalide: bool,
    /// True si cliquer sur cet élément écrirait ou supprimerait des données en base.
    #[serde(default)]
    pub mutation: bool,
    /// navigation, ouverture, champ, ecriture ou repere (liste blanche de l'observateur, docs/clippy.md).
    #[serde(default)]
    pub nature: String,
    #[serde(default)]
    pub desactive: bool,
    /// Pour les cases à cocher et boutons radio : état coché/décoché.
    #[serde(default)]
    pub coche: Option<bool>,
    /// Pour un `<select>` : libellé de l'option actuellement sélectionnée (jamais de texte libre client).
    #[serde(default)]
    pub selection: Option<String>,
    /// True si l'élément se trouve dans une boîte de dialogue `<dialog open>`.
    #[serde(default)]
    pub dans_modale: bool,
}

/// Photographie sémantique légère de l'écran actuellement affiché dans anvaya.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EtatEcran {
    #[serde(default)]
    pub route: String,
    #[serde(default)]
    pub titre_page: String,
    #[serde(default)]
    pub texte_resume: String,
    #[serde(default)]
    pub erreurs_visibles: Vec<String>,
    #[serde(default)]
    pub elements: Vec<ElementEcran>,
}

/// Compteurs et indicateurs booléens anonymisés lus côté Rust (aucune donnée client, aucun montant, aucun secret).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ContexteBase {
    pub nb_clients: i64,
    pub nb_fournisseurs: i64,
    pub nb_articles: i64,
    pub nb_devis: i64,
    pub nb_devis_acceptes: i64,
    pub nb_commandes_en_cours: i64,
    pub nb_factures: i64,
    pub nb_factures_emises: i64,
    pub nb_avoirs: i64,
    /// Règlements clients enregistrés (phase 6).
    #[serde(default)]
    pub nb_reglements: i64,
    /// Échéances de factures dont la date est passée et qui restent dues (nombre, jamais de montant).
    #[serde(default)]
    pub nb_echeances_en_retard: i64,
    pub nb_catalogues_fournisseurs: i64,
    pub nb_modeles_configurateur: i64,
    pub societe_siret_renseigne: bool,
    /// `"aucun"`, `"smtp"` ou `"microsoft_graph"`.
    pub email_mode: String,
    pub pdp_configure: bool,
    /// `"sandbox"` ou `"production"` si Super PDP a été vérifié.
    pub pdp_environnement: Option<String>,
    pub gdrive_configure: bool,
    /// Factures et avoirs à une entreprise ou à un organisme public à transmettre, refusés ou
    /// rejetés (phase 12). Un nombre, jamais un numéro.
    #[serde(default)]
    pub nb_factures_a_transmettre: i64,
    /// Éléments d'e-reporting à transmettre (ce mois et le précédent).
    #[serde(default)]
    pub nb_ereporting_a_transmettre: i64,
    /// Prochaine date limite de dépôt à la plateforme (AAAA-MM-JJ).
    #[serde(default)]
    pub prochaine_limite_ereporting: Option<String>,
    /// Régime de TVA de l'e-reporting choisi.
    #[serde(default)]
    pub regime_ereporting_choisi: bool,
    /// Factures fournisseurs dont l'échéance est passée et qui restent à payer (phase 7D, des nombres).
    #[serde(default)]
    pub nb_factures_fournisseurs_en_retard: i64,
    /// Factures fournisseurs à payer dans les 7 jours.
    #[serde(default)]
    pub nb_factures_fournisseurs_7_jours: i64,
    /// Factures reçues par la plateforme à traiter (phase 7E, un nombre).
    #[serde(default)]
    pub nb_factures_recues_a_traiter: i64,
    /// Comptabilité (phase 10D) : écritures pas encore validées datées d'avant le mois précédent.
    #[serde(default)]
    pub nb_ecritures_a_valider: i64,
    /// Comptabilité : écritures automatiques qui ne peuvent pas être faites (compte manquant…).
    #[serde(default)]
    pub nb_anomalies_compta: i64,
    /// Opérations de relevés bancaires pas encore pointées (phase 10E).
    #[serde(default)]
    pub nb_operations_a_pointer: i64,
    /// Sociétés de la liste (phase 14, un nombre ; jamais leurs noms).
    #[serde(default)]
    pub nb_societes: i64,
}

/// Requête de discussion ou de poursuite de démonstration envoyée à `clippy_discuter`.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequeteClippy {
    #[serde(default)]
    pub historique: Vec<MessageClippy>,
    pub question: String,
    #[serde(default)]
    pub activite: String,
    #[serde(default)]
    pub ecran: EtatEcran,
    /// True lors d'un tour autonome de la boucle Observer -> Décider -> Agir.
    #[serde(default)]
    pub mode_suite: bool,
    /// Résumé des étapes déjà exécutées dans la démonstration en cours.
    #[serde(default)]
    pub etapes_faites: Vec<String>,
    /// Écrans d'anvaya tirés du menu : « Groupe › Section › Libellé → /route ».
    #[serde(default)]
    pub carte: Vec<String>,
}

/// Action générique décidée dynamiquement par Gemini sur l'écran observé.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ActionAgent {
    /// `"naviguer" | "cliquer" | "saisir" | "choisir" | "surligner" | "montrer"`
    #[serde(rename = "type")]
    pub type_action: String,
    /// Titre court de l'étape affiché dans la bulle Clippy.
    #[serde(default, deserialize_with = "null_ou_defaut")]
    pub titre: String,
    /// Explication pédagogique en français.
    #[serde(default, deserialize_with = "null_ou_defaut")]
    pub explication: String,
    /// Référence d'élément (`e1`, `e2`…) issue du snapshot `ecran.elements`.
    #[serde(default)]
    pub ref_id: Option<String>,
    /// Route Angular cible (`naviguer`, `montrer`).
    #[serde(default)]
    pub route: Option<String>,
    /// Valeur à saisir ou option à choisir (`saisir` / `choisir`).
    #[serde(default)]
    pub valeur: Option<String>,
}

/// Plan d'actions renvoyé par Gemini pour le tour courant.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PlanAgent {
    #[serde(default, deserialize_with = "null_ou_defaut")]
    pub titre: String,
    #[serde(default, deserialize_with = "null_ou_defaut")]
    pub actions: Vec<ActionAgent>,
    /// Si true, le front ré-observe le nouvel écran après exécution de ces actions et rappelle Clippy.
    #[serde(default, deserialize_with = "null_ou_defaut")]
    pub continuer_apres: bool,
}

/// Réponse de Clippy renvoyée au front.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReponseClippy {
    #[serde(default, deserialize_with = "null_ou_defaut")]
    pub reponse: String,
    #[serde(default)]
    pub plan: Option<PlanAgent>,
}
