use std::collections::HashMap;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};

use super::model::{modele_valide, ActionAgent, ContexteBase, ElementEcran, EtatEcran, ModeleGemini, PlanAgent, ReponseClippy, RequeteClippy};
use crate::error::{AppError, Resultat};
use crate::tr;

const BASE_API_GEMINI: &str = "https://generativelanguage.googleapis.com/v1beta";
/// Délai d'une réponse de Gemini (un modèle qui raisonne peut dépasser 30 s).
const DELAI_SECONDES: u64 = 60;
/// Attente avant de réessayer une fois après un 429 ou un 5xx (Gemini surchargé).
const ATTENTE_REESSAI_MS: u64 = if cfg!(test) { 50 } else { 1500 };
/// Actions d'un plan au plus.
const MAX_ACTIONS: usize = 12;

const TYPES_ACTION_VALIDES: &[&str] = &["naviguer", "cliquer", "saisir", "choisir", "surligner", "montrer"];

/// Gemini injoignable, trop lent ou surchargé : le front répond alors avec son aide locale.
fn indisponible(message: impl Into<String>) -> AppError {
    AppError::validation("gemini", message)
}

/// Carte complète des routes et flux métier réels d'anvaya pour que Clippy puisse guider
/// n'importe quelle tâche sans scénario préenregistré (consigne pour l'IA, dans la langue de
/// l'interface : un bloc par écran ou par domaine).
fn carte_anvaya() -> String {
    [
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"Fonctionnement des écrans d'anvaya (la liste complète des écrans et de leur place dans le menu est donnée plus bas) :"#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"- Menu latéral (repliable en barre d'icônes), avec un filtre rapide en haut. En tête, le bouton « + Nouveau » crée depuis n'importe quel écran. Puis « Mon Tableau » et les groupes par domaine ; Paramètres et Aide en bas. Il n'y a pas de menu « Saisie » pour créer les documents (devis, factures, commandes…) : on les crée par « + Nouveau » ou par le bouton « Nouveau… » de chaque liste. Comptabilité › Saisie ne sert qu'aux écritures comptables."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"- /tableau : Mon Tableau (indicateurs clés, devis récents, mentions société manquantes)."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"- /clients et /clients/nouveau : liste et création d'un client (Particulier, Entreprise, Collectivité, Association, Copropriété ; multi-adresses avec autocomplétion officielle des adresses de France BAN/IGN, SIRET/TVA, conditions de paiement)."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"- /contacts : contacts clients."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"- /fournisseurs et /fournisseurs/nouveau : fournisseurs (avec autocomplétion d'adresse BAN/IGN) et contacts (/contacts-fournisseurs)."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"- Achats (menu Achats › Documents) : /demandes-prix (« Demandes de prix » : brouillon, envoyée, puis « Accepter et commander » qui crée la commande, ou « Refuser… ») et /commandes-fournisseurs (« Commandes fournisseurs » : brouillon, envoyée, clôturée ou annulée ; aussi « + Nouveau › Commande fournisseur »). Sur la fiche : « Aperçu », « Envoyer par email » (PDF au contact du fournisseur, la commande passe à Envoyée), « Marquer comme envoyée » (commande passée par téléphone), « Dupliquer ». Prix et TVA d'achat repris du tarif du fournisseur. Sur un devis accepté ou une commande client en cours, « Commander aux fournisseurs… » propose les fournitures à commander (composants des ouvrages compris, fournisseur principal, quantité arrondie au conditionnement) et crée une commande en brouillon par fournisseur, livrée à l'entreprise ou sur le chantier. Réceptions (phase 7B) : sur une commande envoyée, « Réceptionner » prépare une réception en brouillon avec tout le reste à recevoir (/receptions/:id/modifier : n° du bon de livraison du fournisseur, quantités vraiment arrivées), puis « Valider la réception » (recevoir plus que commandé se confirme) ; la commande devient « Partiellement reçue » ou « Reçue » ; /receptions liste les réceptions, /elements-a-recevoir (« Éléments à recevoir ») ce qui n'est pas encore arrivé avec les retards ; « Clôturer… » abandonne le reste. Un devis ou une commande client affiche sous chaque ligne ce qui est commandé et reçu chez les fournisseurs. Factures fournisseurs (phase 7C) : /factures-fournisseurs et /avoirs-fournisseurs (« + Nouveau › Facture fournisseur ») ; « Facturer » sur une réception validée ou une commande, ou « Facturer la sélection » en cochant des réceptions dans /receptions, crée une facture en brouillon (/factures-fournisseurs/:id/modifier : n° et date de la facture du fournisseur, reçue le, échéance d'après ses conditions, lignes facultatives et « Saisie rapide » d'un montant HT par compte et taux pour carburant, téléphone, loyer ; « Joindre (PDF ou image)… » le PDF ou une photo, affichés à côté) ; « Enregistrer la facture » donne le numéro FF…, fige les comptes et verrouille ; un doublon (même fournisseur, même numéro, même année) est refusé ; « Mettre à jour le prix d'achat » quand le prix payé diffère du prix connu (écart toléré : Préférences › Documents commerciaux) ; « Créer un avoir » ; « Rouvrir » tant qu'aucun avoir n'en dépend. Paiements fournisseurs (phase 7D, menu Trésorerie › Fournisseurs) : /factures-fournisseurs-a-payer (« Factures fournisseurs à payer » : ce qui reste dû, en retard d'abord ; cocher des factures d'un fournisseur puis « Payer la sélection… » ouvre /paiements-fournisseurs/nouveau où les avoirs du fournisseur se déduisent d'abord, moyen chèque, virement, traite avec son échéance, prélèvement, carte ou espèces ; « Virement SEPA… » pour un ou plusieurs fournisseurs : banque qui paie et date d'exécution, un paiement par fournisseur et un fichier pain.001 (/virements-sepa/:id : « Enregistrer le fichier… » à déposer à la banque, puis « Marquer comme exporté »), IBAN du fournisseur et de la banque obligatoires, format .09 ou .03 réglé par banque dans Trésorerie › Banque › Banques) ; /paiements-fournisseurs (« Paiements fournisseurs », filtre « Chèques à débiter », « Débité le… » sur la fiche) ; /virements-sepa ; sur un avoir fournisseur « Remboursement reçu… » ; l'onglet « Compte » de la fiche fournisseur donne le solde dû à une date. Un paiement est entièrement réparti sur des factures (pas d'acompte avant facture pour l'instant). Factures reçues (phase 7E) : /factures-recues (menu Achats › Documents › « Factures reçues ») liste les factures que les fournisseurs adressent par la plateforme Super PDP (« Actualiser » les lit ; état À traiter, Enregistrée, Approuvée, En litige, Refusée, Paiement transmis) ; sur la fiche /factures-recues/:id, le rendu PDF et les données lues ; « Créer le fournisseur » (fiche préremplie, SIREN inconnu), « Enregistrer la facture d'achat » (crée la facture fournisseur en brouillon, préremplie, à vérifier puis « Enregistrer la facture »), puis les réponses envoyées au fournisseur par la plateforme : « Approuver », « Mettre en litige… » et « Refuser… » (motif et commentaire obligatoires ; un refus est définitif, le fournisseur doit faire un avoir), « Paiement transmis » une fois la facture payée. Comptabilité › États › E-reporting a un onglet « Achats à l'étranger » : factures de fournisseurs établis hors de France déclarées côté acheteur."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"- Comptabilité (phase 10) : /ecritures (Comptabilité › États › « Écritures ») liste les écritures comptables qu'anvaya tient d'après les pièces : factures et avoirs émis (journal VE : 411 du client, produits, TVA), règlements, remises de chèques, rejets, remboursements (journal de la banque ou CA), écarts de règlement et « TVA sur encaissements » de fin de mois (OD : la TVA des services attend l'encaissement en 44574 puis passe en 44571). Une écriture est « Provisoire » tant qu'elle n'est pas validée et suit sa pièce toute seule ; validée, elle ne change plus (une correction donne une contre-passation). Les fiches de facture (onglet Règlements), de règlement et de remise montrent leur écriture ; /ecritures/:id en donne les lignes. Achats (étape 10B) : factures et avoirs fournisseurs enregistrés (journal HA : charges ou immobilisations, TVA déductible 44566, 44562 pour les immobilisations, 44564 en attente pour les services sauf fournisseur ayant opté pour les débits, case de sa fiche ; TVA autoliquidée au taux de la catégorie comptable du fournisseur, 4452 pour l'Union européenne, 44571 pour la sous-traitance), paiements fournisseurs (401 / banque ; traite 401 / 403 puis 403 / banque à son échéance), virement SEPA (une écriture par lot), « TVA sur décaissements » de fin de mois (44564 vers 44566). « Tout recalculer » refait les écritures provisoires. Les anomalies (compte manquant) s'affichent en haut de la page. Début de la comptabilité dans anvaya et journaux : /parametres/comptabilite. Ce qui restait ouvert au début de la comptabilité (factures, avoirs, acomptes, factures fournisseurs d'avant) entre en à-nouveaux (journal AN, contrepartie 890) pour se lettrer avec les règlements qui suivent. Une facture fournisseur dont l'écriture est validée ne se rouvre plus. Écritures saisies (étape 10C) : /ecritures/nouvelle (« + Nouveau › Écriture comptable » : journal, date, pièce, libellé, lignes compte / client ou fournisseur sur un compte 41 ou 40, obligatoire sur 411 et 401 / débit ou crédit ; équilibre affiché, Entrée sur la dernière ligne ajoute la ligne qui équilibre) et /ecritures/saisie (« Saisie au kilomètre » : un journal et un mois, des lignes jour / pièce / compte / tiers / libellé / débit / crédit, les lignes de même jour et même pièce forment une écriture) ; une écriture saisie se modifie (/ecritures/:id/modifier) ou se supprime tant qu'elle n'est pas validée ; rien avant le début de la comptabilité ni dans une période verrouillée. États : /consultation-compte (mouvements d'un compte, d'un client ou d'un fournisseur avec solde progressif), /grand-livre (plage de comptes, ou clients, ou fournisseurs), /balance (générale, clients, fournisseurs : ouverture, mouvements, clôture, sous-totaux par classe), /journaux-comptables (centralisateur par journal et par mois, double-clic : détail) ; chacun s'imprime et s'exporte (Excel, CSV), option « Écritures validées seulement » ; les classes 6 et 7 repartent de zéro au début de l'exercice. N'enregistrez ni ne supprimez jamais une écriture à la place de l'utilisateur. Lettrage et validation (étape 10D) : /lettrage (Comptabilité › Contrôle › « Lettrage » : un compte et un client ou fournisseur, les lignes non lettrées ou lettrées en partie ; les factures et leurs règlements, avoirs et écarts se lettrent tout seuls d'après les affectations, code AA, AB… en minuscules s'il est partiel ; « Lettrer » les lignes cochées, « Délettrer » un lettrage fait à la main, « Lettrer par montant » ; un lettrage automatique se corrige par l'affectation de la pièce) ; /validation-ecritures (« Validation » : « Valider jusqu'au » une date passée, sauvegarde d'abord, numéros définitifs continus par exercice, « Verrouiller la période » avance la date de verrouillage qui ne recule jamais ; une écriture impossible à faire bloque ; la concordance compare le compte de chaque client et fournisseur à ses factures non payées et crédits). Préférences › Exercice liste les exercices avec leurs écritures validées et « Créer l'exercice suivant ». Ne lettrez, ne délettrez et ne validez jamais à la place de l'utilisateur : la validation est définitive. Rapprochement bancaire (étape 10E) : /rapprochement (Trésorerie › Banque › « Rapprochement bancaire », une banque) : « Importer un relevé… » (OFX, CAMT.053, CFONB 120 ou CSV dont on choisit les colonnes une fois par banque ; un fichier déjà importé est refusé, les opérations déjà là écartées, le relevé doit s'équilibrer) ; onglet « À pointer » : les opérations du relevé et les lignes du compte de la banque, « Pointer » celles cochées (même total), « Pointer automatiquement » (même montant et une référence commune, ou seuls de ce montant à quelques jours près), « Pointer les écritures d'avant le premier relevé » ; sur une opération : « Écriture… » (frais, agios : la contrepartie est retenue pour ce libellé, « Créer les écritures connues » les refait), « Encaissement… » ou « Paiement fournisseur… » (formulaires préremplis, la facture citée cochée ; au retour l'opération se pointe) ; onglets « Pointées » (« Dépointer »), « Relevés » (supprimer un relevé) et « État de rapprochement » (solde de la banque, solde du compte, ce qui n'est pas pointé, écart ; imprimable). Ne pointez, n'importez ni ne créez d'écriture à la place de l'utilisateur."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"- /devis et /devis/nouveau : liste et saisie d'un devis (client, objet, grille de lignes, remises, TVA réduite, retenue de garantie). Un devis finalisé puis accepté peut être transformé en commande ou facturé."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"- /commandes et /commandes/nouveau : commandes clients ; /echeancier-commandes : échéancier de facturation."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"- /bons-livraison et /bons-livraison/nouveau (/bons-livraison/nouveau/libre) : bons de livraison et /elements-a-livrer."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"- /factures et /factures/:id : liste et fiche d'une facture (PDF/A-3b Factur-X EN 16931 figé à l'émission ; sur une facture émise non annulée : boutons « Envoyer par email », « Envoyer via PDP » vers Super PDP, « Créer un avoir », et onglet « Fichiers » avec suivi des transmissions PDP et cycle de vie fr:200–fr:213). /factures-previsionnelles pour les prévisionnelles."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"- /factures/nouveau : écran « Nouvelle facture » ! C'est ICI qu'on crée :
  * une facture à partir de bons de livraison validés ;
  * une FACTURE D'ACOMPTE, une SITUATION DE TRAVAUX / FACTURE D'AVANCEMENT, un SOLDE ou une facture standard à partir d'un devis accepté ou d'une commande (bouton « Acompte… » qui ouvre le choix % ou € TTC puis « Créer la facture d'acompte ») ;
  * ou une facture libre (/factures/nouveau/libre).
  Note : on peut aussi déclencher un acompte ou une situation depuis la fiche d'un devis accepté (/devis/:id) ou d'une commande (/commandes/:id)."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"- /avoirs, /avoirs/nouveau et /avoirs/:id : créer un avoir sur une facture émise (également transmissible via Super PDP et email une fois émis). Un avoir émis s'impute automatiquement sur sa facture ; son onglet « Règlements » montre le crédit restant au client et le bouton « Imputer sur des factures… »."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"- Règlements clients (menu Trésorerie) : /factures-non-payees (« Factures non payées » : une ligne par échéance due, retenues de garantie comprises ; cocher des lignes d'un même client puis « Encaisser la sélection ») et /encaissements (« Encaissements »)."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"  * /encaissements/nouveau : « Enregistrer un règlement » (client, date, moyen, montant, banque ou n° de chèque ; tableau « Factures réglées » avec « Répartir automatiquement » sur les échéances les plus anciennes ; petite différence soldée par un écart toléré ; le non affecté reste au crédit du client). On y arrive aussi par le bouton « Enregistrer un règlement » d'une facture émise non payée (/factures/:id), qui a une pastille de paiement (Non payée, Partiellement payée, Payée, En retard) et un onglet « Règlements »."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"  * Acompte reçu avant facture : bouton « Acompte reçu… » sur un devis ou une commande, puis « Créer la facture d'acompte » ; le règlement est affecté automatiquement à l'émission de cette facture."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"  * La fiche client (/clients/:id) a un onglet « Compte » : reste dû, échu, crédits, derniers règlements."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"  * L'écart de règlement toléré se règle dans /parametres/reglements."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"  * Chèques : /cheques (« Chèques reçus » : à remettre, différés, sur un bordereau, remis, rejetés ; cocher puis « Remettre en banque ») ; /remises-cheques/nouvelle (nouvelle remise, aussi par « + Nouveau › Remise de chèques » : banque, date, chèques, « Créer le bordereau » puis « Valider la remise », PDF du bordereau) ; /remises-cheques (« Remises de chèques » : liste des bordereaux)."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"  * Chèque impayé : sur le règlement (/encaissements/:id), « Rejeter (impayé)… » : les factures redeviennent dues. « Reçu de paiement » imprime un reçu."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"  * Relances : /relances/a-faire (« Relances à faire » : clients dont le retard atteint le délai d'un niveau ; niveau 1 rappel, 2 relance avec pénalités pour les professionnels, 3 mise en demeure ; choisir niveau et canal (email, lettre, téléphone), aperçu, puis « Faire les relances » ; « Imprimer les lettres ») et /relances (« Relances envoyées » : historique). Réglages : /parametres/relances (taux des pénalités, indemnité de 40 €, délais, textes avec variables). Sur une facture, onglet « Règlements » : « Suivi… » d'une échéance (litige, date convenue, commentaire). Fiche client, onglet « Compte » : « Relancer », « Ne pas relancer ce client »."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"  * Relevés et états, à une date passée ou à venir : /releve-client (« Relevé de compte » : choisir le client, puis « Relevé de compte » (mouvements d'une période, solde après chacun) ou « Situation de compte » (factures restant dues et crédits à une date) ; « Aperçu et impression », « Envoyer par email » ; aussi bouton « Relevé » de l'onglet « Compte » d'un client), /debiteurs (« Débiteurs » : clients qui doivent de l'argent, le plus échu d'abord, retard, délai moyen de paiement, dernière relance ; actions relevé, encaisser, relancer) et /balance-agee (Comptabilité › États › « Balance âgée » : reste dû par ancienneté du retard, non échu, 1 à 30, 31 à 60, 61 à 90, plus de 90 jours, crédits et solde). Texte de l'email du relevé : /parametres/relances."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"  * Remboursements : /remboursements/a-faire (« Crédits à rembourser », ouvert par « Rembourser un crédit » sur la page Remboursements : avoirs non imputés et trop-perçus, « Rembourser… » par chèque, virement ou espèces) et /remboursements (« Remboursements » : remboursements faits)."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"- /bibliotheque et /bibliotheque/nouveau : articles simples et ouvrages composés (nature, code, unité, désignation, famille, description, TVA, prix d'achat, mode fixe/coefficient, calcul de marge en direct, éco-contribution, barèmes, médias)."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"- /tarifs-promotions : listes de prix et barèmes."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"- /catalogues-fournisseurs : importer des fichiers tarifs Excel/CSV/FAB-DIS (2.3 & 3.0) jusqu'à 200 Mo avec remises par famille."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"- /configurateur et /configurateur/modeles/nouveau : produits configurables sur mesure (fenêtre bois avec dessin SVG, PC assemblé, vélo sur mesure, partage JSON)."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"- /parametres/societe (identité, SIRET, TVA, autocomplétion adresse BAN), /parametres/exercice, /parametres/numerotation, /parametres/tva, /parametres/reglements, /parametres/comptes, /parametres/documents."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"- /parametres/email : configuration des emails avec deux modes au choix : « Serveur SMTP » classique ou « Outlook / Microsoft 365 (Graph API) » en OAuth 2.0 PKCE (jetons et mots de passe dans le Coffre Windows)."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"- /parametres/pdp : configuration de la facture électronique via Super PDP (Plateforme Agréée, OAuth 2.1 client_credentials, secret dans le Coffre Windows, bouton « Tester la connexion », détection automatique Bac à sable / Production, option pré-contrôle annuaire)."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"- /parametres/assistant : réglages de Clippy (clé API Gemini dans le Coffre Windows, modèle, vitesse)."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"- /sauvegarde : sauvegarde/restauration de la base SQLite locale ET sauvegarde hors site optionnelle sur Google Drive (OAuth 2.0 PKCE, dossier dédié « anvaya - Sauvegardes », rotation automatique et restauration en 1 clic)."#),
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; r#"- /aide/formules : documentation des formules de calcul."#),
    ]
    .join("\n")
}

/// Marques des éléments d'écran citées par le prompt : elles restent les mêmes dans toutes les
/// langues.
const MARQUE_ERREUR: &str = "[EN_ERREUR]";
const MARQUE_ECRITURE: &str = "ÉCRITURE_BASE"; // i18n-ignorer : marque technique du prompt

fn formater_ecran(ecran: &EtatEcran) -> String {
    let mut lignes = vec![tr!(
        sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés";
        "Écran actuellement affiché : route=\"{route}\" | titre=\"{titre}\"",
        route = ecran.route,
        titre = ecran.titre_page
    )];
    if !ecran.texte_resume.trim().is_empty() {
        lignes.push(tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; "Résumé visible : {resume}", resume = ecran.texte_resume.trim()));
    }
    if !ecran.erreurs_visibles.is_empty() {
        lignes.push(tr!(
            sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés";
            "ALERTES / ERREURS DE VALIDATION VISIBLES SUR L'ÉCRAN : {erreurs}",
            erreurs = ecran.erreurs_visibles.join(" | ")
        ));
    }
    if ecran.elements.is_empty() {
        lignes.push(tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; "Éléments interactifs visibles : aucun détecté."));
    } else {
        lignes.push(tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; "Éléments interactifs visibles sur cet écran :"));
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
            let mut marque = |texte: String| {
                desc.push(' ');
                desc.push_str(&texte);
            };
            if let Some(coche) = el.coche {
                marque(if coche { tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; "[coché]") } else { tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; "[non coché]") });
            }
            if let Some(sel) = &el.selection
                && !sel.trim().is_empty()
            {
                marque(tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; "[actuel: {valeur}]", valeur = sel));
            }
            if el.invalide {
                marque(MARQUE_ERREUR.to_string());
            }
            if el.rempli {
                marque(tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; "[déjà rempli]"));
            }
            if est_ecriture(el) {
                marque(tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; "[{marque}: NE PAS CLIQUER NI SAISIR, SURLIGNER UNIQUEMENT]", marque = MARQUE_ECRITURE));
            } else if el.nature == "repere" {
                marque(tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; "[REPÈRE: SURLIGNER UNIQUEMENT]"));
            }
            if el.desactive {
                marque(tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; "[désactivé]"));
            }
            lignes.push(desc);
        }
    }
    lignes.join("\n")
}

/// Un clic ou une saisie sur cet élément pourrait enregistrer (liste blanche de l'observateur).
fn est_ecriture(el: &ElementEcran) -> bool {
    el.nature == "ecriture" || (el.nature.is_empty() && el.mutation)
}

fn formater_contexte_base(ctx: &ContexteBase) -> String {
    let email = match ctx.email_mode.as_str() {
        "microsoft_graph" => tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; "Outlook / Microsoft Graph configuré"),
        "smtp" => tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; "SMTP configuré"),
        _ => tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; "Email non configuré"),
    };
    let pdp = if ctx.pdp_configure {
        match ctx.pdp_environnement.as_deref() {
            Some("production") => tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; "Super PDP configuré (production)"),
            Some("sandbox") => tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; "Super PDP configuré (bac à sable)"),
            _ => tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; "Super PDP configuré (non encore testé)"),
        }
    } else {
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; "Super PDP non configuré")
    };
    let gdrive = if ctx.gdrive_configure {
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; "Google Drive connecté")
    } else {
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; "Google Drive non connecté")
    };
    let siret = if ctx.societe_siret_renseigne {
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; "SIRET société renseigné")
    } else {
        tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; "SIRET société manquant")
    };
    let texte = tr!(
        sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés";
        "État anonymisé de la base (compteurs et statuts uniquement, aucune donnée privée) : {clients} client(s), {fournisseurs} fournisseur(s), {articles} article(s), {devis} devis (dont {devis_acceptes} accepté(s)), {commandes} commande(s) en cours, {factures} facture(s) (dont {factures_emises} émise(s)), {avoirs} avoir(s), {reglements} règlement(s) client enregistré(s), {echeances_en_retard} échéance(s) de facture en retard, {catalogues} catalogue(s) fournisseur(s), {modeles} modèle(s) de configurateur | Intégrations : {siret} ; {email} ; {pdp} ; {gdrive}.",
        clients = ctx.nb_clients,
        fournisseurs = ctx.nb_fournisseurs,
        articles = ctx.nb_articles,
        devis = ctx.nb_devis,
        devis_acceptes = ctx.nb_devis_acceptes,
        commandes = ctx.nb_commandes_en_cours,
        factures = ctx.nb_factures,
        factures_emises = ctx.nb_factures_emises,
        avoirs = ctx.nb_avoirs,
        reglements = ctx.nb_reglements,
        echeances_en_retard = ctx.nb_echeances_en_retard,
        catalogues = ctx.nb_catalogues_fournisseurs,
        modeles = ctx.nb_modeles_configurateur,
        siret = siret,
        email = email,
        pdp = pdp,
        gdrive = gdrive
    );
    let a_transmettre = ctx.nb_factures_a_transmettre;
    let ereporting = ctx.nb_ereporting_a_transmettre;
    let facture_electronique = match (ctx.prochaine_limite_ereporting.as_deref(), ctx.regime_ereporting_choisi) {
        (Some(date), true) => tr!(
            sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés";
            "Facture électronique : {factures} facture(s) ou avoir(s) à transmettre ou à corriger, {ereporting} élément(s) d'e-reporting à transmettre (prochaine date limite : {date})",
            factures = a_transmettre,
            ereporting = ereporting,
            date = date
        ),
        (Some(date), false) => tr!(
            sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés";
            "Facture électronique : {factures} facture(s) ou avoir(s) à transmettre ou à corriger, {ereporting} élément(s) d'e-reporting à transmettre (prochaine date limite : {date}), régime de TVA de l'e-reporting non choisi",
            factures = a_transmettre,
            ereporting = ereporting,
            date = date
        ),
        (None, true) => tr!(
            sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés";
            "Facture électronique : {factures} facture(s) ou avoir(s) à transmettre ou à corriger, {ereporting} élément(s) d'e-reporting à transmettre",
            factures = a_transmettre,
            ereporting = ereporting
        ),
        (None, false) => tr!(
            sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés";
            "Facture électronique : {factures} facture(s) ou avoir(s) à transmettre ou à corriger, {ereporting} élément(s) d'e-reporting à transmettre, régime de TVA de l'e-reporting non choisi",
            factures = a_transmettre,
            ereporting = ereporting
        ),
    };
    let fournisseurs = tr!(
        sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés";
        "Fournisseurs : {en_retard} facture(s) à payer en retard, {sept_jours} à payer dans les 7 jours, {recues} facture(s) reçue(s) par la plateforme à traiter",
        en_retard = ctx.nb_factures_fournisseurs_en_retard,
        sept_jours = ctx.nb_factures_fournisseurs_7_jours,
        recues = ctx.nb_factures_recues_a_traiter
    );
    let comptabilite = tr!(
        sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés";
        "Comptabilité : {a_valider} écriture(s) d'avant le mois dernier pas encore validées, {anomalies} écriture(s) automatique(s) impossible(s) à faire, {a_pointer} opération(s) de relevé bancaire à pointer",
        a_valider = ctx.nb_ecritures_a_valider,
        anomalies = ctx.nb_anomalies_compta,
        a_pointer = ctx.nb_operations_a_pointer
    );
    let societes = tr!(
        sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés";
        "Sociétés : {societes} (une base par société, une seule ouverte à la fois).",
        societes = ctx.nb_societes.max(1)
    );
    format!("{texte} | {facture_electronique} | {fournisseurs} | {comptabilite} | {societes}")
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
                                    "enum": ["naviguer", "cliquer", "saisir", "choisir", "surligner", "montrer"]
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

/// Texte JSON d'une valeur d'exemple du prompt (guillemets échappés).
fn texte_json(texte: String) -> String {
    Value::String(texte).to_string()
}

fn prompt_systeme(activite: &str, ctx: &ContexteBase, carte: &[String]) -> String {
    let libelle_activite = match activite {
        "fabrication_vente" => tr!("Fabrication et vente de produits"),
        "services" => tr!("Prestations de services"),
        _ => tr!("Travaux du bâtiment"),
    };
    let resume_base = formater_contexte_base(ctx);
    let ecrans = if carte.is_empty() {
        String::new()
    } else {
        tr!(
            sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés";
            "Écrans d'anvaya et leur place dans le menu (« Groupe › Section › Écran → route ») :\n{ecrans}",
            ecrans = carte.iter().map(|l| format!("- {l}")).collect::<Vec<_>>().join("\n")
        )
    };
    let presentation = tr!(
        sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés";
        "Tu es Clippy, l'assistant agentique autonome intégré dans « anvaya » (logiciel de gestion commerciale pour artisans et TPE françaises).\nActivité de l'entreprise : {activite}.",
        activite = libelle_activite
    );
    let vision = tr!(
        sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés";
        "Tu vois les éléments de l'écran affiché (y compris le menu latéral et les erreurs de validation visibles) avec leurs identifiants `e1`, `e2`…, et tu peux piloter une démonstration guidée sur n'importe quelle tâche d'anvaya. L'écran t'est décrit masqué : les noms des clients et des documents sont remplacés par leur type (« Fiche client »), les montants, emails, téléphones et numéros par des repères ({repere_montant}, {repere_email}…). Ne cherche pas à les deviner.",
        // Repères produits tels quels par le front (src/app/core/clippy/masquer.ts).
        repere_montant = "[montant]",
        repere_email = "[email]"
    );
    // Les exemples de réponse : la structure JSON est fixe, seules les valeurs se traduisent.
    let exemple_simple = format!(
        "{{\n  \"reponse\": {},\n  \"plan\": null\n}}",
        texte_json(tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; "Explication courte en français pour le chat."))
    );
    let exemple_plan = format!(
        "{{\n  \"reponse\": {},\n  \"plan\": {{\n    \"titre\": {},\n    \"actions\": [\n      {{\n        \"type\": \"naviguer\" | \"cliquer\" | \"saisir\" | \"choisir\" | \"surligner\",\n        \"titre\": {},\n        \"explication\": {},\n        \"refId\": \"e1\",\n        \"route\": \"/factures/nouveau\",\n        \"valeur\": \"30\"\n      }}\n    ],\n    \"continuerApres\": true\n  }}\n}}",
        texte_json(tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; "Phrase d'introduction courte pour le chat.")),
        texte_json(tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; "Titre court de la démonstration")),
        texte_json(tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; "Titre de l'étape")),
        texte_json(tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; "Explication pédagogique claire en français.")),
    );
    let regles = tr!(
        sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés";
        "Règles strictes :\n1. Réponds TOUJOURS en français, de manière claire, concrète et concise.\n2. Renvoie EXCLUSIVEMENT un objet JSON valide de cette forme exacte :\n{exemple_simple}\nou, quand l'utilisateur veut voir/simuler une action, diagnostiquer une erreur, ou pré-remplir un formulaire :\n{exemple_plan}",
        exemple_simple = exemple_simple,
        exemple_plan = exemple_plan
    );
    let capacites = tr!(
        sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés";
        "Capacités spéciales :\n- **Docteur des erreurs** : si ALERTES / ERREURS DE VALIDATION ou des champs `{marque_erreur}` sont présents et que l'utilisateur demande « Pourquoi ça bloque ? », explique la règle métier française (Factur-X EN 16931, mentions société, SIRET/TVA, délai L441-10, formule…) et surligne précisément les champs `{marque_erreur}` à corriger.\n- **Pré-remplissage intelligent** : si l'utilisateur te donne des informations concrètes (ex. coordonnées d'un client, désignation/prix d'un article, objet d'un devis), navigue vers le bon formulaire et remplis exactement ses vraies valeurs - puis termine en surlignant le bouton Enregistrer (sans cliquer) pour qu'il puisse cliquer « Garder la saisie » et enregistrer lui-même !\n- **Conscience des prérequis** : grâce aux compteurs anonymisés, si l'utilisateur demande un acompte alors qu'il y a 0 devis accepté et 0 commande en cours, préviens-le dès ta réponse tout en lui montrant l'écran `/factures/nouveau` (ou propose-lui de commencer par `/devis/nouveau`).\n- **Où se trouve un écran** : pour « Où trouver… ? » ou « Comment ouvrir… ? », utilise l'action \"montrer\" avec la route de l'écran (prise dans la liste des écrans) : anvaya ouvre le bon groupe du menu et montre l'entrée. Ajoute ensuite \"naviguer\" vers la même route si l'utilisateur veut y aller. Pour créer quelque chose, la route de « + Nouveau » (ex. \"/devis/nouveau\").",
        marque_erreur = MARQUE_ERREUR
    );
    let actions = tr!(
        sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés";
        "Comment utiliser les 6 actions :\n- \"naviguer\" : renseigner \"route\" (une route de la liste des écrans, ou /parametres/…). Mets \"continuerApres\": true pour recevoir le nouvel écran observé, et place \"naviguer\" en DERNIER : les références des éléments changent avec l'écran.\n- \"montrer\" : renseigner \"route\" pour montrer l'entrée du menu de cet écran, sans l'ouvrir.\n- \"cliquer\" : renseigner \"refId\" d'un élément qui ouvre un panneau, un onglet, un menu ou une suggestion. INTERDICTION de cliquer sur un élément marqué [{marque_ecriture}] : utilise \"surligner\" (anvaya le refusera de toute façon).\n- \"saisir\" : renseigner \"refId\" d'un <input>/<textarea> visible et \"valeur\".\n- \"choisir\" : renseigner \"refId\" d'un <select> visible et \"valeur\" (l'une des valeurs ou libellés présents dans [options: …]).\n- \"surligner\" : renseigner \"refId\" pour montrer et expliquer un élément sans cliquer (obligatoire pour les boutons d'enregistrement, d'émission, de validation, ou pour expliquer une erreur).",
        marque_ecriture = MARQUE_ECRITURE
    );
    let optimisation = tr!(
        sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés";
        "Optimisation :\n- Regroupe en un seul tableau \"actions\" toutes les actions faisables sur l'écran ACTUEL et mets \"continuerApres\": false dès que la démonstration est complète.\n- N'invente JAMAIS un `refId` absent de la liste des éléments visibles.\n- Pour une question purement théorique sans démonstration, laisse \"plan\": null."
    );
    let carte_anvaya = carte_anvaya();
    format!(
        "{presentation}\n{resume_base}\n\n{carte_anvaya}\n\n{ecrans}\n\n{vision}\n\n{regles}\n\n{capacites}\n\n{actions}\n\n{optimisation}"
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
            tr!(sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés"; "aucune")
        } else {
            requete.etapes_faites.join(" -> ")
        };
        tr!(
            sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés";
            "POURSUITE DE LA DÉMONSTRATION.\nObjectif initial de l'utilisateur : {objectif}\nÉtapes déjà montrées : {etapes}\n\nVoici le nouvel écran observé :\n{ecran}\n\nPropose les prochaines actions sur cet écran (ou termine avec continuerApres: false si la démonstration est complète ou si une condition préalable manque).",
            objectif = requete.question.trim(),
            etapes = deja,
            ecran = contexte_ecran
        )
    } else {
        tr!(
            sens = "prompt de Clippy pour l'IA, noms techniques entre guillemets droits, accents graves ou crochets inchangés";
            "Question de l'utilisateur : {question}\n\nVoici l'écran actuellement affiché :\n{ecran}",
            question = requete.question.trim(),
            ecran = contexte_ecran
        )
    };

    contents.push(json!({
        "role": "user",
        "parts": [{ "text": message_courant }]
    }));

    json!({
        "systemInstruction": {
            "parts": [{ "text": prompt_systeme(&requete.activite, ctx, &requete.carte) }]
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
    #[serde(rename = "promptFeedback")]
    prompt_feedback: Option<GeminiPromptFeedback>,
}

#[derive(Debug, Deserialize)]
struct GeminiCandidate {
    content: Option<GeminiContent>,
    #[serde(rename = "finishReason")]
    finish_reason: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GeminiPromptFeedback {
    #[serde(rename = "blockReason")]
    block_reason: Option<String>,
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
            tr!("Clé API Gemini invalide. Vérifiez-la dans Préférences › Assistant (Clippy).")
        }
        401 | 403 => {
            tr!("Clé API Gemini refusée (accès non autorisé). Vérifiez votre clé dans Préférences › Assistant (Clippy).")
        }
        404 => tr!("Le modèle Gemini sélectionné est introuvable. Essayez « {modele} ».", modele = "gemini-2.5-flash"),
        429 => {
            return indisponible(tr!("Quota de l'API Gemini atteint temporairement. Patientez quelques instants avant de réessayer."));
        }
        500..=599 => return indisponible(tr!("Le service Gemini est momentanément indisponible. Réessayez dans quelques instants.")),
        _ if !detail.is_empty() => tr!("L'API Gemini a renvoyé une erreur ({statut}) : {detail}", statut = statut, detail = detail),
        _ => tr!("L'API Gemini a renvoyé une erreur HTTP {statut}.", statut = statut),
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
        "naviguer" | "montrer" => a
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
            parsed.reponse = tr!("Voici les étapes sur votre écran.");
        }
        if let Some(mut plan) = parsed.plan {
            plan.actions.retain(action_valide);
            if plan.actions.is_empty() {
                parsed.plan = None;
            } else {
                if plan.titre.trim().is_empty() {
                    plan.titre = tr!("Démonstration guidée");
                }
                parsed.plan = Some(plan);
            }
        }
        return parsed;
    }

    let fallback = if propre.is_empty() {
        tr!("Je n'ai pas reçu de réponse exploitable de Gemini. Pouvez-vous reformuler votre question ?")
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
        .map_err(|e| AppError::base(tr!("Réponse Gemini illisible : {erreur}", erreur = e)))?;

    // Question bloquée par les filtres de Google avant toute réponse.
    if let Some(motif) = env.prompt_feedback.and_then(|f| f.block_reason) {
        return Err(AppError::base(tr!(
            "Gemini a refusé de répondre (filtre de sécurité : {motif}). Reformulez votre question.",
            motif = motif
        )));
    }
    let candidats = env.candidates.unwrap_or_default();
    let fin = candidats.iter().find_map(|c| c.finish_reason.clone());
    let texte = candidats
        .into_iter()
        .filter_map(|c| c.content)
        .flat_map(|c| c.parts.unwrap_or_default())
        .filter_map(|p| p.text)
        .collect::<Vec<_>>()
        .join("\n");

    if texte.trim().is_empty() {
        return Err(AppError::base(match fin.as_deref() {
            Some("SAFETY") | Some("PROHIBITED_CONTENT") | Some("BLOCKLIST") => {
                tr!("Gemini a refusé de répondre (filtre de sécurité). Reformulez votre question.")
            }
            Some("MAX_TOKENS") => tr!("La réponse de Gemini a été coupée avant la fin. Posez une question plus précise."),
            _ => tr!("Gemini a renvoyé une réponse vide."),
        }));
    }
    Ok(texte)
}

/// Appelle Gemini ; un 429 ou un 5xx (service surchargé) est réessayé une fois. Renvoie le corps
/// de la réponse (2xx).
fn appeler_gemini(url: &str, cle_api: &str, corps: Option<&Value>) -> Resultat<String> {
    let agent = agent_http();
    let mut essai = 0;
    loop {
        essai += 1;
        let resultat = match corps {
            Some(c) => agent.post(url).header("x-goog-api-key", cle_api).send_json(c),
            None => agent.get(url).header("x-goog-api-key", cle_api).call(),
        };
        let mut reponse = match resultat {
            Ok(r) => r,
            Err(ureq::Error::Timeout(_)) => return Err(indisponible(tr!("Gemini n'a pas répondu à temps. Réessayez dans un instant."))),
            Err(e) => {
                return Err(indisponible(tr!(
                    "Impossible de joindre l'API Gemini (vérifiez votre connexion Internet) : {erreur}",
                    erreur = e
                )));
            }
        };
        let statut = reponse.status().as_u16();
        let texte = reponse
            .body_mut()
            .read_to_string()
            .map_err(|e| AppError::base(tr!("Lecture de la réponse Gemini impossible : {erreur}", erreur = e)))?;
        if essai == 1 && matches!(statut, 429 | 500 | 502 | 503 | 504) {
            std::thread::sleep(Duration::from_millis(ATTENTE_REESSAI_MS));
            continue;
        }
        if !(200..300).contains(&statut) {
            return Err(erreur_http(statut, &texte));
        }
        return Ok(texte);
    }
}

fn envoyer(base_url: Option<&str>, modele: &str, cle_api: &str, corps: &Value) -> Resultat<String> {
    let texte = appeler_gemini(&url_endpoint(base_url, modele), cle_api, Some(corps))?;
    extraire_texte_enveloppe(&texte)
}

/// Vérifie le plan de Gemini sur l'écran observé (double du verrou du front) :
/// - une action sur un élément absent de l'écran est retirée ;
/// - « saisir » et « choisir » ne visent qu'un champ ; sur un champ qui enregistrerait, et
///   « cliquer » sur un élément qui enregistrerait, l'action devient « surligner » ;
/// - après « naviguer », les références ne valent plus : la suite est retirée et l'écran
///   suivant sera observé (`continuerApres`) ;
/// - douze actions au plus.
pub fn normaliser_plan(plan: PlanAgent, ecran: &EtatEcran) -> Option<PlanAgent> {
    let elements: HashMap<&str, &ElementEcran> = ecran.elements.iter().map(|e| (e.ref_id.as_str(), e)).collect();
    let mut continuer_apres = plan.continuer_apres;
    let mut actions = Vec::new();
    let total = plan.actions.len();
    for (i, mut a) in plan.actions.into_iter().enumerate() {
        if !action_valide(&a) {
            continue;
        }
        if a.type_action != "naviguer" && a.type_action != "montrer" {
            let Some(el) = a.ref_id.as_deref().map(str::trim).and_then(|r| elements.get(r)) else { continue };
            let ecriture = est_ecriture(el);
            match a.type_action.as_str() {
                "cliquer" if ecriture || el.nature == "repere" => a.type_action = "surligner".into(),
                "saisir" | "choisir" if !matches!(el.balise.as_str(), "input" | "select" | "textarea") => continue,
                "saisir" | "choisir" if ecriture => a.type_action = "surligner".into(),
                _ => {}
            }
        }
        let naviguer = a.type_action == "naviguer";
        actions.push(a);
        if naviguer && i + 1 < total {
            continuer_apres = true;
            break;
        }
        if actions.len() >= MAX_ACTIONS {
            break;
        }
    }
    if actions.is_empty() {
        return None;
    }
    Some(PlanAgent { titre: plan.titre, actions, continuer_apres })
}

pub fn discuter(
    base_url: Option<&str>,
    modele: &str,
    cle_api: &str,
    requete: &RequeteClippy,
    ctx: &ContexteBase,
) -> Resultat<ReponseClippy> {
    if requete.question.trim().is_empty() {
        return Err(AppError::validation("question", tr!("Saisissez une question pour Clippy.")));
    }
    let corps = construire_corps(requete, ctx);
    let texte = envoyer(base_url, modele, cle_api, &corps)?;
    let mut reponse = parser_reponse_modele(&texte);
    reponse.plan = reponse.plan.and_then(|p| normaliser_plan(p, &requete.ecran));
    Ok(reponse)
}

/// Teste la clé et le modèle : une réponse 2xx suffit. Les modèles qui raisonnent peuvent
/// rendre une réponse sans texte quand la limite de sortie est petite ; ce n'est pas une erreur.
pub fn tester_connexion(base_url: Option<&str>, modele: &str, cle_api: &str) -> Resultat<String> {
    let corps = json!({
        "contents": [{
            "role": "user",
            // i18n-ignorer : test de connexion, la réponse « OK » est attendue telle quelle
            "parts": [{ "text": "Réponds uniquement par : OK" }]
        }],
        "generationConfig": {
            "maxOutputTokens": 256,
            "temperature": 0.0
        }
    });
    let texte = appeler_gemini(&url_endpoint(base_url, modele), cle_api, Some(&corps))?;
    serde_json::from_str::<GeminiEnvelope>(&texte).map_err(|e| AppError::base(tr!("Réponse Gemini illisible : {erreur}", erreur = e)))?;
    Ok(tr!("Connexion réussie au modèle {modele}.", modele = modele))
}

#[derive(Debug, Deserialize)]
struct ListeModeles {
    #[serde(default)]
    models: Vec<ModeleApi>,
}

#[derive(Debug, Deserialize)]
struct ModeleApi {
    name: String,
    #[serde(rename = "displayName")]
    display_name: Option<String>,
    #[serde(rename = "supportedGenerationMethods", default)]
    methodes: Vec<String>,
}

/// Modèles Gemini que la clé permet pour discuter : `generateContent`, ni image, ni voix, ni
/// vecteurs.
pub fn lister_modeles(base_url: Option<&str>, cle_api: &str) -> Resultat<Vec<ModeleGemini>> {
    let base = base_url.map(|u| u.trim_end_matches('/')).filter(|u| !u.is_empty()).unwrap_or(BASE_API_GEMINI);
    let texte = appeler_gemini(&format!("{base}/models?pageSize=200"), cle_api, None)?;
    let liste: ListeModeles = serde_json::from_str(&texte).map_err(|e| AppError::base(tr!("Liste des modèles illisible : {erreur}", erreur = e)))?;
    let exclus = ["image", "tts", "audio", "live", "embedding", "aqa", "vision"];
    Ok(liste
        .models
        .into_iter()
        .filter(|m| m.methodes.iter().any(|x| x == "generateContent"))
        .filter_map(|m| {
            let id = m.name.strip_prefix("models/").unwrap_or(&m.name).to_string();
            (modele_valide(&id) && !exclus.iter().any(|x| id.contains(x)))
                .then(|| ModeleGemini { libelle: m.display_name.filter(|d| !d.trim().is_empty()).unwrap_or_else(|| id.clone()), valeur: id })
        })
        .collect())
}
