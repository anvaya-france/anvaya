import { describe, expect, it } from "vitest";

import { SourcesATraiter, elementsATraiter } from "./a-traiter";

const RIEN: SourcesATraiter = {
  relances: 0,
  facturesFournisseursEnRetard: 0,
  facturesRecues: 0,
  aTransmettre: 0,
  refusPlateforme: 0,
  devisExpires: 0,
  mentionsManquantes: [],
};

describe("elementsATraiter", () => {
  it("rien à traiter : aucun élément", () => {
    expect(elementsATraiter(RIEN)).toEqual([]);
  });

  it("une source illisible (null) est ignorée", () => {
    expect(elementsATraiter({ ...RIEN, relances: null, devisExpires: null })).toEqual([]);
  });

  it("accorde le nombre", () => {
    expect(elementsATraiter({ ...RIEN, relances: 1 })[0].texte).toBe("1 client à relancer");
    expect(elementsATraiter({ ...RIEN, relances: 3 })[0].texte).toBe("3 clients à relancer");
    expect(elementsATraiter({ ...RIEN, devisExpires: 2 })[0].texte).toBe("2 devis expirés sans réponse");
    const archive = elementsATraiter({ ...RIEN, exercicesSansArchive: 1 })[0];
    expect(archive.texte).toBe("1 exercice terminé sans archive fiscale");
    expect(archive.lien).toBe("/conformite");
  });

  it("les urgents d'abord, chacun mène à son écran", () => {
    const elements = elementsATraiter({ ...RIEN, devisExpires: 1, relances: 2, mentionsManquantes: ["SIRET", "Assurance"] });
    expect(elements.map((e) => [e.id, e.urgent, e.lien])).toEqual([
      ["relances", true, "/relances/a-faire"],
      ["devis-expires", false, "/devis"],
      ["mentions", false, "/parametres/societe"],
    ]);
    expect(elements[2].detail).toBe("SIRET, Assurance");
  });

  it("une nouvelle version d'anvaya mène à Aide › Informations", () => {
    const [e] = elementsATraiter({ ...RIEN, miseAJour: "0.3.0" });
    expect([e.id, e.texte, e.lien, e.urgent]).toEqual(["mise-a-jour", "anvaya 0.3.0 est disponible", "/a-propos", false]);
  });
});
