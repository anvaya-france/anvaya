import { describe, expect, it } from "vitest";

import { messageErreurMiseAJour, notesDansLangue } from "./mise-a-jour.service";

describe("messageErreurMiseAJour", () => {
  it("pas encore de latest.json publié", () => {
    expect(messageErreurMiseAJour(new Error("Could not fetch a valid release JSON from the remote"))).toBe("Aucune mise à jour n'est publiée pour l'instant.");
  });

  it("pas de réseau", () => {
    expect(messageErreurMiseAJour("error sending request for url (https://github.com/…)")).toContain("connexion à Internet");
  });

  it("signature refusée : rien n'est installé", () => {
    expect(messageErreurMiseAJour(new Error("signature verification failed"))).toContain("n'a pas été installée");
  });

  it("autre erreur : le message d'origine", () => {
    expect(messageErreurMiseAJour(new Error("disque plein"))).toBe("La recherche de mise à jour a échoué : disque plein");
    expect(messageErreurMiseAJour(undefined)).toBe("La recherche de mise à jour a échoué.");
  });
});

describe("notesDansLangue", () => {
  const manifeste = {
    version: "0.4.0",
    notes: "Nouveautés",
    notes_langues: { "en-GB": "  What's new  ", "es-ES": "Novedades" },
  };

  it("français : le champ `notes`, même si d'autres langues existent", () => {
    expect(notesDansLangue(" Nouveautés ", manifeste, "fr")).toBe("Nouveautés");
  });

  it("anglais et espagnol : leur texte, rogné", () => {
    expect(notesDansLangue("Nouveautés", manifeste, "en-GB")).toBe("What's new");
    expect(notesDansLangue("Nouveautés", manifeste, "es-ES")).toBe("Novedades");
  });

  it("langue absente ou vide : repli sur le français", () => {
    expect(notesDansLangue("Nouveautés", { notes_langues: { "en-GB": "What's new" } }, "es-ES")).toBe("Nouveautés");
    expect(notesDansLangue("Nouveautés", { notes_langues: { "en-GB": "   " } }, "en-GB")).toBe("Nouveautés");
    expect(notesDansLangue("Nouveautés", manifeste, "qps")).toBe("Nouveautés");
  });

  it("ancien manifeste (sans `notes_langues`) ou mal formé : le français", () => {
    expect(notesDansLangue("Nouveautés", { notes: "Nouveautés" }, "en-GB")).toBe("Nouveautés");
    expect(notesDansLangue("Nouveautés", undefined, "en-GB")).toBe("Nouveautés");
    expect(notesDansLangue("Nouveautés", { notes_langues: "What's new" }, "en-GB")).toBe("Nouveautés");
    expect(notesDansLangue("Nouveautés", { notes_langues: { "en-GB": 42 } }, "en-GB")).toBe("Nouveautés");
  });

  it("aucune note : null", () => {
    expect(notesDansLangue(undefined, undefined, "fr")).toBeNull();
    expect(notesDansLangue("  ", { notes_langues: {} }, "en-GB")).toBeNull();
  });
});
