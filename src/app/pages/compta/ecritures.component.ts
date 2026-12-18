import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { Router, RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { Anomalie, EcritureResume, LIBELLES_ORIGINE, etatEcriture, messageActualisation } from "../../core/compta/compta.model";
import { ComptaService } from "../../core/compta/compta.service";
import { selonNombre } from "../../core/i18n/pluriel";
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
    <app-page-header
      title="Écritures comptables"
      i18n-title="écriture comptable|Titre de la page"
      subtitle="Automatiques (tenues à jour d'après vos factures, règlements, achats et paiements tant qu'elles ne sont pas validées) et saisies."
      i18n-subtitle="écriture comptable|Sous-titre de la liste des écritures"
    >
      <button type="button" class="btn btn-secondary" data-action="recalculer-compta" [disabled]="envoi()" (click)="recalculer()">
        <app-icon name="rotate-ccw" class="size-4" />
        <ng-container i18n="Bouton qui refait les écritures automatiques">Tout recalculer</ng-container>
      </button>
      <a routerLink="/ecritures/saisie" class="btn btn-secondary" data-action="saisie-kilometre">
        <app-icon name="columns" class="size-4" />
        <ng-container i18n="Saisie rapide d'écritures, ligne après ligne">Saisie au kilomètre</ng-container>
      </a>
      <a routerLink="/ecritures/nouvelle" class="btn btn-primary" data-action="nouvelle-ecriture">
        <app-icon name="plus" class="size-4" />
        <ng-container i18n="écriture comptable|Bouton">Nouvelle écriture</ng-container>
      </a>
    </app-page-header>
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    @if (anomalies().length) {
      <section class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm" data-ecritures="anomalies">
        <p class="font-medium text-amber-900" i18n="Titre de la liste des anomalies, avec leur nombre">À vérifier ({{ anomalies().length // i18n(ph="nombre") }})</p>
        <ul class="mt-2 space-y-1">
          @for (a of anomalies(); track $index) {
            <li [class]="a.gravite === 'erreur' ? 'text-rose-800' : 'text-amber-900'" [attr.data-anomalie]="a.gravite">
              @if (a.gravite === "erreur") {
                <span class="font-medium" i18n="écriture comptable|Devant le message d'une anomalie bloquante">Écriture non faite : </span>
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
      i18n-titreExport="écriture comptable|Titre de la page"
      colonneDate="date"
      placeholderRecherche="Pièce, libellé, journal…"
      i18n-placeholderRecherche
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
          <p class="mt-4 font-medium text-zinc-900" i18n="écriture comptable|Liste vide">Aucune écriture</p>
          <p class="mt-1 max-w-sm text-sm text-zinc-500" i18n="règlement client|Liste des écritures vide">Émettez une facture, enregistrez un règlement ou une facture fournisseur : son écriture apparaît ici.</p>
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
    { id: "date", libelle: $localize`:Colonne:Date`, type: "date", valeur: (e) => e.date, largeur: "w-28" },
    { id: "journal", libelle: $localize`:journal comptable|Colonne:Journal`, valeur: (e) => e.journal, largeur: "w-20" },
    { id: "piece", libelle: $localize`:Colonne, pièce comptable:Pièce`, valeur: (e) => e.pieceRef, largeur: "w-40" },
    { id: "libelle", libelle: $localize`:Colonne:Libellé`, valeur: (e) => e.libelle, masquable: false },
    { id: "total", libelle: $localize`:Colonne:Montant`, type: "montant", valeur: (e) => euros(e.total), largeur: "w-32" },
    { id: "etat", libelle: $localize`:Colonne:État`, valeur: (e) => etatEcriture(e).libelle, largeur: "w-36" },
    { id: "origine", libelle: $localize`:Colonne, origine d'une écriture:Origine`, valeur: (e) => LIBELLES_ORIGINE[e.origine], largeur: "w-32", visible: false },
    { id: "numero", libelle: $localize`:Colonne:Numéro`, valeur: (e) => e.numero, largeur: "w-28", visible: false },
  ];

  /** Toutes, par journal présent, provisoires, validées. */
  protected readonly filtres = computed<FiltreRapide<EcritureResume>[]>(() => {
    const journaux = [...new Set(this.ecritures().map((e) => e.journal))].sort();
    return [
      { id: "toutes", libelle: $localize`:accord avec « écriture »|Filtre qui montre toutes les écritures:Toutes`, filtre: () => true },
      ...journaux.map((j) => ({ id: `journal-${j}`, libelle: j, filtre: (e: EcritureResume) => e.journal === j })),
      { id: "provisoires", libelle: $localize`:Filtre des écritures non validées:Provisoires`, filtre: (e: EcritureResume) => !e.validee },
      { id: "validees", libelle: $localize`:validation des écritures|Filtre des écritures validées:Validées`, filtre: (e: EcritureResume) => e.validee },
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
      this.notifications.info(
        changes
          ? selonNombre(changes, {
              one: $localize`:validation des écritures|Après Tout recalculer:${changes}:nombre: écriture refaite ; les écritures validées n'ont pas changé.`,
              other: $localize`:validation des écritures|Après Tout recalculer:${changes}:nombre: écritures refaites ; les écritures validées n'ont pas changé.`,
            })
          : $localize`:Après Tout recalculer, rien n'a changé:Tout était à jour.`,
      );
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
