import { Injectable, computed, inject, signal } from "@angular/core";
import { Router } from "@angular/router";

import { ecranDeRoute, normaliser } from "./carte";
import { GardeDemoClippy } from "./garde-demo";
import {
  ActionAgent,
  EtatEcran,
  PlanAgent,
  RectangleCible,
  VitesseSimulation,
} from "./clippy.model";
import { actionPermise, nettoyerReferences, observerEcran, trouverElementParRef } from "./observateur";

const MAX_TOURS_AUTONOMES = 6;

export type FournisseurSuite = (
  question: string,
  ecran: EtatEcran,
  etapesFaites: string[],
) => Promise<{ reponse: string; plan: PlanAgent | null }>;

/** Chemin d'une URL, sans paramètres. */
const cheminDe = (url: string) => url.split(/[?#]/)[0];

/**
 * Valeurs de `choisir` qui décochent une case, dans toutes les langues de l'interface (Gemini
 * répond dans la langue de l'utilisateur), comparées après `normaliser()`.
 */
const VALEURS_DECOCHER = new Set(["false", "0", "off", "non", "decocher", "no", "uncheck", "unchecked", "untick", "desmarcar"]);

/**
 * Moteur des démonstrations de Clippy (docs/clippy.md) :
 * exécute les actions décidées par Gemini ou l'aide locale (`naviguer`, `cliquer`, `saisir`,
 * `choisir`, `surligner`, `montrer`), ne clique ni ne saisit jamais là où cela pourrait
 * enregistrer (liste blanche de l'observateur), et ré-observe le nouvel écran quand
 * `continuerApres = true`.
 *
 * Fin d'une démonstration : on reste sur la page, rien n'est rechargé ; la saisie de
 * l'utilisateur n'est jamais perdue. Ce que Clippy a saisi peut être gardé ou effacé.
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
  /** Clippy a rempli ou choisi au moins un champ. */
  readonly aSaisiDonnees = signal(false);
  readonly messageErreur = signal<string | null>(null);
  /** Remarque sur l'étape en cours (élément introuvable, action laissée à l'utilisateur). */
  readonly avertissement = signal<string | null>(null);
  readonly cible = signal<RectangleCible | null>(null);
  readonly curseur = signal<{ x: number; y: number }>({ x: 80, y: 80 });
  /** Laisse Clippy quitter une page qu'il a lui-même remplie sans « Quitter sans enregistrer ? ». */
  readonly ignorerGarde = inject(GardeDemoClippy).ignorer;
  /** Route où la démonstration a commencé, et route actuelle (pour les boutons de fin). */
  readonly routeOrigine = signal("/tableau");
  private readonly routeCourante = signal("/tableau");
  /** Clippy a changé de page pendant la démonstration. */
  readonly aNavigue = signal(false);
  /** Pages (chemins) où Clippy a saisi quelque chose. */
  private readonly pagesRemplies = signal<ReadonlySet<string>>(new Set());
  /** Le formulaire de la page de départ contenait déjà une saisie de l'utilisateur. */
  private saisieUtilisateur = false;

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

  /** « Effacer » : Clippy a saisi sur cette page, et elle ne contenait pas déjà la saisie de l'utilisateur. */
  readonly peutEffacer = computed(() => {
    const page = cheminDe(this.routeCourante());
    if (!this.aSaisiDonnees() || !this.pagesRemplies().has(page)) return false;
    return page !== cheminDe(this.routeOrigine()) || !this.saisieUtilisateur;
  });

  /** « Revenir à la page de départ » : Clippy a changé de page. */
  readonly peutRevenir = computed(() => this.aNavigue() && cheminDe(this.routeCourante()) !== cheminDe(this.routeOrigine()));

  private vitesse: VitesseSimulation = "normale";
  private executionId = 0;
  private minuteurAuto: ReturnType<typeof setTimeout> | null = null;
  private questionInitiale = "";
  private toursEffectues = 0;
  private etapesFaites: string[] = [];
  private fournisseurSuite: FournisseurSuite | null = null;
  /** Élément montré à l'étape en cours (pour suivre le défilement et les déplacements). */
  private elementCourant: HTMLElement | null = null;
  /** Remesure régulière : un élément bouge aussi sans défilement (menu qui s'ouvre, page qui se charge). */
  private suiviCible: ReturnType<typeof setInterval> | null = null;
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
    this.avertissement.set(null);

    if (!this.active()) {
      const url = this.router.url || "/tableau";
      this.routeOrigine.set(url);
      this.routeCourante.set(url);
      this.aNavigue.set(false);
      this.pagesRemplies.set(new Set());
      // Une saisie en cours de l'utilisateur ne doit jamais être perdue.
      this.saisieUtilisateur = typeof document !== "undefined" && !!document.querySelector("main form.ng-dirty");
    }

    this.titre.set(plan.titre || $localize`Démonstration guidée`);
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
      if (this.suiviCible === null) this.suiviCible = setInterval(() => this.rafraichirCible(), 250);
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

    // Fin du lot courant : si Gemini a demandé de ré-observer le nouvel écran, on enchaîne.
    if (this.peutContinuer() && this.fournisseurSuite && this.toursEffectues < MAX_TOURS_AUTONOMES) {
      this.executionId += 1;
      await this.observerEtPoursuivre(this.executionId);
      return;
    }

    await this.terminer();
  }

  /** Revient à l'étape précédente : la montre de nouveau, sans refaire le clic ni la saisie. */
  async precedent(): Promise<void> {
    if (!this.active() || this.enObservation()) return;
    const prec = Math.max(0, this.index() - 1);
    this.executionId += 1;
    await this.executerAction(prec, this.executionId, { appliquer: false });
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
   * Termine la démonstration et reste sur la page affichée, avec ce que Clippy y a saisi.
   * `effacer` : recharge la page pour effacer cette saisie (seulement si `peutEffacer`).
   * `revenir` : retourne à la page de départ (ce que Clippy a saisi ailleurs est abandonné).
   */
  async terminer(options: { effacer?: boolean; revenir?: boolean } = {}): Promise<void> {
    const effacer = !!options.effacer && this.peutEffacer();
    const revenir = !!options.revenir && this.peutRevenir();
    const retour = this.routeOrigine();
    this.nettoyer();

    if (!effacer && !revenir) return;
    this.ignorerGarde.set(true);
    try {
      if (revenir) {
        await this.router.navigateByUrl(retour);
      } else {
        const ici = this.router.url;
        await this.router.navigateByUrl("/tableau", { skipLocationChange: true });
        await this.router.navigateByUrl(ici);
      }
    } finally {
      this.ignorerGarde.set(false);
    }
  }

  /** Garder la saisie de Clippy (synonyme de `terminer()`). */
  prendreLaMain(): void {
    void this.terminer();
  }

  /** Quitter (bandeau, Échap) : comme « Terminer », sans rien effacer. */
  async quitter(): Promise<void> {
    await this.terminer();
  }

  private nettoyer(): void {
    this.annulerMinuteur();
    this.executionId += 1;
    this.active.set(false);
    this.actions.set([]);
    this.cible.set(null);
    this.enFrappe.set(false);
    this.enObservation.set(false);
    this.enPause.set(false);
    this.peutContinuer.set(false);
    this.messageErreur.set(null);
    this.avertissement.set(null);
    this.elementCourant = null;
    if (this.suiviCible !== null) {
      clearInterval(this.suiviCible);
      this.suiviCible = null;
    }
    nettoyerReferences();
    if (typeof window !== "undefined") {
      window.removeEventListener("resize", this.ecouteurRedim);
      window.removeEventListener("scroll", this.ecouteurRedim, true);
    }
  }

  private async executerAction(i: number, exec: number, options: { appliquer?: boolean } = {}): Promise<void> {
    const appliquer = options.appliquer ?? true;
    const liste = this.actions();
    if (!liste[i] || exec !== this.executionId) return;

    this.annulerMinuteur();
    this.index.set(i);
    this.messageErreur.set(null);
    this.avertissement.set(null);
    const action = liste[i];
    const estDerniere = i === liste.length - 1;

    if (action.type === "naviguer" && action.route) {
      this.cible.set(null);
      if (!appliquer) return;
      const partOrigine = !this.aNavigue();
      // Quitter la page de départ où l'utilisateur avait commencé une saisie : la garde lui demande.
      this.ignorerGarde.set(!(partOrigine && this.saisieUtilisateur));
      let ok: boolean | null = true;
      try {
        ok = await this.router.navigateByUrl(action.route);
      } finally {
        this.ignorerGarde.set(false);
      }
      if (exec !== this.executionId) return;
      if (ok === false) {
        this.messageErreur.set($localize`Démonstration arrêtée : votre saisie est conservée.`);
        return;
      }
      this.routeCourante.set(this.router.url);
      if (cheminDe(this.router.url) !== cheminDe(this.routeOrigine())) this.aNavigue.set(true);
      this.etapesFaites.push(`naviguer(${action.route})`);
      await this.attendreChargementPage(exec);
      if (exec !== this.executionId) return;

      // Dernière action avec continuerApres : on observe le nouvel écran et on enchaîne.
      if (estDerniere && this.peutContinuer()) {
        await this.attendre(this.vitesse === "rapide" ? 300 : 650);
        if (exec !== this.executionId) return;
        await this.observerEtPoursuivre(exec);
      } else if (!this.enPause() && i + 1 < liste.length) {
        this.programmerSuite(exec);
      }
      return;
    }

    const el = action.type === "montrer" ? await this.elementDuMenu(action.route ?? "", appliquer) : this.trouverElement(action);
    if (exec !== this.executionId) return;
    this.elementCourant = el;
    if (!el) {
      this.cible.set(null);
      const nom = action.cible?.libelle ?? action.route ?? action.titre;
      this.avertissement.set($localize`Je ne retrouve pas « ${nom}:element: » sur cet écran.`);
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

    this.placer(el);

    if (!appliquer) return;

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

    if (estDerniere && this.peutContinuer() && !this.enPause()) {
      await this.attendre(this.vitesse === "rapide" ? 350 : 800);
      if (exec !== this.executionId) return;
      await this.observerEtPoursuivre(exec);
    } else if (!this.enPause() && i + 1 < liste.length) {
      this.programmerSuite(exec);
    }
  }

  /**
   * L'élément d'une action : par sa référence, ou, si elle a changé (écran redessiné, plan
   * rejoué), en cherchant de nouveau l'élément de même balise et de même libellé.
   */
  private trouverElement(action: ActionAgent): HTMLElement | null {
    const parRef = action.refId ? trouverElementParRef(action.refId) : null;
    const voulue = action.cible;
    if (!voulue) return parRef;
    if (parRef && parRef.tagName.toLowerCase() === voulue.balise) return parRef;
    const ecran = observerEcran(this.router.url || "/tableau");
    const libelle = normaliser(voulue.libelle);
    const candidats = ecran.elements.filter((e) => e.balise === voulue.balise);
    const trouve =
      candidats.find((e) => normaliser(e.libelle) === libelle) ?? candidats.find((e) => libelle && normaliser(e.libelle).includes(libelle));
    return trouve ? trouverElementParRef(trouve.refId) : null;
  }

  /**
   * Entrée du menu d'une route (« montrer ») : ouvre son groupe s'il est replié (ou « + Nouveau »
   * pour une création), sans jamais refermer un groupe ouvert.
   */
  private async elementDuMenu(route: string, ouvrir: boolean): Promise<HTMLElement | null> {
    if (typeof document === "undefined") return null;
    const ecran = ecranDeRoute(route);
    if (!ecran) return null;
    const selecteur = `aside a[data-menu="${CSS.escape(ecran.id)}"]`;
    let lien = document.querySelector<HTMLElement>(selecteur);
    if (!lien && ouvrir) {
      const declencheur = ecran.creation
        ? document.querySelector<HTMLElement>('aside [data-menu="nouveau"]')
        : document.querySelector<HTMLElement>(`aside [data-groupe="${CSS.escape(ecran.groupe)}"]`);
      if (declencheur && declencheur.getAttribute("aria-expanded") !== "true") {
        declencheur.click();
        await this.attendre(250);
      }
      lien = document.querySelector<HTMLElement>(selecteur);
    }
    return lien;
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
        this.peutContinuer.set(suite.plan.continuerApres && this.toursEffectues < MAX_TOURS_AUTONOMES);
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
      this.messageErreur.set(e instanceof Error ? e.message : $localize`Clippy n'a pas pu analyser l'écran suivant.`);
    }
  }

  private noterSaisie(): void {
    this.aSaisiDonnees.set(true);
    const page = cheminDe(this.router.url || "/tableau");
    this.routeCourante.set(this.router.url || "/tableau");
    this.pagesRemplies.update((s) => (s.has(page) ? s : new Set([...s, page])));
  }

  private async appliquerActionDom(el: HTMLElement, action: ActionAgent, exec: number): Promise<void> {
    if (action.type === "surligner" || action.type === "montrer") return;

    // VERROU : Clippy ne clique et ne saisit que là où rien ne peut être enregistré.
    if (action.type === "cliquer" || action.type === "saisir" || action.type === "choisir") {
      if (!actionPermise(action.type, el)) {
        this.avertissement.set(
          action.type === "cliquer"
            ? $localize`Clippy ne clique pas ici : cela enregistrerait. À vous de cliquer quand vous êtes prêt.`
            : $localize`Ce champ enregistre dès qu'il change : à vous de le remplir.`,
        );
        return;
      }
    }

    if (action.type === "cliquer") {
      if (el instanceof HTMLInputElement && (el.type === "checkbox" || el.type === "radio")) {
        el.checked = el.type === "radio" ? true : !el.checked;
        el.dispatchEvent(new Event("input", { bubbles: true }));
        el.dispatchEvent(new Event("change", { bubbles: true }));
        this.noterSaisie();
        return;
      }
      el.click();
      return;
    }

    if (action.type === "choisir" && el instanceof HTMLInputElement && (el.type === "checkbox" || el.type === "radio")) {
      const souhait = !VALEURS_DECOCHER.has(normaliser(action.valeur ?? "true"));
      el.checked = el.type === "radio" ? true : souhait;
      el.dispatchEvent(new Event("input", { bubbles: true }));
      el.dispatchEvent(new Event("change", { bubbles: true }));
      this.noterSaisie();
      return;
    }

    if (action.type === "choisir" && el instanceof HTMLSelectElement && action.valeur) {
      const v = action.valeur.trim().toLowerCase();
      const options = Array.from(el.options).filter((o) => !o.disabled);
      const texte = (o: HTMLOptionElement) => (o.textContent || "").trim().toLowerCase();
      // Valeur ou libellé exacts d'abord, puis un libellé qui contient la valeur.
      const option =
        options.find((o) => o.value.toLowerCase() === v || texte(o) === v) ?? options.find((o) => texte(o).includes(v));
      if (option) {
        el.value = option.value;
        el.dispatchEvent(new Event("change", { bubbles: true }));
        this.noterSaisie();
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
      this.noterSaisie();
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
    const el = this.elementCourant;
    if (el?.isConnected && this.cible()) this.placer(el);
  }

  /** Pose le projecteur et le curseur sur l'élément (sans rien changer s'il n'a pas bougé). */
  private placer(el: HTMLElement): void {
    const rect = this.mesurer(el);
    const avant = this.cible();
    if (avant && avant.top === rect.top && avant.left === rect.left && avant.width === rect.width && avant.height === rect.height) return;
    this.cible.set(rect);
    this.curseur.set({
      x: Math.round(rect.left + Math.min(rect.width * 0.55, 160)),
      y: Math.round(rect.top + rect.height * 0.5),
    });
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

  /**
   * Attend la fin d'un éventuel « Chargement… » après une navigation : les écrans marquent leur
   * message de chargement `data-chargement`, quelle que soit la langue de l'interface.
   */
  private async attendreChargementPage(exec: number): Promise<void> {
    await this.attendre(250);
    if (typeof document === "undefined") return;
    const debut = Date.now();
    while (exec === this.executionId && Date.now() - debut < 2500) {
      if (!document.querySelector("main [data-chargement]")) break;
      await this.attendre(100);
    }
  }

  private attendre(ms: number): Promise<void> {
    return new Promise((resolve) => setTimeout(resolve, ms));
  }
}
