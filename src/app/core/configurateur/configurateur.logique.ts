import { enEuros } from "../catalogue/calcul-catalogue";
import { EtapeEtat, FichierReponse, QuestionEtat, ReponseEtat, SaisieConfiguration, ValeurReponse } from "./configurateur.model";

export function saisieVide(): SaisieConfiguration {
  return { reponses: {}, sousProduits: {} };
}

/** Segment d'emplacement d'un chemin : « vantaux[2] » → { code: "vantaux", rang: 1 }. */
function emplacement(segment: string): { code: string; rang: number } | null {
  const m = /^([a-z_][a-z0-9_]*)\[(\d+)\]$/.exec(segment);
  return m ? { code: m[1], rang: Number(m[2]) - 1 } : null;
}

/**
 * Saisie avec la réponse donnée à la question du chemin (« largeur », « vantaux[2].ouverture ») ;
 * `undefined` la retire (la valeur par défaut revient). La saisie d'origine ne change pas.
 */
export function avecReponse(saisie: SaisieConfiguration, chemin: string, valeur: ValeurReponse | undefined): SaisieConfiguration {
  const [tete, ...reste] = chemin.split(".");
  if (reste.length === 0) {
    const reponses = { ...saisie.reponses };
    if (valeur === undefined) delete reponses[tete];
    else reponses[tete] = valeur;
    return { ...saisie, reponses };
  }
  const e = emplacement(tete);
  if (!e) return saisie;
  const liste = [...(saisie.sousProduits[e.code] ?? [])];
  while (liste.length <= e.rang) liste.push(saisieVide());
  liste[e.rang] = avecReponse(liste[e.rang], reste.join("."), valeur);
  return { ...saisie, sousProduits: { ...saisie.sousProduits, [e.code]: liste } };
}

/** Réponse saisie (sans la valeur par défaut) au chemin ; `undefined` si la question n'a pas été touchée. */
export function reponseSaisie(saisie: SaisieConfiguration, chemin: string): ValeurReponse | undefined {
  const [tete, ...reste] = chemin.split(".");
  if (reste.length === 0) return tete in saisie.reponses ? saisie.reponses[tete] : undefined;
  const e = emplacement(tete);
  const enfant = e ? saisie.sousProduits[e.code]?.[e.rang] : undefined;
  return enfant ? reponseSaisie(enfant, reste.join(".")) : undefined;
}

/** Nombre tapé à la française (« 1 200,5 ») ; `null` s'il n'est pas lisible. */
export function nombreSaisi(texte: string): number | null {
  const t = texte.replace(/[\s\u00a0\u202f]/g, "").replace(",", ".");
  if (!/^-?\d+(\.\d+)?$/.test(t)) return null;
  return Number(t);
}

const euros = new Intl.NumberFormat("fr-FR", { style: "currency", currency: "EUR" });

/** Montant en 1/10 000 € HT, à l'euro près affiché au centime. */
export function montant(dixMilliemes: number): string {
  return euros.format(enEuros(dixMilliemes));
}

/** Libellé de la plus-value d'une réponse dans sa vignette. */
export function libelleSurcout(r: ReponseEtat): string | null {
  if (r.deSerie) return "de série";
  if (r.surcout === null) return null;
  if (r.surcout === 0) return "inclus";
  return `${r.surcout > 0 ? "+" : "−"} ${montant(Math.abs(r.surcout))}`;
}

/** « 4 semaines », « 10 jours ». */
export function delaiLisible(jours: number): string {
  if (jours <= 0) return "immédiat";
  if (jours % 7 === 0) return jours === 7 ? "1 semaine" : `${jours / 7} semaines`;
  return jours === 1 ? "1 jour" : `${jours} jours`;
}

/** Nombre à la française, sans zéros inutiles. */
export function nombreLisible(n: number): string {
  return n.toLocaleString("fr-FR", { maximumFractionDigits: 3 }).replace(/\u202f/g, " ");
}

/** Valeur d'une question écrite pour le récapitulatif. */
export function valeurLisible(q: QuestionEtat): string {
  const v = q.valeur;
  if (v === null || v === undefined || (Array.isArray(v) && v.length === 0)) return "-";
  if (q.type === "choix_unique" || q.type === "choix_multiple") {
    const codes = Array.isArray(v) ? v : [String(v)];
    return codes.map((c) => q.reponses.find((r) => r.code === c)?.libelle ?? c).join(", ");
  }
  if (typeof v === "boolean") return v ? "oui" : "non";
  if (typeof v === "number") return `${nombreLisible(v)}${q.unite ? ` ${q.unite}` : ""}`;
  if (typeof v === "object" && !Array.isArray(v)) return v.nom;
  return String(v);
}

/** Fichier joint d'une réponse « Fichier » saisie ; `null` sinon. */
export function fichierDe(v: ValeurReponse | undefined): FichierReponse | null {
  return v && typeof v === "object" && !Array.isArray(v) && typeof v.fichier === "number" ? v : null;
}

/** « 1,2 Mo », « 350 Ko ». */
export function tailleLisible(octets: number): string {
  if (octets >= 1024 * 1024) return `${(octets / (1024 * 1024)).toLocaleString("fr-FR", { maximumFractionDigits: 1 })} Mo`;
  return `${Math.max(1, Math.round(octets / 1024))} Ko`;
}

/** Bornes d'une question numérique : « Entre 400 et 2 400 mm ». */
export function bornes(q: QuestionEtat): string | null {
  const u = q.unite ? ` ${q.unite}` : "";
  if (q.min !== null && q.max !== null) return `Entre ${nombreLisible(q.min)} et ${nombreLisible(q.max)}${u}`;
  if (q.min !== null) return `Au moins ${nombreLisible(q.min)}${u}`;
  if (q.max !== null) return `Au plus ${nombreLisible(q.max)}${u}`;
  return null;
}

/** Toutes les questions d'une étape, sous-produits compris. */
export function questionsDeLEtape(e: EtapeEtat): QuestionEtat[] {
  return [...e.questions, ...(e.emplacement?.instances.flatMap((i) => i.questions) ?? [])];
}

/** Rang de l'étape qui contient un sous-produit (clic sur un vantail du dessin). */
export function etapeDuSousProduit(etapes: EtapeEtat[], chemin: string): { etape: number; instance: number } | null {
  for (let i = 0; i < etapes.length; i++) {
    const k = etapes[i].emplacement?.instances.findIndex((x) => x.chemin === chemin) ?? -1;
    if (k >= 0) return { etape: i, instance: k };
  }
  return null;
}

/** Texte comparable : minuscules, sans accents. */
function sansAccents(t: string): string {
  return t.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
}

/** Au-delà, une recherche s'affiche au-dessus des vignettes (étape G1). */
export const SEUIL_RECHERCHE_REPONSES = 12;

/**
 * Réponses dont le libellé, le code ou la description contiennent tous les mots cherchés
 * (accents ignorés) ; les réponses choisies restent toujours.
 */
export function filtrerReponses<R extends Pick<ReponseEtat, "code" | "libelle" | "description">>(reponses: readonly R[], texte: string, choisies: readonly string[] = []): R[] {
  const mots = sansAccents(texte).split(/\s+/).filter((m) => m);
  if (!mots.length) return [...reponses];
  return reponses.filter((r) => {
    if (choisies.includes(r.code)) return true;
    const cible = sansAccents(`${r.libelle} ${r.code} ${r.description ?? ""}`);
    return mots.every((m) => cible.includes(m));
  });
}

/** « × 2 » sur la vignette d'une réponse comptée plusieurs fois ; vide pour 1. */
export function libelleQuantite(quantite: number | null): string | null {
  return quantite === null || quantite === 1 ? null : `× ${nombreLisible(quantite)}`;
}
