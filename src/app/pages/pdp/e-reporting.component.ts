import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { FormsModule } from "@angular/forms";
import { RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import {
  ElementEreporting,
  INFO_ETAT_DECLARATION,
  LIBELLES_CATEGORIE_TRANSACTION,
  LIBELLES_NATURE_DECLARATION,
  LIBELLES_REGIME,
  ONGLETS_EREPORTING,
  OngletEreporting,
  RegimeDeclaration,
  ResultatDeclaration,
  TableauEreporting,
  resumeEreporting,
  texteMontants,
  transmissible,
} from "../../core/pdp/pdp.model";
import { PdpService } from "../../core/pdp/pdp.service";
import { INFO_TYPE_DOCUMENT, OBLIGATION_EMISSION_PDP } from "../../core/ventes/ventes.model";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { NotificationService } from "../../shared/ui/notifications";
import { localeCourante } from "../../core/i18n/langue";
import { formaterDate } from "../../core/i18n/dates";
import { selonNombre } from "../../core/i18n/pluriel";

const jourIso = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
const dateFr = (iso: string) => formaterDate(iso, "courte");

/**
 * Comptabilité › États › « E-reporting » (étape 12C, docs/facture-electronique.md) : par mois, ce qui
 * se déclare à l'administration par la plateforme (statut « Encaissée », ventes et paiements de
 * particuliers, opérations internationales), revu puis transmis. Seuls des montants partent.
 */
/** Une transaction se déclare en base hors taxes ; un paiement, en montant payé. */
const enBase = (e: ElementEreporting) => e.nature === "b2c_transaction" || e.nature === "b2bint_facture" || e.nature === "b2bint_facture_achat";

@Component({
  selector: "app-e-reporting",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [FormsModule, RouterLink, IconComponent, PageHeaderComponent, ListeComponent, CelluleDirective, ListeVideDirective],
  template: `
    <app-page-header
      title="E-reporting"
      i18n-title
      subtitle="Encaissements, ventes aux particuliers et opérations internationales à déclarer par la plateforme agréée."
      i18n-subtitle
    >
      <button type="button" class="btn btn-secondary" data-action="apercu-plateforme" [disabled]="!configure()" (click)="ouvrirApercu()">
        <app-icon name="file-text" class="size-4" />
        <ng-container i18n>Aperçu de la plateforme…</ng-container>
      </button>
      @if (envoyables().length) {
        <button type="button" class="btn btn-primary" data-action="transmettre-ereporting" [disabled]="envoi() || !configure()" (click)="transmettre()">
          <app-icon name="cloud-upload" class="size-4" />
          <ng-container i18n>Transmettre la sélection ({{ envoyables().length // i18n(ph="nombre") }})</ng-container>
        </button>
      }
    </app-page-header>

    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }

    <div class="mb-4 flex flex-wrap items-center gap-3">
      <div class="flex items-center gap-1" data-ereporting="mois">
        <button type="button" class="btn-icon p-2" aria-label="Mois précédent" i18n-aria-label (click)="decaler(-1)">
          <app-icon name="arrow-left" class="size-4" />
        </button>
        <span class="min-w-40 text-center font-medium text-zinc-900 first-letter:uppercase" data-ereporting="libelle-mois">{{ libelleMois() }}</span>
        <button type="button" class="btn-icon p-2" aria-label="Mois suivant" i18n-aria-label (click)="decaler(1)">
          <app-icon name="arrow-right" class="size-4" />
        </button>
      </div>
      <div class="ml-auto flex flex-wrap items-center gap-2 text-sm" data-ereporting="regime">
        <label for="regime" class="text-zinc-600" i18n>Régime de TVA</label>
        @if (tableau()?.regime === "franchise") {
          <span class="font-medium text-zinc-900">{{ libellesRegime.franchise }}</span>
        } @else {
          <select id="regime" class="input w-auto" [(ngModel)]="regimeChoisi" name="regime">
            <option [ngValue]="null" disabled i18n>Choisir…</option>
            @for (r of regimesChoisissables; track r) {
              <option [ngValue]="r">{{ libellesRegime[r] }}</option>
            }
          </select>
        }
        <button
          type="button"
          class="btn btn-secondary"
          data-action="enregistrer-regime"
          [disabled]="enregistrementRegime() || (tableau()?.regime !== 'franchise' && !regimeChoisi)"
          (click)="enregistrerRegime()"
        >
          @if (configure()) {
            <ng-container i18n>Enregistrer et transmettre</ng-container>
          } @else {
            <ng-container i18n>Enregistrer</ng-container>
          }
        </button>
      </div>
    </div>

    @if (tableau(); as t) {
      @if (!t.regime) {
        <div class="mb-4 flex gap-3 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="note" data-ereporting="sans-regime">
          <app-icon name="alert-circle" class="size-5 text-amber-600" />
          <p i18n>Choisissez votre régime de TVA : il fixe les périodes de déclaration et leurs dates limites, et la plateforme en a besoin.</p>
        </div>
      }
      @if (avantObligation()) {
        <div class="mb-4 flex gap-3 rounded-lg border border-sky-200 bg-sky-50 p-4 text-sm text-sky-900" role="note" data-ereporting="obligation">
          <app-icon name="info" class="size-5 text-sky-600" />
          <p i18n>L'e-reporting est obligatoire pour les opérations à partir du 1er septembre 2027. D'ici là, vous pouvez transmettre pour essayer (bac à sable).</p>
        </div>
      }
      @if (t.tvaSurDebits) {
        <p class="mb-4 text-sm text-zinc-600" data-ereporting="debits" i18n>Option pour la TVA sur les débits : aucun paiement ne se déclare, seulement les factures (ventes et achats à l'étranger).</p>
      }
    }
    @if (configure() === false) {
      <div class="mb-4 flex flex-wrap items-center gap-3 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="note" data-ereporting="non-configure">
        <app-icon name="alert-circle" class="size-5 text-amber-600" />
        <p class="flex-1" i18n>Super PDP n'est pas encore configuré : vous pouvez tout revoir ici, la transmission demande votre compte.</p>
        <a routerLink="/parametres/pdp" class="btn btn-secondary" i18n="Chemin de menu">Préférences › Facture électronique</a>
      </div>
    }

    <dl class="mb-6 grid gap-4 sm:grid-cols-4" data-ereporting="totaux">
      <div class="card p-5">
        <dt class="text-sm text-zinc-500" i18n="Nombre de déclarations à transmettre">À transmettre</dt>
        <dd class="mt-1 text-xl font-semibold tabular-nums" data-total="a-transmettre">{{ resume().aTransmettre }}</dd>
      </div>
      <div class="card p-5">
        <dt class="text-sm text-zinc-500" i18n>Prochaine date limite</dt>
        <dd class="mt-1 text-xl font-semibold tabular-nums" data-total="limite">{{ resume().prochaineLimite ? dateFr(resume().prochaineLimite!) : "-" }}</dd>
      </div>
      <div class="card p-5">
        <dt class="text-sm text-zinc-500" i18n="Nombre de déclarations en retard">En retard</dt>
        <dd class="mt-1 text-xl font-semibold tabular-nums" [class.text-rose-700]="resume().enRetard > 0" data-total="retard">{{ resume().enRetard }}</dd>
      </div>
      <div class="card p-5">
        <dt class="text-sm text-zinc-500" i18n="Nombre de déclarations transmises">Transmis</dt>
        <dd class="mt-1 text-xl font-semibold text-emerald-700 tabular-nums" data-total="transmis">{{ resume().transmises }}</dd>
      </div>
    </dl>

    @if (resultats().length) {
      <div class="card mb-4 p-4" data-ereporting="resultats">
        <div class="flex items-center justify-between">
          <p class="font-medium text-zinc-900" i18n>Résultat de la transmission</p>
          <button type="button" class="btn-icon p-1" aria-label="Fermer le résultat" i18n-aria-label (click)="resultats.set([])">
            <app-icon name="x" class="size-4" />
          </button>
        </div>
        <ul class="mt-2 space-y-1 text-sm">
          @for (r of resultats(); track r.cle) {
            <li class="flex gap-2" [class]="r.ok ? 'text-emerald-800' : 'text-rose-800'" [attr.data-resultat]="r.ok ? 'ok' : 'echec'">
              <app-icon [name]="r.ok ? 'check-circle' : 'alert-circle'" class="mt-0.5 size-4 shrink-0" />
              <span i18n="Résultat de la transmission d'une déclaration">{{ libelleCle(r.cle) // i18n(ph="element") }} : {{ r.message // i18n(ph="message") }}</span>
            </li>
          }
        </ul>
      </div>
    }

    <div class="mb-3 flex flex-wrap gap-2" role="tablist" data-ereporting="onglets">
      @for (o of onglets; track o.id) {
        <button
          type="button"
          role="tab"
          class="rounded-full px-3 py-1 text-sm font-medium ring-1 ring-inset"
          [class]="onglet() === o.id ? 'bg-brand-600 text-white ring-brand-600' : 'bg-white text-zinc-700 ring-zinc-200 hover:bg-zinc-50'"
          [attr.aria-selected]="onglet() === o.id"
          [attr.data-onglet]="o.id"
          (click)="onglet.set(o.id)"
        >
          {{ o.libelle }} ({{ compte(o.id) }})
        </button>
      }
    </div>

    <app-liste
      cle="e-reporting"
      titreExport="E-reporting"
      i18n-titreExport
      colonneDate="date"
      placeholderRecherche="Document, règlement…"
      i18n-placeholderRecherche
      [colonnes]="colonnes"
      [lignes]="elementsOnglet()"
      [cleLigne]="cle"
      [chargement]="chargement()"
      [selectionnable]="true"
      [ouvrable]="true"
      (ouvrir)="voirDonnees($event)"
      (selectionChange)="selection.set($event)"
    >
      <ng-template appCellule="document" let-e>
        <a [routerLink]="[route(e), e.documentId]" class="font-mono text-sm font-medium text-zinc-900 hover:underline" (click)="$event.stopPropagation()">{{ e.numero }}</a>
        <p class="text-xs text-zinc-500">{{ libelleNature(e) }}{{ e.reglement ? " · " + e.reglement : "" }}</p>
      </ng-template>
      <ng-template appCellule="montants" let-e>
        <p class="text-sm tabular-nums">{{ montants(e) }}</p>
        @if (e.categorie) {
          <p class="text-xs text-zinc-500">{{ categorie(e) }}</p>
        }
      </ng-template>
      <ng-template appCellule="etat" let-e>
        <span class="inline-flex rounded-full px-2 py-0.5 text-xs font-medium whitespace-nowrap ring-1 ring-inset" [class]="etat(e).badge" [attr.data-etat-declaration]="e.etat">
          {{ etat(e).libelle }}
        </span>
        @if (e.motif) {
          <p class="mt-0.5 max-w-xs text-xs" [class]="e.etat === 'en_attente' ? 'text-zinc-500' : 'text-rose-800'">{{ e.motif }}</p>
        }
      </ng-template>
      <ng-template appListeVide>
        <div class="flex flex-col items-center px-6 py-16 text-center">
          <span class="flex size-12 items-center justify-center rounded-full bg-zinc-100 text-zinc-500">
            <app-icon name="landmark" class="size-6" />
          </span>
          <p class="mt-4 font-medium text-zinc-900" i18n>Rien à déclarer ce mois-ci dans cet onglet</p>
        </div>
      </ng-template>
    </app-liste>

    @if (donneesVues(); as e) {
      <dialog
        open
        class="fixed inset-0 z-40 m-auto w-[min(720px,95vw)] rounded-xl border border-zinc-200 p-0 shadow-2xl"
        aria-labelledby="donnees-titre"
        data-ereporting="donnees"
        (keydown.escape)="donneesVues.set(null)"
      >
        <header class="flex items-center gap-3 border-b border-zinc-200 px-5 py-4">
          <h2 id="donnees-titre" class="font-medium text-zinc-900">{{ libelleNature(e) }} - {{ e.numero }}</h2>
          <button type="button" class="btn-icon ml-auto p-2" aria-label="Fermer" i18n-aria-label (click)="donneesVues.set(null)">
            <app-icon name="x" class="size-5" />
          </button>
        </header>
        <div class="max-h-[70vh] space-y-2 overflow-auto p-5 text-sm">
          @if (e.etat === "transmise") {
            <p class="text-zinc-600" i18n>Données transmises à la plateforme (aucun nom de client ni de fournisseur) :</p>
          } @else {
            <p class="text-zinc-600" i18n>Données qui seront transmises à la plateforme (aucun nom de client ni de fournisseur) :</p>
          }
          <pre class="rounded-lg bg-zinc-50 p-3 font-mono text-xs whitespace-pre-wrap text-zinc-800">{{ json(e.donnees) }}</pre>
        </div>
      </dialog>
    }
    @if (apercu(); as a) {
      <dialog
        open
        class="fixed inset-0 z-40 m-auto w-[min(860px,95vw)] rounded-xl border border-zinc-200 p-0 shadow-2xl"
        aria-labelledby="apercu-titre"
        data-ereporting="apercu"
        (keydown.escape)="apercu.set(null)"
      >
        <header class="flex flex-wrap items-center gap-3 border-b border-zinc-200 px-5 py-4">
          <h2 id="apercu-titre" class="font-medium text-zinc-900">
            @if (a.role === "BY") {
              <ng-container i18n>Aperçu de la plateforme (achats)</ng-container>
            } @else {
              <ng-container i18n>Aperçu de la plateforme</ng-container>
            }
          </h2>
          <select class="input w-auto" [ngModel]="a.kind" (ngModelChange)="chargerApercu($event)" name="kind" aria-label="Données" i18n-aria-label="Données envoyées à la plateforme">
            <option value="transaction" i18n="Données d'e-reporting">Transactions</option>
            <option value="payment" i18n="Données d'e-reporting">Paiements</option>
          </select>
          <button type="button" class="btn-icon ml-auto p-2" aria-label="Fermer" i18n-aria-label (click)="apercu.set(null)">
            <app-icon name="x" class="size-5" />
          </button>
        </header>
        <div class="max-h-[70vh] overflow-auto p-5 text-sm">
          <p class="mb-2 text-zinc-600" i18n>Ce que Super PDP enverra à l'administration pour la période du {{ dateFr(debut()) // i18n(ph="date") }}.</p>
          <pre class="rounded-lg bg-zinc-50 p-3 font-mono text-xs whitespace-pre-wrap text-zinc-800">{{ a.texte }}</pre>
        </div>
      </dialog>
    }
  `,
})
export class EReportingComponent {
  private readonly pdp = inject(PdpService);
  private readonly notifications = inject(NotificationService);

  private readonly aujourdHui = jourIso(new Date());
  protected readonly mois = signal(this.aujourdHui.slice(0, 7));
  protected readonly debut = computed(() => `${this.mois()}-01`);
  protected readonly fin = computed(() => {
    const [a, m] = this.mois().split("-").map(Number);
    return jourIso(new Date(a, m, 0));
  });
  protected readonly libelleMois = computed(() => {
    const [a, m] = this.mois().split("-").map(Number);
    return new Date(a, m - 1, 1).toLocaleDateString(localeCourante(), { month: "long", year: "numeric" });
  });
  protected readonly avantObligation = computed(() => this.fin() < OBLIGATION_EMISSION_PDP);

  protected readonly tableau = signal<TableauEreporting | null>(null);
  protected readonly configure = signal<boolean | null>(null);
  protected readonly chargement = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly onglet = signal<OngletEreporting>("encaissee");
  protected readonly selection = signal<ElementEreporting[]>([]);
  protected readonly envoi = signal(false);
  protected readonly resultats = signal<ResultatDeclaration[]>([]);
  protected readonly donneesVues = signal<ElementEreporting | null>(null);
  protected readonly apercu = signal<{ kind: "transaction" | "payment"; role: "SE" | "BY"; texte: string } | null>(null);
  protected readonly enregistrementRegime = signal(false);
  protected regimeChoisi: RegimeDeclaration | null = null;

  protected readonly onglets = ONGLETS_EREPORTING;
  protected readonly libellesRegime = LIBELLES_REGIME;
  protected readonly regimesChoisissables: RegimeDeclaration[] = ["reel_mensuel", "reel_trimestriel", "simplifie"];
  protected readonly dateFr = dateFr;
  protected readonly cle = (e: ElementEreporting) => e.cle;
  protected readonly route = (e: ElementEreporting) =>
    e.achat ? (e.typeDocument === "avoir" ? "/avoirs-fournisseurs" : "/factures-fournisseurs") : INFO_TYPE_DOCUMENT[e.typeDocument].route;
  protected readonly etat = (e: ElementEreporting) => INFO_ETAT_DECLARATION[e.etat];
  protected readonly libelleNature = (e: ElementEreporting) => {
    const nature = LIBELLES_NATURE_DECLARATION[e.nature];
    return e.regularisation ? $localize`:Déclaration d'e-reporting:${nature}:nature: (régularisation)` : nature;
  };
  protected readonly categorie = (e: ElementEreporting) => {
    if (!e.categorie) return "";
    const code = e.categorie;
    const libelle = LIBELLES_CATEGORIE_TRANSACTION[e.categorie] ?? "";
    return $localize`:Catégorie de vente, code et libellé:${code}:code: : ${libelle}:libelle:`;
  };
  protected readonly montants = (e: ElementEreporting) => texteMontants(e.montants, enBase(e) ? "baseHt" : "ttc");
  protected readonly json = (v: unknown) => JSON.stringify(v, null, 2);

  private readonly elements = computed(() => this.tableau()?.elements ?? []);
  protected readonly resume = computed(() => resumeEreporting(this.elements(), this.aujourdHui));
  protected readonly elementsOnglet = computed(() => {
    const natures = ONGLETS_EREPORTING.find((o) => o.id === this.onglet())!.natures;
    return this.elements().filter((e) => natures.includes(e.nature));
  });
  protected readonly envoyables = computed(() => this.selection().filter(transmissible));
  protected readonly compte = (id: OngletEreporting) => {
    const natures = ONGLETS_EREPORTING.find((o) => o.id === id)!.natures;
    return this.elements().filter((e) => natures.includes(e.nature)).length;
  };

  protected readonly colonnes: ColonneListe<ElementEreporting>[] = [
    { id: "date", libelle: $localize`:Colonne:Date`, type: "date", valeur: (e) => e.date, largeur: "w-28" },
    { id: "document", libelle: $localize`:Colonne:Document`, valeur: (e) => e.numero, masquable: false, largeur: "w-56" },
    { id: "montants", libelle: $localize`:Colonne:Montants par taux`, valeur: (e) => texteMontants(e.montants) },
    { id: "total", libelle: $localize`:Colonne:Total`, type: "montant", valeur: (e) => euros(enBase(e) ? e.totalHt : e.totalTtc), total: true, largeur: "w-32" },
    { id: "limite", libelle: $localize`:Colonne:Date limite`, type: "date", valeur: (e) => e.periode?.limite ?? null, largeur: "w-28" },
    { id: "etat", libelle: $localize`:Colonne:État`, type: "statut", valeur: (e) => e.etat, texte: (e) => INFO_ETAT_DECLARATION[e.etat].libelle, largeur: "w-56" },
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
  }

  private async charger(): Promise<void> {
    if (!this.pdp.disponible) {
      this.erreur.set(versErreurApp(null).message);
      return;
    }
    this.chargement.set(true);
    try {
      const t = await this.pdp.listerEreporting(this.debut(), this.fin());
      this.tableau.set(t);
      if (t.regime && t.regime !== "franchise") this.regimeChoisi = t.regime;
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  protected decaler(n: number): void {
    const [a, m] = this.mois().split("-").map(Number);
    const d = new Date(a, m - 1 + n, 1);
    this.mois.set(jourIso(d).slice(0, 7));
    this.resultats.set([]);
    void this.charger();
  }

  protected async enregistrerRegime(): Promise<void> {
    this.enregistrementRegime.set(true);
    try {
      const franchise = this.tableau()?.regime === "franchise";
      const r = await this.pdp.enregistrerRegime(franchise ? null : this.regimeChoisi);
      if (r.message) this.notifications.erreur($localize`Régime enregistré, mais pas transmis à Super PDP : ${r.message}:message:`);
      else
        this.notifications.succes(
          r.synchronise ? $localize`Régime de TVA enregistré et transmis à Super PDP.` : $localize`Régime de TVA enregistré.`,
        );
      await this.charger();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.enregistrementRegime.set(false);
    }
  }

  protected async transmettre(): Promise<void> {
    const cles = this.envoyables().map((e) => e.cle);
    if (!cles.length) return;
    this.envoi.set(true);
    try {
      const r = await this.pdp.transmettreEreporting(cles);
      this.resultats.set(r);
      const echecs = r.filter((x) => !x.ok).length;
      const n = r.length;
      if (echecs) {
        this.notifications.erreur(
          selonNombre(echecs, {
            one: $localize`${echecs}:nombre: transmission a échoué : voir le résultat.`,
            other: $localize`${echecs}:nombre: transmissions ont échoué : voir le résultat.`,
          }),
        );
      } else {
        this.notifications.succes(selonNombre(n, { one: $localize`${n}:nombre: élément transmis.`, other: $localize`${n}:nombre: éléments transmis.` }));
      }
      await this.charger();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  protected libelleCle(cle: string): string {
    const e = this.elements().find((x) => x.cle === cle);
    return e ? `${LIBELLES_NATURE_DECLARATION[e.nature]} ${e.numero}` : cle;
  }

  protected voirDonnees(e: ElementEreporting): void {
    this.donneesVues.set(e);
  }

  protected ouvrirApercu(): void {
    const onglet = this.onglet();
    void this.chargerApercu(onglet === "b2c_transactions" || onglet === "achats_etranger" ? "transaction" : "payment");
  }

  /** Les achats à l'étranger se voient du côté de l'acheteur (`role_code` BY). */
  protected async chargerApercu(kind: "transaction" | "payment"): Promise<void> {
    const role = this.onglet() === "achats_etranger" ? "BY" : "SE";
    try {
      this.apercu.set({ kind, role, texte: await this.pdp.apercuEreporting(this.debut(), kind, role) });
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
