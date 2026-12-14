import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { Router, RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { Anomalie, EcritureResume, LIBELLES_ORIGINE, etatEcriture, messageActualisation } from "../../core/compta/compta.model";
import { ComptaService } from "../../core/compta/compta.service";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe, FiltreRapide } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { NotificationService } from "../../shared/ui/notifications";

/**
 * Comptabilité › États › « Écritures » (étape 10A, docs/comptabilite.md) : les écritures,
 * automatiques (tenues à jour d'après les factures, avoirs, règlements et remises tant qu'elles
 * ne sont pas validées) et bientôt manuelles ; ce qui empêche une écriture d'être faite.
 */
@Component({
  selector: "app-ecritures",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, IconComponent, PageHeaderComponent, ListeComponent, CelluleDirective, ListeVideDirective],
  template: `
    <app-page-header title="Écritures comptables" subtitle="Automatiques (tenues à jour d'après vos factures, règlements, achats et paiements tant qu'elles ne sont pas validées) et saisies.">
      <button type="button" class="btn btn-secondary" data-action="recalculer-compta" [disabled]="envoi()" (click)="recalculer()">
        <app-icon name="rotate-ccw" class="size-4" />
        Tout recalculer
      </button>
      <a routerLink="/ecritures/saisie" class="btn btn-secondary" data-action="saisie-kilometre">
        <app-icon name="columns" class="size-4" />
        Saisie au kilomètre
      </a>
      <a routerLink="/ecritures/nouvelle" class="btn btn-primary" data-action="nouvelle-ecriture">
        <app-icon name="plus" class="size-4" />
        Nouvelle écriture
      </a>
    </app-page-header>
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    @if (anomalies().length) {
      <section class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm" data-ecritures="anomalies">
        <p class="font-medium text-amber-900">À vérifier ({{ anomalies().length }})</p>
        <ul class="mt-2 space-y-1">
          @for (a of anomalies(); track $index) {
            <li [class]="a.gravite === 'erreur' ? 'text-rose-800' : 'text-amber-900'" [attr.data-anomalie]="a.gravite">
              @if (a.gravite === "erreur") {
                <span class="font-medium">Écriture non faite : </span>
              }
              {{ a.message }}
              @if (a.lien; as l) {
                <a [routerLink]="l.route" class="ml-1 font-medium text-brand-700 hover:underline">{{ l.libelle }}</a>
              }
            </li>
          }
        </ul>
      </section>
    }
    <app-liste
      cle="ecritures"
      titreExport="Écritures comptables"
      colonneDate="date"
      placeholderRecherche="Pièce, libellé, journal…"
      [colonnes]="colonnes"
      [lignes]="ecritures()"
      [cleLigne]="cle"
      [filtresRapides]="filtres()"
      [chargement]="chargement()"
      [ouvrable]="true"
      (ouvrir)="ouvrir($event)"
    >
      <ng-template appCellule="libelle" let-e>
        <p class="text-sm text-zinc-900">{{ e.libelle }}</p>
        @if (e.lien) {
          <a [routerLink]="e.lien.route" class="text-xs text-brand-700 hover:underline" (click)="$event.stopPropagation()">{{ e.lien.libelle }}</a>
        }
      </ng-template>
      <ng-template appCellule="etat" let-e>
        <span class="inline-flex rounded-full px-2 py-0.5 text-xs font-medium whitespace-nowrap ring-1 ring-inset" [class]="etat(e).badge" [attr.data-etat-ecriture]="e.validee ? 'validee' : 'provisoire'">
          {{ etat(e).libelle }}
        </span>
      </ng-template>
      <ng-template appListeVide>
        <div class="flex flex-col items-center px-6 py-16 text-center">
          <span class="flex size-12 items-center justify-center rounded-full bg-brand-50 text-brand-600">
            <app-icon name="book-open" class="size-6" />
          </span>
          <p class="mt-4 font-medium text-zinc-900">Aucune écriture</p>
          <p class="mt-1 max-w-sm text-sm text-zinc-500">Émettez une facture, enregistrez un règlement ou une facture fournisseur : son écriture apparaît ici.</p>
        </div>
      </ng-template>
    </app-liste>
  `,
})
export class EcrituresComponent {
  private readonly service = inject(ComptaService);
  private readonly router = inject(Router);
  private readonly notifications = inject(NotificationService);

  protected readonly ecritures = signal<EcritureResume[]>([]);
  protected readonly anomalies = signal<Anomalie[]>([]);
  protected readonly chargement = signal(true);
  protected readonly envoi = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly cle = (e: EcritureResume) => e.id;
  protected readonly etat = etatEcriture;

  protected readonly colonnes: ColonneListe<EcritureResume>[] = [
    { id: "date", libelle: "Date", type: "date", valeur: (e) => e.date, largeur: "w-28" },
    { id: "journal", libelle: "Journal", valeur: (e) => e.journal, largeur: "w-20" },
    { id: "piece", libelle: "Pièce", valeur: (e) => e.pieceRef, largeur: "w-40" },
    { id: "libelle", libelle: "Libellé", valeur: (e) => e.libelle, masquable: false },
    { id: "total", libelle: "Montant", type: "montant", valeur: (e) => euros(e.total), largeur: "w-32" },
    { id: "etat", libelle: "État", valeur: (e) => etatEcriture(e).libelle, largeur: "w-36" },
    { id: "origine", libelle: "Origine", valeur: (e) => LIBELLES_ORIGINE[e.origine], largeur: "w-32", visible: false },
    { id: "numero", libelle: "Numéro", valeur: (e) => e.numero, largeur: "w-28", visible: false },
  ];

  /** Toutes, par journal présent, provisoires, validées. */
  protected readonly filtres = computed<FiltreRapide<EcritureResume>[]>(() => {
    const journaux = [...new Set(this.ecritures().map((e) => e.journal))].sort();
    return [
      { id: "toutes", libelle: "Toutes", filtre: () => true },
      ...journaux.map((j) => ({ id: `journal-${j}`, libelle: j, filtre: (e: EcritureResume) => e.journal === j })),
      { id: "provisoires", libelle: "Provisoires", filtre: (e: EcritureResume) => !e.validee },
      { id: "validees", libelle: "Validées", filtre: (e: EcritureResume) => e.validee },
    ];
  });

  constructor() {
    void this.charger();
  }

  private async charger(): Promise<void> {
    if (!this.service.disponible) {
      this.erreur.set(versErreurApp(null).message);
      this.chargement.set(false);
      return;
    }
    try {
      const t = await this.service.tableau();
      this.ecritures.set(t.ecritures);
      this.anomalies.set(t.anomalies);
      const message = messageActualisation(t.actualisation);
      if (message) this.notifications.info(message);
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  protected async recalculer(): Promise<void> {
    this.envoi.set(true);
    try {
      const a = await this.service.recalculer();
      const changes = a.creees + a.modifiees + a.supprimees;
      this.notifications.info(changes ? `${changes} écriture(s) refaite(s) ; les écritures validées n'ont pas changé.` : "Tout était à jour.");
      await this.charger();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  protected ouvrir(e: EcritureResume): void {
    void this.router.navigate(["/ecritures", e.id]);
  }
}
