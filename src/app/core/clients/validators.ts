import { AbstractControl, ValidationErrors } from "@angular/forms";

/* Validateurs du formulaire client : identifiants communs + règle propre aux contacts. */
export * from "../validation/identifiants";

/** Une ligne de contact commencée doit avoir un nom. */
export function contactValidator(groupe: AbstractControl): ValidationErrors | null {
  const v = groupe.value as Record<string, string>;
  const commence = ["prenom", "fonction", "service", "email", "telephone", "mobile"].some((k) => (v[k] ?? "").trim());
  return commence && !(v["nom"] ?? "").trim() ? { nomRequis: $localize`Le nom du contact est obligatoire.` } : null;
}
