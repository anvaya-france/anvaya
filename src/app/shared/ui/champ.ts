import {
  ChangeDetectionStrategy,
  Component,
  DestroyRef,
  ElementRef,
  computed,
  contentChild,
  effect,
  inject,
  input,
  signal,
} from "@angular/core";
import { AbstractControl, NgControl } from "@angular/forms";
import { Subscription, merge } from "rxjs";

import { messageErreur } from "./erreurs";

let compteur = 0;

/**
 * Champ de formulaire : libellé, aide et message d'erreur autour d'un contrôle projeté.
 *
 *   <app-champ libelle="SIRET" aide="14 chiffres" requis>
 *     <input id="siret" class="input" formControlName="siret" />
 *   </app-champ>
 *
 * L'erreur s'affiche quand le contrôle est invalide et touché (`markAllAsTouched` à
 * l'envoi). Le composant écoute `control.events`, ce qui suffit en mode zoneless/OnPush,
 * et pose `aria-invalid` / `aria-describedby` sur l'élément projeté.
 * Une aide riche peut être projetée avec l'attribut `aide` : `<p aide class="champ-aide">…</p>`.
 */
@Component({
  selector: "app-champ",
  changeDetection: ChangeDetectionStrategy.OnPush,
  host: { class: "block" },
  template: `
    @if (libelle()) {
      <label class="label" [class.requis]="requis()" [attr.for]="idControle()">{{ libelle() }}</label>
    }
    <ng-content />
    @if (message(); as m) {
      <p class="champ-erreur" [id]="idMessage">{{ m }}</p>
    } @else {
      <ng-content select="[aide]" />
      @if (aide()) {
        <p class="champ-aide" [id]="idMessage">{{ aide() }}</p>
      }
    }
  `,
})
export class ChampComponent {
  readonly libelle = input<string>();
  readonly aide = input<string | null>();
  readonly requis = input(false, { transform: (v: boolean | "") => v === "" || v });
  /** Contrôle supplémentaire dont les erreurs s'affichent aussi (ex. validateur de groupe). */
  readonly controleSupplementaire = input<AbstractControl | null>(null);
  /** Messages remplaçant ceux par défaut, par clé d'erreur. */
  readonly messages = input<Record<string, string>>({});

  private readonly ngControl = contentChild(NgControl);
  private readonly element = contentChild(NgControl, { read: ElementRef });

  protected readonly idMessage = `champ-message-${++compteur}`;
  /** Incrémenté à chaque changement d'état des contrôles suivis. */
  private readonly version = signal(0);

  protected readonly idControle = computed(() => this.element()?.nativeElement.id || null);

  protected readonly message = computed(() => {
    this.version();
    for (const c of this.controles()) {
      if (c.enabled && c.invalid && c.touched) return messageErreur(c.errors, this.messages());
    }
    return null;
  });

  private readonly controles = computed(() =>
    [this.ngControl()?.control, this.controleSupplementaire()].filter(
      (c): c is AbstractControl => !!c,
    ),
  );

  constructor() {
    let abonnement: Subscription | undefined;
    effect(() => {
      abonnement?.unsubscribe();
      const controles = this.controles();
      abonnement = merge(...controles.map((c) => c.events)).subscribe(() =>
        this.version.update((v) => v + 1),
      );
      this.version.update((v) => v + 1);
    });
    inject(DestroyRef).onDestroy(() => abonnement?.unsubscribe());

    // Accessibilité : l'élément projeté signale son état d'erreur et son message.
    effect(() => {
      const el = this.element()?.nativeElement as HTMLElement | undefined;
      if (!el) return;
      const enErreur = !!this.message();
      if (enErreur) el.setAttribute("aria-invalid", "true");
      else el.removeAttribute("aria-invalid");
      if (enErreur || this.aide()) el.setAttribute("aria-describedby", this.idMessage);
      else el.removeAttribute("aria-describedby");
    });
  }
}
