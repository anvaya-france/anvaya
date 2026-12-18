import { ChangeDetectionStrategy, Component, ElementRef, computed, inject, signal, viewChild } from "@angular/core";
import { RouterLink } from "@angular/router";
import { getVersion } from "@tauri-apps/api/app";
import { isTauri } from "@tauri-apps/api/core";

import { ClippyService } from "../../core/clippy/clippy.service";
import { ouvrirLien } from "../../core/externe";
import { SauvegardeService } from "../../core/sauvegarde.service";
import { ClippyAvatarComponent } from "../../shared/clippy/clippy-avatar.component";
import { IconComponent } from "../../shared/icon.component";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { NotificationService } from "../../shared/ui/notifications";
import {
  BESOINS_SUPPORT,
  BesoinSupport,
  CategorieSupport,
  EMAIL_SUPPORT,
  LIEN_DEPOT_GITHUB,
  LIEN_ISSUES_GITHUB,
  construireMessageSupport,
  formaterDiagnosticAnonyme,
} from "./support.logique";

/** Aide › Support : Clippy intégré, contact direct avec l'équipe et besoins d'accompagnement. */
@Component({
  selector: "app-support",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, IconComponent, PageHeaderComponent, ClippyAvatarComponent],
  templateUrl: "./support.component.html",
})
export class SupportComponent {
  private readonly clippy = inject(ClippyService);
  private readonly sauvegarde = inject(SauvegardeService);
  private readonly notifications = inject(NotificationService);
  private readonly champMessage = viewChild<ElementRef<HTMLTextAreaElement>>("champMessage");

  protected readonly besoins = BESOINS_SUPPORT;
  protected readonly emailSupport = EMAIL_SUPPORT;
  protected readonly lienIssues = LIEN_ISSUES_GITHUB;
  protected readonly lienDepot = LIEN_DEPOT_GITHUB;

  protected readonly categorie = signal<CategorieSupport>("depannage");
  protected readonly message = signal("");
  protected readonly joindreDiagnostic = signal(true);

  private readonly version = signal<string | null>(null);
  private readonly versionSchema = signal<number | null>(null);
  private readonly plateforme = typeof navigator !== "undefined" ? navigator.platform || "Windows" : "Windows";

  protected readonly diagnosticTexte = computed(() =>
    formaterDiagnosticAnonyme({
      version: this.version(),
      versionSchema: this.versionSchema(),
      plateforme: this.plateforme,
    }),
  );

  protected readonly demandePrete = computed(() =>
    construireMessageSupport({
      categorie: this.categorie(),
      message: this.message(),
      joindreDiagnostic: this.joindreDiagnostic(),
      diagnostic: {
        version: this.version(),
        versionSchema: this.versionSchema(),
        plateforme: this.plateforme,
      },
    }),
  );

  protected readonly ouvrir = ouvrirLien;

  constructor() {
    if (isTauri()) {
      getVersion()
        .then((v) => this.version.set(v))
        .catch(() => undefined);
      this.sauvegarde
        .infos()
        .then((infos) => this.versionSchema.set(infos.versionSchema))
        .catch(() => undefined);
    }
  }

  protected ouvrirClippy(): void {
    if (!this.clippy.ouvert()) {
      this.clippy.basculer();
    }
  }

  protected selectionnerBesoin(besoin: BesoinSupport): void {
    this.categorie.set(besoin.id);
    if (!this.message().trim()) {
      this.message.set(besoin.amorce);
    }
    const el = this.champMessage()?.nativeElement;
    if (el) {
      el.scrollIntoView({ behavior: "smooth", block: "center" });
      el.focus();
    }
  }

  protected changerCategorie(id: string): void {
    const trouve = BESOINS_SUPPORT.find((b) => b.id === id);
    if (trouve) this.categorie.set(trouve.id);
  }

  protected async ouvrirMessagerie(): Promise<void> {
    const { mailto } = this.demandePrete();
    try {
      await ouvrirLien(mailto);
      this.notifications.info(
        $localize`:« Copier le message » est le libellé d'un bouton de la page:Votre messagerie s'ouvre vers ${this.emailSupport}:email:. Si rien ne s'ouvre, utilisez « Copier le message ».`,
      );
    } catch {
      this.notifications.erreur(
        $localize`Impossible d'ouvrir votre messagerie automatiquement. Copiez le message et envoyez-le à ${this.emailSupport}:email:.`,
      );
    }
  }

  protected async copierMessage(): Promise<void> {
    const { sujet, corps } = this.demandePrete();
    const complet = $localize`:Message copié pour le support ; en-têtes d'e-mail, garder les retours à la ligne:À : ${this.emailSupport}:email:\nObjet : ${sujet}:objet:\n\n${corps}:corps:`;
    await this.copierTexte(complet, $localize`Message prêt à envoyer copié dans le presse-papiers.`);
  }

  protected async copierEmail(): Promise<void> {
    await this.copierTexte(this.emailSupport, $localize`Adresse email copiée dans le presse-papiers.`);
  }

  /** Copie `texte` ; `succes` : le message affiché quand c'est fait. */
  private async copierTexte(texte: string, succes: string): Promise<void> {
    try {
      await navigator.clipboard.writeText(texte);
      this.notifications.succes(succes);
    } catch {
      this.notifications.erreur($localize`Impossible de copier automatiquement dans le presse-papiers.`);
    }
  }
}
