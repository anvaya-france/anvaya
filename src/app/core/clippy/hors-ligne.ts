import { Langue, langueCourante } from "../i18n/langue";
import { EcranCarte, chercherEcran, normaliser } from "./carte";
import { ActionAgent, EtatEcran, ReponseClippy } from "./clippy.model";
import { MotsParLangue, motifDesMots, motsDeLaLangue } from "./mots-langue";

/**
 * Guide de l'aide hors ligne. Le titre, la réponse (Markdown, une ligne par message) et
 * l'explication sont traduits. Les mots-clés ne le sont pas : ce sont les mots qu'un
 * utilisateur taperait dans sa langue, rangés par langue (`MotsParLangue`, phase 5 pour
 * en-GB et es-ES). La recherche prend ceux de la langue de l'interface, ou ceux du
 * français tant que cette langue n'en a pas.
 */
export interface GuideLocal {
  id: string;
  motsCles: MotsParLangue;
  titre: string;
  route: string;
  reponse: string;
  explicationNavigation: string;
}

export const GUIDES_LOCAUX: readonly GuideLocal[] = [
  {
    id: "pdp",
    motsCles: {
      fr: ["pdp", "superpdp", "super pdp", "facture electronique", "plateforme agreee", "peppol", "annuaire", "schematron", "bac a sable", "adresse de reception", "client id"], // i18n-ignorer
      "en-GB": ["super pdp", "superpdp", "pdp", "e-invoice", "e-invoicing", "einvoice", "einvoicing", "electronic invoice", "electronic invoicing", "approved platform", "peppol", "directory", "sandbox", "receiving address", "client id", "client secret", "factur-x", "0225"],
      "es-ES": ["super pdp", "superpdp", "pdp", "factura electronica", "facturacion electronica", "facturae", "plataforma autorizada", "plataforma de facturacion", "peppol", "directorio", "entorno de pruebas", "modo de pruebas", "sandbox", "direccion de recepcion", "client id", "client secret", "factur-x", "0225"], // i18n-ignorer
    },
    titre: $localize`Facture électronique : configurer Super PDP`,
    route: "/parametres/pdp",
    reponse: [
      $localize`La **facture électronique** passe par la plateforme agréée **Super PDP** :`,
      $localize`- Dans **Préférences › Facture électronique**, renseignez votre \`Client ID\` et votre \`Client Secret\` (le secret reste dans le Coffre Windows), puis **Tester la connexion** : anvaya détecte le **bac à sable** ou la **production**.`,
      $localize`- Choisissez votre **régime de TVA** : il fixe le calendrier de l'e-reporting, et anvaya le transmet à Super PDP.`,
      $localize`- **Vérifier mon adresse de réception** : vos fournisseurs vous écrivent à \`0225:SIREN\` ; leurs factures arrivent dans **Achats › Documents › Factures reçues**.`,
      $localize`- Dès le **1er septembre 2027**, vos factures aux entreprises françaises passent par la plateforme : **Envoyer via PDP** sur la facture, ou **Ventes › Suivi › Factures à transmettre** pour en envoyer plusieurs.`,
    ].join("\n"),
    explicationNavigation: $localize`C'est dans Préférences › Facture électronique que vous renseignez vos identifiants Super PDP, votre régime de TVA et vérifiez votre adresse de réception.`,
  },
  {
    id: "factures_a_transmettre",
    motsCles: {
      fr: ["factures a transmettre", "a transmettre", "transmettre plusieurs", "actualiser les statuts", "refusee", "rejetee", "avoir interne", "fr:200", "fr:205", "fr:210", "fr:213"], // i18n-ignorer
      "en-GB": ["invoices to submit", "to submit", "submit invoices", "submit several", "submit the invoices", "submit an invoice", "refresh statuses", "refresh the statuses", "invoice status", "declined by the customer", "rejected by the platform", "declined", "rejected", "internal credit note", "fr:200", "fr:205", "fr:210", "fr:213"],
      "es-ES": ["facturas a transmitir", "pendientes de transmitir", "transmitir", "transmitir varias", "actualizar los estados", "actualizar estados", "estado de la factura", "estado de mis facturas", "rechazada por el cliente", "rechazada por la plataforma", "rechazada", "factura rectificativa interna", "fr:200", "fr:205", "fr:210", "fr:213", "transmit", "a la plataforma"], // i18n-ignorer
    },
    titre: $localize`Suivre les factures transmises`,
    route: "/factures-a-transmettre",
    reponse: [
      $localize`**Ventes › Suivi › Factures à transmettre** liste les factures et avoirs aux entreprises et aux organismes publics pas encore acceptés par la plateforme :`,
      $localize`- Cochez les documents **À transmettre**, puis **Transmettre la sélection** : ils partent un par un, avec le résultat de chacun.`,
      $localize`- **Actualiser les statuts** relit les statuts de toutes vos factures en une fois (aussi à l'ouverture des listes, au plus toutes les deux minutes).`,
      $localize`- Une facture **refusée** par le client ou **rejetée** par la plateforme ne se modifie pas : annulez-la par un **avoir d'annulation** (un avoir interne, qui ne se transmet pas), puis établissez la facture corrigée.`,
    ].join("\n"),
    explicationNavigation: $localize`Ventes › Suivi › Factures à transmettre : ce qui reste à transmettre, en cours, refusé ou rejeté.`,
  },
  {
    id: "e_reporting",
    motsCles: {
      fr: ["e-reporting", "ereporting", "encaissee", "212", "vente a un particulier", "ventes aux particuliers", "paiements de particuliers", "international", "regime de tva", "date limite", "declarer"], // i18n-ignorer
      "en-GB": ["e-reporting", "ereporting", "e reporting", "report sales", "reporting deadline", "sales to individuals", "sale to an individual", "payments from individuals", "international sales", "vat scheme", "deadline", "deadlines", "212", "declare", "report to the tax"],
      "es-ES": ["e-reporting", "ereporting", "e reporting", "declarar ventas", "declarar", "declaracion de ventas", "ventas a particulares", "venta a un particular", "pagos de particulares", "internacional", "regimen de iva", "fecha limite", "fechas limite", "plazo de declaracion", "212"], // i18n-ignorer
    },
    titre: $localize`E-reporting : déclarer ventes et encaissements`,
    route: "/e-reporting",
    reponse: [
      $localize`**Comptabilité › États › E-reporting** montre, mois par mois, ce qui se déclare à l'administration par la plateforme :`,
      $localize`- **Encaissements (212)** : le statut « Encaissée » d'une facture à une entreprise, déjà transmise.`,
      $localize`- **Ventes aux particuliers** : une ligne par facture et par catégorie (biens, services) ; **paiements de particuliers** ; **international** (factures et paiements).`,
      $localize`- Seuls les **services** se déclarent à l'encaissement, sans option pour la TVA sur les débits ni autoliquidation ; un **chèque** compte à sa remise en banque.`,
      $localize`- Revoyez, puis **Transmettre la sélection** : seuls des montants partent, jamais le nom d'un particulier. Les dates limites suivent votre **régime de TVA**.`,
    ].join("\n"),
    explicationNavigation: $localize`Comptabilité › États › E-reporting : choisissez le mois, l'onglet, cochez puis transmettez.`,
  },
  {
    id: "outlook_email",
    motsCles: {
      fr: ["outlook", "microsoft", "graph", "office 365", "microsoft 365", "smtp", "email", "mail", "courriel", "envoyer par mail"], // i18n-ignorer
      "en-GB": ["outlook", "microsoft", "graph api", "office 365", "microsoft 365", "smtp", "smtp server", "mail server", "email", "e-mail", "gmail", "send by email", "sending emails", "oauth", "password", "passwords", "tokens", "credential manager"],
      "es-ES": ["outlook", "microsoft", "graph api", "office 365", "microsoft 365", "smtp", "servidor smtp", "servidor de correo", "correo", "email", "e-mail", "gmail", "enviar por correo", "enviar emails", "oauth"], // i18n-ignorer
    },
    titre: $localize`Configurer l'envoi d'emails (SMTP / Outlook)`,
    route: "/parametres/email",
    reponse: [
      $localize`anvaya propose deux modes d'envoi dans **Préférences › Email** :`,
      $localize`- **Outlook / Microsoft 365 (Graph API)** : authentification OAuth 2.0 PKCE directe (sans mot de passe SMTP classique, compatible avec les comptes professionnels Microsoft).`,
      $localize`- **Serveur SMTP** : préréglages Gmail, OVH, Infomaniak, Orange, Free ou serveur personnalisé.`,
      $localize`Vos mots de passe et jetons OAuth sont stockés uniquement dans le **Coffre Windows**, jamais dans \`anvaya.db\`.`,
    ].join("\n"),
    explicationNavigation: $localize`Dans Préférences › Email, choisissez l'onglet « Serveur SMTP » ou « Outlook / Microsoft 365 (Graph API) ».`,
  },
  {
    id: "gdrive_sauvegarde",
    motsCles: {
      fr: ["google drive", "gdrive", "drive", "sauvegarde", "backup", "restaurer", "restauration", "copie de securite", "cle usb", "ftp", "ftps", "sftp", "serveur du comptable", "nas"], // i18n-ignorer
      "en-GB": ["google drive", "gdrive", "drive", "backup", "back up", "restore", "restoring", "usb stick", "usb key", "usb", "off-site", "offsite", "copy of my data", "in the backup", "the backup", "backup file", "ftp", "ftps", "sftp", "accountant's server", "nas"],
      "es-ES": ["google drive", "gdrive", "drive", "copia de seguridad", "copias de seguridad", "respaldo", "backup", "restaurar", "restauracion", "memoria usb", "pendrive", "usb", "copia externa", "ftp", "ftps", "sftp", "servidor del asesor", "nas"], // i18n-ignorer
    },
    titre: $localize`Sauvegardes locales & Google Drive`,
    route: "/sauvegarde",
    reponse: [
      $localize`Dans **Paramètres › Sauvegarde**, vous maîtrisez 100 % de vos données (\`anvaya.db\`) :`,
      $localize`- **Sauvegardes locales** automatiques (au démarrage, à la fermeture, avant chaque migration ou import) et manuelles vers clé USB / NAS.`,
      $localize`- **Sauvegarde hors site Google Drive** (optionnelle, OAuth 2.0 PKCE) : copie directe dans votre propre dossier \`anvaya - Sauvegardes\` sans serveur intermédiaire.`,
      $localize`- **Serveurs FTPS et SFTP** (le vôtre, ou celui de votre expert-comptable) : vos sauvegardes y partent toujours chiffrées, et vos archives fiscales telles quelles. Le serveur est reconnu par son empreinte, confirmée à la première connexion.`,
      $localize`- Aucun secret (SMTP, Outlook, Super PDP, Gemini) n'est inclus dans le fichier sauvegardé.`,
    ].join("\n"),
    explicationNavigation: $localize`Voici l'écran Sauvegarde : sauvegardes locales en haut, sauvegarde hors site Google Drive juste en dessous.`,
  },
  {
    id: "societes",
    motsCles: {
      fr: ["plusieurs societes", "deux societes", "autre societe", "deuxieme societe", "seconde societe", "nouvelle societe", "changer de societe", "plusieurs entreprises", "deux entreprises", "multi-societe", "multisociete", "reprendre le catalogue", "copier le catalogue"], // i18n-ignorer
      "en-GB": ["several companies", "multiple companies", "two companies", "another company", "other company", "second company", "new company", "switch company", "switch companies", "change company", "switch between", "more than one company", "multi-company", "multicompany", "two businesses", "several businesses", "my companies", "copy the catalogue", "another computer", "one company to another", "with my catalogue", "with the catalogue"],
      "es-ES": ["varias empresas", "dos empresas", "otra empresa", "segunda empresa", "nueva empresa", "cambiar de empresa", "cambiar entre empresas", "multiempresa", "multi-empresa", "mas de una empresa", "varias sociedades", "dos sociedades", "mis empresas", "copiar el catalogo", "otro ordenador", "una empresa a otra", "de una empresa a otra"], // i18n-ignorer
    },
    titre: $localize`Plusieurs sociétés`,
    route: "/societes",
    reponse: [
      $localize`anvaya garde **une base par société** : chacune a ses clients, ses documents, sa numérotation, sa comptabilité, ses réglages et ses sauvegardes.`,
      $localize`- **Paramètres › Sociétés** : **Nouvelle société…**, vide ou avec **le catalogue et les réglages** de la société ouverte (articles, ouvrages, catalogues fournisseurs, tarifs, TVA, plan comptable, modèles d'email… ; ni clients, ni documents, ni comptabilité) ; l'assistant de démarrage demande son identité. **Ajouter depuis une sauvegarde…** (une société venue d'un autre ordinateur), **Retirer…** (son dossier est mis de côté, rien n'est supprimé).`,
      $localize`- Pour passer de l'une à l'autre : cliquez sur le **nom de la société** en haut à droite, puis sur l'autre société. L'application se recharge sur sa base ; au prochain démarrage, la dernière ouverte s'ouvre.`,
      $localize`- Les mots de passe **e-mail**, **Super PDP** et **Google Drive** sont propres à chaque société ; la clé **Gemini** de Clippy est commune.`,
    ].join("\n"),
    explicationNavigation: $localize`Paramètres › Sociétés : vos sociétés, pour en ouvrir, en créer, en ajouter ou en retirer une.`,
  },
  {
    id: "acompte",
    motsCles: {
      fr: ["acompte", "facture d'acompte", "facture acompte", "30%", "386"], // i18n-ignorer
      "en-GB": ["deposit invoice", "deposit", "down payment", "advance payment", "advance invoice", "upfront payment", "percentage deposit", "386"],
      "es-ES": ["factura de anticipo", "anticipo", "anticipos", "pago a cuenta", "pago anticipado", "entrega a cuenta", "senal", "386"], // i18n-ignorer
    },
    titre: $localize`Créer une facture d'acompte`,
    route: "/factures/nouveau",
    reponse: [
      $localize`Pour créer une **facture d'acompte** (code Factur-X \`386\`) :`,
      $localize`- Ouvrez **+ Nouveau › Facture** (ou la fiche d'un devis accepté / d'une commande en cours).`,
      $localize`- Cliquez sur **Acompte…**, choisissez un **pourcentage** ou un **montant TTC**, puis validez la création du brouillon.`,
      $localize`- À la facture finale (solde), les acomptes émis seront déduits automatiquement en lignes négatives.`,
    ].join("\n"),
    explicationNavigation: $localize`Depuis Nouvelle facture, repérez votre devis accepté ou commande et cliquez sur « Acompte… ».`,
  },
  {
    id: "situation",
    motsCles: {
      fr: ["situation de travaux", "avancement", "retenue de garantie", "travaux"], // i18n-ignorer
      "en-GB": ["progress invoice", "progress invoicing", "progress billing", "stage payment", "interim invoice", "interim application", "valuation", "percentage complete", "retention", "work in progress"],
      "es-ES": ["certificacion de obra", "certificacion", "certificaciones", "facturacion por avance", "avance de obra", "porcentaje de avance", "avance", "retencion de garantia"], // i18n-ignorer
    },
    titre: $localize`Facturer une situation de travaux`,
    route: "/factures/nouveau",
    reponse: [
      $localize`Pour émettre une **situation de travaux** (facturation à l'avancement) :`,
      $localize`- Ouvrez **Nouvelle facture** (ou la fiche du devis accepté / commande) puis cliquez sur **Situation…**.`,
      $localize`- Saisissez l'avancement cumulé (%) global ou ligne par ligne : anvaya déduit automatiquement ce qui a déjà été facturé.`,
    ].join("\n"),
    explicationNavigation: $localize`Sur cet écran, cliquez sur « Situation… » en face du devis ou de la commande concernée.`,
  },
  {
    id: "avoir",
    motsCles: {
      fr: ["avoir", "annuler une facture", "381"], // i18n-ignorer
      "en-GB": ["credit note", "credit notes", "credit memo", "cancel an invoice", "cancel the invoice", "cancel invoice", "void an invoice", "void invoice", "correct an invoice", "381"],
      "es-ES": ["factura rectificativa", "rectificativa", "rectificar una factura", "rectificar la factura", "abono", "factura de abono", "nota de credito", "anular una factura", "anular la factura", "381", "anular", "anulo una factura", "anulo la factura", "un abono", "hacer un abono", "abonar"], // i18n-ignorer
    },
    titre: $localize`Créer un avoir sur une facture émise`,
    route: "/avoirs/nouveau",
    reponse: [
      $localize`Une facture émise étant légalement inaltérable, toute correction passe par un **avoir** (code \`381\`) :`,
      $localize`- Ouvrez la facture émise puis cliquez sur **Créer un avoir** (ou passez par **+ Nouveau › Avoir**).`,
      $localize`- Choisissez **Annuler la facture** ou **Avoir partiel**, puis émettez-le.`,
    ].join("\n"),
    explicationNavigation: $localize`Depuis Nouvel avoir, sélectionnez la facture émise à créditer.`,
  },
  {
    id: "reglement",
    motsCles: {
      fr: ["reglement", "encaisser", "encaissement", "paiement recu", "a paye", "payee", "impaye", "non payee", "virement recu", "cheque recu", "reste a payer", "ecart de reglement"], // i18n-ignorer
      "en-GB": ["payment", "payment received", "customer payment", "record a payment", "record payment", "receive a payment", "take a payment", "customer paid", "has paid", "paid invoice", "mark as paid", "transfer received", "cheque received", "amount due", "payment difference", "short payment", "underpayment", "paid short", "cents short", "allocate a payment", "covers several invoices"],
      "es-ES": ["cobro", "cobros", "cobrar", "registrar un cobro", "registrar un pago", "pago recibido", "pago del cliente", "ha pagado", "pagada", "marcar como pagada", "transferencia recibida", "cheque recibido", "importe pendiente", "diferencia de cobro", "pendiente de cobro", "centimos de menos", "cubre varias facturas"], // i18n-ignorer
    },
    titre: $localize`Enregistrer un règlement client`,
    route: "/encaissements/nouveau",
    reponse: [
      $localize`Pour enregistrer ce qu'un client vous a payé :`,
      $localize`- Depuis la facture émise, cliquez sur **Enregistrer un règlement** (ou **+ Nouveau › Règlement reçu**).`,
      $localize`- Indiquez la date, le moyen (virement, chèque, carte, espèces) et le montant reçu : il est **réparti automatiquement** sur les factures les plus anciennes du client ; vous pouvez corriger chaque montant.`,
      $localize`- Quelques centimes de différence ? Cochez **Écart** pour solder la facture (seuil dans **Préférences › Règlements**). Ce qui n'est affecté à aucune facture reste **au crédit du client**.`,
      $localize`- **Trésorerie › Clients › Factures non payées** liste tout ce qui reste dû ; cochez les factures d'un client puis **Encaisser la sélection**.`,
      $localize`- Une erreur ? Un règlement enregistré ne se modifie plus : ouvrez-le, puis **Corriger…** ou **Annuler…** (voir « Corriger ou annuler un règlement »).`,
    ].join("\n"),
    explicationNavigation: $localize`Ce formulaire enregistre un règlement et le répartit sur les factures du client.`,
  },
  {
    id: "corriger_reglement",
    motsCles: {
      fr: ["corriger un reglement", "annuler un reglement", "supprimer un reglement", "modifier un reglement", "erreur de saisie", "reglement en double", "mauvais montant", "mauvais client", "annuler un remboursement", "supprimer un remboursement"], // i18n-ignorer
      "en-GB": ["correct a payment", "cancel a payment", "delete a payment", "edit a payment", "change a payment", "payment entered twice", "wrong amount", "wrong customer", "entered by mistake", "cancel a refund", "delete a refund"],
      "es-ES": ["corregir un cobro", "anular un cobro", "borrar un cobro", "eliminar un cobro", "modificar un cobro", "cobro duplicado", "importe equivocado", "cliente equivocado", "error de introduccion", "anular un reembolso", "borrar un reembolso"], // i18n-ignorer
    },
    titre: $localize`Corriger ou annuler un règlement`,
    route: "/encaissements",
    reponse: [
      $localize`Un règlement enregistré ne se modifie ni ne se supprime (loi anti-fraude) : une erreur se corrige en l'annulant, avec un motif. Ouvrez le règlement depuis **Trésorerie › Clients › Encaissements** :`,
      $localize`- **Corriger…** : saisissez le bon montant, la bonne date ou le bon client et le motif ; le règlement est **annulé et remplacé** par un nouveau, avec un nouveau numéro. Les deux restent dans la liste.`,
      $localize`- **Annuler…** : pour un règlement saisi par erreur ou en double ; il ne compte plus nulle part et les factures qu'il réglait redeviennent dues.`,
      $localize`- **Rejeter (impayé)…** : pour un chèque sans provision ou un prélèvement refusé ; le règlement compte jusqu'à la date du rejet.`,
      $localize`- Seule la **répartition sur les factures** se change directement (« Enregistrer la répartition »), même pour un chèque remis en banque.`,
      $localize`- Un remboursement fait par erreur s'annule de même, depuis **Trésorerie › Banque › Remboursements** (menu de la ligne, **Annuler…**).`,
    ].join("\n"),
    explicationNavigation: $localize`Cette liste montre les règlements reçus ; ouvrez-en un pour le corriger ou l'annuler.`,
  },
  {
    id: "conformite",
    motsCles: {
      fr: ["conformite", "anti-fraude", "antifraude", "loi anti-fraude", "journal scelle", "inalterabilite", "nf525", "certification", "attestation", "controle fiscal", "article 286", "operateur"], // i18n-ignorer
      "en-GB": ["compliance", "anti-fraud", "antifraud", "sealed log", "sealed journal", "tamper", "tampering", "nf525", "certification", "attestation", "tax inspection", "tax audit", "article 286", "operator name"],
      "es-ES": ["conformidad", "antifraude", "ley antifraude", "registro sellado", "diario sellado", "inalterabilidad", "nf525", "certificacion", "certificado", "inspeccion fiscal", "articulo 286", "nombre del operador"], // i18n-ignorer
    },
    titre: $localize`Conformité anti-fraude et journal scellé`,
    route: "/conformite",
    reponse: [
      $localize`La loi anti-fraude (article 286 du CGI) demande que les ventes et les encaissements ne puissent être ni modifiés ni supprimés sans trace :`,
      $localize`- Chaque facture, avoir, règlement, annulation, rejet et chaque réglage qui touche les montants est inscrit dans un **journal scellé** : chaîné, signé, avec l'opérateur et l'ordinateur.`,
      $localize`- **Aide › Conformité** montre le journal, les totaux depuis le début et l'état de la chaîne ; **Vérifier maintenant** compare aussi chaque pièce à ce qui a été scellé. C'est l'écran à montrer lors d'un contrôle.`,
      $localize`- Indiquez sur ce même écran le **nom de l'opérateur** de cet ordinateur.`,
      $localize`- Au moins une fois par exercice, générez l'**archive fiscale** (un fichier ZIP signé) et gardez-la six ans hors de cet ordinateur. Les **totaux d'une période** et le **rapport de vérification** s'impriment au même endroit.`,
      $localize`- **Horodatage chez un tiers** (facultatif, actif par défaut) : chaque mois et à chaque archive fiscale, l'empreinte du journal (aucune donnée de vente ni de client) part chez FreeTSA et OpenTimestamps, qui en prouvent la date. Il se coupe sur ce même écran.`,
      $localize`- **Attestation signée** imprime l'attestation de l'éditeur ; complétez et signez son volet 2, ou imprimez le **Volet 2 à signer**, déjà rempli, et joignez-le. Gardez l'ensemble pour un contrôle.`,
    ].join("\n"),
    explicationNavigation: $localize`Cet écran montre le journal scellé des ventes et des encaissements, et sa vérification.`,
  },
  {
    id: "relances",
    motsCles: {
      fr: ["relance", "relancer", "rappel", "mise en demeure", "penalite", "retard de paiement", "indemnite", "40 euros", "impaye", "client en retard"], // i18n-ignorer
      "en-GB": ["payment reminder", "reminder", "reminders", "chase", "chasing", "remind", "formal notice", "letter before action", "late payment", "late-paying", "overdue", "penalty", "penalties", "recovery fee", "40 euros", "late customer", "late payer", "dunning", "agreed date"],
      "es-ES": ["recordatorio de pago", "recordatorio", "recordatorios", "reclamar", "reclamacion", "reclamar el pago", "requerimiento de pago", "burofax", "intereses de demora", "penalizacion", "penalizaciones", "indemnizacion", "40 euros", "cliente moroso", "moroso", "morosos", "retraso en el pago", "pago atrasado", "con retraso", "fecha acordada"], // i18n-ignorer
    },
    titre: $localize`Relancer les clients en retard`,
    route: "/relances/a-faire",
    reponse: [
      $localize`anvaya propose les relances d'après le retard (**Préférences › Relances**) :`,
      $localize`- **Trésorerie › Clients › Relances à faire** liste chaque client dont une facture a atteint le délai d'un niveau : 1 **rappel**, 2 **relance** (pénalités de retard et indemnité de 40 € pour un professionnel), 3 **mise en demeure** (lettre recommandée).`,
      $localize`- Vérifiez le niveau et le canal (email, lettre, téléphone), regardez l'**aperçu**, puis **Faire les relances** : les emails partent, les lettres s'impriment ensemble.`,
      $localize`- Une facture **en litige** ou une **date convenue** se règle dans l'onglet « Règlements » de la facture (**Suivi…**) ; « Ne pas relancer ce client » dans l'onglet « Compte » de sa fiche.`,
    ].join("\n"),
    explicationNavigation: $localize`Cet écran liste les relances dues aujourd'hui.`,
  },
  {
    id: "releve",
    motsCles: {
      fr: ["releve", "releve de compte", "situation de compte", "balance agee", "debiteur", "debiteurs", "anciennete", "solde du client", "a une date passee"], // i18n-ignorer
      "en-GB": ["statement of account", "customer statement", "account statement", "statement", "account position", "aged balance", "aged debt", "aged debtors", "debtor", "debtors", "ageing", "aging", "owes me", "owe me", "owed me", "customer balance", "past date"],
      "es-ES": ["extracto de cuenta", "extracto", "estado de cuenta", "situacion de cuenta", "antiguedad de saldos", "deudores", "deudor", "saldo del cliente", "me debe", "me deben", "me debian", "fecha pasada"], // i18n-ignorer
    },
    titre: $localize`Relevé de compte, débiteurs et balance âgée`,
    route: "/releve-client",
    reponse: [
      $localize`Pour faire le point sur ce que vous doivent vos clients :`,
      $localize`- **Trésorerie › Clients › Relevé de compte** : choisissez le client, puis **Relevé de compte** (mouvements d'une période, avec le solde après chacun) ou **Situation de compte** (factures restant dues et crédits à une date). **Aperçu et impression** ou **Envoyer par email** (texte de l'email dans **Préférences › Relances**).`,
      $localize`- **Trésorerie › Clients › Débiteurs** : les clients qui doivent de l'argent, le plus échu d'abord, avec leur retard, leur délai moyen de paiement et leur dernière relance.`,
      $localize`- **Comptabilité › États › Balance âgée** : le reste dû par ancienneté du retard (non échu, 1 à 30 jours… plus de 90 jours). La date peut être passée : la situation est reconstituée à ce jour-là.`,
    ].join("\n"),
    explicationNavigation: $localize`Cet écran affiche le relevé ou la situation du compte d'un client.`,
  },
  {
    id: "remise_cheques",
    motsCles: {
      fr: ["remise de cheque", "remettre en banque", "bordereau", "deposer les cheques", "cheques a encaisser", "cheque impaye", "cheque rejete", "sans provision"], // i18n-ignorer
      "en-GB": ["cheque deposit", "deposit cheques", "deposit the cheques", "deposit my cheques", "pay in cheques", "paying in cheques", "paying-in slip", "paying in slip", "bank the cheques", "cheques to deposit", "bounced cheque", "returned cheque", "unpaid cheque", "rejected cheque", "post-dated", "postdated", "check deposit", "deposit slip", "bounced"],
      "es-ES": ["remesa de cheques", "remesa", "ingresar cheques", "ingresar los cheques", "ingresar mis cheques", "ingreso de cheques", "depositar cheques", "hoja de remesa", "cheque devuelto", "cheque impagado", "cheque rechazado", "cheque sin fondos", "cheque diferido", "cheque con fecha", "cheques en el banco", "mis cheques", "ingresar", "ingreso los cheques", "ingreso mis cheques"], // i18n-ignorer
    },
    titre: $localize`Remettre des chèques en banque`,
    route: "/remises-cheques/nouvelle",
    reponse: [
      $localize`Les chèques reçus attendent leur remise en banque :`,
      $localize`- **+ Nouveau › Remise de chèques** (ou **Trésorerie › Banque › Chèques reçus**, puis « Remettre en banque ») : choisissez la banque et la date, cochez les chèques (ceux à encaissement différé restent de côté jusqu'à leur date), puis **Créer le bordereau**.`,
      $localize`- Vérifiez le **Bordereau PDF**, puis **Valider la remise** : le bordereau est numéroté et ne change plus.`,
      $localize`- Un chèque **impayé** ? Ouvrez le règlement et cliquez sur **Rejeter (impayé)…** : les factures qu'il réglait redeviennent dues.`,
    ].join("\n"),
    explicationNavigation: $localize`Cet écran prépare le bordereau de remise des chèques reçus.`,
  },
  {
    id: "adresse_ban",
    motsCles: {
      fr: ["adresse", "autocompletion", "ban", "code postal", "ville", "chantier", "multi-adresse"], // i18n-ignorer
      "en-GB": ["address", "autocomplete", "auto-complete", "autocompletion", "address lookup", "address suggestions", "postcode", "postal code", "zip code", "town", "street", "site address", "national address"],
      "es-ES": ["direccion", "autocompletar", "autocompletado", "codigo postal", "poblacion", "localidad", "municipio", "calle", "direccion de la obra", "sugerencias de direcciones", "base adresse"], // i18n-ignorer
    },
    titre: $localize`Autocomplétion des adresses de France (BAN)`,
    route: "/clients/nouveau",
    reponse: [
      $localize`Sur tous les formulaires d'adresses (clients, fournisseurs, société, adresses secondaires) :`,
      $localize`- Commencez à taper la rue ou le numéro dans **Adresse** : anvaya interroge la **Base Adresse Nationale (IGN / BAN)** et propose les adresses exactes.`,
      $localize`- Un clic remplit automatiquement la rue, le **code postal** et la **ville**.`,
    ].join("\n"),
    explicationNavigation: $localize`Commencez à saisir une adresse française dans le champ Adresse pour voir les suggestions BAN apparaître.`,
  },
  {
    id: "client",
    motsCles: {
      fr: ["client", "creer un client", "nouveau client", "siret", "tva client", "particulier", "professionnel", "entreprise", "client etranger", "pays du client", "cui", "srl"], // i18n-ignorer
      "en-GB": ["customer", "new customer", "create a customer", "add a customer", "customer record", "client", "siret", "customer vat", "individual", "business customer", "trade customer", "private customer", "the siret", "siret number", "foreign customer", "customer country"],
      "es-ES": ["cliente", "nuevo cliente", "crear un cliente", "alta de cliente", "dar de alta un cliente", "ficha de cliente", "siret", "nif del cliente", "cif del cliente", "particular", "empresa", "cliente profesional", "el siret", "numero siret", "cliente extranjero", "pais del cliente"], // i18n-ignorer
    },
    titre: $localize`Créer un nouveau client`,
    route: "/clients/nouveau",
    reponse: [
      $localize`Pour créer un client, ouvrez **+ Nouveau › Client** (en haut du menu) :`,
      $localize`- Choisissez le type (**Particulier**, **Entreprise**, **Collectivité**, **Association**, **Copropriété**).`,
      $localize`- Renseignez le **SIRET** (indispensable pour le routage Factur-X / Super PDP \`0225:SIREN\` en B2B), l'adresse avec autocomplétion BAN et les conditions de paiement.`,
      $localize`- Client établi hors de France : choisissez son **pays d'établissement** (tapez « roum », « Romania » ou « RO ») ; le SIRET laisse alors place au **numéro d'identification** de son pays (CUI en Roumanie, KBO / BCE en Belgique…) et la forme juridique se saisit en toutes lettres (SRL, GmbH).`,
    ].join("\n"),
    explicationNavigation: $localize`Voici le formulaire Nouveau client : commencez par choisir le type de client puis sa raison sociale ou son nom.`,
  },
  {
    id: "fournisseur",
    motsCles: {
      fr: ["fournisseur", "creer un fournisseur", "nouveau fournisseur"], // i18n-ignorer
      "en-GB": ["supplier", "new supplier", "create a supplier", "add a supplier", "supplier record", "vendor"],
      "es-ES": ["proveedor", "nuevo proveedor", "crear un proveedor", "alta de proveedor", "dar de alta un proveedor", "ficha de proveedor", "acreedor"], // i18n-ignorer
    },
    titre: $localize`Créer un fournisseur`,
    route: "/fournisseurs/nouveau",
    reponse: $localize`Ouvrez **+ Nouveau › Fournisseur** pour enregistrer un fournisseur (raison sociale, SIRET, adresse BAN, compte 401 et contacts).`,
    explicationNavigation: $localize`Voici le formulaire de création d'un fournisseur.`,
  },
  {
    id: "commande_fournisseur",
    motsCles: {
      fr: ["commande fournisseur", "commandes fournisseurs", "commander aux fournisseurs", "commander", "fournitures", "demande de prix", "demander un prix", "bon de commande", "passer commande", "conditionnement"], // i18n-ignorer
      "en-GB": ["purchase order", "purchase orders", "order from suppliers", "order from a supplier", "order materials", "order the materials", "request for quote", "request a quote", "request for quotation", "rfq", "place an order", "buy materials", "materials", "pack size", "delivered straight", "to the site", "deliver to site"],
      "es-ES": ["pedido a proveedor", "pedidos a proveedores", "pedir a proveedores", "pedir a los proveedores", "pedir al proveedor", "hacer un pedido", "pedir material", "pedir los materiales", "solicitud de presupuesto", "pedir presupuesto", "orden de compra", "pedido de compra", "materiales", "unidad de embalaje", "pido los materiales", "materiales de un presupuesto", "pido material"], // i18n-ignorer
    },
    titre: $localize`Commander à un fournisseur`,
    route: "/commandes-fournisseurs",
    reponse: [
      $localize`Deux façons de commander :`,
      $localize`- Depuis un **devis accepté** ou une **commande client en cours** : **Commander aux fournisseurs…** propose les fournitures à commander (composants des ouvrages compris), le fournisseur principal de chaque article et la quantité arrondie à son conditionnement ; une commande en brouillon est créée par fournisseur, livrée à l'entreprise ou sur le chantier.`,
      $localize`- Directement : **Achats › Documents › Commandes fournisseurs › Nouvelle commande**, ou **Demandes de prix** pour consulter d'abord ; **Accepter et commander** transforme la réponse en commande.`,
      $localize`- Sur la commande : **Envoyer par email** (le PDF part au contact du fournisseur et la commande passe à *Envoyée*), ou **Marquer comme envoyée** si vous l'avez passée par téléphone.`,
    ].join("\n"),
    explicationNavigation: $localize`Achats › Documents › Commandes fournisseurs : vos commandes, du brouillon à la clôture.`,
  },
  {
    id: "reception",
    motsCles: {
      fr: ["reception", "receptionner", "recevoir", "a recevoir", "elements a recevoir", "livraison fournisseur", "bon de livraison fournisseur", "reliquat", "reste a recevoir", "commande en retard", "pas encore arrive"], // i18n-ignorer
      "en-GB": ["goods receipt", "goods received", "receive goods", "receive an order", "receive a purchase order", "receive the order", "receiving", "items to receive", "supplier delivery", "delivery note from the supplier", "partial delivery", "back order", "backorder", "not arrived", "delivered more", "late delivery", "receive a", "receive", "abandon", "rest of an order", "rest of the order", "remaining quantity"],
      "es-ES": ["recepcion", "recibir", "recibir el pedido", "recibir mercancia", "mercancia", "albaran de entrada", "albaran del proveedor", "pendiente de recibir", "entrega parcial", "pedido pendiente", "no ha llegado", "entrego mas", "recibo un pedido", "recibir un pedido", "recibo el pedido", "recibo un"], // i18n-ignorer
    },
    titre: $localize`Réceptionner une commande fournisseur`,
    route: "/elements-a-recevoir",
    reponse: [
      $localize`Quand la marchandise arrive :`,
      $localize`- Sur la commande envoyée, **Réceptionner** prépare une réception avec tout ce qui reste à recevoir : indiquez le **n° du bon de livraison** du fournisseur, corrigez les quantités vraiment arrivées (retirez une ligne si rien n'est venu), enregistrez, puis **Valider la réception**.`,
      $localize`- La commande passe à *Partiellement reçue* ou *Reçue* ; recevoir plus que commandé demande une confirmation.`,
      $localize`- **Achats › Documents › Éléments à recevoir** liste ce qui n'est pas encore arrivé, en retard d'abord une fois la date souhaitée passée. **Clôturer** une commande abandonne son reste.`,
    ].join("\n"),
    explicationNavigation: $localize`Achats › Documents › Éléments à recevoir : ce que vos fournisseurs doivent encore livrer.`,
  },
  {
    id: "facture_fournisseur",
    motsCles: {
      fr: ["facture fournisseur", "factures fournisseurs", "facture d'achat", "saisir une facture", "avoir fournisseur", "saisie rapide", "carburant", "joindre la facture", "scan", "doublon", "prix d'achat", "mettre a jour le prix"], // i18n-ignorer
      "en-GB": ["supplier invoice", "supplier invoices", "purchase invoice", "enter a bill", "record a bill", "supplier bill", "purchase bill", "fuel", "petrol", "diesel", "attach the invoice", "scan", "duplicate invoice", "duplicate number", "purchase price", "update the price", "update purchase price", "invoice several goods receipts", "invoice goods receipts", "invoice the goods receipts", "receipts together"],
      "es-ES": ["factura de proveedor", "facturas de proveedor", "factura de compra", "facturas de compra", "introducir una factura", "registrar una factura de compra", "gasto", "gastos", "combustible", "gasolina", "gasoil", "adjuntar la factura", "escanear", "factura duplicada", "precio de compra", "precios de compra", "actualizar el precio"], // i18n-ignorer
    },
    titre: $localize`Saisir une facture fournisseur`,
    route: "/factures-fournisseurs",
    reponse: [
      $localize`Pour saisir la facture d'un fournisseur :`,
      $localize`- Depuis ce qui est livré : cochez les réceptions dans **Achats › Documents › Réceptions** puis **Facturer la sélection**, ou **Facturer** sur la réception ou la commande (les prestations comprises).`,
      $localize`- Sans détail (carburant, téléphone, loyer) : **+ Nouveau › Facture fournisseur**, puis **Saisie rapide** : un montant HT par compte et par taux.`,
      $localize`- Indiquez le **numéro** et la **date** de la facture du fournisseur (l'échéance suit ses conditions), **joignez** son PDF ou une photo, puis **Enregistrer la facture** : elle reçoit son numéro FF…, ses comptes sont figés. Un même numéro chez le même fournisseur la même année est refusé (doublon).`,
      $localize`- Payée à un autre prix que celui connu : **Mettre à jour le prix d'achat** sur la facture enregistrée. Un retour ou une remise : **Créer un avoir**.`,
    ].join("\n"),
    explicationNavigation: $localize`Achats › Documents › Factures fournisseurs : vos factures d'achat, en brouillon ou enregistrées.`,
  },
  {
    id: "factures_recues",
    motsCles: {
      fr: ["factures recues", "facture recue", "recue par la plateforme", "recues par la plateforme", "facture electronique d'un fournisseur", "facture electronique du fournisseur", "mettre en litige", "en litige", "refuser la facture", "refuser une facture", "approuver", "paiement transmis", "fr:207", "fr:211", "motif de refus"], // i18n-ignorer
      "en-GB": ["received invoices", "received invoice", "invoice received", "invoices received", "received through the platform", "received via the platform", "incoming e-invoice", "incoming invoice", "supplier e-invoice", "dispute", "disputed", "decline the invoice", "decline an invoice", "reject the invoice", "approve", "payment notified", "notify payment", "let the supplier know", "tell the supplier", "reason for declining", "fr:207", "fr:211", "a received invoice", "the received invoice"],
      "es-ES": ["facturas recibidas", "factura recibida", "recibida por la plataforma", "recibidas por la plataforma", "factura electronica del proveedor", "factura electronica de un proveedor", "en litigio", "poner en litigio", "disputa", "rechazar la factura", "rechazar una factura", "aprobar", "pago transmitido", "comunicar el pago", "avisar al proveedor", "motivo de rechazo", "fr:207", "fr:211", "una factura recibida", "la factura recibida", "aviso al proveedor", "he pagado"], // i18n-ignorer
    },
    titre: $localize`Traiter les factures reçues`,
    route: "/factures-recues",
    reponse: [
      $localize`Les factures électroniques de vos fournisseurs arrivent dans **Achats › Documents › Factures reçues** (bouton **Actualiser**, ou d'elles-mêmes à l'ouverture des pages d'achat) :`,
      $localize`- Le fournisseur est reconnu par son SIREN ; sinon **Créer le fournisseur** ouvre sa fiche préremplie (nom, SIRET, TVA, adresse, IBAN).`,
      $localize`- **Enregistrer la facture d'achat** prépare une facture fournisseur en brouillon : lignes, TVA, numéro, dates, votre commande si elle est citée, le fichier reçu joint. Vérifiez-la puis **Enregistrer la facture**.`,
      $localize`- Répondez au fournisseur par la plateforme, rien ne part tout seul : **Approuver** ; **Mettre en litige…** (motif et commentaire) pour une erreur qui se corrige ; **Refuser…** (motif et commentaire, définitif : il doit émettre un avoir) ; **Paiement transmis** une fois la facture payée.`,
    ].join("\n"),
    explicationNavigation: $localize`Achats › Documents › Factures reçues : les factures de vos fournisseurs arrivées par la plateforme.`,
  },
  {
    id: "ecritures",
    motsCles: {
      fr: ["ecriture comptable", "ecritures comptables", "ecritures", "comptabilite", "journal des ventes", "tva sur encaissements", "tva en attente", "44574", "contre-passation", "debut de la comptabilite", "ecriture provisoire"], // i18n-ignorer
      "en-GB": ["journal entry", "journal entries", "accounting entries", "accounting entry", "bookkeeping", "accounting", "posting", "sales journal", "vat on receipts", "vat on services", "cash accounting", "pending vat", "44574", "reversal", "start of accounting", "provisional entry", "provisional journal entry", "no journal entry"],
      "es-ES": ["asiento", "asientos", "asiento contable", "asientos contables", "contabilidad", "contabilizacion", "diario de ventas", "iva de caja", "criterio de caja", "iva de los servicios", "iva pendiente", "44574", "extorno", "inicio de la contabilidad", "asiento provisional", "provisional"], // i18n-ignorer
    },
    titre: $localize`Écritures comptables`,
    route: "/ecritures",
    reponse: [
      $localize`anvaya tient vos écritures comptables d'après vos pièces :`,
      $localize`- Une facture ou un avoir émis, un règlement, une remise de chèques, un rejet, un remboursement, un écart de règlement, une facture ou un avoir fournisseur enregistré, un paiement fournisseur, une traite ou un virement SEPA a son écriture (journaux VE, HA, BQ, CA, OD), visible sur sa fiche et dans **Comptabilité › États › Écritures**.`,
      $localize`- Tant qu'elle n'est pas validée, une écriture est **provisoire** : elle suit sa pièce toute seule. Validée, elle ne change plus ; une correction donne une **contre-passation** et une nouvelle écriture.`,
      $localize`- La TVA des services attend l'encaissement en **44574** (44564 sur les achats, sauf fournisseur qui a opté pour les débits) ; une écriture de fin de mois la fait passer en 44571 (44566) pour ce qui est encaissé (payé). La TVA autoliquidée (Union européenne, sous-traitance) suit le taux de la catégorie comptable du fournisseur.`,
      $localize`- Le **début de la comptabilité dans anvaya** et les journaux se règlent dans **Préférences › Comptabilité** ; ce qui restait ouvert à ce jour (factures, avoirs, acomptes, factures fournisseurs) entre en **à-nouveaux** (journal AN). Une écriture impossible (compte manquant) est signalée en haut de la page.`,
    ].join("\n"),
    explicationNavigation: $localize`Comptabilité › États › Écritures : vos écritures comptables, tenues à jour d'après vos pièces.`,
  },
  {
    id: "saisie_ecriture",
    motsCles: {
      fr: ["saisir une ecriture", "saisir une ecriture comptable", "ecriture manuelle", "nouvelle ecriture", "operation diverse", "operations diverses", "saisie au kilometre", "frais bancaires", "ecriture d'od", "ecriture de salaire", "remboursement d'emprunt", "modifier une ecriture"], // i18n-ignorer
      "en-GB": ["journal entry", "enter a journal entry", "manual journal entry", "manual entry", "new journal entry", "create a journal entry", "add a journal entry", "miscellaneous entry", "miscellaneous journal", "general journal", "quick entry", "bank charges", "loan repayment", "payroll", "depreciation", "edit a journal entry", "balance a journal entry", "balance an entry", "account 411", "account 401", "411", "401", "control account", "mandatory on"],
      "es-ES": ["introducir un asiento", "registrar un asiento", "crear un asiento", "nuevo asiento", "asiento manual", "asiento de operaciones diversas", "operaciones diversas", "introduccion rapida", "gastos bancarios", "nomina", "nominas", "amortizacion", "prestamo", "modificar un asiento", "cuadrar un asiento", "cuadrar el asiento", "cuadro un asiento", "cuadrar"], // i18n-ignorer
    },
    titre: $localize`Saisir une écriture comptable`,
    route: "/ecritures/nouvelle",
    reponse: [
      $localize`Les factures, règlements, achats et paiements font leurs écritures eux-mêmes ; saisissez le reste (frais bancaires, emprunts, salaires, dotations, à-nouveaux) :`,
      $localize`- **+ Nouveau › Écriture comptable** : journal, date, pièce, libellé, puis une ligne par compte avec un débit ou un crédit. Le total s'équilibre sous vos yeux ; **Entrée** sur la dernière ligne en ajoute une avec le montant qui équilibre.`,
      $localize`- Sur un compte 41 (clients) ou 40 (fournisseurs), indiquez le client ou le fournisseur ; il est obligatoire sur un compte collectif (411, 401). Une telle écriture ne règle aucune facture dans anvaya : pour un règlement, passez par **+ Nouveau › Règlement reçu** ou un paiement fournisseur.`,
      $localize`- **Comptabilité › Saisie › Saisie au kilomètre** : un journal et un mois, puis les lignes à la suite au clavier (jour, pièce, compte, tiers, libellé, débit, crédit) ; les lignes de même jour et même pièce forment une écriture, tout s'enregistre en une fois.`,
      $localize`- Une écriture saisie se modifie ou se supprime depuis sa fiche tant qu'elle n'est pas validée ; on ne saisit rien avant le début de la comptabilité dans anvaya ni dans une période verrouillée.`,
    ].join("\n"),
    explicationNavigation: $localize`+ Nouveau › Écriture comptable, ou Comptabilité › Saisie › Saisie au kilomètre.`,
  },
  {
    id: "etats_comptables",
    motsCles: {
      fr: ["grand livre", "balance generale", "balance comptable", "balance des fournisseurs", "balance auxiliaire", "consultation de compte", "consulter un compte", "solde d'un compte", "solde du compte 512", "journal centralisateur", "journaux comptables", "imprimer le grand livre"], // i18n-ignorer
      "en-GB": ["general ledger", "ledger", "trial balance", "account enquiry", "account inquiry", "look up an account", "account balance", "account movements", "movements on", "summary journal", "print the ledger", "opening balance", "nominal ledger", "accounting reports"],
      "es-ES": ["libro mayor", "balance de sumas y saldos", "sumas y saldos", "balance de comprobacion", "consulta de cuenta", "consultar una cuenta", "movimientos de una cuenta", "movimientos de la cuenta", "saldo de una cuenta", "saldo de la cuenta", "diario centralizador", "libro diario", "diarios contables", "imprimir el mayor", "saldo de apertura", "informes contables"], // i18n-ignorer
    },
    titre: $localize`Grand livre, balance et journaux`,
    route: "/grand-livre",
    reponse: [
      $localize`Les états de la comptabilité se trouvent dans **Comptabilité › États** :`,
      $localize`- **Consultation de compte** : les mouvements d'un compte, d'un client ou d'un fournisseur sur une période, avec le solde ligne après ligne.`,
      $localize`- **Grand livre** : chaque compte d'une plage (ou chaque client, chaque fournisseur) avec son report, ses mouvements et son solde.`,
      $localize`- **Balance** : générale, clients ou fournisseurs ; solde d'ouverture, mouvements et solde de clôture de chaque compte, sous-totaux par classe.`,
      $localize`- **Journaux** : le total de chaque journal mois par mois (centralisateur) ; un double-clic montre le détail du mois.`,
      $localize`Chaque état s'imprime (**Aperçu et impression**) et s'exporte en Excel ou CSV ; la case **Écritures validées seulement** écarte les écritures provisoires. Les comptes de charges et de produits repartent de zéro au début de l'exercice.`,
    ].join("\n"),
    explicationNavigation: $localize`Comptabilité › États : consultation de compte, grand livre, balance, journaux.`,
  },
  {
    id: "lettrage",
    motsCles: {
      fr: ["lettrage", "lettrer", "delettrer", "lettrage partiel", "lettrer un compte", "rapprocher une facture et son reglement", "code de lettrage", "lettrage automatique"], // i18n-ignorer
      "en-GB": ["matching", "match", "unmatch", "partial matching", "matching code", "pair up", "open items", "clearing", "match a", "match an", "match the"],
      "es-ES": ["punteo", "puntear", "punteado", "despuntear", "punteo parcial", "codigo de punteo", "conciliar una cuenta", "casar apuntes", "casacion de partidas", "partidas abiertas", "punteada", "punteadas", "punteados"], // i18n-ignorer
    },
    titre: $localize`Lettrer les comptes`,
    route: "/lettrage",
    reponse: [
      $localize`Le lettrage rapproche sur un compte ce qui se solde (une facture et ses règlements) ; **Comptabilité › Contrôle › Lettrage** :`,
      $localize`- Les factures, avoirs, règlements, écarts et paiements fournisseurs se lettrent **tout seuls** d'après leurs affectations : code AA, AB…, en minuscules tant que le groupe ne se solde pas (lettrage partiel). Un tel lettrage se corrige par l'affectation de la pièce.`,
      $localize`- Pour le reste (écritures saisies, à-nouveaux), choisissez le compte et le client ou fournisseur, cochez les lignes puis **Lettrer** ; la sélection montre si elles se soldent. **Délettrer** défait un lettrage fait à la main.`,
      $localize`- **Lettrer par montant** lettre d'un coup les lignes non lettrées qui se soldent ensemble, ou une à une à montant égal (la référence de la pièce départage).`,
      $localize`Le lettrage reste possible sur une écriture validée ; la consultation de compte montre la colonne « Let. ».`,
    ].join("\n"),
    explicationNavigation: $localize`Comptabilité › Contrôle › Lettrage : rapprocher factures et règlements sur un compte.`,
  },
  {
    id: "validation_ecritures",
    motsCles: {
      fr: ["valider les ecritures", "validation des ecritures", "valider la comptabilite", "verrouiller la periode", "date de verrouillage", "numero definitif", "cloturer le mois", "concordance", "creer l'exercice suivant"], // i18n-ignorer
      "en-GB": ["validate journal entries", "validate the journal entries", "validate entries", "validation", "validate the accounts", "lock the period", "locking the period", "locked period", "lock date", "period lock", "final number", "close the month", "month-end close", "agree", "next financial year", "validated journal entry", "edit a validated", "validate", "account agree", "doesn t agree", "does not agree", "not agree"],
      "es-ES": ["validar los asientos", "validar asientos", "validacion de asientos", "validacion", "validar la contabilidad", "bloquear el periodo", "periodo bloqueado", "bloqueo del periodo", "fecha de bloqueo", "numero definitivo", "cerrar el mes", "cierre del mes", "no cuadra", "ejercicio siguiente", "asiento validado", "valido los asientos", "valido", "validar", "validado", "validados"], // i18n-ignorer
    },
    titre: $localize`Valider les écritures`,
    route: "/validation-ecritures",
    reponse: [
      $localize`Valider rend les écritures définitives, comme le demande l'administration fiscale ; **Comptabilité › Contrôle › Validation** :`,
      $localize`- Choisissez **Valider jusqu'au** (par défaut la fin du mois dernier) : la page montre les écritures à valider par journal, ce qui bloque (une écriture impossible à faire, compte manquant) et la **concordance** de chaque compte client et fournisseur avec ses factures non payées.`,
      $localize`- **Valider…** fait d'abord une sauvegarde, puis donne à chaque écriture un numéro définitif, continu par exercice dans l'ordre des dates ; elle ne change plus (une correction passe par une nouvelle écriture ou une contre-passation).`,
      $localize`- **Verrouiller la période** (coché par défaut) : plus rien ne peut être daté de ce jour ou avant ; une pièce en retard s'inscrit au premier jour ouvert. Le verrouillage ne recule jamais.`,
      $localize`- Les exercices, leurs écritures validées et **Créer l'exercice suivant** sont dans Préférences › Exercice. Restaurer une sauvegarde d'avant une validation est signalé.`,
    ].join("\n"),
    explicationNavigation: $localize`Comptabilité › Contrôle › Validation : rendre les écritures définitives et verrouiller la période.`,
  },
  {
    id: "rapprochement_bancaire",
    motsCles: {
      fr: ["rapprochement bancaire", "rapprocher", "releve bancaire", "releve de banque", "importer un releve", "ofx", "camt", "cfonb", "pointer", "pointage", "etat de rapprochement", "frais bancaires du releve"], // i18n-ignorer
      "en-GB": ["bank reconciliation", "reconcile", "reconciliation", "bank statement", "import a statement", "ofx", "camt", "cfonb", "qif", "reconciliation statement", "bank charges on the statement", "charges on the statement", "not reconciled", "tick off", "bank feed"],
      "es-ES": ["conciliacion bancaria", "conciliacion", "extracto bancario", "extracto del banco", "importar un extracto", "importar el extracto", "ofx", "camt", "cfonb", "norma 43", "cuaderno 43", "puntear el extracto", "punteo bancario", "estado de conciliacion", "gastos bancarios del extracto", "comisiones bancarias", "concilia"], // i18n-ignorer
    },
    titre: $localize`Rapprochement bancaire`,
    route: "/rapprochement",
    reponse: [
      $localize`Le rapprochement compare le relevé de la banque au compte 512 ; **Trésorerie › Banque › Rapprochement bancaire** :`,
      $localize`- Choisissez la banque, puis **Importer un relevé…** : OFX, CAMT.053, CFONB 120, ou CSV dont vous indiquez les colonnes une fois (retenues pour la banque). Le même fichier est refusé, les opérations déjà importées sont écartées, le relevé doit s'équilibrer.`,
      $localize`- Onglet **À pointer** : les opérations du relevé face aux écritures du compte. L'import pointe déjà ce qui se reconnaît (même montant et une référence commune, ou seuls de ce montant à quelques jours) ; cochez le reste des deux côtés puis **Pointer** (même total).`,
      $localize`- Sur une opération sans écriture : **Écriture…** pour des frais ou des agios (le compte est retenu pour ce libellé ; **Créer les écritures connues** les refait le mois suivant), **Encaissement…** ou **Paiement fournisseur…** ouvrent le formulaire prérempli, la facture citée cochée ; au retour l'opération se pointe.`,
      $localize`- **État de rapprochement** : solde de la banque, solde du compte, ce qui n'est pas pointé de part et d'autre, et l'écart (imprimable). Les écritures d'avant le premier relevé se pointent en une fois.`,
    ].join("\n"),
    explicationNavigation: $localize`Trésorerie › Banque › Rapprochement bancaire : importer les relevés et les pointer avec les écritures.`,
  },
  {
    id: "exports_comptables",
    motsCles: {
      fr: ["exporter pour le comptable", "export comptable", "fec", "fichier des ecritures comptables", "ebp", "sage", "quadratus", "cegid", "importer des ecritures", "import fec", "reprendre les soldes", "a-nouveaux du fec"], // i18n-ignorer
      "en-GB": ["export for the accountant", "for my accountant", "for the accountant", "accountant", "accounting export", "export the accounts", "the fec", "fec file", "a fec", "audit file", "sage export", "to sage", "xero", "quickbooks", "ebp", "quadratus", "cegid", "import journal entries", "import entries", "import of journal entries", "bring over the balances", "old software", "previous software", "undo an import"],
      "es-ES": ["exportar para el asesor", "para mi asesor", "para el asesor", "asesor", "asesoria", "gestor", "contable externo", "exportacion contable", "exportar la contabilidad", "el fec", "fichero fec", "archivo fec", "contaplus", "contasol", "holded", "a3con", "sage", "ebp", "quadratus", "cegid", "importar asientos", "importar los asientos", "importacion de asientos", "saldos iniciales", "traspasar los saldos", "programa anterior", "antiguo programa", "anular una importacion", "deshacer una importacion", "anulo una importacion", "importacion"], // i18n-ignorer
    },
    titre: $localize`Exporter pour le comptable`,
    route: "/exports-comptables",
    reponse: [
      $localize`Les échanges avec votre comptable sont dans **Comptabilité › Échanges › Exports et imports** :`,
      $localize`- **FEC de l'exercice** : le fichier des écritures comptables demandé par l'administration (nommé SIRENFECAAAAMMJJ.txt) ; il attend que toutes les écritures de l'exercice soient validées. Le **FEC provisoire** les prend toutes, celles pas encore validées numérotées P000001…`,
      $localize`- **EBP, Sage, Quadratus, Cegid** : les écritures validées d'une période (un journal ou tous), avec les comptes collectifs 411 et 401 ou les comptes auxiliaires des clients et fournisseurs ; **Nouvelles écritures seulement** n'envoie que ce qui n'est pas encore parti.`,
      $localize`- **Importer** : un FEC ou un tableau CSV ou Excel (Journal, Date, Pièce, Compte, Libellé, Débit, Crédit) ; choisissez le journal d'anvaya de chaque journal du fichier. Un FEC de l'exercice précédent peut aussi donner les **à-nouveaux** au début de la comptabilité. Un import pas encore validé s'annule depuis **Historique**.`,
    ].join("\n"),
    explicationNavigation: $localize`Comptabilité › Échanges › Exports et imports : FEC, fichiers pour le comptable, import d'écritures.`,
  },
  {
    id: "paiement_fournisseur",
    motsCles: {
      fr: ["payer un fournisseur", "payer les fournisseurs", "paiement fournisseur", "factures a payer", "factures fournisseurs a payer", "virement sepa", "fichier de virement", "pain.001", "cheque emis", "cheque debite", "traite", "lcr", "compte fournisseur", "ce que je dois"], // i18n-ignorer
      "en-GB": ["pay a supplier", "pay my suppliers", "pay the supplier", "pay suppliers", "supplier payment", "supplier payments", "invoices to pay", "bills to pay", "pay a bill", "pay bills", "sepa transfer", "sepa bank transfer", "sepa credit transfer", "transfer file", "pain.001", "issued cheque", "cheque debited", "bill of exchange", "lcr", "what i owe", "supplier account", "payment run", "batch payment", "pay several invoices", "pay invoices", "payment to a supplier", "deduct a credit note", "deduct", "from a payment"],
      "es-ES": ["pagar a un proveedor", "pagar a los proveedores", "pagar al proveedor", "pago a proveedor", "pago a proveedores", "pagos a proveedores", "facturas a pagar", "facturas pendientes de pago", "transferencia sepa", "fichero de transferencias", "remesa de transferencias", "pain.001", "cheque emitido", "cheque cargado", "letra de cambio", "pagare", "lcr", "lo que debo", "cuenta del proveedor", "pago varias facturas", "pagar varias facturas", "facturas de un proveedor"], // i18n-ignorer
    },
    titre: $localize`Payer un fournisseur`,
    route: "/factures-fournisseurs-a-payer",
    reponse: [
      $localize`Pour payer vos fournisseurs :`,
      $localize`- **Trésorerie › Fournisseurs › Factures fournisseurs à payer** liste ce qui reste dû, en retard d'abord. Cochez des factures d'un fournisseur puis **Payer la sélection…** : ses avoirs se déduisent d'abord, choisissez le moyen (chèque, virement, traite avec son échéance…) et enregistrez.`,
      $localize`- Plusieurs factures, même de fournisseurs différents : **Virement SEPA…**, la banque qui paie et la date d'exécution ; anvaya prépare un fichier pain.001 (**Enregistrer le fichier…**) à déposer sur l'espace de votre banque, puis **Marquer comme exporté**. Il faut l'IBAN du fournisseur et celui de votre banque.`,
      $localize`- Un chèque émis attend **Débité le…** (filtre « Chèques à débiter » des paiements). Un avoir remboursé par le fournisseur : **Remboursement reçu…** sur l'avoir.`,
      $localize`- L'onglet **Compte** de la fiche fournisseur donne ce que vous lui devez, à n'importe quelle date.`,
    ].join("\n"),
    explicationNavigation: $localize`Trésorerie › Fournisseurs › Factures fournisseurs à payer : ce que vous devez à vos fournisseurs.`,
  },
  {
    id: "devis",
    motsCles: {
      fr: ["devis", "creer un devis", "nouveau devis", "finaliser", "accepter"], // i18n-ignorer
      "en-GB": ["quote", "quotes", "quotation", "estimate", "new quote", "create a quote", "finalise", "finalize", "accept the quote", "accepted quote", "signed quote"],
      "es-ES": ["presupuesto", "presupuestos", "nuevo presupuesto", "crear un presupuesto", "hacer un presupuesto", "cotizacion", "oferta", "finalizar", "aceptar el presupuesto", "presupuesto aceptado", "presupuesto firmado"], // i18n-ignorer
    },
    titre: $localize`Créer un nouveau devis`,
    route: "/devis/nouveau",
    reponse: [
      $localize`Pour établir un devis :`,
      $localize`- Sélectionnez le **client**, saisissez l'objet et ajoutez vos lignes (articles, ouvrages, produits configurés, titres, sous-totaux).`,
      $localize`- Une fois prêt, cliquez sur **Finaliser** pour figer les mentions légales, puis **Accepter** dès le retour signé du client.`,
    ].join("\n"),
    explicationNavigation: $localize`Voici l'éditeur de devis : sélectionnez d'abord un client puis ajoutez vos lignes dans la grille.`,
  },
  {
    id: "article",
    motsCles: {
      fr: ["article", "ouvrage", "bibliotheque", "marge", "coefficient", "eco-contribution", "produit"], // i18n-ignorer
      "en-GB": ["item", "items", "composite item", "product", "library", "margin", "multiplier", "markup", "mark-up", "eco-contribution", "labour", "material", "bill of materials"],
      "es-ES": ["articulo", "articulos", "partida", "producto", "biblioteca", "margen", "coeficiente", "ecocontribucion", "eco-contribucion", "mano de obra", "material", "escandallo", "nuevo articulo", "crear un articulo"], // i18n-ignorer
    },
    titre: $localize`Créer un article ou un ouvrage`,
    route: "/bibliotheque/nouveau",
    reponse: [
      $localize`Ouvrez **+ Nouveau › Article** (ou **Bibliothèque › Articles**, bouton « Nouvel article ») :`,
      $localize`- Choisissez la nature : **Fourniture**, **Main-d'œuvre**, **Ouvrage** (jusqu'à 8 niveaux)…`,
      $localize`- Indiquez le prix d'achat HT et le prix de vente ou coefficient : la **marge** se recalcule en temps réel.`,
    ].join("\n"),
    explicationNavigation: $localize`Voici le formulaire Nouvel article avec calcul de marge en direct.`,
  },
  {
    id: "fabdis",
    motsCles: {
      fr: ["fab-dis", "fabdis", "catalogue", "tarif fournisseur", "importer", "excel", "csv"], // i18n-ignorer
      "en-GB": ["fab-dis", "fabdis", "supplier catalogue", "supplier catalog", "price file", "supplier price list", "import a catalogue", "import catalogue", "import a price list", "excel", "csv", "spreadsheet"],
      "es-ES": ["fab-dis", "fabdis", "catalogo de proveedor", "catalogo del proveedor", "tarifa de proveedor", "tarifa del proveedor", "importar un catalogo", "importar catalogo", "importar tarifas", "importar una tarifa", "excel", "csv", "hoja de calculo"], // i18n-ignorer
    },
    titre: $localize`Importer un catalogue fournisseur (FAB-DIS / Excel)`,
    route: "/catalogues-fournisseurs",
    reponse: [
      $localize`Dans **Bibliothèque › Catalogues fournisseurs** :`,
      $localize`- Créez ou ouvrez un catalogue puis cliquez sur **Importer un fichier** (\`.xlsx\`, \`.xls\` ou \`.csv\` jusqu'à 200 Mo, formats FAB-DIS 2.3 & 3.0 reconnus).`,
      $localize`- anvaya crée une sauvegarde automatique et affiche les articles/ouvrages impactés avant validation.`,
    ].join("\n"),
    explicationNavigation: $localize`Voici la liste des catalogues fournisseurs où vous pouvez lancer un import FAB-DIS / Excel.`,
  },
  {
    id: "configurateur",
    motsCles: {
      fr: ["configurateur", "configurable", "sur mesure", "fenetre", "menuiserie", "velo", "ordinateur", "compatibilite", "json"], // i18n-ignorer
      "en-GB": ["configurator", "configurable", "made to measure", "made-to-measure", "bespoke", "custom product", "timber window", "joinery", "bike", "computer", "custom pc", "compatibility", "json", "configuration model"],
      "es-ES": ["configurador", "configurable", "a medida", "sobre medida", "producto a medida", "ventana de madera", "carpinteria", "bicicleta", "ordenador", "pc a medida", "compatibilidad", "json", "modelo de configuracion"], // i18n-ignorer
    },
    titre: $localize`Utiliser le configurateur sur mesure`,
    route: "/configurateur",
    reponse: [
      $localize`Dans **Configurateur** :`,
      $localize`- Testez les modèles prêts à l'emploi (**Fenêtre bois sur mesure**, **PC assemblé**, **Vélo sur mesure**) ou créez vos propres modèles avec questions, règles de compatibilité, formules et grilles dimensionnelles.`,
      $localize`- Les modèles s'exportent et se partagent librement en **JSON**.`,
    ].join("\n"),
    explicationNavigation: $localize`Voici la liste des produits configurables sur mesure.`,
  },
  {
    id: "societe_mentions",
    motsCles: {
      fr: ["societe", "mention", "logo", "tva", "numerotation", "exercice", "franchise", "293 b", "rcs", "iban"], // i18n-ignorer
      "en-GB": ["company details", "my company", "company identity", "company name", "legal notices", "legal mentions", "logo", "letterhead", "vat number", "numbering", "financial year", "vat franchise", "293 b", "rcs", "iban", "registered office", "trading name"],
      "es-ES": ["datos de la empresa", "datos de mi empresa", "mi empresa", "identidad de la empresa", "razon social", "menciones legales", "logo", "logotipo", "membrete", "numero de iva", "numeracion", "ejercicio", "franquicia", "293 b", "rcs", "iban", "domicilio social", "nombre comercial"], // i18n-ignorer
    },
    titre: $localize`Régler l'identité de votre société`,
    route: "/parametres/societe",
    reponse: $localize`Dans **Paramètres › Préférences › Société**, renseignez votre raison sociale, **SIRET**, régime de TVA, adresse (BAN), immatriculation RCS/RM et logo : ces informations alimentent automatiquement les mentions légales et le fichier **Factur-X**.`,
    explicationNavigation: $localize`C'est dans Préférences › Société que vous configurez l'identité et les mentions légales de votre entreprise.`,
  },
  {
    id: "modeles_email",
    motsCles: {
      fr: ["modele d'email", "modele email", "variable", "signature"], // i18n-ignorer
      "en-GB": ["email template", "email templates", "template", "email text", "email wording", "email subject", "variable", "variables", "signature", "customise the email"],
      "es-ES": ["plantilla de correo", "plantillas de correo", "plantilla de email", "plantilla", "texto del correo", "asunto del correo", "variable", "variables", "firma", "firma del correo", "firma de los correos", "la firma"], // i18n-ignorer
    },
    titre: $localize`Personnaliser les modèles d'email`,
    route: "/structure/modeles-email",
    reponse: $localize`Dans **Paramètres › Modèles d'email**, personnalisez l'objet et le texte par type de document (devis, commande, facture, avoir) à l'aide de variables automatiques (\`{numero}\`, \`{client}\`, \`{ttc}\`, \`{echeance}\`…).`,
    explicationNavigation: $localize`Voici l'écran de gestion des modèles d'email.`,
  },
  {
    id: "modeles_impression",
    motsCles: {
      fr: ["modele d'impression", "modele impression", "mise en page", "pdf", "couleur", "logo", "label", "rge", "colonne"], // i18n-ignorer
      "en-GB": ["print template", "print templates", "pdf layout", "layout", "pdf", "colour", "color", "logo", "label", "rge label", "qualibat", "column", "columns", "house style", "font size", "margins", "look of the pdf", "appearance"],
      "es-ES": ["plantilla de impresion", "plantillas de impresion", "diseno del pdf", "diseno", "maquetacion", "pdf", "color", "colores", "logo", "etiqueta", "sello rge", "qualibat", "columna", "columnas", "estilo corporativo", "tamano de letra", "margenes", "aspecto"], // i18n-ignorer
    },
    titre: $localize`Personnaliser l'apparence des PDF`,
    route: "/structure/modeles-impression",
    reponse: $localize`Dans **Paramètres › Modèles d'impression**, réglez la **charte** de tous vos PDF (couleur, texte et labels RGE ou Qualibat en bas de page) et des **modèles** de mise en page : logo, fenêtre de l'enveloppe, style du tableau, colonnes et leurs titres, taille du texte, marges. L'aperçu se met à jour à chaque changement. Cochez un type de document sous « Modèle par défaut de » ; un client, un fournisseur ou un document peut en choisir un autre sur sa fiche. Les mentions obligatoires restent toujours imprimées, et une facture émise garde son PDF d'origine.`,
    explicationNavigation: $localize`Voici l'éditeur des modèles d'impression, avec son aperçu en direct.`,
  },
  {
    id: "formules",
    motsCles: {
      fr: ["formule", "calcul", "expression", "arrondi"], // i18n-ignorer
      "en-GB": ["formula", "formulas", "calculation", "expression", "rounding", "round up", "function", "operators"],
      "es-ES": ["formula", "formulas", "calculo", "calcular", "expresion", "redondeo", "redondear", "funcion", "funciones", "operadores"],
    },
    titre: $localize`Documentation des formules de calcul`,
    route: "/aide/formules",
    reponse: $localize`Ouvrez **Aide › Formules de calcul** pour consulter toutes les fonctions, opérateurs et variables disponibles dans les ouvrages, règles de prix et le configurateur.`,
    explicationNavigation: $localize`Voici l'aide intégrée sur les formules de calcul d'anvaya.`,
  },
];

/** Mots d'une question qui demande pourquoi l'écran bloque, par langue. */
const MOTS_DIAGNOSTIC: MotsParLangue = {
  fr: ["bloque", "erreur", "alerte", "pourquoi", "probleme", "marche pas", "valide pas", "invalide", "manque"], // i18n-ignorer
  "en-GB": ["blocked", "block", "stuck", "error", "warning", "alert", "why", "problem", "not working", "doesn t work", "won t", "can t", "cannot", "invalid", "missing", "wrong"],
  "es-ES": ["se bloquea", "me bloquea", "bloqueado", "bloqueada", "error", "alerta", "aviso", "por que", "porque", "problema", "no funciona", "no me deja", "no valida", "invalido", "falta", "incorrecto"], // i18n-ignorer
};

/** Mots d'une question qui demande où se trouve un écran, ou comment l'ouvrir ou y créer quelque chose. */
const MOTS_LIEU: MotsParLangue = {
  fr: ["ou", "trouver", "trouve", "ouvrir", "aller", "acceder", "menu", "ecran", "afficher", "voir", "creer", "cree", "nouveau", "nouvelle", "ajouter"],
  "en-GB": ["where", "find", "open", "go to", "access", "menu", "screen", "show", "see", "view", "create", "new", "add"], // i18n-ignorer
  "es-ES": ["donde", "encontrar", "encuentro", "encuentra", "abrir", "ir a", "acceder", "menu", "pantalla", "mostrar", "ver", "crear", "nuevo", "nueva", "anadir", "agregar"],
};

/** Réponse « c'est dans … » : montre l'entrée du menu, puis ouvre l'écran. */
function reponseEcran(e: EcranCarte, ecran: EtatEcran): ReponseClippy {
  const ici = (ecran.route || "").split("?")[0] === e.route;
  const actions: ActionAgent[] = [
    {
      type: "montrer",
      titre: e.chemin,
      explication: e.creation
        ? $localize`Dans le menu, cliquez sur **+ Nouveau** puis sur **${e.libelle}:libelle:**.`
        : $localize`Dans le menu, l'écran **${e.libelle}:libelle:** se trouve ici : **${e.chemin}:chemin:**.`,
      route: e.route,
    },
  ];
  if (!ici) {
    actions.push({
      type: "naviguer",
      titre: $localize`Ouvrir ${e.libelle}:libelle:`,
      explication: $localize`Voici l'écran **${e.libelle}:libelle:**.`,
      route: e.route,
    });
  }
  let reponse: string;
  if (e.creation) reponse = $localize`Pour cela : **${e.chemin}:chemin:** (le bouton en haut du menu), ou le bouton « Nouveau » de la liste.`;
  else if (ici) reponse = $localize`C'est dans **${e.chemin}:chemin:**. Vous y êtes.`;
  else reponse = $localize`C'est dans **${e.chemin}:chemin:**.`;
  return {
    reponse,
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
 * Le guide dont les mots-clés (de `langue`, ou du français s'il n'en a pas dans cette langue)
 * correspondent le mieux à la question normalisée, ou `null`.
 */
export function meilleurGuide(q: string, langue: Langue = langueCourante()): GuideLocal | null {
  let meilleur: GuideLocal | null = null;
  let meilleurScore = 0;

  for (const guide of GUIDES_LOCAUX) {
    let score = 0;
    for (const kw of motsDeLaLangue(guide.motsCles, langue)) {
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
  return meilleur;
}

/**
 * Répond localement sans appel réseau ni clé API Gemini :
 * - diagnostique les erreurs actuellement visibles sur l'écran et surligne les champs invalides ;
 * - sinon identifie le meilleur guide métier et renvoie un plan de navigation sûr exécutable.
 *
 * Les mots de la question sont comparés à ceux de `langue` (la langue de l'interface), ou à
 * ceux du français tant que cette langue n'en a pas (`motsDeLaLangue`).
 */
export function repondreHorsLigne(question: string, ecran: EtatEcran, langue: Langue = langueCourante()): ReponseClippy {
  const q = normaliserTexte(question);

  // 1. Diagnostic local des erreurs visibles sur l'écran
  const demandeDiag = motsDeLaLangue(MOTS_DIAGNOSTIC, langue).some((m) => q.includes(m));
  if (demandeDiag && ecran.erreursVisibles.length > 0) {
    const champsInvalides = ecran.elements.filter((e) => e.invalide).slice(0, 4);
    const actions: ActionAgent[] = champsInvalides.map((c) => ({
      type: "surligner",
      titre: $localize`Corriger : ${c.libelle}:champ:`,
      explication: $localize`Ce champ est signalé en erreur sur cet écran. Vérifiez sa saisie avant d'enregistrer.`,
      refId: c.refId,
    }));
    const liste = ecran.erreursVisibles.map((err) => `- ${err}`).join("\n");
    const suite = actions.length
      ? $localize`Je surligne les champs concernés pour vous aider à les corriger.`
      : $localize`Corrigez les points ci-dessus puis relancez votre action.`;
    return {
      reponse: [$localize`Voici les alertes détectées directement sur cet écran (**mode hors-ligne**) :`, liste, "", suite].join("\n"),
      plan: actions.length
        ? { titre: $localize`Champs à corriger`, actions, continuerApres: false }
        : null,
    };
  }

  // 2. « Où se trouve… ? », « Comment créer… ? » : l'écran du menu le plus proche.
  const ecranMenu = chercherEcran(question, langue);
  if (ecranMenu && motifDesMots(motsDeLaLangue(MOTS_LIEU, langue)).test(normaliser(question))) {
    return reponseEcran(ecranMenu, ecran);
  }

  // 3. Recherche du meilleur guide métier par score de mots-clés
  const meilleur = meilleurGuide(q, langue);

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
    reponse: [
      $localize`Je fonctionne actuellement en **mode hors-ligne** (sans clé API Gemini).`,
      $localize`Je peux déjà vous guider directement vers les écrans clés :`,
      $localize`- **Super PDP / Factur-X**, **facture d'acompte**, **situation de travaux**, **avoir**`,
      $localize`- **Outlook (Graph API) / SMTP**, **sauvegarde Google Drive**, **autocomplétion d'adresse BAN**`,
      $localize`- **Client**, **devis**, **article / ouvrage**, **import FAB-DIS**, **configurateur**`,
      "",
      $localize`Pour des démonstrations interactives pas à pas et le pré-remplissage intelligent, ajoutez une clé API Gemini dans **Préférences › Assistant (Clippy)**.`,
    ].join("\n"),
    plan: null,
  };
}
