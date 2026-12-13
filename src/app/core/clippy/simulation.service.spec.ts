import { TestBed } from "@angular/core/testing";
import { Router } from "@angular/router";
import { describe, expect, it, vi } from "vitest";

import { detecterErreursVisibles, estElementMutation, nettoyerReferences, observerEcran } from "./observateur";
import { ClippySimulationService, FournisseurSuite } from "./simulation.service";

describe("Clippy agentique - observateur DOM, docteur d'erreurs & prise en main", () => {
  it("observe les éléments, le menu latéral, les erreurs visibles et distingue ouverture vs mutation", () => {
    const aside = document.createElement("aside");
    aside.innerHTML = `<button type="button" data-groupe="menu.create">Saisie</button>`;
    const main = document.createElement("main");
    main.innerHTML = `
      <h1>Nouvelle facture</h1>
      <div role="alert">Mentions obligatoires manquantes : garantie décennale.</div>
      <button type="button" data-action="facturer_acompte">Acompte…</button>
      <button type="submit">Créer la facture d'acompte</button>
      <select name="mode"><option value="pourcentage">%</option><option value="montant">€ TTC</option></select>
    `;
    document.body.appendChild(aside);
    document.body.appendChild(main);

    try {
      const erreurs = detecterErreursVisibles();
      expect(erreurs).toContain("Mentions obligatoires manquantes : garantie décennale.");

      const etat = observerEcran("/factures/nouveau");
      expect(etat.titrePage).toBe("Nouvelle facture");
      expect(etat.erreursVisibles.length).toBe(1);

      const btnAcompte = etat.elements.find((e) => e.libelle.includes("Acompte…"));
      const btnSubmit = etat.elements.find((e) => e.libelle.includes("Créer la facture d'acompte"));
      const btnMenu = etat.elements.find((e) => e.libelle.includes("[menu] Saisie"));
      const selectMode = etat.elements.find((e) => e.balise === "select");

      expect(btnAcompte?.mutation).toBe(false);
      expect(btnSubmit?.mutation).toBe(true);
      expect(btnMenu?.mutation).toBe(false);
      expect(selectMode?.options).toContain("pourcentage: %");
    } finally {
      nettoyerReferences();
      aside.remove();
      main.remove();
    }
  });

  it("enchaîne navigation -> observation -> saisie, bloque submit et permet « Garder la saisie »", async () => {
    const main = document.createElement("main");
    main.innerHTML = `
      <h1>Nouvelle facture</h1>
      <input id="valeur-acompte" aria-label="Acompte" />
      <button type="submit">Créer la facture d'acompte</button>
    `;
    document.body.appendChild(main);

    const submitBtn = main.querySelector<HTMLButtonElement>('button[type="submit"]')!;
    const submitClique = vi.fn();
    submitBtn.addEventListener("click", (ev) => {
      ev.preventDefault();
      submitClique();
    });
    expect(estElementMutation(submitBtn)).toBe(true);

    let urlCourante = "/tableau";
    const navigateByUrl = vi.fn(async (url: string) => {
      urlCourante = url;
      return true;
    });
    TestBed.configureTestingModule({
      providers: [
        {
          provide: Router,
          useValue: {
            get url() {
              return urlCourante;
            },
            navigateByUrl,
          },
        },
      ],
    });
    const service = TestBed.inject(ClippySimulationService);

    const fournisseurSuite = vi.fn<FournisseurSuite>(async (_q, ecran) => {
      const inputEl = ecran.elements.find((e) => e.balise === "input")!;
      const btnEl = ecran.elements.find((e) => e.balise === "button")!;
      return {
        reponse: "Je remplis 30 % et je montre le bouton de création sans cliquer.",
        plan: {
          titre: "Facture d'acompte",
          actions: [
            {
              type: "saisir" as const,
              titre: "Pourcentage d'acompte",
              explication: "Indiquez 30 %.",
              refId: inputEl.refId,
              valeur: "30",
            },
            {
              type: "cliquer" as const,
              titre: "Créer l'acompte",
              explication: "En usage réel, cliquez ici.",
              refId: btnEl.refId,
            },
          ],
          continuerApres: false,
        },
      };
    });

    try {
      await service.demarrer(
        {
          titre: "Facture d'acompte",
          actions: [
            {
              type: "naviguer",
              titre: "Ouvrir Nouvelle facture",
              explication: "Allons sur /factures/nouveau.",
              route: "/factures/nouveau",
            },
          ],
          continuerApres: true,
        },
        { vitesse: "rapide", question: "Montre-moi un acompte", fournisseurSuite },
      );

      expect(navigateByUrl).toHaveBeenCalledWith("/factures/nouveau");
      expect(fournisseurSuite).toHaveBeenCalledTimes(1);
      expect(service.aSaisiDonnees()).toBe(true);
      expect(main.querySelector<HTMLInputElement>("#valeur-acompte")!.value).toBe("30");

      await service.suivant();
      expect(submitClique).not.toHaveBeenCalled();

      // « Garder la saisie » ferme l'overlay sans revenir sur /tableau ni effacer la valeur !
      service.prendreLaMain();
      expect(service.active()).toBe(false);
      expect(urlCourante).toBe("/factures/nouveau");
      expect(main.querySelector<HTMLInputElement>("#valeur-acompte")!.value).toBe("30");
    } finally {
      nettoyerReferences();
      main.remove();
    }
  });
});
