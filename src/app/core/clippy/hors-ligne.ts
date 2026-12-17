import { EcranCarte, chercherEcran, normaliser } from "./carte";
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
    motsCles: ["pdp", "superpdp", "super pdp", "facture electronique", "plateforme agreee", "peppol", "annuaire", "schematron", "bac a sable", "adresse de reception", "client id"],
    titre: "Facture électronique : configurer Super PDP",
    route: "/parametres/pdp",
    reponse:
      "La **facture électronique** passe par la plateforme agréée **Super PDP** :\n" +
      "- Dans **Préférences › Facture électronique**, renseignez votre `Client ID` et votre `Client Secret` (le secret reste dans le Coffre Windows), puis **Tester la connexion** : anvaya détecte le **bac à sable** ou la **production**.\n" +
      "- Choisissez votre **régime de TVA** : il fixe le calendrier de l'e-reporting, et anvaya le transmet à Super PDP.\n" +
      "- **Vérifier mon adresse de réception** : vos fournisseurs vous écrivent à `0225:SIREN` ; leurs factures arrivent dans **Achats › Documents › Factures reçues**.\n" +
      "- Dès le **1er septembre 2027**, vos factures aux entreprises françaises passent par la plateforme : **Envoyer via PDP** sur la facture, ou **Ventes › Suivi › Factures à transmettre** pour en envoyer plusieurs.",
    explicationNavigation: "C'est dans Préférences › Facture électronique que vous renseignez vos identifiants Super PDP, votre régime de TVA et vérifiez votre adresse de réception.",
  },
  {
    id: "factures_a_transmettre",
    motsCles: ["factures a transmettre", "a transmettre", "transmettre plusieurs", "actualiser les statuts", "refusee", "rejetee", "avoir interne", "fr:200", "fr:205", "fr:210", "fr:213"],
    titre: "Suivre les factures transmises",
    route: "/factures-a-transmettre",
    reponse:
      "**Ventes › Suivi › Factures à transmettre** liste les factures et avoirs aux entreprises et aux organismes publics pas encore acceptés par la plateforme :\n" +
      "- Cochez les documents **À transmettre**, puis **Transmettre la sélection** : ils partent un par un, avec le résultat de chacun.\n" +
      "- **Actualiser les statuts** relit les statuts de toutes vos factures en une fois (aussi à l'ouverture des listes, au plus toutes les deux minutes).\n" +
      "- Une facture **refusée** par le client ou **rejetée** par la plateforme ne se modifie pas : annulez-la par un **avoir d'annulation** (un avoir interne, qui ne se transmet pas), puis établissez la facture corrigée.",
    explicationNavigation: "Ventes › Suivi › Factures à transmettre : ce qui reste à transmettre, en cours, refusé ou rejeté.",
  },
  {
    id: "e_reporting",
    motsCles: ["e-reporting", "ereporting", "encaissee", "212", "vente a un particulier", "ventes aux particuliers", "paiements de particuliers", "international", "regime de tva", "date limite", "declarer"],
    titre: "E-reporting : déclarer ventes et encaissements",
    route: "/e-reporting",
    reponse:
      "**Comptabilité › États › E-reporting** montre, mois par mois, ce qui se déclare à l'administration par la plateforme :\n" +
      "- **Encaissements (212)** : le statut « Encaissée » d'une facture à une entreprise, déjà transmise.\n" +
      "- **Ventes aux particuliers** : une ligne par facture et par catégorie (biens, services) ; **paiements de particuliers** ; **international** (factures et paiements).\n" +
      "- Seuls les **services** se déclarent à l'encaissement, sans option pour la TVA sur les débits ni autoliquidation ; un **chèque** compte à sa remise en banque.\n" +
      "- Revoyez, puis **Transmettre la sélection** : seuls des montants partent, jamais le nom d'un particulier. Les dates limites suivent votre **régime de TVA**.",
    explicationNavigation: "Comptabilité › États › E-reporting : choisissez le mois, l'onglet, cochez puis transmettez.",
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
      "Dans **Paramètres › Sauvegarde**, vous maîtrisez 100 % de vos données (`anvaya.db`) :\n" +
      "- **Sauvegardes locales** automatiques (au démarrage, à la fermeture, avant chaque migration ou import) et manuelles vers clé USB / NAS.\n" +
      "- **Sauvegarde hors site Google Drive** (optionnelle, OAuth 2.0 PKCE) : copie directe dans votre propre dossier `anvaya - Sauvegardes` sans serveur intermédiaire.\n" +
      "- Aucun secret (SMTP, Outlook, Super PDP, Gemini) n'est inclus dans le fichier sauvegardé.",
    explicationNavigation: "Voici l'écran Sauvegarde : sauvegardes locales en haut, sauvegarde hors site Google Drive juste en dessous.",
  },
  {
    id: "societes",
    motsCles: [
      "plusieurs societes",
      "deux societes",
      "autre societe",
      "deuxieme societe",
      "seconde societe",
      "nouvelle societe",
      "changer de societe",
      "plusieurs entreprises",
      "deux entreprises",
      "multi-societe",
      "multisociete",
      "reprendre le catalogue",
      "copier le catalogue",
    ],
    titre: "Plusieurs sociétés",
    route: "/societes",
    reponse:
      "anvaya garde **une base par société** : chacune a ses clients, ses documents, sa numérotation, sa comptabilité, ses réglages et ses sauvegardes.\n" +
      "- **Paramètres › Sociétés** : **Nouvelle société…**, vide ou avec **le catalogue et les réglages** de la société ouverte (articles, ouvrages, catalogues fournisseurs, tarifs, TVA, plan comptable, modèles d'email… ; ni clients, ni documents, ni comptabilité) ; l'assistant de démarrage demande son identité. **Ajouter depuis une sauvegarde…** (une société venue d'un autre ordinateur), **Retirer…** (son dossier est mis de côté, rien n'est supprimé).\n" +
      "- Pour passer de l'une à l'autre : cliquez sur le **nom de la société** en haut à droite, puis sur l'autre société. L'application se recharge sur sa base ; au prochain démarrage, la dernière ouverte s'ouvre.\n" +
      "- Les mots de passe **e-mail**, **Super PDP** et **Google Drive** sont propres à chaque société ; la clé **Gemini** de Clippy est commune.",
    explicationNavigation: "Paramètres › Sociétés : vos sociétés, pour en ouvrir, en créer, en ajouter ou en retirer une.",
  },
  {
    id: "acompte",
    motsCles: ["acompte", "facture d'acompte", "facture acompte", "30%", "386"],
    titre: "Créer une facture d'acompte",
    route: "/factures/nouveau",
    reponse:
      "Pour créer une **facture d'acompte** (code Factur-X `386`) :\n" +
      "- Ouvrez **+ Nouveau › Facture** (ou la fiche d'un devis accepté / d'une commande en cours).\n" +
      "- Cliquez sur **Acompte…**, choisissez un **pourcentage** ou un **montant TTC**, puis validez la création du brouillon.\n" +
      "- À la facture finale (solde), les acomptes émis seront déduits automatiquement en lignes négatives.",
    explicationNavigation: "Depuis Nouvelle facture, repérez votre devis accepté ou commande et cliquez sur « Acompte… ».",
  },
  {
    id: "situation",
    motsCles: ["situation de travaux", "avancement", "retenue de garantie", "travaux"],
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
    motsCles: ["avoir", "annuler une facture", "381"],
    titre: "Créer un avoir sur une facture émise",
    route: "/avoirs/nouveau",
    reponse:
      "Une facture émise étant légalement inaltérable, toute correction passe par un **avoir** (code `381`) :\n" +
      "- Ouvrez la facture émise puis cliquez sur **Créer un avoir** (ou passez par **+ Nouveau › Avoir**).\n" +
      "- Choisissez **Annulation totale** ou **Avoir partiel**, puis émettez-le.",
    explicationNavigation: "Depuis Nouvel avoir, sélectionnez la facture émise à créditer.",
  },
  {
    id: "reglement",
    motsCles: ["reglement", "encaisser", "encaissement", "paiement recu", "a paye", "payee", "impaye", "non payee", "virement recu", "cheque recu", "reste a payer", "ecart de reglement"],
    titre: "Enregistrer un règlement client",
    route: "/encaissements/nouveau",
    reponse:
      "Pour enregistrer ce qu'un client vous a payé :\n" +
      "- Depuis la facture émise, cliquez sur **Enregistrer un règlement** (ou **+ Nouveau › Règlement reçu**).\n" +
      "- Indiquez la date, le moyen (virement, chèque, carte, espèces) et le montant reçu : il est **réparti automatiquement** sur les factures les plus anciennes du client ; vous pouvez corriger chaque montant.\n" +
      "- Quelques centimes de différence ? Cochez **Écart** pour solder la facture (seuil dans **Préférences › Règlements**). Ce qui n'est affecté à aucune facture reste **au crédit du client**.\n" +
      "- **Trésorerie › Factures non payées** liste tout ce qui reste dû ; cochez les factures d'un client puis **Encaisser la sélection**.",
    explicationNavigation: "Ce formulaire enregistre un règlement et le répartit sur les factures du client.",
  },
  {
    id: "relances",
    motsCles: ["relance", "relancer", "rappel", "mise en demeure", "penalite", "retard de paiement", "indemnite", "40 euros", "impaye", "client en retard"],
    titre: "Relancer les clients en retard",
    route: "/relances/a-faire",
    reponse:
      "anvaya propose les relances d'après le retard (**Préférences › Relances**) :\n" +
      "- **Trésorerie › Relances à faire** liste chaque client dont une facture a atteint le délai d'un niveau : 1 **rappel**, 2 **relance** (pénalités de retard et indemnité de 40 € pour un professionnel), 3 **mise en demeure** (lettre recommandée).\n" +
      "- Vérifiez le niveau et le canal (email, lettre, téléphone), regardez l'**aperçu**, puis **Faire les relances** : les emails partent, les lettres s'impriment ensemble.\n" +
      "- Une facture **en litige** ou une **date convenue** se règle dans l'onglet « Règlements » de la facture (**Suivi…**) ; « Ne pas relancer ce client » dans l'onglet « Compte » de sa fiche.",
    explicationNavigation: "Cet écran liste les relances dues aujourd'hui.",
  },
  {
    id: "releve",
    motsCles: ["releve", "releve de compte", "situation de compte", "balance agee", "debiteur", "debiteurs", "anciennete", "solde du client", "a une date passee"],
    titre: "Relevé de compte, débiteurs et balance âgée",
    route: "/releve-client",
    reponse:
      "Pour faire le point sur ce que vous doivent vos clients :\n" +
      "- **Trésorerie › Relevé de compte** : choisissez le client, puis **Relevé de compte** (mouvements d'une période, avec le solde après chacun) ou **Situation de compte** (factures restant dues et crédits à une date). **Aperçu et impression** ou **Envoyer par email** (texte de l'email dans **Préférences › Relances**).\n" +
      "- **Trésorerie › Débiteurs** : les clients qui doivent de l'argent, le plus échu d'abord, avec leur retard, leur délai moyen de paiement et leur dernière relance.\n" +
      "- **Comptabilité › Balance âgée** : le reste dû par ancienneté du retard (non échu, 1 à 30 jours… plus de 90 jours). La date peut être passée : la situation est reconstituée à ce jour-là.",
    explicationNavigation: "Cet écran affiche le relevé ou la situation du compte d'un client.",
  },
  {
    id: "remise_cheques",
    motsCles: ["remise de cheque", "remettre en banque", "bordereau", "deposer les cheques", "cheques a encaisser", "cheque impaye", "cheque rejete", "sans provision"],
    titre: "Remettre des chèques en banque",
    route: "/remises-cheques/nouvelle",
    reponse:
      "Les chèques reçus attendent leur remise en banque :\n" +
      "- **+ Nouveau › Remise de chèques** (ou **Trésorerie › Chèques reçus**, puis « Remettre en banque ») : choisissez la banque et la date, cochez les chèques (ceux à encaissement différé restent de côté jusqu'à leur date), puis **Créer le bordereau**.\n" +
      "- Vérifiez le **Bordereau PDF**, puis **Valider la remise** : le bordereau est numéroté et ne change plus.\n" +
      "- Un chèque **impayé** ? Ouvrez le règlement et cliquez sur **Rejeter (impayé)…** : les factures qu'il réglait redeviennent dues.",
    explicationNavigation: "Cet écran prépare le bordereau de remise des chèques reçus.",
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
      "Pour créer un client, ouvrez **+ Nouveau › Client** (en haut du menu) :\n" +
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
      "Ouvrez **+ Nouveau › Fournisseur** pour enregistrer un fournisseur (raison sociale, SIRET, adresse BAN, compte 401 et contacts).",
    explicationNavigation: "Voici le formulaire de création d'un fournisseur.",
  },
  {
    id: "commande_fournisseur",
    motsCles: [
      "commande fournisseur",
      "commandes fournisseurs",
      "commander aux fournisseurs",
      "commander",
      "fournitures",
      "demande de prix",
      "demander un prix",
      "bon de commande",
      "passer commande",
      "conditionnement",
    ],
    titre: "Commander à un fournisseur",
    route: "/commandes-fournisseurs",
    reponse:
      "Deux façons de commander :\n" +
      "- Depuis un **devis accepté** ou une **commande client en cours** : **Commander aux fournisseurs…** propose les fournitures à commander (composants des ouvrages compris), le fournisseur principal de chaque article et la quantité arrondie à son conditionnement ; une commande en brouillon est créée par fournisseur, livrée à l'entreprise ou sur le chantier.\n" +
      "- Directement : **Achats › Documents › Commandes fournisseurs › Nouvelle commande**, ou **Demandes de prix** pour consulter d'abord ; **Accepter et commander** transforme la réponse en commande.\n" +
      "- Sur la commande : **Envoyer par email** (le PDF part au contact du fournisseur et la commande passe à *Envoyée*), ou **Marquer comme envoyée** si vous l'avez passée par téléphone.",
    explicationNavigation: "Achats › Documents › Commandes fournisseurs : vos commandes, du brouillon à la clôture.",
  },
  {
    id: "reception",
    motsCles: [
      "reception",
      "receptionner",
      "recevoir",
      "a recevoir",
      "elements a recevoir",
      "livraison fournisseur",
      "bon de livraison fournisseur",
      "reliquat",
      "reste a recevoir",
      "commande en retard",
      "pas encore arrive",
    ],
    titre: "Réceptionner une commande fournisseur",
    route: "/elements-a-recevoir",
    reponse:
      "Quand la marchandise arrive :\n" +
      "- Sur la commande envoyée, **Réceptionner** prépare une réception avec tout ce qui reste à recevoir : indiquez le **n° du bon de livraison** du fournisseur, corrigez les quantités vraiment arrivées (retirez une ligne si rien n'est venu), enregistrez, puis **Valider la réception**.\n" +
      "- La commande passe à *Partiellement reçue* ou *Reçue* ; recevoir plus que commandé demande une confirmation.\n" +
      "- **Achats › Documents › Éléments à recevoir** liste ce qui n'est pas encore arrivé, en retard d'abord une fois la date souhaitée passée. **Clôturer** une commande abandonne son reste.",
    explicationNavigation: "Achats › Documents › Éléments à recevoir : ce que vos fournisseurs doivent encore livrer.",
  },
  {
    id: "facture_fournisseur",
    motsCles: [
      "facture fournisseur",
      "factures fournisseurs",
      "facture d'achat",
      "saisir une facture",
      "avoir fournisseur",
      "saisie rapide",
      "carburant",
      "joindre la facture",
      "scan",
      "doublon",
      "prix d'achat",
      "mettre a jour le prix",
    ],
    titre: "Saisir une facture fournisseur",
    route: "/factures-fournisseurs",
    reponse:
      "Pour saisir la facture d'un fournisseur :\n" +
      "- Depuis ce qui est livré : cochez les réceptions dans **Achats › Réceptions** puis **Facturer la sélection**, ou **Facturer** sur la réception ou la commande (les prestations comprises).\n" +
      "- Sans détail (carburant, téléphone, loyer) : **+ Nouveau › Facture fournisseur**, puis **Saisie rapide** : un montant HT par compte et par taux.\n" +
      "- Indiquez le **numéro** et la **date** de la facture du fournisseur (l'échéance suit ses conditions), **joignez** son PDF ou une photo, puis **Enregistrer la facture** : elle reçoit son numéro FF…, ses comptes sont figés. Un même numéro chez le même fournisseur la même année est refusé (doublon).\n" +
      "- Payée à un autre prix que celui connu : **Mettre à jour le prix d'achat** sur la facture enregistrée. Un retour ou une remise : **Créer un avoir**.",
    explicationNavigation: "Achats › Documents › Factures fournisseurs : vos factures d'achat, en brouillon ou enregistrées.",
  },
  {
    id: "factures_recues",
    motsCles: [
      "factures recues",
      "facture recue",
      "recue par la plateforme",
      "recues par la plateforme",
      "facture electronique d'un fournisseur",
      "facture electronique du fournisseur",
      "mettre en litige",
      "en litige",
      "refuser la facture",
      "refuser une facture",
      "approuver",
      "paiement transmis",
      "fr:207",
      "fr:211",
      "motif de refus",
    ],
    titre: "Traiter les factures reçues",
    route: "/factures-recues",
    reponse:
      "Les factures électroniques de vos fournisseurs arrivent dans **Achats › Documents › Factures reçues** (bouton **Actualiser**, ou d'elles-mêmes à l'ouverture des pages d'achat) :\n" +
      "- Le fournisseur est reconnu par son SIREN ; sinon **Créer le fournisseur** ouvre sa fiche préremplie (nom, SIRET, TVA, adresse, IBAN).\n" +
      "- **Enregistrer la facture d'achat** prépare une facture fournisseur en brouillon : lignes, TVA, numéro, dates, votre commande si elle est citée, le fichier reçu joint. Vérifiez-la puis **Enregistrer la facture**.\n" +
      "- Répondez au fournisseur par la plateforme, rien ne part tout seul : **Approuver** ; **Mettre en litige…** (motif et commentaire) pour une erreur qui se corrige ; **Refuser…** (motif et commentaire, définitif : il doit émettre un avoir) ; **Paiement transmis** une fois la facture payée.",
    explicationNavigation: "Achats › Documents › Factures reçues : les factures de vos fournisseurs arrivées par la plateforme.",
  },
  {
    id: "ecritures",
    motsCles: [
      "ecriture comptable",
      "ecritures comptables",
      "ecritures",
      "comptabilite",
      "journal des ventes",
      "tva sur encaissements",
      "tva en attente",
      "44574",
      "contre-passation",
      "debut de la comptabilite",
      "ecriture provisoire",
    ],
    titre: "Écritures comptables",
    route: "/ecritures",
    reponse:
      "anvaya tient vos écritures comptables d'après vos pièces :\n" +
      "- Une facture ou un avoir émis, un règlement, une remise de chèques, un rejet, un remboursement, un écart de règlement, une facture ou un avoir fournisseur enregistré, un paiement fournisseur, une traite ou un virement SEPA a son écriture (journaux VE, HA, BQ, CA, OD), visible sur sa fiche et dans **Comptabilité › Écritures**.\n" +
      "- Tant qu'elle n'est pas validée, une écriture est **provisoire** : elle suit sa pièce toute seule. Validée, elle ne change plus ; une correction donne une **contre-passation** et une nouvelle écriture.\n" +
      "- La TVA des services attend l'encaissement en **44574** (44564 sur les achats, sauf fournisseur qui a opté pour les débits) ; une écriture de fin de mois la fait passer en 44571 (44566) pour ce qui est encaissé (payé). La TVA autoliquidée (Union européenne, sous-traitance) suit le taux de la catégorie comptable du fournisseur.\n" +
      "- Le **début de la comptabilité dans anvaya** et les journaux se règlent dans **Préférences › Comptabilité** ; ce qui restait ouvert à ce jour (factures, avoirs, acomptes, factures fournisseurs) entre en **à-nouveaux** (journal AN). Une écriture impossible (compte manquant) est signalée en haut de la page.",
    explicationNavigation: "Comptabilité › États › Écritures : vos écritures comptables, tenues à jour d'après vos pièces.",
  },
  {
    id: "saisie_ecriture",
    motsCles: [
      "saisir une ecriture",
      "saisir une ecriture comptable",
      "ecriture manuelle",
      "nouvelle ecriture",
      "operation diverse",
      "operations diverses",
      "saisie au kilometre",
      "frais bancaires",
      "ecriture d'od",
      "ecriture de salaire",
      "remboursement d'emprunt",
      "modifier une ecriture",
    ],
    titre: "Saisir une écriture comptable",
    route: "/ecritures/nouvelle",
    reponse:
      "Les factures, règlements, achats et paiements font leurs écritures eux-mêmes ; saisissez le reste (frais bancaires, emprunts, salaires, dotations, à-nouveaux) :\n" +
      "- **+ Nouveau › Écriture comptable** : journal, date, pièce, libellé, puis une ligne par compte avec un débit ou un crédit. Le total s'équilibre sous vos yeux ; **Entrée** sur la dernière ligne en ajoute une avec le montant qui équilibre.\n" +
      "- Sur un compte 41 (clients) ou 40 (fournisseurs), indiquez le client ou le fournisseur ; il est obligatoire sur un compte collectif (411, 401). Une telle écriture ne règle aucune facture dans anvaya : pour un règlement, passez par **Règlement reçu** ou un paiement fournisseur.\n" +
      "- **Comptabilité › Saisie › Saisie au kilomètre** : un journal et un mois, puis les lignes à la suite au clavier (jour, pièce, compte, tiers, libellé, débit, crédit) ; les lignes de même jour et même pièce forment une écriture, tout s'enregistre en une fois.\n" +
      "- Une écriture saisie se modifie ou se supprime depuis sa fiche tant qu'elle n'est pas validée ; on ne saisit rien avant le début de la comptabilité dans anvaya ni dans une période verrouillée.",
    explicationNavigation: "+ Nouveau › Écriture comptable, ou Comptabilité › Saisie › Saisie au kilomètre.",
  },
  {
    id: "etats_comptables",
    motsCles: [
      "grand livre",
      "balance generale",
      "balance comptable",
      "balance des fournisseurs",
      "balance auxiliaire",
      "consultation de compte",
      "consulter un compte",
      "solde d'un compte",
      "solde du compte 512",
      "journal centralisateur",
      "journaux comptables",
      "imprimer le grand livre",
    ],
    titre: "Grand livre, balance et journaux",
    route: "/grand-livre",
    reponse:
      "Les états de la comptabilité se trouvent dans **Comptabilité › États** :\n" +
      "- **Consultation de compte** : les mouvements d'un compte, d'un client ou d'un fournisseur sur une période, avec le solde ligne après ligne.\n" +
      "- **Grand livre** : chaque compte d'une plage (ou chaque client, chaque fournisseur) avec son report, ses mouvements et son solde.\n" +
      "- **Balance** : générale, clients ou fournisseurs ; solde d'ouverture, mouvements et solde de clôture de chaque compte, sous-totaux par classe.\n" +
      "- **Journaux** : le total de chaque journal mois par mois (centralisateur) ; un double-clic montre le détail du mois.\n" +
      "Chaque état s'imprime (**Aperçu et impression**) et s'exporte en Excel ou CSV ; la case **Écritures validées seulement** écarte les écritures provisoires. Les comptes de charges et de produits repartent de zéro au début de l'exercice.",
    explicationNavigation: "Comptabilité › États : consultation de compte, grand livre, balance, journaux.",
  },
  {
    id: "lettrage",
    motsCles: [
      "lettrage",
      "lettrer",
      "delettrer",
      "lettrage partiel",
      "lettrer un compte",
      "rapprocher une facture et son reglement",
      "code de lettrage",
      "lettrage automatique",
    ],
    titre: "Lettrer les comptes",
    route: "/lettrage",
    reponse:
      "Le lettrage rapproche sur un compte ce qui se solde (une facture et ses règlements) ; **Comptabilité › Contrôle › Lettrage** :\n" +
      "- Les factures, avoirs, règlements, écarts et paiements fournisseurs se lettrent **tout seuls** d'après leurs affectations : code AA, AB…, en minuscules tant que le groupe ne se solde pas (lettrage partiel). Un tel lettrage se corrige par l'affectation de la pièce.\n" +
      "- Pour le reste (écritures saisies, à-nouveaux), choisissez le compte et le client ou fournisseur, cochez les lignes puis **Lettrer** ; la sélection montre si elles se soldent. **Délettrer** défait un lettrage fait à la main.\n" +
      "- **Lettrer par montant** lettre d'un coup les lignes non lettrées qui se soldent ensemble, ou une à une à montant égal (la référence de la pièce départage).\n" +
      "Le lettrage reste possible sur une écriture validée ; la consultation de compte montre la colonne « Let. ».",
    explicationNavigation: "Comptabilité › Contrôle › Lettrage : rapprocher factures et règlements sur un compte.",
  },
  {
    id: "validation_ecritures",
    motsCles: [
      "valider les ecritures",
      "validation des ecritures",
      "valider la comptabilite",
      "verrouiller la periode",
      "date de verrouillage",
      "numero definitif",
      "cloturer le mois",
      "concordance",
      "creer l'exercice suivant",
    ],
    titre: "Valider les écritures",
    route: "/validation-ecritures",
    reponse:
      "Valider rend les écritures définitives, comme le demande l'administration fiscale ; **Comptabilité › Contrôle › Validation** :\n" +
      "- Choisissez **Valider jusqu'au** (par défaut la fin du mois dernier) : la page montre les écritures à valider par journal, ce qui bloque (une écriture impossible à faire, compte manquant) et la **concordance** de chaque compte client et fournisseur avec ses factures non payées.\n" +
      "- **Valider…** fait d'abord une sauvegarde, puis donne à chaque écriture un numéro définitif, continu par exercice dans l'ordre des dates ; elle ne change plus (une correction passe par une nouvelle écriture ou une contre-passation).\n" +
      "- **Verrouiller la période** (coché par défaut) : plus rien ne peut être daté de ce jour ou avant ; une pièce en retard s'inscrit au premier jour ouvert. Le verrouillage ne recule jamais.\n" +
      "- Les exercices, leurs écritures validées et **Créer l'exercice suivant** sont dans Préférences › Exercice. Restaurer une sauvegarde d'avant une validation est signalé.",
    explicationNavigation: "Comptabilité › Contrôle › Validation : rendre les écritures définitives et verrouiller la période.",
  },
  {
    id: "rapprochement_bancaire",
    motsCles: [
      "rapprochement bancaire",
      "rapprocher",
      "releve bancaire",
      "releve de banque",
      "importer un releve",
      "ofx",
      "camt",
      "cfonb",
      "pointer",
      "pointage",
      "etat de rapprochement",
      "frais bancaires du releve",
    ],
    titre: "Rapprochement bancaire",
    route: "/rapprochement",
    reponse:
      "Le rapprochement compare le relevé de la banque au compte 512 ; **Trésorerie › Banque › Rapprochement bancaire** :\n" +
      "- Choisissez la banque, puis **Importer un relevé…** : OFX, CAMT.053, CFONB 120, ou CSV dont vous indiquez les colonnes une fois (retenues pour la banque). Le même fichier est refusé, les opérations déjà importées sont écartées, le relevé doit s'équilibrer.\n" +
      "- Onglet **À pointer** : les opérations du relevé face aux écritures du compte. L'import pointe déjà ce qui se reconnaît (même montant et une référence commune, ou seuls de ce montant à quelques jours) ; cochez le reste des deux côtés puis **Pointer** (même total).\n" +
      "- Sur une opération sans écriture : **Écriture…** pour des frais ou des agios (le compte est retenu pour ce libellé ; **Créer les écritures connues** les refait le mois suivant), **Encaissement…** ou **Paiement…** ouvrent le formulaire prérempli, la facture citée cochée ; au retour l'opération se pointe.\n" +
      "- **État de rapprochement** : solde de la banque, solde du compte, ce qui n'est pas pointé de part et d'autre, et l'écart (imprimable). Les écritures d'avant le premier relevé se pointent en une fois.",
    explicationNavigation: "Trésorerie › Banque › Rapprochement bancaire : importer les relevés et les pointer avec les écritures.",
  },
  {
    id: "exports_comptables",
    motsCles: [
      "exporter pour le comptable",
      "export comptable",
      "fec",
      "fichier des ecritures comptables",
      "ebp",
      "sage",
      "quadratus",
      "cegid",
      "importer des ecritures",
      "import fec",
      "reprendre les soldes",
      "a-nouveaux du fec",
    ],
    titre: "Exporter pour le comptable",
    route: "/exports-comptables",
    reponse:
      "Les échanges avec votre comptable sont dans **Comptabilité › Échanges › Exports et imports** :\n" +
      "- **FEC de l'exercice** : le fichier des écritures comptables demandé par l'administration (nommé SIRENFECAAAAMMJJ.txt) ; il attend que toutes les écritures de l'exercice soient validées. Le **FEC provisoire** les prend toutes, celles pas encore validées numérotées P000001…\n" +
      "- **EBP, Sage, Quadratus, Cegid** : les écritures validées d'une période (un journal ou tous), avec les comptes collectifs 411 et 401 ou les comptes auxiliaires des clients et fournisseurs ; **Nouvelles écritures seulement** n'envoie que ce qui n'est pas encore parti.\n" +
      "- **Importer** : un FEC ou un tableau CSV ou Excel (Journal, Date, Pièce, Compte, Libellé, Débit, Crédit) ; choisissez le journal d'anvaya de chaque journal du fichier. Un FEC de l'exercice précédent peut aussi donner les **à-nouveaux** au début de la comptabilité. Un import pas encore validé s'annule depuis **Historique**.",
    explicationNavigation: "Comptabilité › Échanges › Exports et imports : FEC, fichiers pour le comptable, import d'écritures.",
  },
  {
    id: "paiement_fournisseur",
    motsCles: [
      "payer un fournisseur",
      "payer les fournisseurs",
      "paiement fournisseur",
      "factures a payer",
      "factures fournisseurs a payer",
      "virement sepa",
      "fichier de virement",
      "pain.001",
      "cheque emis",
      "cheque debite",
      "traite",
      "lcr",
      "compte fournisseur",
      "ce que je dois",
    ],
    titre: "Payer un fournisseur",
    route: "/factures-fournisseurs-a-payer",
    reponse:
      "Pour payer vos fournisseurs :\n" +
      "- **Trésorerie › Fournisseurs › Factures fournisseurs à payer** liste ce qui reste dû, en retard d'abord. Cochez des factures d'un fournisseur puis **Payer la sélection…** : ses avoirs se déduisent d'abord, choisissez le moyen (chèque, virement, traite avec son échéance…) et enregistrez.\n" +
      "- Plusieurs factures, même de fournisseurs différents : **Virement SEPA…**, la banque qui paie et la date d'exécution ; anvaya prépare un fichier pain.001 (**Enregistrer le fichier…**) à déposer sur l'espace de votre banque, puis **Marquer comme exporté**. Il faut l'IBAN du fournisseur et celui de votre banque.\n" +
      "- Un chèque émis attend **Débité le…** (filtre « Chèques à débiter » des paiements). Un avoir remboursé par le fournisseur : **Remboursement reçu…** sur l'avoir.\n" +
      "- L'onglet **Compte** de la fiche fournisseur donne ce que vous lui devez, à n'importe quelle date.",
    explicationNavigation: "Trésorerie › Fournisseurs › Factures fournisseurs à payer : ce que vous devez à vos fournisseurs.",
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
      "Ouvrez **+ Nouveau › Article** (ou **Bibliothèque › Articles**, bouton « Nouvel article ») :\n" +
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
      "Dans **Paramètres › Préférences › Société**, renseignez votre raison sociale, **SIRET**, régime de TVA, adresse (BAN), immatriculation RCS/RM et logo : ces informations alimentent automatiquement les mentions légales et le fichier **Factur-X**.",
    explicationNavigation: "C'est dans Préférences › Société que vous configurez l'identité et les mentions légales de votre entreprise.",
  },
  {
    id: "modeles_email",
    motsCles: ["modele d'email", "modele email", "variable", "signature"],
    titre: "Personnaliser les modèles d'email",
    route: "/structure/modeles-email",
    reponse:
      "Dans **Paramètres › Modèles d'email**, personnalisez l'objet et le texte par type de document (devis, commande, facture, avoir) à l'aide de variables automatiques (`{numero}`, `{client}`, `{ttc}`, `{echeance}`…).",
    explicationNavigation: "Voici l'écran de gestion des modèles d'email.",
  },
  {
    id: "modeles_impression",
    motsCles: ["modele d'impression", "modele impression", "mise en page", "pdf", "couleur", "logo", "label", "rge", "colonne"],
    titre: "Personnaliser l'apparence des PDF",
    route: "/structure/modeles-impression",
    reponse:
      "Dans **Paramètres › Modèles d'impression**, réglez la **charte** de tous vos PDF (couleur, texte et labels RGE ou Qualibat en bas de page) et des **modèles** de mise en page : logo, fenêtre de l'enveloppe, style du tableau, colonnes et leurs titres, taille du texte, marges. L'aperçu se met à jour à chaque changement. Cochez « Modèle par défaut » pour un type de document ; un client, un fournisseur ou un document peut en choisir un autre sur sa fiche. Les mentions obligatoires restent toujours imprimées, et une facture émise garde son PDF d'origine.",
    explicationNavigation: "Voici l'éditeur des modèles d'impression, avec son aperçu en direct.",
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

/** La question demande où se trouve un écran, ou comment l'ouvrir ou y créer quelque chose. */
const MOTIF_LIEU = /\b(ou|trouver|trouve|ouvrir|aller|acceder|menu|ecran|afficher|voir|creer|cree|nouveau|nouvelle|ajouter)\b/;

/** Réponse « c'est dans … » : montre l'entrée du menu, puis ouvre l'écran. */
function reponseEcran(e: EcranCarte, ecran: EtatEcran): ReponseClippy {
  const ici = (ecran.route || "").split("?")[0] === e.route;
  const actions: ActionAgent[] = [
    {
      type: "montrer",
      titre: e.chemin,
      explication: e.creation
        ? `Dans le menu, cliquez sur **+ Nouveau** puis sur **${e.libelle}**.`
        : `Dans le menu, l'écran **${e.libelle}** se trouve ici : **${e.chemin}**.`,
      route: e.route,
    },
  ];
  if (!ici) {
    actions.push({ type: "naviguer", titre: `Ouvrir ${e.libelle}`, explication: `Voici l'écran **${e.libelle}**.`, route: e.route });
  }
  return {
    reponse: e.creation
      ? `Pour cela : **${e.chemin}** (le bouton en haut du menu), ou le bouton « Nouveau » de la liste.`
      : `C'est dans **${e.chemin}**.${ici ? " Vous y êtes." : ""}`,
    plan: { titre: e.chemin, actions, continuerApres: false },
  };
}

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

  // 2. « Où se trouve… ? », « Comment créer… ? » : l'écran du menu le plus proche.
  const ecranMenu = chercherEcran(question);
  if (ecranMenu && MOTIF_LIEU.test(normaliser(question))) {
    return reponseEcran(ecranMenu, ecran);
  }

  // 3. Recherche du meilleur guide métier par score de mots-clés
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

  // 4. Aucun guide : l'écran du menu qui ressemble le plus à la question.
  if (ecranMenu) return reponseEcran(ecranMenu, ecran);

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
