import { CdkMenu, CdkMenuItem, CdkMenuTrigger } from "@angular/cdk/menu";
import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { FormControl, FormGroup, ReactiveFormsModule, Validators } from "@angular/forms";

import { versErreurApp } from "../../../core/commande";
import { dateEcheance } from "../../../core/parametres/echeances";
import { ConditionPaiement, MoyenPaiement, ParametresDocuments } from "../../../core/parametres/parametres.model";
import { ParametresService } from "../../../core/parametres/parametres.service";
import { dateLocale } from "../../../shared/liste/liste.logique";
import { IconComponent } from "../../../shared/icon.component";
import { ListeComponent } from "../../../shared/liste/liste.component";
import { ActionsLigneDirective } from "../../../shared/liste/liste.directives";
import { ColonneListe } from "../../../shared/liste/liste.types";
import { ChampComponent } from "../../../shared/ui/champ";
import { ChoixCompteComponent } from "../../../shared/ui/choix-compte";
import { ConfirmationService } from "../../../shared/ui/confirmation";
import { appliquerErreurServeur, effacerErreursServeur } from "../../../shared/ui/erreurs";
import { SectionFormulaireComponent } from "../../../shared/ui/mise-en-page";
import { NotificationService } from "../../../shared/ui/notifications";
import { DECIMALES, depuisUnites, versUnites } from "../../../core/calcul/calcul";
import { ReglementsService } from "../../../core/reglements/reglements.service";
import { DateAppPipe } from "../../../core/i18n/dates";

type Mode = "jours" | "fin_de_mois" | "jour_du_mois";

/** Texte lisible d'une condition : « 30 jours fin de mois », « 30 jours, le 10 ». */
export function decrireCondition(c: Pick<ConditionPaiement, "jours" | "finDeMois" | "jourDuMois">): string {
  const jours = c.jours === 0 ? "À réception" : `${c.jours} jours`;
  if (c.finDeMois) return `${jours} fin de mois`;
  if (c.jourDuMois) return `${jours}, le ${c.jourDuMois} du mois`;
  return jours;
}

/** Préférences › Règlements : moyens de paiement, conditions et choix par défaut. */
@Component({
  selector: "app-param-reglements",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    DateAppPipe,
    ReactiveFormsModule,
    CdkMenu,
    CdkMenuItem,
    CdkMenuTrigger,
    IconComponent,
    ListeComponent,
    ActionsLigneDirective,
    ChampComponent,
    ChoixCompteComponent,
    SectionFormulaireComponent,
  ],
  template: `
    <div class="space-y-8">
      <app-section-formulaire titre="Moyens de paiement" description="Compte comptable utilisé à l'encaissement de chaque moyen.">
        <div class="card overflow-x-auto">
          <table class="data-table">
            <thead>
              <tr>
                <th scope="col">Moyen</th>
                <th scope="col">Compte</th>
                <th scope="col">Actif</th>
                <th scope="col"><span class="sr-only">Actions</span></th>
              </tr>
            </thead>
            <tbody>
              @for (m of moyens(); track m.code) {
                <tr [attr.data-moyen]="m.code">
                  <td class="font-medium text-zinc-900">{{ m.libelle }}</td>
                  <td><app-choix-compte [formControl]="controleMoyen(m.code)" [libelleAccessible]="'Compte ' + m.libelle" /></td>
                  <td>
                    <input type="checkbox" class="size-4 accent-brand-600" [checked]="m.actif" [attr.aria-label]="m.libelle + ' actif'" (change)="m.actif = $any($event.target).checked" />
                  </td>
                  <td class="w-0 text-right">
                    <button type="button" class="btn btn-secondary px-2.5 py-1.5 text-xs" (click)="enregistrerMoyen(m)">Enregistrer</button>
                  </td>
                </tr>
              }
            </tbody>
          </table>
        </div>
      </app-section-formulaire>

      <app-section-formulaire
        titre="Conditions de paiement"
        description="Entre professionnels : 60 jours au plus après la facture, ou 45 jours fin de mois (art. L441-10 du Code de commerce)."
      >
        <div class="mb-4 flex justify-end">
          <button type="button" class="btn btn-primary" data-condition="nouvelle" (click)="nouvelle()">
            <app-icon name="plus" class="size-4" />
            Nouvelle condition
          </button>
        </div>
        @if (edition()) {
          <form class="card mb-4 grid gap-5 p-6 sm:grid-cols-6" [formGroup]="form" (ngSubmit)="enregistrerCondition()" novalidate data-condition="formulaire">
            <app-champ class="sm:col-span-6" libelle="Libellé" requis>
              <input id="cond-libelle" class="input" formControlName="libelle" placeholder="Ex. 45 jours fin de mois" />
            </app-champ>
            <app-champ class="sm:col-span-2" libelle="Délai (jours)">
              <input id="cond-jours" type="number" min="0" max="60" class="input" formControlName="jours" />
            </app-champ>
            <app-champ class="sm:col-span-2" libelle="Échéance">
              <select id="cond-mode" class="input" formControlName="mode">
                <option value="jours">Date + délai</option>
                <option value="fin_de_mois">Fin de mois</option>
                <option value="jour_du_mois">Un jour du mois</option>
              </select>
            </app-champ>
            @if (valeurs().mode === "jour_du_mois") {
              <app-champ class="sm:col-span-2" libelle="Jour du mois">
                <input id="cond-jour" type="number" min="1" max="31" class="input" formControlName="jourDuMois" />
              </app-champ>
            }
            <app-champ class="sm:col-span-3" libelle="Moyen de paiement">
              <select id="cond-moyen" class="input" formControlName="moyen">
                <option value="">-</option>
                @for (m of moyens(); track m.code) {
                  <option [value]="m.code">{{ m.libelle }}</option>
                }
              </select>
            </app-champ>
            <label class="flex items-center gap-2 self-end pb-2 text-sm text-zinc-700 sm:col-span-3">
              <input type="checkbox" class="size-4 accent-brand-600" formControlName="actif" />
              Condition active
            </label>
            <p class="rounded-lg bg-zinc-50 px-3 py-2 text-sm text-zinc-700 sm:col-span-6" data-condition="apercu">
              Facture du {{ aujourdHui | dateApp: "longue" }} → échéance le
              <strong>{{ apercu() | dateApp: "longueJour" }}</strong>
            </p>
            <div class="flex gap-2 sm:col-span-6">
              <button type="submit" class="btn btn-primary">Enregistrer</button>
              <button type="button" class="btn btn-secondary" (click)="edition.set(false)">Annuler</button>
            </div>
          </form>
        }
        <app-liste cle="conditions-paiement" titreExport="Conditions de paiement" [colonnes]="colonnes" [lignes]="conditions()" [cleLigne]="cleCondition">
          <ng-template appActionsLigne let-c>
            <button type="button" class="btn-icon" [attr.aria-label]="'Actions pour ' + c.libelle" [cdkMenuTriggerFor]="menu" [cdkMenuTriggerData]="{ $implicit: c }">
              <app-icon name="more-horizontal" class="size-5" />
            </button>
          </ng-template>
        </app-liste>
      </app-section-formulaire>

      <app-section-formulaire titre="Par défaut" description="Conditions proposées pour les nouveaux clients et fournisseurs.">
        <div class="card grid gap-5 p-6 sm:grid-cols-2">
          <label class="block">
            <span class="label">Clients</span>
            <select class="input" data-defaut="clients" (change)="defaut('conditionClients', $any($event.target).value)">
              @for (c of conditionsActives(); track c.id) {
                <option [value]="c.id" [selected]="c.id === documents()?.conditionClients">{{ c.libelle }}</option>
              }
            </select>
          </label>
          <label class="block">
            <span class="label">Fournisseurs</span>
            <select class="input" data-defaut="fournisseurs" (change)="defaut('conditionFournisseurs', $any($event.target).value)">
              @for (c of conditionsActives(); track c.id) {
                <option [value]="c.id" [selected]="c.id === documents()?.conditionFournisseurs">{{ c.libelle }}</option>
              }
            </select>
          </label>
        </div>
      </app-section-formulaire>

      <app-section-formulaire
        titre="Écarts de règlement"
        description="Petite différence entre le montant reçu et la facture, soldée sans avoir : en charge si le client a payé moins, en produit s'il a payé plus."
      >
        <form class="card flex flex-wrap items-end gap-4 p-6" data-parametres="ecart" (submit)="$event.preventDefault(); enregistrerEcart()">
          <label class="block">
            <span class="label">Écart toléré</span>
            <span class="relative block">
              <input class="input w-36 pr-8 text-right tabular-nums" inputmode="decimal" data-champ="ecart-max" [value]="ecartMax()" (input)="ecartMax.set($any($event.target).value)" />
              <span class="pointer-events-none absolute inset-y-0 right-3 flex items-center text-sm text-zinc-500">€</span>
            </span>
          </label>
          <button type="submit" class="btn btn-secondary">Enregistrer</button>
          <p class="w-full text-xs text-zinc-500">Au-delà, la différence reste due (ou au crédit du client) : établissez un avoir pour l'abandonner.</p>
        </form>
      </app-section-formulaire>
    </div>

    <ng-template #menu let-c>
      <div cdkMenu class="menu">
        <button cdkMenuItem class="menu-item" data-action="modifier" (cdkMenuItemTriggered)="modifier(c)">
          <app-icon name="pencil" class="size-4 text-zinc-400" /> Modifier
        </button>
        <button cdkMenuItem class="menu-item" data-action="supprimer" (cdkMenuItemTriggered)="supprimer(c)">
          <app-icon name="trash" class="size-4 text-zinc-400" /> Supprimer
        </button>
      </div>
    </ng-template>
  `,
})
export class ReglementsComponent {
  private readonly service = inject(ParametresService);
  private readonly reglements = inject(ReglementsService);
  /** Écart de règlement toléré, saisi en euros (phase 6). */
  protected readonly ecartMax = signal("");
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);

  protected readonly moyens = signal<MoyenPaiement[]>([]);
  protected readonly conditions = signal<ConditionPaiement[]>([]);
  protected readonly conditionsActives = computed(() => this.conditions().filter((c) => c.actif));
  protected readonly documents = signal<ParametresDocuments | null>(null);
  private readonly controlesMoyens = new Map<string, FormControl<string | null>>();

  protected readonly cleCondition = (c: ConditionPaiement) => c.id ?? 0;
  protected readonly colonnes: ColonneListe<ConditionPaiement>[] = [
    { id: "libelle", libelle: "Libellé", valeur: (c) => c.libelle, masquable: false },
    { id: "delai", libelle: "Échéance", valeur: (c) => decrireCondition(c) },
    { id: "moyen", libelle: "Moyen", valeur: (c) => this.moyens().find((m) => m.code === c.moyen)?.libelle ?? null },
    { id: "actif", libelle: "Statut", type: "statut", valeur: (c) => (c.actif ? "Active" : "Inactive") },
  ];

  protected readonly aujourdHui = dateLocale(new Date());
  protected readonly edition = signal(false);
  private enCours: number | null = null;
  protected readonly form = new FormGroup({
    libelle: new FormControl("", { nonNullable: true, validators: [Validators.required] }),
    jours: new FormControl(30, { nonNullable: true, validators: [Validators.min(0), Validators.max(60)] }),
    mode: new FormControl<Mode>("jours", { nonNullable: true }),
    jourDuMois: new FormControl<number | null>(10),
    moyen: new FormControl("virement", { nonNullable: true }),
    actif: new FormControl(true, { nonNullable: true }),
  });
  protected readonly valeurs = toSignal(this.form.valueChanges, { initialValue: this.form.getRawValue() });
  protected readonly apercu = computed(() => {
    const v = { ...this.form.getRawValue(), ...this.valeurs() };
    return dateEcheance(this.aujourdHui, Number(v.jours) || 0, v.mode === "fin_de_mois", v.mode === "jour_du_mois" ? Number(v.jourDuMois) || null : null);
  });

  constructor() {
    void this.charger();
  }

  private async charger(): Promise<void> {
    if (!this.service.disponible) return;
    const [moyens, conditions, documents] = await Promise.all([
      this.service.listerMoyens(),
      this.service.listerConditions(),
      this.service.lireDocuments(),
    ]);
    for (const m of moyens) this.controleMoyen(m.code).setValue(m.compte);
    this.ecartMax.set(depuisUnites((await this.reglements.lireParametres()).ecartMax, DECIMALES.montant));
    this.moyens.set(moyens);
    this.conditions.set(conditions);
    this.documents.set(documents);
  }

  protected controleMoyen(code: string): FormControl<string | null> {
    let c = this.controlesMoyens.get(code);
    if (!c) {
      c = new FormControl<string | null>(null);
      this.controlesMoyens.set(code, c);
    }
    return c;
  }

  protected async enregistrerMoyen(m: MoyenPaiement): Promise<void> {
    try {
      await this.service.modifierMoyen(m.code, this.controleMoyen(m.code).value, m.actif);
      this.notifications.succes(`Moyen « ${m.libelle} » enregistré.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected nouvelle(): void {
    this.enCours = null;
    this.form.reset({ libelle: "", jours: 30, mode: "jours", jourDuMois: 10, moyen: "virement", actif: true });
    this.edition.set(true);
  }

  protected modifier(c: ConditionPaiement): void {
    this.enCours = c.id;
    this.form.reset({
      libelle: c.libelle,
      jours: c.jours,
      mode: c.finDeMois ? "fin_de_mois" : c.jourDuMois ? "jour_du_mois" : "jours",
      jourDuMois: c.jourDuMois ?? 10,
      moyen: c.moyen ?? "",
      actif: c.actif,
    });
    this.edition.set(true);
  }

  protected async enregistrerCondition(): Promise<void> {
    this.form.markAllAsTouched();
    effacerErreursServeur(this.form);
    if (this.form.invalid) return;
    const v = this.form.getRawValue();
    try {
      await this.service.enregistrerCondition({
        id: this.enCours,
        libelle: v.libelle,
        jours: Number(v.jours) || 0,
        finDeMois: v.mode === "fin_de_mois",
        jourDuMois: v.mode === "jour_du_mois" ? Number(v.jourDuMois) || null : null,
        moyen: v.moyen || null,
        actif: v.actif,
      });
      this.edition.set(false);
      this.notifications.succes(`Condition « ${v.libelle} » enregistrée.`);
      this.conditions.set(await this.service.listerConditions());
    } catch (e) {
      const erreur = versErreurApp(e);
      if (!appliquerErreurServeur(this.form, erreur)) this.notifications.erreur(erreur.message);
    }
  }

  protected async supprimer(c: ConditionPaiement): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: "Supprimer cette condition ?",
      message: `La condition « ${c.libelle} » sera supprimée.`,
      libelleConfirmer: "Supprimer",
      danger: true,
    });
    if (!ok || c.id === null) return;
    try {
      await this.service.supprimerCondition(c.id);
      this.conditions.set(await this.service.listerConditions());
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async enregistrerEcart(): Promise<void> {
    const ecartMax = versUnites(this.ecartMax(), DECIMALES.montant);
    if (ecartMax === null || ecartMax < 0) {
      this.notifications.erreur("Indiquez un montant en euros (ex. 1,00).");
      return;
    }
    try {
      const p = await this.reglements.enregistrerParametres({ ecartMax });
      this.ecartMax.set(depuisUnites(p.ecartMax, DECIMALES.montant));
      this.notifications.succes("Écart de règlement toléré enregistré.");
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async defaut(cle: "conditionClients" | "conditionFournisseurs", valeur: string): Promise<void> {
    const documents = this.documents();
    if (!documents) return;
    try {
      this.documents.set(await this.service.enregistrerDocuments({ ...documents, [cle]: Number(valeur) }));
      this.notifications.succes("Condition par défaut enregistrée.");
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
