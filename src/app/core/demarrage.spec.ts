import { NavigationEnd, NavigationError, NavigationStart } from "@angular/router";
import { Subject } from "rxjs";
import { afterEach, describe, expect, it, vi } from "vitest";

import {
  ID_LOADER_DEMARRAGE,
  coordonnerDemarrage,
  masquerLoaderDemarrage,
} from "./demarrage";

function monterLoader(): HTMLDivElement {
  const el = document.createElement("div");
  el.id = ID_LOADER_DEMARRAGE;
  document.body.appendChild(el);
  return el;
}

describe("Écran de chargement au démarrage", () => {
  afterEach(() => {
    document.getElementById(ID_LOADER_DEMARRAGE)?.remove();
    vi.useRealTimers();
  });

  it("attend la fin de la première navigation avant de masquer et retirer le loader", async () => {
    vi.useFakeTimers();
    const loader = monterLoader();
    const events = new Subject<unknown>();
    const fakeWin = {
      requestAnimationFrame: (cb: FrameRequestCallback) => {
        cb(0);
        return 1;
      },
    } as unknown as Window;

    coordonnerDemarrage({ events: events.asObservable() as never, navigated: false }, document, fakeWin, {
      delaiPolicesMs: 50,
      delaiSecuriteMs: 5000,
      dureeTransitionMs: 250,
    });

    // Pendant la navigation initiale, le loader reste visible.
    events.next(new NavigationStart(1, "/tableau"));
    await Promise.resolve();
    expect(loader.classList.contains("is-hiding")).toBe(false);
    expect(document.getElementById(ID_LOADER_DEMARRAGE)).toBe(loader);

    // Une fois la route résolue (données chargées + composant prêt), le fondu démarre.
    events.next(new NavigationEnd(1, "/tableau", "/tableau"));
    await vi.runAllTimersAsync();

    expect(loader.classList.contains("is-hiding")).toBe(true);
    expect(document.getElementById(ID_LOADER_DEMARRAGE)).toBeNull();
  });

  it("libère aussi l'écran en cas d'erreur de navigation", async () => {
    vi.useFakeTimers();
    const loader = monterLoader();
    const events = new Subject<unknown>();

    coordonnerDemarrage({ events: events.asObservable() as never, navigated: false }, document, null, {
      delaiPolicesMs: 10,
      delaiSecuriteMs: 5000,
      dureeTransitionMs: 100,
    });

    events.next(new NavigationError(1, "/tableau", new Error("échec")));
    await vi.runAllTimersAsync();

    expect(loader.classList.contains("is-hiding")).toBe(true);
    expect(document.getElementById(ID_LOADER_DEMARRAGE)).toBeNull();
  });

  it("déclenche le délai de sécurité si aucune navigation n'aboutit", async () => {
    vi.useFakeTimers();
    const loader = monterLoader();
    const events = new Subject<unknown>();

    coordonnerDemarrage({ events: events.asObservable() as never, navigated: false }, document, null, {
      delaiSecuriteMs: 1000,
      dureeTransitionMs: 100,
    });

    await vi.advanceTimersByTimeAsync(999);
    expect(loader.classList.contains("is-hiding")).toBe(false);

    await vi.advanceTimersByTimeAsync(200);
    expect(document.getElementById(ID_LOADER_DEMARRAGE)).toBeNull();
  });

  it("est idempotent et sans effet si le loader est absent", () => {
    expect(() => masquerLoaderDemarrage(document)).not.toThrow();
  });
});
