import {
  ChangeDetectionStrategy,
  Component,
  computed,
  forwardRef,
  inject,
  input,
  signal,
} from "@angular/core";
import { AbstractControl, ControlValueAccessor, NG_VALIDATORS, NG_VALUE_ACCESSOR, ValidationErrors, Validator } from "@angular/forms";

import { ParametresService } from "../../core/parametres/parametres.service";

let compteur = 0;

/**
 * Champ « compte comptable » : saisie du numéro avec suggestions (numéro et libellé),
 * libellé du compte affiché à côté, compte inconnu ou désactivé signalé comme erreur.
 *
 *   <app-champ libelle="TVA collectée"><app-choix-compte formControlName="compteCollecte" /></app-champ>
 *
 * Les suggestions (plus de 800 comptes) ne sont construites que pendant la saisie.
 */
@Component({
  selector: "app-choix-compte",
  changeDetection: ChangeDetectionStrategy.OnPush,
  providers: [
    { provide: NG_VALUE_ACCESSOR, useExisting: forwardRef(() => ChoixCompteComponent), multi: true },
    { provide: NG_VALIDATORS, useExisting: forwardRef(() => ChoixCompteComponent), multi: true },
  ],
  host: { class: "block" },
  template: `
    <div class="flex items-center gap-3">
      <input
        class="input w-32 shrink-0 font-mono"
        inputmode="numeric"
        autocomplete="off"
        [attr.list]="saisie() ? idListe : null"
        [attr.aria-label]="libelleAccessible()"
        [attr.data-compte]="cle() || null"
        [placeholder]="placeholder()"
        [value]="valeur()"
        [disabled]="desactive()"
        (focus)="saisie.set(true)"
        (blur)="quitter()"
        (input)="changer($any($event.target).value)"
      />
      <span class="min-w-0 truncate text-sm" [class]="compte() ? 'text-zinc-600' : 'text-rose-600'">
        @if (compte(); as c) {
          {{ c.libelle }}
        } @else if (valeur()) {
          <ng-container i18n>Compte inconnu</ng-container>
        }
      </span>
    </div>
    @if (saisie()) {
      <datalist [id]="idListe">
        @for (c of comptesActifs(); track c.numero) {
          <option [value]="c.numero">{{ c.numero }} - {{ c.libelle }}</option>
        }
      </datalist>
    }
  `,
})
export class ChoixCompteComponent implements ControlValueAccessor, Validator {
  private readonly parametres = inject(ParametresService);

  /** Libellé pour les lecteurs d'écran (le champ est souvent dans un tableau). */
  readonly libelleAccessible = input($localize`Compte comptable`);
  /** Identifiant de test / d'accessibilité facultatif. */
  readonly cle = input<string>("");
  readonly placeholder = input($localize`N° de compte`);
  /** Racine imposée (ex. « 411 » pour un compte collectif client) : suggestions filtrées et contrôle. */
  readonly racine = input<string | null>(null);

  protected readonly idListe = `comptes-${++compteur}`;
  protected readonly valeur = signal("");
  protected readonly desactive = signal(false);
  protected readonly saisie = signal(false);

  protected readonly comptesActifs = computed(() => {
    const racine = this.racine();
    return this.parametres.comptes().filter((c) => c.actif && (!racine || c.numero.startsWith(racine)));
  });
  protected readonly compte = computed(() => this.comptesActifs().find((c) => c.numero === this.valeur().trim()));

  private surChangement: (v: string | null) => void = () => {};
  private surToucher: () => void = () => {};
  private surValidation: () => void = () => {};

  constructor() {
    if (this.parametres.disponible && this.parametres.comptes().length === 0) {
      void this.parametres.chargerComptes().then(() => this.surValidation());
    }
  }

  protected changer(v: string): void {
    this.valeur.set(v);
    this.surChangement(v.trim() || null);
  }

  protected quitter(): void {
    this.saisie.set(false);
    this.surToucher();
  }

  writeValue(v: string | null): void {
    this.valeur.set(v ?? "");
  }
  registerOnChange(fn: (v: string | null) => void): void {
    this.surChangement = fn;
  }
  registerOnTouched(fn: () => void): void {
    this.surToucher = fn;
  }
  setDisabledState(desactive: boolean): void {
    this.desactive.set(desactive);
  }

  validate(controle: AbstractControl): ValidationErrors | null {
    const numero = String(controle.value ?? "").trim();
    // Tant que le plan comptable n'est pas chargé, on ne conclut pas.
    if (!numero) return null;
    const racine = this.racine();
    if (racine && !numero.startsWith(racine)) return { compte: $localize`Le compte doit commencer par ${racine}:racine:.` };
    if (this.parametres.comptes().length === 0) return null;
    return this.comptesActifs().some((c) => c.numero === numero)
      ? null
      : { compte: $localize`Le compte ${numero}:numero: n'existe pas ou est désactivé.` };
  }
  registerOnValidatorChange(fn: () => void): void {
    this.surValidation = fn;
  }
}
