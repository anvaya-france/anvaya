import { ActionAgent, EtatEcran, ReponseClippy } from "./clippy.model";

interface GuideLocal {
  id: string;
  motsCles: string[];
  titre: string;
  route: string;
  reponse: string;
  explicationNavigation: string;
}

const GUIDES_LOCAUX: readonly GuideLocal[] = [
  {
    id: "pdp",
    motsCles: ["pdp", "superpdp", "super pdp", "facture electronique", "plateforme agreee", "peppol", "annuaire", "schematron", "fr:200", "fr:205", "bac a sable"],
    titre: "Configurer & envoyer via Super PDP",
    route: "/parametres/pdp",
    reponse:
      "Pour envoyer vos factures et avoirs **Factur-X EN 16931** via **Super PDP** :\n" +
      "- Configurez votre `Client ID` et `Client Secret` dans **Préférences › Facture électronique** (secret isolé dans le Coffre Windows).\n" +
      "- Cliquez sur **Tester la connexion** pour détecter automatiquement **Bac à sable** ou **Production**.\n" +
      "- Sur n'importe quelle facture ou avoir émis, cliquez sur **Envoyer via PDP** : vous pouvez vérifier l'annuaire français (`0225:SIREN`), pré-valider le Factur-X puis transmettre et suivre les statuts `fr:200` à `fr:213`.",
    explicationNavigation: "C'est dans Préférences › Facture électronique que vous renseignez vos identifiants Super PDP et testez la connexion.",
  },
  {
    id: "outlook_email",
    motsCles: ["outlook", "microsoft", "graph", "office 365", "microsoft 365", "smtp", "email", "mail", "courriel", "envoyer par mail"],
    titre: "Configurer l'envoi d'emails (SMTP / Outlook)",
    route: "/parametres/email",
    reponse:
      "anvaya propose deux modes d'envoi dans **Préférences › Email** :\n" +
      "- **Outlook / Microsoft 365 (Graph API)** : authentification OAuth 2.0 PKCE directe (sans mot de passe SMTP classique, compatible avec les comptes professionnels Microsoft).\n" +
      "- **Serveur SMTP** : préréglages Gmail, OVH, Infomaniak, Orange, Free ou serveur personnalisé.\n" +
      "Vos mots de passe et jetons OAuth sont stockés uniquement dans le **Coffre Windows**, jamais dans `anvaya.db`.",
    explicationNavigation: "Dans Préférences › Email, choisissez l'onglet « Serveur SMTP » ou « Outlook / Microsoft 365 (Graph API) ».",
  },
  {
    id: "gdrive_sauvegarde",
    motsCles: ["google drive", "gdrive", "drive", "sauvegarde", "backup", "restaurer", "restauration", "copie de securite", "cle usb"],
    titre: "Sauvegardes locales & Google Drive",
    route: "/sauvegarde",
    reponse:
      "Dans **Fichier › Sauvegarde**, vous maîtrisez 100 % de vos données (`anvaya.db`) :\n" +
      "- **Sauvegardes locales** automatiques (au démarrage, à la fermeture, avant chaque migration ou import) et manuelles vers clé USB / NAS.\n" +
      "- **Sauvegarde hors site Google Drive** (optionnelle, OAuth 2.0 PKCE) : copie directe dans votre propre dossier `anvaya - Sauvegardes` sans serveur intermédiaire.\n" +
      "- Aucun secret (SMTP, Outlook, Super PDP, Gemini) n'est inclus dans le fichier sauvegardé.",
    explicationNavigation: "Voici l'écran Sauvegarde : sauvegardes locales en haut, sauvegarde hors site Google Drive juste en dessous.",
  },
  {
    id: "acompte",
    motsCles: ["acompte", "facture d'acompte", "facture acompte", "30%", "386"],
    titre: "Créer une facture d'acompte",
    route: "/factures/nouveau",
    reponse:
      "Pour créer une **facture d'acompte** (code Factur-X `386`) :\n" +
      "- Ouvrez **Ventes › Nouvelle facture** (ou la fiche d'un devis accepté / d'une commande en cours).\n" +
      "- Cliquez sur **Acompte…**, choisissez un **pourcentage** ou un **montant TTC**, puis validez la création du brouillon.\n" +
      "- À la facture finale (solde), les acomptes émis seront déduits automatiquement en lignes négatives.",
    explicationNavigation: "Depuis Nouvelle facture, repérez votre devis accepté ou commande et cliquez sur « Acompte… ».",
  },
  {
    id: "situation",
    motsCles: ["situation", "avancement", "solde", "retenue de garantie", "travaux"],
    titre: "Facturer une situation de travaux",
    route: "/factures/nouveau",
    reponse:
      "Pour émettre une **situation de travaux** (facturation à l'avancement) :\n" +
      "- Ouvrez **Nouvelle facture** (ou la fiche du devis accepté / commande) puis cliquez sur **Situation…**.\n" +
      "- Saisissez l'avancement cumulé (%) global ou ligne par ligne : anvaya déduit automatiquement ce qui a déjà été facturé.",
    explicationNavigation: "Sur cet écran, cliquez sur « Situation… » en face du devis ou de la commande concernée.",
  },
  {
    id: "avoir",
    motsCles: ["avoir", "annuler une facture", "credit", "381", "rembourser"],
    titre: "Créer un avoir sur une facture émise",
    route: "/avoirs/nouveau",
    reponse:
      "Une facture émise étant légalement inaltérable, toute correction passe par un **avoir** (code `381`) :\n" +
      "- Ouvrez la facture émise puis cliquez sur **Créer un avoir** (ou passez par **Avoirs › Nouvel avoir**).\n" +
      "- Choisissez **Annulation totale** ou **Avoir partiel**, puis émettez-le.",
    explicationNavigation: "Depuis Nouvel avoir, sélectionnez la facture émise à créditer.",
  },
  {
    id: "adresse_ban",
    motsCles: ["adresse", "autocompletion", "ban", "code postal", "ville", "chantier", "multi-adresse"],
    titre: "Autocomplétion des adresses de France (BAN)",
    route: "/clients/nouveau",
    reponse:
      "Sur tous les formulaires d'adresses (clients, fournisseurs, société, adresses secondaires) :\n" +
      "- Commencez à taper la rue ou le numéro dans **Adresse** : anvaya interroge la **Base Adresse Nationale (IGN / BAN)** et propose les adresses exactes.\n" +
      "- Un clic remplit automatiquement la rue, le **code postal** et la **ville**.",
    explicationNavigation: "Commencez à saisir une adresse française dans le champ Adresse pour voir les suggestions BAN apparaître.",
  },
  {
    id: "client",
    motsCles: ["client", "creer un client", "nouveau client", "siret", "tva client", "particulier", "professionnel", "entreprise"],
    titre: "Créer un nouveau client",
    route: "/clients/nouveau",
    reponse:
      "Pour créer un client dans **Tiers › Clients › Nouveau** :\n" +
      "- Choisissez le type (**Particulier**, **Entreprise**, **Collectivité**, **Association**, **Copropriété**).\n" +
      "- Renseignez le **SIRET** (indispensable pour le routage Factur-X / Super PDP `0225:SIREN` en B2B), l'adresse avec autocomplétion BAN et les conditions de paiement.",
    explicationNavigation: "Voici le formulaire Nouveau client : commencez par choisir le type de client puis sa raison sociale ou son nom.",
  },
  {
    id: "fournisseur",
    motsCles: ["fournisseur", "creer un fournisseur", "nouveau fournisseur"],
    titre: "Créer un fournisseur",
    route: "/fournisseurs/nouveau",
    reponse:
      "Ouvrez **Tiers › Fournisseurs › Nouveau** pour enregistrer un fournisseur (raison sociale, SIRET, adresse BAN, compte 401 et contacts).",
    explicationNavigation: "Voici le formulaire de création d'un fournisseur.",
  },
  {
    id: "devis",
    motsCles: ["devis", "creer un devis", "nouveau devis", "finaliser", "accepter"],
    titre: "Créer un nouveau devis",
    route: "/devis/nouveau",
    reponse:
      "Pour établir un devis :\n" +
      "- Sélectionnez le **client**, saisissez l'objet et ajoutez vos lignes (articles, ouvrages, produits configurés, titres, sous-totaux).\n" +
      "- Une fois prêt, cliquez sur **Finaliser** pour figer les mentions légales, puis **Accepter** dès le retour signé du client.",
    explicationNavigation: "Voici l'éditeur de devis : sélectionnez d'abord un client puis ajoutez vos lignes dans la grille.",
  },
  {
    id: "article",
    motsCles: ["article", "ouvrage", "bibliotheque", "marge", "coefficient", "eco-contribution", "produit"],
    titre: "Créer un article ou un ouvrage",
    route: "/bibliotheque/nouveau",
    reponse:
      "Dans **Bibliothèque › Nouvel article** :\n" +
      "- Choisissez la nature (**Article simple**, **Main d'œuvre** ou **Ouvrage composé** jusqu'à 8 niveaux).\n" +
      "- Indiquez le prix d'achat HT et le prix de vente ou coefficient : la **marge** se recalcule en temps réel.",
    explicationNavigation: "Voici le formulaire Nouvel article avec calcul de marge en direct.",
  },
  {
    id: "fabdis",
    motsCles: ["fab-dis", "fabdis", "catalogue", "tarif fournisseur", "importer", "excel", "csv"],
    titre: "Importer un catalogue fournisseur (FAB-DIS / Excel)",
    route: "/catalogues-fournisseurs",
    reponse:
      "Dans **Bibliothèque › Catalogues fournisseurs** :\n" +
      "- Créez ou ouvrez un catalogue puis cliquez sur **Importer un fichier** (`.xlsx`, `.xls` ou `.csv` jusqu'à 200 Mo, formats FAB-DIS 2.3 & 3.0 reconnus).\n" +
      "- anvaya crée une sauvegarde automatique et affiche les articles/ouvrages impactés avant validation.",
    explicationNavigation: "Voici la liste des catalogues fournisseurs où vous pouvez lancer un import FAB-DIS / Excel.",
  },
  {
    id: "configurateur",
    motsCles: ["configurateur", "configurable", "sur mesure", "fenetre", "menuiserie", "velo", "ordinateur", "compatibilite", "json"],
    titre: "Utiliser le configurateur sur mesure",
    route: "/configurateur",
    reponse:
      "Dans **Configurateur** :\n" +
      "- Testez les modèles prêts à l'emploi (**Ordinateur**, **Fenêtre bois BTP**, **Vélo**) ou créez vos propres modèles avec questions, règles de compatibilité, formules et grilles dimensionnelles.\n" +
      "- Les modèles s'exportent et se partagent librement en **JSON**.",
    explicationNavigation: "Voici la liste des produits configurables sur mesure.",
  },
  {
    id: "societe_mentions",
    motsCles: ["societe", "mention", "logo", "tva", "numerotation", "exercice", "franchise", "293 b", "rcs", "iban"],
    titre: "Régler l'identité de votre société",
    route: "/parametres/societe",
    reponse:
      "Dans **Fichier › Préférences › Société**, renseignez votre raison sociale, **SIRET**, régime de TVA, adresse (BAN), immatriculation RCS/RM et logo : ces informations alimentent automatiquement les mentions légales et le fichier **Factur-X**.",
    explicationNavigation: "C'est dans Préférences › Société que vous configurez l'identité et les mentions légales de votre entreprise.",
  },
  {
    id: "modeles_email",
    motsCles: ["modele d'email", "modele email", "variable", "signature"],
    titre: "Personnaliser les modèles d'email",
    route: "/structure/modeles-email",
    reponse:
      "Dans **Structure › Modèles d'email**, personnalisez l'objet et le texte par type de document (devis, commande, facture, avoir) à l'aide de variables automatiques (`{numero}`, `{client}`, `{ttc}`, `{echeance}`…).",
    explicationNavigation: "Voici l'écran de gestion des modèles d'email.",
  },
  {
    id: "formules",
    motsCles: ["formule", "calcul", "expression", "arrondi"],
    titre: "Documentation des formules de calcul",
    route: "/aide/formules",
    reponse:
      "Ouvrez **Aide › Formules de calcul** pour consulter toutes les fonctions, opérateurs et variables disponibles dans les ouvrages, règles de prix et le configurateur.",
    explicationNavigation: "Voici l'aide intégrée sur les formules de calcul d'anvaya.",
  },
];

const MOTS_DIAGNOSTIC = ["bloque", "erreur", "alerte", "pourquoi", "probleme", "marche pas", "valide pas", "invalide", "manque"];

export function normaliserTexte(s: string): string {
  return s
    .toLowerCase()
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/[^a-z0-9:\/ -]/g, " ")
    .replace(/\s+/g, " ")
    .trim();
}

/**
 * Répond localement sans appel réseau ni clé API Gemini :
 * - diagnostique les erreurs actuellement visibles sur l'écran et surligne les champs invalides ;
 * - sinon identifie le meilleur guide métier et renvoie un plan de navigation sûr exécutable.
 */
export function repondreHorsLigne(question: string, ecran: EtatEcran): ReponseClippy {
  const q = normaliserTexte(question);

  // 1. Diagnostic local des erreurs visibles sur l'écran
  const demandeDiag = MOTS_DIAGNOSTIC.some((m) => q.includes(m));
  if (demandeDiag && ecran.erreursVisibles.length > 0) {
    const champsInvalides = ecran.elements.filter((e) => e.invalide).slice(0, 4);
    const actions: ActionAgent[] = champsInvalides.map((c) => ({
      type: "surligner",
      titre: `Corriger : ${c.libelle}`,
      explication: `Ce champ est signalé en erreur sur cet écran. Vérifiez sa saisie avant d'enregistrer.`,
      refId: c.refId,
    }));
    const liste = ecran.erreursVisibles.map((err) => `- ${err}`).join("\n");
    return {
      reponse:
        `Voici les alertes détectées directement sur cet écran (**mode hors-ligne**) :\n${liste}\n\n` +
        (actions.length
          ? "Je surligne les champs concernés pour vous aider à les corriger."
          : "Corrigez les points ci-dessus puis relancez votre action."),
      plan: actions.length
        ? { titre: "Champs à corriger", actions, continuerApres: false }
        : null,
    };
  }

  // 2. Recherche du meilleur guide métier par score de mots-clés
  let meilleur: GuideLocal | null = null;
  let meilleurScore = 0;

  for (const guide of GUIDES_LOCAUX) {
    let score = 0;
    for (const kw of guide.motsCles) {
      const k = normaliserTexte(kw);
      if (k && q.includes(k)) {
        // Les expressions composées pèsent davantage qu'un mot isolé.
        score += k.includes(" ") ? 4 : k.length >= 6 ? 2 : 1;
      }
    }
    if (score > meilleurScore) {
      meilleurScore = score;
      meilleur = guide;
    }
  }

  if (meilleur) {
    const dejaSurRoute = (ecran.route || "").split("?")[0] === meilleur.route;
    const actions: ActionAgent[] = dejaSurRoute
      ? []
      : [
          {
            type: "naviguer",
            titre: meilleur.titre,
            explication: meilleur.explicationNavigation,
            route: meilleur.route,
          },
        ];

    return {
      reponse: meilleur.reponse,
      plan: actions.length
        ? { titre: meilleur.titre, actions, continuerApres: false }
        : null,
    };
  }

  return {
    reponse:
      "Je fonctionne actuellement en **mode hors-ligne** (sans clé API Gemini).\n" +
      "Je peux déjà vous guider directement vers les écrans clés :\n" +
      "- **Super PDP / Factur-X**, **facture d'acompte**, **situation de travaux**, **avoir**\n" +
      "- **Outlook (Graph API) / SMTP**, **sauvegarde Google Drive**, **autocomplétion d'adresse BAN**\n" +
      "- **Client**, **devis**, **article / ouvrage**, **import FAB-DIS**, **configurateur**\n\n" +
      "Pour des démonstrations interactives pas à pas et le pré-remplissage intelligent, ajoutez une clé API Gemini dans **Préférences › Assistant (Clippy)**.",
    plan: null,
  };
}
