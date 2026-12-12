import { FormArray, FormControl, FormGroup, Validators } from "@angular/forms";
import { describe, expect, it } from "vitest";

import { appliquerErreurServeur, effacerErreursServeur } from "./erreurs";

describe("erreurs renvoyées par Rust", () => {
  const formulaire = () =>
    new FormGroup({
      serveur: new FormControl("smtp.exemple.fr", { nonNullable: true }),
      securite: new FormControl("aucune", { nonNullable: true }),
      lignes: new FormArray([new FormGroup({ code: new FormControl("", { nonNullable: true, validators: Validators.required }) })]),
    });

  it("une erreur posée sur un champ bloque le formulaire", () => {
    const form = formulaire();
    form.controls.lignes.at(0).controls.code.setValue("A");
    expect(appliquerErreurServeur(form, { type: "validation", message: "Sans chiffrement : serveur local seulement.", champ: "securite" })).toBe(true);
    expect(form.invalid).toBe(true);
    expect(form.controls.securite.errors).toEqual({ serveur: "Sans chiffrement : serveur local seulement." });
  });

  it("corrigée dans un autre champ, l'erreur est retirée avant le nouvel enregistrement", () => {
    const form = formulaire();
    form.controls.lignes.at(0).controls.code.setValue("A");
    appliquerErreurServeur(form, { type: "validation", message: "Refusé", champ: "securite" });
    form.controls.serveur.setValue("127.0.0.1");
    expect(form.invalid).toBe(true); // l'erreur reste affichée tant qu'on n'enregistre pas
    effacerErreursServeur(form);
    expect(form.controls.securite.errors).toBeNull();
    expect(form.valid).toBe(true);
  });

  it("les erreurs locales restent, y compris dans les lignes", () => {
    const form = formulaire();
    appliquerErreurServeur(form, { type: "validation", message: "Code inconnu", champ: "lignes.0.code" });
    effacerErreursServeur(form);
    expect(form.controls.lignes.at(0).controls.code.errors).toEqual({ required: true });
    expect(form.invalid).toBe(true);
  });
});
