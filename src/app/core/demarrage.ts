import { NavigationEnd, NavigationError, Router } from "@angular/router";
import { filter, take } from "rxjs";

export const ID_LOADER_DEMARRAGE = "anvaya-boot-loader";

export interface OptionsDemarrage {
  /** Délai maximal d'attente des polices avant d'afficher l'application (ms). */
  delaiPolicesMs?: number;
  /** Durée maximale de sécurité avant masquage forcé du loader (ms). */
  delaiSecuriteMs?: number;
  /** Durée de la transition de disparition avant retrait du DOM (ms). */
  dureeTransitionMs?: number;
}

function attendrePolices(doc: Document, delaiMaxMs: number): Promise<void> {
  const ready = doc.fonts?.ready;
  if (!ready) return Promise.resolve();
  return Promise.race([
    ready.then(() => undefined, () => undefined),
    new Promise<void>((resolve) => setTimeout(resolve, delaiMaxMs)),
  ]);
}

function attendreProchainRendu(win: Window | null): Promise<void> {
  if (!win || typeof win.requestAnimationFrame !== "function") {
    return Promise.resolve();
  }
  return new Promise<void>((resolve) => {
    win.requestAnimationFrame(() => {
      win.requestAnimationFrame(() => resolve());
    });
  });
}

/**
 * Fait disparaître en fondu l'écran de chargement initial puis le retire du DOM.
 * Sans effet si l'élément n'existe pas (ou a déjà été retiré).
 */
export function masquerLoaderDemarrage(doc: Document, dureeTransitionMs = 320): void {
  const el = doc.getElementById(ID_LOADER_DEMARRAGE);
  if (!el || el.classList.contains("is-hiding")) return;

  el.classList.add("is-hiding");
  el.setAttribute("aria-busy", "false");

  let retire = false;
  const retirer = () => {
    if (retire) return;
    retire = true;
    el.remove();
  };

  el.addEventListener("transitionend", retirer, { once: true });
  setTimeout(retirer, dureeTransitionMs);
}

/**
 * Maintient l'écran de chargement tant que le logiciel n'est pas entièrement prêt :
 * 1. Première navigation terminée (inclut la garde SQLite `assistantSiNecessaire` et le chunk de la page initiale)
 * 2. Polices locales chargées (Michroma / UI)
 * 3. Deux trames de rendu peintes pour éviter tout flash d'écran incomplet
 *
 * Un délai de sécurité empêche tout blocage permanent en cas d'erreur imprévue.
 */
export function coordonnerDemarrage(
  router: Pick<Router, "events" | "navigated">,
  doc: Document,
  win: Window | null = doc.defaultView,
  options: OptionsDemarrage = {},
): () => void {
  if (!doc.getElementById(ID_LOADER_DEMARRAGE)) {
    return () => {};
  }

  const delaiPolicesMs = options.delaiPolicesMs ?? 1200;
  const delaiSecuriteMs = options.delaiSecuriteMs ?? 8000;
  const dureeTransitionMs = options.dureeTransitionMs ?? 320;

  let declenche = false;
  let annule = false;

  const securite = setTimeout(() => {
    if (!annule) masquerLoaderDemarrage(doc, dureeTransitionMs);
  }, delaiSecuriteMs);

  const reveler = async () => {
    if (declenche || annule) return;
    declenche = true;
    clearTimeout(securite);
    await attendrePolices(doc, delaiPolicesMs);
    await attendreProchainRendu(win);
    if (!annule) {
      masquerLoaderDemarrage(doc, dureeTransitionMs);
    }
  };

  if (router.navigated) {
    void reveler();
    return () => {
      annule = true;
      clearTimeout(securite);
    };
  }

  const sub = router.events
    .pipe(
      filter((e) => e instanceof NavigationEnd || e instanceof NavigationError),
      take(1),
    )
    .subscribe(() => {
      void reveler();
    });

  return () => {
    annule = true;
    clearTimeout(securite);
    sub.unsubscribe();
  };
}
