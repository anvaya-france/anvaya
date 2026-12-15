import { ChangeDetectionStrategy, Component, computed, effect, inject, input, signal, untracked } from "@angular/core";
import { FormsModule } from "@angular/forms";

import { versErreurApp } from "../../core/commande";
import { EtatGrille } from "../../core/configurateur/admin.model";
import { ConfigurateurAdminService } from "../../core/configurateur/admin.service";
import {
  ajouterColonne,
  ajouterLigne,
  collerBloc,
  estUnBloc,
  GrilleSaisie,
  grilleVersSaisie,
  libelleBande,
  symboleLecture,
  retirerColonne,
  retirerLigne,
  saisieVersGrille,
} from "../../core/configurateur/grille.logique";
import { ChampExpressionComponent } from "../../shared/expressions/champ-expression";
import { IconComponent } from "../../shared/icon.component";
import { NotificationService } from "../../shared/ui/notifications";

/**
 * Prix d'un article selon ses dimensions (onglet « Prix » de l'éditeur de modèle, étape C6b-2) :
 * un tableau largeur × hauteur à limites « jusqu'à », collable depuis un tableur, et la
 * formule du coût de fabrication.
 */
@Component({
  selector: "app-grille-article",
  changeDetection: ChangeDetectionStrategy.OnPush,
  // Pendant l'enregistrement, la page ne se modifie pas : la réponse du serveur ne remplace
  // plus une frappe faite entre-temps (audit).
  host: { "[attr.inert]": "envoi() ? '' : null" },
  imports: [FormsModule, IconComponent, ChampExpressionComponent],
  template: `
    @if (etat(); as e) {
      @if (e.autreGrille) {
        <p class="card border-amber-200 bg-amber-50 p-6 text-sm text-amber-900" data-grille="autre">{{ e.autreGrille }}</p>
      } @else if (saisie(); as s) {
        <div class="card space-y-5 p-5" data-grille="formulaire">
          @if (!e.questions.length) {
            <p class="text-sm text-amber-800">Le modèle n'a pas de question de type nombre : ajoutez-en deux (largeur et hauteur, longueur et diamètre…) pour chiffrer avec un tableau.</p>
          }
          <div class="grid gap-4 sm:grid-cols-3">
            <label class="block text-sm">
              <span class="font-medium text-zinc-700">Colonnes</span>
              <select id="grille-question-largeur" class="input mt-1" [ngModel]="s.questionLargeur" (ngModelChange)="maj({ questionLargeur: $event })">
                @for (q of e.questions; track q.code) {
                  <option [value]="q.code">{{ q.libelle }} ({{ q.code }})</option>
                }
              </select>
              @if (erreur("questionLargeur"); as m) {
                <span class="champ-erreur" data-erreur="questionLargeur">{{ m }}</span>
              }
            </label>
            <label class="block text-sm">
              <span class="font-medium text-zinc-700">Lignes</span>
              <select id="grille-question-hauteur" class="input mt-1" [ngModel]="s.questionHauteur" (ngModelChange)="maj({ questionHauteur: $event })">
                @for (q of e.questions; track q.code) {
                  <option [value]="q.code">{{ q.libelle }} ({{ q.code }})</option>
                }
              </select>
              @if (erreur("questionHauteur"); as m) {
                <span class="champ-erreur" data-erreur="questionHauteur">{{ m }}</span>
              }
            </label>
          </div>
          <label class="block max-w-md text-sm">
            <span class="font-medium text-zinc-700">Lecture du tableau</span>
            <select id="grille-lecture" class="input mt-1" [ngModel]="s.lecture" (ngModelChange)="maj({ lecture: $event })">
              <option value="superieure">Cote supérieure : une colonne vaut jusqu'à sa limite</option>
              <option value="inferieure">Cote inférieure : une colonne vaut à partir de sa limite</option>
              <option value="exacte">Valeurs exactes : seulement les limites</option>
            </select>
          </label>
          <p class="text-xs text-zinc-500">
            Prix de base HT selon deux questions de type nombre (largeur × hauteur pour une menuiserie). Les limites servent aussi de valeurs standard aux questions
            qui n'en déclarent pas. Case vide : prix sur demande. Collez dans une case un bloc copié d'un tableur : le tableau s'agrandit au besoin.
          </p>
          @if (erreur("grille"); as m) {
            <p class="champ-erreur" data-erreur="grille">{{ m }}</p>
          }
          <div class="overflow-x-auto">
            <table class="text-sm" data-grille="tableau">
              <thead>
                <tr>
                  <th class="px-1 pb-2 text-left text-xs font-normal whitespace-nowrap text-zinc-500">Lignes ↓ · colonnes →</th>
                  @for (l of s.largeurs; track $index; let i = $index) {
                    <th class="px-1 pb-2 align-top font-normal">
                      <div class="flex items-center gap-1">
                        <span class="text-zinc-400">{{ symboleLecture(s.lecture) }}</span>
                        <input
                          [id]="'grille-largeur-' + i"
                          class="input w-20 text-right font-medium"
                          inputmode="decimal"
                          [ngModel]="l"
                          (ngModelChange)="majLargeur(i, $event)"
                          [attr.aria-label]="'Limite de la colonne ' + (i + 1)"
                          [attr.aria-invalid]="!!erreur('largeurs.' + i)"
                        />
                        <button type="button" class="btn-icon" [attr.aria-label]="'Retirer la colonne ' + (i + 1)" [attr.data-retirer-colonne]="i" (click)="retirerColonne(i)">
                          <app-icon name="trash" class="size-3.5 text-zinc-400" />
                        </button>
                      </div>
                      @if (erreur("largeurs." + i); as m) {
                        <span class="champ-erreur block max-w-28" [attr.data-erreur]="'largeurs.' + i">{{ m }}</span>
                      }
                    </th>
                  }
                  <th class="px-1 pb-2 align-top">
                    <button type="button" class="btn btn-secondary whitespace-nowrap" data-grille="ajouter-colonne" (click)="ajouterColonne()">
                      <app-icon name="plus" class="size-4" /> Colonne
                    </button>
                  </th>
                </tr>
              </thead>
              <tbody>
                @for (h of s.hauteurs; track $index; let j = $index) {
                  <tr>
                    <th class="px-1 py-1 align-top font-normal">
                      <div class="flex items-center gap-1">
                        <span class="text-zinc-400">{{ symboleLecture(s.lecture) }}</span>
                        <input
                          [id]="'grille-hauteur-' + j"
                          class="input w-20 text-right font-medium"
                          inputmode="decimal"
                          [ngModel]="h"
                          (ngModelChange)="majHauteur(j, $event)"
                          [attr.aria-label]="'Limite de la ligne ' + (j + 1)"
                          [attr.aria-invalid]="!!erreur('hauteurs.' + j)"
                        />
                        <button type="button" class="btn-icon" [attr.aria-label]="'Retirer la ligne ' + (j + 1)" [attr.data-retirer-ligne]="j" (click)="retirerLigne(j)">
                          <app-icon name="trash" class="size-3.5 text-zinc-400" />
                        </button>
                      </div>
                      @if (erreur("hauteurs." + j); as m) {
                        <span class="champ-erreur block max-w-28" [attr.data-erreur]="'hauteurs.' + j">{{ m }}</span>
                      }
                    </th>
                    @for (l of s.largeurs; track $index; let i = $index) {
                      <td class="px-1 py-1">
                        <input
                          [id]="'grille-prix-' + j + '-' + i"
                          [attr.data-case]="j + '-' + i"
                          class="input w-24 text-right"
                          inputmode="decimal"
                          placeholder="-"
                          [ngModel]="s.prix[j][i]"
                          (ngModelChange)="majPrix(j, i, $event)"
                          (paste)="coller($event, j, i)"
                          [attr.aria-label]="libelleCase(j, i)"
                          [attr.aria-invalid]="!!erreur('prix.' + j + '.' + i)"
                          [title]="erreur('prix.' + j + '.' + i) ?? ''"
                        />
                      </td>
                    }
                  </tr>
                }
                <tr>
                  <td class="px-1 pt-2">
                    <button type="button" class="btn btn-secondary whitespace-nowrap" data-grille="ajouter-ligne" (click)="ajouterLigne()">
                      <app-icon name="plus" class="size-4" /> Ligne
                    </button>
                  </td>
                </tr>
              </tbody>
            </table>
          </div>
          @if (erreurPrix(); as m) {
            <p class="champ-erreur" data-erreur="prix">{{ m }}</p>
          }
          <label class="block max-w-2xl text-sm">
            <span class="font-medium text-zinc-700">Coût de fabrication (formule, en euros HT)</span>
            <app-champ-expression [ngModel]="s.formuleCout" (ngModelChange)="maj({ formuleCout: $event ?? '' })" usage="formule_grille" [lignes]="1" cle="grille-cout" libelleAccessible="Coût de fabrication" />
            @if (erreur("formuleCout"); as m) {
              <span class="champ-erreur" data-erreur="formuleCout">{{ m }}</span>
            }
            <span class="mt-1 block text-xs text-zinc-500">Pour la marge affichée ; ex. 150 + 210 * largeur * hauteur / 1000000. Vide : le coût de l'article.</span>
          </label>
          <div class="flex justify-end">
            <button type="button" class="btn btn-primary" data-grille="enregistrer" [disabled]="envoi() || !modifie()" (click)="enregistrer()">
              <app-icon name="check" class="size-4" />
              {{ envoi() ? "Enregistrement…" : "Enregistrer la grille" }}
            </button>
          </div>
        </div>
      }
    } @else {
      <p class="card p-6 text-sm text-zinc-500">Chargement de la grille…</p>
    }
  `,
})
export class GrilleArticleComponent {
  private readonly service = inject(ConfigurateurAdminService);
  private readonly notifications = inject(NotificationService);

  readonly articleId = input.required<number>();

  protected readonly etat = signal<EtatGrille | null>(null);
  protected readonly saisie = signal<GrilleSaisie | null>(null);
  private readonly enregistre = signal("");
  readonly modifie = computed(() => {
    const s = this.saisie();
    return s !== null && JSON.stringify(s) !== this.enregistre();
  });
  protected readonly erreurs = signal<Record<string, string>>({});
  protected readonly envoi = signal(false);
  protected readonly symboleLecture = symboleLecture;
  protected readonly erreurPrix = computed(() => Object.entries(this.erreurs()).find(([c]) => c === "prix" || c.startsWith("prix."))?.[1] ?? null);
  private readonly unite = (code: string | undefined) => this.etat()?.questions.find((q) => q.code === code)?.unite ?? null;

  /** Change à chaque enregistrement du modèle : ses questions ont pu changer, la vue se relit
   *  (audit : elle gardait les anciennes et refusait ensuite de s'enregistrer). */
  readonly versionModele = input(0);

  constructor() {
    effect(() => {
      const id = this.articleId();
      this.versionModele();
      untracked(() => void this.charger(id));
    });
  }

  private async charger(id: number): Promise<void> {
    this.etat.set(null);
    this.saisie.set(null);
    this.erreurs.set({});
    try {
      this.poser(await this.service.lireGrille(id));
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  private poser(e: EtatGrille): void {
    const s = grilleVersSaisie(e.grille);
    this.etat.set(e);
    this.saisie.set(s);
    this.enregistre.set(JSON.stringify(s));
  }

  protected erreur(chemin: string): string | null {
    return this.erreurs()[chemin] ?? null;
  }

  protected libelleCase(j: number, i: number): string {
    const s = this.saisie();
    if (!s) return "";
    const nom = (code: string) => (this.etat()?.questions.find((q) => q.code === code)?.libelle ?? code).toLowerCase();
    return `Prix, ${nom(s.questionLargeur)} ${libelleBande(s.largeurs, i, this.unite(s.questionLargeur), s.lecture)}, ${nom(s.questionHauteur)} ${libelleBande(s.hauteurs, j, this.unite(s.questionHauteur), s.lecture)}`;
  }

  protected maj(partiel: Partial<GrilleSaisie>): void {
    this.saisie.update((s) => (s ? { ...s, ...partiel } : s));
  }

  private modifier(f: (s: GrilleSaisie) => GrilleSaisie): void {
    this.saisie.update((s) => (s ? f(s) : s));
  }

  protected majLargeur(i: number, v: string): void {
    this.modifier((s) => ({ ...s, largeurs: s.largeurs.map((x, k) => (k === i ? v : x)) }));
  }

  protected majHauteur(j: number, v: string): void {
    this.modifier((s) => ({ ...s, hauteurs: s.hauteurs.map((x, k) => (k === j ? v : x)) }));
  }

  protected majPrix(j: number, i: number, v: string): void {
    this.modifier((s) => ({ ...s, prix: s.prix.map((l, y) => (y === j ? l.map((x, k) => (k === i ? v : x)) : l)) }));
  }

  protected ajouterColonne(): void {
    this.modifier(ajouterColonne);
  }

  protected ajouterLigne(): void {
    this.modifier(ajouterLigne);
  }

  protected retirerColonne(i: number): void {
    this.modifier((s) => retirerColonne(s, i));
  }

  protected retirerLigne(j: number): void {
    this.modifier((s) => retirerLigne(s, j));
  }

  /** Un bloc copié d'un tableur remplit le tableau à partir de la case ; un nombre seul se colle normalement. */
  protected coller(ev: ClipboardEvent, j: number, i: number): void {
    const texte = ev.clipboardData?.getData("text/plain") ?? "";
    if (!estUnBloc(texte)) return;
    ev.preventDefault();
    this.modifier((s) => collerBloc(s, j, i, texte));
  }

  async enregistrer(): Promise<boolean> {
    const s = this.saisie();
    const e = this.etat();
    if (!s || !e) return false;
    const { grille, erreurs } = saisieVersGrille(s);
    this.erreurs.set(erreurs);
    if (Object.keys(erreurs).length) {
      this.notifications.erreur("Corrigez les cases signalées.");
      return false;
    }
    this.envoi.set(true);
    try {
      this.poser(await this.service.enregistrerGrille(e.articleId, grille));
      this.notifications.succes("Grille de prix enregistrée.");
      return true;
    } catch (x) {
      const erreur = versErreurApp(x);
      if (erreur.champ) this.erreurs.set({ [erreur.champ]: erreur.message });
      this.notifications.erreur(erreur.message);
      return false;
    } finally {
      this.envoi.set(false);
    }
  }
}
