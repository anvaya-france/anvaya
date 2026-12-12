import { NgTemplateOutlet } from "@angular/common";
import {
  ChangeDetectionStrategy,
  Component,
  computed,
  effect,
  inject,
  input,
  isDevMode,
  output,
  signal,
  untracked,
} from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { NavigationEnd, Router, RouterLink, RouterLinkActive } from "@angular/router";
import { filter, map } from "rxjs";

import { SLOGAN } from "../core/application";
import { ParametresService } from "../core/parametres/parametres.service";
import { PreferencesService } from "../core/preferences.service";
import { initiales } from "../core/utils";
import { AnvayaLogoComponent } from "../shared/anvaya-logo.component";
import { IconComponent } from "../shared/icon.component";
import { MENU, MenuGroupe, elementActif, filtrerMenu, groupeContient, menuVisible } from "./menu";

const CLE_OUVERTS = "ui.menu.ouverts";
const CLE_COMPACT = "ui.menu.compact";

/**
 * Menu latéral gauche moderne (thème clair architectural harmonisé avec le logo ANVAYA®).
 * Fixe sur grand écran (avec mode rail compact repliable), tiroir coulissant sur petit écran.
 * Conserve intégralement l'arborescence OpenConcerto et les attributs `data-groupe` / `data-menu`.
 */
@Component({
  selector: "app-sidebar",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [NgTemplateOutlet, RouterLink, RouterLinkActive, IconComponent, AnvayaLogoComponent],
  host: { class: "contents" },
  templateUrl: "./sidebar.component.html",
})
export class SidebarComponent {
  protected readonly slogan = SLOGAN;
  readonly open = input(false);
  readonly closed = output<void>();

  private readonly preferences = inject(PreferencesService);
  protected readonly parametres = inject(ParametresService);
  protected readonly nomEntreprise = computed(() => this.parametres.etat()?.nomLegal || "Votre entreprise");
  protected readonly initialesEntreprise = computed(() => initiales(this.nomEntreprise()) || "?");
  private readonly router = inject(Router);

  private readonly groupes = menuVisible(MENU, isDevMode());

  /** Texte saisi dans le filtre rapide du menu. */
  protected readonly filtre = signal("");
  protected readonly enRecherche = computed(() => this.filtre().trim().length > 0);
  protected readonly groupesFiltres = computed(() => filtrerMenu(this.groupes, this.filtre()));
  protected readonly groupesHaut = computed(() => this.groupesFiltres().filter((g) => g.position === "haut"));
  protected readonly groupesBas = computed(() => this.groupesFiltres().filter((g) => g.position === "bas"));

  /** Mode rail compact (icônes seules sur grand écran, jamais actif dans le tiroir mobile). */
  protected readonly compact = signal(false);
  protected readonly estCompact = computed(() => this.compact() && !this.open());

  /** Groupes dépliés (mémorisés en base). */
  protected readonly ouverts = signal<ReadonlySet<string>>(new Set());

  private readonly url = toSignal(
    this.router.events.pipe(
      filter((e) => e instanceof NavigationEnd),
      map((e) => e.urlAfterRedirects),
    ),
    { initialValue: this.router.url },
  );

  /** Élément du menu de la page affichée. */
  protected readonly actif = computed(() => elementActif(this.groupes, this.url()));

  /** Identifiant du groupe contenant la page affichée. */
  protected readonly groupeActifId = computed(() => {
    const url = this.url();
    const actif = this.actif();
    const groupe =
      this.groupes.find((g) => g.sections.some((s) => s.elements.some((el) => el.id === actif))) ??
      this.groupes.find((g) => groupeContient(g, url));
    return groupe?.id ?? null;
  });

  constructor() {
    this.preferences
      .lire<string[]>(CLE_OUVERTS, [])
      .then((ids) => this.ouverts.update((s) => new Set([...s, ...ids])));

    this.preferences.lire<boolean>(CLE_COMPACT, false).then((c) => {
      if (typeof c === "boolean") this.compact.set(c);
    });

    // Le groupe de la page affichée s'ouvre de lui-même.
    effect(() => {
      const id = this.groupeActifId();
      if (id) {
        untracked(() =>
          this.ouverts.update((s) => (s.has(id) ? s : new Set([...s, id]))),
        );
      }
    });
  }

  protected estOuvert(g: MenuGroupe): boolean {
    if (this.estCompact()) return false;
    return this.enRecherche() || this.ouverts().has(g.id);
  }

  protected basculer(id: string): void {
    if (this.estCompact()) {
      this.definirCompact(false);
      const ouverts = new Set(this.ouverts());
      ouverts.add(id);
      this.ouverts.set(ouverts);
      void this.preferences.ecrire(CLE_OUVERTS, [...ouverts]);
      return;
    }
    const ouverts = new Set(this.ouverts());
    if (ouverts.has(id)) ouverts.delete(id);
    else ouverts.add(id);
    this.ouverts.set(ouverts);
    void this.preferences.ecrire(CLE_OUVERTS, [...ouverts]);
  }

  protected basculerCompact(): void {
    this.definirCompact(!this.compact());
  }

  protected modifierFiltre(event: Event): void {
    this.filtre.set((event.target as HTMLInputElement).value);
  }

  protected viderFiltre(): void {
    this.filtre.set("");
  }

  protected apresClicLien(): void {
    if (this.enRecherche()) this.filtre.set("");
  }

  private definirCompact(valeur: boolean): void {
    this.compact.set(valeur);
    if (valeur) this.filtre.set("");
    void this.preferences.ecrire(CLE_COMPACT, valeur);
  }
}
