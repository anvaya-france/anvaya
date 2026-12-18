import { ChangeDetectionStrategy, Component, computed, forwardRef, inject, input, signal } from "@angular/core";
import { ControlValueAccessor, NG_VALUE_ACCESSOR } from "@angular/forms";

import { ClientResume } from "../../core/clients/client.model";
import { ClientsService } from "../../core/clients/clients.service";
import { correspond } from "../../core/utils";
import { localeCourante } from "../../core/i18n/langue";

/** Clients correspondant à une saisie (nom, code, ville, contact), non archivés. */
export function filtrerClients(clients: readonly ClientResume[], saisie: string, limite = 8): ClientResume[] {
  const q = saisie.trim();
  return clients
    .filter((c) => !c.archive && correspond(q, c.nomAffiche, c.code, c.ville, c.contactPrincipal))
    .sort((a, b) => a.nomAffiche.localeCompare(b.nomAffiche, localeCourante()))
    .slice(0, limite);
}

/**
 * Champ « client » avec saisie semi-automatique ; sa valeur est l'identifiant du client.
 *   <app-choix-client formControlName="clientId" />
 */
@Component({
  selector: "app-choix-client",
  changeDetection: ChangeDetectionStrategy.OnPush,
  providers: [{ provide: NG_VALUE_ACCESSOR, useExisting: forwardRef(() => ChoixClientComponent), multi: true }],
  host: { class: "relative block" },
  template: `
    <input
      class="input"
      role="combobox"
      autocomplete="off"
      [id]="idChamp()"
      [attr.aria-expanded]="ouvert() && resultats().length > 0"
      aria-controls="liste-clients"
      placeholder="Nom, code ou ville du client…"
      i18n-placeholder
      data-choix-client
      [value]="texte()"
      [disabled]="desactive()"
      (input)="saisir($any($event.target).value)"
      (focus)="ouvert.set(true)"
      (blur)="quitter()"
      (keydown)="clavier($event)"
    />
    @if (ouvert() && resultats().length) {
      <ul id="liste-clients" role="listbox" class="absolute z-20 mt-1 max-h-72 w-full overflow-auto rounded-lg border border-zinc-200 bg-white py-1 shadow-lg">
        @for (c of resultats(); track c.id; let i = $index) {
          <li
            role="option"
            class="flex cursor-pointer items-baseline gap-2 px-3 py-1.5 text-sm"
            [class]="i === actif() ? 'bg-brand-50' : 'hover:bg-zinc-50'"
            [attr.aria-selected]="i === actif()"
            [attr.data-option-client]="c.nomAffiche"
            (mousedown)="$event.preventDefault(); choisir(c)"
          >
            <span class="font-medium text-zinc-900">{{ c.nomAffiche }}</span>
            <span class="font-mono text-xs text-zinc-500">{{ c.code }}</span>
            @if (c.ville) {
              <span class="text-xs text-zinc-400">{{ c.ville }}</span>
            }
            @if (c.bloque) {
              <span class="ml-auto rounded-full bg-rose-100 px-2 py-0.5 text-xs font-medium text-rose-700" i18n="accord avec « client »|Client bloqué">Bloqué</span>
            }
          </li>
        }
      </ul>
    }
  `,
})
export class ChoixClientComponent implements ControlValueAccessor {
  private readonly service = inject(ClientsService);
  readonly idChamp = input("clientId");

  private readonly valeur = signal<number | null>(null);
  protected readonly saisie = signal<string | null>(null);
  protected readonly ouvert = signal(false);
  protected readonly actif = signal(0);
  protected readonly desactive = signal(false);

  private readonly client = computed(() => this.service.clients().find((c) => c.id === this.valeur()) ?? null);
  protected readonly texte = computed(() => this.saisie() ?? (this.client() ? `${this.client()!.nomAffiche} (${this.client()!.code})` : ""));
  protected readonly resultats = computed(() => filtrerClients(this.service.clients(), this.saisie() ?? ""));

  private surChangement: (v: number | null) => void = () => {};
  private surToucher: () => void = () => {};

  protected saisir(texte: string): void {
    this.saisie.set(texte);
    this.actif.set(0);
    this.ouvert.set(true);
  }

  protected choisir(c: ClientResume): void {
    this.saisie.set(null);
    this.ouvert.set(false);
    if (c.id !== this.valeur()) {
      this.valeur.set(c.id);
      this.surChangement(c.id);
    }
  }

  protected quitter(): void {
    this.ouvert.set(false);
    // Saisie abandonnée : on réaffiche le client choisi.
    this.saisie.set(null);
    this.surToucher();
  }

  protected clavier(e: KeyboardEvent): void {
    const n = this.resultats().length;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      this.ouvert.set(true);
      if (n) this.actif.set((this.actif() + (e.key === "ArrowDown" ? 1 : n - 1)) % n);
    } else if (e.key === "Enter" && this.ouvert() && n) {
      e.preventDefault();
      this.choisir(this.resultats()[this.actif()]);
    } else if (e.key === "Escape") {
      this.ouvert.set(false);
    }
  }

  writeValue(v: number | null): void {
    this.valeur.set(v ?? null);
    this.saisie.set(null);
  }
  registerOnChange(fn: (v: number | null) => void): void {
    this.surChangement = fn;
  }
  registerOnTouched(fn: () => void): void {
    this.surToucher = fn;
  }
  setDisabledState(desactive: boolean): void {
    this.desactive.set(desactive);
  }
}
