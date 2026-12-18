import {
  ChangeDetectionStrategy,
  Component,
  computed,
  forwardRef,
  inject,
  input,
  output,
  signal,
} from "@angular/core";
import { AbstractControl, ControlValueAccessor, NG_VALIDATORS, NG_VALUE_ACCESSOR, ValidationErrors, Validator } from "@angular/forms";

import { ArticleResume, Nature } from "../../core/catalogue/catalogue.model";
import { CatalogueService } from "../../core/catalogue/catalogue.service";
import { CataloguesFournisseursService } from "../../core/catalogue/catalogues-fournisseurs.service";
import { RechercheFournisseurs, fusionnerResultats } from "../../core/catalogue/recherche-articles";
import { correspond } from "../../core/utils";

let compteur = 0;

/**
 * Articles correspondant à une saisie (code, désignation, code-barres ou référence), un code,
 * un code-barres ou une référence exacts d'abord.
 */
export function filtrerArticles(
  articles: readonly ArticleResume[],
  saisie: string,
  options: { natures?: readonly Nature[] | null; exclure?: readonly number[]; limite?: number } = {},
): ArticleResume[] {
  const q = saisie.trim();
  const m = q.toLowerCase();
  const references = (a: ArticleResume) => [a.codeBarre ?? "", ...(a.references ?? [])].filter((r) => r);
  const candidats = articles.filter(
    (a) =>
      a.statut === "actif" &&
      (!options.natures || options.natures.includes(a.nature)) &&
      !options.exclure?.includes(a.id) &&
      (correspond(q, a.code, a.designation) || (m.length >= 3 && references(a).some((r) => r.toLowerCase().includes(m)))),
  );
  const rang = (a: ArticleResume) =>
    a.code.toLowerCase() === m || references(a).some((r) => r.toLowerCase() === m) ? 0 : a.code.toLowerCase().startsWith(m) ? 1 : 2;
  return candidats.sort((a, b) => rang(a) - rang(b) || a.code.localeCompare(b.code)).slice(0, options.limite ?? 8);
}

/**
 * Champ « article » avec saisie semi-automatique (code ou désignation). Sa valeur est
 * l'identifiant de l'article ; `choisi` émet l'article complet (lignes de documents).
 * Avec `fournisseurs` (composition d'un ouvrage), les articles des catalogues fournisseurs
 * actifs s'ajoutent dès 3 caractères, groupés par catalogue (étape C5b).
 *
 *   <app-choix-article formControlName="articleId" [exclure]="[idOuvrage]" />
 */
@Component({
  selector: "app-choix-article",
  changeDetection: ChangeDetectionStrategy.OnPush,
  providers: [
    { provide: NG_VALUE_ACCESSOR, useExisting: forwardRef(() => ChoixArticleComponent), multi: true },
    { provide: NG_VALIDATORS, useExisting: forwardRef(() => ChoixArticleComponent), multi: true },
  ],
  host: { class: "relative block" },
  template: `
    <input
      class="input"
      role="combobox"
      autocomplete="off"
      [attr.aria-expanded]="ouvert()"
      [attr.aria-controls]="idListe"
      [attr.aria-label]="libelleAccessible()"
      [attr.data-choix-article]="cle() || null"
      [placeholder]="placeholder()"
      [value]="texte()"
      [disabled]="desactive()"
      (input)="saisir($any($event.target).value)"
      (focus)="ouvert.set(true)"
      (blur)="quitter()"
      (keydown)="clavier($event)"
    />
    @if (ouvert() && resultats().length) {
      <ul [id]="idListe" role="listbox" class="absolute z-20 mt-1 max-h-72 w-full min-w-72 overflow-auto rounded-lg border border-zinc-200 bg-white py-1 shadow-lg">
        @for (o of resultats(); track o.article.id; let i = $index) {
          @if (o.entete) {
            <li role="presentation" class="mt-1 border-t border-zinc-100 px-3 pt-2 pb-1 text-xs font-medium text-zinc-500" [attr.data-groupe-catalogue]="o.groupe">
              {{ o.groupe }}
            </li>
          }
          <li
            role="option"
            class="cursor-pointer px-3 py-1.5 text-sm"
            [class]="i === actif() ? 'bg-brand-50' : 'hover:bg-zinc-50'"
            [attr.aria-selected]="i === actif()"
            [attr.data-option-article]="o.groupe === null ? o.article.code : null"
            [attr.data-option-article-fournisseur]="o.groupe !== null ? o.article.code : null"
            [attr.data-catalogue]="o.groupe"
            (mousedown)="$event.preventDefault(); choisir(o.article)"
          >
            <span class="font-mono text-xs text-zinc-500">{{ o.article.code }}</span>
            <span class="ml-2 text-zinc-900">{{ o.article.designation }}</span>
            <span class="ml-1 text-xs text-zinc-400">/ {{ o.article.unite }}</span>
          </li>
        }
      </ul>
    }
  `,
})
export class ChoixArticleComponent implements ControlValueAccessor, Validator {
  private readonly catalogue = inject(CatalogueService);
  private readonly cataloguesFournisseurs = inject(CataloguesFournisseursService);
  private readonly rechercheFournisseurs = new RechercheFournisseurs((texte) => this.cataloguesFournisseurs.chercherPourLignes(texte));

  readonly natures = input<readonly Nature[] | null>(null);
  /** Chercher aussi dans les catalogues fournisseurs actifs. */
  readonly fournisseurs = input(false);
  readonly exclure = input<readonly number[]>([]);
  readonly libelleAccessible = input($localize`:Nom accessible du champ de choix d'un article:Article`);
  readonly placeholder = input($localize`:Indication du champ de choix d'un article:Code ou désignation…`);
  readonly cle = input("");
  readonly choisi = output<ArticleResume>();

  protected readonly idListe = `articles-${++compteur}`;
  private readonly valeur = signal<number | null>(null);
  protected readonly saisie = signal<string | null>(null);
  protected readonly ouvert = signal(false);
  protected readonly actif = signal(0);
  protected readonly desactive = signal(false);

  private readonly article = computed(() => this.catalogue.articlesEtFournisseurs().find((a) => a.id === this.valeur()) ?? null);
  protected readonly texte = computed(() => this.saisie() ?? (this.article() ? `${this.article()!.code} - ${this.article()!.designation}` : ""));
  protected readonly resultats = computed(() => {
    const saisie = this.saisie() ?? "";
    const natures = this.natures();
    const fournisseurs = this.fournisseurs() && (!natures || natures.includes("fourniture")) ? this.rechercheFournisseurs.pour(saisie) : [];
    return fusionnerResultats(
      filtrerArticles(this.catalogue.articles(), saisie, { natures, exclure: this.exclure() }),
      fournisseurs.filter((a) => !this.exclure().includes(a.id)),
    );
  });

  private surChangement: (v: number | null) => void = () => {};
  private surToucher: () => void = () => {};
  private surValidation: () => void = () => {};

  protected saisir(texte: string): void {
    this.saisie.set(texte);
    if (this.fournisseurs()) this.rechercheFournisseurs.demander(texte, texte);
    this.actif.set(0);
    this.ouvert.set(true);
    if (this.valeur() !== null) {
      this.valeur.set(null);
      this.surChangement(null);
    } else {
      this.surValidation();
    }
  }

  protected choisir(a: ArticleResume): void {
    if (a.catalogueId !== undefined) this.catalogue.connaitreFournisseurs([a]);
    this.rechercheFournisseurs.annuler();
    this.valeur.set(a.id);
    this.saisie.set(null);
    this.ouvert.set(false);
    this.surChangement(a.id);
    this.choisi.emit(a);
  }

  protected quitter(): void {
    this.ouvert.set(false);
    this.surToucher();
  }

  protected clavier(e: KeyboardEvent): void {
    const n = this.resultats().length;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      this.ouvert.set(true);
      if (n) this.actif.set((this.actif() + (e.key === "ArrowDown" ? 1 : n - 1)) % n);
    } else if (e.key === "Enter" && this.ouvert() && n) {
      e.preventDefault();
      this.choisir(this.resultats()[this.actif()].article);
    } else if (e.key === "Escape") {
      this.ouvert.set(false);
    }
  }

  writeValue(v: number | null): void {
    this.valeur.set(v ?? null);
    this.saisie.set(null);
  }
  registerOnChange(fn: (v: number | null) => void): void {
    this.surChangement = fn;
  }
  registerOnTouched(fn: () => void): void {
    this.surToucher = fn;
  }
  setDisabledState(desactive: boolean): void {
    this.desactive.set(desactive);
  }
  registerOnValidatorChange(fn: () => void): void {
    this.surValidation = fn;
  }
  validate(_: AbstractControl): ValidationErrors | null {
    return this.saisie()?.trim() && this.valeur() === null ? { article: $localize`Choisissez un article dans la liste.` } : null;
  }
}
