import { CREATIONS, MENU, MenuGroupe, elementActif, filtrerMenu, groupeContient, menuVisible, sectionsVisibles } from "./menu";

describe("menu", () => {
  it("n'affiche que les écrans construits, groupés par domaine", () => {
    const visible = menuVisible(MENU, false);
    expect(visible.map((g) => g.libelle)).toEqual(["Ventes", "Clients", "Trésorerie", "Achats", "Bibliothèque", "Comptabilité", "Paramètres", "Aide"]);
    const elements = visible.flatMap((g) => g.sections.flatMap((s) => s.elements.map((e) => e.libelle)));
    expect(elements).toEqual([
      "Devis",
      "Commandes",
      "Bons de livraison",
      "Factures",
      "Avoirs",
      "Éléments à livrer",
      "Échéancier de facturation",
      "Factures prévisionnelles",
      "Factures à transmettre",
      "Clients",
      "Contacts",
      "Factures non payées",
      "Encaissements",
      "Relances à faire",
      "Relances envoyées",
      "Débiteurs",
      "Relevé de compte",
      "Chèques reçus",
      "Remises de chèques",
      "Remboursements",
      "Banques",
      "Rapprochement bancaire",
      "Factures fournisseurs à payer",
      "Paiements fournisseurs",
      "Virements SEPA",
      "Fournisseurs",
      "Contacts fournisseurs",
      "Demandes de prix",
      "Commandes fournisseurs",
      "Réceptions",
      "Factures fournisseurs",
      "Avoirs fournisseurs",
      "Factures reçues",
      "Éléments à recevoir",
      "Articles",
      "Tarifs et promotions",
      "Opérations sur les prix",
      "Catalogues fournisseurs",
      "Produits configurables",
      "Questions",
      "Variables",
      "Familles d'articles",
      "Propriétés des articles",
      "Unités de vente",
      "Listes de tarifs",
      "Règles de prix et de devis",
      "Barème éco-contribution",
      "Écriture comptable",
      "Saisie au kilomètre",
      "Lettrage",
      "Validation",
      "Exports et imports",
      "Balance âgée",
      "E-reporting",
      "Écritures",
      "Consultation de compte",
      "Grand livre",
      "Balance",
      "Journaux",
      "Plan comptable",
      "Journaux",
      "Catégories comptables",
      "Préférences",
      "Modèles d'impression",
      "Modèles d'email",
      "Commerciaux",
      "Sauvegarde",
      "Sociétés",
      "Formules de calcul",
      "Support",
      "Informations",
      "Conformité",
    ]);
  });

  it("garde les intitulés de section et retire les sections vides", () => {
    const visible = menuVisible(MENU, false);
    const sections = (id: string) => visible.find((g) => g.id === id)!.sections.map((s) => s.libelle);
    expect(sections("tresorerie")).toEqual(["Clients", "Banque", "Fournisseurs"]);
    expect(sections("bibliotheque")).toEqual([undefined, "Configurateur", "Référentiel"]);
    expect(sections("achats")).toEqual(["Fournisseurs", "Documents"]);
    // Les groupes des phases à venir n'apparaissent pas encore.
    expect(visible.some((g) => ["stock", "chantiers", "statistiques"].includes(g.id))).toBe(false);
  });

  it("ajoute le groupe « En test » en développement seulement", () => {
    expect(menuVisible(MENU, true).some((g) => g.id === "test")).toBe(true);
    expect(menuVisible(MENU, false).some((g) => g.id === "test")).toBe(false);
  });

  it("a des identifiants uniques, préfixés par leur groupe", () => {
    const ids = [
      ...MENU.flatMap((g) => [g.id, ...g.sections.flatMap((s) => s.elements.map((e) => e.id))]),
      ...CREATIONS.flatMap((s) => s.elements.map((e) => e.id)),
    ];
    expect(new Set(ids).size).toBe(ids.length);
    for (const g of MENU) {
      for (const el of g.sections.flatMap((s) => s.elements)) expect(el.id.startsWith(g.id + ".")).toBe(true);
    }
  });

  it("« + Nouveau » ne propose que ce qui se crée déjà", () => {
    const creations = sectionsVisibles(CREATIONS);
    expect(creations.map((s) => s.libelle)).toEqual([undefined, "Trésorerie", "Fiches"]);
    expect(creations.flatMap((s) => s.elements.map((e) => e.route))).toEqual([
      "/devis/nouveau",
      "/commandes/nouveau",
      "/bons-livraison/nouveau",
      "/factures/nouveau",
      "/avoirs/nouveau",
      "/encaissements/nouveau",
      "/remises-cheques/nouvelle",
      "/ecritures/nouvelle",
      "/clients/nouveau",
      "/fournisseurs/nouveau",
      "/bibliotheque/nouveau",
      "/commandes-fournisseurs/nouveau",
      "/factures-fournisseurs/nouveau",
    ]);
  });

  it("reconnaît le groupe de la page affichée", () => {
    const clients = MENU.find((g) => g.id === "clients") as MenuGroupe;
    expect(groupeContient(clients, "/clients")).toBe(true);
    expect(groupeContient(clients, "/clients/nouveau?x=1")).toBe(true);
    expect(groupeContient(clients, "/clientsX")).toBe(false);
    expect(groupeContient(clients, "/clients/12/modifier")).toBe(true);
    expect(groupeContient(clients, "/sauvegarde")).toBe(false);
    const achats = MENU.find((g) => g.id === "achats") as MenuGroupe;
    expect(groupeContient(achats, "/contacts-fournisseurs")).toBe(true);
    expect(groupeContient(achats, "/fournisseurs/3")).toBe(true);
    expect(groupeContient(achats, "/commandes-fournisseurs/5/modifier")).toBe(true);
  });

  it("désigne l'élément de la page affichée par la route la plus longue", () => {
    const visible = menuVisible(MENU, false);
    expect(elementActif(visible, "/devis/nouveau")).toBe("ventes.devis");
    expect(elementActif(visible, "/devis/nouveau?client=3")).toBe("ventes.devis");
    expect(elementActif(visible, "/devis/12/modifier")).toBe("ventes.devis");
    expect(elementActif(visible, "/tableau")).toBeNull();
    expect(elementActif(visible, "/bons-livraison/nouveau/libre")).toBe("ventes.bons-livraison");
    expect(elementActif(visible, "/commandes/nouveau")).toBe("ventes.commandes");
    expect(elementActif(visible, "/elements-a-livrer")).toBe("ventes.a-livrer");
    expect(elementActif(visible, "/factures-previsionnelles")).toBe("ventes.previsionnelles");
    expect(elementActif(visible, "/factures-a-transmettre")).toBe("ventes.a-transmettre");
    expect(elementActif(visible, "/e-reporting")).toBe("comptabilite.e-reporting");
    expect(elementActif(visible, "/ecritures/12")).toBe("comptabilite.ecritures");
    expect(elementActif(visible, "/ecritures/12/modifier")).toBe("comptabilite.ecritures");
    expect(elementActif(visible, "/ecritures/nouvelle")).toBe("comptabilite.ecriture");
    expect(elementActif(visible, "/ecritures/saisie")).toBe("comptabilite.saisie-kilometre");
    expect(elementActif(visible, "/grand-livre")).toBe("comptabilite.grand-livre");
    expect(elementActif(visible, "/lettrage")).toBe("comptabilite.lettrage");
    expect(elementActif(visible, "/factures/nouveau/libre")).toBe("ventes.factures");
    expect(elementActif(visible, "/factures/7")).toBe("ventes.factures");
    expect(elementActif(visible, "/factures-non-payees")).toBe("tresorerie.non-payees");
    expect(elementActif(visible, "/encaissements/nouveau?client=3")).toBe("tresorerie.encaissements");
    expect(elementActif(visible, "/remises-cheques/nouvelle?cheques=1,2")).toBe("tresorerie.remises");
    expect(elementActif(visible, "/remises-cheques/4")).toBe("tresorerie.remises");
    expect(elementActif(visible, "/remboursements/a-faire")).toBe("tresorerie.remboursements");
    expect(elementActif(visible, "/relances/a-faire?client=3")).toBe("tresorerie.relances-a-faire");
    expect(elementActif(visible, "/relances")).toBe("tresorerie.relances");
    expect(elementActif(visible, "/structure/banques")).toBe("tresorerie.banques");
    expect(elementActif(visible, "/structure/tarifs")).toBe("bibliotheque.listes-tarifs");
    expect(elementActif(visible, "/structure/questions/4")).toBe("bibliotheque.questions");
    expect(elementActif(visible, "/configurateur/modeles/2")).toBe("bibliotheque.configurables");
    expect(elementActif(visible, "/structure/plan-comptable")).toBe("comptabilite.plan-comptable");
    expect(elementActif(visible, "/parametres/societe")).toBe("parametres.preferences");
    expect(elementActif(visible, "/aide/support")).toBe("aide.support");
    expect(elementActif(visible, "/demandes-prix/nouveau")).toBe("achats.demandes-prix");
    expect(elementActif(visible, "/commandes-fournisseurs/4")).toBe("achats.commandes");
    expect(elementActif(visible, "/receptions/3/modifier")).toBe("achats.receptions");
    expect(elementActif(visible, "/elements-a-recevoir")).toBe("achats.a-recevoir");
    expect(elementActif(visible, "/factures-fournisseurs/7/modifier")).toBe("achats.factures");
    expect(elementActif(visible, "/factures-recues/3")).toBe("achats.factures-recues");
    expect(elementActif(visible, "/factures-fournisseurs-a-payer")).toBe("tresorerie.fournisseurs-a-payer");
    expect(elementActif(visible, "/paiements-fournisseurs/nouveau")).toBe("tresorerie.paiements-fournisseurs");
    expect(elementActif(visible, "/virements-sepa/2")).toBe("tresorerie.virements");
    expect(elementActif(visible, "/factures-a-transmettre")).toBe("ventes.a-transmettre");
  });

  it("filtre le menu sans tenir compte des accents ni de la casse", () => {
    const visible = menuVisible(MENU, false);
    expect(filtrerMenu(visible, "   ")).toBe(visible);

    const echeancier = filtrerMenu(visible, "echeancier");
    expect(echeancier.map((g) => g.id)).toEqual(["ventes"]);
    expect(echeancier[0].sections.flatMap((s) => s.elements.map((e) => e.id))).toEqual(["ventes.echeancier"]);

    // Une section dont l'intitulé correspond garde tous ses éléments.
    const fournisseurs = filtrerMenu(visible, "Fournisseurs");
    expect(fournisseurs.map((g) => g.id)).toEqual(["tresorerie", "achats", "bibliotheque"]);
    expect(fournisseurs[0].sections.flatMap((s) => s.elements.map((e) => e.id))).toEqual([
      "tresorerie.fournisseurs-a-payer",
      "tresorerie.paiements-fournisseurs",
      "tresorerie.virements",
    ]);
    expect(fournisseurs[1].sections.flatMap((s) => s.elements.map((e) => e.id))).toEqual([
      "achats.fournisseurs",
      "achats.contacts",
      "achats.commandes",
      "achats.factures",
      "achats.avoirs",
    ]);

    const tarifs = filtrerMenu(visible, "tarif");
    expect(tarifs.flatMap((g) => g.sections.flatMap((s) => s.elements.map((e) => e.id)))).toEqual([
      "bibliotheque.tarifs-promotions",
      "bibliotheque.listes-tarifs",
    ]);

    expect(filtrerMenu(visible, "banque").flatMap((g) => g.sections.flatMap((s) => s.elements.map((e) => e.id)))).toEqual([
      "tresorerie.cheques",
      "tresorerie.remises",
      "tresorerie.remboursements",
      "tresorerie.banques",
      "tresorerie.rapprochement",
    ]);

    expect(filtrerMenu(visible, "introuvable-xyz")).toEqual([]);
  });
});
