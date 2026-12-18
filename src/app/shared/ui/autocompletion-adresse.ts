import { Overlay, OverlayRef } from "@angular/cdk/overlay";
import { ComponentPortal } from "@angular/cdk/portal";
import {
  ChangeDetectionStrategy,
  Component,
  ComponentRef,
  DestroyRef,
  Directive,
  ElementRef,
  inject,
  input,
  output,
  signal,
} from "@angular/core";
import { AbstractControl, FormGroup } from "@angular/forms";

import { AdressesFranceService, PropositionAdresse } from "../../core/adresses-france.service";

const DELAI_DEBOUNCE_MS = 280;

const LIBELLES_TYPE: Record<string, string> = {
  housenumber: $localize`:Type d'adresse proposée:N°`,
  street: $localize`:Type d'adresse proposée:Rue`,
  locality: $localize`:Type d'adresse proposée:Lieu-dit`,
  municipality: $localize`:Type d'adresse proposée:Commune`,
};

/** Panneau flottant affichant les propositions d'adresses françaises (Base Adresse Nationale). */
@Component({
  selector: "app-liste-propositions-adresse",
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <div
      class="max-h-72 overflow-y-auto rounded-lg border border-zinc-200 bg-white p-1 text-sm shadow-xl"
      role="listbox"
      aria-label="Propositions d'adresses"
      i18n-aria-label
      data-autocompletion="liste"
    >
      @for (p of propositions(); track p.libelle + p.codePostal; let i = $index) {
        <button
          type="button"
          role="option"
          [attr.aria-selected]="i === indexActif()"
          [attr.data-proposition]="i"
          class="flex w-full items-start justify-between gap-3 rounded-md px-2.5 py-2 text-left transition-colors"
          [class]="i === indexActif() ? 'bg-blue-50 text-zinc-950' : 'text-zinc-700 hover:bg-zinc-100'"
          (mousedown)="$event.preventDefault(); choisir.emit(p)"
          (mouseenter)="survol.emit(i)"
        >
          <span class="min-w-0 flex-1 leading-snug">
            <span class="block truncate font-medium text-zinc-900">
              {{ p.ligne1 || p.ville }}
            </span>
            <span class="block truncate text-xs text-zinc-500">
              {{ p.codePostal }} {{ p.ville }}@if (p.contexte) { · {{ p.contexte }} }
            </span>
          </span>
          @if (libelleType(p.typeAdresse); as badge) {
            <span class="mt-0.5 shrink-0 rounded bg-zinc-100 px-1.5 py-0.5 text-[10px] font-medium text-zinc-500">
              {{ badge }}
            </span>
          }
        </button>
      }
      <div class="mt-0.5 border-t border-zinc-100 px-2.5 pt-1.5 pb-1 text-[10.5px] text-zinc-400" i18n="Source des adresses, nom officiel à garder tel quel">
        Base Adresse Nationale · IGN
      </div>
    </div>
  `,
})
export class ListePropositionsAdresseComponent {
  readonly propositions = signal<PropositionAdresse[]>([]);
  readonly indexActif = signal(0);
  readonly choisir = output<PropositionAdresse>();
  readonly survol = output<number>();

  protected libelleType(type: string): string | null {
    return LIBELLES_TYPE[type] ?? null;
  }
}

export type ModeAutocompletionAdresse = "adresse" | "codePostal";

function estPaysFrance(valeur: unknown): boolean {
  if (typeof valeur !== "string") return true;
  const norm = valeur.trim().toLowerCase();
  return norm === "" || norm === "france" || norm === "fr";
}

/**
 * Directive d'autocomplétion des adresses de France (Géoplateforme IGN / BAN).
 *
 * Usage sur un champ existant (préserve `#id`, `<app-champ>` et tous les sélecteurs) :
 *
 *   <input id="adresseLigne1" class="input" formControlName="ligne1"
 *          appAutocompletionAdresse [groupeAdresse]="form.controls.adresse" />
 *
 *   <input id="codePostal" class="input" formControlName="codePostal"
 *          appAutocompletionAdresse="codePostal" [groupeAdresse]="form.controls.adresse" />
 */
@Directive({
  selector: "input[appAutocompletionAdresse]",
  host: {
    role: "combobox",
    "aria-autocomplete": "list",
    "[attr.aria-expanded]": "ouvert()",
    "(input)": "surSaisie()",
    "(keydown)": "surTouche($event)",
    "(blur)": "fermer()",
  },
})
export class AutocompletionAdresseDirective {
  readonly mode = input<ModeAutocompletionAdresse, ModeAutocompletionAdresse | "">("adresse", {
    alias: "appAutocompletionAdresse",
    transform: (v) => (v === "codePostal" ? "codePostal" : "adresse"),
  });

  /** FormGroup contenant `ligne1` (ou `adresseLigne1`), `codePostal`, `ville` et `pays`. */
  readonly groupeAdresse = input<FormGroup | null>(null);

  private readonly el = inject<ElementRef<HTMLInputElement>>(ElementRef);
  private readonly overlay = inject(Overlay);
  private readonly service = inject(AdressesFranceService);
  private readonly destroyRef = inject(DestroyRef);

  protected readonly ouvert = signal(false);
  private readonly propositions = signal<PropositionAdresse[]>([]);
  private readonly indexActif = signal(0);

  private overlayRef: OverlayRef | null = null;
  private panneauRef: ComponentRef<ListePropositionsAdresseComponent> | null = null;
  private timer: ReturnType<typeof setTimeout> | null = null;
  private sequence = 0;

  constructor() {
    this.destroyRef.onDestroy(() => {
      if (this.timer) clearTimeout(this.timer);
      this.detruireOverlay();
    });
  }

  protected surSaisie(): void {
    if (this.timer) clearTimeout(this.timer);
    const valeur = this.el.nativeElement.value.trim();

    if (!estPaysFrance(this.controle("pays")?.value)) {
      this.fermer();
      return;
    }

    const mode = this.mode();
    if (mode === "codePostal") {
      if (!/^\d{5}$/.test(valeur)) {
        this.fermer();
        return;
      }
    } else if (valeur.length < 3) {
      this.fermer();
      return;
    }

    const seq = ++this.sequence;
    this.timer = setTimeout(() => {
      void this.executerRecherche(valeur, mode, seq);
    }, DELAI_DEBOUNCE_MS);
  }

  protected surTouche(event: KeyboardEvent): void {
    if (!this.ouvert()) return;
    const items = this.propositions();
    if (items.length === 0) return;

    switch (event.key) {
      case "ArrowDown":
        event.preventDefault();
        this.definirIndex((this.indexActif() + 1) % items.length);
        break;
      case "ArrowUp":
        event.preventDefault();
        this.definirIndex((this.indexActif() - 1 + items.length) % items.length);
        break;
      case "Enter": {
        const choisie = items[this.indexActif()];
        if (choisie) {
          event.preventDefault();
          this.appliquer(choisie);
        }
        break;
      }
      case "Escape":
        event.preventDefault();
        this.fermer();
        break;
      case "Tab":
        this.fermer();
        break;
    }
  }

  protected fermer(): void {
    this.sequence++;
    if (this.timer) {
      clearTimeout(this.timer);
      this.timer = null;
    }
    this.ouvert.set(false);
    this.propositions.set([]);
    this.detruireOverlay();
  }

  private async executerRecherche(
    valeur: string,
    mode: ModeAutocompletionAdresse,
    seq: number,
  ): Promise<void> {
    const cpExistant = String(this.controle("codePostal")?.value ?? "").trim();
    const options =
      mode === "codePostal"
        ? { codePostal: valeur, typeFiltre: "municipality" as const }
        : /^\d{5}$/.test(cpExistant)
          ? { codePostal: cpExistant }
          : undefined;

    const resultats = await this.service.rechercher(valeur, options);
    if (seq !== this.sequence || document.activeElement !== this.el.nativeElement) {
      return;
    }
    if (resultats.length === 0) {
      this.fermer();
      return;
    }
    this.propositions.set(resultats);
    this.indexActif.set(0);
    this.afficherOverlay(resultats);
  }

  private afficherOverlay(resultats: PropositionAdresse[]): void {
    if (!this.overlayRef) {
      const positionStrategy = this.overlay
        .position()
        .flexibleConnectedTo(this.el)
        .withPositions([
          { originX: "start", originY: "bottom", overlayX: "start", overlayY: "top", offsetY: 4 },
          { originX: "start", originY: "top", overlayX: "start", overlayY: "bottom", offsetY: -4 },
        ])
        .withFlexibleDimensions(false)
        .withPush(true);

      this.overlayRef = this.overlay.create({
        positionStrategy,
        scrollStrategy: this.overlay.scrollStrategies.reposition(),
        width: Math.max(this.el.nativeElement.getBoundingClientRect().width, 260),
      });

      const portal = new ComponentPortal(ListePropositionsAdresseComponent);
      this.panneauRef = this.overlayRef.attach(portal);
      this.panneauRef.instance.choisir.subscribe((p) => this.appliquer(p));
      this.panneauRef.instance.survol.subscribe((i) => this.definirIndex(i));
    } else {
      this.overlayRef.updateSize({
        width: Math.max(this.el.nativeElement.getBoundingClientRect().width, 260),
      });
      this.overlayRef.updatePosition();
    }

    if (this.panneauRef) {
      this.panneauRef.instance.propositions.set(resultats);
      this.panneauRef.instance.indexActif.set(0);
    }
    this.ouvert.set(true);
  }

  private definirIndex(index: number): void {
    this.indexActif.set(index);
    this.panneauRef?.instance.indexActif.set(index);
  }

  private appliquer(p: PropositionAdresse): void {
    const mode = this.mode();
    const cLigne1 = this.controle("ligne1") ?? this.controle("adresseLigne1");
    const cCp = this.controle("codePostal");
    const cVille = this.controle("ville");
    const cPays = this.controle("pays");

    if (mode === "adresse" && cLigne1 && p.ligne1) {
      cLigne1.setValue(p.ligne1);
      cLigne1.markAsDirty();
    }
    if (cCp && p.codePostal) {
      cCp.setValue(p.codePostal);
      cCp.markAsDirty();
    }
    if (cVille && p.ville) {
      cVille.setValue(p.ville);
      cVille.markAsDirty();
    }
    if (cPays && !String(cPays.value ?? "").trim()) {
      // Valeur enregistrée (lue par src-tauri/src/commun/pays.rs), pas un texte affiché.
      cPays.setValue("France"); // i18n-ignorer
      cPays.markAsDirty();
    }

    cLigne1?.updateValueAndValidity();
    cCp?.updateValueAndValidity();
    cVille?.updateValueAndValidity();
    this.groupeAdresse()?.updateValueAndValidity();
    this.fermer();
  }

  private controle(nom: string): AbstractControl | null {
    return this.groupeAdresse()?.get(nom) ?? null;
  }

  private detruireOverlay(): void {
    if (this.overlayRef) {
      this.overlayRef.dispose();
      this.overlayRef = null;
      this.panneauRef = null;
    }
  }
}
