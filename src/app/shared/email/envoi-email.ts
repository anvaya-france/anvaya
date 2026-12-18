import { ChangeDetectionStrategy, Component, ElementRef, afterNextRender, computed, effect, inject, input, output, signal, viewChild } from "@angular/core";
import { FormsModule } from "@angular/forms";
import { RouterLink } from "@angular/router";

import { versErreurApp } from "../../core/commande";
import { PreparationEnvoi, SaisieEnvoi } from "../../core/email/email.model";
import { EmailService } from "../../core/email/email.service";
import { CircuitFacture, DocumentDetail, transmissionObligatoire } from "../../core/ventes/ventes.model";
import { IconComponent } from "../icon.component";
import { NotificationService } from "../ui/notifications";

/** Autre chose qu'un document de vente à envoyer (relevé de compte) : l'appelant prépare et envoie. */
export interface SourceEnvoi {
  preparer: () => Promise<PreparationEnvoi>;
  envoyer: (saisie: SaisieEnvoi) => Promise<unknown>;
}

/**
 * Envoi d'un document par email : destinataire proposé (contact du document, contact principal
 * ou email du client), modèle rempli, PDF joint (l'original figé d'une facture ou d'un avoir émis).
 * Avec `source` : un autre PDF (relevé de compte), préparé et envoyé par l'appelant.
 */
@Component({
  selector: "app-envoi-email",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [FormsModule, RouterLink, IconComponent],
  template: `
    <dialog
      #dialogue
      class="m-auto w-[min(760px,95vw)] max-w-none rounded-xl border border-zinc-200 p-0 shadow-2xl outline-none backdrop:bg-zinc-950/50"
      aria-labelledby="envoi-titre"
      data-envoi
      (cancel)="$event.preventDefault(); fermer.emit()"
    >
      <form class="flex max-h-[90vh] flex-col" (ngSubmit)="envoyer()">
        <header class="flex items-center gap-3 border-b border-zinc-200 px-5 py-4">
          <app-icon name="mail" class="size-5 text-zinc-500" />
          <h2 id="envoi-titre" class="font-medium text-zinc-900" i18n>Envoyer par email</h2>
          <button type="button" class="btn-icon ml-auto p-2" aria-label="Fermer" i18n-aria-label data-envoi="fermer" (click)="fermer.emit()">
            <app-icon name="x" class="size-5" />
          </button>
        </header>

        @if (preparation(); as p) {
          @if (!p.configure) {
            <div class="space-y-3 p-5 text-sm text-zinc-700" data-envoi="non-configure">
              <p i18n>L'envoi d'emails n'est pas encore réglé : indiquez le serveur d'envoi de votre messagerie.</p>
              <a routerLink="/parametres/email" class="btn btn-primary inline-flex" (click)="fermer.emit()" i18n>Régler l'envoi (Préférences › Email)</a>
            </div>
          } @else {
            <div class="min-h-0 flex-1 space-y-4 overflow-y-auto p-5">
              @if (avisPlateforme(); as avis) {
                <p
                  class="flex gap-2 rounded-lg border p-3 text-sm"
                  [class]="avis.obligatoire ? 'border-amber-200 bg-amber-50 text-amber-900' : 'border-sky-200 bg-sky-50 text-sky-900'"
                  data-envoi="plateforme"
                >
                  <app-icon name="cloud-upload" class="size-4 shrink-0" />
                  {{ avis.texte }}
                </p>
              }
              <label class="block">
                <span class="label" i18n="Destinataire d'un e-mail">À</span>
                <input class="input" name="a" [(ngModel)]="a" data-envoi="a" placeholder="adresse@exemple.fr, autre@exemple.fr" i18n-placeholder autocomplete="off" />
              </label>
              @if (p.suggestions.length) {
                <div class="-mt-2 flex flex-wrap gap-1.5" data-envoi="suggestions">
                  @for (s of p.suggestions; track s.email) {
                    <button type="button" class="rounded-full border border-zinc-200 px-2.5 py-0.5 text-xs text-zinc-700 hover:bg-brand-50" (click)="ajouter(s.email)">
                      + {{ s.nom }} &lt;{{ s.email }}&gt;
                    </button>
                  }
                </div>
              }
              <label class="block">
                <span class="label" i18n="Destinataires en copie d'un e-mail">Copie</span>
                <input class="input" name="cc" [(ngModel)]="cc" data-envoi="cc" autocomplete="off" />
              </label>
              @if (p.modeles.length > 1) {
                <label class="block">
                  <span class="label" i18n="Modèle d'e-mail">Modèle</span>
                  <select class="input" name="modele" data-envoi="modele" [ngModel]="p.modeleId" (ngModelChange)="changerModele($event)">
                    @for (m of p.modeles; track m.id) {
                      <option [ngValue]="m.id">{{ m.nom }}</option>
                    }
                  </select>
                </label>
              }
              <label class="block">
                <span class="label" i18n="Objet d'un e-mail">Objet</span>
                <input class="input" name="objet" [(ngModel)]="objet" data-envoi="objet" />
              </label>
              <label class="block">
                <span class="label" i18n="Corps d'un e-mail">Message</span>
                <textarea class="input resize-y" rows="10" name="corps" [(ngModel)]="corps" data-envoi="corps"></textarea>
              </label>
              <p class="flex flex-wrap items-center gap-2 text-sm text-zinc-600" data-envoi="piece-jointe">
                <app-icon name="file-text" class="size-4 text-zinc-400" />
                {{ p.pieceJointe }}
                <span class="rounded-full px-2 py-0.5 text-xs font-medium" [class]="p.fige ? 'bg-emerald-50 text-emerald-800' : 'bg-zinc-100 text-zinc-600'">
                  @if (p.fige) {
                    <ng-container i18n="PDF d'une facture ou d'un avoir émis">Original figé</ng-container>
                  } @else {
                    <ng-container i18n="Pièce jointe d'un e-mail">Version actuelle</ng-container>
                  }
                </span>
                @if (p.copieAMoi && p.expediteur) {
                  <span class="text-xs text-zinc-500" i18n>· copie à {{ p.expediteur // i18n(ph="expediteur") }}</span>
                }
              </p>
            </div>
            <footer class="flex justify-end gap-2 border-t border-zinc-200 px-5 py-4">
              <button type="button" class="btn btn-secondary" (click)="fermer.emit()" i18n="bouton annuler|">Annuler</button>
              <button type="submit" class="btn btn-primary" data-envoi="envoyer" [disabled]="envoi()">
                <app-icon name="send" class="size-4" />
                @if (envoi()) {
                  <ng-container i18n="Envoi d'un e-mail en cours">Envoi…</ng-container>
                } @else {
                  <ng-container i18n="Bouton d'envoi d'un e-mail">Envoyer</ng-container>
                }
              </button>
            </footer>
          }
        } @else {
          <p class="p-8 text-center text-sm text-zinc-500" i18n>Préparation du message…</p>
        }
      </form>
    </dialog>
  `,
})
export class EnvoiEmailComponent {
  private readonly service = inject(EmailService);
  private readonly notifications = inject(NotificationService);
  private readonly dialogue = viewChild.required<ElementRef<HTMLDialogElement>>("dialogue");

  readonly documentId = input<number | null>(null);
  readonly source = input<SourceEnvoi | null>(null);
  /** Facture ou avoir : son circuit et sa date, pour rappeler la plateforme (phase 12). */
  readonly circuit = input<CircuitFacture | null>(null);
  readonly dateDocument = input("");
  readonly fermer = output<void>();
  /** Document de vente envoyé (mis à jour). */
  readonly envoye = output<DocumentDetail>();
  /** Envoi réussi (document ou autre). */
  readonly termine = output<void>();

  protected readonly preparation = signal<PreparationEnvoi | null>(null);
  /** À une entreprise ou à un organisme public, l'email n'est qu'une copie de la facture électronique. */
  protected readonly avisPlateforme = computed(() => {
    const c = this.circuit();
    if (c !== "b2b" && c !== "b2g") return null;
    const obligatoire = transmissionObligatoire(c, this.dateDocument());
    const texte =
      c === "b2g"
        ? $localize`Un document à un organisme public est obligatoirement électronique : cet email n'en est qu'une copie, transmettez-le aussi par la plateforme agréée.`
        : obligatoire
          ? $localize`Une facture à une entreprise française passe par la plateforme agréée : cet email n'en est qu'une copie.`
          : $localize`À partir du 1er septembre 2027, une facture à une entreprise française passera par la plateforme agréée ; l'email n'en sera qu'une copie.`;
    return { obligatoire, texte };
  });
  protected readonly envoi = signal(false);
  protected a = "";
  protected cc = "";
  protected objet = "";
  protected corps = "";

  constructor() {
    afterNextRender(() => this.dialogue().nativeElement.showModal());
    effect(() => {
      this.source();
      void this.charger(this.documentId(), null);
    });
  }

  private async charger(id: number | null, modele: number | null): Promise<void> {
    try {
      const source = this.source();
      const p = source ? await source.preparer() : await this.service.preparer(id!, modele);
      if (modele === null) {
        this.a = p.a;
        this.cc = p.cc;
      }
      this.objet = p.objet;
      this.corps = p.corps;
      this.preparation.set(p);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
      this.fermer.emit();
    }
  }

  protected changerModele(id: number): void {
    void this.charger(this.documentId(), id);
  }

  protected ajouter(email: string): void {
    const actuels = this.a.split(/[,;]/).map((x) => x.trim()).filter(Boolean);
    if (!actuels.includes(email)) this.a = [...actuels, email].join(", ");
  }

  protected async envoyer(): Promise<void> {
    this.envoi.set(true);
    try {
      const saisie = { a: this.a, cc: this.cc, objet: this.objet, corps: this.corps };
      const source = this.source();
      if (source) {
        await source.envoyer(saisie);
      } else {
        this.envoye.emit(await this.service.envoyer(this.documentId()!, saisie));
      }
      this.notifications.succes($localize`Email envoyé à ${this.a}:destinataires:.`);
      this.termine.emit();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }
}
