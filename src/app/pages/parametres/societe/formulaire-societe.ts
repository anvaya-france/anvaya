import { FormArray, FormControl, FormGroup, ValidatorFn, Validators } from "@angular/forms";

import { Activite } from "../../../core/parametres/activite";
import { FORMES_AVEC_CAPITAL, FormeJuridique, Qualification, Societe } from "../../../core/parametres/parametres.model";
import {
  apeValidator,
  codePostalValidator,
  emailValidator,
  icsValidator,
  siretValidator,
  tvaValidator,
} from "../../../core/validation/identifiants";

const texte = (validateurs: ValidatorFn[] = []) => new FormControl("", { nonNullable: true, validators: validateurs });

/** Ligne de qualification (étape G3) : le nom est obligatoire. */
export function ligneQualification(q?: Qualification) {
  return new FormGroup({
    nom: new FormControl(q?.nom ?? "", { nonNullable: true, validators: [Validators.required] }),
    numero: new FormControl(q?.numero ?? "", { nonNullable: true }),
    domaine: new FormControl(q?.domaine ?? "", { nonNullable: true }),
    valideJusquAu: new FormControl(q?.valideJusquAu ?? "", { nonNullable: true }),
  });
}

/** Formulaire de la fiche entreprise, partagé par l'assistant et Préférences › Société. */
export function creerFormulaireSociete() {
  return new FormGroup({
    formeJuridique: new FormControl<FormeJuridique>("EI", { nonNullable: true }),
    raisonSociale: texte([Validators.required]),
    nomCommercial: texte(),
    siret: texte([siretValidator]),
    tvaIntracom: texte([tvaValidator]),
    codeApe: texte([apeValidator]),
    immatriculation: texte(),
    /** En euros dans le formulaire, en centimes en base. */
    capital: new FormControl<number | null>(null, [Validators.min(0)]),
    adresseLigne1: texte(),
    adresseLigne2: texte(),
    codePostal: texte([codePostalValidator]),
    ville: texte(),
    pays: new FormControl("France", { nonNullable: true }), // i18n-ignorer : valeur enregistrée (pays de la société)
    telephone: texte(),
    email: texte([emailValidator]),
    siteWeb: texte(),
    regimeTva: new FormControl<"normal" | "franchise">("normal", { nonNullable: true }),
    activite: new FormControl<Activite>("travaux", { nonNullable: true }),
    /** Métier principal ("" : pas encore choisi). */
    metier: texte(),
    autresMetiers: new FormControl<string[]>([], { nonNullable: true }),
    tvaSurDebits: new FormControl(false, { nonNullable: true }),
    assuranceNom: texte(),
    assuranceAdresse: texte(),
    assurancePolice: texte(),
    assuranceZone: texte(),
    mediateurNom: texte(),
    mediateurSite: texte(),
    qualifications: new FormArray<ReturnType<typeof ligneQualification>>([]),
    ics: texte([icsValidator]),
  });
}

export type FormulaireSociete = ReturnType<typeof creerFormulaireSociete>;

/** Charge la fiche dans le formulaire (sans le marquer comme modifié). */
export function remplirSociete(form: FormulaireSociete, s: Societe): void {
  const t = (v: string | null) => v ?? "";
  const lignes = form.controls.qualifications;
  lignes.clear({ emitEvent: false });
  for (const q of s.qualifications ?? []) lignes.push(ligneQualification(q), { emitEvent: false });
  form.reset({
    formeJuridique: s.formeJuridique,
    raisonSociale: s.raisonSociale,
    nomCommercial: t(s.nomCommercial),
    siret: t(s.siret),
    tvaIntracom: t(s.tvaIntracom),
    codeApe: t(s.codeApe),
    immatriculation: t(s.immatriculation),
    capital: s.capital === null ? null : s.capital / 100,
    adresseLigne1: t(s.adresseLigne1),
    adresseLigne2: t(s.adresseLigne2),
    codePostal: t(s.codePostal),
    ville: t(s.ville),
    pays: s.pays ?? "France", // i18n-ignorer : valeur enregistrée
    telephone: t(s.telephone),
    email: t(s.email),
    siteWeb: t(s.siteWeb),
    regimeTva: s.regimeTva,
    activite: s.activite ?? "travaux",
    metier: t(s.metier),
    autresMetiers: s.autresMetiers ?? [],
    tvaSurDebits: s.tvaSurDebits,
    assuranceNom: t(s.assuranceNom),
    assuranceAdresse: t(s.assuranceAdresse),
    assurancePolice: t(s.assurancePolice),
    assuranceZone: t(s.assuranceZone),
    mediateurNom: t(s.mediateurNom),
    mediateurSite: t(s.mediateurSite),
    ics: t(s.ics),
  });
}

/** Valeurs du formulaire → fiche à envoyer (champs vides → `null`, capital en centimes). */
export function versSociete(form: FormulaireSociete): Societe {
  const v = form.getRawValue();
  const t = (s: string) => s.trim() || null;
  return {
    formeJuridique: v.formeJuridique,
    raisonSociale: v.raisonSociale.trim(),
    nomCommercial: t(v.nomCommercial),
    siret: t(v.siret),
    tvaIntracom: t(v.tvaIntracom),
    codeApe: t(v.codeApe),
    immatriculation: t(v.immatriculation),
    capital: FORMES_AVEC_CAPITAL.includes(v.formeJuridique) && v.capital !== null ? Math.round(v.capital * 100) : null,
    adresseLigne1: t(v.adresseLigne1),
    adresseLigne2: t(v.adresseLigne2),
    codePostal: t(v.codePostal),
    ville: t(v.ville),
    pays: t(v.pays),
    telephone: t(v.telephone),
    email: t(v.email),
    siteWeb: t(v.siteWeb),
    regimeTva: v.regimeTva,
    activite: v.activite,
    metier: v.activite === "travaux" ? t(v.metier) : null,
    autresMetiers: v.activite === "travaux" ? v.autresMetiers.filter((m) => m !== v.metier) : [],
    tvaSurDebits: v.tvaSurDebits,
    assuranceNom: t(v.assuranceNom),
    assuranceAdresse: t(v.assuranceAdresse),
    assurancePolice: t(v.assurancePolice),
    assuranceZone: t(v.assuranceZone),
    mediateurNom: t(v.mediateurNom),
    mediateurSite: t(v.mediateurSite),
    qualifications: v.qualifications.map((q) => ({
      nom: q.nom.trim(),
      numero: t(q.numero),
      domaine: t(q.domaine),
      valideJusquAu: t(q.valideJusquAu),
    })),
    ics: t(v.ics),
  };
}
