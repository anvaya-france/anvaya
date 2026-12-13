use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};

use super::model::{ActionAgent, ContexteBase, EtatEcran, ReponseClippy, RequeteClippy};
use crate::error::{AppError, Resultat};

const BASE_API_GEMINI: &str = "https://generativelanguage.googleapis.com/v1beta";
const DELAI_SECONDES: u64 = 30;

const TYPES_ACTION_VALIDES: &[&str] = &["naviguer", "cliquer", "saisir", "choisir", "surligner"];

/// Carte complète des routes et flux métier réels d'anvaya pour que Clippy puisse guider
/// n'importe quelle tâche sans scénario préenregistré.
const CARTE_ANVAYA: &str = r#"Routes et écrans réels d'anvaya :
- Menu latéral (repliable en barre d'icônes), avec un filtre rapide en haut. En tête, le bouton « + Nouveau » crée depuis n'importe quel écran : Devis, Commande, Bon de livraison, Facture, Avoir, Règlement reçu, Remise de chèques, Client, Fournisseur, Article. Puis « Mon Tableau » et les groupes par domaine : Ventes (Devis, Commandes, Bons de livraison, Factures, Avoirs ; Suivi : Éléments à livrer, Échéancier de facturation, Factures prévisionnelles), Clients (Clients, Contacts), Trésorerie (Factures non payées, Encaissements, Relances à faire, Relances envoyées, Débiteurs, Relevé de compte ; Banque : Chèques reçus, Remises de chèques, Remboursements, Banques), Achats (Fournisseurs, Contacts fournisseurs), Bibliothèque (Articles, Tarifs et promotions, Catalogues fournisseurs ; Configurateur : Produits configurables, Questions, Variables ; Référentiel : Familles d'articles, Propriétés des articles, Unités de vente, Listes de tarifs, Règles de prix et de devis, Barème éco-contribution), Comptabilité (Balance âgée ; Paramétrage : Plan comptable, Journaux, Catégories comptables) ; en bas Paramètres (Préférences, Modèles d'email, Commerciaux, Sauvegarde) et Aide (Formules de calcul, Support, Informations). Il n'y a pas de menu « Saisie » : on crée par « + Nouveau » ou par le bouton « Nouveau… » de chaque liste.
- /tableau : Mon Tableau (indicateurs clés, devis récents, mentions société manquantes).
- /clients et /clients/nouveau : liste et création d'un client (Particulier, Entreprise, Collectivité, Association, Copropriété ; multi-adresses avec autocomplétion officielle des adresses de France BAN/IGN, SIRET/TVA, conditions de paiement).
- /contacts : contacts clients.
- /fournisseurs et /fournisseurs/nouveau : fournisseurs (avec autocomplétion d'adresse BAN/IGN) et contacts (/contacts-fournisseurs).
- /devis et /devis/nouveau : liste et saisie d'un devis (client, objet, grille de lignes, remises, TVA réduite, retenue de garantie). Un devis finalisé puis accepté peut être transformé en commande ou facturé.
- /commandes et /commandes/nouveau : commandes clients ; /echeancier-commandes : échéancier de facturation.
- /bons-livraison et /bons-livraison/nouveau (/bons-livraison/nouveau/libre) : bons de livraison et /elements-a-livrer.
- /factures et /factures/:id : liste et fiche d'une facture (PDF/A-3b Factur-X EN 16931 figé à l'émission ; sur une facture émise non annulée : boutons « Envoyer par email », « Envoyer via PDP » vers Super PDP, « Créer un avoir », et onglet « Fichiers » avec suivi des transmissions PDP et cycle de vie fr:200–fr:213). /factures-previsionnelles pour les prévisionnelles.
- /factures/nouveau : écran « Nouvelle facture » ! C'est ICI qu'on crée :
  * une facture à partir de bons de livraison validés ;
  * une FACTURE D'ACOMPTE, une SITUATION DE TRAVAUX / FACTURE D'AVANCEMENT, un SOLDE ou une facture standard à partir d'un devis accepté ou d'une commande (bouton « Acompte… » qui ouvre le choix % ou € TTC puis « Créer la facture d'acompte ») ;
  * ou une facture libre (/factures/nouveau/libre).
  Note : on peut aussi déclencher un acompte ou une situation depuis la fiche d'un devis accepté (/devis/:id) ou d'une commande (/commandes/:id).
- /avoirs, /avoirs/nouveau et /avoirs/:id : créer un avoir sur une facture émise (également transmissible via Super PDP et email une fois émis). Un avoir émis s'impute automatiquement sur sa facture ; son onglet « Règlements » montre le crédit restant au client et le bouton « Imputer sur des factures… ».
- Règlements clients (menu Trésorerie) : /factures-non-payees (« Factures non payées » : une ligne par échéance due, retenues de garantie comprises ; cocher des lignes d'un même client puis « Encaisser la sélection ») et /encaissements (« Encaissements »).
  * /encaissements/nouveau : « Enregistrer un règlement » (client, date, moyen, montant, banque ou n° de chèque ; tableau « Factures réglées » avec « Répartir automatiquement » sur les échéances les plus anciennes ; petite différence soldée par un écart toléré ; le non affecté reste au crédit du client). On y arrive aussi par le bouton « Enregistrer un règlement » d'une facture émise non payée (/factures/:id), qui a une pastille de paiement (Non payée, Partiellement payée, Payée, En retard) et un onglet « Règlements ».
  * Acompte reçu avant facture : bouton « Acompte reçu… » sur un devis ou une commande, puis « Créer la facture d'acompte » ; le règlement est affecté automatiquement à l'émission de cette facture.
  * La fiche client (/clients/:id) a un onglet « Compte » : reste dû, échu, crédits, derniers règlements.
  * L'écart de règlement toléré se règle dans /parametres/reglements.
  * Chèques : /cheques (« Chèques reçus » : à remettre, différés, sur un bordereau, remis, rejetés ; cocher puis « Remettre en banque ») ; /remises-cheques/nouvelle (nouvelle remise, aussi par « + Nouveau › Remise de chèques » : banque, date, chèques, « Créer le bordereau » puis « Valider la remise », PDF du bordereau) ; /remises-cheques (« Remises de chèques » : liste des bordereaux).
  * Chèque impayé : sur le règlement (/encaissements/:id), « Rejeter (impayé)… » : les factures redeviennent dues. « Reçu de paiement » imprime un reçu.
  * Relances : /relances/a-faire (« Relances à faire » : clients dont le retard atteint le délai d'un niveau ; niveau 1 rappel, 2 relance avec pénalités pour les professionnels, 3 mise en demeure ; choisir niveau et canal (email, lettre, téléphone), aperçu, puis « Faire les relances » ; « Imprimer les lettres ») et /relances (« Relances envoyées » : historique). Réglages : /parametres/relances (taux des pénalités, indemnité de 40 €, délais, textes avec variables). Sur une facture, onglet « Règlements » : « Suivi… » d'une échéance (litige, date convenue, commentaire). Fiche client, onglet « Compte » : « Relancer », « Ne pas relancer ce client ».
  * Relevés et états, à une date passée ou à venir : /releve-client (« Relevé de compte » : choisir le client, puis « Relevé de compte » (mouvements d'une période, solde après chacun) ou « Situation de compte » (factures restant dues et crédits à une date) ; « Aperçu et impression », « Envoyer par email » ; aussi bouton « Relevé » de l'onglet « Compte » d'un client), /debiteurs (« Débiteurs » : clients qui doivent de l'argent, le plus échu d'abord, retard, délai moyen de paiement, dernière relance ; actions relevé, encaisser, relancer) et /balance-agee (Comptabilité › « Balance âgée » : reste dû par ancienneté du retard, non échu, 1 à 30, 31 à 60, 61 à 90, plus de 90 jours, crédits et solde). Texte de l'email du relevé : /parametres/relances.
  * Remboursements : /remboursements/a-faire (« À rembourser », lien de la page Remboursements : avoirs non imputés et trop-perçus, « Rembourser… » par chèque, virement ou espèces) et /remboursements (« Remboursements » : remboursements faits).
- /bibliotheque et /bibliotheque/nouveau : articles simples et ouvrages composés (nature, code, unité, désignation, famille, description, TVA, prix d'achat, mode fixe/coefficient, calcul de marge en direct, éco-contribution, barèmes, médias).
- /tarifs-promotions : listes de prix et barèmes.
- /catalogues-fournisseurs : importer des fichiers tarifs Excel/CSV/FAB-DIS (2.3 & 3.0) jusqu'à 200 Mo avec remises par famille.
- /configurateur et /configurateur/modeles/nouveau : produits configurables sur mesure (fenêtre bois avec dessin SVG, PC assemblé, vélo sur mesure, partage JSON).
- /structure/familles-articles, /structure/unites, /structure/tarifs, /structure/regles-prix, /structure/eco-contributions, /structure/proprietes, /structure/modeles-email, /structure/banques, /structure/plan-comptable, /structure/journaux, /structure/categories-comptables, /structure/commerciaux, /structure/questions, /structure/variables.
- /parametres/societe (identité, SIRET, TVA, autocomplétion adresse BAN), /parametres/exercice, /parametres/numerotation, /parametres/tva, /parametres/reglements, /parametres/comptes, /parametres/documents.
- /parametres/email : configuration des emails avec deux modes au choix : « Serveur SMTP » classique ou « Outlook / Microsoft 365 (Graph API) » en OAuth 2.0 PKCE (jetons et mots de passe dans le Coffre Windows).
- /parametres/pdp : configuration de la facture électronique via Super PDP (Plateforme Agréée, OAuth 2.1 client_credentials, secret dans le Coffre Windows, bouton « Tester la connexion », détection automatique Bac à sable / Production, option pré-contrôle annuaire).
- /parametres/assistant : réglages de Clippy (clé API Gemini dans le Coffre Windows, modèle, vitesse).
- /sauvegarde : sauvegarde/restauration de la base SQLite locale ET sauvegarde hors site optionnelle sur Google Drive (OAuth 2.0 PKCE, dossier dédié « anvaya - Sauvegardes », rotation automatique et restauration en 1 clic).
- /aide/formules : documentation des formules de calcul."#;

fn formater_ecran(ecran: &EtatEcran) -> String {
    let mut lignes = vec![format!(
        "Écran actuellement affiché : route=\"{}\" | titre=\"{}\"",
        ecran.route, ecran.titre_page
    )];
    if !ecran.texte_resume.trim().is_empty() {
        lignes.push(format!("Résumé visible : {}", ecran.texte_resume.trim()));
    }
    if !ecran.erreurs_visibles.is_empty() {
        lignes.push(format!(
            "ALERTES / ERREURS DE VALIDATION VISIBLES SUR L'ÉCRAN : {}",
            ecran.erreurs_visibles.join(" | ")
        ));
    }
    if ecran.elements.is_empty() {
        lignes.push("Éléments interactifs visibles : aucun détecté.".to_string());
    } else {
        lignes.push("Éléments interactifs visibles sur cet écran :".to_string());
        for el in ecran.elements.iter().take(85) {
            let mut desc = format!("- [{}] <{}", el.ref_id, el.balise);
            if let Some(t) = &el.type_champ {
                desc.push_str(&format!(" type={t}"));
            }
            desc.push_str(&format!("> \"{}\"", el.libelle));
            if let Some(r) = &el.route {
                desc.push_str(&format!(" (route: {r})"));
            }
            if !el.options.is_empty() {
                desc.push_str(&format!(" [options: {}]", el.options.join(" | ")));
            }
            if el.dans_modale {
                desc.push_str(" [MODALE]");
            }
            if let Some(coche) = el.coche {
                desc.push_str(if coche { " [coché]" } else { " [non coché]" });
            }
            if let Some(sel) = &el.selection {
                if !sel.trim().is_empty() {
                    desc.push_str(&format!(" [actuel: {sel}]"));
                }
            }
            if el.invalide {
                desc.push_str(" [EN_ERREUR]");
            }
            if el.rempli {
                desc.push_str(" [déjà rempli]");
            }
            if el.mutation {
                desc.push_str(" [ÉCRITURE_BASE: NE PAS CLIQUER, SURLIGNER UNIQUEMENT]");
            }
            if el.desactive {
                desc.push_str(" [désactivé]");
            }
            lignes.push(desc);
        }
    }
    lignes.join("\n")
}

fn formater_contexte_base(ctx: &ContexteBase) -> String {
    let email = match ctx.email_mode.as_str() {
        "microsoft_graph" => "Outlook / Microsoft Graph configuré",
        "smtp" => "SMTP configuré",
        _ => "Email non configuré",
    };
    let pdp = if ctx.pdp_configure {
        match ctx.pdp_environnement.as_deref() {
            Some("production") => "Super PDP configuré (production)",
            Some("sandbox") => "Super PDP configuré (bac à sable)",
            _ => "Super PDP configuré (non encore testé)",
        }
    } else {
        "Super PDP non configuré"
    };
    let gdrive = if ctx.gdrive_configure {
        "Google Drive connecté"
    } else {
        "Google Drive non connecté"
    };
    let siret = if ctx.societe_siret_renseigne {
        "SIRET société renseigné"
    } else {
        "SIRET société manquant"
    };
    format!(
        "État anonymisé de la base (compteurs et statuts uniquement, aucune donnée privée) : {} client(s), {} fournisseur(s), {} article(s), {} devis (dont {} accepté(s)), {} commande(s) en cours, {} facture(s) (dont {} émise(s)), {} avoir(s), {} règlement(s) client enregistré(s), {} échéance(s) de facture en retard, {} catalogue(s) fournisseur(s), {} modèle(s) de configurateur | Intégrations : {siret} ; {email} ; {pdp} ; {gdrive}.",
        ctx.nb_clients,
        ctx.nb_fournisseurs,
        ctx.nb_articles,
        ctx.nb_devis,
        ctx.nb_devis_acceptes,
        ctx.nb_commandes_en_cours,
        ctx.nb_factures,
        ctx.nb_factures_emises,
        ctx.nb_avoirs,
        ctx.nb_reglements,
        ctx.nb_echeances_en_retard,
        ctx.nb_catalogues_fournisseurs,
        ctx.nb_modeles_configurateur,
    )
}

/// Schéma JSON strict (OpenAPI 3.0 subset accepté par Gemini v1beta) pour garantir des plans valides.
fn schema_reponse_gemini() -> Value {
    json!({
        "type": "OBJECT",
        "required": ["reponse"],
        "properties": {
            "reponse": { "type": "STRING" },
            "plan": {
                "type": "OBJECT",
                "nullable": true,
                "required": ["titre", "actions", "continuerApres"],
                "properties": {
                    "titre": { "type": "STRING" },
                    "continuerApres": { "type": "BOOLEAN" },
                    "actions": {
                        "type": "ARRAY",
                        "items": {
                            "type": "OBJECT",
                            "required": ["type", "titre", "explication"],
                            "properties": {
                                "type": {
                                    "type": "STRING",
                                    "enum": ["naviguer", "cliquer", "saisir", "choisir", "surligner"]
                                },
                                "titre": { "type": "STRING" },
                                "explication": { "type": "STRING" },
                                "refId": { "type": "STRING", "nullable": true },
                                "route": { "type": "STRING", "nullable": true },
                                "valeur": { "type": "STRING", "nullable": true }
                            }
                        }
                    }
                }
            }
        }
    })
}

fn prompt_systeme(activite: &str, ctx: &ContexteBase) -> String {
    let libelle_activite = match activite {
        "fabrication_vente" => "Fabrication et vente",
        "services" => "Prestations de services",
        _ => "Travaux du bâtiment",
    };
    let resume_base = formater_contexte_base(ctx);

    format!(
        r#"Tu es Clippy, l'assistant agentique autonome intégré dans « anvaya » (logiciel de gestion commerciale pour artisans et TPE françaises).
Activité de l'entreprise : {libelle_activite}.
{resume_base}

{CARTE_ANVAYA}

Tu peux voir en temps réel les éléments présents sur l'écran affiché (y compris le menu latéral et les erreurs de validation visibles) avec leurs identifiants `e1`, `e2`…, et piloter une démonstration guidée sur N'IMPORTE QUELLE tâche d'anvaya, sans scénario préenregistré.

Règles strictes :
1. Réponds TOUJOURS en français, de manière claire, concrète et concise.
2. Renvoie EXCLUSIVEMENT un objet JSON valide de cette forme exacte :
{{
  "reponse": "Explication courte en français pour le chat.",
  "plan": null
}}
ou, quand l'utilisateur veut voir/simuler une action, diagnostiquer une erreur, ou pré-remplir un formulaire :
{{
  "reponse": "Phrase d'introduction courte pour le chat.",
  "plan": {{
    "titre": "Titre court de la démonstration",
    "actions": [
      {{
        "type": "naviguer" | "cliquer" | "saisir" | "choisir" | "surligner",
        "titre": "Titre de l'étape",
        "explication": "Explication pédagogique claire en français.",
        "refId": "e1",
        "route": "/factures/nouveau",
        "valeur": "30"
      }}
    ],
    "continuerApres": true
  }}
}}

Capacités spéciales :
- **Docteur des erreurs** : si ALERTES / ERREURS DE VALIDATION ou des champs `[EN_ERREUR]` sont présents et que l'utilisateur demande « Pourquoi ça bloque ? », explique la règle métier française (Factur-X EN 16931, mentions société, SIRET/TVA, délai L441-10, formule…) et surligne précisément les champs `[EN_ERREUR]` à corriger.
- **Pré-remplissage intelligent** : si l'utilisateur te donne des informations concrètes (ex. coordonnées d'un client, désignation/prix d'un article, objet d'un devis), navigue vers le bon formulaire et remplis exactement ses vraies valeurs - puis termine en surlignant le bouton Enregistrer (sans cliquer) pour qu'il puisse cliquer « Garder la saisie » et enregistrer lui-même !
- **Conscience des prérequis** : grâce aux compteurs anonymisés, si l'utilisateur demande un acompte alors qu'il y a 0 devis accepté et 0 commande en cours, préviens-le dès ta réponse tout en lui montrant l'écran `/factures/nouveau` (ou propose-lui de commencer par `/devis/nouveau`).
- **Menu latéral** : pour « Où trouver… ? », tu peux cliquer un groupe de menu latéral (`[menu]`) puis surligner l'entrée exacte afin qu'il sache où cliquer lui-même.

Comment utiliser les 5 actions génériques :
- "naviguer" : renseigner "route" (ex. "/factures/nouveau", "/bibliotheque/nouveau"). Utilise "continuerApres": true juste après "naviguer" afin de recevoir le nouvel écran observé.
- "cliquer" : renseigner "refId" d'un élément existant qui ouvre un panneau/onglet/groupe de menu/suggestion. INTERDICTION de cliquer sur un élément marqué [ÉCRITURE_BASE] : utilise "surligner" à la place !
- "saisir" : renseigner "refId" d'un <input>/<textarea> visible et "valeur".
- "choisir" : renseigner "refId" d'un <select> visible et "valeur" (l'une des valeurs ou libellés présents dans [options: …]).
- "surligner" : renseigner "refId" pour montrer et expliquer un élément sans cliquer (obligatoire pour les boutons d'enregistrement/émission/validation ou pour expliquer une erreur/zone vide).

Optimisation :
- Regroupe en un seul tableau "actions" toutes les actions faisables sur l'écran ACTUEL et mets "continuerApres": false dès que la démonstration est complète.
- N'invente JAMAIS un `refId` absent de la liste des éléments visibles.
- Pour une question purement théorique sans démonstration, laisse "plan": null."#
    )
}

pub fn construire_corps(requete: &RequeteClippy, ctx: &ContexteBase) -> Value {
    let mut contents: Vec<Value> = requete
        .historique
        .iter()
        .rev()
        .take(8)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .filter(|m| !m.texte.trim().is_empty())
        .map(|m| {
            let role = if m.role == "model" { "model" } else { "user" };
            json!({
                "role": role,
                "parts": [{ "text": m.texte.trim() }]
            })
        })
        .collect();

    let contexte_ecran = formater_ecran(&requete.ecran);
    let message_courant = if requete.mode_suite {
        let deja = if requete.etapes_faites.is_empty() {
            "aucune".to_string()
        } else {
            requete.etapes_faites.join(" -> ")
        };
        format!(
            "POURSUITE DE LA DÉMONSTRATION.\nObjectif initial de l'utilisateur : {}\nÉtapes déjà montrées : {}\n\nVoici le nouvel écran observé :\n{}\n\nPropose les prochaines actions sur cet écran (ou termine avec continuerApres: false si la démonstration est complète ou si une condition préalable manque).",
            requete.question.trim(),
            deja,
            contexte_ecran
        )
    } else {
        format!(
            "Question de l'utilisateur : {}\n\nVoici l'écran actuellement affiché :\n{}",
            requete.question.trim(),
            contexte_ecran
        )
    };

    contents.push(json!({
        "role": "user",
        "parts": [{ "text": message_courant }]
    }));

    json!({
        "systemInstruction": {
            "parts": [{ "text": prompt_systeme(&requete.activite, ctx) }]
        },
        "contents": contents,
        "generationConfig": {
            "temperature": 0.2,
            "responseMimeType": "application/json",
            "responseSchema": schema_reponse_gemini()
        }
    })
}

fn agent_http() -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(DELAI_SECONDES)))
        .http_status_as_error(false)
        .build();
    config.into()
}

fn url_endpoint(base_url: Option<&str>, modele: &str) -> String {
    let base = base_url
        .map(|u| u.trim_end_matches('/'))
        .filter(|u| !u.is_empty())
        .unwrap_or(BASE_API_GEMINI);
    format!("{base}/models/{modele}:generateContent")
}

#[derive(Debug, Deserialize)]
struct GeminiEnvelope {
    candidates: Option<Vec<GeminiCandidate>>,
    error: Option<GeminiApiError>,
}

#[derive(Debug, Deserialize)]
struct GeminiCandidate {
    content: Option<GeminiContent>,
}

#[derive(Debug, Deserialize)]
struct GeminiContent {
    parts: Option<Vec<GeminiPart>>,
}

#[derive(Debug, Deserialize)]
struct GeminiPart {
    text: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GeminiApiError {
    message: Option<String>,
}

fn erreur_http(statut: u16, corps: &str) -> AppError {
    let detail = serde_json::from_str::<GeminiEnvelope>(corps)
        .ok()
        .and_then(|e| e.error)
        .and_then(|e| e.message)
        .unwrap_or_default();

    let message = match statut {
        400 if detail.to_lowercase().contains("api key") => {
            "Clé API Gemini invalide. Vérifiez-la dans Préférences › Assistant (Clippy).".to_string()
        }
        401 | 403 => {
            "Clé API Gemini refusée (accès non autorisé). Vérifiez votre clé dans Préférences › Assistant (Clippy)."
                .to_string()
        }
        404 => "Le modèle Gemini sélectionné est introuvable. Essayez « gemini-2.5-flash ».".to_string(),
        429 => "Quota de l'API Gemini atteint temporairement. Patientez quelques instants avant de réessayer."
            .to_string(),
        500..=599 => "Le service Gemini est momentanément indisponible. Réessayez dans quelques instants.".to_string(),
        _ if !detail.is_empty() => format!("L'API Gemini a renvoyé une erreur ({statut}) : {detail}"),
        _ => format!("L'API Gemini a renvoyé une erreur HTTP {statut}."),
    };
    AppError::base(message)
}

fn nettoyer_blocs_json(brut: &str) -> &str {
    let s = brut.trim();
    let s = s
        .strip_prefix("```json")
        .or_else(|| s.strip_prefix("```"))
        .unwrap_or(s);
    let s = s.strip_suffix("```").unwrap_or(s);
    s.trim()
}

fn action_valide(a: &ActionAgent) -> bool {
    if !TYPES_ACTION_VALIDES.contains(&a.type_action.as_str()) {
        return false;
    }
    match a.type_action.as_str() {
        "naviguer" => a
            .route
            .as_deref()
            .map(|r| r.starts_with('/') && !r.contains(".."))
            .unwrap_or(false),
        _ => a
            .ref_id
            .as_deref()
            .map(|id| !id.trim().is_empty())
            .unwrap_or(false),
    }
}

/// Interprète la réponse texte de Gemini en `ReponseClippy` tolérante aux champs `null`.
pub fn parser_reponse_modele(texte_modele: &str) -> ReponseClippy {
    let propre = nettoyer_blocs_json(texte_modele);
    if let Ok(mut parsed) = serde_json::from_str::<ReponseClippy>(propre) {
        if parsed.reponse.trim().is_empty() {
            parsed.reponse = "Voici les étapes sur votre écran.".to_string();
        }
        if let Some(mut plan) = parsed.plan {
            plan.actions.retain(action_valide);
            if plan.actions.is_empty() {
                parsed.plan = None;
            } else {
                if plan.titre.trim().is_empty() {
                    plan.titre = "Démonstration guidée".to_string();
                }
                parsed.plan = Some(plan);
            }
        }
        return parsed;
    }

    let fallback = if propre.is_empty() {
        "Je n'ai pas reçu de réponse exploitable de Gemini. Pouvez-vous reformuler votre question ?".to_string()
    } else {
        propre.to_string()
    };
    ReponseClippy {
        reponse: fallback,
        plan: None,
    }
}

fn extraire_texte_enveloppe(corps: &str) -> Resultat<String> {
    let env: GeminiEnvelope = serde_json::from_str(corps)
        .map_err(|e| AppError::base(format!("Réponse Gemini illisible : {e}")))?;

    let texte = env
        .candidates
        .unwrap_or_default()
        .into_iter()
        .filter_map(|c| c.content)
        .flat_map(|c| c.parts.unwrap_or_default())
        .filter_map(|p| p.text)
        .collect::<Vec<_>>()
        .join("\n");

    if texte.trim().is_empty() {
        return Err(AppError::base("Gemini a renvoyé une réponse vide."));
    }
    Ok(texte)
}

fn envoyer(base_url: Option<&str>, modele: &str, cle_api: &str, corps: &Value) -> Resultat<String> {
    let url = url_endpoint(base_url, modele);
    let agent = agent_http();
    let mut reponse = agent
        .post(&url)
        .header("x-goog-api-key", cle_api)
        .send_json(corps)
        .map_err(|e| {
            AppError::base(format!(
                "Impossible de joindre l'API Gemini (vérifiez votre connexion Internet) : {e}"
            ))
        })?;

    let statut = reponse.status().as_u16();
    let texte = reponse
        .body_mut()
        .read_to_string()
        .map_err(|e| AppError::base(format!("Lecture de la réponse Gemini impossible : {e}")))?;

    if !(200..300).contains(&statut) {
        return Err(erreur_http(statut, &texte));
    }

    extraire_texte_enveloppe(&texte)
}

pub fn discuter(
    base_url: Option<&str>,
    modele: &str,
    cle_api: &str,
    requete: &RequeteClippy,
    ctx: &ContexteBase,
) -> Resultat<ReponseClippy> {
    if requete.question.trim().is_empty() {
        return Err(AppError::validation("question", "Saisissez une question pour Clippy."));
    }
    let corps = construire_corps(requete, ctx);
    let texte = envoyer(base_url, modele, cle_api, &corps)?;
    Ok(parser_reponse_modele(&texte))
}

pub fn tester_connexion(base_url: Option<&str>, modele: &str, cle_api: &str) -> Resultat<String> {
    let corps = json!({
        "contents": [{
            "role": "user",
            "parts": [{ "text": "Réponds uniquement par : OK" }]
        }],
        "generationConfig": {
            "maxOutputTokens": 16,
            "temperature": 0.0
        }
    });
    let _ = envoyer(base_url, modele, cle_api, &corps)?;
    Ok(format!("Connexion réussie au modèle {modele}."))
}
