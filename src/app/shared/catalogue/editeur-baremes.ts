import { ChangeDetectionStrategy, Component, input } from "@angular/core";
import { FormArray, ReactiveFormsModule } from "@angular/forms";

import { BaremeForm, creerBareme, creerCondition, creerLigneGrille, creerPalier } from "../../core/catalogue/baremes";
import { LIBELLES_OPERATEUR, OperateurCondition, SorteBareme } from "../../core/catalogue/catalogue.model";
import { ChampExpressionComponent } from "../expressions/champ-expression";
import { IconComponent } from "../icon.component";
import { ChampComponent } from "../ui/champ";

/**
 * Barèmes d'un article (règles : docs/prix.md) :
 * - vente : prix pour tous les clients (prix public, promotion datée, prix par quantité,
 *   grille à conditions) ; le moins cher de ceux qui s'appliquent est proposé ;
 * - achat : coût de l'article (le barème de plus grande priorité qui s'applique).
 * Un barème donne un prix (pour une quantité : « le cent »), un % du prix de base, des
 * paliers « à partir de N », ou une grille (lignes à conditions, prix, % ou formule).
 */
@Component({
  selector: "app-editeur-baremes",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [ReactiveFormsModule, IconComponent, ChampComponent, ChampExpressionComponent],
  template: `
    <div class="space-y-4" [formGroup]="$any(baremes().parent)">
      <div class="space-y-4" [formArrayName]="nomTableau()">
        @for (b of baremes().controls; track b; let i = $index) {
          <div class="card space-y-4 p-5" [formGroupName]="i" [attr.data-bareme]="prefixe() + '-' + i">
            @if (b.controls.partage.value) {
              <p class="text-xs">
                <span class="inline-flex rounded-full bg-amber-50 px-2 py-0.5 text-amber-800 ring-1 ring-amber-200 ring-inset" i18n="accord avec « barème »|">
                  Partagé avec d'autres articles : une modification vaut pour eux aussi
                </span>
              </p>
            }
            <div class="grid gap-4 sm:grid-cols-6">
              <app-champ class="sm:col-span-2" libelle="Nom" i18n-libelle="Nom d'un barème">
                <input [id]="prefixe() + '-nom-' + i" class="input" formControlName="nom" [placeholder]="sorte() === 'achat' ? textes.nomAchat : textes.nomVente" />
              </app-champ>
              @if (sorte() === "vente") {
                <app-champ class="sm:col-span-1" libelle="Type" i18n-libelle="Type de barème">
                  <select [id]="prefixe() + '-type-' + i" class="input" formControlName="type">
                    <option value="public" i18n="Type de barème, prix public">Public</option>
                    <option value="promotion" i18n="Type de barème">Promotion</option>
                    <option value="autre" i18n="Type de barème">Autre</option>
                  </select>
                </app-champ>
              }
              <app-champ class="sm:col-span-1" libelle="Calcul" i18n-libelle="Mode de calcul d'un barème">
                <select [id]="prefixe() + '-calcul-' + i" class="input" formControlName="calcul">
                  <option value="prix" i18n="Mode de calcul d'un barème">Prix (€)</option>
                  <option value="remise">{{ sorte() === "achat" ? textes.remiseAchat : textes.remiseVente }}</option>
                  <option value="paliers" i18n="Mode de calcul d'un barème">Par quantité</option>
                  <option value="grille" i18n="Mode de calcul d'un barème">Grille à conditions</option>
                </select>
              </app-champ>
              @if (b.controls.calcul.value === "prix" || b.controls.calcul.value === "remise") {
                <app-champ class="sm:col-span-1" libelle="Valeur" i18n-libelle requis>
                  <input [id]="prefixe() + '-valeur-' + i" class="input text-right" formControlName="valeur" inputmode="decimal" />
                </app-champ>
              }
              <div class="flex items-end justify-end" [class]="sorte() === 'vente' ? 'sm:col-span-1' : 'sm:col-span-2'">
                <button type="button" class="btn-icon" [attr.aria-label]="aria.retirerLeBareme(i + 1)" (click)="retirer(i)">
                  <app-icon name="trash" class="size-4" />
                </button>
              </div>
              <app-champ class="sm:col-span-2" libelle="Du" i18n-libelle="Date de début d'une période, du … au …">
                <input [id]="prefixe() + '-debut-' + i" type="date" class="input" formControlName="debut" />
              </app-champ>
              <app-champ class="sm:col-span-2" libelle="Au" i18n-libelle="Date de fin d'une période, du … au …">
                <input [id]="prefixe() + '-fin-' + i" type="date" class="input" formControlName="fin" />
              </app-champ>
              <app-champ class="sm:col-span-1" libelle="Prix pour (qté)" i18n-libelle aide="Ex. 100 : prix au cent." i18n-aide>
                <input [id]="prefixe() + '-pour-' + i" class="input text-right" formControlName="prixPour" inputmode="decimal" placeholder="1" />
              </app-champ>
              @if (sorte() === "vente") {
                <app-champ class="sm:col-span-1" libelle="Prix unitaire minimum (€)" i18n-libelle aide="Par unité vendue, même quand le prix est donné pour 100 ou 1000." i18n-aide>
                  <input [id]="prefixe() + '-min-' + i" class="input text-right" formControlName="prixMin" inputmode="decimal" />
                </app-champ>
              } @else {
                <app-champ class="sm:col-span-1" libelle="Priorité" i18n-libelle aide="La plus grande l'emporte." i18n-aide>
                  <input [id]="prefixe() + '-priorite-' + i" class="input text-right" formControlName="priorite" inputmode="numeric" placeholder="0" />
                </app-champ>
              }
            </div>

            @if (b.controls.calcul.value === "paliers") {
              <div formArrayName="paliers" class="space-y-2">
                @for (p of b.controls.paliers.controls; track p; let j = $index) {
                  <div class="grid items-end gap-3 sm:grid-cols-6" [formGroupName]="j" [attr.data-palier]="j">
                    <app-champ class="sm:col-span-2" libelle="À partir de (qté)" i18n-libelle="Quantité minimale d'un palier">
                      <input [id]="prefixe() + '-' + i + '-palier-' + j + '-qte'" class="input text-right" formControlName="quantiteMin" inputmode="decimal" />
                    </app-champ>
                    <app-champ class="sm:col-span-1" libelle="Type" i18n-libelle="Type de palier, prix ou remise">
                      <select [id]="prefixe() + '-' + i + '-palier-' + j + '-type'" class="input" formControlName="type">
                        <option value="prix" i18n="Type de palier">Prix (€)</option>
                        <option value="remise" i18n="remise de prix|Type de palier">Remise (%)</option>
                      </select>
                    </app-champ>
                    <app-champ class="sm:col-span-2" libelle="Valeur" i18n-libelle requis>
                      <input [id]="prefixe() + '-' + i + '-palier-' + j + '-valeur'" class="input text-right" formControlName="valeur" inputmode="decimal" />
                    </app-champ>
                    <div class="flex justify-end sm:col-span-1">
                      <button type="button" class="btn-icon" [attr.aria-label]="aria.retirerLePalier(j + 1)" (click)="retirerPalier(i, j)">
                        <app-icon name="trash" class="size-4" />
                      </button>
                    </div>
                  </div>
                }
                <button type="button" class="btn btn-secondary" [attr.data-paliers]="prefixe() + '-' + i" (click)="ajouterPalier(i)">
                  <app-icon name="plus" class="size-4" />
                  <ng-container i18n>Ajouter un palier</ng-container>
                </button>
              </div>
            }

            @if (b.controls.calcul.value === "grille") {
              <div formArrayName="lignes" class="space-y-3">
                <p class="text-xs text-zinc-500" i18n>
                  La ligne de plus grande priorité dont toutes les conditions sont vraies donne le prix ; si aucune ne s'applique, le barème ne joue pas.
                </p>
                @for (l of b.controls.lignes.controls; track l; let j = $index) {
                  <div class="space-y-3 rounded-lg border border-zinc-200 p-4" [formGroupName]="j" [attr.data-ligne-grille]="j">
                    <div formArrayName="conditions" class="space-y-2">
                      <p class="text-xs font-medium text-zinc-600">
                        @if (l.controls.conditions.length) {
                          <ng-container i18n="Début d'une ligne de grille, si … alors …">Si</ng-container>
                        } @else {
                          <ng-container i18n="Ligne de grille sans condition">Toujours (aucune condition)</ng-container>
                        }
                      </p>
                      @for (c of l.controls.conditions.controls; track c; let k = $index) {
                        <div class="grid items-start gap-2 sm:grid-cols-12" [formGroupName]="k" [attr.data-condition]="k">
                          <app-champ-expression
                            class="sm:col-span-4"
                            formControlName="operande"
                            usage="operande"
                            [lignes]="1"
                            libelleAccessible="Ce qui est comparé"
                            i18n-libelleAccessible="Partie gauche d'une condition de grille"
                            [placeholder]="codes.operande"
                            [cle]="id(i, j) + '-c' + k + '-ref'"
                          />
                          <select [id]="id(i, j) + '-c' + k + '-op'" class="input sm:col-span-2" formControlName="operateur" aria-label="Opérateur" i18n-aria-label="Opérateur d'une condition">
                            @for (o of operateurs; track o) {
                              <option [value]="o">{{ libellesOperateur[o] }}</option>
                            }
                          </select>
                          <input
                            [id]="id(i, j) + '-c' + k + '-val'"
                            class="input sm:col-span-3"
                            formControlName="valeur"
                            aria-label="Valeur"
                            i18n-aria-label="Valeur comparée d'une condition"
                            [placeholder]="c.controls.operateur.value === 'dans' ? 'ob; fixe' : ''"
                          />
                          @if (c.controls.operateur.value === "entre") {
                            <input [id]="id(i, j) + '-c' + k + '-max'" class="input sm:col-span-2" formControlName="valeurMax" aria-label="Valeur maximale" i18n-aria-label placeholder="et…" i18n-placeholder="Borne haute d'une condition « entre … et … »" />
                          }
                          <button type="button" class="btn-icon sm:col-span-1" [attr.aria-label]="aria.retirerLaCondition(k + 1)" (click)="retirerCondition(i, j, k)">
                            <app-icon name="trash" class="size-4" />
                          </button>
                        </div>
                      }
                      <button type="button" class="btn btn-secondary" [attr.data-conditions]="id(i, j)" (click)="ajouterCondition(i, j)">
                        <app-icon name="plus" class="size-4" />
                        <ng-container i18n>Ajouter une condition</ng-container>
                      </button>
                    </div>
                    <div class="grid gap-3 sm:grid-cols-6">
                      <app-champ class="sm:col-span-2" libelle="Alors" i18n-libelle="Résultat d'une ligne de grille, si … alors …">
                        <select [id]="id(i, j) + '-res'" class="input" formControlName="resultat">
                          <option value="prix" i18n="Résultat d'une ligne de grille">Prix (€)</option>
                          <option value="remise" i18n="remise de prix|Résultat d'une ligne de grille">Remise (%)</option>
                          <option value="formule" i18n="Résultat d'une ligne de grille">Formule</option>
                        </select>
                      </app-champ>
                      @if (l.controls.resultat.value === "formule") {
                        <app-champ class="sm:col-span-4" libelle="Formule (€)" i18n-libelle aide="Peut lire le prix ci-dessous : prix_base." i18n-aide="prix_base est un nom de variable, à garder tel quel">
                          <app-champ-expression formControlName="formule" usage="formule_grille" [lignes]="1" [placeholder]="codes.formule" [cle]="id(i, j) + '-formule'" />
                        </app-champ>
                        <app-champ class="sm:col-span-2" [libelle]="codes.prixBase">
                          <input [id]="id(i, j) + '-val'" class="input text-right" formControlName="valeur" inputmode="decimal" />
                        </app-champ>
                      } @else {
                        <app-champ class="sm:col-span-2" libelle="Valeur" i18n-libelle requis>
                          <input [id]="id(i, j) + '-val'" class="input text-right" formControlName="valeur" inputmode="decimal" />
                        </app-champ>
                      }
                      <app-champ class="sm:col-span-1" libelle="Priorité" i18n-libelle>
                        <input [id]="id(i, j) + '-prio'" class="input text-right" formControlName="priorite" inputmode="numeric" placeholder="0" />
                      </app-champ>
                      <div class="flex items-end justify-end" [class]="l.controls.resultat.value === 'formule' ? 'sm:col-span-3' : 'sm:col-span-1'">
                        <button type="button" class="btn-icon" [attr.aria-label]="aria.retirerLaLigne(j + 1)" (click)="retirerLigne(i, j)">
                          <app-icon name="trash" class="size-4" />
                        </button>
                      </div>
                    </div>
                  </div>
                }
                <button type="button" class="btn btn-secondary" [attr.data-lignes-grille]="prefixe() + '-' + i" (click)="ajouterLigne(i)">
                  <app-icon name="plus" class="size-4" />
                  <ng-container i18n="Bouton qui ajoute une ligne à une grille de prix">Ajouter une ligne</ng-container>
                </button>
              </div>
            }
          </div>
        }
        <button type="button" class="btn btn-secondary" [attr.data-baremes]="prefixe()" (click)="ajouter()">
          <app-icon name="plus" class="size-4" />
          @if (sorte() === "achat") {
            <ng-container i18n>Ajouter un barème d'achat</ng-container>
          } @else {
            <ng-container i18n>Ajouter un prix pour tous</ng-container>
          }
        </button>
      </div>
    </div>
  `,
})
export class EditeurBaremesComponent {
  /** Libellés accessibles avec une valeur : `aria-label` interpolé et balisé n'est pas rendu par Angular (docs/i18n.md). */
  protected readonly aria = {
    retirerLeBareme: (rang: string | number) => $localize`Retirer le barème ${rang}:rang:`,
    retirerLePalier: (rang: string | number) => $localize`Retirer le palier ${rang}:rang:`,
    retirerLaCondition: (rang: string | number) => $localize`Retirer la condition ${rang}:rang:`,
    retirerLaLigne: (rang: string | number) => $localize`:Retirer la ligne n d'une grille:Retirer la ligne ${rang}:rang:`,
  };
  readonly baremes = input.required<FormArray<BaremeForm>>();
  readonly sorte = input.required<SorteBareme>();
  /** Nom du tableau dans le formulaire parent (formArrayName). */
  readonly nomTableau = input.required<string>();
  /** Préfixe des identifiants (tests, étiquettes). */
  readonly prefixe = input("bar");

  protected readonly operateurs = Object.keys(LIBELLES_OPERATEUR) as OperateurCondition[];
  protected readonly libellesOperateur = LIBELLES_OPERATEUR;
  /** Noms de variables et formules d'exemple : du code, qui ne se traduit pas. */
  protected readonly codes = { operande: "quantite, client.tarif…", formule: "prix_base * 2", prixBase: "prix_base (€)" };
  protected readonly textes = {
    nomAchat: $localize`:Exemple de nom d'un barème d'achat:Prix d'achat`,
    nomVente: $localize`:Exemple de nom d'un barème de vente:Prix pour tous`,
    remiseAchat: $localize`:remise de prix|Mode de calcul d'un barème d'achat:Remise sur le prix d'achat (%)`,
    remiseVente: $localize`:remise de prix|Mode de calcul d'un barème de vente:Remise sur le prix de base (%)`,
  };

  /** Identifiant d'une ligne de grille : bar-0-l1. */
  protected id(i: number, j: number): string {
    return `${this.prefixe()}-${i}-l${j}`;
  }

  protected ajouter(): void {
    this.baremes().push(creerBareme(this.sorte()));
    this.baremes().markAsDirty();
  }

  protected retirer(i: number): void {
    this.baremes().removeAt(i);
    this.baremes().markAsDirty();
  }

  protected ajouterPalier(i: number): void {
    const paliers = this.baremes().at(i).controls.paliers;
    paliers.push(creerPalier());
    paliers.markAsDirty();
  }

  protected retirerPalier(i: number, j: number): void {
    const paliers = this.baremes().at(i).controls.paliers;
    paliers.removeAt(j);
    paliers.markAsDirty();
  }

  protected ajouterLigne(i: number): void {
    const lignes = this.baremes().at(i).controls.lignes;
    lignes.push(creerLigneGrille());
    lignes.markAsDirty();
  }

  protected retirerLigne(i: number, j: number): void {
    const lignes = this.baremes().at(i).controls.lignes;
    lignes.removeAt(j);
    lignes.markAsDirty();
  }

  protected ajouterCondition(i: number, j: number): void {
    const conditions = this.baremes().at(i).controls.lignes.at(j).controls.conditions;
    conditions.push(creerCondition());
    conditions.markAsDirty();
  }

  protected retirerCondition(i: number, j: number, k: number): void {
    const conditions = this.baremes().at(i).controls.lignes.at(j).controls.conditions;
    conditions.removeAt(k);
    conditions.markAsDirty();
  }
}
