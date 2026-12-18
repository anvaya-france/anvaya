import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { Router, RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { correspond } from "../../core/utils";
import { DocumentResume, NatureAvoir, libelleNature } from "../../core/ventes/ventes.model";
import { VentesService } from "../../core/ventes/ventes.service";
import { IconComponent } from "../../shared/icon.component";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { NotificationService } from "../../shared/ui/notifications";
import { DateAppPipe } from "../../core/i18n/dates";

/** « + Nouveau › Avoir » : choisir la facture émise à annuler ou à créditer en partie. */
@Component({
  selector: "app-nouvel-avoir",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, CurrencyPipe, RouterLink, IconComponent, PageHeaderComponent],
  template: `
    <a routerLink="/avoirs" class="mb-3 inline-flex items-center gap-1.5 text-sm font-medium text-zinc-500 hover:text-zinc-800">
      <app-icon name="arrow-left" class="size-4" />
      <ng-container i18n="avoir (document)|Lien de retour vers la liste des avoirs">Avoirs</ng-container>
    </a>
    <app-page-header
      title="Nouvel avoir"
      i18n-title
      subtitle="Un avoir se crée depuis une facture émise : annulation complète, ou avoir partiel (quantités, prix)."
      i18n-subtitle
    />
    <div class="mb-4 max-w-md">
      <input class="input" type="search" placeholder="Numéro, client…" i18n-placeholder aria-label="Rechercher une facture" i18n-aria-label [value]="recherche()" (input)="recherche.set($any($event.target).value)" />
    </div>
    <ul class="space-y-3" data-avoir="factures">
      @for (f of filtrees(); track f.id) {
        <li class="card flex flex-wrap items-center justify-between gap-3 p-4" [attr.data-facture]="f.numero">
          <div>
            <p class="font-medium text-zinc-900">
              <a [routerLink]="['/factures', f.id]" class="font-mono hover:underline">{{ f.numero }}</a>
              <span class="ml-2">{{ f.clientNom }}</span>
              @if (nature(f); as n) {
                <span class="ml-2 rounded-full bg-brand-50 px-2 py-0.5 text-xs font-medium text-brand-800">{{ n }}</span>
              }
            </p>
            <p class="text-xs text-zinc-500" i18n="Date et montant toutes taxes comprises d'une facture">{{ f.date | dateApp: "moyenne" // i18n(ph="date") }} · {{ euros(f.totalTtc) | currency // i18n(ph="montant") }} TTC</p>
          </div>
          <div class="flex gap-2">
            <button type="button" class="btn btn-secondary" data-action="annulation" [disabled]="envoi()" (click)="crediter(f, 'annulation')" i18n="annuler un document|">Annuler la facture</button>
            @if (f.nature !== "acompte") {
              <button type="button" class="btn btn-secondary" data-action="partiel" [disabled]="envoi()" (click)="crediter(f, 'partiel')" i18n="avoir (document)|Bouton qui crée un avoir partiel">Avoir partiel</button>
            }
          </div>
        </li>
      } @empty {
        <li class="card px-4 py-6 text-center text-sm text-zinc-500" i18n>Aucune facture émise à créditer.</li>
      }
    </ul>
  `,
})
export class NouvelAvoirComponent {
  private readonly service = inject(VentesService);
  private readonly router = inject(Router);
  private readonly notifications = inject(NotificationService);

  protected readonly factures = signal<DocumentResume[]>([]);
  protected readonly recherche = signal("");
  protected readonly envoi = signal(false);
  protected readonly euros = euros;
  protected readonly nature = (f: DocumentResume) => libelleNature(f.nature, f.situationNumero);
  protected readonly filtrees = computed(() =>
    this.factures().filter((f) => f.etat === "emis" && !f.annulee && correspond(this.recherche(), f.numero, f.clientNom)),
  );

  constructor() {
    void this.service
      .lister("facture")
      .then((l) => this.factures.set(l))
      .catch((e) => this.notifications.erreur(versErreurApp(e).message));
  }

  protected async crediter(f: DocumentResume, nature: NatureAvoir): Promise<void> {
    this.envoi.set(true);
    try {
      const avoir = await this.service.crediter(f.id, nature);
      this.notifications.succes($localize`:avoir (document)|Avoir créé sur une facture:Avoir en brouillon créé sur ${f.numero}:numero:.`);
      await this.router.navigate(nature === "partiel" ? ["/avoirs", avoir.id, "modifier"] : ["/avoirs", avoir.id]);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }
}
