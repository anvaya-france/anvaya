import { describe, expect, it } from "vitest";

import { EtatEcran } from "./clippy.model";
import { repondreHorsLigne } from "./hors-ligne";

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

  it("guide vers /parametres/email pour Outlook Graph API", () => {
    const r = repondreHorsLigne("Comment connecter Outlook Microsoft 365 ?", ECRAN_VIDE);
    expect(r.reponse).toContain("Graph API");
    expect(r.plan?.actions[0].route).toBe("/parametres/email");
  });

  it("guide vers /sauvegarde pour Google Drive", () => {
    const r = repondreHorsLigne("Activer la sauvegarde Google Drive", ECRAN_VIDE);
    expect(r.reponse).toContain("Google Drive");
    expect(r.plan?.actions[0].route).toBe("/sauvegarde");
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
