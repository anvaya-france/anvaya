// Notes de version par langue, lues par scripts/construire-version.mjs (docs/mises-a-jour.md).
//
// Le fichier de notes est découpé par des lignes seules `[fr]`, `[en-GB]` ou `[es-ES]` :
//
//   Texte français (le texte avant tout marqueur est du français).
//
//   [en-GB]
//   English text.
//
//   [es-ES]
//   Texto en español.
//
// Le français est obligatoire ; l'anglais et l'espagnol sont facultatifs (l'application affiche
// alors le français). Un fichier sans marqueur est entièrement du français.

/** Langues des notes ; la première est celle du champ `notes` du manifeste. */
export const LANGUES_NOTES = ["fr", "en-GB", "es-ES"];

const MARQUEUR = /^\s*\[\s*([a-z]{2}(?:-[a-z]{2})?)\s*\]\s*$/i;

/**
 * Découpe le texte des notes par langue.
 * @returns `{ fr, "en-GB"?, "es-ES"? }`, textes rognés et non vides.
 * @throws si le français manque, si une langue apparaît deux fois ou si un marqueur est inconnu.
 */
export function lireNotes(texte) {
  const sections = new Map();
  let langue = "fr";
  let lignes = [];
  let marquee = false;
  const fermer = () => {
    const contenu = lignes.join("\n").trim();
    if (sections.has(langue)) throw new Error(`Notes de version : la langue [${langue}] apparaît deux fois.`);
    // Le texte vide avant le premier marqueur n'est pas une section française.
    if (contenu || marquee) sections.set(langue, contenu);
  };
  for (const ligne of texte.replace(/\r\n?/g, "\n").split("\n")) {
    const m = MARQUEUR.exec(ligne);
    if (!m) {
      lignes.push(ligne);
      continue;
    }
    const code = LANGUES_NOTES.find((l) => l.toLowerCase() === m[1].toLowerCase());
    if (!code) throw new Error(`Notes de version : langue [${m[1]}] inconnue (attendu : ${LANGUES_NOTES.map((l) => `[${l}]`).join(", ")}).`);
    fermer();
    langue = code;
    lignes = [];
    marquee = true;
  }
  fermer();
  if (!sections.get("fr")) throw new Error("Notes de version : le texte français est obligatoire (avant tout marqueur, ou après [fr]).");
  const notes = {};
  for (const l of LANGUES_NOTES) if (sections.get(l)) notes[l] = sections.get(l);
  return notes;
}

/**
 * Champs du manifeste (`latest.json`) : `notes` garde le français, lu par le plugin Tauri et par
 * les versions d'anvaya qui ne connaissent qu'une langue ; `notes_langues` porte les autres
 * (absent s'il n'y en a pas).
 */
export function champsNotes(notes) {
  const { fr, ...autres } = notes;
  return Object.keys(autres).length ? { notes: fr, notes_langues: autres } : { notes: fr };
}
