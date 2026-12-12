import { isDevMode } from "@angular/core";
import { open, save } from "@tauri-apps/plugin-dialog";

export interface FiltreFichier {
  name: string;
  extensions: string[];
}

/**
 * Point d'entrée des tests de bout en bout : les boîtes de dialogue natives ne
 * peuvent pas être pilotées, le test fournit donc les chemins (développement seulement).
 */
interface DialoguesDeTest {
  enregistrer?: (nomParDefaut: string) => string | null;
  ouvrir?: () => string | null;
}

function dialoguesDeTest(): DialoguesDeTest | undefined {
  return isDevMode() ? (window as unknown as { __e2eDialogues?: DialoguesDeTest }).__e2eDialogues : undefined;
}

/** Demande où enregistrer un fichier ; `null` si l'utilisateur annule. */
export async function choisirFichierAEnregistrer(options: {
  titre: string;
  nomParDefaut: string;
  filtres: FiltreFichier[];
}): Promise<string | null> {
  const test = dialoguesDeTest();
  if (test?.enregistrer) return test.enregistrer(options.nomParDefaut);
  return save({ title: options.titre, defaultPath: options.nomParDefaut, filters: options.filtres });
}

/** Demande un fichier à ouvrir ; `null` si l'utilisateur annule. */
export async function choisirFichierAOuvrir(options: { titre: string; filtres: FiltreFichier[] }): Promise<string | null> {
  const test = dialoguesDeTest();
  if (test?.ouvrir) return test.ouvrir();
  const choix = await open({ title: options.titre, filters: options.filtres, multiple: false, directory: false });
  return typeof choix === "string" ? choix : null;
}

/** Demande un dossier ; `null` si l'utilisateur annule. */
export async function choisirDossier(titre: string): Promise<string | null> {
  const test = dialoguesDeTest();
  if (test?.ouvrir) return test.ouvrir();
  const choix = await open({ title: titre, directory: true, multiple: false });
  return typeof choix === "string" ? choix : null;
}

/** Nom du fichier à la fin d'un chemin Windows ou Unix. */
export function nomFichier(chemin: string): string {
  return chemin.split(/[\\/]/).pop() ?? chemin;
}
