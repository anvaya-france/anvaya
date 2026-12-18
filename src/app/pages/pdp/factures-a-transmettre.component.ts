import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { Router, RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { FactureATransmettre, SuiviPlateforme } from "../../core/pdp/pdp.model";
import { PdpService } from "../../core/pdp/pdp.service";
import { INFO_ETAT_PLATEFORME, INFO_TYPE_DOCUMENT } from "../../core/ventes/ventes.model";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe, FiltreRapide } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { NotificationService } from "../../shared/ui/notifications";
import { formaterDate } from "../../core/i18n/dates";
import { langueCourante } from "../../core/i18n/langue";
import { selonNombre } from "../../core/i18n/pluriel";

/** Résultat de l'envoi d'un document de la sélection. */
interface ResultatEnvoi {
  documentId: number;
  numero: string;
  ok: boolean;
  message: string;
}

/**
 * Ventes › Suivi › « Factures à transmettre » (étape 12B, docs/facture-electronique.md) : les
 * factures et avoirs émis à une entreprise ou à un organisme public qui ne sont pas encore acceptés
 * par la plateforme. Envoi de la sélection un document après l'autre, actualisation des statuts.
 */
@Component({
  selector: "app-factures-a-transmettre",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, IconComponent, PageHeaderComponent, ListeComponent, CelluleDirective, ListeVideDirective],
  template: `
    <app-page-header
      title="Factures à transmettre"
      i18n-title
      subtitle="Factures et avoirs aux entreprises et aux organismes publics, jusqu'à leur acceptation par la plateforme agréée."
      i18n-subtitle
    >
      <button type="button" class="btn btn-secondary" data-action="actualiser-statuts" [disabled]="actualisation() || envoi()" (click)="actualiser()">
        <app-icon name="rotate-ccw" class="size-4" />
        <ng-container i18n>Actualiser les statuts</ng-container>
      </button>
      @if (envoyables().length) {
        <button type="button" class="btn btn-primary" data-action="transmettre-selection" [disabled]="envoi()" (click)="transmettre()">
          <app-icon name="cloud-upload" class="size-4" />
          <ng-container i18n>Transmettre la sélection ({{ envoyables().length // i18n(ph="nombre") }})</ng-container>
        </button>
      } @else if (selection().length) {
        <p class="text-sm text-zinc-500" i18n>Seuls les documents « À transmettre » s'envoient.</p>
      }
    </app-page-header>

    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    @if (configure() === false) {
      <div class="mb-4 flex flex-wrap items-center gap-3 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="note" data-suivi="non-configure">
        <app-icon name="alert-circle" class="size-5 text-amber-600" />
        <p class="flex-1" i18n>Super PDP n'est pas encore configuré : renseignez votre compte pour transmettre vos factures.</p>
        <a routerLink="/parametres/pdp" class="btn btn-secondary" i18n="Chemin de menu">Préférences › Facture électronique</a>
      </div>
    }
    @if (suivi(); as s) {
      @if (!s.obligatoire) {
        <div class="mb-4 flex gap-3 rounded-lg border border-sky-200 bg-sky-50 p-4 text-sm text-sky-900" role="note" data-suivi="obligation">
          <app-icon name="info" class="size-5 text-sky-600" />
          <p i18n>
            À partir du {{ dateObligation() // i18n(ph="date") }}, les factures aux entreprises françaises se transmettent par la plateforme agréée. D'ici là, c'est possible
            sans être obligatoire, sauf pour les organismes publics.
          </p>
        </div>
      }
    }

    @if (progression(); as p) {
      <div class="card mb-4 p-4" data-suivi="progression" role="status">
        <p class="text-sm text-zinc-700" i18n>Transmission {{ p.fait // i18n(ph="fait") }} / {{ p.total // i18n(ph="total") }}…</p>
        <div class="mt-2 h-2 rounded-full bg-zinc-100">
          <div class="h-2 rounded-full bg-brand-600 transition-all" [style.width.%]="(p.fait / p.total) * 100"></div>
        </div>
      </div>
    }
    @if (resultats().length) {
      <div class="card mb-4 p-4" data-suivi="resultats">
        <div class="flex items-center justify-between">
          <p class="font-medium text-zinc-900" i18n>Résultat de la transmission</p>
          <button type="button" class="btn-icon p-1" aria-label="Fermer le résultat" i18n-aria-label (click)="resultats.set([])">
            <app-icon name="x" class="size-4" />
          </button>
        </div>
        <ul class="mt-2 space-y-1 text-sm">
          @for (r of resultats(); track r.documentId) {
            <li class="flex gap-2" [class]="r.ok ? 'text-emerald-800' : 'text-rose-800'" [attr.data-resultat]="r.ok ? 'ok' : 'echec'">
              <app-icon [name]="r.ok ? 'check-circle' : 'alert-circle'" class="mt-0.5 size-4 shrink-0" />
              <span i18n="Résultat de la transmission d'un document"><span class="font-mono font-medium">{{ r.numero // i18n(ph="numero") }}</span> : {{ r.message // i18n(ph="message") }}</span>
            </li>
          }
        </ul>
      </div>
    }

    <dl class="mb-6 grid gap-4 sm:grid-cols-3" data-suivi="totaux">
      <div class="card p-5">
        <dt class="text-sm text-zinc-500" i18n="Nombre de factures à transmettre">À transmettre</dt>
        <dd class="mt-1 text-xl font-semibold tabular-nums" data-total="a-transmettre">{{ compte("non_transmise") }}</dd>
      </div>
      <div class="card p-5">
        <dt class="text-sm text-zinc-500" i18n="Nombre de factures en cours de transmission">En cours</dt>
        <dd class="mt-1 text-xl font-semibold tabular-nums" data-total="en-cours">{{ compte("en_cours") }}</dd>
      </div>
      <div class="card p-5">
        <dt class="text-sm text-zinc-500" i18n="accord avec « facture »|">Refusées ou rejetées</dt>
        <dd class="mt-1 text-xl font-semibold text-rose-700 tabular-nums" data-total="refus">{{ compte("refusee") + compte("rejetee") }}</dd>
      </div>
    </dl>

    <app-liste
      cle="factures-a-transmettre"
      titreExport="Factures à transmettre"
      i18n-titreExport
      colonneDate="date"
      placeholderRecherche="Numéro, client…"
      i18n-placeholderRecherche
      [colonnes]="colonnes"
      [lignes]="factures()"
      [cleLigne]="cle"
      [filtresRapides]="filtres"
      [chargement]="chargement()"
      [selectionnable]="true"
      [ouvrable]="true"
      (ouvrir)="ouvrir($event)"
      (selectionChange)="selection.set($event)"
    >
      <ng-template appCellule="numero" let-f>
        <a
          [routerLink]="[route(f), f.documentId]"
          class="font-mono text-sm font-medium text-zinc-900 hover:underline"
          data-document-lien
          (click)="$event.stopPropagation()"
          >{{ f.numero }}</a
        >
        @if (f.type === "avoir") {
          <p class="text-xs text-zinc-500" i18n="avoir (document)|">Avoir</p>
        } @else {
          <p class="text-xs text-zinc-500" i18n>Facture</p>
        }
      </ng-template>
      <ng-template appCellule="client" let-f>
        <a [routerLink]="['/clients', f.clientId]" class="font-medium text-zinc-900 hover:underline" (click)="$event.stopPropagation()">{{ f.clientNom }}</a>
        @if (f.circuit === "b2g") {
          <p class="text-xs text-zinc-500" i18n>Organisme public</p>
        } @else {
          <p class="text-xs text-zinc-500" i18n="Type de client">Entreprise</p>
        }
      </ng-template>
      <ng-template appCellule="etat" let-f>
        <span
          class="inline-flex items-center gap-1.5 rounded-full px-2 py-0.5 text-xs font-medium whitespace-nowrap ring-1 ring-inset"
          [class]="etat(f).badge"
          [attr.data-plateforme]="f.etat"
        >
          {{ etat(f).libelle }}
        </span>
        @if (f.etat === "non_transmise" && !f.obligatoire) {
          <p class="mt-0.5 text-xs text-zinc-500" i18n>Pas encore obligatoire</p>
        }
      </ng-template>
      <ng-template appCellule="motif" let-f>
        @if (f.erreur) {
          <p class="max-w-sm text-xs text-rose-800" [title]="f.erreur">{{ f.erreur }}</p>
        } @else if (f.statut) {
          <p class="text-xs text-zinc-500">{{ f.statut }}</p>
        }
      </ng-template>
      <ng-template appListeVide>
        <div class="flex flex-col items-center px-6 py-16 text-center">
          <span class="flex size-12 items-center justify-center rounded-full bg-emerald-50 text-emerald-600">
            <app-icon name="check-circle" class="size-6" />
          </span>
          <p class="mt-4 font-medium text-zinc-900" i18n>Rien à transmettre</p>
          <p class="mt-1 max-w-sm text-sm text-zinc-500" i18n>Les factures et avoirs aux entreprises et aux organismes publics sont tous acceptés par la plateforme.</p>
        </div>
      </ng-template>
    </app-liste>
  `,
})
export class FacturesATransmettreComponent {
  private readonly pdp = inject(PdpService);
  private readonly router = inject(Router);
  private readonly notifications = inject(NotificationService);

  protected readonly suivi = signal<SuiviPlateforme | null>(null);
  protected readonly factures = computed(() => this.suivi()?.factures ?? []);
  protected readonly selection = signal<FactureATransmettre[]>([]);
  /** Seuls les documents jamais transmis s'envoient ; un refus ou un rejet s'annule par un avoir interne. */
  protected readonly envoyables = computed(() => this.selection().filter((f) => f.etat === "non_transmise"));
  protected readonly configure = signal<boolean | null>(null);
  protected readonly chargement = signal(false);
  protected readonly actualisation = signal(false);
  protected readonly envoi = signal(false);
  protected readonly progression = signal<{ fait: number; total: number } | null>(null);
  protected readonly resultats = signal<ResultatEnvoi[]>([]);
  protected readonly erreur = signal<string | null>(null);
  protected readonly etat = (f: FactureATransmettre) => INFO_ETAT_PLATEFORME[f.etat];
  protected readonly cle = (f: FactureATransmettre) => f.documentId;
  protected readonly route = (f: FactureATransmettre) => INFO_TYPE_DOCUMENT[f.type].route;
  protected readonly dateObligation = computed(() => {
    const iso = this.suivi()?.obligation;
    if (!iso) return "";
    const date = formaterDate(iso, "longue");
    // « 1er septembre 2026 » : l'ordinal n'existe qu'en français.
    return langueCourante() === "fr" ? date.replace(/^1 /, "1er ") : date;
  });
  protected readonly compte = (etat: FactureATransmettre["etat"]) => this.factures().filter((f) => f.etat === etat).length;

  protected readonly colonnes: ColonneListe<FactureATransmettre>[] = [
    { id: "numero", libelle: $localize`:Colonne:Numéro`, valeur: (f) => f.numero, masquable: false, largeur: "w-36" },
    { id: "date", libelle: $localize`:Colonne:Date`, type: "date", valeur: (f) => f.date, largeur: "w-28" },
    { id: "client", libelle: $localize`:Colonne:Client`, valeur: (f) => f.clientNom, masquable: false },
    { id: "totalTtc", libelle: $localize`:Colonne:Total TTC`, type: "montant", valeur: (f) => euros(f.totalTtc), total: true, largeur: "w-32" },
    { id: "etat", libelle: $localize`:Colonne, état de la facture électronique:Plateforme`, type: "statut", valeur: (f) => f.etat, texte: (f) => INFO_ETAT_PLATEFORME[f.etat].libelle, largeur: "w-44" },
    { id: "jours", libelle: $localize`:Colonne, nombre de jours depuis la date du document:Depuis (j)`, type: "nombre", valeur: (f) => f.jours, largeur: "w-24" },
    { id: "motif", libelle: $localize`:Colonne:Dernier statut`, valeur: (f) => f.erreur ?? f.statut },
  ];

  protected readonly filtres: FiltreRapide<FactureATransmettre>[] = [
    { id: "tous", libelle: $localize`:accord avec « facture »|Filtre de liste:Toutes`, filtre: () => true },
    { id: "non_transmises", libelle: $localize`:État d'une facture électronique:À transmettre`, filtre: (f) => f.etat === "non_transmise" },
    { id: "en_cours", libelle: $localize`:État d'un document:En cours`, filtre: (f) => f.etat === "en_cours" },
    { id: "rejetees", libelle: $localize`:accord avec « facture »|Filtre de liste:Rejetées`, filtre: (f) => f.etat === "rejetee" },
    { id: "refusees", libelle: $localize`:accord avec « facture »|Filtre de liste:Refusées par le client`, filtre: (f) => f.etat === "refusee" },
  ];

  constructor() {
    void this.demarrer();
  }

  private async demarrer(): Promise<void> {
    await this.charger();
    if (!this.pdp.disponible) return;
    try {
      this.configure.set((await this.pdp.lireParametres()).configure);
    } catch {
      this.configure.set(null);
    }
    if (await this.pdp.actualiserSiBesoin()) await this.charger();
  }

  private async charger(): Promise<void> {
    if (!this.pdp.disponible) {
      this.erreur.set(versErreurApp(null).message);
      return;
    }
    this.chargement.set(true);
    try {
      this.suivi.set(await this.pdp.listerATransmettre());
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  protected async actualiser(): Promise<void> {
    this.actualisation.set(true);
    try {
      const r = await this.pdp.actualiserStatuts();
      if (!r.changements.length) {
        this.notifications.info(
          r.evenements ? $localize`Statuts à jour : aucun changement.` : $localize`Aucun nouveau statut de la plateforme.`,
        );
      }
      await this.charger();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.actualisation.set(false);
    }
  }

  /** Un document après l'autre (hors du verrou de la base) ; un échec n'arrête pas les suivants. */
  protected async transmettre(): Promise<void> {
    const liste = this.envoyables();
    if (!liste.length) return;
    this.envoi.set(true);
    this.resultats.set([]);
    const resultats: ResultatEnvoi[] = [];
    this.progression.set({ fait: 0, total: liste.length });
    for (const [i, f] of liste.entries()) {
      try {
        const t = await this.pdp.envoyerDocument(f.documentId);
        resultats.push({ documentId: f.documentId, numero: f.numero, ok: true, message: $localize`:accord avec « document »|Résultat de l'envoi, suivi du statut de la plateforme:transmis (${t.statutLibelle.toLowerCase()}:statut:)` });
      } catch (e) {
        resultats.push({ documentId: f.documentId, numero: f.numero, ok: false, message: versErreurApp(e).message });
      }
      this.progression.set({ fait: i + 1, total: liste.length });
      this.resultats.set([...resultats]);
    }
    this.progression.set(null);
    this.envoi.set(false);
    const reussis = resultats.filter((r) => r.ok).length;
    const echecs = resultats.length - reussis;
    if (reussis === resultats.length) {
      this.notifications.succes(
        selonNombre(reussis, { one: $localize`${reussis}:nombre: document transmis.`, other: $localize`${reussis}:nombre: documents transmis.` }),
      );
    } else {
      this.notifications.erreur(
        selonNombre(echecs, {
          one: $localize`${echecs}:nombre: envoi a échoué : voir le résultat.`,
          other: $localize`${echecs}:nombre: envois ont échoué : voir le résultat.`,
        }),
      );
    }
    await this.charger();
  }

  protected ouvrir(f: FactureATransmettre): void {
    void this.router.navigate([this.route(f), f.documentId]);
  }

}
