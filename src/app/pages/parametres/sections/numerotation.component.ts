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

/** Message après l'enregistrement d'une numérotation : une phrase entière par type. */
const NUMEROTATION_ENREGISTREE: Record<string, string> = {
  devis: $localize`Numérotation des devis enregistrée.`,
  commande_client: $localize`Numérotation des commandes clients enregistrée.`,
  bon_livraison: $localize`Numérotation des bons de livraison enregistrée.`,
  facture: $localize`Numérotation des factures enregistrée.`,
  avoir: $localize`:avoir (document)|:Numérotation des avoirs enregistrée.`,
  reglement_client: $localize`:règlement client|:Numérotation des règlements clients enregistrée.`,
  remise_cheques: $localize`:remise bancaire|:Numérotation des remises de chèques enregistrée.`,
  remboursement_client: $localize`Numérotation des remboursements clients enregistrée.`,
  commande_fournisseur: $localize`Numérotation des commandes fournisseurs enregistrée.`,
  bon_reception: $localize`Numérotation des bons de réception enregistrée.`,
  demande_prix: $localize`Numérotation des demandes de prix enregistrée.`,
  facture_fournisseur: $localize`Numérotation des factures fournisseurs enregistrée.`,
  avoir_fournisseur: $localize`:avoir (document)|:Numérotation des avoirs fournisseurs enregistrée.`,
  paiement_fournisseur: $localize`Numérotation des paiements fournisseurs enregistrée.`,
  virement_sepa: $localize`Numérotation des virements SEPA enregistrée.`,
  relance: $localize`Numérotation des relances enregistrée.`,
  affaire: $localize`Numérotation des affaires enregistrée.`,
  client: $localize`Numérotation des codes clients enregistrée.`,
  fournisseur: $localize`Numérotation des codes fournisseurs enregistrée.`,
  article: $localize`Numérotation des codes articles enregistrée.`,
};

/** Préférences › Numérotation : format et compteur de chaque type de document. */
@Component({
  selector: "app-param-numerotation",
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <div class="card mb-6 p-5 text-sm leading-relaxed text-zinc-600">
      <p class="font-medium text-zinc-900" i18n>Composer un format</p>
      <!-- Les jetons ({AAAA}, {N:5}…) sont du code saisi : ils ne se traduisent pas. -->
      <p class="mt-1" i18n="Aide de la numérotation ; les jetons entre accolades et l'exemple restent tels quels">
        Texte libre et jetons : <code class="font-mono text-zinc-900">{{ jetons.annee // i18n(ph="jetonAnnee") }}</code> année,
        <code class="font-mono text-zinc-900">{{ jetons.anneeCourte // i18n(ph="jetonAnneeCourte") }}</code> année sur 2 chiffres,
        <code class="font-mono text-zinc-900">{{ jetons.mois // i18n(ph="jetonMois") }}</code> mois,
        <code class="font-mono text-zinc-900">{{ jetons.compteur // i18n(ph="jetonCompteur") }}</code> compteur sur 5 chiffres.
        Exemple : <code class="font-mono text-zinc-900">{{ jetons.exemple // i18n(ph="formatExemple") }}</code> → {{ jetons.apercu // i18n(ph="apercuExemple") }}.
      </p>
      <p class="mt-1" i18n="avoir (document)|">
        Les numéros de facture et d'avoir doivent se suivre sans trou : un compteur ne peut qu'avancer.
      </p>
    </div>

    <div class="card overflow-x-auto">
      <table class="data-table">
        <thead>
          <tr>
            <th scope="col" i18n="Colonne, type de document">Document</th>
            <th scope="col" i18n="Colonne, format de numérotation">Format</th>
            <th scope="col" i18n="Colonne, remise à zéro du compteur">Remise à zéro</th>
            <th scope="col" i18n="Colonne, prochain numéro">Prochain n°</th>
            <th scope="col" i18n="Colonne">Aperçu</th>
            <th scope="col"><span class="sr-only" i18n="Colonne">Actions</span></th>
          </tr>
        </thead>
        <tbody>
          @for (l of lignes(); track l.cle; let i = $index) {
            <tr [attr.data-sequence]="l.cle">
              <td class="font-medium text-zinc-900">{{ l.libelle }}</td>
              <td>
                <input
                  class="input w-44 font-mono"
                  [attr.aria-label]="textes.format(l.libelle)"
                  [value]="l.format"
                  (input)="modifier(i, { format: $any($event.target).value })"
                />
              </td>
              <td>
                <select
                  class="input w-auto"
                  [attr.aria-label]="textes.remiseAZero(l.libelle)"
                  [disabled]="codes.includes(l.cle)"
                  [title]="codes.includes(l.cle) ? aideCodes : ''"
                  (change)="modifier(i, { remiseAZero: $any($event.target).value })"
                >
                  <option value="jamais" [selected]="l.remiseAZero === 'jamais'" i18n="Remise à zéro du compteur">Jamais</option>
                  <option value="annuelle" [selected]="l.remiseAZero === 'annuelle'" i18n="Remise à zéro du compteur">Chaque année</option>
                  <option value="mensuelle" [selected]="l.remiseAZero === 'mensuelle'" i18n="Remise à zéro du compteur">Chaque mois</option>
                </select>
              </td>
              <td>
                <input
                  type="number"
                  class="input w-24"
                  [min]="l.minimum"
                  [attr.aria-label]="textes.prochain(l.libelle)"
                  [value]="l.prochain"
                  (input)="modifier(i, { prochain: +$any($event.target).value })"
                />
              </td>
              <td class="font-mono text-zinc-900">
                @if (l.erreur) {
                  <span class="font-sans text-xs whitespace-normal text-rose-600" data-sequence-erreur>{{ l.erreur }}</span>
                } @else {
                  {{ l.apercu ?? "-" }}
                }
              </td>
              <td class="w-0 text-right">
                <button
                  type="button"
                  class="btn btn-secondary px-2.5 py-1.5 text-xs"
                  [disabled]="!l.modifiee"
                  (click)="enregistrer(i)"
                  i18n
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
  protected readonly aideCodes = $localize`Un code n'est jamais réattribué : il sert de compte auxiliaire.`;
  /** Jetons du format de numérotation : du code saisi, jamais traduit. */
  protected readonly jetons = {
    annee: "{AAAA}",
    anneeCourte: "{AA}",
    mois: "{MM}",
    compteur: "{N:5}",
    exemple: "F{AAAA}-{N:5}",
    apercu: "F2026-00001",
  };
  protected readonly textes = {
    format: (document: string) => $localize`:Libellé accessible du champ:Format ${document}:document:`,
    remiseAZero: (document: string) => $localize`:Libellé accessible du champ:Remise à zéro ${document}:document:`,
    prochain: (document: string) => $localize`:Libellé accessible du champ:Prochain numéro ${document}:document:`,
  };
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
      erreur = $localize`Le compteur ne peut pas descendre sous ${l.minimum}:minimum:.`;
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
      this.notifications.succes(NUMEROTATION_ENREGISTREE[l.cle] ?? $localize`Numérotation « ${l.libelle}:document: » enregistrée.`);
    } catch (e) {
      const message = versErreurApp(e).message;
      this.lignes.update((liste) => liste.map((x, j) => (j === i ? { ...x, erreur: message } : x)));
    }
  }
}
