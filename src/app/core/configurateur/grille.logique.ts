import { depuisUnites, versUnites } from "../calcul/calcul";
import { GrilleDimensions, LectureGrille } from "./admin.model";
import { versDecimaleLocale, versPointDecimal } from "../i18n/nombres";

/**
 * Tableau largeur × hauteur en cours de saisie (étape C6b-2) : textes tels que tapés (nombres
 * à la française), convertis à l'enregistrement. Une colonne par limite de largeur, une ligne
 * par limite de hauteur ; une case vide : prix sur demande.
 */
export interface GrilleSaisie {
  questionLargeur: string;
  questionHauteur: string;
  largeurs: string[];
  hauteurs: string[];
  /** `prix[ligne][colonne]`, en euros HT. */
  prix: string[][];
  formuleCout: string;
  /** Lecture du tableau (étape U3). */
  lecture: LectureGrille;
}

/** Nombre tapé à la française (« 1 200,5 ») ; `null` s'il ne se lit pas. */
function nombreSaisi(texte: string): number | null {
  const t = versPointDecimal(texte.replace(/[\s\u00a0\u202f]/g, ""));
  return /^-?\d+(\.\d+)?$/.test(t) ? Number(t) : null;
}

function nombreTexte(n: number): string {
  return versDecimaleLocale(String(n));
}

export function grilleVersSaisie(g: GrilleDimensions): GrilleSaisie {
  return {
    questionLargeur: g.questionLargeur,
    questionHauteur: g.questionHauteur,
    largeurs: g.largeurs.map(nombreTexte),
    hauteurs: g.hauteurs.map(nombreTexte),
    prix: g.hauteurs.map((_, j) => g.largeurs.map((_, i) => {
      const p = g.prix[j]?.[i];
      return p === null || p === undefined ? "" : depuisUnites(p, 4);
    })),
    formuleCout: g.formuleCout ?? "",
    lecture: g.lecture ?? "superieure",
  };
}

/** La grille à envoyer, ou les erreurs par chemin (`largeurs.2`, `prix.1.3`). */
export function saisieVersGrille(s: GrilleSaisie): { grille: GrilleDimensions; erreurs: Record<string, string> } {
  const erreurs: Record<string, string> = {};
  const limites = (textes: string[], champ: string) =>
    textes.map((t, i) => {
      const n = nombreSaisi(t);
      if (n === null) erreurs[`${champ}.${i}`] = t.trim() ? $localize`Nombre attendu.` : $localize`:Limite d'une bande du tableau de prix:Indiquez la limite.`;
      return n ?? 0;
    });
  const largeurs = limites(s.largeurs, "largeurs");
  const hauteurs = limites(s.hauteurs, "hauteurs");
  for (const [champ, valeurs] of [["largeurs", largeurs], ["hauteurs", hauteurs]] as const) {
    const i = bornesCroissantes(valeurs);
    if (i !== null && !erreurs[`${champ}.${i}`]) erreurs[`${champ}.${i}`] = valeurs[i] <= 0 ? $localize`:Limite d'une bande du tableau de prix:Une limite est un nombre positif.` : $localize`:Limites des bandes du tableau de prix:Les limites vont en croissant.`;
  }
  const prix = s.prix.map((ligne, j) =>
    ligne.map((t, i) => {
      if (!t.trim()) return null;
      const v = versUnites(t, 4);
      if (v === null || v < 0) erreurs[`prix.${j}.${i}`] = $localize`Prix en euros attendu (0 ou plus).`;
      return v;
    }),
  );
  return {
    grille: { questionLargeur: s.questionLargeur, questionHauteur: s.questionHauteur, largeurs, hauteurs, prix, formuleCout: s.formuleCout.trim() || null, lecture: s.lecture },
    erreurs,
  };
}

/** Rang de la première limite qui n'est pas positive et plus grande que la précédente. */
export function bornesCroissantes(valeurs: number[]): number | null {
  for (let i = 0; i < valeurs.length; i++) {
    if (!(valeurs[i] > 0) || (i > 0 && valeurs[i] <= valeurs[i - 1])) return i;
  }
  return null;
}

/** Limite proposée pour une bande ajoutée : la dernière plus le dernier écart. */
function limiteSuivante(textes: string[]): string {
  const n = textes.map(nombreSaisi);
  const dernier = n.at(-1);
  if (dernier === null || dernier === undefined) return "";
  const precedent = n.at(-2);
  const ecart = precedent !== null && precedent !== undefined && dernier > precedent ? dernier - precedent : dernier;
  return nombreTexte(dernier + ecart);
}

export function ajouterColonne(s: GrilleSaisie): GrilleSaisie {
  return { ...s, largeurs: [...s.largeurs, limiteSuivante(s.largeurs)], prix: s.prix.map((l) => [...l, ""]) };
}

export function ajouterLigne(s: GrilleSaisie): GrilleSaisie {
  return { ...s, hauteurs: [...s.hauteurs, limiteSuivante(s.hauteurs)], prix: [...s.prix, s.largeurs.map(() => "")] };
}

export function retirerColonne(s: GrilleSaisie, i: number): GrilleSaisie {
  return { ...s, largeurs: s.largeurs.filter((_, k) => k !== i), prix: s.prix.map((l) => l.filter((_, k) => k !== i)) };
}

export function retirerLigne(s: GrilleSaisie, j: number): GrilleSaisie {
  return { ...s, hauteurs: s.hauteurs.filter((_, k) => k !== j), prix: s.prix.filter((_, k) => k !== j) };
}

/** Un bloc collé (copié d'un tableur : tabulations et retours à la ligne) ? */
export function estUnBloc(texte: string): boolean {
  return /[\t\n]/.test(texte.replace(/\r?\n$/, ""));
}

/**
 * Colle un bloc copié d'un tableur à partir de la case (ligne, colonne) : le tableau grandit
 * au besoin (nouvelles limites à compléter). Les cellules sont gardées telles quelles.
 */
export function collerBloc(s: GrilleSaisie, ligne: number, colonne: number, texte: string): GrilleSaisie {
  const lignes = texte.replace(/\r/g, "").replace(/\n$/, "").split("\n").map((l) => l.split("\t").map((c) => c.trim()));
  let r: GrilleSaisie = { ...s, largeurs: [...s.largeurs], hauteurs: [...s.hauteurs], prix: s.prix.map((l) => [...l]) };
  const largeur = Math.max(...lignes.map((l) => l.length));
  while (r.largeurs.length < colonne + largeur) r = ajouterColonne(r);
  while (r.hauteurs.length < ligne + lignes.length) r = ajouterLigne(r);
  lignes.forEach((cellules, j) => cellules.forEach((c, i) => (r.prix[ligne + j][colonne + i] = c)));
  return r;
}

/**
 * La bande d'une limite selon la lecture du tableau (étape U3) : « jusqu'à 800 », « de 800 à
 * 1 200 » (cote supérieure) ; « de 800 à moins de 1 200 », « à partir de 2 400 » (cote
 * inférieure) ; « = 800 » (valeurs exactes).
 */
export function libelleBande(limites: string[], i: number, unite: string | null, lecture: LectureGrille = "superieure"): string {
  // L'unité suit la dernière valeur de la bande : « de 800 à 1 200 mm ».
  const u = unite ? ` ${unite}` : "";
  const ici = limites[i]?.trim() || "?";
  const limite = `${ici}${u}`;
  if (lecture === "exacte") return `= ${limite}`;
  if (lecture === "inferieure") {
    if (i === limites.length - 1) return $localize`:Bande du tableau de prix, lecture par la cote inférieure:à partir de ${limite}:limite:`;
    const suivante = `${limites[i + 1]?.trim() || "?"}${u}`;
    return $localize`:Bande du tableau de prix, lecture par la cote inférieure:de ${ici}:debut: à moins de ${suivante}:fin:`;
  }
  if (i === 0) return $localize`:Bande du tableau de prix, lecture par la cote supérieure:jusqu'à ${limite}:limite:`;
  const precedente = limites[i - 1]?.trim() || "?";
  return $localize`:Bande du tableau de prix, lecture par la cote supérieure:de ${precedente}:debut: à ${limite}:fin:`;
}

/** Symbole devant une limite dans l'en-tête du tableau. */
export function symboleLecture(lecture: LectureGrille): string {
  return lecture === "exacte" ? "=" : lecture === "inferieure" ? "≥" : "≤";
}
