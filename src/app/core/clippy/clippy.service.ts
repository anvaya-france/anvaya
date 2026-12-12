import { Injectable, inject, signal } from "@angular/core";
import { Router } from "@angular/router";

import { appeler, baseDisponible, versErreurApp } from "../commande";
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
import { detecterErreursVisibles, observerEcran } from "./observateur";
import { ClippySimulationService } from "./simulation.service";

const MESSAGE_BIENVENUE: MessageClippy = {
  id: "bienvenue",
  role: "model",
  texte:
    "Bonjour, je suis Clippy ! Je vois l'écran affiché devant vous et je peux vous guider en direct sur n'importe quelle action d'anvaya : facture d'acompte, création d'article, devis, import FAB-DIS, configurateur…",
};

@Injectable({ providedIn: "root" })
export class ClippyService {
  private readonly router = inject(Router);
  private readonly parametresApp = inject(ParametresService);
  private readonly simulation = inject(ClippySimulationService);

  readonly ouvert = signal(false);
  readonly chargement = signal(false);
  readonly erreursEcran = signal<string[]>([]);
  readonly parametres = signal<ParametresClippy>({
    modele: "gemini-2.5-flash",
    cleEnregistree: false,
    vitesse: "normale",
  });
  readonly messages = signal<MessageClippy[]>([MESSAGE_BIENVENUE]);

  private compteur = 1;

  basculer(): void {
    const prochain = !this.ouvert();
    this.ouvert.set(prochain);
    if (prochain) {
      this.erreursEcran.set(detecterErreursVisibles());
      void this.chargerParametres();
    }
  }

  async diagnostiquerErreurs(): Promise<void> {
    await this.envoyer(
      "Explique-moi pourquoi cet écran bloque ou affiche une alerte, et surligne exactement les champs à corriger.",
    );
  }

  fermer(): void {
    this.ouvert.set(false);
  }

  reinitialiserConversation(): void {
    this.messages.set([MESSAGE_BIENVENUE]);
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

  async envoyer(question: string): Promise<void> {
    const propre = question.trim();
    if (!propre || this.chargement()) return;

    const historique = this.messages()
      .filter((m) => m.id !== "bienvenue" && !m.erreur)
      .slice(-8)
      .map((m) => ({ role: m.role, texte: m.texte }));

    this.ajouter({ role: "user", texte: propre });
    this.chargement.set(true);

    try {
      const reg = await this.chargerParametres();
      const ecran = observerEcran(this.router.url || "/tableau");
      const requete: RequeteClippy = {
        historique,
        question: propre,
        activite: this.parametresApp.activite(),
        ecran,
        modeSuite: false,
        etapesFaites: [],
      };
      const rep = await appeler<ReponseClippy>("clippy_discuter", { requete });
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
      const err = versErreurApp(e);
      this.ajouter({
        role: "model",
        texte: err.message,
        erreur: true,
      });
    } finally {
      this.chargement.set(false);
    }
  }

  async lancerPlan(plan: PlanAgent, question: string): Promise<void> {
    this.ouvert.set(false);
    await this.simulation.demarrer(plan, {
      vitesse: this.parametres().vitesse,
      question,
      fournisseurSuite: (q, ecran, etapesFaites) => this.demanderSuite(q, ecran, etapesFaites),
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
    };
    const rep = await appeler<ReponseClippy>("clippy_discuter", { requete });
    if (rep.reponse) {
      this.ajouter({ role: "model", texte: rep.reponse, plan: rep.plan, questionOrigine: question });
    }
    return rep;
  }

  private ajouter(msg: Omit<MessageClippy, "id">): void {
    this.compteur += 1;
    this.messages.update((liste) => [...liste, { ...msg, id: `m-${this.compteur}` }]);
  }
}
