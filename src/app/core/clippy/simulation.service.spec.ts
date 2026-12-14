import { TestBed } from "@angular/core/testing";
import { Router } from "@angular/router";
import { afterEach, describe, expect, it, vi } from "vitest";

import { PlanAgent } from "./clippy.model";
import { detecterErreursVisibles, estElementMutation, nettoyerReferences, observerEcran } from "./observateur";
import { ClippySimulationService, FournisseurSuite } from "./simulation.service";

/** Service de démonstration avec un routeur factice ; `naviguer` décide du résultat d'une navigation. */
function creerService(urlDepart: string, naviguer: (url: string, service: ClippySimulationService) => boolean = () => true) {
  let urlCourante = urlDepart;
  // eslint-disable-next-line prefer-const
  let service: ClippySimulationService;
  const navigateByUrl = vi.fn(async (url: string) => {
    if (!naviguer(url, service)) return false;
    urlCourante = url;
    return true;
  });
  TestBed.configureTestingModule({
    providers: [{ provide: Router, useValue: { get url() { return urlCourante; }, navigateByUrl } }],
  });
  service = TestBed.inject(ClippySimulationService);
  return { service, navigateByUrl, url: () => urlCourante };
}

const plan = (actions: PlanAgent["actions"], continuerApres = false): PlanAgent => ({ titre: "Démo", actions, continuerApres });

describe("Clippy agentique - observateur DOM, docteur d'erreurs & prise en main", () => {
  it("observe les éléments, le menu latéral, les erreurs visibles et distingue ouverture vs mutation", () => {
    const aside = document.createElement("aside");
    aside.innerHTML = `<button type="button" data-groupe="ventes">Ventes</button>`;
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
      const btnMenu = etat.elements.find((e) => e.libelle.includes("[menu] Ventes"));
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
      <form>
        <input id="valeur-acompte" aria-label="Acompte" />
        <button type="submit">Créer la facture d'acompte</button>
      </form>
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
      expect(service.avertissement()).toContain("Clippy ne clique pas ici");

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

  describe("fin de démonstration, références, menu", () => {
    afterEach(() => {
      nettoyerReferences();
      document.body.innerHTML = "";
      TestBed.resetTestingModule();
    });

    it("« Terminer » après un diagnostic garde la page et la saisie de l'utilisateur", async () => {
      document.body.innerHTML = `<main><h1>Nouveau client</h1><form class="ng-dirty"><input id="nom" aria-label="Nom" value="Dupont" /></form></main>`;
      const { service, navigateByUrl } = creerService("/clients/nouveau");
      const ecran = observerEcran("/clients/nouveau");
      const champ = ecran.elements.find((e) => e.balise === "input")!;
      await service.demarrer(plan([{ type: "surligner", titre: "Nom", explication: "", refId: champ.refId }]), { vitesse: "manuel" });
      await service.suivant();
      expect(service.active()).toBe(false);
      expect(navigateByUrl).not.toHaveBeenCalled();
      expect(document.querySelector<HTMLInputElement>("#nom")!.value).toBe("Dupont");
    });

    it("quitter une page en cours de saisie passe par la garde, et s'arrête si l'utilisateur refuse", async () => {
      document.body.innerHTML = `<main><form class="ng-dirty"><input id="nom" value="Dupont" /></form></main>`;
      const gardes: boolean[] = [];
      const { service, url } = creerService("/clients/nouveau", (_u, s) => {
        gardes.push(s.ignorerGarde());
        return false; // « Continuer la saisie »
      });
      await service.demarrer(plan([{ type: "naviguer", titre: "Factures", explication: "", route: "/factures" }]), { vitesse: "manuel" });
      expect(gardes).toEqual([false]);
      expect(url()).toBe("/clients/nouveau");
      expect(service.messageErreur()).toContain("votre saisie est conservée");
      await service.terminer();
    });

    it("« Précédent » montre l'étape sans refaire la saisie", async () => {
      document.body.innerHTML = `<main><form><input id="a" aria-label="Objet" /><input id="b" aria-label="Note" /></form></main>`;
      const { service } = creerService("/devis/nouveau");
      const ecran = observerEcran("/devis/nouveau");
      const [a, b] = ecran.elements;
      await service.demarrer(
        plan([
          { type: "saisir", titre: "Objet", explication: "", refId: a.refId, valeur: "Cuisine" },
          { type: "surligner", titre: "Note", explication: "", refId: b.refId },
        ]),
        { vitesse: "manuel" },
      );
      const objet = document.querySelector<HTMLInputElement>("#a")!;
      expect(objet.value).toBe("Cuisine");
      objet.value = "Salle de bain";
      await service.suivant();
      await service.precedent();
      expect(service.index()).toBe(0);
      expect(objet.value).toBe("Salle de bain");
      expect(service.peutEffacer()).toBe(true);
      await service.terminer();
    });

    it("retrouve un élément par son libellé quand sa référence a changé, et le dit s'il n'existe plus", async () => {
      document.body.innerHTML = `<main><form><input id="nom" aria-label="Raison sociale" /></form></main>`;
      const { service } = creerService("/clients/nouveau");
      await service.demarrer(
        plan([
          { type: "saisir", titre: "Raison sociale", explication: "", refId: "e99", valeur: "Bois & Fils", cible: { balise: "input", libelle: "Raison sociale" } },
          { type: "surligner", titre: "SIRET", explication: "", refId: "e98", cible: { balise: "input", libelle: "SIRET" } },
        ]),
        { vitesse: "manuel" },
      );
      expect(document.querySelector<HTMLInputElement>("#nom")!.value).toBe("Bois & Fils");
      await service.suivant();
      expect(service.avertissement()).toContain("Je ne retrouve pas « SIRET »");
      await service.terminer();
    });

    it("ne clique pas un bouton qui enregistre hors formulaire (« Livrer »)", async () => {
      document.body.innerHTML = `<main><button type="button" data-action="livrer" id="livrer">Livrer</button></main>`;
      const clic = vi.fn();
      document.querySelector("#livrer")!.addEventListener("click", clic);
      const { service } = creerService("/bons-livraison/nouveau");
      const ecran = observerEcran("/bons-livraison/nouveau");
      await service.demarrer(plan([{ type: "cliquer", titre: "Livrer", explication: "", refId: ecran.elements[0].refId }]), { vitesse: "manuel" });
      expect(clic).not.toHaveBeenCalled();
      expect(service.avertissement()).toContain("Clippy ne clique pas ici");
      await service.terminer();
    });

    it("« montrer » ouvre le groupe replié du menu sans refermer un groupe ouvert", async () => {
      document.body.innerHTML = `<aside><button type="button" data-groupe="bibliotheque" aria-expanded="false">Bibliothèque</button></aside><main></main>`;
      const groupe = document.querySelector<HTMLButtonElement>('[data-groupe="bibliotheque"]')!;
      const clic = vi.fn(() => {
        groupe.setAttribute("aria-expanded", "true");
        groupe.insertAdjacentHTML("afterend", `<a data-menu="bibliotheque.familles" href="/structure/familles-articles">Familles d'articles</a>`);
      });
      groupe.addEventListener("click", clic);
      const { service } = creerService("/tableau");
      await service.demarrer(plan([{ type: "montrer", titre: "Familles", explication: "", route: "/structure/familles-articles" }]), { vitesse: "manuel" });
      expect(clic).toHaveBeenCalledTimes(1);
      expect(service.cible()).not.toBeNull();
      expect(service.avertissement()).toBeNull();
      // Groupe déjà ouvert : rien n'est cliqué.
      await service.demarrer(plan([{ type: "montrer", titre: "Familles", explication: "", route: "/structure/familles-articles" }]), { vitesse: "manuel" });
      expect(clic).toHaveBeenCalledTimes(1);
      await service.terminer();
    });
  });
});
