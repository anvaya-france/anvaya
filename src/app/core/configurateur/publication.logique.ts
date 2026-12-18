import { selonNombre } from "../i18n/pluriel";
import { EtatPublication, EtatVersion, ResultatCas, StatutCas, VersionModele } from "./admin.model";

/** Brouillon, cas de test et publication des modèles (étape U2) : textes de l'éditeur. */

/** « 2026-12-15 » → « 15/12/2026 » (format court, le même en fr, en-GB et es-ES : `formaterDate(…, "courte")`). */
export function jourFr(iso: string): string {
  const [a, m, j] = iso.slice(0, 10).split("-");
  return j && m && a ? `${j}/${m}/${a}` : iso;
}

export function libelleEtatVersion(e: EtatVersion): string {
  if (e === "en_vigueur") return $localize`:accord avec « version »|État d'une version publiée d'un modèle:En vigueur`;
  if (e === "programmee") return $localize`:accord avec « version »|État d'une version publiée d'un modèle:Programmée`;
  return $localize`:accord avec « version »|État d'une version publiée d'un modèle:Ancienne`;
}

export function libelleStatutCas(s: StatutCas): string {
  return {
    ok: $localize`:Résultat d'un cas de test d'un modèle:Prix attendu`,
    ecart: $localize`:Résultat d'un cas de test d'un modèle:Autre prix`,
    incomplet: $localize`:accord avec « configuration »|Résultat d'un cas de test d'un modèle:Incomplète`,
    erreur: $localize`:Résultat d'un cas de test d'un modèle:Ne s'évalue plus`,
    hors_modele: $localize`:Résultat d'un cas de test d'un modèle:Article retiré du modèle`,
  }[s];
}

/** Un cas qui ne donne pas son prix attendu bloque la publication (sauf un article retiré du modèle). */
export function publicationBloquee(resultats: readonly ResultatCas[]): boolean {
  return resultats.some((r) => r.statut !== "ok" && r.statut !== "hors_modele");
}

export type TonBandeau = "neutre" | "info" | "alerte";

/**
 * Bandeau d'état de l'éditeur : jamais publié (les devis suivent ce qui est enregistré),
 * version en vigueur, modifications non publiées, version programmée.
 */
export function resumePublication(etat: EtatPublication): { texte: string; ton: TonBandeau } | null {
  if (!etat.articles.length) return null;
  const enVigueur: VersionModele | undefined = etat.versions.find((v) => v.etat === "en_vigueur");
  const programmee = etat.versions.filter((v) => v.etat === "programmee").sort((a, b) => a.dateEffet.localeCompare(b.dateEffet))[0];
  // Phrase ajoutée après la première quand une version est programmée.
  const suite = programmee
    ? " " + $localize`:Bandeau de publication d'un modèle:Version ${programmee.numero}:numero: programmée le ${jourFr(programmee.dateEffet)}:date:.`
    : "";
  if (!enVigueur) {
    return { texte: $localize`:Bandeau de publication d'un modèle jamais publié:Jamais publié : les devis utilisent ce que vous enregistrez.` + suite, ton: "neutre" };
  }
  const nonPublies = etat.articles.filter((a) => a.version === null).length;
  const modifie = etat.articles.some((a) => a.modifie);
  const numero = enVigueur.numero;
  const date = jourFr(enVigueur.dateEffet);
  if (modifie) {
    return { texte: $localize`:Bandeau de publication d'un modèle:Modifications non publiées : les devis utilisent la version ${numero}:numero: du ${date}:date:.` + suite, ton: "alerte" };
  }
  if (nonPublies) {
    const texte = selonNombre(nonPublies, {
      one: $localize`:Bandeau de publication d'un modèle:${nonPublies}:nombre: article pas encore publié : les devis utilisent la version ${numero}:numero: du ${date}:date:.`,
      other: $localize`:Bandeau de publication d'un modèle:${nonPublies}:nombre: articles pas encore publiés : les devis utilisent la version ${numero}:numero: du ${date}:date:.`,
    });
    return { texte: texte + suite, ton: "alerte" };
  }
  return { texte: $localize`:Bandeau de publication d'un modèle:Version ${numero}:numero: en vigueur depuis le ${date}:date:.` + suite, ton: "info" };
}
