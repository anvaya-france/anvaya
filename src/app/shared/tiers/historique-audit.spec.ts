import { pertesChangementType } from "../../pages/clients/formulaire-client/formulaire-client.component";
import { LIBELLES_CHAMPS_DOCUMENT } from "../../core/ventes/ventes.model";
import { decrireEvenement } from "./historique-audit";

describe("historique des fiches", () => {
  it("décrit les événements du journal", () => {
    expect(decrireEvenement({ action: "creation", details: { code: "CLI00003" } })).toBe("Création (code CLI00003)");
    expect(decrireEvenement({ action: "modification", details: { champs: ["email", "autresAdresses", "tarifId"] } })).toBe(
      "Modification : Email, Adresses, Tarif",
    );
    expect(decrireEvenement({ action: "archivage", details: null })).toBe("Archivage");
  });

  it("décrit les événements des documents de vente", () => {
    expect(decrireEvenement({ action: "creation", details: { numero: "D2026-0001" } })).toBe("Création (n° D2026-0001)");
    expect(decrireEvenement({ action: "creation", details: { numero: "C2026-0001", depuis: { numero: "D2026-0001" } } })).toBe(
      "Création (n° C2026-0001, depuis D2026-0001)",
    );
    expect(decrireEvenement({ action: "validation", details: { action: "cloturer" } })).toBe("Clôture");
    expect(decrireEvenement({ action: "validation", details: { action: "emettre" } })).toBe("Émission");
    expect(decrireEvenement({ action: "validation", details: { action: "envoyer_email" } })).toBe("Envoyé par email");
    expect(decrireEvenement({ action: "validation", details: { action: "finaliser" } })).toBe("Finalisé");
    expect(decrireEvenement({ action: "validation", details: { action: "accepter" } })).toBe("Accepté");
    expect(decrireEvenement({ action: "validation", details: null })).toBe("Changement d'état");
    expect(decrireEvenement({ action: "suppression", details: { numero: "D2026-0002" } })).toBe("Suppression");
    expect(
      decrireEvenement({ action: "modification", details: { champs: ["lignes", "dateValidite"] } }, LIBELLES_CHAMPS_DOCUMENT),
    ).toBe("Modification : Lignes, Date de validité");
  });
});

describe("changement de type d'un client", () => {
  it("liste ce qui sera perdu", () => {
    const entreprise = { type: "entreprise" as const, contacts: [{}] as never[], siret: "73282932000074", tvaIntracom: null, formeJuridique: "SAS" };
    expect(pertesChangementType(entreprise, "particulier")).toEqual(["Contacts", "SIRET", "Forme juridique"]);
    expect(pertesChangementType(entreprise, "collectivite")).toEqual([]);
    expect(pertesChangementType({ ...entreprise, contacts: [] }, "association")).toEqual(["Forme juridique"]);
    expect(pertesChangementType(entreprise, "entreprise")).toEqual([]);
  });
});
