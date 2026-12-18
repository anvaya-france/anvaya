/**
 * Démarrage dans la bonne langue (docs/i18n.md) : `src/main.ts` appelle `chargerLangue()` avant
 * d'importer l'application, pour que les `$localize` évalués au chargement des modules (menu,
 * titres des routes, libellés des statuts…) soient traduits.
 *
 * Ce fichier ne contient aucun `$localize` et n'importe rien de l'application.
 */
import { isDevMode } from "@angular/core";
import { loadTranslations, ɵmakeParsedTranslation, ɵparseMessage } from "@angular/localize";
import { invoke, isTauri } from "@tauri-apps/api/core";

import { Langue, definirLangueCourante, infoLangue, versLangue } from "./langue";

/** Copie de la langue dans le navigateur : écran de chargement (`index.html`) et mode navigateur. */
export const CLE_LANGUE = "anvaya.langue";

/** Traductions de l'interface, une par langue, chargées à la demande (`ng extract-i18n`). */
const TRADUCTIONS: Partial<Record<Langue, () => Promise<{ translations: Record<string, string> }>>> = {
  "en-GB": () => import("../../../locale/messages.en-GB.json").then((m) => m.default),
  "es-ES": () => import("../../../locale/messages.es-ES.json").then((m) => m.default),
};

/** La langue de l'interface : celle du registre des sociétés dans l'application, sinon la copie locale. */
async function lireLangue(): Promise<Langue> {
  // La pseudo-langue n'existe qu'en développement (`ng serve`, tests).
  const pseudo = isDevMode();
  if (isTauri()) {
    try {
      return versLangue(await invoke<string>("lire_langue_interface"), pseudo) ?? "fr";
    } catch {
      // Ne doit pas arriver : la commande existe dans toutes les versions qui ont ce fichier.
    }
  }
  return versLangue(lireCopie(), pseudo) ?? "fr";
}

function lireCopie(): string | null {
  try {
    return localStorage.getItem(CLE_LANGUE);
  } catch {
    return null;
  }
}

function ecrireCopie(langue: Langue): void {
  try {
    localStorage.setItem(CLE_LANGUE, langue);
  } catch {
    // Stockage indisponible : l'écran de chargement restera en français.
  }
}

/** Charge la langue de l'interface et ses traductions ; renvoie la langue. */
export async function chargerLangue(): Promise<Langue> {
  const langue = await lireLangue();
  definirLangueCourante(langue);
  ecrireCopie(langue);
  if (langue === "qps") {
    activerPseudoLangue();
  } else {
    const traductions = await TRADUCTIONS[langue]?.();
    if (traductions) loadTranslations(traductions.translations);
  }
  const locale = infoLangue(langue).locale;
  $localize.locale = locale;
  document.documentElement.lang = langue === "qps" ? "fr" : langue;
  return langue;
}

/** Enregistre la langue de l'interface puis recharge la fenêtre, qui redémarre dans cette langue. */
export async function changerLangue(langue: Langue): Promise<void> {
  if (isTauri()) await invoke("changer_langue_interface", { langue });
  ecrireCopie(langue);
  location.reload();
}

/**
 * Pseudo-langue : chaque message est encadré de `⟦…⟧` et allongé d'un tiers. Un texte affiché
 * sans crochets n'est pas balisé ; deux paires de crochets dans une phrase trahissent une phrase
 * assemblée en morceaux. Dans un message ICU (`{n, plural, …}`), c'est le texte de chaque cas
 * qui est encadré.
 */
export function activerPseudoLangue(): void {
  $localize.translate = (messageParts, substitutions) => {
    const message = ɵparseMessage(messageParts, substitutions);
    // Les valeurs (placeholders) séparent les morceaux : un caractère réservé les remplace le temps du calcul.
    const texte = message.messageParts.join(SEPARATEUR_VALEUR);
    const pseudo = ICU.test(texte) ? pseudoIcu(texte) : `⟦${texte}${allonge(texte)}⟧`;
    const traduction = ɵmakeParsedTranslation(pseudo.split(SEPARATEUR_VALEUR), message.placeholderNames);
    return [traduction.messageParts, message.placeholderNames.map((nom) => message.substitutions[nom])];
  };
}

const SEPARATEUR_VALEUR = "\u0000";
const ICU = /^\{[^{}]+,\s*(plural|select|selectordinal)\s*,/;

/** Un tiers de lettres en plus : les textes traduits sont souvent plus longs. */
const allonge = (texte: string) => "·".repeat(Math.ceil(texte.replace(/[^\p{L}\p{N}]/gu, "").length / 3));

/** Encadre le texte de chaque cas d'un ICU (`=0 {…} other {…}`), au premier niveau d'accolades. */
function pseudoIcu(icu: string): string {
  let sortie = "";
  let profondeur = 0;
  let debutCas = -1;
  for (const c of icu) {
    if (c === "{") {
      profondeur++;
      sortie += c;
      if (profondeur === 2) debutCas = sortie.length;
    } else if (c === "}") {
      if (profondeur === 2) sortie = `${sortie.slice(0, debutCas)}⟦${sortie.slice(debutCas)}${allonge(sortie.slice(debutCas))}⟧`;
      profondeur--;
      sortie += c;
    } else {
      sortie += c;
    }
  }
  return sortie;
}
