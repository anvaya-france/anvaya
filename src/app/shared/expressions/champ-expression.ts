import {
  ChangeDetectionStrategy,
  Component,
  DestroyRef,
  computed,
  forwardRef,
  inject,
  input,
  output,
  signal,
} from "@angular/core";
import { AbstractControl, ControlValueAccessor, NG_VALIDATORS, NG_VALUE_ACCESSOR, ValidationErrors, Validator } from "@angular/forms";

import { versErreurApp } from "../../core/commande";
import { decouperErreur, LIBELLES_TYPE, UsageExpression, VerificationExpression } from "../../core/expressions/expression.model";
import { ExpressionService } from "../../core/expressions/expression.service";

/** Délai après la dernière frappe avant de contrôler la formule. */
const DELAI_CONTROLE = 300;

/**
 * Champ « formule » (langage de docs/expressions.md) : contrôlée par Rust pendant la saisie,
 * résultat attendu et partie fautive affichés sous le champ.
 *
 *   <app-champ libelle="Formule"><app-champ-expression formControlName="formule" usage="formule_grille" /></app-champ>
 *
 * Une formule refusée rend le champ invalide ; un champ vide est valide (formule facultative).
 */
@Component({
  selector: "app-champ-expression",
  changeDetection: ChangeDetectionStrategy.OnPush,
  providers: [
    { provide: NG_VALUE_ACCESSOR, useExisting: forwardRef(() => ChampExpressionComponent), multi: true },
    { provide: NG_VALIDATORS, useExisting: forwardRef(() => ChampExpressionComponent), multi: true },
  ],
  host: { class: "block" },
  template: `
    <textarea
      class="input font-mono text-sm"
      [rows]="lignes()"
      spellcheck="false"
      autocomplete="off"
      autocapitalize="off"
      [attr.aria-label]="libelleAccessible()"
      [attr.aria-invalid]="erreur() ? true : null"
      [attr.data-expression]="'saisie'"
      [attr.data-cle]="cle() || null"
      [placeholder]="placeholder()"
      [value]="texte()"
      [disabled]="desactive()"
      (input)="changer($any($event.target).value)"
      (blur)="surToucher()"
    ></textarea>
    @if (service.disponible && texte().trim()) {
      <div class="mt-1 text-sm" data-expression="etat" aria-live="polite">
        @if (erreur(); as e) {
          <p class="text-rose-700" data-expression="erreur">{{ e.message }}</p>
          <!-- Sur une seule ligne : en pre-wrap, l'indentation du gabarit s'afficherait. -->
          <p class="mt-1 whitespace-pre-wrap break-all rounded bg-zinc-50 px-2 py-1 font-mono text-xs text-zinc-700">{{ e.avant }}<span class="rounded-sm bg-rose-100 text-rose-800 underline decoration-rose-600 decoration-wavy" data-expression="souligne">{{ e.faute }}</span>{{ e.apres }}</p>
        } @else if (verification()?.valide && verification()?.typeResultat) {
          <p class="text-emerald-700" data-expression="valide" i18n="Sous un champ formule ; le type est nombre, texte, oui/non…">✓ Formule correcte · résultat : {{ typeAffiche() // i18n(ph="type") }}</p>
        } @else if (enCours()) {
          <p class="text-zinc-500" i18n="Contrôle d'une formule en cours">Vérification…</p>
        }
      </div>
    }
  `,
})
export class ChampExpressionComponent implements ControlValueAccessor, Validator {
  protected readonly service = inject(ExpressionService);

  /** Ce que la formule doit donner. */
  readonly usage = input.required<UsageExpression>();
  /** Modèle de configuration : ses sous-produits peuvent être nommés. */
  readonly modeleId = input<number | null>(null);
  /** Tout code bien formé est accepté (essai d'une formule). */
  readonly ouvert = input(false);
  /** Règle de validation des devis : ligne.… et document.… permis (étape C7b). */
  readonly validation = input(false);
  /** Règle « ajuster le prix » du configurateur : montant.… permis (étape U3). */
  readonly montants = input(false);
  readonly lignes = input(2);
  readonly placeholder = input("");
  readonly libelleAccessible = input($localize`:Nom accessible d'un champ formule:Formule`);
  /** Identifiant de test facultatif. */
  readonly cle = input("");
  /** Chaque contrôle terminé (références utilisées, type du résultat). */
  readonly verifiee = output<VerificationExpression>();

  protected readonly texte = signal("");
  protected readonly desactive = signal(false);
  protected readonly enCours = signal(false);
  protected readonly verification = signal<VerificationExpression | null>(null);
  /** Texte auquel correspond `verification` (une réponse arrivée trop tard est ignorée). */
  private verifie = "";
  private minuteur: ReturnType<typeof setTimeout> | null = null;

  protected readonly erreur = computed(() => {
    const v = this.verification();
    if (!v?.erreur || this.verifie !== this.texte()) return null;
    return { message: v.erreur.message, ...decouperErreur(this.texte(), v.erreur.debut, v.erreur.fin) };
  });
  protected readonly typeAffiche = computed(() => {
    const t = this.verification()?.typeResultat;
    return t ? LIBELLES_TYPE[t] : "";
  });

  private surChangement: (v: string | null) => void = () => {};
  protected surToucher: () => void = () => {};
  private surValidation: () => void = () => {};

  constructor() {
    inject(DestroyRef).onDestroy(() => this.minuteur && clearTimeout(this.minuteur));
  }

  protected changer(v: string): void {
    this.texte.set(v);
    this.surChangement(v.trim() ? v : null);
    this.planifier();
  }

  private planifier(): void {
    if (this.minuteur) clearTimeout(this.minuteur);
    if (!this.service.disponible) return;
    this.enCours.set(true);
    this.minuteur = setTimeout(() => void this.controler(), DELAI_CONTROLE);
  }

  private async controler(): Promise<void> {
    const texte = this.texte();
    try {
      const v = await this.service.verifier(texte, this.usage(), {
        modeleId: this.modeleId(),
        ouvert: this.ouvert(),
        validation: this.validation(),
        montants: this.montants(),
      });
      if (texte !== this.texte()) return; // saisie modifiée entre-temps
      this.verifie = texte;
      this.verification.set(v);
      this.verifiee.emit(v);
    } catch (e) {
      this.verifie = texte;
      this.verification.set({ valide: false, typeResultat: null, references: [], erreur: { debut: 0, fin: 0, message: versErreurApp(e).message } });
    } finally {
      if (texte === this.texte()) this.enCours.set(false);
      this.surValidation();
    }
  }

  writeValue(v: string | null): void {
    this.texte.set(v ?? "");
    this.verification.set(null);
    if ((v ?? "").trim()) this.planifier();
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
    const valeur = String(controle.value ?? "");
    const v = this.verification();
    // Tant que la formule n'est pas contrôlée, on ne conclut pas (Rust contrôle aussi à l'enregistrement).
    if (!valeur.trim() || !v || this.verifie !== valeur || v.valide) return null;
    return { expression: v.erreur?.message ?? $localize`Formule invalide.` };
  }
  registerOnValidatorChange(fn: () => void): void {
    this.surValidation = fn;
  }
}
