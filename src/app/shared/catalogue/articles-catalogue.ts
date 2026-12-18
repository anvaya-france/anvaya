import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, DestroyRef, computed, effect, inject, input, signal, untracked } from "@angular/core";
import { RouterLink } from "@angular/router";

import type { FamilleCatalogue, PageArticles, RechercheArticles, TriArticles } from "../../core/catalogue/catalogues-fournisseurs.model";
import { CataloguesFournisseursService } from "../../core/catalogue/catalogues-fournisseurs.service";
import { enEuros } from "../../core/catalogue/calcul-catalogue";
import { libelleCalcul, pagination, pourcent } from "../../core/catalogue/import.logique";
import { versErreurApp } from "../../core/commande";
import { IconComponent } from "../icon.component";
import { ArbreFamillesComponent, SelectionFamille } from "./arbre-familles";

/**
 * Articles d'un catalogue fournisseur : familles à gauche, liste paginée côté serveur à droite
 * (un catalogue peut compter des dizaines de milliers d'articles). Recherche sans accents sur
 * le code, la désignation, la marque et l'EAN.
 */
@Component({
  selector: "app-articles-catalogue",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [CurrencyPipe, RouterLink, IconComponent, ArbreFamillesComponent],
  template: `
    <div class="grid items-start gap-6 lg:grid-cols-[15rem_1fr]">
      <app-arbre-familles [familles]="familles()" [nombres]="nombres()" [lienGestion]="null" [profondeurOuverte]="1" [(selection)]="famille" />
      <div class="min-w-0 space-y-3">
        <div class="flex flex-wrap items-center gap-3">
          <label class="relative min-w-64 flex-1">
            <span class="sr-only" i18n>Rechercher</span>
            <app-icon name="search" class="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-zinc-400" />
            <input
              type="search"
              class="input pl-9"
              placeholder="Code, désignation, marque, EAN…"
              i18n-placeholder
              data-articles-catalogue="recherche"
              [value]="texte()"
              (input)="taper($any($event.target).value)"
            />
          </label>
          <label class="inline-flex cursor-pointer items-center gap-2 text-sm text-zinc-600">
            <input type="checkbox" class="size-4 accent-brand-600" data-articles-catalogue="archives" [checked]="archives()" (change)="archives.set($any($event.target).checked); page.set(0)" />
            <ng-container i18n="accord avec « article »|">Afficher les archivés</ng-container>
          </label>
        </div>
        @if (erreur(); as message) {
          <p class="rounded-lg border border-amber-200 bg-amber-50 p-3 text-sm text-amber-900" role="alert">{{ message }}</p>
        }
        <div class="card overflow-x-auto">
          <table class="data-table" data-articles-catalogue="liste">
            <thead>
              <tr>
                <th><button type="button" class="font-medium" (click)="trier('code')" i18n="En-tête de colonne triable, suivi d'une flèche de tri">Code {{ fleche('code') // i18n(ph="fleche") }}</button></th>
                <th><button type="button" class="font-medium" (click)="trier('designation')" i18n="En-tête de colonne triable, suivi d'une flèche de tri">Désignation {{ fleche('designation') // i18n(ph="fleche") }}</button></th>
                <th i18n>Famille</th>
                <th i18n>Unité</th>
                <th class="text-right"><button type="button" class="font-medium" (click)="trier('prix_public')" i18n="En-tête de colonne triable, suivi d'une flèche de tri">Prix public {{ fleche('prix_public') // i18n(ph="fleche") }}</button></th>
                <th class="text-right" i18n="remise de prix|En-tête de colonne">Remise</th>
                <th class="text-right" i18n>Coût</th>
                <th class="text-right" i18n>Prix de vente</th>
              </tr>
            </thead>
            <tbody>
              @for (a of resultat()?.articles ?? []; track a.id) {
                <tr [attr.data-article-fournisseur]="a.code" [class.opacity-60]="a.archive">
                  <td class="font-mono text-xs whitespace-nowrap">
                    <a [routerLink]="['/catalogues-fournisseurs', catalogueId(), 'articles', a.id]" class="text-zinc-700 hover:text-brand-700 hover:underline">{{ a.code }}</a>
                  </td>
                  <td>
                    <a [routerLink]="['/catalogues-fournisseurs', catalogueId(), 'articles', a.id]" class="font-medium text-zinc-900 hover:text-brand-700 hover:underline">{{ a.designation }}</a>
                    @if (a.marque) {
                      <span class="ml-1 text-xs text-zinc-500">{{ a.marque }}</span>
                    }
                    @if (a.archive) {
                      <span class="ml-1.5 rounded-full bg-zinc-100 px-2 py-0.5 text-xs font-medium text-zinc-600" i18n="accord avec « article »|">Archivé</span>
                    } @else if (a.etat === "fin_de_vie") {
                      <span class="ml-1.5 rounded-full bg-amber-100 px-2 py-0.5 text-xs font-medium text-amber-800" i18n="État d'un article fournisseur">Fin de vie</span>
                    }
                  </td>
                  <td class="text-xs text-zinc-600">{{ a.famille ?? "-" }}</td>
                  <td class="text-zinc-600">{{ a.unite }}</td>
                  <td class="text-right tabular-nums" data-colonne="prix-public">
                    @if (a.prix.prixPublic === null) {
                      <ng-container i18n="Prix sur demande">Sur demande</ng-container>
                    } @else {
                      {{ enEuros(a.prix.prixPublic) | currency: "EUR" : "symbol" : "1.2-4" }}
                    }
                  </td>
                  <td class="text-right text-zinc-600 tabular-nums">{{ a.prix.remise ? pourcent(a.prix.remise) : "-" }}</td>
                  <td class="text-right tabular-nums" data-colonne="cout">{{ enEuros(a.prix.cout) | currency: "EUR" : "symbol" : "1.2-4" }}</td>
                  <td class="text-right font-medium tabular-nums" data-colonne="prix-vente" [title]="libelleCalcul(a.prix)">
                    @if (a.prix.surDemande) {
                      <ng-container i18n="Prix sur demande">Sur demande</ng-container>
                    } @else {
                      {{ enEuros(a.prix.prixVente) | currency: "EUR" : "symbol" : "1.2-4" }}
                    }
                  </td>
                </tr>
              } @empty {
                <tr>
                  <td colspan="8" class="px-4 py-10 text-center text-sm text-zinc-500">
                    @if (chargement()) {
                      <span data-chargement i18n>Chargement…</span>
                    } @else {
                      <ng-container i18n>Aucun article. Importez le fichier de tarifs du fournisseur.</ng-container>
                    }
                  </td>
                </tr>
              }
            </tbody>
          </table>
        </div>
        @if (resultat(); as r) {
          <div class="flex items-center justify-between text-sm text-zinc-600">
            <span data-articles-catalogue="pagination">{{ texte_pagination() }}</span>
            <span class="flex gap-2">
              <button type="button" class="btn btn-secondary" [disabled]="page() === 0" (click)="page.set(page() - 1)" i18n="Bouton de pagination">Précédent</button>
              <button type="button" class="btn btn-secondary" [disabled]="(page() + 1) * r.taille >= r.total" data-articles-catalogue="suivant" (click)="page.set(page() + 1)" i18n="Bouton de pagination">
                Suivant
              </button>
            </span>
          </div>
        }
      </div>
    </div>
  `,
})
export class ArticlesCatalogueComponent {
  private readonly service = inject(CataloguesFournisseursService);

  readonly catalogueId = input.required<number>();
  /** Familles du catalogue (avec leur nombre d'articles). */
  readonly familles = input<FamilleCatalogue[]>([]);

  protected readonly famille = signal<SelectionFamille>("toutes");
  protected readonly texte = signal("");
  private readonly recherche = signal("");
  protected readonly archives = signal(false);
  protected readonly tri = signal<TriArticles>("code");
  protected readonly decroissant = signal(false);
  protected readonly page = signal(0);
  protected readonly resultat = signal<PageArticles | null>(null);
  protected readonly chargement = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly enEuros = enEuros;
  protected readonly pourcent = pourcent;
  protected readonly libelleCalcul = libelleCalcul;
  private delai: ReturnType<typeof setTimeout> | undefined;
  private demande = 0;

  protected readonly nombres = computed(() => new Map(this.familles().map((f) => [f.id, f.articles])));
  protected readonly texte_pagination = computed(() => {
    const r = this.resultat();
    return r ? pagination(r.page, r.taille, r.total) : "";
  });

  constructor() {
    inject(DestroyRef).onDestroy(() => clearTimeout(this.delai));
    // Nouvelle recherche à chaque changement (la page revient à 0 sauf pour la pagination).
    effect(() => {
      const f = this.famille();
      const demande: RechercheArticles = {
        texte: this.recherche(),
        familleId: typeof f === "number" ? f : null,
        sansFamille: f === "sans",
        inclureArchives: this.archives(),
        tri: this.tri(),
        decroissant: this.decroissant(),
        page: this.page(),
        taille: 50,
      };
      const id = this.catalogueId();
      untracked(() => void this.charger(id, demande));
    });
    effect(() => {
      this.famille();
      untracked(() => this.page.set(0));
    });
  }

  private async charger(id: number, demande: RechercheArticles): Promise<void> {
    const numero = ++this.demande;
    this.chargement.set(true);
    try {
      const r = await this.service.chercher(id, demande);
      if (numero !== this.demande) return;
      this.resultat.set(r);
      this.erreur.set(null);
    } catch (e) {
      if (numero === this.demande) this.erreur.set(versErreurApp(e).message);
    } finally {
      if (numero === this.demande) this.chargement.set(false);
    }
  }

  protected taper(valeur: string): void {
    this.texte.set(valeur);
    clearTimeout(this.delai);
    this.delai = setTimeout(() => {
      this.recherche.set(valeur.trim());
      this.page.set(0);
    }, 250);
  }

  protected trier(colonne: TriArticles): void {
    if (this.tri() === colonne) this.decroissant.update((d) => !d);
    else {
      this.tri.set(colonne);
      this.decroissant.set(false);
    }
    this.page.set(0);
  }

  protected fleche(colonne: TriArticles): string {
    return this.tri() === colonne ? (this.decroissant() ? "↓" : "↑") : "";
  }
}
