import {
  ChangeDetectionStrategy,
  Component,
  ElementRef,
  afterNextRender,
  computed,
  effect,
  inject,
  input,
  output,
  signal,
  viewChild,
} from "@angular/core";
import { DomSanitizer, SafeResourceUrl } from "@angular/platform-browser";

import { versErreurApp } from "../../core/commande";
import { choisirFichierAEnregistrer, nomFichier } from "../../core/dialogues";
import { afficherDansLeDossier } from "../../core/externe";
import { Apercu, ImpressionService, RefPiece } from "../../core/impression/impression.service";
import { IconComponent } from "../icon.component";
import { NotificationService } from "../ui/notifications";

/**
 * Aperçu du PDF d'un document de vente (`documentId`) ou d'une pièce (`piece` : bordereau de
 * remise, reçu de paiement) dans la visionneuse PDF intégrée (WebView2), qui sait aussi
 * imprimer. Enregistrer le PDF, l'ouvrir dans le lecteur PDF de Windows.
 */
@Component({
  selector: "app-apercu-pdf",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [IconComponent],
  template: `
    <dialog
      #dialogue
      class="m-auto h-[92vh] w-[min(1100px,95vw)] max-w-none overflow-hidden rounded-xl border border-zinc-200 p-0 shadow-2xl outline-none backdrop:bg-zinc-950/50"
      aria-labelledby="apercu-titre"
      data-apercu
      (cancel)="$event.preventDefault(); fermer.emit()"
    >
      <div class="flex h-full flex-col">
        <header class="flex flex-wrap items-center gap-3 border-b border-zinc-200 px-4 py-3">
          <app-icon name="file-text" class="size-5 text-zinc-500" />
          <h2 id="apercu-titre" class="min-w-0 truncate font-medium text-zinc-900" data-apercu="nom">
            @if (apercu(); as a) {
              {{ a.nom }}
            } @else {
              <ng-container i18n>Préparation du PDF…</ng-container>
            }
          </h2>
          @if (apercu()?.fige) {
            <span class="rounded-full bg-emerald-50 px-2 py-0.5 text-xs font-medium text-emerald-800" data-apercu="fige" i18n="PDF d'une facture ou d'un avoir émis">Original figé</span>
          }
          <div class="ml-auto flex flex-wrap gap-2">
            @if (!chargeur() || enregistrable()) {
            <button type="button" class="btn btn-secondary" data-apercu="enregistrer" [disabled]="!apercu() || envoi()" (click)="enregistrer()">
              <app-icon name="download" class="size-4" />
              <ng-container i18n>Enregistrer le PDF…</ng-container>
            </button>
            }
            @if (!chargeur()) {
            <button type="button" class="btn btn-secondary" data-apercu="ouvrir" [disabled]="!apercu() || envoi()" (click)="ouvrir()">
              <app-icon name="external-link" class="size-4" />
              <ng-container i18n>Ouvrir dans le lecteur PDF</ng-container>
            </button>
            }
            <button type="button" class="btn-icon p-2" aria-label="Fermer l'aperçu" i18n-aria-label data-apercu="fermer" (click)="fermer.emit()">
              <app-icon name="x" class="size-5" />
            </button>
          </div>
        </header>
        @if (apercu()?.avertissements?.length) {
          <div class="border-b border-amber-200 bg-amber-50 px-4 py-2 text-sm text-amber-900" role="note">
            @for (a of apercu()!.avertissements; track a) {
              <p>{{ a }}</p>
            }
          </div>
        }
        <div class="min-h-0 flex-1 bg-zinc-100">
          @if (url(); as u) {
            <iframe [src]="u" class="block h-full w-full border-0" title="Aperçu du PDF" i18n-title data-apercu="cadre"></iframe>
          } @else if (erreur(); as e) {
            <p class="p-8 text-center text-sm text-rose-700" role="alert">{{ e }}</p>
          } @else {
            <p class="p-8 text-center text-sm text-zinc-500" i18n>Préparation du PDF…</p>
          }
        </div>
        <p class="border-t border-zinc-200 px-4 py-2 text-xs text-zinc-500" i18n>
          Pour imprimer, utilisez le bouton d'impression de la visionneuse (en haut à droite de l'aperçu).
        </p>
      </div>
    </dialog>
  `,
})
export class ApercuPdfComponent {
  private readonly service = inject(ImpressionService);
  private readonly notifications = inject(NotificationService);
  private readonly sanitizer = inject(DomSanitizer);
  private readonly dialogue = viewChild.required<ElementRef<HTMLDialogElement>>("dialogue");

  readonly documentId = input<number | null>(null);
  readonly piece = input<RefPiece | null>(null);
  /** PDF préparé par l'appelant (aperçu d'une relance proposée, lettres à imprimer) : à imprimer seulement. */
  readonly chargeur = input<(() => Promise<Apercu>) | null>(null);
  /** PDF préparé par l'appelant qu'on peut aussi enregistrer (relevé, balance âgée, débiteurs). */
  readonly enregistrable = input(false);
  readonly fermer = output<void>();
  /** Une version du PDF vient d'être archivée (enregistrement) : l'historique change. */
  readonly enregistre = output<void>();

  protected readonly apercu = signal<Apercu | null>(null);
  protected readonly erreur = signal<string | null>(null);
  protected readonly envoi = signal(false);
  protected readonly url = computed<SafeResourceUrl | null>(() => {
    const a = this.apercu();
    return a ? this.sanitizer.bypassSecurityTrustResourceUrl(this.service.urlApercu(a.jeton)) : null;
  });

  constructor() {
    afterNextRender(() => this.dialogue().nativeElement.showModal());
    effect(() => void this.charger(this.documentId(), this.piece(), this.chargeur()));
  }

  private async charger(id: number | null, piece: RefPiece | null, chargeur: (() => Promise<Apercu>) | null): Promise<void> {
    this.apercu.set(null);
    this.erreur.set(null);
    try {
      this.apercu.set(chargeur ? await chargeur() : piece ? await this.service.apercuPiece(piece) : await this.service.apercu(id!));
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected async enregistrer(): Promise<void> {
    const a = this.apercu();
    if (!a) return;
    const chemin = await choisirFichierAEnregistrer({ titre: $localize`Enregistrer le PDF`, nomParDefaut: a.nom, filtres: [{ name: "PDF", extensions: ["pdf"] }] });
    if (!chemin) return;
    this.envoi.set(true);
    try {
      const piece = this.piece();
      await (this.chargeur()
        ? this.service.enregistrerApercu(a.jeton, chemin)
        : piece
          ? this.service.enregistrerPiece(piece, chemin)
          : this.service.enregistrer(this.documentId()!, chemin));
      this.notifications.succes($localize`PDF enregistré : ${nomFichier(chemin)}:fichier:`, { libelle: $localize`:Bouton qui montre le fichier dans son dossier:Afficher`, executer: () => void afficherDansLeDossier(chemin) });
      this.enregistre.emit();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  protected async ouvrir(): Promise<void> {
    this.envoi.set(true);
    try {
      const piece = this.piece();
      const chemin = await (piece ? this.service.ouvrirPiece(piece) : this.service.ouvrir(this.documentId()!));
      this.notifications.succes($localize`PDF ouvert : ${nomFichier(chemin)}:fichier:`, { libelle: $localize`:Bouton qui montre le fichier dans son dossier:Afficher`, executer: () => void afficherDansLeDossier(chemin) });
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }
}
