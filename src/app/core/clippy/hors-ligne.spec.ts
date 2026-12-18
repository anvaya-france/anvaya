import { afterEach, describe, expect, it } from "vitest";

import { definirLangueCourante } from "../i18n/langue";
import { EtatEcran } from "./clippy.model";
import { GUIDES_LOCAUX, repondreHorsLigne } from "./hors-ligne";

const ECRAN_VIDE: EtatEcran = {
  route: "/tableau",
  titrePage: "Mon Tableau",
  texteResume: "",
  erreursVisibles: [],
  elements: [],
};

describe("repondreHorsLigne", () => {
  it("guide vers /parametres/pdp pour une question Super PDP", () => {
    const r = repondreHorsLigne("Comment envoyer une facture vers Super PDP ?", ECRAN_VIDE);
    expect(r.reponse).toContain("Super PDP");
    expect(r.plan?.actions[0].type).toBe("naviguer");
    expect(r.plan?.actions[0].route).toBe("/parametres/pdp");
    expect(r.plan?.continuerApres).toBe(false);
  });

  it("guide vers le suivi des factures et l'e-reporting (phase 12)", () => {
    const refus = repondreHorsLigne("Que faire d'une facture refusée par le client ?", ECRAN_VIDE);
    expect(refus.plan?.actions[0].route).toBe("/factures-a-transmettre");
    expect(refus.reponse).toContain("avoir d'annulation");
    const ereporting = repondreHorsLigne("Qu'est-ce que je dois déclarer en e-reporting ?", ECRAN_VIDE);
    expect(ereporting.plan?.actions[0].route).toBe("/e-reporting");
    expect(ereporting.reponse).toContain("jamais le nom d'un particulier");
    // Une question de réglage reste sur les préférences.
    expect(repondreHorsLigne("Comment vérifier mon adresse de réception ?", ECRAN_VIDE).plan?.actions[0].route).toBe("/parametres/pdp");
  });

  it("guide vers les commandes fournisseurs (phase 7A)", () => {
    const r = repondreHorsLigne("Comment commander les fournitures de mon devis aux fournisseurs ?", ECRAN_VIDE);
    expect(r.plan?.actions[0].route).toBe("/commandes-fournisseurs");
    expect(r.reponse).toContain("Commander aux fournisseurs…");
    expect(repondreHorsLigne("Je veux faire une demande de prix", ECRAN_VIDE).plan?.actions[0].route).toBe("/commandes-fournisseurs");
    // Créer la fiche d'un fournisseur reste un autre guide.
    expect(repondreHorsLigne("Comment créer un fournisseur ?", ECRAN_VIDE).plan?.actions[0].route).not.toBe("/commandes-fournisseurs");
  });

  it("guide vers les éléments à recevoir (phase 7B)", () => {
    const r = repondreHorsLigne("Comment réceptionner une livraison partielle de mon fournisseur ?", ECRAN_VIDE);
    expect(r.plan?.actions[0].route).toBe("/elements-a-recevoir");
    expect(r.reponse).toContain("Valider la réception");
  });

  it("guide vers les factures fournisseurs (phase 7C)", () => {
    const r = repondreHorsLigne("Comment saisir une facture fournisseur de carburant ?", ECRAN_VIDE);
    expect(r.plan?.actions[0].route).toBe("/factures-fournisseurs");
    expect(r.reponse).toContain("Saisie rapide");
  });

  it("guide vers les factures reçues par la plateforme (phase 7E)", () => {
    const r = repondreHorsLigne("Comment refuser une facture reçue par la plateforme ?", ECRAN_VIDE);
    expect(r.plan?.actions[0].route).toBe("/factures-recues");
    expect(r.reponse).toContain("Mettre en litige");
    expect(repondreHorsLigne("Comment saisir une facture fournisseur de carburant ?", ECRAN_VIDE).plan?.actions[0].route).toBe("/factures-fournisseurs");
  });

  it("guide vers les écritures comptables (phase 10)", () => {
    const r = repondreHorsLigne("Pourquoi la TVA sur encaissements passe par 44574 ?", ECRAN_VIDE);
    expect(r.plan?.actions[0].route).toBe("/ecritures");
    expect(r.reponse).toContain("provisoire");
    expect(repondreHorsLigne("Comment saisir une écriture comptable de frais bancaires ?", ECRAN_VIDE).plan?.actions[0].route).toBe("/ecritures/nouvelle");
    expect(repondreHorsLigne("Où voir le grand livre et la balance générale ?", ECRAN_VIDE).plan?.actions[0].route).toBe("/grand-livre");
    expect(repondreHorsLigne("Comment imprimer la balance âgée ?", ECRAN_VIDE).plan?.actions[0].route).not.toBe("/grand-livre");
    expect(repondreHorsLigne("Comment lettrer un compte client ?", ECRAN_VIDE).plan?.actions[0].route).toBe("/lettrage");
    expect(repondreHorsLigne("Comment valider les écritures et verrouiller la période ?", ECRAN_VIDE).plan?.actions[0].route).toBe("/validation-ecritures");
    expect(repondreHorsLigne("Comment importer un relevé bancaire OFX ?", ECRAN_VIDE).plan?.actions[0].route).toBe("/rapprochement");
    expect(repondreHorsLigne("Comment produire le FEC pour mon comptable ?", ECRAN_VIDE).plan?.actions[0].route).toBe("/exports-comptables");
  });

  it("guide vers les factures fournisseurs à payer (phase 7D)", () => {
    const r = repondreHorsLigne("Comment préparer un fichier de virement SEPA pour payer mes fournisseurs ?", ECRAN_VIDE);
    expect(r.plan?.actions[0].route).toBe("/factures-fournisseurs-a-payer");
    expect(r.reponse).toContain("pain.001");
  });

  it("guide vers /parametres/email pour Outlook Graph API", () => {
    const r = repondreHorsLigne("Comment connecter Outlook Microsoft 365 ?", ECRAN_VIDE);
    expect(r.reponse).toContain("Graph API");
    expect(r.plan?.actions[0].route).toBe("/parametres/email");
  });

  it("guide vers Paramètres › Sociétés pour une deuxième société", () => {
    for (const q of ["J'ai deux entreprises, comment les gérer ?", "Comment changer de société ?"]) {
      const r = repondreHorsLigne(q, ECRAN_VIDE);
      expect(r.reponse).toContain("une base par société");
      expect(r.plan?.actions[0].route).toBe("/societes");
    }
  });

  it("guide vers /sauvegarde pour Google Drive", () => {
    const r = repondreHorsLigne("Activer la sauvegarde Google Drive", ECRAN_VIDE);
    expect(r.reponse).toContain("Google Drive");
    expect(r.plan?.actions[0].route).toBe("/sauvegarde");
  });

  it("guide vers le relevé de compte pour l'envoyer ou une situation de compte", () => {
    for (const q of ["Comment envoyer un relevé de compte à un client ?", "Je veux la situation de compte de ce client"]) {
      const r = repondreHorsLigne(q, ECRAN_VIDE);
      expect(r.plan?.actions[0]).toMatchObject({ type: "naviguer", route: "/releve-client" });
    }
  });

  it("répond « où se trouve… ? » avec la place de l'écran dans le menu", () => {
    const r = repondreHorsLigne("Où sont les familles d'articles ?", ECRAN_VIDE);
    expect(r.reponse).toContain("Bibliothèque › Référentiel › Familles d'articles");
    expect(r.plan?.actions.map((a) => [a.type, a.route])).toEqual([
      ["montrer", "/structure/familles-articles"],
      ["naviguer", "/structure/familles-articles"],
    ]);

    const balance = repondreHorsLigne("Où est la balance âgée ?", ECRAN_VIDE);
    expect(balance.plan?.actions[0]).toMatchObject({ type: "montrer", route: "/balance-agee" });

    // Déjà sur l'écran : on montre seulement l'entrée du menu.
    const ici = repondreHorsLigne("Où sont les débiteurs ?", { ...ECRAN_VIDE, route: "/debiteurs" });
    expect(ici.plan?.actions.map((a) => a.type)).toEqual(["montrer"]);
    expect(ici.reponse).toContain("Vous y êtes");
  });

  it("répond « comment créer… ? » avec « + Nouveau »", () => {
    const r = repondreHorsLigne("Comment créer une remise de chèques ?", ECRAN_VIDE);
    expect(r.reponse).toContain("+ Nouveau › Remise de chèques");
    expect(r.plan?.actions[0]).toMatchObject({ type: "montrer", route: "/remises-cheques/nouvelle" });
  });

  it("diagnostique localement les erreurs visibles et surligne les champs invalides", () => {
    const ecranErreur: EtatEcran = {
      route: "/clients/nouveau",
      titrePage: "Nouveau client",
      texteResume: "",
      erreursVisibles: ["SIRET : 14 chiffres attendus."],
      elements: [
        {
          refId: "e4",
          balise: "input",
          typeChamp: "text",
          libelle: "SIRET",
          options: [],
          rempli: true,
          invalide: true,
          mutation: false,
          nature: "champ",
          desactive: false,
        },
      ],
    };
    const r = repondreHorsLigne("Pourquoi ça bloque ?", ecranErreur);
    expect(r.reponse).toContain("SIRET : 14 chiffres attendus.");
    expect(r.plan?.actions[0].type).toBe("surligner");
    expect(r.plan?.actions[0].refId).toBe("e4");
  });
});

describe("mots-clés des guides par langue", () => {
  afterEach(() => definirLangueCourante("fr"));

  /** L'anglais et l'espagnol n'ont pas encore leurs mots-clés (phase 5). */
  const sansMotsTraduits = GUIDES_LOCAUX.every((g) => !g.motsCles["en-GB"].length && !g.motsCles["es-ES"].length);

  it("chaque guide a ses mots-clés français et une liste par langue", () => {
    const ids = GUIDES_LOCAUX.map((g) => g.id);
    expect(new Set(ids).size).toBe(ids.length);
    for (const g of GUIDES_LOCAUX) {
      expect(g.motsCles.fr.length, g.id).toBeGreaterThan(0);
      expect(Array.isArray(g.motsCles["en-GB"]), g.id).toBe(true);
      expect(Array.isArray(g.motsCles["es-ES"]), g.id).toBe(true);
    }
  });

  it.runIf(sansMotsTraduits)("retombe sur les mots-clés français tant que la langue de l'interface n'en a pas", () => {
    for (const langue of ["en-GB", "es-ES", "qps"] as const) {
      const r = repondreHorsLigne("Comment préparer un fichier de virement SEPA pour payer mes fournisseurs ?", ECRAN_VIDE, langue);
      expect(r.plan?.actions[0].route, langue).toBe("/factures-fournisseurs-a-payer");
      expect(repondreHorsLigne("Comment créer une remise de chèques ?", ECRAN_VIDE, langue).plan?.actions[0], langue).toMatchObject({
        type: "montrer",
        route: "/remises-cheques/nouvelle",
      });
      const diag = repondreHorsLigne("Pourquoi ça bloque ?", { ...ECRAN_VIDE, erreursVisibles: ["SIRET : 14 chiffres attendus."] }, langue);
      expect(diag.reponse, langue).toContain("SIRET : 14 chiffres attendus.");
    }
  });

  it.runIf(sansMotsTraduits)("suit par défaut la langue de l'interface", () => {
    definirLangueCourante("es-ES");
    expect(repondreHorsLigne("Activer la sauvegarde Google Drive", ECRAN_VIDE).plan?.actions[0].route).toBe("/sauvegarde");
  });
});
