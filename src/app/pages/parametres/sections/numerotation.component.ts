import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";

import { versErreurApp } from "../../../core/commande";
import { LIBELLES_SEQUENCES, ORDRE_SEQUENCES, SEQUENCES_DE_CODES, Sequence } from "../../../core/parametres/parametres.model";
import { ParametresService } from "../../../core/parametres/parametres.service";
import { NotificationService } from "../../../shared/ui/notifications";

interface Ligne extends Sequence {
  libelle: string;
  /** Prochain numéro enregistré : on ne peut pas descendre en dessous. */
  minimum: number;
  apercu: string | null;
  erreur: string | null;
  modifiee: boolean;
}

/** Préférences › Numérotation : format et compteur de chaque type de document. */
@Component({
  selector: "app-param-numerotation",
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <div class="card mb-6 p-5 text-sm leading-relaxed text-zinc-600">
      <p class="font-medium text-zinc-900">Composer un format</p>
      <p class="mt-1">
        Texte libre et jetons : <code class="font-mono text-zinc-900">{{ '{' }}AAAA{{ '}' }}</code> année,
        <code class="font-mono text-zinc-900">{{ '{' }}AA{{ '}' }}</code> année sur 2 chiffres,
        <code class="font-mono text-zinc-900">{{ '{' }}MM{{ '}' }}</code> mois,
        <code class="font-mono text-zinc-900">{{ '{' }}N:5{{ '}' }}</code> compteur sur 5 chiffres.
        Exemple : <code class="font-mono text-zinc-900">F{{ '{' }}AAAA{{ '}' }}-{{ '{' }}N:5{{ '}' }}</code> → F2026-00001.
      </p>
      <p class="mt-1">
        Les numéros de facture et d'avoir doivent se suivre sans trou : un compteur ne peut qu'avancer.
      </p>
    </div>

    <div class="card overflow-x-auto">
      <table class="data-table">
        <thead>
          <tr>
            <th scope="col">Document</th>
            <th scope="col">Format</th>
            <th scope="col">Remise à zéro</th>
            <th scope="col">Prochain n°</th>
            <th scope="col">Aperçu</th>
            <th scope="col"><span class="sr-only">Actions</span></th>
          </tr>
        </thead>
        <tbody>
          @for (l of lignes(); track l.cle; let i = $index) {
            <tr [attr.data-sequence]="l.cle">
              <td class="font-medium text-zinc-900">{{ l.libelle }}</td>
              <td>
                <input
                  class="input w-44 font-mono"
                  [attr.aria-label]="'Format ' + l.libelle"
                  [value]="l.format"
                  (input)="modifier(i, { format: $any($event.target).value })"
                />
              </td>
              <td>
                <select
                  class="input w-auto"
                  [attr.aria-label]="'Remise à zéro ' + l.libelle"
                  [disabled]="codes.includes(l.cle)"
                  [title]="codes.includes(l.cle) ? aideCodes : ''"
                  (change)="modifier(i, { remiseAZero: $any($event.target).value })"
                >
                  <option value="jamais" [selected]="l.remiseAZero === 'jamais'">Jamais</option>
                  <option value="annuelle" [selected]="l.remiseAZero === 'annuelle'">Chaque année</option>
                  <option value="mensuelle" [selected]="l.remiseAZero === 'mensuelle'">Chaque mois</option>
                </select>
              </td>
              <td>
                <input
                  type="number"
                  class="input w-24"
                  [min]="l.minimum"
                  [attr.aria-label]="'Prochain numéro ' + l.libelle"
                  [value]="l.prochain"
                  (input)="modifier(i, { prochain: +$any($event.target).value })"
                />
              </td>
              <td class="font-mono text-zinc-900">
                @if (l.erreur) {
                  <span class="font-sans text-xs whitespace-normal text-rose-600" data-sequence-erreur>{{ l.erreur }}</span>
                } @else {
                  {{ l.apercu ?? "—" }}
                }
              </td>
              <td class="w-0 text-right">
                <button
                  type="button"
                  class="btn btn-secondary px-2.5 py-1.5 text-xs"
                  [disabled]="!l.modifiee"
                  (click)="enregistrer(i)"
                >
                  Enregistrer
                </button>
              </td>
            </tr>
          }
        </tbody>
      </table>
    </div>
  `,
})
export class NumerotationComponent {
  private readonly service = inject(ParametresService);
  private readonly notifications = inject(NotificationService);
  protected readonly lignes = signal<Ligne[]>([]);
  protected readonly codes = SEQUENCES_DE_CODES;
  protected readonly aideCodes = "Un code n'est jamais réattribué : il sert de compte auxiliaire.";
  private minuteurs = new Map<string, ReturnType<typeof setTimeout>>();

  constructor() {
    void this.charger();
  }

  private async charger(): Promise<void> {
    if (!this.service.disponible) return;
    const sequences = await this.service.listerSequences();
    const ordre = (cle: string) => (ORDRE_SEQUENCES.indexOf(cle) + 1 || 99);
    this.lignes.set(
      sequences
        .sort((a, b) => ordre(a.cle) - ordre(b.cle))
        .map((s) => ({ ...s, libelle: LIBELLES_SEQUENCES[s.cle] ?? s.cle, minimum: s.prochain, apercu: null, erreur: null, modifiee: false })),
    );
    this.lignes().forEach((_, i) => this.calculerApercu(i));
  }

  protected modifier(i: number, changement: Partial<Sequence>): void {
    this.lignes.update((liste) => liste.map((l, j) => (j === i ? { ...l, ...changement, modifiee: true } : l)));
    const cle = this.lignes()[i].cle;
    clearTimeout(this.minuteurs.get(cle));
    this.minuteurs.set(cle, setTimeout(() => this.calculerApercu(i), 250));
  }

  private async calculerApercu(i: number): Promise<void> {
    const l = this.lignes()[i];
    let apercu: string | null = null;
    let erreur: string | null = null;
    if (l.prochain < l.minimum) {
      erreur = `Le compteur ne peut pas descendre sous ${l.minimum}.`;
    } else {
      try {
        apercu = await this.service.apercuNumero(l.format, l.prochain);
      } catch (e) {
        erreur = versErreurApp(e).message;
      }
    }
    this.lignes.update((liste) => liste.map((x, j) => (j === i ? { ...x, apercu, erreur } : x)));
  }

  protected async enregistrer(i: number): Promise<void> {
    const l = this.lignes()[i];
    try {
      await this.service.modifierSequence(l);
      this.lignes.update((liste) => liste.map((x, j) => (j === i ? { ...x, minimum: x.prochain, modifiee: false } : x)));
      this.notifications.succes(`Numérotation des ${l.libelle.toLowerCase()} enregistrée.`);
    } catch (e) {
      const message = versErreurApp(e).message;
      this.lignes.update((liste) => liste.map((x, j) => (j === i ? { ...x, erreur: message } : x)));
    }
  }
}
