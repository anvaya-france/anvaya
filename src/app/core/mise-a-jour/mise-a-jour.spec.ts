import { describe, expect, it } from "vitest";

import { messageErreurMiseAJour } from "./mise-a-jour.service";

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
