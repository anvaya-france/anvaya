import { ChangeDetectionStrategy, Component, effect, inject, input, signal } from "@angular/core";

import { versErreurApp } from "../../core/commande";
import { choisirFichierAEnregistrer, nomFichier } from "../../core/dialogues";
import { afficherDansLeDossier } from "../../core/externe";
import { FichierDocument, ImpressionService, LIBELLES_ORIGINE } from "../../core/impression/impression.service";
import { IconComponent } from "../icon.component";
import { NotificationService } from "../ui/notifications";
import { DateAppPipe } from "../../core/i18n/dates";
import { formaterNombre } from "../../core/i18n/nombres";

/** Versions archivées du PDF d'un document (émission, finalisation, envois, enregistrements). */
@Component({
  selector: "app-fichiers-document",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, IconComponent],
  template: `
    <div class="card overflow-hidden" data-fichiers>
      <table class="w-full text-sm">
        <thead>
          <tr class="border-b border-zinc-200 bg-zinc-50 text-left text-xs font-medium tracking-wide text-zinc-500 uppercase">
            <th class="w-20 px-4 py-2.5" i18n="Colonne, version d'un PDF">Version</th>
            <th class="px-4 py-2.5" i18n="Colonne, origine d'un PDF">Origine</th>
            <th class="px-4 py-2.5" i18n="Colonne">Fichier</th>
            <th class="w-44 px-4 py-2.5" i18n="Colonne">Date</th>
            <th class="w-24 px-4 py-2.5 text-right" i18n="Colonne, taille d'un fichier">Taille</th>
            <th class="w-36"></th>
          </tr>
        </thead>
        <tbody>
          @for (f of fichiers(); track f.id) {
            <tr class="border-b border-zinc-100" [attr.data-fichier]="f.version">
              <td class="px-4 py-2.5 font-medium text-zinc-900">v{{ f.version }}</td>
              <td class="px-4 py-2.5">
                {{ libelles[f.origine] }}
                @if (f.facturx) {
                  <span class="ml-1 rounded-full bg-sky-50 px-2 py-0.5 text-xs font-medium text-sky-800" i18n>Factur-X</span>
                }
              </td>
              <td class="px-4 py-2.5 text-zinc-600">{{ f.nomFichier }}</td>
              <td class="px-4 py-2.5 text-zinc-600">{{ f.creeLe | dateApp: "moyenneHeure" }}</td>
              <td class="px-4 py-2.5 text-right text-zinc-600 tabular-nums" i18n="Taille d'un fichier en kilo-octets">{{ ko(f.taille) // i18n(ph="taille") }} Ko</td>
              <td class="px-4 py-2 text-right">
                <button type="button" class="btn btn-secondary px-2.5 py-1 text-xs" [attr.data-fichier-enregistrer]="f.version" (click)="enregistrer(f)">
                  <app-icon name="download" class="size-3.5" />
                  <ng-container i18n>Enregistrer…</ng-container>
                </button>
              </td>
            </tr>
          } @empty {
            <tr>
              <td colspan="6" class="px-4 py-8 text-center text-zinc-500" i18n>
                Aucune version archivée. Le PDF est archivé à l'émission d'une facture ou d'un avoir, à la finalisation d'un devis, et à chaque enregistrement.
              </td>
            </tr>
          }
        </tbody>
      </table>
    </div>
  `,
})
export class FichiersDocumentComponent {
  private readonly service = inject(ImpressionService);
  private readonly notifications = inject(NotificationService);

  readonly documentId = input.required<number>();
  /** Change quand une version vient d'être archivée. */
  readonly version = input(0);

  protected readonly fichiers = signal<FichierDocument[]>([]);
  protected readonly libelles = LIBELLES_ORIGINE;
  protected readonly ko = (octets: number) => formaterNombre(Math.max(1, Math.round(octets / 1024)));

  constructor() {
    effect(() => {
      this.version();
      void this.charger(this.documentId());
    });
  }

  private async charger(id: number): Promise<void> {
    try {
      this.fichiers.set(await this.service.fichiers(id));
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async enregistrer(f: FichierDocument): Promise<void> {
    const nom = f.nomFichier.replace(/\.pdf$/i, "") + (f.origine === "emission" || f.origine === "reconstitution" ? ".pdf" : ` (v${f.version}).pdf`);
    const chemin = await choisirFichierAEnregistrer({ titre: $localize`Enregistrer cette version`, nomParDefaut: nom, filtres: [{ name: "PDF", extensions: ["pdf"] }] });
    if (!chemin) return;
    try {
      await this.service.enregistrerFichier(f.id, chemin);
      this.notifications.succes($localize`PDF enregistré : ${nomFichier(chemin)}:fichier:`, { libelle: $localize`:Bouton qui montre le fichier dans son dossier:Afficher`, executer: () => void afficherDansLeDossier(chemin) });
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
