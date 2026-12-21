import { ValidatorFn } from "@angular/forms";

import { estPaysFrance } from "../pays/pays";

/*
 * Contrôle des identifiants (SIRET, TVA, RNA, APE, IBAN, BIC, ICS, email, code postal).
 * Miroir de src-tauri/src/commun/identifiants.rs, pour signaler les erreurs dès la saisie ;
 * la validation Rust reste la référence au moment de l'enregistrement.
 * La valeur de chaque erreur est le message à afficher.
 */

/** Retire les espaces et met en majuscules (SIRET, TVA, RNA). */
export function compacter(valeur: string | null | undefined): string {
  return (valeur ?? "").replace(/\s+/g, "").toUpperCase();
}

/** SIRET : 14 chiffres, clé de Luhn ; exception La Poste (SIREN 356000000). */
export function siretValide(siret: string): boolean {
  if (!/^\d{14}$/.test(siret)) return false;
  const chiffres = [...siret].map(Number);
  const luhn = chiffres.reduce((somme, d, i) => {
    if (i % 2 !== 0) return somme + d;
    const x = d * 2;
    return somme + (x > 9 ? x - 9 : x);
  }, 0);
  const somme = chiffres.reduce((s, d) => s + d, 0);
  return luhn % 10 === 0 || (siret.startsWith("356000000") && somme % 5 === 0);
}

/** Numéro de TVA intracommunautaire français déduit d'un SIREN. */
export function tvaFr(siren: string): string | null {
  if (!/^\d{9}$/.test(siren)) return null;
  const cle = (12 + 3 * (Number(siren) % 97)) % 97;
  return `FR${String(cle).padStart(2, "0")}${siren}`;
}

/** Le pays (code « FR », nom « France » ou vide) désigne-t-il la France ? */
export function estFrance(pays: string | null | undefined): boolean {
  return estPaysFrance(pays);
}

export const siretValidator: ValidatorFn = (c) => {
  const v = compacter(c.value);
  if (!v) return null;
  if (!/^\d{14}$/.test(v)) return { siret: $localize`Le SIRET doit comporter 14 chiffres.` };
  if (!siretValide(v)) return { siret: $localize`Ce numéro SIRET n'est pas valide (clé de contrôle incorrecte).` };
  return null;
};

/** Vérifie le format, la clé française et la cohérence avec le SIRET voisin. */
export const tvaValidator: ValidatorFn = (c) => {
  const v = compacter(c.value);
  if (!v) return null;
  if (!/^[A-Z]{2}[0-9A-Z]{2,13}$/.test(v)) {
    return { tva: $localize`Numéro de TVA invalide : code pays (2 lettres) suivi de 2 à 13 caractères.` };
  }
  if (!v.startsWith("FR")) return null;
  const m = /^FR([0-9A-Z]{2})(\d{9})$/.exec(v);
  if (!m) {
    return { tva: $localize`Un numéro de TVA français comporte FR, une clé de 2 caractères et les 9 chiffres du SIREN.` };
  }
  const [, cle, siren] = m;
  if (/^\d{2}$/.test(cle) && tvaFr(siren) !== v) {
    return { tva: $localize`La clé de ce numéro de TVA est incorrecte.` };
  }
  const siret = compacter(c.parent?.get("siret")?.value);
  if (siret && c.parent?.get("siret")?.enabled && !siret.startsWith(siren)) {
    return { tva: $localize`Ce numéro de TVA ne correspond pas au SIREN du SIRET saisi.` };
  }
  return null;
};

export const rnaValidator: ValidatorFn = (c) => {
  const v = compacter(c.value);
  if (!v || /^W[0-9A-Z]{9}$/.test(v)) return null;
  return { rna: $localize`Le numéro RNA commence par W suivi de 9 caractères (ex. W751234567).` };
};

export const emailValidator: ValidatorFn = (c) => {
  const v = String(c.value ?? "").trim();
  if (!v) return null;
  return /^[^\s@]+@[^\s@.][^\s@]*\.[^\s@]*[^\s@.]$/.test(v) ? null : { email: $localize`Adresse email invalide.` };
};

/** Code postal à 5 chiffres lorsque le pays (champ voisin) est la France. */
export const codePostalValidator: ValidatorFn = (c) => {
  const v = String(c.value ?? "").replace(/\s+/g, "");
  if (!v || !estFrance(c.parent?.get("pays")?.value) || /^\d{5}$/.test(v)) return null;
  return { codePostal: $localize`Le code postal doit comporter 5 chiffres.` };
};

/** Code APE (NAF) : 4 chiffres et une lettre, avec ou sans point (« 16.23Z »). */
export function apeValide(ape: string): boolean {
  return /^\d{2}\.?\d{2}[A-Z]$/.test(ape);
}

/** IBAN : 15 à 34 caractères, clé modulo 97 (ISO 13616). */
export function ibanValide(iban: string): boolean {
  if (!/^[A-Z]{2}\d{2}[A-Z0-9]{11,30}$/.test(iban)) return false;
  const reordonne = iban.slice(4) + iban.slice(0, 4);
  let reste = 0;
  for (const c of reordonne) {
    const valeur = parseInt(c, 36).toString();
    for (const chiffre of valeur) reste = (reste * 10 + Number(chiffre)) % 97;
  }
  return reste === 1;
}

/** BIC : 8 ou 11 caractères. */
export function bicValide(bic: string): boolean {
  return /^[A-Z]{6}[A-Z0-9]{2}([A-Z0-9]{3})?$/.test(bic);
}

/** Identifiant créancier SEPA français : FR12ZZZ123456. */
export function icsValide(ics: string): boolean {
  return /^FR\d{2}[A-Z0-9]{3}\d{6}$/.test(ics);
}

const validateur =
  (test: (v: string) => boolean, cle: string, message: string): ValidatorFn =>
  (c) => {
    const v = compacter(c.value);
    return !v || test(v) ? null : { [cle]: message };
  };

export const apeValidator = validateur(apeValide, "ape", $localize`Le code APE comporte 4 chiffres et une lettre (ex. 16.23Z).`);
export const ibanValidator = validateur(ibanValide, "iban", $localize`Cet IBAN n'est pas valide (vérifiez les caractères et la clé).`);
export const bicValidator = validateur(bicValide, "bic", $localize`Le BIC comporte 8 ou 11 caractères (ex. AGRIFRPP882).`);
export const icsValidator = validateur(icsValide, "ics", $localize`L'identifiant créancier SEPA a la forme FR12ZZZ123456.`);
