import {
  ChangeDetectionStrategy,
  Component,
  ElementRef,
  computed,
  effect,
  inject,
  signal,
  viewChild,
} from "@angular/core";
import { takeUntilDestroyed } from "@angular/core/rxjs-interop";
import { NavigationEnd, Router, RouterLink, RouterOutlet } from "@angular/router";
import { isTauri } from "@tauri-apps/api/core";

import { ConformiteService } from "../core/conformite/conformite.service";
import { ParametresService } from "../core/parametres/parametres.service";
import { SocietesService } from "../core/societes/societes.service";
import { SauvegardeService } from "../core/sauvegarde.service";
import { NotificationService } from "../shared/ui/notifications";
import { MiseAJourService } from "../core/mise-a-jour/mise-a-jour.service";
import { ConfirmationService } from "../shared/ui/confirmation";
import { PagesAffichees } from "../shared/ui/garde-modifications";
import { filter } from "rxjs";

import { ClippyOverlayComponent } from "../shared/clippy/clippy-overlay.component";
import { ClippyWidgetComponent } from "../shared/clippy/clippy-widget.component";
import { SidebarComponent } from "./sidebar.component";
import { TopbarComponent } from "./topbar.component";

/** Structure de l'application : menu latéral + barre supérieure + contenu routé. */
@Component({
  selector: "app-shell",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterOutlet, RouterLink, SidebarComponent, TopbarComponent, ClippyWidgetComponent, ClippyOverlayComponent],
  templateUrl: "./shell.component.html",
})
export class ShellComponent {
  /** Menu ouvert en mode tiroir (écrans étroits uniquement). */
  protected readonly sidebarOpen = signal(false);
  private readonly main = viewChild.required<ElementRef<HTMLElement>>("main");
  protected readonly pages = inject(PagesAffichees);
  private readonly confirmation = inject(ConfirmationService);

  /**
   * Bandeau permanent (conformité anti-fraude) : la clé de scellement manque, ou le journal
   * scellé signale des anomalies. Le travail continue ; la page Conformité dit lesquelles.
   */
  private readonly conformite = inject(ConformiteService);
  private readonly parametres = inject(ParametresService);
  private readonly societes = inject(SocietesService);
  private readonly notifications = inject(NotificationService);
  private readonly sauvegarde = inject(SauvegardeService);
  protected readonly alerteConformite = computed(() => {
    const e = this.conformite.etatCourant();
    if (!e) return null;
    if (e.erreurCle) return $localize`:Bandeau d'alerte:La clé de scellement est indisponible : les ventes et les encaissements ne peuvent pas être enregistrés.`;
    if (!e.rapport.ok) return $localize`:Bandeau d'alerte:Le journal scellé signale des anomalies : la preuve de vos ventes est peut-être atteinte.`;
    return null;
  });
  /** Bandeau d'information : société d'essai, build de développement ou non officiel. */
  protected readonly noteConformite = computed(() => {
    const e = this.conformite.etatCourant();
    if (!e) return null;
    if (e.essai) return $localize`:Bandeau d'information:Société d'essai : ses ventes et ses règlements sont marqués comme des essais.`;
    if (e.build === "developpement") return $localize`:Bandeau d'information:Version de développement : ce qui est enregistré ici est marqué comme tel.`;
    if (e.build !== "officiel") return $localize`:Bandeau d'information:Version non officielle : l'attestation de l'éditeur ne la couvre pas.`;
    return null;
  });

  /**
   * Envoie les horodatages en attente ; la première fois pour une société existante (option
   * active par défaut, jamais vue), un message unique le dit et renvoie vers Aide › Conformité.
   */
  private async envoyerHorodatages(): Promise<void> {
    try {
      const e = this.conformite.etatCourant();
      if (e && e.horodatage.actif && !e.horodatage.informe && this.parametres.etat()?.configuree) {
        const societe = this.societes.active()?.nom ?? "";
        this.notifications.info(
          $localize`:accord avec « société »|Message unique pour une société existante:L'horodatage du journal chez un tiers est activé pour « ${societe}:societe: ». Voir Aide › Conformité.`,
        );
        await this.conformite.marquerHorodatageInforme();
      }
      await this.conformite.horodaterEnAttente();
    } catch (err) {
      console.error(err);
    }
  }

  /** Société d'essai : la barre de titre le dit (sinon vide, comme dans tauri.conf.json). */
  private async titrerFenetre(essai: boolean): Promise<void> {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow()
      .setTitle(essai ? $localize`:Titre de la fenêtre pour une société d'essai:anvaya · société d'essai` : "")
      .catch((e) => console.error(e));
  }

  /**
   * Le nom noté dans le journal scellé à chaque vente et chaque encaissement. Renoncer garde le
   * compte Windows, qui devient le nom choisi : la question n'est posée qu'une fois.
   */
  private async demanderOperateur(compte: string): Promise<void> {
    const nom = await this.confirmation.demanderMotif({
      titre: $localize`:Titre de la question posée à la première ouverture:Qui utilise anvaya sur cet ordinateur ?`,
      message: $localize`:Question posée à la première ouverture, la loi anti-fraude demande qui enregistre:Votre nom sera noté avec chaque vente et chaque encaissement, comme l'exige la loi anti-fraude. Vous pourrez le changer dans Aide › Conformité.`,
      libelleConfirmer: $localize`:Bouton qui enregistre le nom de l'opérateur:Enregistrer`,
      libelleAnnuler: $localize`:Bouton qui garde le compte Windows comme nom de l'opérateur:Garder « ${compte}:compte: »`,
      motif: { libelle: $localize`:Champ, nom de la personne qui enregistre les ventes:Opérateur`, placeholder: compte },
    });
    await this.conformite.definirOperateur(nom ?? compte).catch((e) => console.error(e));
  }

  /** La page affichée occupe toute la largeur (route data `pleinEcran`, ex. Modèles d'impression). */
  protected readonly pleinEcran = signal(false);
  private readonly router = inject(Router);

  constructor() {
    this.router.events
      .pipe(
        filter((e) => e instanceof NavigationEnd),
        takeUntilDestroyed(),
      )
      .subscribe(() => {
        let r = this.router.routerState.snapshot.root;
        while (r.firstChild) r = r.firstChild;
        this.pleinEcran.set(r.data["pleinEcran"] === true);
        this.sidebarOpen.set(false);
        this.main().nativeElement.scrollTop = 0;
      });
    // Journal scellé : contrôle rapide au démarrage (bandeau en cas d'anomalie).
    // Société d'essai : la barre de titre le dit, aussi juste après l'avoir déclarée.
    const essai = computed(() => this.conformite.etatCourant()?.essai);
    effect(() => {
      const e = essai();
      if (e !== undefined && isTauri()) void this.titrerFenetre(e);
    });
    // Destinations hors site (FTPS, SFTP) : ce qui n'a pas pu partir repart après le démarrage.
    if (isTauri()) setTimeout(() => void this.sauvegarde.envoyerDestinationsEnAttente().catch((e) => console.error(e)), 8000);
    // Première ouverture : le nom de l'opérateur (pas dans un build de développement : e2e).
    if (isTauri())
      void this.conformite
        .etat()
        .then((e) => {
          if (e.build === "developpement") return undefined;
          // Horodatage chez un tiers : ce qui attend part quelques secondes après le démarrage.
          if (e.horodatage.actif) setTimeout(() => void this.envoyerHorodatages(), 5000);
          return !e.operateur.choisi ? this.demanderOperateur(e.operateur.compte) : undefined;
        })
        .catch((e) => console.error(e));
    // Nouvelle version d'anvaya ? Recherchée une fois, quelques secondes après le démarrage.
    inject(MiseAJourService).demarrer();
    // Fermer la fenêtre avec une saisie non enregistrée : demander d'abord (audit). Le module
    // de la fenêtre se charge à part : il pèserait sur le démarrage.
    if (isTauri()) void this.garderLaFermeture();
  }

  private async garderLaFermeture(): Promise<void> {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    const fenetre = getCurrentWindow();
    await fenetre.onCloseRequested(async (e) => {
      if (!this.pages.modifiees()) return;
      e.preventDefault();
      const ok = await this.confirmation.confirmer({
        titre: $localize`Fermer sans enregistrer ?`,
        message: $localize`Les informations saisies sur cette page seront perdues.`,
        libelleConfirmer: $localize`Fermer sans enregistrer`,
        libelleAnnuler: $localize`Continuer la saisie`,
        danger: true,
      });
      if (ok) await fenetre.destroy();
    });
  }
}
