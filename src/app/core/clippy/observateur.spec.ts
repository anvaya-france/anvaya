import { afterEach, describe, expect, it } from "vitest";

import { actionPermise, estElementMutation, natureElement, nettoyerReferences, observerEcran } from "./observateur";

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

  it("liste blanche : ne clique et ne saisit que là où rien n'est enregistré", () => {
    document.body.innerHTML = `
      <main>
        <form>
          <input id="nom" />
          <button type="button" id="ajouter">Ajouter une adresse</button>
          <button type="submit" id="enregistrer">Enregistrer</button>
          <button id="ligne">Supprimer la ligne</button>
        </form>
        <button type="button" id="livrer" data-action="livrer">Livrer</button>
        <button type="button" id="partiel" data-action="partiel">Avoir partiel</button>
        <button type="button" id="accepter-texte">Accepter le devis</button>
        <button type="button" id="acompte" data-action="facturer_acompte">Acompte…</button>
        <button type="button" id="accepter-achat" data-action="accepter_commander">Accepter et commander</button>
        <button type="button" id="envoyee" data-action="marquer_envoyee">Marquer comme envoyée</button>
        <button type="button" id="commander" data-action="commander_fournisseurs">Commander aux fournisseurs…</button>
        <button type="button" id="receptionner" data-action="receptionner">Réceptionner</button>
        <button type="button" id="valider-reception" data-action="valider">Valider la réception</button>
        <button type="button" id="joindre" data-action="joindre_piece">Joindre…</button>
        <button type="button" id="enregistrer-facture" data-action="enregistrer_facture">Enregistrer la facture</button>
        <button type="button" id="virement" data-action="virement_sepa">Virement SEPA…</button>
        <button type="button" id="exporte" data-action="marquer_exporte">Marquer comme exporté</button>
        <button type="button" id="societe" role="menuitem" data-action="changer-societe">Société Deux</button>
        <button type="button" id="retirer-societe" data-action="retirer-societe">Retirer…</button>
        <button type="button" id="ajouter-societe" data-action="ajouter-societe-sauvegarde">Ajouter depuis une sauvegarde…</button>
        <dialog open><button type="button" id="creer-commandes" data-commander="creer">Créer les 2 commandes</button></dialog>
        <button type="button" id="menu" aria-haspopup="menu">Actions</button>
        <a id="fiche" href="/clients/12">Dupont Jean</a>
        <label><input type="checkbox" id="suspendre" data-action="suspendre-relances" /> Ne pas relancer ce client</label>
        <input id="motif" placeholder="Motif" />
        <input id="recherche" type="search" />
        <div role="tablist"><button type="button" role="tab" id="onglet">Compte</button></div>
        <app-grille-lignes id="grille"></app-grille-lignes>
      </main>
      <div class="cdk-overlay-container"><button class="menu-item" id="desactiver">Désactiver</button></div>
    `;
    const nature = (id: string) => natureElement(document.getElementById(id)!);
    expect(nature("nom")).toBe("champ");
    expect(nature("ajouter")).toBe("ouverture");
    expect(nature("enregistrer")).toBe("ecriture");
    expect(nature("ligne")).toBe("ecriture");
    expect(nature("livrer")).toBe("ecriture");
    expect(nature("partiel")).toBe("ecriture");
    expect(nature("accepter-texte")).toBe("ecriture");
    expect(nature("acompte")).toBe("ouverture");
    expect(nature("accepter-achat")).toBe("ecriture");
    expect(nature("envoyee")).toBe("ecriture");
    expect(nature("commander")).toBe("ouverture");
    expect(nature("receptionner")).toBe("ecriture");
    expect(nature("valider-reception")).toBe("ecriture");
    expect(nature("joindre")).toBe("ecriture");
    expect(nature("enregistrer-facture")).toBe("ecriture");
    expect(nature("virement")).toBe("ouverture");
    expect(nature("exporte")).toBe("ecriture");
    // Sociétés (phase 14) : jamais cliqués, même si leur libellé finit par « … ».
    expect(nature("societe")).toBe("ecriture");
    expect(nature("retirer-societe")).toBe("ecriture");
    expect(nature("ajouter-societe")).toBe("ecriture");
    expect(nature("creer-commandes")).toBe("ecriture");
    expect(nature("menu")).toBe("ouverture");
    expect(nature("fiche")).toBe("navigation");
    expect(nature("suspendre")).toBe("ecriture");
    expect(nature("motif")).toBe("ecriture");
    expect(nature("recherche")).toBe("champ");
    expect(nature("onglet")).toBe("navigation");
    expect(nature("grille")).toBe("repere");
    expect(nature("desactiver")).toBe("ecriture");

    const el = (id: string) => document.getElementById(id)!;
    expect(actionPermise("cliquer", el("acompte"))).toBe(true);
    expect(actionPermise("cliquer", el("livrer"))).toBe(false);
    expect(actionPermise("saisir", el("nom"))).toBe(true);
    expect(actionPermise("saisir", el("motif"))).toBe(false);
    expect(actionPermise("cliquer", el("suspendre"))).toBe(false);
    expect(actionPermise("choisir", el("recherche"))).toBe(true);
  });

  it("masque les noms, montants et coordonnées de l'écran envoyé", () => {
    document.body.innerHTML = `
      <main>
        <h1>Jean Dupont</h1>
        <h2>Reste dû : 1 200,00 € au 13/12/2026</h2>
        <a href="/clients/12">Jean Dupont</a>
        <a href="mailto:jean@dupont.fr">jean@dupont.fr</a>
        <button type="button" aria-haspopup="menu">Appeler 06 12 34 56 78</button>
        <a href="/factures/7">FA2026-00007</a>
        <button type="button" aria-haspopup="menu" aria-label="Actions pour Jean Dupont"></button>
        <button type="button" aria-haspopup="menu" aria-label="Montant affecté à FA2026-00007"></button>
      </main>
    `;
    const etat = observerEcran("/clients/12");
    expect(etat.titrePage).toBe("Fiche client");
    expect(etat.texteResume).toBe("Reste dû : [montant] au 13/12/2026");
    const libelles = etat.elements.map((e) => e.libelle);
    expect(libelles).toEqual([
      "Fiche client",
      "[email]",
      "Appeler [téléphone]",
      "Facture",
      // Le nom vu dans un lien vers la fiche est masqué partout ; un numéro de pièce reste.
      "Actions pour Fiche client",
      "Montant affecté à FA2026-00007",
    ]);
    expect(etat.elements[1].route).toBe("[email]");
    expect(JSON.stringify(etat)).not.toContain("Dupont");
  });
});
