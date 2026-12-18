import { depuisUnites, versUnites } from "../calcul/calcul";
import { ecrireValeursStandard, lireValeursStandard } from "./admin.logique";
import { ReglageQuestion, ReglageReponse, ReglagesArticle, ValeurVariable } from "./admin.model";
import { montant, nombreSaisi } from "./configurateur.logique";
import { versDecimaleLocale } from "../i18n/nombres";

/**
 * Réglages d'un article en cours de saisie (étape C6b-2) : nombres et prix gardés tels que
 * tapés, convertis à l'enregistrement.
 */
export interface ReponseReglee extends ReglageReponse {
  prixTexte: string;
}

export interface QuestionReglee extends Omit<ReglageQuestion, "reponses"> {
  minTexte: string;
  maxTexte: string;
  /** Valeurs standard propres à l'article, tapées ; vide : celles du modèle (étape U3). */
  standardsTexte: string;
  reponses: ReponseReglee[];
}

export interface ReglagesSaisis {
  articleId: number;
  designation: string;
  questions: QuestionReglee[];
  variables: ValeurVariable[];
}

const texteNombre = (n: number | null) => (n === null ? "" : versDecimaleLocale(String(n)));

export function reglagesVersSaisie(r: ReglagesArticle): ReglagesSaisis {
  return {
    ...r,
    questions: r.questions.map((q) => ({
      ...q,
      minTexte: texteNombre(q.min),
      maxTexte: texteNombre(q.max),
      standardsTexte: ecrireValeursStandard(q.valeursStandard),
      reponses: q.reponses.map((x) => ({ ...x, prixTexte: x.prix.mode === "fixe" && x.prix.prix !== null ? depuisUnites(x.prix.prix, 4) : "" })),
    })),
  };
}

/** Les réglages à envoyer, ou les erreurs par chemin (`questions.2.max`). */
export function saisieVersReglages(s: ReglagesSaisis): { reglages: ReglagesArticle; erreurs: Record<string, string> } {
  const erreurs: Record<string, string> = {};
  const nombre = (t: string, chemin: string) => {
    if (!t.trim()) return null;
    const n = nombreSaisi(t);
    if (n === null) erreurs[chemin] = $localize`Nombre attendu.`;
    return n;
  };
  const questions: ReglageQuestion[] = s.questions.map((q, i) => {
    const { minTexte, maxTexte, standardsTexte, ...reste } = q;
    const standards = standardsTexte.trim() ? lireValeursStandard(standardsTexte) : null;
    if (standardsTexte.trim() && standards === null) erreurs[`questions.${i}.valeursStandard`] = $localize`:Valeurs standard d'une question numérique:Une valeur n'est pas un nombre : séparez-les par des points-virgules.`;
    return {
      ...reste,
      min: nombre(minTexte, `questions.${i}.min`),
      max: nombre(maxTexte, `questions.${i}.max`),
      valeursStandard: standards,
      defaut: q.defaut?.trim() || null,
      reponses: q.reponses.map(({ prixTexte, ...x }, k) => {
        if (x.prix.mode !== "fixe") return { ...x, prix: { mode: x.prix.mode, prix: null, formule: x.prix.mode === "formule" ? x.prix.formule : null } };
        const p = versUnites(prixTexte, 4);
        if (p === null || p < 0) erreurs[`questions.${i}.reponses.${k}.prix`] = $localize`:Prix d'une réponse pour un article:Indiquez le prix (0 ou plus).`;
        return { ...x, prix: { mode: "fixe", prix: p, formule: null } };
      }),
    };
  });
  return { reglages: { articleId: s.articleId, designation: s.designation, questions, variables: s.variables.map((v) => ({ ...v, valeur: v.valeur?.trim() || null })) }, erreurs };
}

/** Étapes dans l'ordre, avec le rang de chaque question dans la liste. */
export function parEtape(questions: QuestionReglee[]): { etape: string; questions: { q: QuestionReglee; i: number }[] }[] {
  const groupes: { etape: string; questions: { q: QuestionReglee; i: number }[] }[] = [];
  questions.forEach((q, i) => {
    const g = groupes.find((x) => x.etape === q.etape);
    if (g) g.questions.push({ q, i });
    else groupes.push({ etape: q.etape, questions: [{ q, i }] });
  });
  return groupes;
}

/** Le prix de la réponse elle-même, tel que l'article le reprend sans prix propre. */
export function prixDeLaReponse(r: ReglageReponse): string {
  switch (r.prixReponse.mode) {
    case "fixe":
      if (!r.prixReponse.prix) return $localize`:Prix repris par l'article, réponse sans supplément:prix de la réponse (compris)`;
      return $localize`:Prix repris par l'article:prix de la réponse (+ ${montant(r.prixReponse.prix)}:montant:)`;
    case "formule":
      return $localize`:Prix repris par l'article, calculé par une formule:prix de la réponse (formule)`;
    // Au prix de son article (audit : affiché « sans prix »).
    case "article":
      return $localize`:Prix repris par l'article, celui de l'article lié à la réponse:prix de la réponse (celui de son article)`;
    default:
      return $localize`:Réponse sans prix pour cet article:sans prix`;
  }
}
