import { champsActifs, pertesChangementType } from "../../pages/clients/formulaire-client/formulaire-client.component";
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

  it("nomme le rejet, l'annulation et la correction d'un règlement", () => {
    expect(decrireEvenement({ action: "modification", details: { action: "rejeter", motif: "Sans provision" } })).toBe("Rejet (impayé) : Sans provision");
    expect(decrireEvenement({ action: "modification", details: { action: "annuler", motif: "Saisi deux fois" } })).toBe(
      "Annulation (erreur de saisie) : Saisi deux fois",
    );
    expect(decrireEvenement({ action: "modification", details: { action: "corriger", motif: "Montant", remplacePar: "RG2026-00012" } })).toBe(
      "Annulation, remplacé par RG2026-00012 : Montant",
    );
    expect(decrireEvenement({ action: "modification", details: { action: "repartir" } })).toBe("Nouvelle répartition sur les factures");
    expect(decrireEvenement({ action: "creation", details: { numero: "RG2026-00012", remplace: "RG2026-00011" } })).toBe(
      "Création (n° RG2026-00012, corrige RG2026-00011)",
    );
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

  it("liste ce qu'un changement de pays fait perdre", () => {
    const francaise = { type: "association" as const, pays: "FR", contacts: [] as never[], siret: "73282932000074", rna: "W751234567" };
    expect(pertesChangementType(francaise, "association", "RO")).toEqual(["SIRET", "N° RNA"]);
    expect(pertesChangementType(francaise, "association", "FR")).toEqual([]);
    const roumaine = { type: "entreprise" as const, pays: "RO", contacts: [] as never[], identifiantEntreprise: "12345678", formeJuridique: "SRL" };
    expect(pertesChangementType(roumaine, "entreprise", "BE")).toEqual([]);
    expect(pertesChangementType(roumaine, "entreprise", "FR")).toEqual(["N° d'identification de l'entreprise"]);
  });
});

describe("champs d'un client selon son pays", () => {
  it("remplace les registres français par le numéro du pays", () => {
    expect(champsActifs("entreprise", "FR")).toContain("siret");
    expect(champsActifs("entreprise", "FR")).not.toContain("identifiantEntreprise");
    expect(champsActifs("entreprise", "RO")).toEqual(expect.arrayContaining(["identifiantEntreprise", "formeJuridique", "tvaIntracom"]));
    expect(champsActifs("entreprise", "RO")).not.toContain("siret");
    expect(champsActifs("collectivite", "DE")).not.toContain("codeService");
    expect(champsActifs("copropriete", "BE")).not.toContain("immatriculationCopro");
    expect(champsActifs("particulier", "RO")).not.toContain("identifiantEntreprise");
  });
});
