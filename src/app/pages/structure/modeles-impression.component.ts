import { ChangeDetectionStrategy, Component, DestroyRef, ElementRef, computed, effect, inject, signal, viewChild } from "@angular/core";
import { DomSanitizer, SafeResourceUrl } from "@angular/platform-browser";

import { MESSAGE_HORS_TAURI, versErreurApp } from "../../core/commande";
import { choisirFichierAOuvrir } from "../../core/dialogues";
import { ImpressionService } from "../../core/impression/impression.service";
import {
  COULEUR_DEFAUT,
  Charte,
  CleTitre,
  DocumentApercu,
  ModeleImpression,
  ModeleResume,
  ModelesImpressionService,
  REGLAGES_STANDARD,
  ReglagesModele,
  SaisieCharte,
  TITRES_ORIGINE,
  TYPES_MODELE,
  TypeDocumentModele,
} from "../../core/impression/modeles-impression";
import { IconComponent } from "../../shared/icon.component";
import { TexteMultilingueComponent } from "../../shared/ui/texte-multilingue";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { AvecModificationsNonEnregistrees } from "../../shared/ui/garde-modifications";
import { NotificationService } from "../../shared/ui/notifications";

/** Couleurs proposées (l'ambre d'origine en premier). */
const PALETTE = ["#d97706", "#1d4e89", "#0f766e", "#15803d", "#b91c1c", "#6d28d9", "#be185d", "#18181b"];

const COLONNES: { cle: keyof ReglagesModele["colonnes"]; libelle: string; impose: boolean }[] = [
  { cle: "code", libelle: $localize`:Colonne imprimée:Code de l'article`, impose: false },
  { cle: "unite", libelle: $localize`:Colonne imprimée:Unité`, impose: false },
  { cle: "prix", libelle: $localize`:Colonne imprimée:Prix unitaire HT`, impose: true },
  { cle: "remise", libelle: $localize`:remise de prix|Colonne imprimée:Remise`, impose: true },
  { cle: "tva", libelle: $localize`:Colonne imprimée:Taux de TVA`, impose: true },
];

const TITRES: CleTitre[] = ["code", "designation", "quantite", "unite", "prix", "remise", "tva", "total"];

const copie = (r: ReglagesModele): ReglagesModele => JSON.parse(JSON.stringify(r));

type Onglet = "modele" | "charte" | "entete" | "tableau" | "page";

const ONGLETS: { id: Onglet; libelle: string }[] = [
  { id: "modele", libelle: $localize`:Onglet des modèles d'impression:Modèle` },
  { id: "charte", libelle: $localize`:Onglet des modèles d'impression, charte graphique:Charte` },
  { id: "entete", libelle: $localize`:Onglet des modèles d'impression:En-tête` },
  { id: "tableau", libelle: $localize`:Onglet des modèles d'impression, tableau des lignes:Tableau` },
  { id: "page", libelle: $localize`:Onglet des modèles d'impression:Mise en page` },
];

/** Paramètres › Modèles d'impression : la charte de tous les PDF et des modèles de mise en page
 *  pour les documents de vente et d'achat, avec un aperçu en direct. */
@Component({
  selector: "app-modeles-impression",
  changeDetection: ChangeDetectionStrategy.OnPush,
  // Page plein écran (route data `pleinEcran`) : réglages à gauche, l'aperçu prend tout le reste.
  host: {
    class: "block lg:h-full",
    "(document:keydown.escape)": "echap()",
    "(document:click)": "clicAilleurs($event)",
  },
  imports: [IconComponent, TexteMultilingueComponent],
  template: `
    @if (!service.disponible) {
      <div class="p-6">
        <p class="card p-5 text-sm text-rose-700" role="alert">{{ horsApplication }}</p>
      </div>
    } @else {
      <div class="flex flex-col lg:h-full">
        <!-- Barre du haut : titre, choix du modèle, enregistrement -->
        <header class="flex flex-wrap items-center gap-3 border-b border-zinc-200 bg-white px-4 py-3 sm:px-6">
          <h1 class="flex items-center gap-1.5 text-lg font-semibold tracking-tight text-zinc-900">
            <ng-container i18n="Titre de la page">Modèles d'impression</ng-container>
            <span class="text-zinc-400" [title]="presentation">
              <app-icon name="info" class="size-4" />
            </span>
          </h1>

          <div #blocModeles class="relative" data-modeles="liste">
            <button
              type="button"
              class="btn btn-secondary min-w-56 justify-between"
              data-modeles="choisir"
              aria-haspopup="listbox"
              aria-controls="liste-modeles"
              [attr.aria-expanded]="listeOuverte()"
              (click)="listeOuverte.update((o) => !o)"
            >
              <span class="flex min-w-0 items-center gap-2">
                <app-icon name="file-text" class="size-4 text-zinc-400" />
                <span class="truncate">
                  @if (modele(); as m) {
                    {{ m.nom }}
                  } @else {
                    <ng-container i18n="Modèle d'impression">Choisir un modèle</ng-container>
                  }
                </span>
              </span>
              <app-icon name="chevron-down" class="size-4 text-zinc-400 transition-transform" [class.rotate-180]="listeOuverte()" />
            </button>
            <!-- Toujours dans la page (masquée fermée) : la liste reste lisible au clavier et pour les tests. -->
            <div
              id="liste-modeles"
              class="absolute top-full left-0 z-30 mt-1.5 w-80 rounded-xl border border-zinc-200 bg-white py-1.5 shadow-xl"
              [class.hidden]="!listeOuverte()"
            >
              <p class="px-3 pt-1 pb-1 text-[10.5px] font-semibold tracking-wider text-zinc-400 uppercase" i18n="modèle de document|Modèles d'impression">Modèles</p>
              <ul class="max-h-80 overflow-y-auto">
                @for (m of modelesAffiches(); track m.id) {
                  <li>
                    <button
                      type="button"
                      class="flex w-full items-start gap-2.5 px-3 py-2 text-left text-sm hover:bg-zinc-100 focus:bg-zinc-100 focus:outline-none"
                      [attr.data-modele-id]="m.id"
                      [attr.aria-current]="m.id === selection()"
                      (click)="listeOuverte.set(false); selectionner(m.id)"
                    >
                      <app-icon name="check" class="mt-0.5 size-4 text-brand-600" [class.invisible]="m.id !== selection()" />
                      <span class="min-w-0 flex-1">
                        <span class="flex items-center gap-1.5 font-medium text-zinc-900">
                          {{ m.nom }}
                          @if (m.archive) {
                            <span class="rounded bg-zinc-100 px-1.5 text-[10px] font-medium text-zinc-500" i18n="accord avec « modèle »|">archivé</span>
                          }
                        </span>
                        @if (m.defauts.length) {
                          <span class="mt-0.5 block text-xs text-zinc-500" i18n="Types de documents dont c'est le modèle par défaut"
                            >Par défaut : {{ libellesDefauts(m) // i18n(ph="types") }}</span
                          >
                        }
                      </span>
                    </button>
                  </li>
                }
              </ul>
              @if (nombreArchives()) {
                <label class="mt-1 flex items-center gap-2 border-t border-zinc-100 px-3 pt-2 text-xs text-zinc-500">
                  <input type="checkbox" class="size-3.5 accent-brand-600" [checked]="afficherArchives()" (change)="afficherArchives.set(!afficherArchives())" />
                  <ng-container i18n="accord avec « modèle »|">Afficher les archivés ({{ nombreArchives() // i18n(ph="nombre") }})</ng-container>
                </label>
              }
            </div>
          </div>

          <button type="button" class="btn btn-secondary" data-modeles="nouveau" (click)="nouveau()">
            <app-icon name="plus" class="size-4" /> <ng-container i18n="accord avec « modèle »|Bouton, nouveau modèle d'impression">Nouveau</ng-container>
          </button>

          <div class="ml-auto flex items-center gap-2">
            @if (modificationsNonEnregistrees()) {
              <span class="rounded-full bg-amber-50 px-2.5 py-1 text-xs font-medium text-amber-800 ring-1 ring-amber-200" data-modele="modifie">
                <ng-container i18n>Modifications non enregistrées</ng-container>
              </span>
            }
            <button type="button" class="btn btn-secondary" [disabled]="!modificationsNonEnregistrees()" (click)="annuler()" i18n="bouton annuler|">Annuler</button>
            <button type="button" class="btn btn-primary" data-modele="enregistrer" [disabled]="!modificationsNonEnregistrees() || enregistrement()" (click)="enregistrer()">
              <ng-container i18n>Enregistrer</ng-container>
            </button>
          </div>
        </header>

        @if (erreur(); as e) {
          <p class="border-b border-rose-200 bg-rose-50 px-4 py-2 text-sm text-rose-800 sm:px-6" role="alert" data-modele="erreur">{{ e }}</p>
        }

        <div class="flex min-h-0 flex-1 flex-col lg:flex-row">
          <!-- Réglages en onglets : 24rem au moins, élargi si la barre d'onglets le demande (w-min, la barre ne passe pas à la ligne). -->
          <aside
            class="min-h-0 flex-col border-zinc-200 bg-white lg:w-min lg:min-w-[24rem] lg:shrink-0 lg:border-r"
            [class]="apercuAgrandi() ? 'hidden' : 'flex'"
            data-modele="reglages"
          >
            <div class="flex gap-1 overflow-x-auto border-b border-zinc-200 px-3 lg:overflow-visible" role="tablist" aria-label="Réglages du modèle" i18n-aria-label (keydown)="clavierOnglets($event)">
              @for (o of onglets; track o.id) {
                <button
                  type="button"
                  role="tab"
                  class="-mb-px shrink-0 border-b-2 px-2.5 py-2.5 text-[13px] font-medium whitespace-nowrap transition-colors"
                  [class]="onglet() === o.id ? 'border-brand-600 text-brand-700' : 'border-transparent text-zinc-500 hover:text-zinc-800'"
                  [id]="'onglet-' + o.id"
                  [attr.aria-selected]="onglet() === o.id"
                  [attr.aria-controls]="'panneau-' + o.id"
                  [attr.tabindex]="onglet() === o.id ? 0 : -1"
                  [attr.data-onglet]="o.id"
                  (click)="onglet.set(o.id)"
                >
                  {{ o.libelle }}
                </button>
              }
            </div>

            <div class="min-h-0 flex-1 overflow-y-auto p-5">
              @if (modele(); as m) {
                <!-- Modèle : nom, actions, utilisation -->
                <div id="panneau-modele" role="tabpanel" aria-labelledby="onglet-modele" class="space-y-5" [class.hidden]="onglet() !== 'modele'">
                  <label class="block">
                    <span class="label" i18n="modèle de document|">Nom du modèle</span>
                    <input class="input" data-modele="nom" [value]="nom()" [disabled]="m.standard" (input)="nom.set(valeur($event))" />
                    @if (m.standard) {
                      <span class="mt-1 block text-xs text-zinc-500" i18n="« Standard » est le nom du modèle livré avec anvaya"
                        >Le modèle « Standard » ne se renomme pas : dupliquez-le pour créer le vôtre.</span
                      >
                    }
                  </label>
                  <div class="flex flex-wrap gap-2">
                    <button type="button" class="btn btn-secondary px-2.5 py-1 text-xs" data-modele="dupliquer" [disabled]="modificationsNonEnregistrees()" [title]="modificationsNonEnregistrees() ? textes.enregistrerDabord : ''" (click)="dupliquer()">
                      <app-icon name="copy" class="size-3.5" /> <ng-container i18n>Dupliquer</ng-container>
                    </button>
                    @if (!m.standard) {
                      <button type="button" class="btn btn-secondary px-2.5 py-1 text-xs" data-modele="archiver" (click)="archiver()">
                        <app-icon name="archive" class="size-3.5" />
                        @if (m.archive) {
                          <ng-container i18n>Restaurer</ng-container>
                        } @else {
                          <ng-container i18n>Archiver</ng-container>
                        }
                      </button>
                      <button type="button" class="btn btn-secondary px-2.5 py-1 text-xs text-rose-700" data-modele="supprimer" (click)="supprimer()">
                        <app-icon name="trash" class="size-3.5" /> <ng-container i18n>Supprimer</ng-container>
                      </button>
                    }
                  </div>
                  @if (m.documents) {
                    <p class="text-xs text-zinc-500" data-modele="utilisation" i18n="accord avec « modèle »|">
                      {m.documents, plural, one {Choisi sur {{ m.documents // i18n(ph="nombre") }} document.} other {Choisi sur {{ m.documents // i18n(ph="nombre") }} documents.}}
                    </p>
                  }

                  <div class="border-t border-zinc-100 pt-5">
                    <h2 class="text-sm font-semibold text-zinc-900" i18n="Suivi de la liste des types de documents">Modèle par défaut de</h2>
                    <p class="mt-1 mb-3 text-xs text-zinc-500" i18n>Un client, un fournisseur ou un document peut en choisir un autre sur sa fiche.</p>
                    @if (m.archive) {
                      <p class="text-sm text-zinc-500" i18n>Un modèle archivé n'est le modèle par défaut d'aucun document.</p>
                    } @else {
                      <div class="space-y-1.5">
                        @for (t of types; track t.type) {
                          <label class="flex items-center gap-2 text-sm text-zinc-700">
                            <input type="checkbox" class="size-4 accent-brand-600" [attr.data-defaut]="t.type" [checked]="defauts().includes(t.type)" (change)="basculerDefaut(t.type)" />
                            {{ t.libelle }}
                            @if (!defauts().includes(t.type) && proprietaire(t.type); as autre) {
                              <span class="text-xs text-zinc-400" i18n="Modèle par défaut actuel de ce type de document">(actuellement : {{ autre // i18n(ph="modele") }})</span>
                            }
                          </label>
                        }
                      </div>
                    }
                  </div>

                  <p class="rounded-lg bg-zinc-50 px-3 py-2 text-xs leading-relaxed text-zinc-500">{{ presentation }}</p>
                </div>

                <!-- Charte : commune à tous les PDF -->
                <div id="panneau-charte" role="tabpanel" aria-labelledby="onglet-charte" class="space-y-5" [class.hidden]="onglet() !== 'charte'">
                  <p class="rounded-lg bg-brand-50 px-3 py-2 text-xs text-brand-900" i18n>La charte s'applique à tous les documents et courriers, quel que soit le modèle.</p>
                  <div>
                    <span class="label" i18n>Couleur principale</span>
                    <div class="flex flex-wrap items-center gap-2" data-charte="couleur">
                      @for (c of palette; track c) {
                        <button type="button" class="size-7 rounded-full ring-offset-2" [style.background]="c" [class.ring-2]="couleurCharte() === c" [class.ring-zinc-900]="couleurCharte() === c" [attr.aria-label]="textes.couleur(c)" (click)="couleurCharte.set(c)"></button>
                      }
                    </div>
                    <div class="mt-2 flex items-center gap-2">
                      <input type="color" class="size-8 cursor-pointer rounded border border-zinc-200" [value]="couleurValide(couleurCharte())" (input)="couleurCharte.set(valeur($event))" aria-label="Choisir une couleur" i18n-aria-label />
                      <input class="input w-28 font-mono text-sm" data-charte="hexa" [value]="couleurCharte()" (input)="couleurCharte.set(valeur($event))" />
                    </div>
                    <p class="mt-1 text-xs text-zinc-500" i18n="En-tête est le nom d'un onglet">Titres, en-têtes de tableau et filets. Un modèle peut avoir sa propre couleur (onglet En-tête).</p>
                  </div>
                  <label class="block" for="charte-texte-pied">
                    <span class="label" i18n>Texte au bas de chaque page</span>
                    <app-texte-multilingue table="charte_impression" [ligneId]="1" champ="texte_pied" [longueurMax]="200">
                      <input id="charte-texte-pied" class="input" data-charte="texte-pied" maxlength="200" placeholder="Artisan certifié RGE · Assurance décennale n° …"
                        i18n-placeholder="Exemple de texte de bas de page ; RGE est un label français, à garder" [value]="textePied()" (input)="textePied.set(valeur($event))" />
                    </app-texte-multilingue>
                  </label>
                  <div data-charte="labels">
                    <span class="label" i18n>Labels et certifications (4 au plus)</span>
                    <div class="flex flex-wrap items-center gap-3">
                      @for (l of labels(); track l.id) {
                        <div class="relative rounded-lg border border-zinc-200 p-1.5">
                          <img [src]="l.image" [alt]="l.nom" class="h-10 w-auto max-w-24 object-contain" />
                          <button type="button" class="absolute -top-2 -right-2 rounded-full bg-white p-0.5 text-zinc-500 shadow ring-1 ring-zinc-200 hover:text-rose-700" [attr.aria-label]="textes.retirer(l.nom)" (click)="retirerLabel(l.id)">
                            <app-icon name="x" class="size-3.5" />
                          </button>
                        </div>
                      }
                      @if (labels().length < 4) {
                        <button type="button" class="btn btn-secondary px-2.5 py-1 text-xs" data-charte="ajouter-label" (click)="ajouterLabel()">
                          <app-icon name="plus" class="size-3.5" /> <ng-container i18n>Ajouter une image…</ng-container>
                        </button>
                      }
                    </div>
                    <p class="mt-1 text-xs text-zinc-500" i18n="RGE, Qualibat et Handibat sont des labels français, à garder">
                      Imprimés en bas de page, au-dessus de la ligne légale : RGE, Qualibat, Handibat… (PNG, JPEG ou WebP, 1 Mo au plus).
                    </p>
                  </div>
                </div>

                <!-- En-tête et adresse -->
                <div id="panneau-entete" role="tabpanel" aria-labelledby="onglet-entete" class="space-y-4" [class.hidden]="onglet() !== 'entete'">
                  <label class="block">
                    <span class="label" i18n>Logo</span>
                    <select class="input" data-reglage="logoPosition" [value]="reglages().logoPosition" (change)="regler('logoPosition', valeur($event))">
                      <option value="dessus" i18n="Position du logo">Au-dessus du nom</option>
                      <option value="cote" i18n="Position du logo">À côté du nom</option>
                    </select>
                  </label>
                  <label class="block">
                    <span class="label" i18n>Taille du logo</span>
                    <select class="input" data-reglage="logoTaille" [value]="reglages().logoTaille" (change)="regler('logoTaille', valeur($event))">
                      <option value="petit" i18n="Taille du logo">Petit (12 mm)</option>
                      <option value="moyen" i18n="Taille du logo">Moyen (15 mm)</option>
                      <option value="grand" i18n="Taille du logo">Grand (22 mm)</option>
                    </select>
                  </label>
                  <label class="block">
                    <span class="label" i18n>Fenêtre de l'enveloppe</span>
                    <select class="input" data-reglage="adresse" [value]="reglages().adresse" (change)="regler('adresse', valeur($event))">
                      <option value="droite" i18n="Position de la fenêtre d'enveloppe">À droite</option>
                      <option value="gauche" i18n="Position de la fenêtre d'enveloppe">À gauche (logo au-dessus, entreprise à droite)</option>
                      <option value="face" i18n="Position de la fenêtre d'enveloppe">À droite, entreprise en face (même ligne)</option>
                    </select>
                  </label>
                  <div>
                    <span class="label" i18n>Couleur du modèle</span>
                    <div class="flex items-center gap-2">
                      <label class="flex items-center gap-2 text-sm text-zinc-700">
                        <input type="checkbox" class="size-4 accent-brand-600" data-reglage="couleurPropre" [checked]="reglages().couleur !== null" (change)="basculerCouleur()" />
                        <ng-container i18n="accord avec « couleur »|">Propre à ce modèle</ng-container>
                      </label>
                      @if (reglages().couleur; as c) {
                        <input type="color" class="size-8 cursor-pointer rounded border border-zinc-200" data-reglage="couleur" [value]="couleurValide(c)" (input)="regler('couleur', valeur($event))" aria-label="Couleur du modèle" i18n-aria-label />
                      }
                    </div>
                  </div>
                  <label class="flex items-center gap-2 text-sm text-zinc-700">
                    <input type="checkbox" class="size-4 accent-brand-600" data-reglage="nomEmetteur" [checked]="reglages().nomEmetteur" (change)="regler('nomEmetteur', coche($event))" />
                    <ng-container i18n>Nom de l'entreprise (à masquer si le logo l'écrit déjà)</ng-container>
                  </label>
                  <label class="flex items-center gap-2 text-sm text-zinc-700">
                    <input type="checkbox" class="size-4 accent-brand-600" data-reglage="titreCouleur" [checked]="reglages().titreCouleur" (change)="regler('titreCouleur', coche($event))" />
                    <ng-container i18n>Titre du document en couleur</ng-container>
                  </label>
                </div>

                <!-- Tableau et colonnes -->
                <div id="panneau-tableau" role="tabpanel" aria-labelledby="onglet-tableau" class="space-y-5" [class.hidden]="onglet() !== 'tableau'">
                  <div class="grid grid-cols-2 gap-3">
                    <label>
                      <span class="label" i18n>En-tête du tableau</span>
                      <select class="input" data-reglage="enteteTableau" [value]="reglages().enteteTableau" (change)="regler('enteteTableau', valeur($event))">
                        <option value="plein" i18n="Style de l'en-tête du tableau">Fond de couleur</option>
                        <option value="clair" i18n="Style de l'en-tête du tableau">Fond clair</option>
                        <option value="filet" i18n="Style de l'en-tête du tableau">Simple filet</option>
                      </select>
                    </label>
                    <label>
                      <span class="label" i18n="Traits du tableau">Traits</span>
                      <select class="input" data-reglage="quadrillage" [value]="reglages().quadrillage" (change)="regler('quadrillage', valeur($event))">
                        <option value="lignes" i18n="Traits du tableau">Sous chaque ligne</option>
                        <option value="complet" i18n="Traits du tableau">Toutes les cellules</option>
                        <option value="aucun" i18n="accord avec « trait »|Traits du tableau">Aucun</option>
                      </select>
                    </label>
                  </div>
                  <label class="flex items-center gap-2 text-sm text-zinc-700">
                    <input type="checkbox" class="size-4 accent-brand-600" data-reglage="zebre" [checked]="reglages().zebre" (change)="regler('zebre', coche($event))" />
                    <ng-container i18n>Une ligne sur deux grisée</ng-container>
                  </label>
                  <div>
                    <span class="label" i18n>Colonnes imprimées</span>
                    <div class="space-y-2">
                      @for (c of colonnes; track c.cle) {
                        <label class="flex items-start gap-2 text-sm text-zinc-700">
                          <input type="checkbox" class="mt-0.5 size-4 accent-brand-600" [attr.data-colonne]="c.cle" [checked]="reglages().colonnes[c.cle]" (change)="reglerColonne(c.cle, coche($event))" />
                          <span>
                            {{ c.libelle }}
                            @if (c.impose) {
                              <span class="flex items-center gap-1 text-xs text-zinc-500" data-impose>
                                <app-icon name="lock" class="size-3" />
                                <ng-container i18n="accord avec « colonne »|">Toujours imprimée sur les factures et les avoirs (mention obligatoire)</ng-container>
                              </span>
                            }
                          </span>
                        </label>
                      }
                    </div>
                  </div>
                  <div>
                    <span class="label" i18n>Titres des colonnes</span>
                    <div class="grid grid-cols-2 gap-2">
                      @for (t of titres; track t) {
                        <label class="text-xs text-zinc-500">
                          {{ titresOrigine[t] }}
                          <input class="input mt-0.5 py-1 text-sm" maxlength="30" [attr.data-titre]="t" [placeholder]="titresOrigine[t]" [value]="reglages().titres[t] ?? ''" (input)="reglerTitre(t, valeur($event))" />
                        </label>
                      }
                    </div>
                  </div>
                </div>

                <!-- Mise en page : texte, marges, blocs -->
                <div id="panneau-page" role="tabpanel" aria-labelledby="onglet-page" class="space-y-4" [class.hidden]="onglet() !== 'page'">
                  <div class="grid grid-cols-2 gap-3">
                    <label>
                      <span class="label" i18n>Taille du texte</span>
                      <select class="input" data-reglage="tailleTexte" [value]="reglages().tailleTexte" (change)="regler('tailleTexte', valeur($event))">
                        <option value="petite" i18n="Taille du texte">Petite (8 pt)</option>
                        <option value="normale" i18n="Taille du texte">Normale (8,5 pt)</option>
                        <option value="grande" i18n="Taille du texte">Grande (9,5 pt)</option>
                      </select>
                    </label>
                    <label>
                      <span class="label" i18n>Marges</span>
                      <select class="input" data-reglage="marges" [value]="reglages().marges" (change)="regler('marges', valeur($event))">
                        <option value="etroites" i18n="Marges de la page">Étroites (12 mm)</option>
                        <option value="normales" i18n="Marges de la page">Normales (15 mm)</option>
                        <option value="larges" i18n="Marges de la page">Larges (20 mm)</option>
                      </select>
                    </label>
                  </div>
                  <label class="flex items-center gap-2 text-sm text-zinc-700">
                    <input type="checkbox" class="size-4 accent-brand-600" data-reglage="references" [checked]="reglages().references" (change)="regler('references', coche($event))" />
                    <ng-container i18n="Bloc des références du document">Références (client, contact, validité…)</ng-container>
                  </label>
                  <label class="flex items-center gap-2 text-sm text-zinc-700">
                    <input type="checkbox" class="size-4 accent-brand-600" data-reglage="signature" [checked]="reglages().signature" (change)="regler('signature', coche($event))" />
                    <ng-container i18n>Cadre de signature (devis, bons de livraison)</ng-container>
                  </label>
                  <label class="flex items-center gap-2 text-sm text-zinc-700">
                    <input type="checkbox" class="size-4 accent-brand-600" data-reglage="pagination" [checked]="reglages().pagination" (change)="regler('pagination', coche($event))" />
                    <ng-container i18n>Numéros de page</ng-container>
                  </label>

                  <!-- Bloc de paiement des factures -->
                  <div class="space-y-3 border-t border-zinc-100 pt-4" data-modele="paiement">
                    <h2 class="text-sm font-semibold text-zinc-900" i18n="Section des modèles d'impression">Bloc paiement des factures</h2>
                    <label class="block">
                      <span class="label" i18n="mise en forme d'un bloc imprimé|Choix entre les lignes d'origine et l'encadré">Présentation</span>
                      <select class="input" data-reglage="paiement" [value]="reglages().paiement" (change)="reglerPaiement('paiement', valeur($event))">
                        <option value="filet" i18n="Présentation du bloc de paiement">Lignes avec un filet de couleur (d'origine)</option>
                        <option value="encadre" i18n="Présentation du bloc de paiement">Encadré « Paiement » : moyen, IBAN, référence</option>
                      </select>
                    </label>
                    <label class="flex items-start gap-2 text-sm text-zinc-700">
                      <input type="checkbox" class="mt-0.5 size-4 accent-brand-600" data-reglage="paiementQr" [checked]="reglages().paiementQr" (change)="reglerPaiement('paiementQr', coche($event))" />
                      <span>
                        <ng-container i18n>QR code de paiement SEPA (virement)</ng-container>
                        <span class="block text-xs text-zinc-500" i18n>Le client le scanne avec l'application de sa banque : IBAN, montant et référence sont préremplis.</span>
                      </span>
                    </label>
                    <label class="flex items-start gap-2 text-sm text-zinc-700">
                      <input type="checkbox" class="mt-0.5 size-4 accent-brand-600" data-reglage="paiementMentions" [checked]="reglages().paiementMentions" (change)="reglerPaiement('paiementMentions', coche($event))" />
                      <ng-container i18n>Échéance, pénalités, indemnité et escompte sous le bloc</ng-container>
                    </label>
                    <p class="text-xs text-zinc-500" i18n>
                      Les coordonnées bancaires de la banque par défaut s'impriment si la case est cochée dans Paramètres › Préférences › Documents commerciaux.
                    </p>
                  </div>
                </div>
              }
            </div>
          </aside>

          <!-- Aperçu : tout le reste de l'écran -->
          <section class="flex min-h-[85vh] flex-1 flex-col bg-zinc-100 lg:min-h-0" data-modele="apercu">
            <div class="flex flex-wrap items-center gap-2 border-b border-zinc-200 bg-white px-4 py-2">
              <button
                type="button"
                class="btn-icon p-1.5"
                data-apercu-modele="agrandir"
                [attr.aria-label]="apercuAgrandi() ? textes.afficherReglages : textes.masquerReglages"
                [title]="apercuAgrandi() ? textes.afficherReglagesEchap : textes.masquerReglagesLargeur"
                [attr.aria-pressed]="apercuAgrandi()"
                (click)="apercuAgrandi.update((a) => !a)"
              >
                <app-icon [name]="apercuAgrandi() ? 'panel-left-open' : 'panel-left-close'" class="size-4" />
              </button>
              <h2 class="text-sm font-semibold text-zinc-900" i18n>Aperçu</h2>
              <select class="input ml-2 w-auto py-1 text-sm" data-apercu-modele="type" aria-label="Type de document" i18n-aria-label [value]="typeApercu()" (change)="changerTypeApercu(valeur($event))">
                @for (t of types; track t.type) {
                  <option [value]="t.type">{{ t.libelle }}</option>
                }
              </select>
              <select class="input w-auto max-w-64 py-1 text-sm" data-apercu-modele="document" aria-label="Document affiché" i18n-aria-label [value]="documentApercu() ?? ''" (change)="changerDocumentApercu(valeur($event))">
                <option value="" i18n="Document d'exemple pour l'aperçu">Exemple</option>
                @for (d of documentsApercu(); track d.id) {
                  <option [value]="d.id">{{ d.libelle }}</option>
                }
              </select>
              @if (apercuEnCours()) {
                <span class="ml-auto text-xs text-zinc-500" data-apercu-modele="maj" i18n="Aperçu en cours de mise à jour">Mise à jour…</span>
              }
            </div>
            @if (apercuErreur(); as e) {
              <p class="mx-4 mt-3 rounded-lg bg-rose-50 px-3 py-2 text-sm text-rose-800" role="alert" data-apercu-modele="erreur">{{ e }}</p>
            }
            @for (a of avertissements(); track a) {
              <p class="mx-4 mt-3 rounded-lg bg-amber-50 px-3 py-2 text-xs text-amber-900">{{ a }}</p>
            }
            <div class="relative min-h-0 flex-1">
              @if (url(); as u) {
                <iframe [src]="u" class="absolute inset-0 block h-full w-full border-0" title="Aperçu du modèle" i18n-title data-apercu-modele="cadre" [attr.data-jeton]="jeton()"></iframe>
              }
            </div>
          </section>
        </div>
      </div>
    }
  `,
})
export class ModelesImpressionComponent implements AvecModificationsNonEnregistrees {
  protected readonly service = inject(ModelesImpressionService);
  private readonly impression = inject(ImpressionService);
  private readonly sanitizer = inject(DomSanitizer);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);

  protected readonly horsApplication = MESSAGE_HORS_TAURI;
  protected readonly palette = PALETTE;
  protected readonly colonnes = COLONNES;
  protected readonly titres = TITRES;
  protected readonly titresOrigine = TITRES_ORIGINE;
  protected readonly types = TYPES_MODELE;

  protected readonly modeles = signal<ModeleResume[]>([]);
  protected readonly afficherArchives = signal(false);
  protected readonly selection = signal<number | null>(null);
  protected readonly modele = signal<ModeleImpression | null>(null);
  protected readonly nom = signal("");
  protected readonly reglages = signal<ReglagesModele>(copie(REGLAGES_STANDARD));
  protected readonly defauts = signal<TypeDocumentModele[]>([]);
  private readonly charte = signal<Charte | null>(null);
  protected readonly couleurCharte = signal(COULEUR_DEFAUT);
  protected readonly textePied = signal("");
  protected readonly labels = computed(() => this.charte()?.labels ?? []);
  protected readonly erreur = signal<string | null>(null);
  protected readonly enregistrement = signal(false);

  protected readonly typeApercu = signal<TypeDocumentModele>("devis");
  protected readonly documentApercu = signal<number | null>(null);
  protected readonly documentsApercu = signal<DocumentApercu[]>([]);
  protected readonly jeton = signal<string | null>(null);
  /** Réglages masqués : l'aperçu occupe toute la largeur (Échap pour revenir). */
  protected readonly apercuAgrandi = signal(false);
  protected readonly presentation = $localize`Couleur, logo, en-tête et colonnes de vos PDF. Les mentions légales, Factur-X et la fenêtre d'enveloppe restent garanties ; une facture émise garde son PDF d'origine.`;
  protected readonly textes = {
    enregistrerDabord: $localize`Enregistrez d'abord vos modifications.`,
    couleur: (c: string) => $localize`:Nom accessible d'une pastille de couleur:Couleur ${c}:couleur:`,
    retirer: (nom: string) => $localize`:Retirer une image de label:Retirer ${nom}:nom:`,
    afficherReglages: $localize`Afficher les réglages`,
    masquerReglages: $localize`Masquer les réglages`,
    afficherReglagesEchap: $localize`:Échap est la touche du clavier:Afficher les réglages (Échap)`,
    masquerReglagesLargeur: $localize`Masquer les réglages : aperçu sur toute la largeur`,
  };
  protected readonly onglets = ONGLETS;
  protected readonly onglet = signal<Onglet>("modele");
  /** Liste déroulante des modèles (barre du haut). */
  protected readonly listeOuverte = signal(false);
  private readonly blocModeles = viewChild<ElementRef<HTMLElement>>("blocModeles");
  protected readonly avertissements = signal<string[]>([]);
  protected readonly apercuErreur = signal<string | null>(null);
  protected readonly apercuEnCours = signal(false);
  protected readonly url = computed<SafeResourceUrl | null>(() => {
    const j = this.jeton();
    // `view=FitH` : la page occupe toute la largeur du cadre (sinon la visionneuse l'affiche entière, petite).
    return j ? this.sanitizer.bypassSecurityTrustResourceUrl(`${this.impression.urlApercu(j)}#view=FitH`) : null;
  });

  protected readonly modelesAffiches = computed(() => this.modeles().filter((m) => !m.archive || this.afficherArchives() || m.id === this.selection()));
  protected readonly nombreArchives = computed(() => this.modeles().filter((m) => m.archive).length);

  private minuteur: ReturnType<typeof setTimeout> | undefined;
  private demandeApercu = 0;

  constructor() {
    if (this.service.disponible) {
      void this.charger();
    }
    // Aperçu en direct : 400 ms après le dernier changement.
    effect(() => {
      const demande = { reglages: this.reglages(), charte: this.saisieCharte(), type: this.typeApercu(), document: this.documentApercu() };
      this.labels();
      if (!this.modele()) return;
      clearTimeout(this.minuteur);
      this.minuteur = setTimeout(() => void this.rafraichirApercu(demande.reglages, demande.charte, demande.type, demande.document), 400);
    });
    inject(DestroyRef).onDestroy(() => clearTimeout(this.minuteur));
  }

  private saisieCharte(): SaisieCharte {
    const texte = this.textePied().trim();
    return { couleur: this.couleurCharte().trim(), textePied: texte ? texte : null };
  }

  modificationsNonEnregistrees(): boolean {
    const m = this.modele();
    const c = this.charte();
    if (!m || !c) return false;
    const charteModifiee = this.couleurCharte().trim().toLowerCase() !== c.couleur || (this.textePied().trim() || null) !== c.textePied;
    const modeleModifie =
      this.nom().trim() !== m.nom ||
      JSON.stringify(this.reglages()) !== JSON.stringify(m.reglages) ||
      JSON.stringify([...this.defauts()].sort()) !== JSON.stringify([...m.defauts].sort());
    return charteModifiee || modeleModifie;
  }

  private async charger(id: number | null = null): Promise<void> {
    try {
      const [modeles, charte] = await Promise.all([this.service.lister(), this.service.lireCharte()]);
      this.modeles.set(modeles);
      this.appliquerCharte(charte);
      const cible = id ?? this.selection() ?? modeles[0]?.id ?? null;
      if (cible !== null) await this.ouvrir(cible);
      void this.chargerDocuments();
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  private appliquerCharte(c: Charte): void {
    this.charte.set(c);
    this.couleurCharte.set(c.couleur);
    this.textePied.set(c.textePied ?? "");
  }

  private async ouvrir(id: number): Promise<void> {
    const m = await this.service.lire(id);
    this.selection.set(id);
    this.modele.set(m);
    this.nom.set(m.nom);
    this.reglages.set(copie({ ...REGLAGES_STANDARD, ...m.reglages }));
    this.defauts.set([...m.defauts]);
    this.erreur.set(null);
  }

  protected async selectionner(id: number): Promise<void> {
    if (id === this.selection()) return;
    if (this.modificationsNonEnregistrees() && !(await this.confirmerAbandon())) return;
    const c = this.charte();
    if (c) this.appliquerCharte(c);
    await this.ouvrir(id).catch((e) => this.erreur.set(versErreurApp(e).message));
  }

  private confirmerAbandon(): Promise<boolean> {
    return this.confirmation.confirmer({
      titre: $localize`Abandonner les modifications ?`,
      message: $localize`Les modifications de ce modèle et de la charte ne sont pas enregistrées.`,
      libelleConfirmer: $localize`:Abandonner une saisie:Abandonner`,
      libelleAnnuler: $localize`:Continuer la saisie:Continuer`,
      danger: true,
    });
  }

  /** Un nom libre : « Nouveau modèle », « Nouveau modèle 2 »… */
  private nomLibre(base: string): string {
    const pris = new Set(this.modeles().map((m) => m.nom.toLowerCase()));
    if (!pris.has(base.toLowerCase())) return base;
    let i = 2;
    while (pris.has(`${base} ${i}`.toLowerCase())) i++;
    return `${base} ${i}`;
  }

  protected async nouveau(): Promise<void> {
    if (this.modificationsNonEnregistrees() && !(await this.confirmerAbandon())) return;
    try {
      const m = await this.service.creer(this.nomLibre("Nouveau modèle")); // i18n-ignorer : nom enregistré en base (phase 6)
      await this.charger(m.id);
      this.notifications.succes($localize`:Modèle d'impression créé:« ${m.nom}:nom: » est créé : réglez-le, puis enregistrez.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async dupliquer(): Promise<void> {
    const m = this.modele();
    if (!m) return;
    try {
      const copieModele = await this.service.creer(this.nomLibre(`${m.nom} (copie)`), m.id);
      await this.charger(copieModele.id);
      this.notifications.succes($localize`:Modèle d'impression créé:« ${copieModele.nom}:nom: » est créé.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async archiver(): Promise<void> {
    const m = this.modele();
    if (!m) return;
    try {
      await this.service.archiver(m.id, !m.archive);
      await this.charger(m.id);
      this.notifications.succes(
        m.archive
          ? $localize`:Modèle d'impression:« ${m.nom}:nom: » est restauré.`
          : $localize`:Modèle d'impression:« ${m.nom}:nom: » est archivé : il n'est plus proposé.`,
      );
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected async supprimer(): Promise<void> {
    const m = this.modele();
    if (!m) return;
    const ok = await this.confirmation.confirmer({
      titre: $localize`:Modèle d'impression:Supprimer « ${m.nom}:nom: » ?`,
      message: $localize`:Modèle d'impression:Les clients et fournisseurs qui l'avaient choisi reprendront le modèle par défaut.`,
      libelleConfirmer: $localize`Supprimer`,
      danger: true,
    });
    if (!ok) return;
    try {
      await this.service.supprimer(m.id);
      this.selection.set(null);
      this.modele.set(null);
      await this.charger();
      this.notifications.succes($localize`:Modèle d'impression:« ${m.nom}:nom: » est supprimé.`);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected async enregistrer(): Promise<void> {
    const m = this.modele();
    const c = this.charte();
    if (!m || !c) return;
    this.enregistrement.set(true);
    this.erreur.set(null);
    try {
      const saisie = this.saisieCharte();
      if (saisie.couleur.toLowerCase() !== c.couleur || saisie.textePied !== c.textePied) {
        this.appliquerCharte(await this.service.enregistrerCharte(saisie));
      }
      await this.service.enregistrer(m.id, { nom: this.nom().trim(), reglages: this.reglages(), defauts: this.defauts() });
      await this.charger(m.id);
      this.notifications.succes($localize`Modèle d'impression enregistré.`);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.enregistrement.set(false);
    }
  }

  protected annuler(): void {
    const m = this.modele();
    const c = this.charte();
    if (c) this.appliquerCharte(c);
    if (m) {
      this.nom.set(m.nom);
      this.reglages.set(copie({ ...REGLAGES_STANDARD, ...m.reglages }));
      this.defauts.set([...m.defauts]);
    }
    this.erreur.set(null);
  }

  // --- Réglages -----------------------------------------------------------------------------

  protected regler<K extends keyof ReglagesModele>(cle: K, valeur: ReglagesModele[K] | string): void {
    this.reglages.update((r) => ({ ...r, [cle]: valeur }));
  }

  /** Un réglage du bloc de paiement : l'aperçu passe sur une facture pour le montrer. */
  protected reglerPaiement<K extends "paiement" | "paiementQr" | "paiementMentions">(cle: K, valeur: ReglagesModele[K] | string): void {
    this.regler(cle, valeur);
    if (this.typeApercu() !== "facture") this.changerTypeApercu("facture");
  }

  protected reglerColonne(cle: keyof ReglagesModele["colonnes"], valeur: boolean): void {
    this.reglages.update((r) => ({ ...r, colonnes: { ...r.colonnes, [cle]: valeur } }));
  }

  protected reglerTitre(cle: CleTitre, valeur: string): void {
    this.reglages.update((r) => {
      const titres = { ...r.titres };
      if (valeur.trim()) titres[cle] = valeur;
      else delete titres[cle];
      return { ...r, titres };
    });
  }

  protected basculerCouleur(): void {
    this.reglages.update((r) => ({ ...r, couleur: r.couleur === null ? this.couleurValide(this.couleurCharte()) : null }));
  }

  protected basculerDefaut(type: TypeDocumentModele): void {
    this.defauts.update((d) => (d.includes(type) ? d.filter((t) => t !== type) : [...d, type]));
  }

  /** Le modèle par défaut actuel d'un type de document, s'il en a un autre que celui-ci. */
  protected proprietaire(type: TypeDocumentModele): string | null {
    return this.modeles().find((m) => m.id !== this.selection() && m.defauts.includes(type))?.nom ?? null;
  }

  protected libellesDefauts(m: ModeleResume): string {
    return m.defauts.map((t) => TYPES_MODELE.find((x) => x.type === t)?.pluriel ?? t).join(", ");
  }

  // --- Charte ---------------------------------------------------------------------------------

  protected async ajouterLabel(): Promise<void> {
    const chemin = await choisirFichierAOuvrir({
      titre: $localize`:Titre de la fenêtre de choix de fichier:Image du label`,
      filtres: [{ name: $localize`:Filtre de la fenêtre de choix de fichier:Images`, extensions: ["png", "jpg", "jpeg", "webp"] }],
    });
    if (!chemin) return;
    try {
      const c = await this.service.ajouterLabel(chemin);
      this.charte.update((actuelle) => (actuelle ? { ...actuelle, labels: c.labels } : c));
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async retirerLabel(id: number): Promise<void> {
    try {
      const c = await this.service.retirerLabel(id);
      this.charte.update((actuelle) => (actuelle ? { ...actuelle, labels: c.labels } : c));
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  // --- Aperçu -----------------------------------------------------------------------------------

  protected changerTypeApercu(type: string): void {
    this.typeApercu.set(type as TypeDocumentModele);
    this.documentApercu.set(null);
    void this.chargerDocuments();
  }

  protected changerDocumentApercu(id: string): void {
    this.documentApercu.set(id ? Number(id) : null);
  }

  private async chargerDocuments(): Promise<void> {
    try {
      this.documentsApercu.set(await this.service.documentsApercu(this.typeApercu()));
    } catch {
      this.documentsApercu.set([]);
    }
  }

  private async rafraichirApercu(reglages: ReglagesModele, charte: SaisieCharte, type: TypeDocumentModele, document: number | null): Promise<void> {
    const demande = ++this.demandeApercu;
    this.apercuEnCours.set(true);
    try {
      const a = await this.service.apercu(reglages, charte, type, document);
      if (demande !== this.demandeApercu) return;
      this.jeton.set(a.jeton);
      this.avertissements.set(a.avertissements);
      this.apercuErreur.set(null);
    } catch (e) {
      if (demande === this.demandeApercu) this.apercuErreur.set(versErreurApp(e).message);
    } finally {
      if (demande === this.demandeApercu) this.apercuEnCours.set(false);
    }
  }

  // --- Disposition --------------------------------------------------------------------------------

  protected echap(): void {
    if (this.listeOuverte()) this.listeOuverte.set(false);
    else this.apercuAgrandi.set(false);
  }

  protected clicAilleurs(event: MouseEvent): void {
    const bloc = this.blocModeles()?.nativeElement;
    if (this.listeOuverte() && bloc && !bloc.contains(event.target as Node)) this.listeOuverte.set(false);
  }

  /** Flèches gauche et droite, Début et Fin entre les onglets (le focus suit). */
  protected clavierOnglets(event: KeyboardEvent): void {
    const i = ONGLETS.findIndex((o) => o.id === this.onglet());
    const n = ONGLETS.length;
    const cibles: Record<string, number> = { ArrowRight: (i + 1) % n, ArrowLeft: (i - 1 + n) % n, Home: 0, End: n - 1 };
    const cible = cibles[event.key];
    if (cible === undefined) return;
    event.preventDefault();
    const id = ONGLETS[cible].id;
    this.onglet.set(id);
    document.getElementById(`onglet-${id}`)?.focus();
  }

  // --- Saisie -------------------------------------------------------------------------------------

  protected valeur(e: Event): string {
    return (e.target as HTMLInputElement | HTMLSelectElement).value;
  }

  protected coche(e: Event): boolean {
    return (e.target as HTMLInputElement).checked;
  }

  /** Une couleur que `<input type="color">` accepte (#rrggbb). */
  protected couleurValide(c: string): string {
    const t = c.trim().toLowerCase();
    const x = t.startsWith("#") ? t : `#${t}`;
    return /^#[0-9a-f]{6}$/.test(x) ? x : COULEUR_DEFAUT;
  }
}
