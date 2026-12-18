import { InvokeArgs, invoke, isTauri } from "@tauri-apps/api/core";

/** Erreur renvoyée par les commandes Rust (src-tauri/src/error.rs). */
export interface ErreurApp {
  type: "validation" | "doublon" | "base";
  champ?: string;
  message: string;
}

export const MESSAGE_HORS_TAURI = $localize`La base de données n'est disponible que dans l'application (npm run tauri dev).`;

/** Faux dans un simple navigateur (npm start) : pas d'accès à la base. */
export const baseDisponible = isTauri();

export function versErreurApp(e: unknown): ErreurApp {
  if (typeof e === "object" && e !== null && "message" in e && "type" in e) {
    return e as ErreurApp;
  }
  return { type: "base", message: typeof e === "string" ? e : $localize`Une erreur inattendue est survenue.` };
}

/**
 * Appelle une commande Rust. En cas d'échec (ou hors de l'application),
 * rejette toujours avec une `ErreurApp`.
 */
export async function appeler<T>(commande: string, args?: InvokeArgs): Promise<T> {
  if (!baseDisponible) {
    throw { type: "base", message: MESSAGE_HORS_TAURI } satisfies ErreurApp;
  }
  try {
    return await invoke<T>(commande, args);
  } catch (e) {
    throw versErreurApp(e);
  }
}
