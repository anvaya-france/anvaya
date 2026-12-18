import { ChangeDetectionStrategy, Component, computed, effect, inject, input, signal } from "@angular/core";

import { versErreurApp } from "../../core/commande";
import { ChoixModele, CibleModele, ModeleResume, ModelesImpressionService, origineModele } from "../../core/impression/modeles-impression";

let suivant = 0;

/** Modèle d'impression d'un document, d'un client ou d'un fournisseur ; sur un document, le
 *  modèle qui s'imprimera et d'où il vient. */
@Component({
  selector: "app-choix-modele-impression",
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    @if (service.disponible) {
      <div [attr.data-choix-modele]="cible()">
        <label class="label" [for]="champ" i18n>Modèle d'impression</label>
        <select
          [id]="champ"
          class="input"
          data-choix-modele-select
          [disabled]="!!choix()?.fige || enCours()"
          [value]="choix()?.choisi ?? ''"
          (change)="choisir($any($event.target).value)"
        >
          @if (document()) {
            <option value="" i18n="accord avec « modèle »|Modèle d'impression choisi automatiquement">Automatique</option>
          } @else {
            <option value="" i18n>Selon le type de document</option>
          }
          @for (m of proposes(); track m.id) {
            <option [value]="m.id" [selected]="m.id === choix()?.choisi">{{ libelleModele(m) }}</option>
          }
        </select>
        @if (choix()?.effectif; as e) {
          <p class="mt-1 text-xs text-zinc-500" data-choix-modele="effectif" i18n>
            Modèle utilisé : <span class="font-medium text-zinc-700">{{ e.nom // i18n(ph="modele") }}</span> ({{ origine(e.source) // i18n(ph="origine") }})
          </p>
        }
        @if (choix()?.fige) {
          <p class="mt-1 text-xs text-zinc-500" i18n="Facture ou avoir émis">Émis : son PDF d'origine ne change plus.</p>
        }
        @if (erreur(); as e) {
          <p class="mt-1 text-xs text-rose-700" role="alert">{{ e }}</p>
        }
      </div>
    }
  `,
})
export class ChoixModeleImpressionComponent {
  protected readonly service = inject(ModelesImpressionService);

  readonly cible = input.required<CibleModele>();
  readonly id = input.required<number>();
  /** Type du document (pour « défaut des devis »). */
  readonly typeDocument = input<string | null>(null);

  protected readonly champ = `choix-modele-${++suivant}`;
  protected readonly modeles = signal<ModeleResume[]>([]);
  protected readonly choix = signal<ChoixModele | null>(null);
  protected readonly enCours = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly document = computed(() => this.cible() === "vente" || this.cible() === "achat");
  /** Les modèles proposés : les actifs, et celui déjà choisi s'il a été archivé depuis. */
  protected readonly proposes = computed(() => this.modeles().filter((m) => !m.archive || m.id === this.choix()?.choisi));

  constructor() {
    effect(() => {
      const cible = this.cible();
      const id = this.id();
      if (this.service.disponible) void this.charger(cible, id);
    });
  }

  private async charger(cible: CibleModele, id: number): Promise<void> {
    try {
      const [modeles, choix] = await Promise.all([this.service.lister(), this.service.lireChoix(cible, id)]);
      this.modeles.set(modeles);
      this.choix.set(choix);
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected libelleModele(m: ModeleResume): string {
    return m.archive ? $localize`:accord avec « modèle »|Modèle d'impression archivé:${m.nom}:modele: (archivé)` : m.nom;
  }

  protected origine(source: Parameters<typeof origineModele>[0]): string {
    return origineModele(source, this.typeDocument());
  }

  protected async choisir(valeur: string): Promise<void> {
    this.enCours.set(true);
    try {
      this.choix.set(await this.service.choisir(this.cible(), this.id(), valeur ? Number(valeur) : null));
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.enCours.set(false);
    }
  }
}
