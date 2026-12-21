import { ChangeDetectionStrategy, Component, computed, ElementRef, forwardRef, inject, input, signal, viewChild } from "@angular/core";
import { AbstractControl, ControlValueAccessor, NG_VALIDATORS, NG_VALUE_ACCESSOR, ValidationErrors, Validator } from "@angular/forms";

import { codePays, nomPays, paysConnu, rechercherPays } from "../../core/pays/pays";

let compteur = 0;

/**
 * Choix d'un pays parmi tous les pays, par un champ de recherche à sélection unique (combobox
 * ARIA) : la valeur est le code ISO (« RO »), l'écran montre le nom dans la langue de
 * l'interface. On tape « roum », « Romania » ou « ro », puis Entrée ou un clic.
 *
 *   <app-champ libelle="Pays" requis><app-choix-pays formControlName="pays" idChamp="pays" /></app-champ>
 *
 * Une valeur qui n'est pas un code connu (adresse saisie avant les codes) est affichée telle
 * quelle et signalée en erreur, pour qu'on la choisisse dans la liste.
 */
@Component({
  selector: "app-choix-pays",
  changeDetection: ChangeDetectionStrategy.OnPush,
  providers: [
    { provide: NG_VALUE_ACCESSOR, useExisting: forwardRef(() => ChoixPaysComponent), multi: true },
    { provide: NG_VALIDATORS, useExisting: forwardRef(() => ChoixPaysComponent), multi: true },
  ],
  host: { class: "relative block" },
  template: `
    <input
      #champ
      class="input"
      role="combobox"
      autocomplete="off"
      spellcheck="false"
      aria-autocomplete="list"
      [attr.id]="idChamp() || null"
      [attr.aria-label]="libelleAccessible()"
      [attr.aria-expanded]="ouvert()"
      [attr.aria-controls]="idListe"
      [attr.aria-activedescendant]="ouvert() && propositions().length ? idOption(indexActif()) : null"
      [attr.data-pays]="valeur() || null"
      [placeholder]="placeholder()"
      [value]="affiche()"
      [disabled]="desactive()"
      (focus)="entrer()"
      (click)="ouvrir()"
      (input)="taper($any($event.target).value)"
      (keydown)="touche($event)"
      (blur)="quitter()"
    />
    @if (ouvert()) {
      <ul
        class="absolute z-30 mt-1 max-h-72 w-full overflow-y-auto rounded-lg border border-zinc-200 bg-white p-1 text-sm shadow-xl"
        role="listbox"
        [id]="idListe"
        [attr.aria-label]="libelleAccessible()"
      >
        @for (p of propositions(); track p.code; let i = $index) {
          <li
            role="option"
            class="flex cursor-pointer items-center justify-between gap-3 rounded-md px-2.5 py-1.5"
            [class]="i === indexActif() ? 'bg-blue-50 text-zinc-950' : 'text-zinc-700 hover:bg-zinc-100'"
            [id]="idOption(i)"
            [attr.aria-selected]="p.code === valeur()"
            [attr.data-pays]="p.code"
            (mousedown)="$event.preventDefault(); choisir(p.code)"
            (mouseenter)="indexActif.set(i)"
          >
            <span class="truncate">{{ p.nom }}</span>
            <span class="shrink-0 font-mono text-[11px] text-zinc-400">{{ p.code }}</span>
          </li>
        } @empty {
          <li class="px-2.5 py-1.5 text-zinc-500" i18n>Aucun pays ne correspond.</li>
        }
      </ul>
    }
  `,
})
export class ChoixPaysComponent implements ControlValueAccessor, Validator {
  /** Identifiant posé sur le champ de saisie (libellé `for`, tests). */
  readonly idChamp = input<string>("");
  readonly libelleAccessible = input($localize`Pays`);
  readonly placeholder = input($localize`Rechercher un pays…`);

  private readonly champ = viewChild.required<ElementRef<HTMLInputElement>>("champ");
  protected readonly idListe = `pays-${++compteur}`;
  /** Code enregistré (ou texte non reconnu d'une ancienne adresse). */
  protected readonly valeur = signal("");
  /** Texte tapé ; `null` hors saisie (le champ montre alors le nom du pays choisi). */
  private readonly saisie = signal<string | null>(null);
  protected readonly ouvert = signal(false);
  protected readonly indexActif = signal(0);
  protected readonly desactive = signal(false);

  protected readonly affiche = computed(() => this.saisie() ?? nomPays(this.valeur()));
  protected readonly propositions = computed(() => rechercherPays(this.saisie() ?? ""));

  private surChangement: (v: string) => void = () => {};
  private surToucher: () => void = () => {};

  protected idOption(i: number): string {
    return `${this.idListe}-${i}`;
  }

  protected entrer(): void {
    // Tout le nom est sélectionné : la première touche le remplace par la recherche.
    queueMicrotask(() => this.champ().nativeElement.select());
  }

  protected ouvrir(): void {
    if (this.desactive()) return;
    if (!this.ouvert()) {
      const i = this.propositions().findIndex((p) => p.code === this.valeur());
      this.indexActif.set(Math.max(0, i));
      this.ouvert.set(true);
      this.defiler();
    }
  }

  protected taper(texte: string): void {
    this.saisie.set(texte);
    this.indexActif.set(0);
    this.ouvert.set(true);
  }

  protected touche(e: KeyboardEvent): void {
    const n = this.propositions().length;
    switch (e.key) {
      case "ArrowDown":
      case "ArrowUp":
        e.preventDefault();
        if (!this.ouvert()) return this.ouvrir();
        if (n) this.indexActif.update((i) => (i + (e.key === "ArrowDown" ? 1 : n - 1)) % n);
        this.defiler();
        return;
      case "Enter":
        if (this.ouvert()) {
          e.preventDefault(); // pas d'envoi du formulaire
          const p = this.propositions()[this.indexActif()];
          if (p) this.choisir(p.code);
        }
        return;
      case "Escape":
        if (this.ouvert()) {
          e.preventDefault();
          e.stopPropagation(); // ne ferme pas un dialogue parent
          this.saisie.set(null);
          this.ouvert.set(false);
        }
        return;
    }
  }

  /** En quittant le champ : un nom ou un code tapé en entier, ou une seule proposition, est choisi. */
  protected quitter(): void {
    const tape = this.saisie();
    if (tape !== null && tape.trim()) {
      const code = codePays(tape) ?? (this.propositions().length === 1 ? this.propositions()[0].code : null);
      if (code) this.choisir(code);
    }
    this.saisie.set(null);
    this.ouvert.set(false);
    this.surToucher();
  }

  protected choisir(code: string): void {
    this.saisie.set(null);
    this.ouvert.set(false);
    if (code !== this.valeur()) {
      this.valeur.set(code);
      this.surChangement(code);
    }
  }

  private defiler(): void {
    // `scrollIntoView` manque dans certains environnements de test (jsdom).
    queueMicrotask(() => document.getElementById(this.idOption(this.indexActif()))?.scrollIntoView?.({ block: "nearest" }));
  }

  writeValue(v: string | null): void {
    this.valeur.set((v ?? "").trim());
    this.saisie.set(null);
  }
  registerOnChange(fn: (v: string) => void): void {
    this.surChangement = fn;
  }
  registerOnTouched(fn: () => void): void {
    this.surToucher = fn;
  }
  setDisabledState(desactive: boolean): void {
    this.desactive.set(desactive);
  }

  validate(c: AbstractControl): ValidationErrors | null {
    const v = String(c.value ?? "").trim();
    if (!v || paysConnu(v)) return null;
    return { pays: $localize`Pays non reconnu : « ${v}:pays: ». Choisissez-le dans la liste.` };
  }
}
