import { ChangeDetectionStrategy, Component, ElementRef, computed, inject, input, model, signal } from "@angular/core";
import { RouterLink } from "@angular/router";

import { FamilleArbre, NoeudFamille, construireArbre } from "../../core/catalogue/arbre.logique";
import { IconComponent } from "../icon.component";

/** Sélection : une famille, toutes, ou les articles sans famille. */
export type SelectionFamille = number | "toutes" | "sans";

interface LigneArbre {
  noeud: NoeudFamille;
  ouvert: boolean;
}

/**
 * Arborescence des familles d'articles, pour filtrer la Bibliothèque. Les nombres
 * comptent les articles de la famille et de ses sous-familles.
 * Clavier : ↑/↓ entre les lignes, → ouvre, ← ferme.
 */
@Component({
  selector: "app-arbre-familles",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [RouterLink, IconComponent],
  template: `
    <nav class="card p-2" aria-label="Familles d'articles" i18n-aria-label>
      <ul role="tree" class="space-y-0.5 text-sm" (keydown)="clavier($event)">
        <li role="treeitem" [attr.aria-selected]="selection() === 'toutes'">
          <button type="button" class="ligne" [class]="classe(selection() === 'toutes')" data-famille="toutes" (click)="selection.set('toutes')">
            <span class="w-4"></span>
            <span class="flex-1 truncate" i18n>Toutes les familles</span>
            <span class="nombre">{{ total() }}</span>
          </button>
        </li>
        @for (l of lignes(); track l.noeud.id) {
          <li role="treeitem" [attr.aria-level]="l.noeud.niveau + 1" [attr.aria-expanded]="l.noeud.enfants.length ? l.ouvert : null" [attr.aria-selected]="selection() === l.noeud.id">
            <div class="flex items-center" [style.padding-left.rem]="l.noeud.niveau * 0.9">
              <button
                type="button"
                class="ligne"
                [class]="classe(selection() === l.noeud.id)"
                [attr.data-famille]="l.noeud.famille.nom"
                (click)="selection.set(l.noeud.id)"
              >
                @if (l.noeud.enfants.length) {
                  <span
                    class="flex size-4 items-center justify-center text-zinc-400 hover:text-zinc-700"
                    role="presentation"
                    (click)="basculer(l.noeud.id, $event)"
                  >
                    <app-icon [name]="l.ouvert ? 'chevron-down' : 'chevron-right'" class="size-3.5" />
                  </span>
                } @else {
                  <span class="w-4"></span>
                }
                <span class="flex-1 truncate" [class.text-zinc-400]="!l.noeud.famille.actif">{{ l.noeud.famille.nom }}</span>
                <span class="nombre">{{ l.noeud.total }}</span>
              </button>
            </div>
          </li>
        }
        @if (sansFamille() > 0) {
          <li role="treeitem" [attr.aria-selected]="selection() === 'sans'">
            <button type="button" class="ligne" [class]="classe(selection() === 'sans')" data-famille="sans" (click)="selection.set('sans')">
              <span class="w-4"></span>
              <span class="flex-1 truncate italic" i18n>Sans famille</span>
              <span class="nombre">{{ sansFamille() }}</span>
            </button>
          </li>
        }
      </ul>
      @if (lienGestion(); as lien) {
        <a [routerLink]="lien" class="mt-2 block border-t border-zinc-100 px-2 pt-2 text-xs font-medium text-zinc-500 hover:text-brand-700" i18n>
          Gérer les familles…
        </a>
      }
    </nav>
  `,
  styles: `
    .ligne {
      display: flex;
      width: 100%;
      align-items: center;
      gap: 0.375rem;
      border-radius: 0.375rem;
      padding: 0.375rem 0.5rem;
      text-align: left;
    }
    .nombre {
      font-size: 0.75rem;
      font-variant-numeric: tabular-nums;
      color: var(--color-zinc-400);
    }
  `,
})
export class ArbreFamillesComponent {
  private readonly hote = inject<ElementRef<HTMLElement>>(ElementRef);

  readonly familles = input.required<readonly FamilleArbre[]>();
  /** Articles rangés directement dans chaque famille. */
  readonly nombres = input(new Map<number, number>());
  readonly sansFamille = input(0);
  readonly selection = model<SelectionFamille>("toutes");
  /** Page de gestion des familles ; vide : pas de lien (catalogue fournisseur). */
  readonly lienGestion = input<string | null>("/structure/familles-articles");
  /** Niveaux ouverts au départ (les familles plus profondes sont repliées). */
  readonly profondeurOuverte = input(Number.POSITIVE_INFINITY);

  /** Familles ouvertes ou repliées à la main (par rapport à leur état de départ). */
  private readonly basculees = signal(new Set<number>());

  private readonly arbre = computed(() => construireArbre(this.familles(), this.nombres()));
  protected readonly total = computed(() => this.arbre().reduce((s, n) => s + n.total, 0) + this.sansFamille());
  protected readonly lignes = computed<LigneArbre[]>(() => {
    const lignes: LigneArbre[] = [];
    const parcourir = (noeuds: NoeudFamille[]) => {
      for (const n of noeuds) {
        const ouvert = this.estOuvert(n);
        lignes.push({ noeud: n, ouvert });
        if (ouvert) parcourir(n.enfants);
      }
    };
    parcourir(this.arbre());
    return lignes;
  });

  protected classe(choisie: boolean): string {
    return choisie ? "bg-brand-50 font-medium text-zinc-900" : "text-zinc-600 hover:bg-zinc-50";
  }

  private estOuvert(n: { id: number; niveau: number }): boolean {
    return n.niveau < this.profondeurOuverte() !== this.basculees().has(n.id);
  }

  protected basculer(id: number, e: Event): void {
    e.stopPropagation();
    this.basculees.update((f) => {
      const copie = new Set(f);
      if (copie.has(id)) copie.delete(id);
      else copie.add(id);
      return copie;
    });
  }

  protected clavier(e: KeyboardEvent): void {
    const boutons = [...this.hote.nativeElement.querySelectorAll<HTMLButtonElement>("button.ligne")];
    const i = boutons.indexOf(document.activeElement as HTMLButtonElement);
    if (i < 0) return;
    const selection = this.selection();
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      boutons[Math.min(boutons.length - 1, Math.max(0, i + (e.key === "ArrowDown" ? 1 : -1)))]?.focus();
    } else if ((e.key === "ArrowRight" || e.key === "ArrowLeft") && typeof selection === "number") {
      const ligne = this.lignes().find((l) => l.noeud.id === selection);
      if (ligne && (e.key === "ArrowRight") !== ligne.ouvert) this.basculer(selection, e);
    }
  }
}
