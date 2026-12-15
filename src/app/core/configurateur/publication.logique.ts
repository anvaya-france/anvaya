import { EtatPublication, EtatVersion, ResultatCas, StatutCas, VersionModele } from "./admin.model";

/** Brouillon, cas de test et publication des modèles (étape U2) : textes de l'éditeur. */

/** « 2026-12-15 » → « 15/12/2026 ». */
export function jourFr(iso: string): string {
  const [a, m, j] = iso.slice(0, 10).split("-");
  return j && m && a ? `${j}/${m}/${a}` : iso;
}

export function libelleEtatVersion(e: EtatVersion): string {
  return e === "en_vigueur" ? "En vigueur" : e === "programmee" ? "Programmée" : "Ancienne";
}

export function libelleStatutCas(s: StatutCas): string {
  return { ok: "Prix attendu", ecart: "Autre prix", incomplet: "Incomplète", erreur: "Ne s'évalue plus", hors_modele: "Article retiré du modèle" }[s];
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
  const suite = programmee ? ` Version ${programmee.numero} programmée le ${jourFr(programmee.dateEffet)}.` : "";
  if (!enVigueur) {
    return { texte: `Jamais publié : les devis utilisent ce que vous enregistrez.${suite}`, ton: "neutre" };
  }
  const nonPublies = etat.articles.filter((a) => a.version === null).length;
  const modifie = etat.articles.some((a) => a.modifie);
  if (modifie || nonPublies) {
    const raison = modifie ? "Modifications non publiées" : `${nonPublies} article${nonPublies > 1 ? "s" : ""} pas encore publié${nonPublies > 1 ? "s" : ""}`;
    return { texte: `${raison} : les devis utilisent la version ${enVigueur.numero} du ${jourFr(enVigueur.dateEffet)}.${suite}`, ton: "alerte" };
  }
  return { texte: `Version ${enVigueur.numero} en vigueur depuis le ${jourFr(enVigueur.dateEffet)}.${suite}`, ton: "info" };
}
