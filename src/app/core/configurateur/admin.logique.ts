import { UsageExpression } from "../expressions/expression.model";
import { ActionRegle, DessinReponse, ElementModele, SaisieReponse } from "./admin.model";
import { Visuel } from "./configurateur.model";
import { localeCourante } from "../i18n/langue";
import { versPointDecimal } from "../i18n/nombres";

export function dessinVide(): DessinReponse {
  return {
    ouverture: null,
    vantaux: null,
    couleur: null,
    cibleCouleur: null,
    couleurExterieure: null,
    remplissage: null,
    poignee: null,
    croisillonsH: null,
    croisillonsV: null,
    imposteOuverture: null,
  };
}

/** Visuel de la vignette d'une réponse (comme le serveur : image, ouverture, vantaux, couleur). */
export function visuelDeReponse(r: Pick<SaisieReponse, "mediaId" | "dessin">): Visuel | null {
  if (r.mediaId) return { genre: "image", mediaId: r.mediaId };
  if (r.dessin.ouverture) return { genre: "ouverture", ouverture: r.dessin.ouverture };
  if (r.dessin.vantaux && r.dessin.vantaux >= 1 && r.dessin.vantaux <= 8) return { genre: "vantaux", nombre: r.dessin.vantaux };
  if (r.dessin.couleur && /^#[0-9a-fA-F]{6}$/.test(r.dessin.couleur)) return { genre: "couleur", couleur: r.dessin.couleur };
  return null;
}

/** Ce qu'une action de règle demande : la cible, l'usage de la valeur, un message. */
export function champsDeLAction(action: ActionRegle): {
  cible: "question" | "article" | null;
  valeur: UsageExpression | null;
  libelleValeur: string;
  message: boolean;
  /** Libellé du champ message ; `montants` : montant.… permis (règle « ajuster le prix », étape U3). */
  libelleMessage?: string;
  montants?: boolean;
} {
  switch (action) {
    case "ajuster_prix":
      return {
        cible: null,
        valeur: "nombre",
        libelleValeur: $localize`:Champ d'une règle « ajuster le prix »:Montant ajouté, en euros (ex. ${"montant.base * 0.10"}:exemple:)`,
        message: true,
        libelleMessage: $localize`:Champ d'une règle « ajuster le prix »:Libellé dans le détail du prix (vide : le nom de la règle)`,
        montants: true,
      };
    case "fixer_reponse":
      return { cible: "question", valeur: "valeur", libelleValeur: $localize`:Champ d'une règle « fixer la réponse »:Réponse fixée (ex. ${"'cle'"}:exemple:)`, message: false };
    case "visibilite":
      return { cible: "question", valeur: "condition", libelleValeur: $localize`:Champ d'une règle « afficher / masquer une question »:Visible si (vide : masquée)`, message: false };
    case "ajouter_article":
      return { cible: "article", valeur: "nombre", libelleValeur: $localize`:Champ d'une règle « ajouter un article »:Quantité (vide : 1)`, message: false };
    case "retirer_article":
      return { cible: "article", valeur: null, libelleValeur: "", message: false };
    default:
      return { cible: null, valeur: null, libelleValeur: "", message: true };
  }
}

/** Déplace un élément d'une liste (copie). */
export function deplacer<T>(liste: readonly T[], de: number, vers: number): T[] {
  const copie = [...liste];
  const [x] = copie.splice(de, 1);
  copie.splice(Math.max(0, Math.min(vers, copie.length)), 0, x);
  return copie;
}

/**
 * Déplace une question d'une étape à une autre (ou dans la même), aux rangs donnés par le
 * glisser-déposer ; les emplacements de sous-produits ne prennent pas de question.
 */
export function deplacerQuestion(elements: readonly ElementModele[], deEtape: number, deRang: number, versEtape: number, versRang: number): ElementModele[] {
  const copie = elements.map((e) => (e.genre === "etape" ? { ...e, questions: [...e.questions] } : e));
  const source = copie[deEtape];
  const cible = copie[versEtape];
  if (source?.genre !== "etape" || cible?.genre !== "etape") return copie;
  const [q] = source.questions.splice(deRang, 1);
  if (q === undefined) return copie;
  cible.questions.splice(Math.max(0, Math.min(versRang, cible.questions.length)), 0, q);
  return copie;
}

/** Parties `{…}` d'un modèle de texte (aperçu : les formules à part du texte). */
export function partiesModele(texte: string): { texte: string; formule: boolean }[] {
  const parties: { texte: string; formule: boolean }[] = [];
  const re = /\{\{|\}\}|\{([^{}]*)\}/g;
  let dernier = 0;
  let m: RegExpExecArray | null;
  let courant = "";
  while ((m = re.exec(texte))) {
    courant += texte.slice(dernier, m.index);
    if (m[0] === "{{" || m[0] === "}}") {
      courant += m[0][0];
    } else {
      if (courant) parties.push({ texte: courant, formule: false });
      courant = "";
      parties.push({ texte: m[1], formule: true });
    }
    dernier = m.index + m[0].length;
  }
  courant += texte.slice(dernier);
  if (courant) parties.push({ texte: courant, formule: false });
  return parties;
}

/**
 * Valeurs standard tapées « 800 ; 1 200 ; 1800,5 » (étape U3) : nombres croissants sans
 * doublon ; `null` si une valeur n'est pas un nombre.
 */
export function lireValeursStandard(texte: string): number[] | null {
  const morceaux = texte
    .split(";")
    .map((m) => m.trim())
    .filter((m) => m !== "");
  const valeurs: number[] = [];
  for (const m of morceaux) {
    // « 800, 1200 » ou « 800 1200 » sont deux valeurs mal séparées, pas un nombre (audit :
    // elles devenaient 800,12 ou 8001200) ; « 1 200 » et « 1 800,5 » restent des nombres.
    if (/,\s/.test(m) || (m.match(/,/g)?.length ?? 0) > 1) return null;
    const groupes = m.split(/[\s\u00a0\u202f]+/);
    if (groupes.length > 1 && !groupes.slice(1).every((g, k) => (k === groupes.length - 2 ? /^\d{3}(,\d+)?$/ : /^\d{3}$/).test(g))) return null;
    const n = versPointDecimal(groupes.join(""));
    if (!/^-?\d+(\.\d+)?$/.test(n)) return null;
    valeurs.push(Number(n));
  }
  return [...new Set(valeurs)].sort((a, b) => a - b);
}

/** Valeurs standard écrites pour être relues : « 800 ; 1 200 ; 1 800,5 ». */
export function ecrireValeursStandard(valeurs: readonly number[] | null | undefined): string {
  return (valeurs ?? []).map((v) => v.toLocaleString(localeCourante(), { maximumFractionDigits: 6 }).replace(/ /g, " ")).join(" ; ");
}
