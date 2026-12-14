import { describe, expect, it } from "vitest";

import {
  classesBadgeEnvironnementPdp,
  classesBadgeStatutPdp,
  ElementEreporting,
  libelleEnvironnementPdp,
  messageChangement,
  resumeEreporting,
  tailleFichier,
  texteMontants,
  transmissible,
} from "./pdp.model";

describe("pdp.model", () => {
  it("résume l'e-reporting : à transmettre, en retard, prochaine date limite", () => {
    const e = (etat: ElementEreporting["etat"], limite: string | null): ElementEreporting =>
      ({ etat, periode: limite ? { debut: "", fin: "", limite } : null }) as ElementEreporting;
    const elements = [e("a_transmettre", "2027-10-10"), e("erreur", "2027-09-20"), e("transmise", "2027-09-20"), e("en_attente", "2027-09-20"), e("a_regulariser", null)];
    expect(resumeEreporting(elements, "2027-09-25")).toEqual({ aTransmettre: 2, enRetard: 1, prochaineLimite: "2027-10-10", transmises: 1, aRegulariser: 1 });
    expect(elements.filter(transmissible).length).toBe(2);
    const montants = [
      { taux: 1000, baseHt: 30000, tva: 3000, ttc: 33000 },
      { taux: 550, baseHt: 10000, tva: 550, ttc: 10550 },
    ];
    expect(texteMontants(montants).replace(/\u202f|\u00a0/g, " ")).toBe("10 % : 330,00 € · 5,5 % : 105,50 €");
    expect(texteMontants(montants, "baseHt").replace(/\u202f|\u00a0/g, " ")).toBe("10 % : 300,00 € · 5,5 % : 100,00 €");
  });

  it("annonce les changements d'état reçus de la plateforme", () => {
    const c = { documentId: 1, type: "facture" as const, numero: "F2026-00012", avant: "en_cours" as const, motif: null };
    expect(messageChangement({ ...c, apres: "refusee", motif: "Commande inconnue" })).toEqual({
      type: "erreur",
      message: "Facture F2026-00012 refusée par le client : Commande inconnue.",
    });
    expect(messageChangement({ ...c, type: "avoir", numero: "A2026-00003", apres: "rejetee" }).message).toBe("Avoir A2026-00003 rejeté par la plateforme.");
    expect(messageChangement({ ...c, apres: "acceptee" })).toEqual({ type: "succes", message: "Facture F2026-00012 acceptée par la plateforme." });
    expect(messageChangement({ ...c, avant: "non_transmise", apres: "en_cours" }).type).toBe("info");
  });

  it("attribue les bonnes classes de badge selon la catégorie de statut", () => {
    expect(classesBadgeStatutPdp("succes")).toContain("emerald");
    expect(classesBadgeStatutPdp("avertissement")).toContain("amber");
    expect(classesBadgeStatutPdp("erreur")).toContain("rose");
    expect(classesBadgeStatutPdp("en_cours")).toContain("sky");
  });

  it("distingue visuellement le bac à sable de la production", () => {
    expect(libelleEnvironnementPdp("production")).toBe("Production");
    expect(libelleEnvironnementPdp("sandbox")).toBe("Bac à sable");
    expect(libelleEnvironnementPdp(null)).toBe("Bac à sable");
    expect(classesBadgeEnvironnementPdp("production")).toContain("emerald");
    expect(classesBadgeEnvironnementPdp("sandbox")).toContain("amber");
  });

  it("formate les tailles de fichiers Factur-X", () => {
    expect(tailleFichier(512)).toBe("512 o");
    expect(tailleFichier(2048)).toBe("2,0 Ko");
    expect(tailleFichier(1_572_864)).toBe("1,50 Mo");
  });
});
