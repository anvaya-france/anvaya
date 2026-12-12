import cas from "../../../../fixtures/echeances/cas.json";
import {
  apeValide,
  bicValide,
  ibanValide,
  icsValide,
} from "../validation/identifiants";
import { dateEcheance } from "./echeances";
import { nomLegal } from "./parametres.model";

/** Mêmes cas que le test Rust `parametres::reglements::tests::cas_partages_des_echeances`. */
describe("échéances", () => {
  for (const c of cas) {
    it(c.description, () => {
      expect(dateEcheance(c.date, c.jours, c.finDeMois, c.jourDuMois)).toBe(c.attendu);
    });
  }
});

describe("identifiants de l'entreprise", () => {
  it("vérifie APE, IBAN, BIC et ICS comme en Rust", () => {
    expect(apeValide("16.23Z")).toBe(true);
    expect(apeValide("4332A")).toBe(true);
    expect(apeValide("4332")).toBe(false);
    expect(ibanValide("FR7630006000011234567890189")).toBe(true);
    expect(ibanValide("DE89370400440532013000")).toBe(true);
    expect(ibanValide("FR7630006000011234567890188")).toBe(false);
    expect(bicValide("AGRIFRPP")).toBe(true);
    expect(bicValide("AGRIFRPP882")).toBe(true);
    expect(bicValide("AGRI1RPP")).toBe(false);
    expect(icsValide("FR12ZZZ123456")).toBe(true);
    expect(icsValide("FR12ZZZ12345")).toBe(false);
  });

  it("ajoute « EI » au nom d'un entrepreneur individuel", () => {
    expect(nomLegal("Jean Martin", "EI")).toBe("Jean Martin EI");
    expect(nomLegal("Jean Martin EI", "micro")).toBe("Jean Martin EI");
    expect(nomLegal("Atelier du Chêne", "SARL")).toBe("Atelier du Chêne");
  });
});
