import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";
import { map } from "rxjs";

import { VirementSepa } from "../../core/achats/achats.model";
import { AchatsService } from "../../core/achats/achats.service";
import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { choisirFichierAEnregistrer } from "../../core/dialogues";
import { EcrituresSourceComponent } from "../../shared/compta/ecritures-source";
import { IconComponent } from "../../shared/icon.component";
import { ListeComponent } from "../../shared/liste/liste.component";
import { CelluleDirective, ListeVideDirective } from "../../shared/liste/liste.directives";
import { ColonneListe } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { NotificationService } from "../../shared/ui/notifications";
import { DateAppPipe } from "../../core/i18n/dates";

const ETATS = {
  prepare: $localize`:accord avec « virement »|État d'un virement SEPA:Préparé`,
  exporte: $localize`:accord avec « virement »|État d'un virement SEPA:Exporté`,
};

/** Trésorerie › Fournisseurs › Virements SEPA (étape 7D) : les fichiers préparés pour la banque. */
@Component({
  selector: "app-virements-sepa",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, IconComponent, PageHeaderComponent, ListeComponent, CelluleDirective, ListeVideDirective],
  template: `
    <app-page-header title="Virements SEPA" i18n-title subtitle="Fichiers de virements à déposer sur l'espace de votre banque." i18n-subtitle />
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    <app-liste
      cle="virements-sepa"
      titreExport="Virements SEPA"
      i18n-titreExport
      colonneDate="dateExecution"
      placeholderRecherche="Numéro, banque…"
      i18n-placeholderRecherche
      [colonnes]="colonnes"
      [lignes]="virements()"
      [cleLigne]="cle"
      [chargement]="chargement()"
      [ouvrable]="true"
      (ouvrir)="ouvrir($event)"
    >
      <ng-template appCellule="numero" let-v>
        <a [routerLink]="['/virements-sepa', v.id]" class="font-mono text-sm font-medium text-zinc-900 hover:underline" (click)="$event.stopPropagation()">{{ v.numero }}</a>
      </ng-template>
      <ng-template appListeVide>
        <div class="flex flex-col items-center px-6 py-16 text-center">
          <span class="flex size-12 items-center justify-center rounded-full bg-brand-50 text-brand-600">
            <app-icon name="send" class="size-6" />
          </span>
          <p class="mt-4 font-medium text-zinc-900" i18n>Aucun virement SEPA</p>
          <p class="mt-1 max-w-sm text-sm text-zinc-500" i18n>Dans « Factures fournisseurs à payer », cochez des factures puis « Virement SEPA… ».</p>
        </div>
      </ng-template>
    </app-liste>
  `,
})
export class VirementsSepaComponent {
  private readonly service = inject(AchatsService);
  private readonly router = inject(Router);

  protected readonly virements = signal<VirementSepa[]>([]);
  protected readonly chargement = signal(true);
  protected readonly erreur = signal<string | null>(null);
  protected readonly cle = (v: VirementSepa) => v.id;
  protected readonly colonnes: ColonneListe<VirementSepa>[] = [
    { id: "numero", libelle: $localize`:Colonne:Numéro`, valeur: (v) => v.numero, masquable: false, largeur: "w-36" },
    { id: "dateExecution", libelle: $localize`:Colonne, date d'exécution du virement:Exécution`, type: "date", valeur: (v) => v.dateExecution, largeur: "w-28" },
    { id: "banque", libelle: $localize`:Colonne:Banque`, valeur: (v) => v.banqueNom },
    { id: "nombre", libelle: $localize`:règlement fournisseur|Colonne, nombre de paiements:Paiements`, type: "nombre", valeur: (v) => v.nombre, largeur: "w-24" },
    { id: "total", libelle: $localize`:Colonne:Total`, type: "montant", valeur: (v) => euros(v.total), total: true, largeur: "w-32" },
    { id: "format", libelle: $localize`:Colonne, format du fichier:Format`, valeur: (v) => v.format, largeur: "w-36", visible: false },
    { id: "etat", libelle: $localize`:Colonne:État`, type: "statut", valeur: (v) => v.etat, texte: (v) => ETATS[v.etat], largeur: "w-28" },
  ];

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
      this.virements.set(await this.service.listerVirements());
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  protected ouvrir(v: VirementSepa): void {
    void this.router.navigate(["/virements-sepa", v.id]);
  }
}

/** Fiche d'un virement SEPA : ses paiements, « Enregistrer le fichier… », « Marquer comme exporté ». */
@Component({
  selector: "app-fiche-virement-sepa",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, CurrencyPipe, DateAppPipe, IconComponent, EcrituresSourceComponent],
  template: `
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    @if (v(); as v) {
      <div class="mb-6 flex flex-wrap items-start justify-between gap-4">
        <div>
          <div class="flex items-center gap-3">
            <h1 class="text-2xl font-semibold tracking-tight text-zinc-900" i18n="Titre, virement SEPA et son numéro">Virement SEPA <span class="font-mono" data-virement="numero">{{ v.numero // i18n(ph="numero") }}</span></h1>
            <span
              class="inline-flex rounded-full px-2.5 py-0.5 text-xs font-medium ring-1 ring-inset"
              [class]="v.etat === 'exporte' ? 'bg-emerald-50 text-emerald-800 ring-emerald-600/20' : 'bg-sky-50 text-sky-800 ring-sky-600/20'"
              [attr.data-etat-virement]="v.etat"
              >{{ etat() }}</span
            >
          </div>
          <p class="mt-1 text-sm text-zinc-500" i18n="Banque, date d'exécution et format du virement">
            {{ v.banqueNom // i18n(ph="banque") }} · exécution le {{ v.dateExecution | dateApp: "longue" // i18n(ph="date") }} · {{ v.format // i18n(ph="format") }}
          </p>
        </div>
        <div class="flex flex-wrap gap-2">
          <button type="button" class="btn btn-primary" data-action="enregistrer_fichier" [disabled]="envoi()" (click)="enregistrerFichier()">
            <app-icon name="download" class="size-4" />
            <ng-container i18n>Enregistrer le fichier…</ng-container>
          </button>
          @if (v.etat === "prepare") {
            <button type="button" class="btn btn-secondary" data-action="marquer_exporte" [disabled]="envoi()" (click)="marquerExporte()">
              <app-icon name="check" class="size-4" />
              <ng-container i18n="accord avec « virement »|Bouton">Marquer comme exporté</ng-container>
            </button>
            <button type="button" class="btn btn-secondary text-rose-700" data-action="supprimer" (click)="supprimer()">
              <app-icon name="trash" class="size-4" />
              <ng-container i18n="Bouton">Supprimer</ng-container>
            </button>
          }
        </div>
      </div>
      @if (v.etat === "prepare") {
        <p class="mb-4 rounded-lg border border-sky-200 bg-sky-50 p-3 text-sm text-sky-900" i18n>
          Enregistrez le fichier, déposez-le sur l'espace de votre banque, puis « Marquer comme exporté » : le virement et ses paiements ne changeront plus.
        </p>
      }
      <section class="card p-5">
        <table class="w-full text-sm" data-virement="paiements">
          <thead class="text-left text-xs text-zinc-500">
            <tr>
              <th class="py-1 pr-2" i18n="règlement fournisseur|Colonne">Paiement</th>
              <th class="py-1 pr-2" i18n="Colonne">Fournisseur</th>
              <th class="py-1 text-right" i18n="Colonne">Montant</th>
            </tr>
          </thead>
          <tbody class="divide-y divide-zinc-100">
            @for (p of v.paiements; track p.id) {
              <tr>
                <td class="py-2 pr-2"><a [routerLink]="['/paiements-fournisseurs', p.id]" class="font-mono text-brand-700 hover:underline">{{ p.numero }}</a></td>
                <td class="py-2 pr-2">{{ p.fournisseurNom }}</td>
                <td class="py-2 text-right tabular-nums">{{ euros(p.montant) | currency: "EUR" }}</td>
              </tr>
            }
          </tbody>
          <tfoot>
            <tr class="font-semibold">
              <td class="pt-2" colspan="2" i18n="règlement fournisseur|Nombre de paiements du virement">{v.nombre, plural, one {{{ v.nombre // i18n(ph="nombre") }} paiement} other {{{ v.nombre // i18n(ph="nombre") }} paiements}}</td>
              <td class="pt-2 text-right tabular-nums" data-virement="total">{{ euros(v.total) | currency: "EUR" }}</td>
            </tr>
          </tfoot>
        </table>
      </section>
      <app-ecritures-source [sources]="['virement:' + v.id]" />
    }
  `,
})
export class FicheVirementSepaComponent {
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  private readonly service = inject(AchatsService);
  private readonly confirmation = inject(ConfirmationService);
  private readonly notifications = inject(NotificationService);

  protected readonly euros = euros;
  private readonly id = toSignal(this.route.paramMap.pipe(map((p) => Number(p.get("id")))), { requireSync: true });
  protected readonly v = signal<VirementSepa | null>(null);
  protected readonly erreur = signal<string | null>(null);
  protected readonly envoi = signal(false);
  protected readonly etat = computed(() => (this.v() ? ETATS[this.v()!.etat] : ""));

  constructor() {
    void this.charger();
  }

  private async charger(): Promise<void> {
    try {
      this.v.set(await this.service.lireVirement(this.id()));
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected async enregistrerFichier(): Promise<void> {
    const v = this.v();
    if (!v) return;
    const chemin = await choisirFichierAEnregistrer({
      titre: $localize`:Titre de la fenêtre d'enregistrement:Fichier de virement SEPA`,
      nomParDefaut: v.nomFichier,
      filtres: [{ name: $localize`:Filtre de la fenêtre d'enregistrement:Virement SEPA (XML)`, extensions: ["xml"] }],
    });
    if (!chemin) return;
    this.envoi.set(true);
    try {
      await this.service.enregistrerFichierVirement(v.id, chemin);
      this.notifications.succes(v.etat === "prepare" ? $localize`Fichier enregistré : déposez-le à la banque, puis « Marquer comme exporté ».` : $localize`Fichier enregistré.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  protected async marquerExporte(): Promise<void> {
    this.envoi.set(true);
    try {
      this.v.set(await this.service.marquerExporte(this.id()));
      this.notifications.succes($localize`Virement exporté : il ne change plus.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  protected async supprimer(): Promise<void> {
    const v = this.v();
    if (!v) return;
    const ok = await this.confirmation.confirmer({
      titre: $localize`Supprimer ${v.numero}:numero: ?`,
      message: $localize`Ses paiements sont supprimés avec lui : les factures redeviennent à payer.`,
      libelleConfirmer: $localize`:Bouton:Supprimer`,
      danger: true,
    });
    if (!ok) return;
    try {
      await this.service.supprimerVirement(v.id);
      this.notifications.succes($localize`:accord avec « virement »|Virement SEPA supprimé:${v.numero}:numero: supprimé.`);
      await this.router.navigateByUrl("/virements-sepa");
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
