import { ChangeDetectionStrategy, Component, ElementRef, computed, inject, output, signal, viewChild } from "@angular/core";
import { RouterLink } from "@angular/router";

import { versErreurApp } from "../core/commande";
import { ParametresService } from "../core/parametres/parametres.service";
import { InfoSociete, SocietesService } from "../core/societes/societes.service";
import { initiales } from "../core/utils";
import { IconComponent } from "../shared/icon.component";
import { NotificationService } from "../shared/ui/notifications";
import { deplacerFocusMenu } from "./clavier-menu";

/** Barre supérieure : bouton menu (mobile), recherche, notifications, société ouverte (et les autres). */
@Component({
  selector: "app-topbar",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, IconComponent],
  host: { "(document:click)": "clicAilleurs($event)" },
  templateUrl: "./topbar.component.html",
})
export class TopbarComponent {
  readonly menuToggle = output<void>();
  private readonly parametres = inject(ParametresService);
  private readonly societes = inject(SocietesService);
  private readonly notifications = inject(NotificationService);

  /** Le nom légal ; tant que l'assistant n'est pas passé, le nom donné à la création de la société. */
  protected readonly nomEntreprise = computed(() => {
    const etat = this.parametres.etat();
    return (etat?.configuree && etat.nomLegal) || this.societes.active()?.nom || etat?.nomLegal || "Votre entreprise";
  });
  protected readonly initialesEntreprise = computed(() => initiales(this.nomEntreprise()) || "?");
  /** Les autres sociétés, à ouvrir d'un clic (une base introuvable se voit dans Paramètres › Sociétés). */
  protected readonly autres = computed(() => this.societes.liste().filter((s) => !s.ouverte && !s.introuvable));
  protected readonly menuOuvert = signal(false);
  protected readonly occupe = signal(false);
  protected readonly initiales = initiales;
  protected readonly classeChoix =
    "flex items-center gap-2.5 px-3 py-1.5 text-[13px] text-zinc-700 hover:bg-zinc-100 focus:bg-zinc-100 focus:outline-none";

  private readonly bloc = viewChild.required<ElementRef<HTMLElement>>("bloc");
  private readonly bouton = viewChild.required<ElementRef<HTMLButtonElement>>("bouton");

  constructor() {
    void this.charger();
  }

  private async charger(): Promise<void> {
    try {
      const active = await this.societes.charger();
      if (active?.avertissement) this.notifications.erreur(active.avertissement);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected basculer(): void {
    this.menuOuvert.update((o) => !o);
    if (this.menuOuvert()) {
      void this.societes.lister().catch(() => undefined);
      setTimeout(() => this.elements()[0]?.focus());
    }
  }

  protected fermer(rendreLeFocus = false): void {
    if (!this.menuOuvert()) return;
    this.menuOuvert.set(false);
    if (rendreLeFocus) this.bouton().nativeElement.focus();
  }

  protected async ouvrir(s: InfoSociete): Promise<void> {
    this.fermer();
    this.occupe.set(true);
    try {
      await this.societes.changer(s.id);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.occupe.set(false);
    }
  }

  /** Flèches haut et bas, Début, Fin et Échap dans le menu. */
  protected clavier(event: KeyboardEvent): void {
    if (event.key === "Escape") this.fermer(true);
    else deplacerFocusMenu(event, this.elements());
  }

  protected clicAilleurs(event: MouseEvent): void {
    if (this.menuOuvert() && !this.bloc().nativeElement.contains(event.target as Node)) {
      this.menuOuvert.set(false);
    }
  }

  private elements(): HTMLElement[] {
    return Array.from(this.bloc().nativeElement.querySelectorAll<HTMLElement>('[role="menuitem"]'));
  }
}
