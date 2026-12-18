import { registerLocaleData } from "@angular/common";
import localeFr from "@angular/common/locales/fr";

import {
  LigneLettrage,
  libelleFormatEchange,
  LigneReleve,
  lienDepuisOperation,
  totauxPointage,
  TiersRef,
  actionsSelection,
  bornesMois,
  codeLettrage,
  jusquAuPropose,
  etatEcriture,
  genreTiers,
  messageActualisation,
  periodeParDefaut,
  pieceSuivante,
  positionErreur,
  texteExercice,
  texteMois,
  texteMontant,
  texteSolde,
  tiersSaisi,
  totauxSaisie,
} from "./compta.model";

// Les dates passent par les formats de la langue, comme dans app.config.ts.
registerLocaleData(localeFr);

describe("comptabilité", () => {
  it("dit l'état d'une écriture", () => {
    expect(etatEcriture({ validee: false, role: "normale" }).libelle).toBe("Provisoire");
    expect(etatEcriture({ validee: true, role: "normale" }).libelle).toBe("Validée");
    expect(etatEcriture({ validee: false, role: "contrepassation" }).libelle).toBe("Contre-passation");
  });

  it("annonce les exercices créés", () => {
    const vide = { creees: 0, modifiees: 0, supprimees: 0, contrepassations: 0, exercicesCrees: [] };
    expect(messageActualisation(vide)).toBeNull();
    expect(messageActualisation({ ...vide, exercicesCrees: ["du 01/01/2027 au 31/12/2027"] })).toBe("Exercice comptable créé du 01/01/2027 au 31/12/2027.");
  });

  it("écrit un exercice", () => {
    expect(texteExercice("2026-01-01|2026-12-31")).toBe("du 01/01/2026 au 31/12/2026");
  });

  it("dit quel tiers un compte accepte", () => {
    expect(genreTiers("411")).toBe("client");
    expect(genreTiers("4117")).toBe("client");
    expect(genreTiers("401")).toBe("fournisseur");
    expect(genreTiers("512")).toBeNull();
  });

  it("retrouve le tiers tapé, par son code ou « code · nom »", () => {
    const tiers: TiersRef[] = [
      { genre: "client", id: 1, code: "CLI0001", nom: "Durand", collectif: "411", archive: false },
      { genre: "fournisseur", id: 2, code: "FRS0001", nom: "Bois & Co", collectif: "401", archive: false },
    ];
    expect(tiersSaisi(tiers, "client", "cli0001")?.id).toBe(1);
    expect(tiersSaisi(tiers, "client", "CLI0001 · Durand")?.id).toBe(1);
    expect(tiersSaisi(tiers, "client", "FRS0001")).toBeNull();
    expect(tiersSaisi(tiers, null, "FRS0001 · Bois & Co")?.genre).toBe("fournisseur");
    expect(tiersSaisi(tiers, null, " ")).toBeNull();
  });

  it("totalise une saisie et propose la pièce suivante", () => {
    expect(totauxSaisie([{ debit: 1250, credit: 0 }, { debit: 0, credit: 1000 }])).toEqual({ debit: 1250, credit: 1000, ecart: 250 });
    expect(pieceSuivante("OD-009")).toBe("OD-010");
    expect(pieceSuivante("REL12")).toBe("REL13");
    expect(pieceSuivante("Frais")).toBe("");
    expect(texteMontant(123400)).toBe("1234,00");
    expect(texteMontant(5)).toBe("0,05");
  });

  it("situe une erreur de saisie", () => {
    expect(positionErreur("lignes.2.compte")).toEqual({ piece: null, ligne: 2 });
    expect(positionErreur("pieces.1.lignes.0.debit")).toEqual({ piece: 1, ligne: 0 });
    expect(positionErreur("pieces.3.date")).toEqual({ piece: 3, ligne: null });
    expect(positionErreur("date")).toEqual({ piece: null, ligne: null });
    expect(positionErreur(undefined)).toEqual({ piece: null, ligne: null });
  });

  it("écrit soldes, mois et périodes des états", () => {
    expect(texteSolde(0)).toBe("0,00");
    expect(texteSolde(123456).endsWith(" D")).toBe(true);
    expect(texteSolde(-500)).toBe("5,00 C");
    expect(texteMois("2026-11")).toBe("novembre 2026");
    expect(bornesMois("2026-02")).toEqual({ du: "2026-02-01", au: "2026-02-28" });
    expect(bornesMois("2028-02").au).toBe("2028-02-29");
    expect(periodeParDefaut("2026-04-01|2027-03-31", "2026-12-14")).toEqual({ du: "2026-04-01", au: "2027-03-31" });
    expect(periodeParDefaut(null, "2026-12-14")).toEqual({ du: "2026-01-01", au: "2026-12-31" });
  });

  it("écrit un code de lettrage, en minuscules s'il est partiel", () => {
    expect(codeLettrage("AB", false)).toBe("AB");
    expect(codeLettrage("AB", true)).toBe("ab");
    expect(codeLettrage(null, true)).toBe("");
  });

  it("dit ce qu'une sélection permet de lettrer ou délettrer", () => {
    const l = (id: number, x: Partial<LigneLettrage> = {}): LigneLettrage => ({
      id,
      ecritureId: id,
      date: "2026-12-01",
      journal: "OD",
      pieceRef: "P",
      libelle: "",
      clientId: 1,
      fournisseurId: null,
      tiersCode: "CLI1",
      debit: 100,
      credit: 0,
      echeance: null,
      lettrage: null,
      partiel: false,
      manuel: false,
      dateLettrage: null,
      validee: false,
      ...x,
    });
    expect(actionsSelection([])).toEqual({ lettrer: false, delettrer: false, raison: null });
    expect(actionsSelection([l(1)]).lettrer).toBe(false);
    expect(actionsSelection([l(1), l(2, { credit: 100, debit: 0 })])).toEqual({ lettrer: true, delettrer: false, raison: null });
    expect(actionsSelection([l(1), l(2, { clientId: 2 })]).raison).toContain("même client");
    expect(actionsSelection([l(1, { lettrage: "AA" }), l(2)]).raison).toContain("affectations");
    expect(actionsSelection([l(1, { lettrage: "AA", manuel: true })])).toEqual({ lettrer: true, delettrer: true, raison: null });
  });

  it("propose de valider jusqu'à la fin du mois dernier", () => {
    expect(jusquAuPropose("2026-12-14", null)).toBe("2026-11-30");
    expect(jusquAuPropose("2026-03-05", "2026-01-31")).toBe("2026-02-28");
    expect(jusquAuPropose("2026-12-14", "2026-11-30")).toBe("2026-12-14");
  });

  it("dit si une sélection se pointe", () => {
    expect(totauxPointage([{ montant: 250 }], [{ montant: 100 }, { montant: 150 }])).toEqual({ releve: 250, ecritures: 250, ecart: 0, pret: true });
    expect(totauxPointage([{ montant: 250 }], [{ montant: 100 }]).pret).toBe(false);
    expect(totauxPointage([], []).pret).toBe(false);
  });

  it("préremplit l'encaissement ou le paiement d'une opération", () => {
    const op = (montant: number): LigneReleve => ({
      id: 7,
      releveId: 1,
      date: "2026-12-05",
      dateValeur: null,
      montant,
      libelle: "VIR",
      reference: "REF1",
      pointageId: null,
      contrepartie: null,
    });
    const s = { compte: null, clientId: 3, echeances: [11, 12], fournisseurId: 4, factures: [21] };
    expect(lienDepuisOperation(op(30_000), 2, s)).toEqual({
      route: "/encaissements/nouveau",
      queryParams: { date: "2026-12-05", banque: 2, releve: 7, reference: "REF1", montant: 30_000, moyen: "virement", client: 3, echeances: "11,12" },
    });
    expect(lienDepuisOperation(op(-5_000), 2, s)).toEqual({
      route: "/paiements-fournisseurs/nouveau",
      queryParams: { date: "2026-12-05", banque: 2, releve: 7, reference: "REF1", fournisseur: 4, factures: "21" },
    });
  });

  it("nomme les formats de l'historique des échanges", () => {
    expect(libelleFormatEchange("fec_provisoire")).toContain("provisoire");
    expect(libelleFormatEchange("ebp_pivot")).toContain("EBP");
    expect(libelleFormatEchange("tableur")).toBe("Tableau CSV ou Excel");
    expect(libelleFormatEchange("autre")).toBe("autre");
  });
});
