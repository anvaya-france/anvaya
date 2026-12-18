import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { RouterLink } from "@angular/router";
import { getVersion } from "@tauri-apps/api/app";
import { isTauri } from "@tauri-apps/api/core";

import { NOM_APPLICATION, SLOGAN } from "../../core/application";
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

  protected async copierTexte(texte: string, libelle: string): Promise<void> {
    try {
      await navigator.clipboard.writeText(texte);
      this.notifications.succes(`${libelle} copié dans le presse-papiers.`);
    } catch {
      this.notifications.erreur("Impossible de copier automatiquement dans le presse-papiers.");
    }
  }

  protected async copierResumeTechnique(): Promise<void> {
    const infos = this.infosBase();
    const lignes = [
      `Application : ${this.nomApplication} ${this.version() ? `v${this.version()}` : "(développement)"}`,
      infos ? `Base locale : schéma v${infos.versionSchema} (${tailleLisible(infos.taille)})` : "Base locale : non détectée",
      `Licence : GNU GPL v3 (GPL-3.0-only)`,
      `Plateforme : ${navigator.platform || "Windows"}`,
    ];
    await this.copierTexte(lignes.join("\n"), "Résumé technique");
  }
}
