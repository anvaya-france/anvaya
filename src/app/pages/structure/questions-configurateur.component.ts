import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from "@angular/cdk/menu";
import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { Router, RouterLink } from "@angular/router";

import { LIBELLES_TYPE_QUESTION, QuestionResume } from "../../core/configurateur/admin.model";
import { ConfigurateurAdminService } from "../../core/configurateur/admin.service";
import { versErreurApp } from "../../core/commande";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { ActionsLigneDirective, CelluleDirective } from "../../shared/liste/liste.directives";
import { ColonneListe } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { NotificationService } from "../../shared/ui/notifications";

/** Bibliothèque › Configurateur › Questions (étape C6b) : le dictionnaire partagé entre modèles. */
@Component({
  selector: "app-questions-configurateur",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, CdkMenu, CdkMenuItem, CdkMenuTrigger, IconComponent, ListeComponent, ActionsLigneDirective, CelluleDirective, PageHeaderComponent],
  template: `
    <app-page-header
      title="Questions du configurateur"
      i18n-title="Titre de la page"
      subtitle="Les questions posées dans les modèles (largeur, essence, vitrage…) avec leurs réponses : prix, image, dessin. Une question sert à plusieurs modèles."
      i18n-subtitle="Sous-titre de la page"
    >
      <a routerLink="/structure/questions/nouvelle" class="btn btn-primary" data-question="nouvelle">
        <app-icon name="plus" class="size-4" />
        <ng-container i18n>Nouvelle question</ng-container>
      </a>
    </app-page-header>
    @if (erreur(); as m) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ m }}</div>
    }
    <app-liste cle="questions-configurateur" titreExport="Questions du configurateur"
      i18n-titreExport="Nom du fichier exporté" [colonnes]="colonnes" [lignes]="questions()" [cleLigne]="cle">
      <ng-template appCellule="libelle" let-q>
        <a [routerLink]="['/structure/questions', q.id]" class="font-medium text-zinc-900 hover:text-brand-700 hover:underline" [attr.data-question-lien]="q.code">{{ q.libelle }}</a>
      </ng-template>
      <ng-template appActionsLigne let-q>
        <button type="button" class="btn-icon" [attr.aria-label]="textes.actions(q.libelle)" [cdkMenuTriggerFor]="menu" [cdkMenuTriggerData]="{ $implicit: q }">
          <app-icon name="more-horizontal" class="size-5" />
        </button>
      </ng-template>
    </app-liste>
    <ng-template #menu let-q>
      <div cdkMenu class="menu">
        <button cdkMenuItem class="menu-item" data-action="modifier" (cdkMenuItemTriggered)="router.navigate(['/structure/questions', q.id])">
          <app-icon name="pencil" class="size-4 text-zinc-400" /> <ng-container i18n>Modifier</ng-container>
        </button>
        <button cdkMenuItem class="menu-item" data-action="supprimer" (cdkMenuItemTriggered)="supprimer(q)">
          <app-icon name="trash" class="size-4 text-zinc-400" /> <ng-container i18n>Supprimer</ng-container>
        </button>
      </div>
    </ng-template>
  `,
})
export class QuestionsConfigurateurComponent {
  private readonly service = inject(ConfigurateurAdminService);
  private readonly confirmation = inject(ConfirmationService);
  private readonly notifications = inject(NotificationService);
  protected readonly router = inject(Router);

  protected readonly textes = {
    actions: (libelle: string) => $localize`Actions pour ${libelle}:libelle:`,
  };
  protected readonly questions = signal<QuestionResume[]>([]);
  protected readonly erreur = signal<string | null>(null);
  protected readonly cle = (q: QuestionResume) => q.id;
  protected readonly colonnes: ColonneListe<QuestionResume>[] = [
    { id: "libelle", libelle: $localize`:Colonne:Question`, valeur: (q) => q.libelle, masquable: false },
    { id: "code", libelle: $localize`:Colonne:Code`, valeur: (q) => q.code },
    { id: "type", libelle: $localize`:Colonne:Type`, valeur: (q) => LIBELLES_TYPE_QUESTION[q.type] + (q.unite ? ` (${q.unite})` : "") },
    { id: "reponses", libelle: $localize`:Colonne, nombre de réponses d'une question:Réponses`, type: "nombre", valeur: (q) => q.reponses || null },
    { id: "modeles", libelle: $localize`:modèle de configuration|Colonne, modèles du configurateur:Modèles`, valeur: (q) => q.modeles.join(", ") || null },
    { id: "famille", libelle: $localize`:Colonne:Réponses de la famille`, valeur: (q) => q.famille },
  ];

  constructor() {
    void this.charger();
  }

  private async charger(): Promise<void> {
    if (!this.service.disponible) return;
    try {
      this.questions.set(await this.service.listerQuestions());
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected async supprimer(q: QuestionResume): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`Supprimer la question « ${q.libelle}:libelle: » ?`,
      message: $localize`Ses réponses, leurs prix et leurs images sont supprimés avec elle.`,
      libelleConfirmer: $localize`Supprimer`,
      danger: true,
    });
    if (!ok) return;
    try {
      await this.service.supprimerQuestion(q.id);
      this.notifications.succes($localize`Question « ${q.libelle}:libelle: » supprimée.`);
      await this.charger();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
