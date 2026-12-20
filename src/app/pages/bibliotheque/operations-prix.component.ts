import { ChangeDetectionStrategy, Component, computed, inject, OnInit, signal } from "@angular/core";
import { ActivatedRoute } from "@angular/router";

import { optionsIndentees } from "../../core/catalogue/arbre.logique";
import { CatalogueService } from "../../core/catalogue/catalogue.service";
import { ApercuOperation, Arrondi, CiblesOperation, ModeCalcul, OperationPrix, SaisieOperation } from "../../core/catalogue/operations-prix.model";
import {
  articlesDesCodes,
  ecartPourcent,
  etatLisible,
  resumeCalcul,
  resumeCibles,
  resumeGenres,
  valeurLisible,
} from "../../core/catalogue/operations-prix.logique";
import { OperationsPrixService } from "../../core/catalogue/operations-prix.service";
import { versErreurApp } from "../../core/commande";
import { ModeleResume } from "../../core/configurateur/admin.model";
import { ConfigurateurAdminService } from "../../core/configurateur/admin.service";
import { aujourdhui } from "../../shared/catalogue/simulateur-prix";
import { IconComponent } from "../../shared/icon.component";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { NotificationService } from "../../shared/ui/notifications";
import { formaterDate } from "../../core/i18n/dates";
import { localeCourante } from "../../core/i18n/langue";
import { selonNombre } from "../../core/i18n/pluriel";

const prixChanges = (n: number) =>
  selonNombre(n, {
    one: $localize`:Opération sur les prix appliquée:${n}:nombre: prix changé.`,
    other: $localize`:Opération sur les prix appliquée:${n}:nombre: prix changés.`,
  });

/** Bilan de l'annulation d'une opération : les prix rétablis, et ceux gardés parce que changés depuis. */
function bilanAnnulation(retablis: number, gardes: number): string {
  if (!gardes)
    return selonNombre(retablis, {
      one: $localize`:Opération sur les prix annulée:${retablis}:nombre: prix rétabli.`,
      other: $localize`:Opération sur les prix annulée:${retablis}:nombre: prix rétablis.`,
    });
  return selonNombre(retablis, {
    one: $localize`:Opération sur les prix annulée, avec des prix gardés:${retablis}:nombre: prix rétabli ; ${gardes}:gardes: gardé(s) (changé(s) depuis).`,
    other: $localize`:Opération sur les prix annulée, avec des prix gardés:${retablis}:nombre: prix rétablis ; ${gardes}:gardes: gardé(s) (changé(s) depuis).`,
  });
}

const CIBLES: [keyof CiblesOperation, string][] = [
  ["vente", $localize`:Prix visés par une opération sur les prix, case à cocher:Prix de vente`],
  ["achat", $localize`:Prix visés par une opération sur les prix, case à cocher:Prix d'achat (et celui du fournisseur principal)`],
  ["coefficient", $localize`:Prix visés par une opération sur les prix, case à cocher:Coefficients (articles vendus par coefficient)`],
  ["baremes", $localize`:Prix visés par une opération sur les prix, case à cocher. Cote, dimension d'un article:Barèmes et tableaux de prix (par quantité, par cote)`],
  ["listes", $localize`:Prix visés par une opération sur les prix, case à cocher:Listes de prix (prix nets)`],
];

/**
 * Bibliothèque › Opérations sur les prix (étape U6) : une hausse, une baisse ou un arrondi de
 * nombreux prix en une fois. Aperçu avant d'écrire (prix changés, écartés et pourquoi, devis
 * ouverts touchés), copie de la base, date d'effet (programmée), annulation.
 * `?famille=…`, `?modele=…`, `?articles=1,2` pré-remplissent la sélection.
 */
@Component({
  selector: "app-operations-prix",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [IconComponent, PageHeaderComponent],
  template: `
    <app-page-header
      title="Opérations sur les prix"
      i18n-title
      i18n-subtitle
      subtitle="Augmenter, baisser ou arrondir de nombreux prix en une fois : aperçu avant d'écrire, copie de la base, date d'effet, annulation."
    />

    @if (echecs().length) {
      <div class="mb-4 flex gap-3 rounded-lg border border-red-200 bg-red-50 p-4 text-sm text-red-800" role="alert" data-operation="echecs">
        <app-icon name="alert-circle" class="size-5 text-red-600" />
        <div>
          <p class="font-medium" i18n>Opération(s) programmée(s) non appliquée(s) à l'ouverture :</p>
          @for (o of echecs(); track o.id) {
            <p i18n="Opération sur les prix non appliquée, et pourquoi">« {{ o.libelle // i18n(ph="operation") }} » : {{ o.bilan?.echec?.motif // i18n(ph="motif") }}</p>
          }
          <p class="mt-1 text-xs" i18n>Corrigez la cause, puis « Appliquer maintenant », ou annulez-la.</p>
        </div>
      </div>
    }

    <div class="grid items-start gap-6 xl:grid-cols-2">
      <section class="card space-y-5 p-6" data-operation="formulaire" aria-labelledby="op-titre">
        <h2 id="op-titre" class="text-base font-semibold text-zinc-900" i18n="Opération sur les prix">Nouvelle opération</h2>
        <label class="block text-sm">
          <span class="font-medium text-zinc-700" i18n="Nom d'une opération sur les prix">Nom</span>
          <input id="op-libelle" class="input mt-1" autocomplete="off" placeholder="Ex. Hausse menuiseries 2027" i18n-placeholder [value]="libelle()" (input)="libelle.set($any($event.target).value); oublier()" />
          @if (erreur("libelle"); as e) {
            <span class="champ-erreur" data-erreur="libelle">{{ e }}</span>
          }
        </label>

        <fieldset class="space-y-3">
          <legend class="text-sm font-semibold text-zinc-900" i18n>1. Les articles</legend>
          <div class="grid gap-3 sm:grid-cols-2">
            <label class="block text-sm">
              <span class="text-zinc-700" i18n>Famille (et ses sous-familles)</span>
              <select id="op-famille" class="input mt-1" [value]="familleId() ?? ''" (change)="familleId.set(+$any($event.target).value || null); oublier()">
                <!-- [selected] sur chaque option : la valeur posée avant l'arrivée des options se
                     perdait (audit : « Préparer » depuis une famille affichait « Toutes »). -->
                <option value="" [selected]="familleId() === null" i18n="Option, toutes les familles d'articles">Toutes</option>
                @for (f of familles(); track f.id) {
                  <option [value]="f.id" [selected]="f.id === familleId()">{{ f.libelle }}</option>
                }
              </select>
            </label>
            <label class="block text-sm">
              <span class="text-zinc-700" i18n>Modèle de configuration</span>
              <select id="op-modele" class="input mt-1" [value]="modeleId() ?? ''" (change)="choisirModele(+$any($event.target).value || null)">
                <option value="" [selected]="modeleId() === null" i18n="Option, aucun modèle de configuration">Aucun</option>
                @for (m of modeles(); track m.id) {
                  <option [value]="m.id" [selected]="m.id === modeleId()">{{ m.nom }}</option>
                }
              </select>
            </label>
          </div>
          <label class="block text-sm">
            <span class="text-zinc-700" i18n>Articles (codes, séparés par des virgules ou collés en colonne)</span>
            <textarea id="op-articles" rows="2" class="input mt-1 font-mono" [placeholder]="exemples.codes" [value]="codes()" (input)="codes.set($any($event.target).value); oublier()"></textarea>
            @if (codesLus().inconnus.length) {
              <span class="champ-erreur" data-op-inconnus i18n="Codes d'articles inconnus">Codes inconnus : {{ codesLus().inconnus.join(", ") // i18n(ph="codes") }}</span>
            }
          </label>
          <label class="block text-sm">
            <span class="text-zinc-700" i18n>Condition sur l'article (facultative)</span>
            <input
              id="op-condition"
              class="input mt-1 font-mono"
              autocomplete="off"
              [placeholder]="exemples.condition"
              [value]="condition()"
              (input)="condition.set($any($event.target).value); oublier()"
            />
            @if (erreur("selection.condition"); as e) {
              <span class="champ-erreur" data-erreur="selection.condition">{{ e }}</span>
            }
          </label>
          @if (erreur("selection"); as e) {
            <p class="champ-erreur" data-erreur="selection">{{ e }}</p>
          }
        </fieldset>

        <fieldset class="space-y-2">
          <legend class="text-sm font-semibold text-zinc-900" i18n>2. Les prix</legend>
          @for (c of cibles; track c[0]) {
            <label class="flex items-center gap-2 text-sm text-zinc-700">
              <input type="checkbox" class="size-4 accent-brand-600" [id]="'op-' + c[0]" [checked]="choix()[c[0]]" (change)="cocher(c[0], $any($event.target).checked)" />
              {{ c[1] }}
            </label>
          }
          @if (modeleId()) {
            <label class="flex items-center gap-2 text-sm text-zinc-700">
              <input type="checkbox" class="size-4 accent-brand-600" id="op-reponses" [checked]="choix().reponses" (change)="cocher('reponses', $any($event.target).checked)" />
              <ng-container i18n="Prix visés par une opération sur les prix, configurateur">Plus-values des réponses du modèle</ng-container>
            </label>
          }
          @if (erreur("cibles") ?? erreur("cibles.reponses"); as e) {
            <p class="champ-erreur" data-erreur="cibles">{{ e }}</p>
          }
        </fieldset>

        <fieldset class="space-y-3">
          <legend class="text-sm font-semibold text-zinc-900" i18n>3. Le calcul</legend>
          <div class="grid gap-3 sm:grid-cols-2">
            <label class="block text-sm">
              <span class="text-zinc-700" i18n="Suivi d'un choix, un pourcentage, un montant ou une formule">Changer de</span>
              <select id="op-mode" class="input mt-1" [value]="mode()" (change)="mode.set($any($event.target).value); oublier()">
                <option value="pourcent" i18n>Un pourcentage</option>
                <option value="montant" i18n>Un montant en euros</option>
                <option value="formule" i18n>Une formule du nouveau prix</option>
              </select>
            </label>
            @if (mode() !== "formule") {
              <label class="block text-sm">
                <span class="text-zinc-700">
                  @if (mode() === "pourcent") {
                    <ng-container i18n>Pourcentage (négatif : une baisse)</ng-container>
                  } @else {
                    <ng-container i18n>Montant HT (négatif : une baisse)</ng-container>
                  }
                </span>
                <input id="op-valeur" class="input mt-1 text-right tabular-nums" inputmode="decimal" autocomplete="off" placeholder="5 ou -2,5" i18n-placeholder="Exemples de valeurs, un nombre décimal" [value]="valeur()" (input)="valeur.set($any($event.target).value); oublier()" />
                @if (erreur("calcul.valeur"); as e) {
                  <span class="champ-erreur" data-erreur="calcul.valeur">{{ e }}</span>
                }
              </label>
            }
          </div>
          @if (mode() === "formule") {
            <label class="block text-sm">
              <span class="text-zinc-700" i18n>Nouveau prix, en euros</span>
              <input id="op-formule" class="input mt-1 font-mono" autocomplete="off" [placeholder]="exemples.formule" [value]="formule()" (input)="formule.set($any($event.target).value); oublier()" />
              <span class="mt-1 block text-xs text-zinc-500" i18n="Aide de la formule. prix, cout et article sont des noms de variables à ne pas traduire">prix : l'ancien prix à l'unité (ou le coefficient), même pour un barème au cent ; cout : le prix d'achat unitaire ; article.… : ses propriétés. Jamais sous 0.</span>
              @if (erreur("calcul.formule"); as e) {
                <span class="champ-erreur" data-erreur="calcul.formule">{{ e }}</span>
              }
            </label>
          }
          <label class="block text-sm sm:w-1/2">
            <span class="text-zinc-700" i18n>Arrondi</span>
            <select id="op-arrondi" class="input mt-1" [value]="arrondi()" (change)="arrondi.set($any($event.target).value); oublier()">
              <option value="aucun" i18n="Arrondi d'un prix">Sans arrondi</option>
              <option value="centime" i18n="Arrondi d'un prix">Au centime</option>
              <option value="dixieme" i18n="Arrondi d'un prix">À 0,10 €</option>
              <option value="euro" i18n="Arrondi d'un prix">À l'euro</option>
              <option value="fin90" i18n="Arrondi d'un prix, au prix finissant par 90 centimes juste au-dessus">Finir en ,90 (au-dessus)</option>
            </select>
          </label>
        </fieldset>

        <fieldset class="space-y-3">
          <legend class="text-sm font-semibold text-zinc-900" i18n>4. Quand</legend>
          <label class="block text-sm sm:w-1/2">
            <span class="text-zinc-700" i18n>Date d'effet</span>
            <input id="op-date" type="date" class="input mt-1" [min]="aujourdhui" [value]="dateEffet()" (change)="dateEffet.set($any($event.target).value || aujourdhui)" />
            @if (erreur("dateEffet"); as e) {
              <span class="champ-erreur" data-erreur="dateEffet">{{ e }}</span>
            }
          </label>
          @if (dateEffet() > aujourdhui) {
            <p class="text-xs text-zinc-500" i18n="accord avec « opération »|Opération sur les prix à une date future">Programmée : appliquée à l'ouverture de l'application à partir de cette date, sur les prix de ce jour-là.</p>
          }
          @if (modeleId() || choix().baremes) {
            <label class="flex items-start gap-2 text-sm text-zinc-700">
              <input type="checkbox" class="mt-0.5 size-4 accent-brand-600" id="op-publier" [checked]="publier()" (change)="publier.set($any($event.target).checked)" />
              <ng-container i18n>Accepter les nouveaux prix des cas de test et publier les modèles de configuration touchés (sinon, seul leur brouillon change)</ng-container>
            </label>
          }
        </fieldset>

        <div class="flex flex-wrap gap-2 border-t border-zinc-100 pt-4">
          <button type="button" class="btn btn-secondary" data-action="apercu-operation-prix" [disabled]="calcul()" (click)="voirApercu()">
            <app-icon name="search" class="size-4" />
            <ng-container i18n="Bouton qui calcule l'aperçu d'une opération sur les prix">Aperçu</ng-container>
          </button>
          @if (apercu(); as a) {
            <button type="button" class="btn btn-primary" data-action="creer-operation-prix" [disabled]="calcul() || a.nombre === 0" (click)="creer()">
              <app-icon name="check" class="size-4" />
              @if (dateEffet() > aujourdhui) {
                <ng-container i18n="Bouton, opération sur les prix">Programmer au {{ dateLisible(dateEffet()) // i18n(ph="date") }}</ng-container>
              } @else {
                <ng-container i18n="Bouton, opération sur les prix">{a.nombre, plural, one {Appliquer à {{ a.nombre // i18n(ph="nombre") }} prix} other {Appliquer à {{ a.nombre // i18n(ph="nombre") }} prix}}</ng-container>
              }
            </button>
          }
        </div>
      </section>

      @if (apercu(); as a) {
        <section class="card space-y-4 p-6" data-operation="apercu" aria-label="Aperçu de l'opération" i18n-aria-label>
          <div>
            <h2 class="text-base font-semibold text-zinc-900" data-apercu-resume>
              <ng-container i18n="Aperçu d'une opération sur les prix, suivi du nombre de prix par genre"
                >{a.nombre, plural, =0 {Aucun prix ne change} one {{{ a.nombre // i18n(ph="nombre") }} prix change : {{ resumeGenres(a.parGenre) // i18n(ph="genres") }}} other {{{ a.nombre // i18n(ph="nombre") }} prix changent : {{ resumeGenres(a.parGenre) // i18n(ph="genres") }}}}</ng-container
              >
            </h2>
            <p class="mt-1 text-xs text-zinc-500" i18n="Aperçu d'une opération sur les prix">
              Rien n'est encore écrit.
              {a.inchanges, plural, =0 {} one {{{ a.inchanges // i18n(ph="nombre") }} prix restent identiques après le calcul.} other {{{ a.inchanges // i18n(ph="nombre") }} prix restent identiques après le calcul.}}
            </p>
          </div>
          @if (a.lignes.length) {
            <div class="max-h-96 overflow-auto">
              <table class="data-table" data-apercu="lignes">
                <thead>
                  <tr>
                    <th i18n="Colonne, le prix changé">Prix</th>
                    <th class="text-right" i18n="Colonne, prix avant l'opération">Avant</th>
                    <th class="text-right" i18n="Colonne, prix après l'opération">Après</th>
                    <th class="text-right" i18n="Colonne, écart en pourcentage">Écart</th>
                  </tr>
                </thead>
                <tbody>
                  @for (l of a.lignes; track l.genre + l.objetId) {
                    <tr [attr.data-apercu-ligne]="l.libelle">
                      <td>{{ l.libelle }}</td>
                      <td class="text-right tabular-nums">{{ valeurLisible(l.genre, l.ancien) }}</td>
                      <td class="text-right font-medium tabular-nums" data-apercu-nouveau>{{ valeurLisible(l.genre, l.nouveau) }}</td>
                      <td class="text-right text-xs text-zinc-500 tabular-nums">{{ ecartPourcent(l) }}</td>
                    </tr>
                  }
                </tbody>
              </table>
            </div>
            @if (a.nombre > a.lignes.length) {
              <p class="text-xs text-zinc-500" i18n="Prix affichés dans l'aperçu, sur le nombre total">Les {{ a.lignes.length // i18n(ph="affiches") }} premiers sur {{ a.nombre // i18n(ph="total") }}.</p>
            }
          }
          @if (a.documents.length) {
            <div class="rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" data-apercu="documents">
              <p class="font-medium" i18n="Aperçu d'une opération sur les prix, documents ouverts touchés et leur écart total">
                {a.documents.length, plural, one {{{ a.documents.length // i18n(ph="nombre") }} devis ou commande(s) en cours contiennent ces articles : {{ signe(totalDocuments(a)) // i18n(ph="ecart") }} HT s'ils étaient rechiffrés.} other {{{ a.documents.length // i18n(ph="nombre") }} devis ou commande(s) en cours contiennent ces articles : {{ signe(totalDocuments(a)) // i18n(ph="ecart") }} HT s'ils étaient rechiffrés.}}
              </p>
              <p class="mt-1 text-xs" i18n>
                Estimation sur les prix de vente fixes et par coefficient ; les barèmes et les listes de prix ne sont pas comptés. Leurs lignes gardent leur prix ;
                « Configurer » ou un nouveau choix de l'article reprend le nouveau.
              </p>
              <ul class="mt-2 space-y-0.5">
                @for (d of a.documents; track d.id) {
                  <li [attr.data-apercu-document]="d.id" i18n="Document ouvert touché par une opération sur les prix, et son écart">{d.type, select, devis {Devis} other {Commande}} {{ d.numero ?? brouillon // i18n(ph="numero") }}, {{ d.client // i18n(ph="client") }} : {{ signe(d.ecart) // i18n(ph="ecart") }} HT</li>
                }
              </ul>
            </div>
          }
          @if (a.modeles.length) {
            <p class="text-sm text-zinc-700" data-apercu="modeles" i18n="Aperçu d'une opération sur les prix, modèles de configuration touchés">
              Modèles de configuration touchés : {{ a.modeles.join(", ") // i18n(ph="modeles") }}.
              {publier(), select, true {Leurs cas de test prendront les nouveaux prix et ils seront publiés.} other {Seul leur brouillon change : publiez-les ensuite.}}
            </p>
          }
          @if (a.ecartes.length) {
            <details class="text-sm" data-apercu="ecartes">
              <summary class="cursor-pointer text-zinc-600" i18n
                >{a.ecartes.length, plural, one {{{ a.ecartes.length // i18n(ph="nombre") }} prix écartés, et pourquoi} other {{{ a.ecartes.length // i18n(ph="nombre") }} prix écartés, et pourquoi}}</summary
              >
              <ul class="mt-2 space-y-0.5 text-zinc-600">
                @for (e of a.ecartes; track $index) {
                  <li i18n="Prix écarté par une opération sur les prix, et pourquoi">{{ e.libelle // i18n(ph="prix") }} : {{ e.motif // i18n(ph="motif") }}</li>
                }
              </ul>
            </details>
          }
        </section>
      }
    </div>

    <section class="card mt-6 p-6" data-operation="historique" aria-labelledby="op-historique">
      <h2 id="op-historique" class="mb-3 text-base font-semibold text-zinc-900" i18n="opérations sur les prix|Liste des opérations sur les prix">Opérations</h2>
      @if (!operations().length) {
        <p class="text-sm text-zinc-500" i18n>Aucune opération pour l'instant.</p>
      } @else {
        <table class="data-table">
          <thead>
            <tr>
              <th i18n="Colonne, nom de l'opération">Nom</th>
              <th i18n="Colonne, calcul de l'opération">Calcul</th>
              <th i18n="Colonne, prix visés par l'opération">Prix</th>
              <th i18n="Colonne, état de l'opération">État</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            @for (o of operations(); track o.id) {
              <tr [attr.data-operation-ligne]="o.libelle" [attr.data-etat-operation]="o.etat">
                <td class="font-medium text-zinc-900">{{ o.libelle }}</td>
                <td class="text-sm">{{ resumeCalcul(o.calcul) }}</td>
                <td class="text-sm">
                  @if (o.bilan?.appliques) {
                    <ng-container i18n="Prix visés par une opération, et nombre de prix changés">{{ resumeCibles(o.cibles) // i18n(ph="prix") }} ({{ o.bilan?.appliques // i18n(ph="nombre") }})</ng-container>
                  } @else {
                    {{ resumeCibles(o.cibles) }}
                  }
                </td>
                <td class="text-sm" [class.text-red-700]="!!o.bilan?.echec && o.etat === 'programmee'" data-etat-lisible>{{ etatLisible(o) }}</td>
                <td class="text-right whitespace-nowrap">
                  <button type="button" class="text-sm font-medium text-brand-700 hover:underline" [attr.data-voir-operation]="o.id" (click)="basculerDetail(o.id)">
                    @if (detail()?.id === o.id) {
                      <ng-container i18n="Bouton qui ferme le détail d'une opération">Fermer</ng-container>
                    } @else {
                      <ng-container i18n="Bouton qui ouvre le détail d'une opération">Voir</ng-container>
                    }
                  </button>
                  @if (o.etat === "programmee") {
                    <button type="button" class="ml-3 text-sm font-medium text-brand-700 hover:underline" data-action="appliquer-operation-prix" (click)="appliquer(o)" i18n>Appliquer maintenant</button>
                  }
                  @if (o.etat !== "annulee") {
                    <button type="button" class="ml-3 text-sm text-zinc-600 hover:underline" data-action="annuler-operation-prix" (click)="annuler(o)" i18n="annuler un document|Bouton qui annule une opération sur les prix et rétablit les anciens prix">Annuler</button>
                  }
                </td>
              </tr>
              @if (detail()?.id === o.id) {
                <tr>
                  <td colspan="5" class="bg-zinc-50">
                    <div class="space-y-2 p-2 text-sm" [attr.data-detail-operation]="o.id">
                      @if (o.sauvegarde) {
                        <p class="text-xs text-zinc-500" i18n="Fichier de sauvegarde fait avant l'opération">Copie de la base faite avant : {{ o.sauvegarde // i18n(ph="fichier") }} (Paramètres › Sauvegarde).</p>
                      }
                      @for (p of o.bilan?.publies ?? []; track p) {
                        <p class="text-xs text-zinc-700" i18n="accord avec « modèle »|Modèle de configuration publié par l'opération">Publié : {{ p // i18n(ph="modele") }}</p>
                      }
                      @for (p of o.bilan?.refusPublication ?? []; track p) {
                        <p class="text-xs text-red-700" i18n="accord avec « modèle »|Modèle de configuration non publié, et pourquoi">Non publié : {{ p // i18n(ph="modele") }}</p>
                      }
                      <ul class="space-y-0.5">
                        @for (l of detail()?.lignes ?? []; track $index) {
                          <li [attr.data-ligne-etat]="l.etat" i18n="Prix changé par une opération, avant et après, et son état">
                            {{ l.libelle // i18n(ph="prix") }} : {{ valeurLisible(l.genre, l.ancien) // i18n(ph="avant") }} → {{ valeurLisible(l.genre, l.nouveau) // i18n(ph="apres") }}
                            {l.etat, select, appliquee {} annulee {<span class="text-xs text-zinc-500">(rétabli)</span>} gardee {<span class="text-xs text-zinc-500">({{ l.motif // i18n(ph="motif") }})</span>} other {<span class="text-xs text-zinc-500">(non écrit : {{ l.motif // i18n(ph="motif") }})</span>}}
                          </li>
                        }
                      </ul>
                      @if (o.etat === "programmee") {
                        <p class="text-xs text-zinc-500" i18n="accord avec « opération »|Opération sur les prix à une date future">Programmée : les prix seront calculés le jour venu.</p>
                      }
                    </div>
                  </td>
                </tr>
              }
            }
          </tbody>
        </table>
      }
    </section>
  `,
})
export class OperationsPrixComponent implements OnInit {
  private readonly service = inject(OperationsPrixService);
  private readonly catalogue = inject(CatalogueService);
  private readonly admin = inject(ConfigurateurAdminService);
  private readonly route = inject(ActivatedRoute);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);

  protected readonly aujourdhui = aujourdhui();
  protected readonly cibles = CIBLES;
  protected readonly libelle = signal("");
  protected readonly familleId = signal<number | null>(null);
  protected readonly modeleId = signal<number | null>(null);
  protected readonly codes = signal("");
  protected readonly condition = signal("");
  protected readonly choix = signal<CiblesOperation>({ vente: true, achat: false, coefficient: false, baremes: false, listes: false, reponses: false });
  protected readonly mode = signal<ModeCalcul>("pourcent");
  protected readonly valeur = signal("");
  protected readonly formule = signal("");
  protected readonly arrondi = signal<Arrondi>("aucun");
  protected readonly dateEffet = signal(aujourdhui());
  protected readonly publier = signal(false);

  protected readonly apercu = signal<ApercuOperation | null>(null);
  protected readonly erreurs = signal<Record<string, string>>({});
  protected readonly calcul = signal(false);
  protected readonly operations = signal<OperationPrix[]>([]);
  protected readonly detail = signal<OperationPrix | null>(null);
  protected readonly modeles = signal<ModeleResume[]>([]);

  protected readonly familles = computed(() => optionsIndentees(this.catalogue.familles()));
  protected readonly codesLus = computed(() => articlesDesCodes(this.codes(), this.catalogue.articles()));
  /** Opérations programmées qui ont échoué à l'ouverture de l'application (audit). */
  protected readonly echecs = computed(() => this.operations().filter((o) => o.etat === "programmee" && !!o.bilan?.echec));

  protected readonly valeurLisible = valeurLisible;
  protected readonly ecartPourcent = ecartPourcent;
  protected readonly resumeGenres = resumeGenres;
  protected readonly resumeCalcul = resumeCalcul;
  protected readonly resumeCibles = resumeCibles;
  protected readonly etatLisible = etatLisible;
  /** Exemples de saisie : des codes d'articles et des expressions, qui ne se traduisent pas. */
  protected readonly exemples = {
    codes: "MO-POSE, MO-ATE",
    condition: "'BOIS' IN article.familles AND article.essence = 'chene'", // i18n-ignorer
    formule: "round(prix * 1.04, 1) - 0.10",
  };
  /** Document ouvert sans numéro. */
  protected readonly brouillon = $localize`:Document sans numéro:brouillon`;

  async ngOnInit(): Promise<void> {
    const p = this.route.snapshot.queryParamMap;
    this.familleId.set(Number(p.get("famille")) || null);
    this.modeleId.set(Number(p.get("modele")) || null);
    if (this.modeleId()) this.choix.set({ vente: false, achat: false, coefficient: false, baremes: true, listes: false, reponses: true });
    try {
      if (!this.catalogue.articles().length) await this.catalogue.charger();
      const ids = (p.get("articles") ?? "").split(",").map(Number).filter((n) => n > 0);
      if (ids.length) this.codes.set(this.catalogue.articles().filter((a) => ids.includes(a.id)).map((a) => a.code).join(", "));
      const [modeles, operations] = await Promise.all([this.admin.listerModeles(), this.service.lister()]);
      this.modeles.set(modeles);
      this.operations.set(operations);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected erreur(champ: string): string | null {
    return this.erreurs()[champ] ?? null;
  }

  /** Un choix a changé : l'aperçu n'est plus à jour. */
  protected oublier(): void {
    this.apercu.set(null);
    this.erreurs.set({});
  }

  protected cocher(cle: keyof CiblesOperation, valeur: boolean): void {
    this.choix.update((c) => ({ ...c, [cle]: valeur }));
    this.oublier();
  }

  protected choisirModele(id: number | null): void {
    this.modeleId.set(id);
    if (!id) this.choix.update((c) => ({ ...c, reponses: false }));
    this.oublier();
  }

  protected dateLisible(d: string): string {
    return formaterDate(d, "courte");
  }

  /** « + 5,80 € », « − 2,00 € » (centimes). */
  protected signe(centimes: number): string {
    const t = (Math.abs(centimes) / 100).toLocaleString(localeCourante(), { style: "currency", currency: "EUR" });
    return `${centimes < 0 ? "−" : "+"} ${t}`;
  }

  protected totalDocuments(a: ApercuOperation): number {
    return a.documents.reduce((s, d) => s + d.ecart, 0);
  }

  private saisie(): SaisieOperation {
    const condition = this.condition().trim();
    return {
      libelle: this.libelle().trim(),
      selection: { familleId: this.familleId(), articleIds: this.codesLus().ids, modeleId: this.modeleId(), condition: condition || null },
      cibles: { ...this.choix(), reponses: !!this.modeleId() && this.choix().reponses },
      calcul: { mode: this.mode(), valeur: this.mode() === "formule" ? null : this.valeur().trim() || null, formule: this.mode() === "formule" ? this.formule().trim() || null : null, arrondi: this.arrondi() },
      dateEffet: this.dateEffet() || null,
      publierModeles: this.publier(),
    };
  }

  private montrer(e: unknown): void {
    const erreur = versErreurApp(e);
    if (erreur.champ) this.erreurs.set({ [erreur.champ]: erreur.message });
    else this.notifications.erreur(erreur.message);
  }

  protected async voirApercu(): Promise<void> {
    this.erreurs.set({});
    if (this.codesLus().inconnus.length) return;
    this.calcul.set(true);
    try {
      this.apercu.set(await this.service.apercu(this.saisie()));
    } catch (e) {
      this.apercu.set(null);
      this.montrer(e);
    } finally {
      this.calcul.set(false);
    }
  }

  protected async creer(): Promise<void> {
    const a = this.apercu();
    if (!a) return;
    const programmee = this.dateEffet() > this.aujourdhui;
    const ok = await this.confirmation.confirmer({
      titre: programmee ? this.titreProgrammer(this.libelle().trim()) : this.titreChanger(a.nombre),
      message: programmee
        ? $localize`Les prix seront calculés et écrits à l'ouverture de l'application à partir du ${this.dateLisible(this.dateEffet())}:date:.`
        : $localize`Une copie de la base est faite d'abord ; l'opération pourra être annulée tant que les prix n'ont pas changé depuis.`,
      libelleConfirmer: programmee
        ? $localize`:Bouton qui programme une opération sur les prix:Programmer`
        : $localize`:Bouton qui applique une opération sur les prix:Appliquer`,
    });
    if (!ok) return;
    this.calcul.set(true);
    try {
      const o = await this.service.creer(this.saisie());
      this.notifications.succes(
        o.etat === "appliquee" ? prixChanges(o.bilan?.appliques ?? 0) : $localize`Opération programmée au ${this.dateLisible(o.dateEffet)}:date:.`,
      );
      for (const r of o.bilan?.refusPublication ?? []) this.notifications.erreur($localize`:Modèle de configuration non publié:Publication impossible : ${r}:motif:`);
      this.apercu.set(null);
      this.libelle.set("");
      await this.recharger();
      this.detail.set(await this.service.lire(o.id));
    } catch (e) {
      this.montrer(e);
    } finally {
      this.calcul.set(false);
    }
  }

  private titreProgrammer(nom: string): string {
    return nom ? $localize`Programmer « ${nom}:operation: » ?` : $localize`Programmer « l'opération » ?`;
  }

  private titreChanger(n: number): string {
    return selonNombre(n, {
      one: $localize`:forme au singulier|Confirmation d'une opération sur les prix:Changer ${n}:nombre: prix ?`,
      other: $localize`:forme au pluriel|Confirmation d'une opération sur les prix:Changer ${n}:nombre: prix ?`,
    });
  }

  private async recharger(): Promise<void> {
    this.operations.set(await this.service.lister());
    await this.catalogue.charger();
  }

  protected async basculerDetail(id: number): Promise<void> {
    if (this.detail()?.id === id) {
      this.detail.set(null);
      return;
    }
    try {
      this.detail.set(await this.service.lire(id));
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async appliquer(o: OperationPrix): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`Appliquer « ${o.libelle}:operation: » maintenant ?`,
      message: $localize`Les prix sont calculés sur ceux d'aujourd'hui ; une copie de la base est faite d'abord.`,
      libelleConfirmer: $localize`:Bouton qui applique une opération sur les prix:Appliquer`,
    });
    if (!ok) return;
    try {
      const r = await this.service.appliquer(o.id);
      this.notifications.succes(prixChanges(r.bilan?.appliques ?? 0));
      await this.recharger();
      this.detail.set(await this.service.lire(o.id));
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async annuler(o: OperationPrix): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`:annuler un document|Confirmation de l'annulation d'une opération sur les prix:Annuler « ${o.libelle}:operation: » ?`,
      message:
        o.etat === "programmee"
          ? $localize`L'opération programmée est supprimée ; aucun prix n'avait été changé.`
          : $localize`Chaque prix revient à l'ancien, sauf ceux changés depuis (ils sont gardés et listés). Les modèles publiés par l'opération reviennent à leur version d'avant.`,
      libelleConfirmer: $localize`:annuler un document|Bouton qui annule une opération sur les prix:Annuler l'opération`,
      danger: true,
    });
    if (!ok) return;
    try {
      const b = await this.service.annuler(o.id);
      if (b.supprimee) this.notifications.succes($localize`Opération programmée supprimée.`);
      else this.notifications.succes(bilanAnnulation(b.retablis, b.gardes.length));
      for (const r of b.republies) this.notifications.info(`${r}.`);
      for (const r of b.refus) this.notifications.erreur($localize`:accord avec « modèle »|Modèle de configuration non republié, et pourquoi:Non republié : ${r}:motif:`);
      this.detail.set(null);
      await this.recharger();
      if (!b.supprimee) this.detail.set(await this.service.lire(o.id));
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
