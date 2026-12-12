import { FormControl, FormGroup } from "@angular/forms";

import {
  codePostalValidator,
  compacter,
  contactValidator,
  emailValidator,
  rnaValidator,
  siretValide,
  siretValidator,
  tvaFr,
  tvaValidator,
} from "./validators";

/** Mêmes valeurs de référence que les tests Rust (src-tauri/src/clients/validation.rs). */
describe("validateurs client", () => {
  it("compacte les identifiants", () => {
    expect(compacter(" fr 44 732 829 320 ")).toBe("FR44732829320");
    expect(compacter(null)).toBe("");
  });

  it("vérifie la clé de Luhn du SIRET", () => {
    expect(siretValide("73282932000074")).toBe(true);
    expect(siretValide("44306184100047")).toBe(true);
    expect(siretValide("73282932000075")).toBe(false);
    expect(siretValide("7328293200007")).toBe(false);
  });

  it("applique l'exception La Poste", () => {
    expect(siretValide("35600000000048")).toBe(true);
    expect(siretValide("35600000000001")).toBe(true);
    expect(siretValide("35600000000002")).toBe(false);
  });

  it("déduit le numéro de TVA du SIREN", () => {
    expect(tvaFr("732829320")).toBe("FR44732829320");
    expect(tvaFr("443061841")).toBe("FR64443061841");
    expect(tvaFr("12345")).toBeNull();
  });

  it("valide le champ SIRET", () => {
    expect(siretValidator(new FormControl(""))).toBeNull();
    expect(siretValidator(new FormControl("732 829 320 00074"))).toBeNull();
    expect(siretValidator(new FormControl("123"))).toEqual({ siret: expect.stringContaining("14 chiffres") });
    expect(siretValidator(new FormControl("73282932000075"))).toEqual({
      siret: expect.stringContaining("clé de contrôle"),
    });
  });

  it("rapproche le numéro de TVA du SIRET voisin", () => {
    const groupe = new FormGroup({
      siret: new FormControl("44306184100047"),
      tvaIntracom: new FormControl("FR44732829320"),
    });
    expect(tvaValidator(groupe.controls.tvaIntracom)).toEqual({
      tva: expect.stringContaining("ne correspond pas"),
    });
    groupe.controls.siret.setValue("73282932000074");
    expect(tvaValidator(groupe.controls.tvaIntracom)).toBeNull();
    expect(tvaValidator(new FormControl("FR45732829320"))).toEqual({ tva: expect.stringContaining("clé") });
    expect(tvaValidator(new FormControl("BE0123456789"))).toBeNull();
  });

  it("valide RNA, email et code postal", () => {
    expect(rnaValidator(new FormControl("w751234567"))).toBeNull();
    expect(rnaValidator(new FormControl("751234567"))).not.toBeNull();
    expect(emailValidator(new FormControl("contact@exemple.fr"))).toBeNull();
    expect(emailValidator(new FormControl("contact@exemple"))).not.toBeNull();

    const adresse = new FormGroup({ pays: new FormControl("France"), codePostal: new FormControl("6900") });
    expect(codePostalValidator(adresse.controls.codePostal)).not.toBeNull();
    adresse.controls.pays.setValue("Belgique");
    expect(codePostalValidator(adresse.controls.codePostal)).toBeNull();
  });

  it("exige un nom pour une ligne de contact commencée", () => {
    const contact = (v: Record<string, string>) =>
      new FormGroup(
        Object.fromEntries(
          ["nom", "prenom", "fonction", "email", "telephone"].map((k) => [k, new FormControl(v[k] ?? "")]),
        ),
      );
    expect(contactValidator(contact({}))).toBeNull();
    expect(contactValidator(contact({ prenom: "Claire" }))).toEqual({ nomRequis: expect.any(String) });
    expect(contactValidator(contact({ prenom: "Claire", nom: "Moreau" }))).toBeNull();
  });
});
