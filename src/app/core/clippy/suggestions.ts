/** Suggestions rapides adaptées dynamiquement à l'écran actuellement affiché dans anvaya. */

export function suggestionsPourRoute(url: string): string[] {
  const route = (url || "/tableau").split("?")[0].split("#")[0];

  if (route.startsWith("/factures-recues")) {
    return [
      "Comment enregistrer une facture reçue en facture d'achat ?",
      "Comment créer le fournisseur d'une facture reçue ?",
      "Faut-il refuser la facture ou la mettre en litige ?",
      "Comment signaler au fournisseur que j'ai payé ?",
    ];
  }

  if (route.startsWith("/factures-fournisseurs-a-payer") || route.startsWith("/paiements-fournisseurs") || route.startsWith("/virements-sepa")) {
    return [
      "Comment payer plusieurs factures d'un fournisseur ?",
      "Comment préparer un virement SEPA ?",
      "Comment déduire un avoir d'un paiement ?",
      "Que faire quand un chèque émis est débité ?",
    ];
  }

  // Avant les factures et avoirs de vente : « /factures-fournisseurs » commence pareil.
  if (route.startsWith("/factures-fournisseurs") || route.startsWith("/avoirs-fournisseurs")) {
    return [
      "Comment saisir une facture fournisseur ?",
      "Comment facturer plusieurs réceptions ensemble ?",
      "Comment saisir une facture de carburant sans détail ?",
      "Comment mettre à jour mes prix d'achat ?",
    ];
  }

  if (/^\/(factures|avoirs)\/\d+/.test(route)) {
    return [
      "Comment enregistrer le règlement de cette facture ?",
      "Comment envoyer ce document via Super PDP ?",
      "Comment vérifier l'annuaire et valider le Factur-X ?",
      "Comment créer un avoir sur cette facture ?",
    ];
  }

  if (route.startsWith("/factures-a-transmettre")) {
    return [
      "Comment transmettre plusieurs factures à la plateforme ?",
      "Que faire d'une facture refusée par le client ?",
      "Que faire d'une facture rejetée par la plateforme ?",
      "Comment actualiser les statuts de mes factures ?",
    ];
  }

  if (route.startsWith("/exports-comptables")) {
    return [
      "Comment produire le FEC de l'exercice ?",
      "Quel format choisir pour mon comptable ?",
      "Comment reprendre les soldes de mon ancien logiciel ?",
      "Comment annuler un import d'écritures ?",
    ];
  }

  if (route.startsWith("/rapprochement")) {
    return [
      "Comment importer un relevé bancaire ?",
      "Pourquoi une opération ne s'est-elle pas pointée toute seule ?",
      "Comment comptabiliser les frais bancaires du relevé ?",
      "Que veut dire l'écart de l'état de rapprochement ?",
    ];
  }

  if (route.startsWith("/lettrage")) {
    return [
      "Pourquoi une facture est-elle déjà lettrée ?",
      "Que veut dire un code de lettrage en minuscules ?",
      "Comment lettrer une écriture saisie avec une facture ?",
      "Comment délettrer ?",
    ];
  }

  if (route.startsWith("/validation-ecritures")) {
    return [
      "Que se passe-t-il quand je valide les écritures ?",
      "Pourquoi un compte client ne concorde-t-il pas ?",
      "Puis-je modifier une écriture validée ?",
      "Que veut dire verrouiller la période ?",
    ];
  }

  if (route.startsWith("/ecritures/nouvelle") || route.startsWith("/ecritures/saisie") || /^\/ecritures\/\d+\/modifier/.test(route)) {
    return [
      "Comment saisir une écriture d'opérations diverses ?",
      "Pourquoi le client est-il obligatoire sur le compte 411 ?",
      "Comment fonctionne la saisie au kilomètre ?",
      "Comment équilibrer une écriture ?",
    ];
  }

  if (
    route.startsWith("/consultation-compte") ||
    route.startsWith("/grand-livre") ||
    route === "/balance" ||
    route.startsWith("/balance?") ||
    route.startsWith("/journaux-comptables")
  ) {
    return [
      "Comment lire le grand livre ?",
      "Pourquoi le solde d'ouverture des charges est-il à zéro ?",
      "Comment voir les mouvements d'un compte client ?",
      "Comment exporter la balance pour mon comptable ?",
    ];
  }

  if (route.startsWith("/ecritures")) {
    return [
      "D'où viennent les écritures comptables ?",
      "Pourquoi la TVA des services passe-t-elle par 44574 ?",
      "Que veut dire une écriture provisoire ?",
      "Pourquoi une facture n'a-t-elle pas d'écriture ?",
    ];
  }

  if (route.startsWith("/e-reporting")) {
    return [
      "Qu'est-ce que je dois déclarer en e-reporting ?",
      "Pourquoi un paiement est-il en attente ?",
      "Quelles sont mes dates limites de déclaration ?",
      "Que faire d'un chèque rejeté après sa déclaration ?",
    ];
  }

  if (route.startsWith("/relances")) {
    return [
      "Comment relancer un client en retard ?",
      "Comment sont calculées les pénalités de retard ?",
      "Comment imprimer toutes les lettres de relance ?",
      "Comment arrêter les relances d'un client ?",
    ];
  }

  if (route.startsWith("/cheques") || route.startsWith("/remises-cheques")) {
    return [
      "Comment remettre mes chèques en banque ?",
      "Comment imprimer le bordereau de remise ?",
      "Que faire d'un chèque à encaissement différé ?",
      "Que faire d'un chèque impayé ?",
    ];
  }

  if (route.startsWith("/releve-client") || route.startsWith("/debiteurs") || route.startsWith("/balance-agee")) {
    return [
      "Comment envoyer un relevé de compte à un client ?",
      "Quelle différence entre relevé et situation de compte ?",
      "Comment voir ce que me devaient mes clients à une date passée ?",
      "Comment lire la balance âgée ?",
    ];
  }

  if (route.startsWith("/remboursements")) {
    return [
      "Comment rembourser un avoir à un client ?",
      "Comment rendre un trop-perçu ?",
      "Comment imputer un avoir sur une autre facture ?",
      "Où voir les crédits de mes clients ?",
    ];
  }

  if (route.startsWith("/encaissements") || route.startsWith("/factures-non-payees")) {
    return [
      "Comment enregistrer un règlement qui couvre plusieurs factures ?",
      "Que faire d'un client qui a payé quelques centimes de moins ?",
      "Comment enregistrer un acompte reçu avant la facture ?",
      "Où voir ce qu'un client me doit encore ?",
    ];
  }

  if (route.startsWith("/factures") || route.startsWith("/avoirs")) {
    return [
      "Montre-moi comment faire une facture d'acompte",
      "Comment facturer une situation de travaux ?",
      "Comment envoyer une facture émise vers Super PDP ?",
      "Où configurer ma plateforme Super PDP ?",
    ];
  }

  // Avant « /commandes » : « /commandes-fournisseurs » commence pareil.
  if (route.startsWith("/receptions") || route.startsWith("/elements-a-recevoir")) {
    return [
      "Comment réceptionner une commande fournisseur ?",
      "Que faire d'une livraison partielle ?",
      "Le fournisseur a livré plus que commandé, que faire ?",
      "Comment abandonner le reste d'une commande ?",
    ];
  }

  if (route.startsWith("/commandes-fournisseurs") || route.startsWith("/demandes-prix")) {
    return [
      "Comment commander les fournitures d'un devis aux fournisseurs ?",
      "Comment envoyer une commande fournisseur par email ?",
      "Comment transformer une demande de prix en commande ?",
      "Comment livrer une commande directement sur le chantier ?",
    ];
  }

  if (/^\/(devis|commandes)\/\d+/.test(route)) {
    return [
      "Montre-moi comment faire une facture d'acompte",
      "Comment facturer une situation de travaux ?",
      "Comment commander les fournitures aux fournisseurs ?",
      "Comment envoyer ce document par email ?",
    ];
  }

  if (route.startsWith("/devis") || route.startsWith("/commandes") || route.startsWith("/bons-livraison")) {
    return [
      "Montre-moi comment créer un devis",
      "Montre-moi comment faire une facture d'acompte",
      "Comment suivre les quantités restant à livrer ?",
      "Comment configurer l'échéancier d'une commande ?",
    ];
  }

  if (route.startsWith("/clients") || route.startsWith("/fournisseurs") || route.startsWith("/contacts")) {
    return [
      "Montre-moi comment créer un client professionnel",
      "Comment fonctionne l'autocomplétion des adresses de France ?",
      "Comment ajouter une adresse de chantier différente ?",
      "Pourquoi le SIRET est-il important pour Factur-X / PDP ?",
    ];
  }

  if (route.startsWith("/parametres/pdp")) {
    return [
      "Comment obtenir mon Client ID et Client Secret Super PDP ?",
      "Quelle différence entre Bac à sable et Production ?",
      "Pourquoi mon SIREN diffère-t-il en bac à sable ?",
      "Comment envoyer ensuite une facture au PDP ?",
    ];
  }

  if (route.startsWith("/parametres/email")) {
    return [
      "Comment connecter Outlook / Microsoft 365 (Graph API) ?",
      "Comment configurer un serveur SMTP classique ?",
      "Où personnaliser mes modèles d'email ?",
      "Où sont stockés mes mots de passe et jetons ?",
    ];
  }

  if (route.startsWith("/sauvegarde")) {
    return [
      "Comment activer la sauvegarde sur Google Drive ?",
      "Comment restaurer une sauvegarde locale ou Drive ?",
      "Mes secrets SMTP, Outlook et Super PDP sont-ils dans la sauvegarde ?",
      "Comment faire une copie manuelle sur clé USB ?",
    ];
  }

  if (route.startsWith("/societes")) {
    return [
      "Comment passer d'une société à l'autre ?",
      "Comment créer une société avec mon catalogue ?",
      "Que partagent mes sociétés ?",
      "Comment reprendre une société venue d'un autre ordinateur ?",
    ];
  }

  if (route.startsWith("/bibliotheque") || route.startsWith("/catalogues-fournisseurs") || route.startsWith("/tarifs")) {
    return [
      "Montre-moi comment créer un article",
      "Comment créer un ouvrage composé avec marge ?",
      "Où importer un catalogue fournisseur FAB-DIS ?",
      "Comment fonctionnent les barèmes dégressifs ?",
    ];
  }

  if (route.startsWith("/configurateur")) {
    return [
      "Comment tester un produit configurable sur mesure ?",
      "Comment créer un nouveau modèle de configurateur ?",
      "Comment ajouter une règle de compatibilité ?",
      "Comment exporter ou partager un modèle en JSON ?",
    ];
  }

  return [
    "Montre-moi comment créer un article",
    "Montre-moi comment faire une facture d'acompte",
    "Comment envoyer une facture vers Super PDP ?",
    "Comment activer la sauvegarde Google Drive ?",
  ];
}
