import { DestroyRef, Injectable, computed, inject, signal } from "@angular/core";
import { NavigationEnd, Router } from "@angular/router";
import { filter } from "rxjs";

import { ErreurApp, appeler, baseDisponible, versErreurApp } from "../commande";
import { ParametresService } from "../parametres/parametres.service";
import {
  EtatEcran,
  MessageClippy,
  ParametresClippy,
  ParametresClippySaisie,
  PlanAgent,
  ReponseClippy,
  RequeteClippy,
} from "./clippy.model";
import { lignesCarte } from "./carte";
import { repondreHorsLigne } from "./hors-ligne";
import { detecterErreursVisibles, observerEcran } from "./observateur";
import { ClippySimulationService } from "./simulation.service";
import { suggestionsPourRoute } from "./suggestions";

const CLE_SESSION = "anvaya.clippy.session.v1";
const MAX_MESSAGES_SESSION = 30;

/** Gemini injoignable, trop lent ou surchargé : l'aide locale prend le relais. */
function geminiIndisponible(err: ErreurApp): boolean {
  return err.type === "validation" && err.champ === "gemini";
}

/**
 * Joint à chaque action l'élément visé tel qu'il était à l'observation (balise, libellé) :
 * la démonstration le retrouve si sa référence change (écran redessiné, plan rejoué).
 */
export function avecCibles(plan: PlanAgent | null, ecran: EtatEcran): PlanAgent | null {
  if (!plan) return plan;
  const parRef = new Map(ecran.elements.map((e) => [e.refId, e]));
  return {
    ...plan,
    actions: plan.actions.map((a) => {
      const el = a.refId ? parRef.get(a.refId) : undefined;
      return el ? { ...a, cible: { balise: el.balise, libelle: el.libelle } } : a;
    }),
  };
}

const MESSAGE_BIENVENUE: MessageClippy = {
  id: "bienvenue",
  role: "model",
  texte: $localize`Bonjour, je suis **Clippy** ! Je vois l'écran devant vous et je peux vous guider sur **anvaya** : facture d'acompte, **Super PDP**, **Outlook / SMTP**, **Google Drive**, devis, articles, FAB-DIS ou configurateur.`,
};

@Injectable({ providedIn: "root" })
export class ClippyService {
  private readonly router = inject(Router);
  private readonly destroyRef = inject(DestroyRef);
  private readonly parametresApp = inject(ParametresService);
  private readonly simulation = inject(ClippySimulationService);

  readonly ouvert = signal(false);
  readonly chargement = signal(false);
  readonly erreursEcran = signal<string[]>([]);
  readonly routeActuelle = signal<string>(this.router.url || "/tableau");
  readonly suggestions = computed(() => suggestionsPourRoute(this.routeActuelle()));
  readonly parametres = signal<ParametresClippy>({
    modele: "gemini-2.5-flash",
    cleEnregistree: false,
    vitesse: "normale",
  });
  readonly messages = signal<MessageClippy[]>(this.chargerSession());

  private compteur = this.messages().length + 1;
  private requeteActiveId = 0;
  private minuteurErreurs: ReturnType<typeof setTimeout> | null = null;

  constructor() {
    void this.chargerParametres();
    this.initialiserVeilleEcran();
  }

  private initialiserVeilleEcran(): void {
    const sub = this.router.events
      .pipe(filter((e): e is NavigationEnd => e instanceof NavigationEnd))
      .subscribe((e) => {
        this.routeActuelle.set(e.urlAfterRedirects || e.url || "/tableau");
        this.planifierDetectionErreurs(200);
      });

    let observer: MutationObserver | null = null;
    if (typeof window !== "undefined" && typeof MutationObserver !== "undefined" && document.body) {
      observer = new MutationObserver(() => this.planifierDetectionErreurs(350));
      observer.observe(document.body, {
        subtree: true,
        childList: true,
        attributes: true,
        attributeFilter: ["aria-invalid", "open", "hidden"],
      });
      this.planifierDetectionErreurs(250);
    }

    this.destroyRef.onDestroy(() => {
      sub.unsubscribe();
      observer?.disconnect();
      if (this.minuteurErreurs !== null) {
        clearTimeout(this.minuteurErreurs);
        this.minuteurErreurs = null;
      }
    });
  }

  private planifierDetectionErreurs(delaiMs: number): void {
    if (this.minuteurErreurs !== null) {
      clearTimeout(this.minuteurErreurs);
    }
    this.minuteurErreurs = setTimeout(() => {
      this.minuteurErreurs = null;
      if (!this.simulation.active()) {
        this.erreursEcran.set(detecterErreursVisibles());
      }
    }, delaiMs);
  }

  basculer(): void {
    const prochain = !this.ouvert();
    this.ouvert.set(prochain);
    if (prochain) {
      this.routeActuelle.set(this.router.url || "/tableau");
      this.erreursEcran.set(detecterErreursVisibles());
      void this.chargerParametres();
    }
  }

  async diagnostiquerErreurs(): Promise<void> {
    await this.envoyer(
      $localize`Explique-moi pourquoi cet écran bloque ou affiche une alerte, et surligne exactement les champs à corriger.`,
    );
  }

  fermer(): void {
    this.ouvert.set(false);
  }

  annulerRequete(): void {
    if (!this.chargement()) return;
    this.requeteActiveId += 1;
    this.chargement.set(false);
  }

  reinitialiserConversation(): void {
    this.annulerRequete();
    this.messages.set([MESSAGE_BIENVENUE]);
    this.sauvegarderSession([MESSAGE_BIENVENUE]);
  }

  async chargerParametres(): Promise<ParametresClippy> {
    if (!baseDisponible) return this.parametres();
    try {
      const reg = await appeler<ParametresClippy>("lire_parametres_clippy");
      this.parametres.set(reg);
      return reg;
    } catch {
      return this.parametres();
    }
  }

  async enregistrerParametres(saisie: ParametresClippySaisie): Promise<ParametresClippy> {
    const reg = await appeler<ParametresClippy>("enregistrer_parametres_clippy", { saisie });
    this.parametres.set(reg);
    return reg;
  }

  async testerConnexion(modele?: string, cleApi?: string): Promise<string> {
    return appeler<string>("tester_clippy", {
      modele: modele || null,
      cleApi: cleApi || null,
    });
  }

  /** Modèles Gemini que la clé permet (`gemini-…` avec generateContent). */
  async listerModeles(cleApi?: string): Promise<{ valeur: string; libelle: string }[]> {
    return appeler<{ valeur: string; libelle: string }[]>("lister_modeles_clippy", { cleApi: cleApi || null });
  }

  async envoyer(question: string): Promise<void> {
    const propre = question.trim();
    if (!propre || this.chargement()) return;

    const historique = this.messages()
      .filter((m) => m.id !== "bienvenue" && !m.erreur)
      .slice(-8)
      .map((m) => ({ role: m.role, texte: m.texte }));

    this.ajouter({ role: "user", texte: propre });
    this.chargement.set(true);
    this.requeteActiveId += 1;
    const idReq = this.requeteActiveId;

    const ecran = observerEcran(this.router.url || "/tableau");

    try {
      const reg = await this.chargerParametres();
      if (idReq !== this.requeteActiveId) return;

      // Mode hors-ligne instantané si aucune clé API Gemini n'est enregistrée (ou hors Tauri).
      if (!baseDisponible || !reg.cleEnregistree) {
        const repLocale = repondreHorsLigne(propre, ecran);
        repLocale.plan = avecCibles(repLocale.plan, ecran);
        this.ajouter({
          role: "model",
          texte: repLocale.reponse,
          plan: repLocale.plan,
          questionOrigine: propre,
          horsLigne: true,
        });
        if (repLocale.plan && repLocale.plan.actions.length > 0) {
          await this.lancerPlan(repLocale.plan, propre);
        }
        return;
      }

      const requete: RequeteClippy = {
        historique,
        question: propre,
        activite: this.parametresApp.activite(),
        ecran,
        modeSuite: false,
        etapesFaites: [],
        carte: lignesCarte(),
      };
      const rep = await appeler<ReponseClippy>("clippy_discuter", { requete });
      if (idReq !== this.requeteActiveId) return;
      rep.plan = avecCibles(rep.plan, ecran);

      this.ajouter({
        role: "model",
        texte: rep.reponse,
        plan: rep.plan,
        questionOrigine: propre,
      });

      if (rep.plan && rep.plan.actions.length > 0) {
        await this.lancerPlan(rep.plan, propre);
      }
    } catch (e) {
      if (idReq !== this.requeteActiveId) return;
      const err = versErreurApp(e);
      // Secours hors ligne si Gemini est injoignable, trop lent ou surchargé.
      if (geminiIndisponible(err)) {
        const secours = repondreHorsLigne(propre, ecran);
        secours.plan = avecCibles(secours.plan, ecran);
        this.ajouter({
          role: "model",
          texte: [$localize`*(${err.message}:erreur: - réponse locale de secours)*`, "", secours.reponse].join("\n"),
          plan: secours.plan,
          questionOrigine: propre,
          horsLigne: true,
        });
        if (secours.plan && secours.plan.actions.length > 0) {
          await this.lancerPlan(secours.plan, propre);
        }
      } else {
        this.ajouter({
          role: "model",
          texte: err.message,
          erreur: true,
        });
      }
    } finally {
      if (idReq === this.requeteActiveId) {
        this.chargement.set(false);
      }
    }
  }

  async lancerPlan(plan: PlanAgent, question: string): Promise<void> {
    this.ouvert.set(false);
    await this.simulation.demarrer(plan, {
      vitesse: this.parametres().vitesse,
      question,
      fournisseurSuite:
        plan.continuerApres && this.parametres().cleEnregistree
          ? (q, ecran, etapesFaites) => this.demanderSuite(q, ecran, etapesFaites)
          : undefined,
    });
  }

  private async demanderSuite(
    question: string,
    ecran: EtatEcran,
    etapesFaites: string[],
  ): Promise<ReponseClippy> {
    const requete: RequeteClippy = {
      historique: [],
      question,
      activite: this.parametresApp.activite(),
      ecran,
      modeSuite: true,
      etapesFaites,
      carte: lignesCarte(),
    };
    const rep = await appeler<ReponseClippy>("clippy_discuter", { requete });
    rep.plan = avecCibles(rep.plan, ecran);
    if (rep.reponse) {
      this.ajouter({ role: "model", texte: rep.reponse, plan: rep.plan, questionOrigine: question });
    }
    return rep;
  }

  private ajouter(msg: Omit<MessageClippy, "id">): void {
    this.compteur += 1;
    const suivant = { ...msg, id: `m-${this.compteur}` };
    this.messages.update((liste) => {
      const maj = [...liste, suivant].slice(-MAX_MESSAGES_SESSION);
      this.sauvegarderSession(maj);
      return maj;
    });
  }

  private chargerSession(): MessageClippy[] {
    if (typeof sessionStorage === "undefined") return [MESSAGE_BIENVENUE];
    try {
      const brut = sessionStorage.getItem(CLE_SESSION);
      if (!brut) return [MESSAGE_BIENVENUE];
      const parsed = JSON.parse(brut) as MessageClippy[];
      if (Array.isArray(parsed) && parsed.length > 0) {
        // Le message d'accueil suit la langue de l'interface, même si elle a changé depuis.
        return parsed.slice(-MAX_MESSAGES_SESSION).map((m) => (m.id === MESSAGE_BIENVENUE.id ? MESSAGE_BIENVENUE : m));
      }
    } catch {
      // ignore storage corruption
    }
    return [MESSAGE_BIENVENUE];
  }

  private sauvegarderSession(liste: MessageClippy[]): void {
    if (typeof sessionStorage === "undefined") return;
    try {
      const aGarder = liste.filter((m) => !m.erreur).slice(-MAX_MESSAGES_SESSION);
      sessionStorage.setItem(CLE_SESSION, JSON.stringify(aGarder));
    } catch {
      // ignore quota errors
    }
  }
}
