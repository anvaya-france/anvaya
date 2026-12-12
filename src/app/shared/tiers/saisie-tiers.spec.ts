import { FormArray } from "@angular/forms";

import {
  creerAdresse,
  creerContact,
  indexPrincipal,
  traducteurChemins,
  versAdressePrincipale,
  versAutresAdresses,
  versContacts,
} from "./saisie-tiers";

describe("saisie des tiers", () => {
  it("écarte les contacts vides et garde la position des autres", () => {
    const contacts = new FormArray([
      creerContact({ id: 7, nom: "Roux", prenom: "Nathalie" }),
      creerContact(),
      creerContact({ nom: " Martin ", email: "luc@exemple.fr" }),
    ]);
    const { contacts: envoyes, index } = versContacts(contacts.getRawValue(), 2);
    expect(index).toEqual([0, 2]);
    expect(envoyes.map((c) => [c.id, c.nom, c.principal])).toEqual([
      [7, "Roux", false],
      [null, "Martin", true],
    ]);
  });

  it("garde les identifiants des adresses et ignore les lignes vides", () => {
    const adresses = new FormArray([
      creerAdresse(),
      creerAdresse({ id: 3, type: "facturation", ville: "Lyon", codePostal: "69007", parDefaut: true }),
    ]);
    const { adresses: envoyees, index } = versAutresAdresses(adresses.getRawValue());
    expect(index).toEqual([1]);
    expect(envoyees[0]).toMatchObject({ id: 3, type: "facturation", ville: "Lyon", pays: "France", parDefaut: true });
  });

  it("une adresse commencée sans ville est signalée", () => {
    const a = creerAdresse({ ligne1: "12 rue des Lilas" });
    expect(a.errors).toEqual({ villeRequise: "La ville est obligatoire." });
    a.controls.ville.setValue("Annecy");
    expect(a.valid).toBe(true);
  });

  it("adresse principale vide → null", () => {
    expect(versAdressePrincipale({ ligne1: " ", ligne2: "", codePostal: "", ville: "", pays: "France" })).toBeNull();
    expect(versAdressePrincipale({ ligne1: "", ligne2: "", codePostal: "", ville: "Lyon", pays: "" })).toMatchObject({
      type: "principale",
      ville: "Lyon",
      pays: "France",
    });
  });

  it("traduit les chemins d'erreur du serveur vers les lignes du formulaire", () => {
    const traduire = traducteurChemins({ contacts: [0, 2], autresAdresses: [1] });
    expect(traduire("contacts.1.nom")).toBe("contacts.2.nom");
    expect(traduire("contacts.1")).toBe("contacts.2.nom");
    expect(traduire("autresAdresses.0.ville")).toBe("autresAdresses.1.ville");
    expect(traduire("autresAdresses.0")).toBe("autresAdresses.1.ville");
    expect(traduire("adresse.codePostal")).toBe("adresse.codePostal");
  });

  it("retrouve le contact principal", () => {
    expect(indexPrincipal([])).toBe(0);
    expect(indexPrincipal([{ principal: false }, { principal: true }] as never)).toBe(1);
  });
});
