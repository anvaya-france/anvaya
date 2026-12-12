import { isTauri } from "@tauri-apps/api/core";
import { openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";

/** Ouvre une adresse web dans le navigateur du système. */
export async function ouvrirLien(url: string): Promise<void> {
  if (isTauri()) {
    await openUrl(url);
  } else {
    window.open(url, "_blank", "noopener");
  }
}

/** Affiche un fichier dans l'explorateur Windows (application uniquement). */
export async function afficherDansLeDossier(chemin: string): Promise<void> {
  if (isTauri()) await revealItemInDir(chemin);
}
