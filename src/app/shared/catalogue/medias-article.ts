import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from "@angular/cdk/menu";
import { NgTemplateOutlet } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, inject, input, output, signal } from "@angular/core";
import { FormControl, FormGroup, ReactiveFormsModule } from "@angular/forms";

import { LIBELLES_ROLE_MEDIA, MediaArticle, ROLES_IMAGE, RoleMedia } from "../../core/catalogue/catalogue.model";
import { CatalogueService } from "../../core/catalogue/catalogue.service";
import { versErreurApp } from "../../core/commande";
import { choisirFichierAEnregistrer, choisirFichierAOuvrir } from "../../core/dialogues";
import { IconComponent } from "../icon.component";
import { ChampComponent } from "../ui/champ";
import { ConfirmationService } from "../ui/confirmation";
import { NotificationService } from "../ui/notifications";
import { versDecimaleLocale } from "../../core/i18n/nombres";
import { DateAppPipe } from "../../core/i18n/dates";

/** Taille lisible : 12 345 octets → « 12,1 ko ». */
export function tailleLisible(octets: number): string {
  if (octets < 1024) return `${octets} o`;
  const ko = octets / 1024;
  if (ko < 1024) return `${versDecimaleLocale(ko.toFixed(1))} ko`;
  return `${versDecimaleLocale((ko / 1024).toFixed(1))} Mo`;
}

/**
 * Onglet « Médias » d'une fiche article : photos, fiches techniques, notices… copiées dans la
 * base (10 Mo au plus par fichier), ou liens web. La première image devient l'image principale.
 */
@Component({
  selector: "app-medias-article",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, ReactiveFormsModule, NgTemplateOutlet, CdkMenu, CdkMenuItem, CdkMenuTrigger, IconComponent, ChampComponent],
  template: `
    <div class="space-y-6">
      <div class="flex flex-wrap gap-2">
        <button type="button" class="btn btn-secondary" data-medias="fichier" [disabled]="occupe()" (click)="ajouterFichier()">
          <app-icon name="upload" class="size-4" /> Ajouter un fichier…
        </button>
        <button type="button" class="btn btn-secondary" data-medias="lien" (click)="lien.set(!lien())">
          <app-icon name="external-link" class="size-4" /> Ajouter un lien…
        </button>
      </div>

      @if (lien()) {
        <form class="card grid gap-4 p-5 sm:grid-cols-6" [formGroup]="formLien" (ngSubmit)="ajouterLien()" data-medias="formulaire-lien">
          <app-champ class="sm:col-span-3" libelle="Adresse" requis>
            <input id="media-url" class="input" formControlName="url" placeholder="https://…" />
          </app-champ>
          <app-champ class="sm:col-span-2" libelle="Nom">
            <input id="media-nom" class="input" formControlName="nom" placeholder="Fiche du fabricant" />
          </app-champ>
          <app-champ libelle="Rôle">
            <select id="media-role-lien" class="input" formControlName="role">
              @for (r of rolesDocuments; track r[0]) {
                <option [value]="r[0]">{{ r[1] }}</option>
              }
            </select>
          </app-champ>
          <div class="flex gap-2 sm:col-span-6">
            <button type="submit" class="btn btn-primary">Ajouter</button>
            <button type="button" class="btn btn-secondary" (click)="lien.set(false)">Annuler</button>
          </div>
        </form>
      }

      @if (edition(); as m) {
        <form class="card grid gap-4 p-5 sm:grid-cols-6" [formGroup]="formMedia" (ngSubmit)="enregistrerMedia(m)" data-medias="formulaire">
          <p class="text-sm font-medium text-zinc-900 sm:col-span-6">{{ m.nomFichier }}</p>
          <app-champ class="sm:col-span-2" libelle="Rôle">
            <select id="media-role" class="input" formControlName="role">
              @for (r of rolesPour(m); track r[0]) {
                <option [value]="r[0]">{{ r[1] }}</option>
              }
            </select>
          </app-champ>
          <app-champ class="sm:col-span-4" libelle="Texte de remplacement" aide="Décrit l'image pour qui ne la voit pas.">
            <input id="media-alt" class="input" formControlName="texteAlternatif" />
          </app-champ>
          <div class="flex gap-2 sm:col-span-6">
            <button type="submit" class="btn btn-primary">Enregistrer</button>
            <button type="button" class="btn btn-secondary" (click)="edition.set(null)">Annuler</button>
          </div>
        </form>
      }

      @if (images().length) {
        <ul class="grid gap-4 sm:grid-cols-3 xl:grid-cols-4" data-medias="images">
          @for (m of images(); track m.mediaId) {
            <li class="card overflow-hidden" [attr.data-media]="m.nomFichier">
              <div class="relative aspect-[4/3] bg-zinc-100">
                <img class="size-full object-cover" [src]="url(m.mediaId)" [alt]="m.texteAlternatif ?? m.nomFichier" loading="lazy" decoding="async" />
                @if (m.role === "principal") {
                  <span class="absolute top-2 left-2 rounded-full bg-brand-600 px-2 py-0.5 text-xs font-medium text-white" data-media-role="principal">★ Principale</span>
                }
              </div>
              <div class="flex items-center justify-between gap-2 px-3 py-2">
                <div class="min-w-0 text-xs">
                  <p class="truncate font-medium text-zinc-800">{{ m.nomFichier }}</p>
                  <p class="text-zinc-500">{{ libellesRole[m.role] }} · {{ taille(m.taille) }}</p>
                </div>
                <ng-container [ngTemplateOutlet]="actions" [ngTemplateOutletContext]="{ $implicit: m }" />
              </div>
            </li>
          }
        </ul>
      }

      @if (documents().length) {
        <div class="card overflow-x-auto">
          <h2 class="px-5 pt-4 text-sm font-semibold text-zinc-900">Documents et liens</h2>
          <table class="data-table" data-medias="documents">
            <thead>
              <tr>
                <th>Nom</th>
                <th>Rôle</th>
                <th>Type</th>
                <th class="text-right">Taille</th>
                <th>Ajouté le</th>
                <th class="w-0"></th>
              </tr>
            </thead>
            <tbody>
              @for (m of documents(); track m.mediaId) {
                <tr [attr.data-media]="m.nomFichier">
                  <td class="font-medium text-zinc-900">{{ m.nomFichier }}</td>
                  <td>{{ libellesRole[m.role] }}</td>
                  <td class="text-zinc-500">{{ m.url ? "Lien" : m.typeMime }}</td>
                  <td class="text-right tabular-nums">{{ m.url ? "-" : taille(m.taille) }}</td>
                  <td>{{ m.creeLe | dateApp: "moyenne" }}</td>
                  <td><ng-container [ngTemplateOutlet]="actions" [ngTemplateOutletContext]="{ $implicit: m }" /></td>
                </tr>
              }
            </tbody>
          </table>
        </div>
      }

      @if (!medias().length && !lien()) {
        <p class="card p-5 text-sm text-zinc-500">
          Aucun média. Ajoutez des photos (la première devient l'image principale), des fiches techniques ou des notices.
        </p>
      }
    </div>

    <ng-template #actions let-m>
      <button type="button" class="btn-icon" [attr.aria-label]="'Actions pour ' + m.nomFichier" [cdkMenuTriggerFor]="menu" [cdkMenuTriggerData]="{ $implicit: m }">
        <app-icon name="more-horizontal" class="size-5" />
      </button>
    </ng-template>

    <ng-template #menu let-m>
      <div cdkMenu class="menu">
        @if (m.type === "image" && !m.url && m.role !== "principal") {
          <button cdkMenuItem class="menu-item" data-action="principale" (cdkMenuItemTriggered)="principale(m)">
            <app-icon name="check-circle" class="size-4 text-zinc-400" /> Image principale
          </button>
        }
        <button cdkMenuItem class="menu-item" data-action="modifier" (cdkMenuItemTriggered)="modifier(m)">
          <app-icon name="pencil" class="size-4 text-zinc-400" /> Modifier
        </button>
        <button cdkMenuItem class="menu-item" data-action="monter" (cdkMenuItemTriggered)="deplacer(m, -1)">
          <app-icon name="chevron-up" class="size-4 text-zinc-400" /> Monter
        </button>
        <button cdkMenuItem class="menu-item" data-action="descendre" (cdkMenuItemTriggered)="deplacer(m, 1)">
          <app-icon name="chevron-down" class="size-4 text-zinc-400" /> Descendre
        </button>
        <button cdkMenuItem class="menu-item" data-action="ouvrir" (cdkMenuItemTriggered)="ouvrir(m)">
          <app-icon name="external-link" class="size-4 text-zinc-400" /> Ouvrir
        </button>
        @if (!m.url) {
          <button cdkMenuItem class="menu-item" data-action="enregistrer" (cdkMenuItemTriggered)="enregistrerSous(m)">
            <app-icon name="download" class="size-4 text-zinc-400" /> Enregistrer sous…
          </button>
        }
        <button cdkMenuItem class="menu-item" data-action="retirer" (cdkMenuItemTriggered)="retirer(m)">
          <app-icon name="trash" class="size-4 text-zinc-400" /> Retirer
        </button>
      </div>
    </ng-template>
  `,
})
export class MediasArticleComponent {
  private readonly catalogue = inject(CatalogueService);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);

  readonly articleId = input.required<number>();
  readonly medias = input.required<readonly MediaArticle[]>();
  /** Médias après un ajout, une modification ou un retrait. */
  readonly change = output<MediaArticle[]>();

  protected readonly libellesRole = LIBELLES_ROLE_MEDIA;
  protected readonly rolesDocuments = (Object.entries(LIBELLES_ROLE_MEDIA) as [RoleMedia, string][]).filter(([r]) => !ROLES_IMAGE.includes(r));
  protected readonly taille = tailleLisible;
  protected readonly url = (id: number) => this.catalogue.urlMedia(id);
  protected readonly occupe = signal(false);
  protected readonly lien = signal(false);
  protected readonly edition = signal<MediaArticle | null>(null);

  protected readonly images = computed(() => this.medias().filter((m) => m.type === "image" && !m.url));
  protected readonly documents = computed(() => this.medias().filter((m) => m.type !== "image" || m.url));

  protected readonly formLien = new FormGroup({
    url: new FormControl("", { nonNullable: true }),
    nom: new FormControl("", { nonNullable: true }),
    role: new FormControl<RoleMedia>("fiche_technique", { nonNullable: true }),
  });
  protected readonly formMedia = new FormGroup({
    role: new FormControl<RoleMedia>("galerie", { nonNullable: true }),
    texteAlternatif: new FormControl("", { nonNullable: true }),
  });

  protected rolesPour(m: MediaArticle): [RoleMedia, string][] {
    const image = m.type === "image" && !m.url;
    return (Object.entries(LIBELLES_ROLE_MEDIA) as [RoleMedia, string][]).filter(([r]) => image || !ROLES_IMAGE.includes(r));
  }

  private async faire(action: () => Promise<MediaArticle[]>, message?: string): Promise<boolean> {
    this.occupe.set(true);
    try {
      this.change.emit(await action());
      if (message) this.notifications.succes(message);
      return true;
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
      return false;
    } finally {
      this.occupe.set(false);
    }
  }

  protected async ajouterFichier(): Promise<void> {
    const chemin = await choisirFichierAOuvrir({
      titre: "Ajouter un fichier à l'article",
      filtres: [
        { name: "Images et PDF", extensions: ["png", "jpg", "jpeg", "webp", "gif", "pdf"] },
        { name: "Tous les fichiers", extensions: ["*"] },
      ],
    });
    if (chemin) await this.faire(() => this.catalogue.ajouterMedia(this.articleId(), chemin), "Fichier ajouté.");
  }

  protected async ajouterLien(): Promise<void> {
    const v = this.formLien.getRawValue();
    const ok = await this.faire(() => this.catalogue.ajouterLien(this.articleId(), v.url, v.nom.trim() || null, v.role), "Lien ajouté.");
    if (ok) {
      this.lien.set(false);
      this.formLien.reset();
    }
  }

  protected modifier(m: MediaArticle): void {
    this.formMedia.reset({ role: m.role, texteAlternatif: m.texteAlternatif ?? "" });
    this.edition.set(m);
  }

  protected async enregistrerMedia(m: MediaArticle): Promise<void> {
    const v = this.formMedia.getRawValue();
    const ok = await this.faire(() => this.catalogue.modifierMedia(this.articleId(), m.mediaId, v.role, v.texteAlternatif.trim() || null));
    if (ok) this.edition.set(null);
  }

  protected async principale(m: MediaArticle): Promise<void> {
    await this.faire(() => this.catalogue.modifierMedia(this.articleId(), m.mediaId, "principal", m.texteAlternatif), "Image principale changée.");
  }

  protected async deplacer(m: MediaArticle, sens: -1 | 1): Promise<void> {
    const ordre = this.medias().map((x) => x.mediaId);
    const i = ordre.indexOf(m.mediaId);
    const j = i + sens;
    if (j < 0 || j >= ordre.length) return;
    [ordre[i], ordre[j]] = [ordre[j], ordre[i]];
    await this.faire(() => this.catalogue.ordonnerMedias(this.articleId(), ordre));
  }

  protected async ouvrir(m: MediaArticle): Promise<void> {
    try {
      await this.catalogue.ouvrirMedia(m.mediaId);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async enregistrerSous(m: MediaArticle): Promise<void> {
    const extension = m.nomFichier.includes(".") ? m.nomFichier.split(".").pop()! : "*";
    const chemin = await choisirFichierAEnregistrer({ titre: "Enregistrer le fichier", nomParDefaut: m.nomFichier, filtres: [{ name: "Fichier", extensions: [extension] }] });
    if (!chemin) return;
    try {
      await this.catalogue.enregistrerMedia(m.mediaId, chemin);
      this.notifications.succes("Fichier enregistré.");
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async retirer(m: MediaArticle): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: `Retirer « ${m.nomFichier} » ?`,
      message: "Le média ne sera plus attaché à cet article (le fichier est supprimé de la base si plus rien ne l'utilise).",
      libelleConfirmer: "Retirer",
      danger: true,
    });
    if (ok) await this.faire(() => this.catalogue.retirerMedia(this.articleId(), m.mediaId), "Média retiré.");
  }
}
