import { FormControl, FormGroup, Validators } from "@angular/forms";

import { codePostalValidator, contactValidator, emailValidator } from "../../core/clients/validators";
import { Adresse, Contact, TypeAdresse } from "../../core/tiers/tiers.model";

/**
 * Formulaires d'adresses et de contacts communs aux fiches clients et fournisseurs :
 * création des groupes, conversion vers la saisie envoyée à Rust (lignes vides écartées),
 * et traduction des chemins d'erreur renvoyés par Rust vers les lignes du formulaire.
 */

const texte = (v: string) => v.trim() || null;
const champ = (v = "") => new FormControl(v, { nonNullable: true });

// --- Adresse principale --------------------------------------------------------------

export type AdressePrincipaleForm = FormGroup<{
  ligne1: FormControl<string>;
  ligne2: FormControl<string>;
  codePostal: FormControl<string>;
  ville: FormControl<string>;
  pays: FormControl<string>;
}>;

export function creerAdressePrincipale(a: Adresse | null = null): AdressePrincipaleForm {
  return new FormGroup({
    ligne1: champ(a?.ligne1 ?? ""),
    ligne2: champ(a?.ligne2 ?? ""),
    codePostal: new FormControl(a?.codePostal ?? "", { nonNullable: true, validators: [codePostalValidator] }),
    ville: champ(a?.ville ?? ""),
    // Pays d'établissement du tiers (code ISO), tenu à jour par le formulaire de la fiche.
    pays: champ(a?.pays ?? "FR"),
  });
}

export function versAdressePrincipale(v: AdressePrincipaleForm["value"]): Adresse | null {
  const a: Adresse = {
    id: null,
    type: "principale",
    libelle: null,
    destinataire: null,
    ligne1: texte(v.ligne1 ?? ""),
    ligne2: texte(v.ligne2 ?? ""),
    codePostal: texte(v.codePostal ?? ""),
    ville: texte(v.ville ?? ""),
    pays: texte(v.pays ?? "") ?? "FR",
    parDefaut: false,
  };
  return a.ligne1 || a.ligne2 || a.codePostal || a.ville ? a : null;
}

// --- Adresses supplémentaires -----------------------------------------------------------

export type AdresseForm = FormGroup<{
  id: FormControl<number | null>;
  type: FormControl<TypeAdresse>;
  libelle: FormControl<string>;
  destinataire: FormControl<string>;
  ligne1: FormControl<string>;
  ligne2: FormControl<string>;
  codePostal: FormControl<string>;
  ville: FormControl<string>;
  pays: FormControl<string>;
  parDefaut: FormControl<boolean>;
}>;

/** Une adresse commencée doit avoir une ville. */
function adresseValidator(groupe: AdresseForm): { villeRequise: string } | null {
  const v = groupe.getRawValue();
  const commencee = [v.libelle, v.destinataire, v.ligne1, v.ligne2, v.codePostal].some((x) => x.trim());
  return commencee && !v.ville.trim() ? { villeRequise: $localize`La ville est obligatoire.` } : null;
}

export function creerAdresse(a: Partial<Adresse> = {}): AdresseForm {
  const groupe: AdresseForm = new FormGroup({
    id: new FormControl<number | null>(a.id ?? null),
    type: new FormControl<TypeAdresse>(a.type ?? "livraison", { nonNullable: true }),
    libelle: champ(a.libelle ?? ""),
    destinataire: champ(a.destinataire ?? ""),
    ligne1: champ(a.ligne1 ?? ""),
    ligne2: champ(a.ligne2 ?? ""),
    codePostal: new FormControl(a.codePostal ?? "", { nonNullable: true, validators: [codePostalValidator] }),
    ville: champ(a.ville ?? ""),
    pays: new FormControl(a.pays ?? "FR", { nonNullable: true, validators: [Validators.required] }),
    parDefaut: new FormControl(a.parDefaut ?? false, { nonNullable: true }),
  });
  groupe.addValidators(() => adresseValidator(groupe));
  groupe.updateValueAndValidity({ emitEvent: false });
  return groupe;
}

export function adresseVide(v: AdresseForm["value"]): boolean {
  return ![v.libelle, v.destinataire, v.ligne1, v.ligne2, v.codePostal, v.ville].some((x) => (x ?? "").trim());
}

/** Adresses à envoyer et, pour chacune, sa position dans le formulaire. */
export function versAutresAdresses(valeurs: AdresseForm["value"][]): { adresses: Adresse[]; index: number[] } {
  const lignes = valeurs.map((v, i) => ({ v, i })).filter(({ v }) => !adresseVide(v));
  return {
    index: lignes.map((l) => l.i),
    adresses: lignes.map(({ v }) => ({
      id: v.id ?? null,
      type: v.type ?? "livraison",
      libelle: texte(v.libelle ?? ""),
      destinataire: texte(v.destinataire ?? ""),
      ligne1: texte(v.ligne1 ?? ""),
      ligne2: texte(v.ligne2 ?? ""),
      codePostal: texte(v.codePostal ?? ""),
      ville: texte(v.ville ?? ""),
      pays: texte(v.pays ?? "") ?? "FR",
      parDefaut: v.parDefaut ?? false,
    })),
  };
}

// --- Contacts --------------------------------------------------------------------------

export type ContactForm = FormGroup<{
  id: FormControl<number | null>;
  civilite: FormControl<"" | "M." | "Mme">;
  nom: FormControl<string>;
  prenom: FormControl<string>;
  fonction: FormControl<string>;
  service: FormControl<string>;
  email: FormControl<string>;
  telephone: FormControl<string>;
  mobile: FormControl<string>;
}>;

export function creerContact(ct: Partial<Contact> = {}): ContactForm {
  return new FormGroup(
    {
      id: new FormControl<number | null>(ct.id ?? null),
      civilite: new FormControl<"" | "M." | "Mme">(ct.civilite ?? "", { nonNullable: true }),
      nom: champ(ct.nom ?? ""),
      prenom: champ(ct.prenom ?? ""),
      fonction: champ(ct.fonction ?? ""),
      service: champ(ct.service ?? ""),
      email: new FormControl(ct.email ?? "", { nonNullable: true, validators: [emailValidator] }),
      telephone: champ(ct.telephone ?? ""),
      mobile: champ(ct.mobile ?? ""),
    },
    { validators: contactValidator },
  );
}

export function contactVide(v: ContactForm["value"]): boolean {
  return ![v.nom, v.prenom, v.fonction, v.service, v.email, v.telephone, v.mobile].some((x) => (x ?? "").trim());
}

/** Contacts à envoyer (le principal désigné par son index) et leur position dans le formulaire. */
export function versContacts(valeurs: ContactForm["value"][], principal: number): { contacts: Contact[]; index: number[] } {
  const lignes = valeurs.map((v, i) => ({ v, i })).filter(({ v }) => !contactVide(v));
  return {
    index: lignes.map((l) => l.i),
    contacts: lignes.map(({ v, i }) => ({
      id: v.id ?? null,
      civilite: v.civilite || null,
      nom: texte(v.nom ?? ""),
      prenom: texte(v.prenom ?? ""),
      fonction: texte(v.fonction ?? ""),
      service: texte(v.service ?? ""),
      email: texte(v.email ?? ""),
      telephone: texte(v.telephone ?? ""),
      mobile: texte(v.mobile ?? ""),
      principal: i === principal,
    })),
  };
}

/** Position du contact principal dans une liste lue en base (0 par défaut). */
export const indexPrincipal = (contacts: readonly Contact[]) => Math.max(0, contacts.findIndex((c) => c.principal));

// --- Erreurs du serveur ------------------------------------------------------------------

/**
 * Rust numérote les lignes envoyées ; le formulaire peut contenir des lignes vides.
 * Traduit `contacts.1.nom` ou `autresAdresses.0.ville` vers la ligne du formulaire.
 * Une erreur sur la ligne entière (`contacts.1`) est placée sur son champ « nom » / « ville ».
 */
export function traducteurChemins(index: { contacts?: number[]; autresAdresses?: number[] }): (chemin: string) => string {
  return (chemin) => {
    const m = /^(contacts|autresAdresses)\.(\d+)(?:\.(.+))?$/.exec(chemin);
    if (!m) return chemin;
    const [, liste, i, champ] = m;
    const ligne = (liste === "contacts" ? index.contacts : index.autresAdresses)?.[Number(i)] ?? Number(i);
    return `${liste}.${ligne}.${champ ?? (liste === "contacts" ? "nom" : "ville")}`;
  };
}
