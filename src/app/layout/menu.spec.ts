import { MENU, MenuGroupe, elementActif, filtrerMenu, groupeContient, menuVisible } from "./menu";

describe("menu", () => {
  it("n'affiche que les écrans construits, dans les groupes d'OpenConcerto", () => {
    const visible = menuVisible(MENU, false);
    expect(visible.map((g) => g.libelle)).toEqual(["Saisie", "Gestion", "Structure", "Fichier", "Aide"]);
    const elements = visible.flatMap((g) => g.sections.flatMap((s) => s.elements.map((e) => e.libelle)));
    expect(elements).toEqual([
      "Devis",
      "Bon de livraison",
      "Commande client",
      "Facture",
      "Facture d'avoir",
      "Liste des clients",
      "Liste des contacts",
      "Liste des devis",
      "Liste des commandes",
      "Echéancier de commandes clients",
      "Liste des bons de livraison",
      "Liste des factures",
      "Liste des factures prévisionnelles",
      "Liste des avoirs",
      "Liste des fournisseurs",
      "Liste des contacts fournisseurs",
      "Liste des articles",
      "Tarifs et promotions",
      "Catalogues fournisseurs",
      "Produits configurables",
      "Liste des éléments en attente de livraison",
      "Plan comptable de l'entreprise",
      "Gestion des journaux comptables",
      "Catégories comptables",
      "Modèles d'email",
      "Barème éco-contribution",
      "Liste des commerciaux",
      "Liste des tarifs",
      "Règles de prix et de devis",
      "Familles d'articles",
      "Propriétés des articles",
      "Questions du configurateur",
      "Variables du configurateur",
      "Unités de vente",
      "Liste des banques",
      "Sauvegarde",
      "Préférences",
      "Formules de calcul",
      "Support",
      "Informations",
    ]);
  });

  it("garde les intitulés de section et retire les sections vides", () => {
    const gestion = menuVisible(MENU, false).find((g) => g.id === "menu.list")!;
    expect(gestion.sections.map((s) => s.libelle)).toEqual(["Clients", "Fournisseurs", "Articles"]);
  });

  it("ajoute le groupe « En test » en développement seulement", () => {
    expect(menuVisible(MENU, true).some((g) => g.id === "menu.test")).toBe(true);
    expect(menuVisible(MENU, false).some((g) => g.id === "menu.test")).toBe(false);
  });

  it("a des identifiants uniques", () => {
    const ids = MENU.flatMap((g) => [g.id, ...g.sections.flatMap((s) => s.elements.map((e) => e.id))]);
    expect(new Set(ids).size).toBe(ids.length);
  });

  it("reconnaît le groupe de la page affichée", () => {
    const gestion = MENU.find((g) => g.id === "menu.list") as MenuGroupe;
    expect(groupeContient(gestion, "/clients")).toBe(true);
    expect(groupeContient(gestion, "/clients/nouveau?x=1")).toBe(true);
    expect(groupeContient(gestion, "/clientsX")).toBe(false);
    expect(groupeContient(gestion, "/clients/12/modifier")).toBe(true);
    expect(groupeContient(gestion, "/contacts-fournisseurs")).toBe(true);
    expect(groupeContient(gestion, "/sauvegarde")).toBe(false);
  });

  it("désigne l'élément de la page affichée par la route la plus longue", () => {
    const visible = menuVisible(MENU, false);
    expect(elementActif(visible, "/devis/nouveau")).toBe("customer.quote.create");
    expect(elementActif(visible, "/devis/nouveau?client=3")).toBe("customer.quote.create");
    expect(elementActif(visible, "/devis")).toBe("customer.quote.list");
    expect(elementActif(visible, "/devis/12/modifier")).toBe("customer.quote.list");
    expect(elementActif(visible, "/tableau")).toBeNull();
    expect(elementActif(visible, "/bons-livraison/nouveau/libre")).toBe("customer.delivery.create");
    expect(elementActif(visible, "/bons-livraison/12/modifier")).toBe("customer.delivery.list");
    expect(elementActif(visible, "/commandes/nouveau")).toBe("customer.order.create");
    expect(elementActif(visible, "/elements-a-livrer")).toBe("customer.order.waiting");
    expect(elementActif(visible, "/factures-previsionnelles")).toBe("customer.invoice.future.list");
    expect(elementActif(visible, "/factures/nouveau/libre")).toBe("customer.invoice.create");
    expect(elementActif(visible, "/factures/7")).toBe("customer.invoice.list");
    expect(elementActif(visible, "/aide/support")).toBe("support");
  });

  it("filtre le menu sans tenir compte des accents ni de la casse", () => {
    const visible = menuVisible(MENU, false);
    expect(filtrerMenu(visible, "   ")).toBe(visible);

    const echeancier = filtrerMenu(visible, "echeancier");
    expect(echeancier.map((g) => g.id)).toEqual(["menu.list"]);
    expect(echeancier[0].sections.flatMap((s) => s.elements.map((e) => e.id))).toEqual([
      "customer.order.invoice.list",
    ]);

    const fournisseurs = filtrerMenu(visible, "Fournisseurs");
    expect(fournisseurs.map((g) => g.id)).toEqual(["menu.list"]);
    expect(fournisseurs[0].sections.map((s) => s.libelle)).toEqual(["Fournisseurs", "Articles"]);

    expect(filtrerMenu(visible, "introuvable-xyz")).toEqual([]);
  });
});
