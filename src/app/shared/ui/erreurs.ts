import { Injector, afterNextRender } from "@angular/core";
import { AbstractControl, FormArray, FormGroup, ValidationErrors } from "@angular/forms";

import { ErreurApp } from "../../core/commande";

/**
 * Message à afficher pour les erreurs d'un champ.
 * Les validateurs de l'application renvoient directement le message comme valeur ;
 * `personnalises` remplace le message d'une erreur donnée (ex. `{ max: "60 jours maximum" }`).
 */
export function messageErreur(
  erreurs: ValidationErrors | null,
  personnalises: Record<string, string> = {},
): string | null {
  if (!erreurs) return null;
  for (const [cle, valeur] of Object.entries(erreurs)) {
    if (personnalises[cle]) return personnalises[cle];
    if (typeof valeur === "string") return valeur;
    switch (cle) {
      case "required":
        return $localize`Ce champ est obligatoire.`;
      case "email":
        return $localize`Adresse email invalide.`;
      case "min":
        return $localize`La valeur minimale est ${valeur.min}:minimum:.`;
      case "max":
        return $localize`La valeur maximale est ${valeur.max}:maximum:.`;
      case "minlength":
        return $localize`${valeur.requiredLength}:nombre: caractères minimum.`;
      case "maxlength":
        return $localize`${valeur.requiredLength}:nombre: caractères maximum.`;
      case "pattern":
        return $localize`Format invalide.`;
    }
  }
  return $localize`Valeur invalide.`;
}

/**
 * Place une erreur renvoyée par Rust sous le champ concerné (`erreur.champ`).
 * `traduireChemin` adapte le chemin si besoin (ex. index des contacts envoyés).
 * Renvoie `false` si aucun champ ne correspond : afficher alors un message général.
 */
export function appliquerErreurServeur(
  form: AbstractControl,
  erreur: ErreurApp,
  traduireChemin: (chemin: string) => string = (c) => c,
): boolean {
  if (!erreur.champ) return false;
  const control = form.get(traduireChemin(erreur.champ));
  if (!control || control.disabled) return false;
  control.setErrors({ serveur: erreur.message });
  control.markAsTouched();
  return true;
}

/**
 * Retire les erreurs renvoyées par Rust avant un nouvel enregistrement : elles seront
 * redonnées si elles tiennent toujours. Une règle qui porte sur plusieurs champs
 * (ex. « sans chiffrement » selon le serveur) peut avoir été corrigée dans un autre champ
 * que celui qui affiche l'erreur ; sans cela le formulaire resterait bloqué.
 */
export function effacerErreursServeur(control: AbstractControl): void {
  if (control instanceof FormGroup || control instanceof FormArray) {
    for (const enfant of Object.values(control.controls)) effacerErreursServeur(enfant);
  }
  if (control.hasError("serveur")) control.updateValueAndValidity();
}

/** Fait défiler jusqu'au premier champ en erreur et lui donne le focus. */
export function allerALaPremiereErreur(hote: HTMLElement, injector: Injector): void {
  afterNextRender(
    () => {
      const champ = hote.querySelector<HTMLElement>('[aria-invalid="true"]');
      champ?.scrollIntoView({ block: "center", behavior: "smooth" });
      champ?.focus({ preventScroll: true });
    },
    { injector },
  );
}
