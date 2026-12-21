import { bilanSaisie, debutAnnee, ecartPossible, etatCheque, infoPaiement, jourIso, libelleRetard, plusJours, repartirSurEcheances } from "./reglements.logique";

describe("répartition d'un règlement", () => {
  const echeances = [
    { id: 1, reste: 12_000 },
    { id: 2, reste: 5_000 },
    { id: 3, reste: 8_000 },
  ];

  it("solde les plus anciennes d'abord", () => {
    expect([...repartirSurEcheances(echeances, 15_000)]).toEqual([
      [1, 12_000],
      [2, 3_000],
    ]);
  });

  it("garde le surplus au crédit du client", () => {
    const parts = repartirSurEcheances(echeances, 30_000);
    expect([...parts.values()]).toEqual([12_000, 5_000, 8_000]);
    expect(bilanSaisie(30_000, [...parts.values()])).toEqual({ affecte: 25_000, libre: 5_000 });
  });

  it("ne répartit rien de nul ou négatif", () => {
    expect(repartirSurEcheances(echeances, 0).size).toBe(0);
    expect(repartirSurEcheances(echeances, -10).size).toBe(0);
  });

  it("compte le trop-perçu passé en écart comme affecté", () => {
    expect(bilanSaisie(12_030, [12_000], 30)).toEqual({ affecte: 12_030, libre: 0 });
  });
});

describe("écarts de règlement", () => {
  it("propose de solder une petite différence", () => {
    expect(ecartPossible(12_000, 11_950, 100)).toBe(50);
  });

  it("refuse au-delà de l'écart toléré, sans paiement, ou sans différence", () => {
    expect(ecartPossible(12_000, 11_800, 100)).toBe(0);
    expect(ecartPossible(12_000, 0, 100)).toBe(0);
    expect(ecartPossible(12_000, 12_000, 100)).toBe(0);
  });
});

describe("pastille du paiement", () => {
  it("affiche le retard avant l'état", () => {
    expect(infoPaiement({ regle: 0, reste: 100, etat: "non_payee", joursRetard: 3 }).libelle).toBe("En retard");
    expect(infoPaiement({ regle: 0, reste: 100, etat: "non_payee", joursRetard: 0 }).libelle).toBe("Non payée");
    expect(infoPaiement({ regle: 100, reste: 0, etat: "payee", joursRetard: 0 }).libelle).toBe("Payée");
    expect(infoPaiement({ regle: 950, reste: 50, etat: "retenue", joursRetard: 0 }).libelle).toBe("Payée, retenue à libérer");
  });

  it("accorde le retard", () => {
    expect(libelleRetard(0)).toBe("");
    expect(libelleRetard(1)).toBe("1 jour de retard");
    expect(libelleRetard(12)).toBe("12 jours de retard");
  });
});

describe("état d'un chèque", () => {
  const cheque = { rejete: false, annule: false, remiseId: null, remiseValidee: false, deposerApresLe: null };
  it("suit sa remise en banque", () => {
    expect(etatCheque(cheque, "2026-12-13")).toBe("a_remettre");
    expect(etatCheque({ ...cheque, remiseId: 4 }, "2026-12-13")).toBe("en_preparation");
    expect(etatCheque({ ...cheque, remiseId: 4, remiseValidee: true }, "2026-12-13")).toBe("remis");
    expect(etatCheque({ ...cheque, remiseId: 4, remiseValidee: true, rejete: true }, "2026-12-13")).toBe("rejete");
    expect(etatCheque({ ...cheque, rejete: true, annule: true }, "2026-12-13")).toBe("annule");
  });

  it("attend la date d'un chèque à encaissement différé", () => {
    expect(etatCheque({ ...cheque, deposerApresLe: "2026-12-20" }, "2026-12-13")).toBe("differe");
    expect(etatCheque({ ...cheque, deposerApresLe: "2026-12-13" }, "2026-12-13")).toBe("a_remettre");
  });
});

describe("dates des relevés et des états", () => {
  it("date locale au format ISO", () => {
    expect(jourIso(new Date(2026, 0, 5))).toBe("2026-01-05");
  });

  it("décale d'un nombre de jours, mois et années compris", () => {
    expect(plusJours("2026-12-13", 45)).toBe("2027-01-27");
    expect(plusJours("2026-03-01", -1)).toBe("2026-02-28");
    expect(plusJours("2028-03-01", -1)).toBe("2028-02-29");
    expect(plusJours("2026-12-13", 0)).toBe("2026-12-13");
  });

  it("début de l'année", () => {
    expect(debutAnnee("2026-12-13")).toBe("2026-01-01");
  });
});
