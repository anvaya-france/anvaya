/** Suggestions rapides adaptées dynamiquement à l'écran actuellement affiché dans anvaya. */

export function suggestionsPourRoute(url: string): string[] {
  const route = (url || "/tableau").split("?")[0].split("#")[0];

  if (/^\/(factures|avoirs)\/\d+/.test(route)) {
    return [
      "Comment enregistrer le règlement de cette facture ?",
      "Comment envoyer ce document via Super PDP ?",
      "Comment vérifier l'annuaire et valider le Factur-X ?",
      "Comment créer un avoir sur cette facture ?",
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

  if (/^\/(devis|commandes)\/\d+/.test(route)) {
    return [
      "Montre-moi comment faire une facture d'acompte",
      "Comment facturer une situation de travaux ?",
      "Comment transformer ce devis en commande ?",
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
