import { Injectable, computed, inject, signal } from "@angular/core";
import { Router } from "@angular/router";

import {
  ActionAgent,
  EtatEcran,
  PlanAgent,
  RectangleCible,
  VitesseSimulation,
} from "./clippy.model";
import { estElementMutation, nettoyerReferences, observerEcran, trouverElementParRef } from "./observateur";

const MAX_TOURS_AUTONOMES = 6;

export type FournisseurSuite = (
  question: string,
  ecran: EtatEcran,
  etapesFaites: string[],
) => Promise<{ reponse: string; plan: PlanAgent | null }>;

/**
 * Moteur d'exécution agentique non destructif :
 * exécute les actions génériques décidées par Gemini (`naviguer`, `cliquer`, `saisir`,
 * `choisir`, `surligner`), bloque matériellement tout clic sur un bouton d'écriture en base,
 * et ré-observe dynamiquement les nouveaux écrans quand `continuerApres = true`.
 */
@Injectable({ providedIn: "root" })
export class ClippySimulationService {
  private readonly router = inject(Router);

  readonly active = signal(false);
  readonly titre = signal("");
  readonly actions = signal<ActionAgent[]>([]);
  readonly index = signal(0);
  readonly enPause = signal(false);
  readonly enFrappe = signal(false);
  readonly enObservation = signal(false);
  /** True dès que Clippy a rempli ou sélectionné au moins un champ (active « Garder la saisie »). */
  readonly aSaisiDonnees = signal(false);
  readonly messageErreur = signal<string | null>(null);
  readonly cible = signal<RectangleCible | null>(null);
  readonly curseur = signal<{ x: number; y: number }>({ x: 80, y: 80 });
  /** Permet de quitter un formulaire simulé sans afficher « Quitter sans enregistrer ? ». */
  readonly ignorerGarde = signal(false);

  readonly actionActuelle = computed<ActionAgent | null>(() => {
    const liste = this.actions();
    const i = this.index();
    return i >= 0 && i < liste.length ? liste[i] : null;
  });

  readonly progression = computed(() => {
    const total = this.actions().length;
    return { courant: total ? this.index() + 1 : 0, total };
  });

  readonly peutContinuer = signal(false);

  private routeOrigine = "/tableau";
  private vitesse: VitesseSimulation = "normale";
  private executionId = 0;
  private minuteurAuto: ReturnType<typeof setTimeout> | null = null;
  private questionInitiale = "";
  private toursEffectues = 0;
  private etapesFaites: string[] = [];
  private fournisseurSuite: FournisseurSuite | null = null;
  private readonly ecouteurRedim = () => this.rafraichirCible();

  async demarrer(
    plan: PlanAgent,
    options: {
      vitesse?: VitesseSimulation;
      question?: string;
      fournisseurSuite?: FournisseurSuite;
    } = {},
  ): Promise<boolean> {
    if (!plan.actions.length) return false;

    this.annulerMinuteur();
    this.executionId += 1;
    const exec = this.executionId;
    this.vitesse = options.vitesse ?? "normale";
    this.questionInitiale = options.question ?? plan.titre;
    this.fournisseurSuite = options.fournisseurSuite ?? null;
    this.toursEffectues = 1;
    this.etapesFaites = [];
    this.aSaisiDonnees.set(false);
    this.messageErreur.set(null);

    if (!this.active()) {
      this.routeOrigine = this.router.url || "/tableau";
    }

    this.titre.set(plan.titre || "Démonstration guidée");
    this.actions.set(plan.actions);
    this.peutContinuer.set(plan.continuerApres && !!this.fournisseurSuite);
    this.index.set(0);
    this.enPause.set(this.vitesse === "manuel");
    this.enObservation.set(false);
    this.active.set(true);
    this.cible.set(null);

    if (typeof window !== "undefined") {
      window.addEventListener("resize", this.ecouteurRedim);
      window.addEventListener("scroll", this.ecouteurRedim, true);
    }

    await this.executerAction(0, exec);
    return true;
  }

  async suivant(): Promise<void> {
    if (!this.active() || this.enObservation()) return;
    const liste = this.actions();
    const prochain = this.index() + 1;

    if (prochain < liste.length) {
      this.executionId += 1;
      await this.executerAction(prochain, this.executionId);
      return;
    }

    // Fin du lot courant : si Gemini a demandé de ré-observer le nouvel écran, on enchaîne !
    if (this.peutContinuer() && this.fournisseurSuite && this.toursEffectues < MAX_TOURS_AUTONOMES) {
      this.executionId += 1;
      await this.observerEtPoursuivre(this.executionId);
      return;
    }

    await this.quitter();
  }

  async precedent(): Promise<void> {
    if (!this.active() || this.enObservation()) return;
    const prec = Math.max(0, this.index() - 1);
    this.executionId += 1;
    await this.executerAction(prec, this.executionId);
  }

  basculerPause(): void {
    if (!this.active()) return;
    const pause = !this.enPause();
    this.enPause.set(pause);
    if (pause) {
      this.annulerMinuteur();
    } else if (!this.enObservation()) {
      this.programmerSuite(this.executionId);
    }
  }

  /**
   * Ferme le calque de simulation SANS réinitialiser le formulaire ni quitter l'écran courant,
   * afin que l'utilisateur puisse relire, ajuster et enregistrer lui-même la saisie pré-remplie.
   */
  prendreLaMain(): void {
    this.annulerMinuteur();
    this.executionId += 1;
    this.active.set(false);
    this.actions.set([]);
    this.cible.set(null);
    this.enFrappe.set(false);
    this.enObservation.set(false);
    this.enPause.set(false);
    this.peutContinuer.set(false);
    this.aSaisiDonnees.set(false);
    this.messageErreur.set(null);
    nettoyerReferences();

    if (typeof window !== "undefined") {
      window.removeEventListener("resize", this.ecouteurRedim);
      window.removeEventListener("scroll", this.ecouteurRedim, true);
    }
  }

  async quitter(): Promise<void> {
    this.annulerMinuteur();
    this.executionId += 1;
    const retour = this.routeOrigine;
    const routeActuelle = this.router.url;

    this.active.set(false);
    this.actions.set([]);
    this.cible.set(null);
    this.enFrappe.set(false);
    this.enObservation.set(false);
    this.enPause.set(false);
    this.peutContinuer.set(false);
    this.aSaisiDonnees.set(false);
    this.messageErreur.set(null);
    nettoyerReferences();

    if (typeof window !== "undefined") {
      window.removeEventListener("resize", this.ecouteurRedim);
      window.removeEventListener("scroll", this.ecouteurRedim, true);
    }

    // Nettoyage propre : retour sur l'écran d'origine sans rien enregistrer ni alerter.
    this.ignorerGarde.set(true);
    try {
      if (routeActuelle !== retour) {
        await this.router.navigateByUrl(retour);
      } else {
        await this.router.navigateByUrl("/tableau", { skipLocationChange: true });
        await this.router.navigateByUrl(retour);
      }
    } finally {
      this.ignorerGarde.set(false);
    }
  }

  private async executerAction(i: number, exec: number): Promise<void> {
    const liste = this.actions();
    if (!liste[i] || exec !== this.executionId) return;

    this.annulerMinuteur();
    this.index.set(i);
    this.messageErreur.set(null);
    const action = liste[i];

    if (action.type === "naviguer" && action.route) {
      this.cible.set(null);
      this.etapesFaites.push(`naviguer(${action.route})`);
      this.ignorerGarde.set(true);
      try {
        await this.router.navigateByUrl(action.route);
      } finally {
        this.ignorerGarde.set(false);
      }
      if (exec !== this.executionId) return;
      await this.attendreChargementPage(exec);
      if (exec !== this.executionId) return;

      // Après une navigation, si c'est la dernière action et continuerApres est actif,
      // on enchaîne automatiquement l'observation du nouvel écran.
      const estDerniere = i === liste.length - 1;
      if (estDerniere && this.peutContinuer()) {
        await this.attendre(this.vitesse === "rapide" ? 300 : 650);
        if (exec !== this.executionId) return;
        await this.observerEtPoursuivre(exec);
      } else if (!this.enPause() && i + 1 < liste.length) {
        this.programmerSuite(exec);
      }
      return;
    }

    const el = action.refId ? trouverElementParRef(action.refId) : null;
    if (!el) {
      this.cible.set(null);
      if (!this.enPause() && i + 1 < liste.length) {
        this.programmerSuite(exec);
      }
      return;
    }

    if (typeof el.scrollIntoView === "function") {
      el.scrollIntoView({ behavior: "smooth", block: "center" });
    }
    await this.attendre(200);
    if (exec !== this.executionId) return;

    const rect = this.mesurer(el);
    this.cible.set(rect);
    this.curseur.set({
      x: Math.round(rect.left + Math.min(rect.width * 0.55, 160)),
      y: Math.round(rect.top + rect.height * 0.5),
    });

    await this.attendre(this.vitesse === "rapide" ? 180 : 340);
    if (exec !== this.executionId) return;

    this.enFrappe.set(true);
    try {
      await this.appliquerActionDom(el, action, exec);
    } finally {
      if (exec === this.executionId) {
        this.enFrappe.set(false);
        this.rafraichirCible();
      }
    }

    if (exec !== this.executionId) return;
    this.etapesFaites.push(`${action.type}(${action.titre || action.refId || ""})`);

    const estDerniere = i === liste.length - 1;
    if (estDerniere && this.peutContinuer() && !this.enPause()) {
      await this.attendre(this.vitesse === "rapide" ? 350 : 800);
      if (exec !== this.executionId) return;
      await this.observerEtPoursuivre(exec);
    } else if (!this.enPause() && i + 1 < liste.length) {
      this.programmerSuite(exec);
    }
  }

  private async observerEtPoursuivre(exec: number): Promise<void> {
    if (!this.fournisseurSuite || this.toursEffectues >= MAX_TOURS_AUTONOMES) {
      this.peutContinuer.set(false);
      return;
    }

    this.enObservation.set(true);
    this.cible.set(null);
    this.toursEffectues += 1;

    try {
      await this.attendreChargementPage(exec);
      if (exec !== this.executionId) return;

      const ecran = observerEcran(this.router.url || "/tableau");
      const suite = await this.fournisseurSuite(this.questionInitiale, ecran, [...this.etapesFaites]);
      if (exec !== this.executionId) return;

      if (suite.plan && suite.plan.actions.length > 0) {
        this.actions.set(suite.plan.actions);
        if (suite.plan.titre) this.titre.set(suite.plan.titre);
        this.peutContinuer.set(
          suite.plan.continuerApres && this.toursEffectues < MAX_TOURS_AUTONOMES,
        );
        this.index.set(0);
        this.enObservation.set(false);
        await this.executerAction(0, exec);
      } else {
        this.peutContinuer.set(false);
        this.enObservation.set(false);
      }
    } catch (e) {
      if (exec !== this.executionId) return;
      this.peutContinuer.set(false);
      this.enObservation.set(false);
      this.messageErreur.set(
        e instanceof Error ? e.message : "Clippy n'a pas pu analyser l'écran suivant.",
      );
    }
  }

  private async appliquerActionDom(el: HTMLElement, action: ActionAgent, exec: number): Promise<void> {
    if (action.type === "surligner") return;

    // VERROU DE SÉCURITÉ : jamais de clic réel sur un bouton qui écrit en base SQLite.
    if (action.type === "cliquer") {
      if (estElementMutation(el)) {
        return;
      }
      if (el instanceof HTMLInputElement && (el.type === "checkbox" || el.type === "radio")) {
        el.checked = el.type === "radio" ? true : !el.checked;
        el.dispatchEvent(new Event("input", { bubbles: true }));
        el.dispatchEvent(new Event("change", { bubbles: true }));
        this.aSaisiDonnees.set(true);
        return;
      }
      el.click();
      return;
    }

    if (action.type === "choisir" && el instanceof HTMLInputElement && (el.type === "checkbox" || el.type === "radio")) {
      const v = (action.valeur ?? "true").trim().toLowerCase();
      const souhait = !["false", "0", "non", "off", "decocher"].includes(v);
      el.checked = el.type === "radio" ? true : souhait;
      el.dispatchEvent(new Event("input", { bubbles: true }));
      el.dispatchEvent(new Event("change", { bubbles: true }));
      this.aSaisiDonnees.set(true);
      return;
    }

    if (action.type === "choisir" && el instanceof HTMLSelectElement && action.valeur) {
      const v = action.valeur.trim().toLowerCase();
      const option = Array.from(el.options).find(
        (o) =>
          o.value.toLowerCase() === v ||
          (o.textContent || "").trim().toLowerCase() === v ||
          (o.textContent || "").trim().toLowerCase().includes(v),
      );
      if (option && !option.disabled) {
        el.value = option.value;
        el.dispatchEvent(new Event("change", { bubbles: true }));
        this.aSaisiDonnees.set(true);
      }
      return;
    }

    if (
      action.type === "saisir" &&
      (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement) &&
      action.valeur !== undefined &&
      action.valeur !== null
    ) {
      const texte = action.valeur;
      const pasMs = this.vitesse === "rapide" ? 14 : 30;
      this.definirValeurChamp(el, "");
      for (let k = 1; k <= texte.length; k++) {
        if (exec !== this.executionId) return;
        this.definirValeurChamp(el, texte.slice(0, k));
        await this.attendre(pasMs);
      }
      el.dispatchEvent(new Event("change", { bubbles: true }));
      this.aSaisiDonnees.set(true);
    }
  }

  private definirValeurChamp(el: HTMLInputElement | HTMLTextAreaElement, valeur: string): void {
    const proto = el instanceof HTMLTextAreaElement ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
    const desc = Object.getOwnPropertyDescriptor(proto, "value");
    if (desc?.set) {
      desc.set.call(el, valeur);
    } else {
      el.value = valeur;
    }
    el.dispatchEvent(new Event("input", { bubbles: true }));
  }

  private programmerSuite(exec: number): void {
    this.annulerMinuteur();
    const delai = this.vitesse === "rapide" ? 1300 : 2500;
    this.minuteurAuto = setTimeout(() => {
      if (exec !== this.executionId || this.enPause()) return;
      void this.suivant();
    }, delai);
  }

  private annulerMinuteur(): void {
    if (this.minuteurAuto !== null) {
      clearTimeout(this.minuteurAuto);
      this.minuteurAuto = null;
    }
  }

  private rafraichirCible(): void {
    const action = this.actionActuelle();
    if (!action?.refId) return;
    const el = trouverElementParRef(action.refId);
    if (el) {
      this.cible.set(this.mesurer(el));
    }
  }

  private mesurer(el: HTMLElement): RectangleCible {
    const r = el.getBoundingClientRect();
    const marge = 6;
    return {
      top: Math.max(0, r.top - marge),
      left: Math.max(0, r.left - marge),
      width: r.width + marge * 2,
      height: r.height + marge * 2,
    };
  }

  /** Attend la fin d'un éventuel « Chargement… » Angular après une navigation. */
  private async attendreChargementPage(exec: number): Promise<void> {
    await this.attendre(250);
    if (typeof document === "undefined") return;
    const debut = Date.now();
    while (exec === this.executionId && Date.now() - debut < 2500) {
      const main = document.querySelector("main");
      const texte = main?.textContent?.trim() ?? "";
      if (!texte.startsWith("Chargement")) break;
      await this.attendre(100);
    }
  }

  private attendre(ms: number): Promise<void> {
    return new Promise((resolve) => setTimeout(resolve, ms));
  }
}
