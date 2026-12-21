import { ChangeDetectionStrategy, Component, ElementRef, computed, inject, output, signal, viewChild } from "@angular/core";
import { takeUntilDestroyed } from "@angular/core/rxjs-interop";
import { NavigationEnd, Router, RouterLink } from "@angular/router";
import { filter } from "rxjs";

import { ATraiterService } from "../core/a-traiter/a-traiter.service";
import { versErreurApp } from "../core/commande";
import { ConformiteService } from "../core/conformite/conformite.service";
import { selonNombre } from "../core/i18n/pluriel";
import { ParametresService } from "../core/parametres/parametres.service";
import { InfoSociete, SocietesService } from "../core/societes/societes.service";
import { initiales } from "../core/utils";
import { IconComponent } from "../shared/icon.component";
import { NotificationService } from "../shared/ui/notifications";
import { deplacerFocusMenu } from "./clavier-menu";

/** Barre supérieure : bouton menu (mobile), recherche, « À traiter » (cloche), société ouverte (et les autres). */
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
  /** L'opérateur noté dans le journal scellé (Aide › Conformité). */
  private readonly conformite = inject(ConformiteService);
  protected readonly operateur = computed(() => this.conformite.etatCourant()?.operateur.nom ?? null);

  /** Le nom légal ; tant que l'assistant n'est pas passé, le nom donné à la création de la société. */
  protected readonly nomEntreprise = computed(() => {
    const etat = this.parametres.etat();
    return (etat?.configuree && etat.nomLegal) || this.societes.active()?.nom || etat?.nomLegal || $localize`Votre entreprise`;
  });
  protected readonly initialesEntreprise = computed(() => initiales(this.nomEntreprise()) || "?");
  /** Le logo de la fiche entreprise, comme sur la carte en bas du menu ; sinon les initiales. */
  protected readonly logo = this.parametres.logo;
  /** Les autres sociétés, à ouvrir d'un clic (une base introuvable se voit dans Paramètres › Sociétés). */
  protected readonly autres = computed(() => this.societes.liste().filter((s) => !s.ouverte && !s.introuvable));
  protected readonly menuOuvert = signal(false);
  protected readonly occupe = signal(false);
  protected readonly initiales = initiales;
  protected readonly classeChoix =
    "flex items-center gap-2.5 px-3 py-1.5 text-[13px] text-zinc-700 hover:bg-zinc-100 focus:bg-zinc-100 focus:outline-none";

  private readonly bloc = viewChild.required<ElementRef<HTMLElement>>("bloc");
  private readonly bouton = viewChild.required<ElementRef<HTMLButtonElement>>("bouton");

  protected readonly aTraiter = inject(ATraiterService);
  protected readonly aTraiterOuvert = signal(false);
  protected readonly libelleCloche = computed(() => {
    const n = this.aTraiter.elements().length;
    if (!n) return $localize`À traiter : tout est à jour`;
    return selonNombre(n, {
      one: $localize`À traiter (${n}:nombre: sujet)`,
      other: $localize`À traiter (${n}:nombre: sujets)`,
    });
  });
  private readonly blocATraiter = viewChild.required<ElementRef<HTMLElement>>("blocATraiter");
  private readonly boutonATraiter = viewChild.required<ElementRef<HTMLButtonElement>>("boutonATraiter");

  constructor() {
    void this.charger();
    void this.aTraiter.actualiser();
    // Les compteurs suivent ce que l'on vient de faire (relance envoyée, facture enregistrée…).
    inject(Router)
      .events.pipe(
        filter((e) => e instanceof NavigationEnd),
        takeUntilDestroyed(),
      )
      .subscribe(() => void this.aTraiter.actualiser());
  }

  protected basculerATraiter(): void {
    this.aTraiterOuvert.update((o) => !o);
    if (this.aTraiterOuvert()) {
      this.fermer();
      void this.aTraiter.actualiser(true);
      setTimeout(() => this.elementsATraiter()[0]?.focus());
    }
  }

  protected fermerATraiter(rendreLeFocus = false): void {
    if (!this.aTraiterOuvert()) return;
    this.aTraiterOuvert.set(false);
    if (rendreLeFocus) this.boutonATraiter().nativeElement.focus();
  }

  protected clavierATraiter(event: KeyboardEvent): void {
    if (event.key === "Escape") this.fermerATraiter(true);
    else deplacerFocusMenu(event, this.elementsATraiter());
  }

  private elementsATraiter(): HTMLElement[] {
    return Array.from(this.blocATraiter().nativeElement.querySelectorAll<HTMLElement>('[role="menuitem"]'));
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
      this.fermerATraiter();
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
    if (this.aTraiterOuvert() && !this.blocATraiter().nativeElement.contains(event.target as Node)) {
      this.aTraiterOuvert.set(false);
    }
  }

  private elements(): HTMLElement[] {
    return Array.from(this.bloc().nativeElement.querySelectorAll<HTMLElement>('[role="menuitem"]'));
  }
}
