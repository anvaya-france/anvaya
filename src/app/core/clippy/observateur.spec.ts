import { afterEach, describe, expect, it } from "vitest";

import { estElementMutation, nettoyerReferences, observerEcran } from "./observateur";

describe("observateur Clippy", () => {
  afterEach(() => {
    nettoyerReferences();
    document.body.innerHTML = "";
  });

  it("priorise les éléments d'un <dialog open> et détecte checkboxes et selects", () => {
    document.body.innerHTML = `
      <main>
        <h1>Facture FA2026-0001</h1>
        <button data-action="envoyer_pdp">Envoyer via PDP</button>
      </main>
      <dialog open>
        <h2>Envoyer via Super PDP</h2>
        <label><input type="checkbox" id="cb-pre" checked /> Désactiver le pré-contrôle</label>
        <select id="sel-mode"><option value="a">Option A</option><option value="b" selected>Option B</option></select>
        <button type="button" data-envoi-pdp="valider">Valider avant envoi</button>
        <button type="button" data-envoi-pdp="envoyer">Transmettre à Super PDP</button>
      </dialog>
    `;

    const etat = observerEcran("/factures/1");
    expect(etat.titrePage).toContain("Envoyer via Super PDP");
    const cb = etat.elements.find((e) => e.typeChamp === "checkbox");
    expect(cb?.coche).toBe(true);
    expect(cb?.dansModale).toBe(true);

    const sel = etat.elements.find((e) => e.balise === "select");
    expect(sel?.selection).toBe("Option B");

    const valider = etat.elements.find((e) => e.libelle.includes("Valider avant envoi"));
    expect(valider?.mutation).toBe(false);

    const transmettre = etat.elements.find((e) => e.libelle.includes("Transmettre à Super PDP"));
    expect(transmettre?.mutation).toBe(true);
  });

  it("autorise l'ouverture de modales sûres mais bloque les boutons d'envoi réels", () => {
    const btnOuvrirPdp = document.createElement("button");
    btnOuvrirPdp.type = "button";
    btnOuvrirPdp.setAttribute("data-action", "envoyer_pdp");
    btnOuvrirPdp.textContent = "Envoyer via PDP";
    expect(estElementMutation(btnOuvrirPdp)).toBe(false);

    const btnOuvrirMail = document.createElement("button");
    btnOuvrirMail.type = "button";
    btnOuvrirMail.setAttribute("data-action", "envoyer_email");
    btnOuvrirMail.textContent = "Envoyer par email";
    expect(estElementMutation(btnOuvrirMail)).toBe(false);

    const btnSubmit = document.createElement("button");
    btnSubmit.type = "submit";
    btnSubmit.textContent = "Enregistrer";
    expect(estElementMutation(btnSubmit)).toBe(true);

    const btnEnvoiFinal = document.createElement("button");
    btnEnvoiFinal.setAttribute("data-envoi-pdp", "envoyer");
    btnEnvoiFinal.textContent = "Transmettre à Super PDP";
    expect(estElementMutation(btnEnvoiFinal)).toBe(true);
  });
});
