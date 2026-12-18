/** Suggestions rapides adaptées dynamiquement à l'écran actuellement affiché dans anvaya. */

export function suggestionsPourRoute(url: string): string[] {
  const route = (url || "/tableau").split("?")[0].split("#")[0];

  if (route.startsWith("/factures-recues")) {
    return [
      $localize`Comment enregistrer une facture reçue en facture d'achat ?`,
      $localize`Comment créer le fournisseur d'une facture reçue ?`,
      $localize`Faut-il refuser la facture ou la mettre en litige ?`,
      $localize`Comment signaler au fournisseur que j'ai payé ?`,
    ];
  }

  if (route.startsWith("/factures-fournisseurs-a-payer") || route.startsWith("/paiements-fournisseurs") || route.startsWith("/virements-sepa")) {
    return [
      $localize`Comment payer plusieurs factures d'un fournisseur ?`,
      $localize`Comment préparer un virement SEPA ?`,
      $localize`Comment déduire un avoir d'un paiement ?`,
      $localize`Que faire quand un chèque émis est débité ?`,
    ];
  }

  // Avant les factures et avoirs de vente : « /factures-fournisseurs » commence pareil.
  if (route.startsWith("/factures-fournisseurs") || route.startsWith("/avoirs-fournisseurs")) {
    return [
      $localize`Comment saisir une facture fournisseur ?`,
      $localize`Comment facturer plusieurs réceptions ensemble ?`,
      $localize`Comment saisir une facture de carburant sans détail ?`,
      $localize`Comment mettre à jour mes prix d'achat ?`,
    ];
  }

  if (/^\/(factures|avoirs)\/\d+/.test(route)) {
    return [
      $localize`Comment enregistrer le règlement de cette facture ?`,
      $localize`Comment envoyer ce document via Super PDP ?`,
      $localize`Comment vérifier l'annuaire et valider le Factur-X ?`,
      $localize`Comment créer un avoir sur cette facture ?`,
    ];
  }

  if (route.startsWith("/factures-a-transmettre")) {
    return [
      $localize`Comment transmettre plusieurs factures à la plateforme ?`,
      $localize`Que faire d'une facture refusée par le client ?`,
      $localize`Que faire d'une facture rejetée par la plateforme ?`,
      $localize`Comment actualiser les statuts de mes factures ?`,
    ];
  }

  if (route.startsWith("/exports-comptables")) {
    return [
      $localize`Comment produire le FEC de l'exercice ?`,
      $localize`Quel format choisir pour mon comptable ?`,
      $localize`Comment reprendre les soldes de mon ancien logiciel ?`,
      $localize`Comment annuler un import d'écritures ?`,
    ];
  }

  if (route.startsWith("/rapprochement")) {
    return [
      $localize`Comment importer un relevé bancaire ?`,
      $localize`Pourquoi une opération ne s'est-elle pas pointée toute seule ?`,
      $localize`Comment comptabiliser les frais bancaires du relevé ?`,
      $localize`Que veut dire l'écart de l'état de rapprochement ?`,
    ];
  }

  if (route.startsWith("/lettrage")) {
    return [
      $localize`Pourquoi une facture est-elle déjà lettrée ?`,
      $localize`Que veut dire un code de lettrage en minuscules ?`,
      $localize`Comment lettrer une écriture saisie avec une facture ?`,
      $localize`Comment délettrer ?`,
    ];
  }

  if (route.startsWith("/validation-ecritures")) {
    return [
      $localize`Que se passe-t-il quand je valide les écritures ?`,
      $localize`Pourquoi un compte client ne concorde-t-il pas ?`,
      $localize`Puis-je modifier une écriture validée ?`,
      $localize`Que veut dire verrouiller la période ?`,
    ];
  }

  if (route.startsWith("/ecritures/nouvelle") || route.startsWith("/ecritures/saisie") || /^\/ecritures\/\d+\/modifier/.test(route)) {
    return [
      $localize`Comment saisir une écriture d'opérations diverses ?`,
      $localize`Pourquoi le client est-il obligatoire sur le compte 411 ?`,
      $localize`Comment fonctionne la saisie au kilomètre ?`,
      $localize`Comment équilibrer une écriture ?`,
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
      $localize`Comment lire le grand livre ?`,
      $localize`Pourquoi le solde d'ouverture des charges est-il à zéro ?`,
      $localize`Comment voir les mouvements d'un compte client ?`,
      $localize`Comment exporter la balance pour mon comptable ?`,
    ];
  }

  if (route.startsWith("/ecritures")) {
    return [
      $localize`D'où viennent les écritures comptables ?`,
      $localize`Pourquoi la TVA des services passe-t-elle par 44574 ?`,
      $localize`Que veut dire une écriture provisoire ?`,
      $localize`Pourquoi une facture n'a-t-elle pas d'écriture ?`,
    ];
  }

  if (route.startsWith("/e-reporting")) {
    return [
      $localize`Qu'est-ce que je dois déclarer en e-reporting ?`,
      $localize`Pourquoi un paiement est-il en attente ?`,
      $localize`Quelles sont mes dates limites de déclaration ?`,
      $localize`Que faire d'un chèque rejeté après sa déclaration ?`,
    ];
  }

  if (route.startsWith("/relances")) {
    return [
      $localize`Comment relancer un client en retard ?`,
      $localize`Comment sont calculées les pénalités de retard ?`,
      $localize`Comment imprimer toutes les lettres de relance ?`,
      $localize`Comment arrêter les relances d'un client ?`,
    ];
  }

  if (route.startsWith("/cheques") || route.startsWith("/remises-cheques")) {
    return [
      $localize`Comment remettre mes chèques en banque ?`,
      $localize`Comment imprimer le bordereau de remise ?`,
      $localize`Que faire d'un chèque à encaissement différé ?`,
      $localize`Que faire d'un chèque impayé ?`,
    ];
  }

  if (route.startsWith("/releve-client") || route.startsWith("/debiteurs") || route.startsWith("/balance-agee")) {
    return [
      $localize`Comment envoyer un relevé de compte à un client ?`,
      $localize`Quelle différence entre relevé et situation de compte ?`,
      $localize`Comment voir ce que me devaient mes clients à une date passée ?`,
      $localize`Comment lire la balance âgée ?`,
    ];
  }

  if (route.startsWith("/remboursements")) {
    return [
      $localize`Comment rembourser un avoir à un client ?`,
      $localize`Comment rendre un trop-perçu ?`,
      $localize`Comment imputer un avoir sur une autre facture ?`,
      $localize`Où voir les crédits de mes clients ?`,
    ];
  }

  if (route.startsWith("/encaissements") || route.startsWith("/factures-non-payees")) {
    return [
      $localize`Comment enregistrer un règlement qui couvre plusieurs factures ?`,
      $localize`Que faire d'un client qui a payé quelques centimes de moins ?`,
      $localize`Comment enregistrer un acompte reçu avant la facture ?`,
      $localize`Où voir ce qu'un client me doit encore ?`,
    ];
  }

  if (route.startsWith("/factures") || route.startsWith("/avoirs")) {
    return [
      $localize`Montre-moi comment faire une facture d'acompte`,
      $localize`Comment facturer une situation de travaux ?`,
      $localize`Comment envoyer une facture émise vers Super PDP ?`,
      $localize`Où configurer ma plateforme Super PDP ?`,
    ];
  }

  // Avant « /commandes » : « /commandes-fournisseurs » commence pareil.
  if (route.startsWith("/receptions") || route.startsWith("/elements-a-recevoir")) {
    return [
      $localize`Comment réceptionner une commande fournisseur ?`,
      $localize`Que faire d'une livraison partielle ?`,
      $localize`Le fournisseur a livré plus que commandé, que faire ?`,
      $localize`Comment abandonner le reste d'une commande ?`,
    ];
  }

  if (route.startsWith("/commandes-fournisseurs") || route.startsWith("/demandes-prix")) {
    return [
      $localize`Comment commander les fournitures d'un devis aux fournisseurs ?`,
      $localize`Comment envoyer une commande fournisseur par email ?`,
      $localize`Comment transformer une demande de prix en commande ?`,
      $localize`Comment livrer une commande directement sur le chantier ?`,
    ];
  }

  if (/^\/(devis|commandes)\/\d+/.test(route)) {
    return [
      $localize`Montre-moi comment faire une facture d'acompte`,
      $localize`Comment facturer une situation de travaux ?`,
      $localize`Comment commander les fournitures aux fournisseurs ?`,
      $localize`Comment envoyer ce document par email ?`,
    ];
  }

  if (route.startsWith("/devis") || route.startsWith("/commandes") || route.startsWith("/bons-livraison")) {
    return [
      $localize`Montre-moi comment créer un devis`,
      $localize`Montre-moi comment faire une facture d'acompte`,
      $localize`Comment suivre les quantités restant à livrer ?`,
      $localize`Comment configurer l'échéancier d'une commande ?`,
    ];
  }

  if (route.startsWith("/clients") || route.startsWith("/fournisseurs") || route.startsWith("/contacts")) {
    return [
      $localize`Montre-moi comment créer un client professionnel`,
      $localize`Comment fonctionne l'autocomplétion des adresses de France ?`,
      $localize`Comment ajouter une adresse de chantier différente ?`,
      $localize`Pourquoi le SIRET est-il important pour Factur-X / PDP ?`,
    ];
  }

  if (route.startsWith("/parametres/pdp")) {
    return [
      $localize`Comment obtenir mon Client ID et Client Secret Super PDP ?`,
      $localize`Quelle différence entre Bac à sable et Production ?`,
      $localize`Pourquoi mon SIREN diffère-t-il en bac à sable ?`,
      $localize`Comment envoyer ensuite une facture au PDP ?`,
    ];
  }

  if (route.startsWith("/parametres/email")) {
    return [
      $localize`Comment connecter Outlook / Microsoft 365 (Graph API) ?`,
      $localize`Comment configurer un serveur SMTP classique ?`,
      $localize`Où personnaliser mes modèles d'email ?`,
      $localize`Où sont stockés mes mots de passe et jetons ?`,
    ];
  }

  if (route.startsWith("/sauvegarde")) {
    return [
      $localize`Comment activer la sauvegarde sur Google Drive ?`,
      $localize`Comment restaurer une sauvegarde locale ou Drive ?`,
      $localize`Mes secrets SMTP, Outlook et Super PDP sont-ils dans la sauvegarde ?`,
      $localize`Comment faire une copie manuelle sur clé USB ?`,
    ];
  }

  if (route.startsWith("/societes")) {
    return [
      $localize`Comment passer d'une société à l'autre ?`,
      $localize`Comment créer une société avec mon catalogue ?`,
      $localize`Que partagent mes sociétés ?`,
      $localize`Comment reprendre une société venue d'un autre ordinateur ?`,
    ];
  }

  if (route.startsWith("/bibliotheque") || route.startsWith("/catalogues-fournisseurs") || route.startsWith("/tarifs")) {
    return [
      $localize`Montre-moi comment créer un article`,
      $localize`Comment créer un ouvrage composé avec marge ?`,
      $localize`Où importer un catalogue fournisseur FAB-DIS ?`,
      $localize`Comment fonctionnent les barèmes dégressifs ?`,
    ];
  }

  if (route.startsWith("/configurateur")) {
    return [
      $localize`Comment tester un produit configurable sur mesure ?`,
      $localize`Comment créer un nouveau modèle de configurateur ?`,
      $localize`Comment ajouter une règle de compatibilité ?`,
      $localize`Comment exporter ou partager un modèle en JSON ?`,
    ];
  }

  return [
    $localize`Montre-moi comment créer un article`,
    $localize`Montre-moi comment faire une facture d'acompte`,
    $localize`Comment envoyer une facture vers Super PDP ?`,
    $localize`Comment activer la sauvegarde Google Drive ?`,
  ];
}
