import { enEuros } from "../catalogue/calcul-catalogue";
import { EtapeEtat, FichierReponse, QuestionEtat, ReponseEtat, SaisieConfiguration, ValeurReponse, VarianteSaisie } from "./configurateur.model";
import { localeCourante } from "../i18n/langue";
import { formaterNombre, versPointDecimal } from "../i18n/nombres";
import { selonNombre } from "../i18n/pluriel";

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
  // Espaces : seulement des milliers (« 1 200 », « 1 200 000 ») ; « 500 600 700 » ressemble à
  // une liste et n'est pas lu 500 600 700 (audit).
  // Comme en Rust (`etat::decimal`) : le signe peut être suivi d'espaces, plusieurs espaces
  // comptent pour une.
  const brut = texte
    .trim()
    .replace(/^-[\s\u00a0\u202f]+/, "-")
    .replace(/[\s\u00a0\u202f]+/g, " ");
  if (brut.includes(" ") && !/^-?(\d{1,3} \d{3}|\d{1,2}( \d{3}){2,})([.,]\d+)?$/.test(brut)) return null;
  const t = versPointDecimal(brut.replace(/ /g, ""));
  if (!/^-?\d+(\.\d+)?$/.test(t)) return null;
  return Number(t);
}

const euros = new Intl.NumberFormat(localeCourante(), { style: "currency", currency: "EUR" });

/** Montant en 1/10 000 € HT, à l'euro près affiché au centime. */
export function montant(dixMilliemes: number): string {
  return euros.format(enEuros(dixMilliemes));
}

/** Libellé de la plus-value d'une réponse dans sa vignette. */
export function libelleSurcout(r: ReponseEtat): string | null {
  if (r.deSerie) return $localize`:Plus-value d'une réponse du configurateur, réponse fournie de base:de série`;
  if (r.surcout === null) return null;
  if (r.surcout === 0) return $localize`:accord avec « surcoût »|Plus-value d'une réponse du configurateur, quand elle est nulle:inclus`;
  return `${r.surcout > 0 ? "+" : "−"} ${montant(Math.abs(r.surcout))}`;
}

/** « 4 semaines », « 10 jours ». */
export function delaiLisible(jours: number): string {
  if (jours <= 0) return $localize`:accord avec « délai »|Délai de fabrication nul:immédiat`;
  if (jours % 7 === 0) {
    const semaines = jours / 7;
    return selonNombre(semaines, {
      one: $localize`:Délai de fabrication:${semaines}:nombre: semaine`,
      other: $localize`:Délai de fabrication:${semaines}:nombre: semaines`,
    });
  }
  return selonNombre(jours, {
    one: $localize`:Délai de fabrication:${jours}:nombre: jour`,
    other: $localize`:Délai de fabrication:${jours}:nombre: jours`,
  });
}

/** Nombre à la française, sans zéros inutiles. */
export function nombreLisible(n: number): string {
  return n.toLocaleString(localeCourante(), { maximumFractionDigits: 3 }).replace(/\u202f/g, " ");
}

/** Valeur d'une question écrite pour le récapitulatif. */
export function valeurLisible(q: QuestionEtat): string {
  const v = q.valeur;
  if (v === null || v === undefined || (Array.isArray(v) && v.length === 0)) return "-";
  if (q.type === "choix_unique" || q.type === "choix_multiple") {
    const codes = Array.isArray(v) ? v : [String(v)];
    return codes.map((c) => q.reponses.find((r) => r.code === c)?.libelle ?? c).join(", ");
  }
  if (typeof v === "boolean") return v ? $localize`:Réponse à une question oui / non, dans le récapitulatif:oui` : $localize`:Réponse à une question oui / non, dans le récapitulatif:non`;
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
  if (octets >= 1024 * 1024) {
    const taille = formaterNombre(octets / (1024 * 1024), { maximumFractionDigits: 1 });
    return $localize`:Taille d'un fichier en mégaoctets:${taille}:taille: Mo`;
  }
  const taille = formaterNombre(Math.max(1, Math.round(octets / 1024)));
  return $localize`:Taille d'un fichier en kilooctets:${taille}:taille: Ko`;
}

/** Bornes d'une question numérique : « Entre 400 et 2 400 mm », « …, par pas de 64 Go ». */
export function bornes(q: QuestionEtat): string | null {
  // Chaque valeur porte l'unité (« 2 400 mm ») ; le minimum d'un intervalle, non (« Entre 400 et 2 400 mm »).
  const u = q.unite ? ` ${q.unite}` : "";
  const avecUnite = (n: number) => `${nombreLisible(n)}${u}`;
  const pas = q.pas !== null && q.pas > 0 && q.pas !== 1 ? avecUnite(q.pas) : null;
  if (q.min !== null && q.max !== null) {
    const min = nombreLisible(q.min);
    const max = avecUnite(q.max);
    return pas
      ? $localize`:Bornes d'une question numérique:Entre ${min}:minimum: et ${max}:maximum:, par pas de ${pas}:pas:`
      : $localize`:Bornes d'une question numérique:Entre ${min}:minimum: et ${max}:maximum:`;
  }
  if (q.min !== null) {
    const min = avecUnite(q.min);
    return pas
      ? $localize`:Bornes d'une question numérique:Au moins ${min}:minimum:, par pas de ${pas}:pas:`
      : $localize`:Bornes d'une question numérique:Au moins ${min}:minimum:`;
  }
  if (q.max !== null) {
    const max = avecUnite(q.max);
    return pas
      ? $localize`:Bornes d'une question numérique:Au plus ${max}:maximum:, par pas de ${pas}:pas:`
      : $localize`:Bornes d'une question numérique:Au plus ${max}:maximum:`;
  }
  return pas ? $localize`:Bornes d'une question numérique:Par pas de ${pas}:pas:` : null;
}

/** Ce qui s'écrit quand aucune raison ne s'affiche (mode client, formule à revoir). */
export const SANS_MOTIF = $localize`:Réponse grisée du configurateur, sans raison affichable:Indisponible avec ces choix.`;

/**
 * Raisons affichées pour une réponse grisée (étape U1) : en mode client, les formules citées
 * telles quelles sont masquées ; s'il ne reste rien, une phrase générale.
 */
export function motifsAffiches(r: ReponseEtat, modeClient: boolean): string[] {
  const motifs = (r.indisponibilite?.motifs ?? []).filter((m) => !modeClient || !m.technique).map((m) => m.texte);
  return motifs.length ? motifs : [SANS_MOTIF];
}

/** Réponse à donner à la question pour choisir `r` (ajoutée aux autres pour un choix multiple). */
export function valeurAvec(q: QuestionEtat, r: ReponseEtat): ValeurReponse {
  if (q.type !== "choix_multiple") return r.code;
  const actuelles = Array.isArray(q.valeur) ? q.valeur : [];
  return actuelles.includes(r.code) ? actuelles : [...actuelles, r.code];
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

// ---------------------------------------------------------------------------
// Variantes (étape U4) : d'autres réponses, gardées dans la saisie, chiffrées à part.
// ---------------------------------------------------------------------------

/** Les réponses saisies à plat, par chemin (« largeur », « vantaux[2].ouverture »). */
export function reponsesAPlat(saisie: SaisieConfiguration, prefixe = ""): Record<string, ValeurReponse> {
  const r: Record<string, ValeurReponse> = {};
  for (const [code, v] of Object.entries(saisie.reponses)) r[prefixe + code] = v;
  for (const [code, liste] of Object.entries(saisie.sousProduits)) {
    liste.forEach((s, i) => Object.assign(r, reponsesAPlat(s, `${prefixe}${code}[${i + 1}].`)));
  }
  return r;
}

/**
 * Ce qui change de `reference` à `courante`, par chemin. Une réponse retirée (revenue à sa
 * valeur par défaut) prend la valeur que donne `valeur` (la valeur évaluée), sinon vide.
 */
export function changementsDeSaisie(
  reference: SaisieConfiguration,
  courante: SaisieConfiguration,
  valeur: (chemin: string) => ValeurReponse | undefined,
): Record<string, ValeurReponse> {
  const avant = reponsesAPlat(reference);
  const apres = reponsesAPlat(courante);
  const r: Record<string, ValeurReponse> = {};
  for (const chemin of new Set([...Object.keys(avant), ...Object.keys(apres)])) {
    if (JSON.stringify(avant[chemin]) === JSON.stringify(apres[chemin])) continue;
    r[chemin] = chemin in apres ? apres[chemin] : (valeur(chemin) ?? null);
  }
  return r;
}

/** La saisie sans ses variantes (la configuration retenue seule). */
export function sansVariantes(saisie: SaisieConfiguration): SaisieConfiguration {
  const { variantes: _, ...reste } = saisie;
  return reste;
}

function avecListe(saisie: SaisieConfiguration, liste: VarianteSaisie[]): SaisieConfiguration {
  return liste.length ? { ...saisie, variantes: liste } : sansVariantes(saisie);
}

/** Ajoute une variante à la fin. */
export function avecVariante(saisie: SaisieConfiguration, v: VarianteSaisie): SaisieConfiguration {
  return avecListe(saisie, [...(saisie.variantes ?? []), { nom: v.nom.trim(), reponses: v.reponses }]);
}

export function sansVariante(saisie: SaisieConfiguration, rang: number): SaisieConfiguration {
  return avecListe(saisie, (saisie.variantes ?? []).filter((_, i) => i !== rang));
}

export function varianteRenommee(saisie: SaisieConfiguration, rang: number, nom: string): SaisieConfiguration {
  return avecListe(saisie, (saisie.variantes ?? []).map((v, i) => (i === rang ? { ...v, nom: nom.trim() } : v)));
}

/**
 * « Retenir » une variante : ses réponses deviennent celles de la configuration retenue, et les
 * réponses qu'elles remplacent (valeurs évaluées, défauts compris) deviennent une variante à sa
 * place, nommée `nomPrecedente`. Rien n'est perdu : retenir celle-ci revient en arrière.
 */
export function retenirVariante(
  saisie: SaisieConfiguration,
  rang: number,
  valeur: (chemin: string) => ValeurReponse | undefined,
  nomPrecedente: string,
): SaisieConfiguration {
  const liste = saisie.variantes ?? [];
  const v = liste[rang];
  if (!v) return saisie;
  let suite = sansVariantes(saisie);
  const precedentes: Record<string, ValeurReponse> = {};
  for (const [chemin, nouvelle] of Object.entries(v.reponses)) {
    precedentes[chemin] = valeur(chemin) ?? reponseSaisie(saisie, chemin) ?? null;
    suite = avecReponse(suite, chemin, nouvelle);
  }
  const autres = liste.map((x, i) => (i === rang ? { nom: nomPrecedente.trim(), reponses: precedentes } : x));
  return avecListe(suite, autres);
}

/** Question d'une configuration évaluée, depuis son chemin. */
export function questionAuChemin(etapes: EtapeEtat[], chemin: string): QuestionEtat | null {
  for (const e of etapes) {
    const q = questionsDeLEtape(e).find((x) => x.chemin === chemin);
    if (q) return q;
  }
  return null;
}

/** Nom proposé pour une variante : la réponse choisie quand une seule change ; sinon « Variante n ». */
export function nomPropose(etapes: EtapeEtat[], chemins: string[], rang: number): string {
  if (chemins.length === 1) {
    const q = questionAuChemin(etapes, chemins[0]);
    const texte = q ? valeurLisible(q) : "-";
    if (texte !== "-") return texte;
  }
  return $localize`:Nom proposé pour une variante de configuration:Variante ${rang}:numero:`;
}

/** Écart de prix d'une variante : « + 165,30 € », « − 90,00 € », « même prix ». */
export function ecartLisible(ecart: number): string {
  if (ecart === 0) return $localize`:Écart de prix nul entre une variante et la configuration retenue:même prix`;
  return `${ecart > 0 ? "+" : "−"} ${montant(Math.abs(ecart))}`;
}

/** Écart de délai : « + 1 semaine », « − 3 jours » ; vide sans écart. */
export function ecartDelaiLisible(jours: number): string {
  if (jours === 0) return "";
  return `${jours > 0 ? "+" : "−"} ${delaiLisible(Math.abs(jours))}`;
}

// ---------------------------------------------------------------------------
// Codes de configuration (étape U5).
// ---------------------------------------------------------------------------

/**
 * Une liste de codes collée, une ligne par code : « 3 × CH12001450 », « 3x CH12001450 »,
 * « CH12001450;3 » ou deux colonnes d'un tableur (code, quantité). Quantité en millièmes ;
 * `null` : 1. Les lignes vides sont ignorées.
 */
export function lireListeCodes(texte: string): { texte: string; quantite: number | null; brut?: string }[] {
  const quantite = (t: string) => {
    const n = nombreSaisi(t);
    return n === null || n <= 0 ? null : Math.round(n * 1000);
  };
  return texte
    .split(/\r?\n/)
    .map((l) => l.trim())
    .filter((l) => l)
    .map((l) => {
      // « x » suivi d'un espace seulement : « 1200x1450 » est un code.
      const avant = /^(\d+(?:[.,]\d+)?)\s*(?:[×*]|[xX](?=\s))\s*(\S.*)$/.exec(l);
      // La ligne entière part aussi : « 1200×1450 » peut être un code (le serveur l'essaie d'abord).
      if (avant && quantite(avant[1]) !== null) return { texte: avant[2].trim(), quantite: quantite(avant[1]), brut: l };
      // Quantité après la dernière tabulation ou le dernier « ; » : sans expression régulière
      // (audit : une ligne pleine de tabulations figeait l'écran).
      const sep = Math.max(l.lastIndexOf("\t"), l.lastIndexOf(";"));
      const tete = sep > 0 ? l.slice(0, sep).trim() : "";
      const queue = sep > 0 ? l.slice(sep + 1).trim() : "";
      if (tete && /^\d+(?:[.,]\d+)?$/.test(queue) && quantite(queue) !== null) return { texte: tete, quantite: quantite(queue), brut: l };
      return { texte: l, quantite: null };
    });
}
