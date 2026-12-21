import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { RouterLink } from "@angular/router";
import { getVersion } from "@tauri-apps/api/app";
import { isTauri } from "@tauri-apps/api/core";

import { NOM_APPLICATION, SLOGAN } from "../../core/application";
import { ConformiteService } from "../../core/conformite/conformite.service";
import { selonNombre } from "../../core/i18n/pluriel";
import { MiseAJourService } from "../../core/mise-a-jour/mise-a-jour.service";
import { afficherDansLeDossier, ouvrirLien } from "../../core/externe";
import { InfosBase, SauvegardeService, tailleLisible } from "../../core/sauvegarde.service";
import { IconComponent } from "../../shared/icon.component";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { NotificationService } from "../../shared/ui/notifications";
import { DateAppPipe } from "../../core/i18n/dates";

export const LIEN_GITHUB = "https://github.com/anvaya-france/anvaya";
export const LIEN_LICENCE_GPL = "https://www.gnu.org/licenses/gpl-3.0.html";
export const LIEN_LICENCE_REPO = "https://github.com/anvaya-france/anvaya/blob/main/LICENSE";
export const LIEN_OPENCONCERTO = "https://www.openconcerto.org";

/** Aide › Informations : identité, installation locale, licence GPL v3, marque et crédits. */
@Component({
  selector: "app-a-propos",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, RouterLink, IconComponent, PageHeaderComponent],
  templateUrl: "./a-propos.component.html",
})
export class AProposComponent {
  private readonly sauvegarde = inject(SauvegardeService);
  private readonly notifications = inject(NotificationService);
  private readonly conformite = inject(ConformiteService);
  protected readonly miseAJour = inject(MiseAJourService);
  protected readonly round = Math.round;

  protected readonly nomApplication = NOM_APPLICATION;
  protected readonly slogan = SLOGAN;
  protected readonly version = signal<string | null>(null);
  protected readonly infosBase = signal<InfosBase | null>(null);
  protected readonly dansTauri = isTauri();

  protected readonly ouvrir = ouvrirLien;
  protected readonly afficherDossier = afficherDansLeDossier;
  protected readonly tailleLisible = tailleLisible;

  protected readonly lienGithub = LIEN_GITHUB;
  protected readonly lienLicenceGpl = LIEN_LICENCE_GPL;
  protected readonly lienLicenceRepo = LIEN_LICENCE_REPO;
  protected readonly lienOpenConcerto = LIEN_OPENCONCERTO;

  protected readonly sousTitre = $localize`Identité, installation locale, licence libre et crédits de ${NOM_APPLICATION}:application:.`;
  protected readonly messageCheminCopie = $localize`Chemin de la base copié dans le presse-papiers.`;

  constructor() {
    if (isTauri()) {
      getVersion()
        .then((v) => this.version.set(v))
        .catch(() => undefined);
      this.sauvegarde
        .infos()
        .then((infos) => this.infosBase.set(infos))
        .catch(() => undefined);
    }
  }

  /** Copie `texte` et affiche `messageSucces` (une phrase entière, « … copié dans le presse-papiers. »). */
  protected async copierTexte(texte: string, messageSucces: string): Promise<void> {
    try {
      await navigator.clipboard.writeText(texte);
      this.notifications.succes(messageSucces);
    } catch {
      this.notifications.erreur($localize`Impossible de copier automatiquement dans le presse-papiers.`);
    }
  }

  protected async copierResumeTechnique(): Promise<void> {
    const infos = this.infosBase();
    const version = this.version();
    const nom = this.nomApplication;
    const taille = infos ? tailleLisible(infos.taille) : "";
    const lignes = [
      version
        ? $localize`:Résumé technique:Application : ${nom}:application: v${version}:version:`
        : $localize`:Résumé technique:Application : ${nom}:application: (développement)`,
      infos
        ? $localize`:Résumé technique:Base locale : schéma v${infos.versionSchema}:schema: (${taille}:taille:)`
        : $localize`:Résumé technique:Base locale : non détectée`,
      $localize`:Résumé technique:Licence : GNU GPL v3 (GPL-3.0-only)`,
      $localize`:Résumé technique:Plateforme : ${navigator.platform || "Windows"}:plateforme:`,
    ];
    // Journal scellé : son état (contrôle rapide), pour le support.
    try {
      const e = await this.conformite.etat();
      const n = e.rapport.enregistrements;
      const build = e.build;
      lignes.push(
        e.rapport.ok
          ? selonNombre(n, {
              one: $localize`:Résumé technique:Journal scellé : ${n}:nombre: enregistrement, intact (build ${build}:build:)`,
              other: $localize`:Résumé technique:Journal scellé : ${n}:nombre: enregistrements, intact (build ${build}:build:)`,
            })
          : selonNombre(n, {
              one: $localize`:Résumé technique:Journal scellé : ${n}:nombre: enregistrement, anomalies constatées (build ${build}:build:)`,
              other: $localize`:Résumé technique:Journal scellé : ${n}:nombre: enregistrements, anomalies constatées (build ${build}:build:)`,
            }),
      );
    } catch {
      // Hors de l'application de bureau : pas de journal.
    }
    await this.copierTexte(lignes.join("\n"), $localize`Résumé technique copié dans le presse-papiers.`);
  }
}
