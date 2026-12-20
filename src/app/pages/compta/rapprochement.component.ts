import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { FormsModule } from "@angular/forms";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import {
  AnalyseReleve,
  BilanImport,
  CorrespondanceCsv,
  EtatRapprochement,
  LIBELLES_FORMAT_RELEVE,
  LigneReleve,
  Referentiel,
  ReleveResume,
  TableauRapprochement,
  genreTiers,
  lienDepuisOperation,
  texteTiers,
  tiersSaisi,
  totauxPointage,
} from "../../core/compta/compta.model";
import { ComptaService } from "../../core/compta/compta.service";
import { choisirFichierAOuvrir } from "../../core/dialogues";
import type { Apercu } from "../../core/impression/impression.service";
import { Banque } from "../../core/parametres/parametres.model";
import { ParametresService } from "../../core/parametres/parametres.service";
import { PreferencesService } from "../../core/preferences.service";
import { IconComponent } from "../../shared/icon.component";
import { ApercuPdfComponent } from "../../shared/impression/apercu-pdf";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { NotificationService } from "../../shared/ui/notifications";
import { OngletsComponent } from "../../shared/ui/onglets";
import { DateAppPipe } from "../../core/i18n/dates";
import { selonNombre } from "../../core/i18n/pluriel";

type Vue = "a_pointer" | "pointees" | "releves" | "etat";

/** Dernière banque choisie : une préférence de la société (chacune a ses banques). */
const CLE_BANQUE = "rapprochement.banque";

/** Opération en cours de comptabilisation (« Écriture… »). */
interface SaisieOperation {
  ligne: LigneReleve;
  compte: string;
  libelle: string;
  tiers: string;
  retenir: boolean;
}

/**
 * Trésorerie › Banque › « Rapprochement bancaire » (étape 10E, docs/comptabilite.md) : importer
 * les relevés d'une banque, pointer leurs opérations avec les écritures de son compte (à la main
 * ou automatiquement), comptabiliser une opération (frais, encaissement, paiement fournisseur),
 * l'état de rapprochement. Adresse : `?banque=2&vue=etat` ; `&pointer=ID` pointe une opération au
 * retour d'un formulaire.
 */
@Component({
  selector: "app-rapprochement",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, CurrencyPipe, FormsModule, RouterLink, IconComponent, PageHeaderComponent, ApercuPdfComponent, OngletsComponent],
  template: `
    <app-page-header
      title="Rapprochement bancaire"
      i18n-title="Titre de la page"
      subtitle="Les opérations des relevés de la banque face aux écritures de son compte."
      i18n-subtitle="écriture comptable|Sous-titre du rapprochement bancaire"
    >
      <select class="input w-56" data-champ="banque" aria-label="Banque" i18n-aria-label="Choix de la banque" (change)="changerBanque(+$any($event.target).value)">
        @for (b of banques(); track b.id) {
          <option [value]="b.id" [selected]="b.id === banqueId()">{{ b.nom }}</option>
        }
      </select>
      <button type="button" class="btn btn-primary" data-action="importer-releve" [disabled]="!banqueId() || envoi()" (click)="choisirFichier()">
        <app-icon name="upload" class="size-4" />
        <ng-container i18n="Bouton, relevé bancaire">Importer un relevé…</ng-container>
      </button>
    </app-page-header>

    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert" data-rapprochement="erreur">{{ message }}</div>
    }
    @if (bilan(); as b) {
      <div class="mb-4 rounded-lg border border-emerald-200 bg-emerald-50 p-4 text-sm text-emerald-900" role="status" data-rapprochement="bilan">
        <p class="font-medium">
          @if (b.dateDebut && b.dateFin) {
            <ng-container i18n="Bilan de l'import d'un relevé bancaire">{b.operations, plural,
              one {{{ b.operations }} opération importée du {{ b.dateDebut | dateApp: "courte" }} au {{ b.dateFin | dateApp: "courte" }}}
              other {{{ b.operations }} opérations importées du {{ b.dateDebut | dateApp: "courte" }} au {{ b.dateFin | dateApp: "courte" }}}
            }</ng-container>
          } @else {
            <ng-container i18n="Bilan de l'import d'un relevé bancaire, sans dates">{b.operations, plural,
              one {{{ b.operations }} opération importée}
              other {{{ b.operations }} opérations importées}
            }</ng-container>
          }
          ·
          <ng-container i18n="accord avec « opération »|Bilan de l'import d'un relevé bancaire">{b.pointees, plural,
            one {{{ b.pointees }} pointée automatiquement}
            other {{{ b.pointees }} pointées automatiquement}
          }</ng-container>
          @if (b.doublons) {
            ·
            <ng-container i18n="accord avec « opération »|Bilan de l'import d'un relevé bancaire, opérations en double">{b.doublons, plural,
              one {{{ b.doublons }} déjà importée, écartée}
              other {{{ b.doublons }} déjà importées, écartées}
            }</ng-container>
          }
        </p>
        @for (a of b.avertissements; track $index) {
          <p class="mt-1 text-amber-800">{{ a }}</p>
        }
      </div>
    }

    @if (analyse(); as a) {
      @if (a.csv; as csv) {
        <section class="card mb-4 p-5 text-sm" data-rapprochement="colonnes">
          <h2 class="font-semibold text-zinc-900" i18n="Relevé bancaire au format CSV">Colonnes du fichier « {{ a.fichier // i18n(ph="fichier") }} »</h2>
          <p class="mt-1 text-zinc-600" i18n="Relevé bancaire au format CSV">Indiquez où se trouvent la date, le libellé et le montant ; ce choix est retenu pour cette banque.</p>
          <div class="mt-4 grid gap-3 sm:grid-cols-3 lg:grid-cols-6">
            @for (c of champsCsv; track c.cle) {
              <label class="flex flex-col gap-1 text-zinc-600">
                {{ c.libelle }}
                <select class="input" [attr.data-colonne]="c.cle" [ngModel]="colonne(c.cle)" (ngModelChange)="poserColonne(c.cle, $event)">
                  @if (c.facultatif) {
                    <option [ngValue]="null">—</option>
                  }
                  @for (e of csv.entetes; track $index) {
                    <option [ngValue]="$index">
                      @if (e) {
                        {{ e }}
                      } @else {
                        <ng-container i18n="Colonne sans en-tête d'un fichier CSV">Colonne {{ $index + 1 // i18n(ph="numero") }}</ng-container>
                      }
                    </option>
                  }
                </select>
              </label>
            }
            <label class="flex flex-col gap-1 text-zinc-600">
              <ng-container i18n="Nombre de lignes d'en-tête du fichier CSV">Lignes d'en-tête</ng-container>
              <input type="number" min="0" class="input" data-colonne="lignesEntete" [ngModel]="correspondance()?.lignesEntete" (ngModelChange)="poserEntete($event)" />
            </label>
          </div>
          <div class="mt-4 overflow-x-auto">
            <table class="data-table text-xs">
              <thead>
                <tr>
                  @for (e of csv.entetes; track $index) {
                    <th scope="col">{{ e }}</th>
                  }
                </tr>
              </thead>
              <tbody>
                @for (l of csv.lignes; track $index) {
                  <tr>
                    @for (c of l; track $index) {
                      <td>{{ c }}</td>
                    }
                  </tr>
                }
              </tbody>
            </table>
          </div>
          <div class="mt-4 flex justify-end gap-2">
            <button type="button" class="btn btn-secondary" (click)="analyse.set(null)" i18n="bouton annuler|Bouton qui ferme le choix des colonnes sans importer">Annuler</button>
            <button type="button" class="btn btn-primary" data-action="importer-csv" [disabled]="envoi()" (click)="importer()" i18n="Bouton qui lance l'import">Importer</button>
          </div>
        </section>
      }
    }

    <app-onglets class="mb-4" libelle="Rapprochement" i18n-libelle="Libellé accessible des onglets du rapprochement bancaire" parametre="vue" [onglets]="onglets()" [actif]="vue()" (actifChange)="changerVue($any($event))" />

    @if (vue() === "a_pointer" && tableau(); as t) {
      <div class="mb-3 flex flex-wrap items-center gap-2 text-sm">
        <button type="button" class="btn btn-secondary" data-action="pointer-auto" [disabled]="envoi()" (click)="executer(pointerAuto)">
          <app-icon name="check" class="size-4" />
          <ng-container i18n="Bouton du rapprochement bancaire">Pointer automatiquement</ng-container>
        </button>
        @if (connues() > 0) {
          <button type="button" class="btn btn-secondary" data-action="ecritures-connues" [disabled]="envoi()" (click)="executer(ecrituresConnues)">
            <ng-container i18n="écriture comptable|Bouton, crée les écritures des opérations au compte retenu">{connues(), plural,
              one {Créer l'écriture connue}
              other {Créer les {{ connues() }} écritures connues}
            }</ng-container>
          </button>
        }
        @if (t.anterieures > 0) {
          <button type="button" class="btn btn-secondary" data-action="pointer-anterieures" [disabled]="envoi()" (click)="executer(anterieures)">
            <ng-container i18n="écriture comptable|Bouton du rapprochement bancaire">{t.anterieures, plural,
              one {Pointer l'écriture d'avant le premier relevé}
              other {Pointer les {{ t.anterieures }} écritures d'avant le premier relevé}
            }</ng-container>
          </button>
        }
        <span class="ml-auto text-zinc-500" i18n="Compte comptable de la banque">Compte {{ t.compte // i18n(ph="compte") }}</span>
      </div>

      @if (saisie(); as s) {
        <section class="card mb-4 p-5 text-sm" data-rapprochement="ecriture-operation">
          <h2 class="font-semibold text-zinc-900" i18n="écriture comptable|Titre de la saisie de l'écriture d'une opération du relevé">
            Écriture de l'opération du {{ s.ligne.date | dateApp: "courte" // i18n(ph="date") }} · {{ euros(s.ligne.montant) | currency: "EUR" // i18n(ph="montant") }}
          </h2>
          <p class="mt-1 text-zinc-600">{{ s.ligne.libelle }}</p>
          <div class="mt-3 grid gap-3 sm:grid-cols-[10rem_1fr_16rem]">
            <label class="flex flex-col gap-1 text-zinc-600">
              <ng-container i18n="Champ, numéro de compte général">Compte</ng-container>
              <input class="input font-mono" list="comptes-rapprochement" autocomplete="off" data-champ="compte-operation" [(ngModel)]="s.compte" />
            </label>
            <label class="flex flex-col gap-1 text-zinc-600">
              <ng-container i18n="Champ, libellé de l'écriture">Libellé</ng-container>
              <input class="input" data-champ="libelle-operation" [(ngModel)]="s.libelle" />
            </label>
            @if (genre(s.compte); as g) {
              <label class="flex flex-col gap-1 text-zinc-600">
                @if (g === "client") {
                  <ng-container i18n="Champ">Client</ng-container>
                } @else {
                  <ng-container i18n="Champ">Fournisseur</ng-container>
                }
                <input class="input" [attr.list]="g === 'client' ? 'clients-rapprochement' : 'fournisseurs-rapprochement'" autocomplete="off" data-champ="tiers-operation" [(ngModel)]="s.tiers" />
              </label>
            }
          </div>
          <label class="mt-3 flex items-center gap-2 text-zinc-700">
            <input type="checkbox" class="size-4 accent-brand-600" data-champ="retenir" [(ngModel)]="s.retenir" />
            <ng-container i18n>Retenir ce compte pour les opérations de même libellé</ng-container>
          </label>
          <div class="mt-4 flex justify-end gap-2">
            <button type="button" class="btn btn-secondary" (click)="saisie.set(null)" i18n="bouton annuler|Ferme la saisie de l'écriture sans la créer">Annuler</button>
            <button type="button" class="btn btn-primary" data-action="creer-ecriture-operation" [disabled]="envoi() || !s.compte.trim()" (click)="creerEcriture()" i18n="écriture comptable|Bouton"
            >Créer l'écriture</button>
          </div>
        </section>
      }

      <div class="grid gap-4 xl:grid-cols-2">
        <section class="card overflow-x-auto" data-rapprochement="releve">
          <h2 class="border-b border-zinc-200 px-5 py-3 font-semibold text-zinc-900" i18n="Titre de la liste des opérations du relevé bancaire">{t.releve.length, plural,
            one {Relevé · {{ t.releve.length }} opération à pointer}
            other {Relevé · {{ t.releve.length }} opérations à pointer}
          }</h2>
          <table class="data-table">
            <tbody>
              @for (l of t.releve; track l.id) {
                <tr [attr.data-operation]="l.libelle" [class.bg-brand-50]="choixReleve().has(l.id)" (click)="basculer(choixReleve, l.id)">
                  <td class="w-8"><input type="checkbox" class="size-4 accent-brand-600" [checked]="choixReleve().has(l.id)" [attr.aria-label]="textes.choisir(l.libelle)" (click)="$event.stopPropagation(); basculer(choixReleve, l.id)" /></td>
                  <td class="w-24 text-sm">{{ l.date | dateApp: "courte" }}</td>
                  <td class="text-sm text-zinc-900">
                    {{ l.libelle }}
                    @if (l.reference) {
                      <span class="block text-xs text-zinc-500">{{ l.reference }}</span>
                    }
                    @if (l.contrepartie) {
                      <span class="block text-xs text-brand-700" i18n="Compte retenu pour les opérations de même libellé">Compte retenu : {{ l.contrepartie // i18n(ph="compte") }}</span>
                    }
                    <span class="mt-1 flex gap-3 text-xs" (click)="$event.stopPropagation()">
                      <button type="button" class="text-brand-700 hover:underline" data-action="ecriture-operation" title="Créer l'écriture (frais, agios…)"
                        i18n-title="écriture comptable|Infobulle du bouton"
                        (click)="ouvrirSaisie(l)"
                        i18n="écriture comptable|Bouton qui crée l'écriture d'une opération du relevé"
                      >Écriture…</button>
                      <button type="button" class="text-brand-700 hover:underline" data-action="formulaire-operation" (click)="ouvrirFormulaire(l)">
                        @if (l.montant > 0) {
                          <ng-container i18n="Bouton qui saisit l'encaissement d'une opération du relevé">Encaissement…</ng-container>
                        } @else {
                          <ng-container i18n="Bouton qui saisit le paiement fournisseur d'une opération du relevé">Paiement fournisseur…</ng-container>
                        }
                      </button>
                    </span>
                  </td>
                  <td class="w-28 text-right tabular-nums" [class.text-emerald-700]="l.montant > 0">{{ euros(l.montant) | currency: "EUR" }}</td>
                </tr>
              } @empty {
                <tr>
                  <td class="py-8 text-center text-sm text-zinc-500" i18n>Toutes les opérations sont pointées.</td>
                </tr>
              }
            </tbody>
          </table>
        </section>
        <section class="card overflow-x-auto" data-rapprochement="ecritures">
          <h2 class="border-b border-zinc-200 px-5 py-3 font-semibold text-zinc-900" i18n="écriture comptable|Titre de la liste des écritures du compte de la banque">
            Écritures du compte {{ t.compte // i18n(ph="compte") }} · {{ t.ecritures.length // i18n(ph="nombre") }} à pointer
          </h2>
          <table class="data-table">
            <tbody>
              @for (l of t.ecritures; track l.id) {
                <tr [attr.data-ligne-banque]="l.pieceRef" [class.bg-brand-50]="choixEcritures().has(l.id)" (click)="basculer(choixEcritures, l.id)">
                  <td class="w-8"><input type="checkbox" class="size-4 accent-brand-600" [checked]="choixEcritures().has(l.id)" [attr.aria-label]="textes.choisir(l.pieceRef)" (click)="$event.stopPropagation(); basculer(choixEcritures, l.id)" /></td>
                  <td class="w-24 text-sm">{{ l.date | dateApp: "courte" }}</td>
                  <td class="w-12 font-mono text-xs">{{ l.journal }}</td>
                  <td class="text-sm text-zinc-900">
                    <a [routerLink]="['/ecritures', l.ecritureId]" class="text-brand-700 hover:underline" (click)="$event.stopPropagation()">{{ l.pieceRef }}</a>
                    <span class="block text-xs text-zinc-500">{{ l.libelle }}</span>
                  </td>
                  <td class="w-28 text-right tabular-nums" [class.text-emerald-700]="l.montant > 0">{{ euros(l.montant) | currency: "EUR" }}</td>
                </tr>
              } @empty {
                <tr>
                  <td class="py-8 text-center text-sm text-zinc-500" i18n="écriture comptable|Liste vide">Toutes les écritures du compte sont pointées.</td>
                </tr>
              }
            </tbody>
          </table>
        </section>
      </div>
      <div class="sticky bottom-0 mt-4 flex flex-wrap items-center gap-3 rounded-xl border border-zinc-200 bg-white p-3 text-sm shadow-sm" data-rapprochement="selection">
        <span class="text-zinc-600">
          <ng-container i18n="écriture comptable|Totaux des opérations et des écritures choisies"
            >Relevé <span class="tabular-nums">{{ euros(totaux().releve) | currency: "EUR" // i18n(ph="releve") }}</span> · écritures
            <span class="tabular-nums">{{ euros(totaux().ecritures) | currency: "EUR" // i18n(ph="ecritures") }}</span></ng-container
          >
          @if (totaux().ecart !== 0) {
            ·
            <span class="font-medium text-amber-700" i18n="Écart entre les opérations et les écritures choisies"
              >écart {{ euros(totaux().ecart) | currency: "EUR" // i18n(ph="montant") }}</span
            >
          }
        </span>
        <button type="button" class="btn btn-primary ml-auto" data-action="pointer" [disabled]="envoi() || !totaux().pret" (click)="executer(pointer)" i18n="Bouton du rapprochement bancaire">Pointer</button>
      </div>
    }

    @if (vue() === "pointees" && tableau(); as t) {
      <div class="space-y-3" data-rapprochement="pointees">
        @for (p of t.pointages; track p.id) {
          <section class="card p-4 text-sm" [attr.data-pointage]="p.id">
            <div class="flex items-center gap-2">
              <span class="rounded-full bg-zinc-100 px-2 py-0.5 text-xs text-zinc-700">{{ modes[p.mode] }}</span>
              <button type="button" class="btn btn-secondary ml-auto" data-action="depointer" [disabled]="envoi()" (click)="executer(depointer(p.id))" i18n="Bouton du rapprochement bancaire">Dépointer</button>
            </div>
            <div class="mt-2 grid gap-2 lg:grid-cols-2">
              <ul>
                @for (l of p.releve; track l.id) {
                  <li class="flex justify-between gap-2"><span>{{ l.date | dateApp: "courte" }} · {{ l.libelle }}</span><span class="tabular-nums">{{ euros(l.montant) | currency: "EUR" }}</span></li>
                }
              </ul>
              <ul>
                @for (l of p.ecritures; track l.id) {
                  <li class="flex justify-between gap-2">
                    <span>{{ l.date | dateApp: "courte" }} · <a [routerLink]="['/ecritures', l.ecritureId]" class="text-brand-700 hover:underline">{{ l.pieceRef }}</a></span>
                    <span class="tabular-nums">{{ euros(l.montant) | currency: "EUR" }}</span>
                  </li>
                }
              </ul>
            </div>
          </section>
        } @empty {
          <p class="card px-6 py-12 text-center text-sm text-zinc-500" i18n>Rien n'est encore pointé.</p>
        }
      </div>
    }

    @if (vue() === "releves") {
      <section class="card overflow-x-auto" data-rapprochement="releves">
        <table class="data-table">
          <thead>
            <tr>
              <th scope="col" i18n="Colonne">Période</th>
              <th scope="col" i18n="Colonne">Fichier</th>
              <th scope="col" class="text-right" i18n="opérations bancaires|Colonne, opérations du relevé">Opérations</th>
              <th scope="col" class="text-right" i18n="accord avec « opération »|Colonne, opérations pointées">Pointées</th>
              <th scope="col" class="text-right" i18n="Colonne, solde bancaire au début du relevé">Solde initial</th>
              <th scope="col" class="text-right" i18n="Colonne, solde bancaire à la fin du relevé">Solde final</th>
              <th scope="col"><span class="sr-only" i18n="Colonne des boutons d'action">Actions</span></th>
            </tr>
          </thead>
          <tbody>
            @for (r of releves(); track r.id) {
              <tr [attr.data-releve]="r.fichier">
                <td i18n="Période d'un relevé bancaire">Du {{ r.dateDebut | dateApp: "courte" // i18n(ph="du") }} au {{ r.dateFin | dateApp: "courte" // i18n(ph="au") }}</td>
                <td class="text-sm">{{ r.fichier }} <span class="text-xs text-zinc-500">· {{ formats[r.format] }}</span></td>
                <td class="text-right tabular-nums">{{ r.operations }}</td>
                <td class="text-right tabular-nums">{{ r.pointees }}</td>
                <td class="text-right tabular-nums">{{ r.soldeDebut === null ? "" : (euros(r.soldeDebut) | currency: "EUR") }}</td>
                <td class="text-right tabular-nums">{{ r.soldeFin === null ? "" : (euros(r.soldeFin) | currency: "EUR") }}</td>
                <td class="text-right"><button type="button" class="btn-icon" data-action="supprimer-releve" [attr.aria-label]="textes.supprimerReleve(r.fichier)" (click)="supprimerReleve(r)"><app-icon name="trash" class="size-4" /></button></td>
              </tr>
            } @empty {
              <tr>
                <td colspan="7" class="py-8 text-center text-sm text-zinc-500" i18n>Aucun relevé importé pour cette banque.</td>
              </tr>
            }
          </tbody>
        </table>
      </section>
    }

    @if (vue() === "etat") {
      <section class="card mb-4 flex flex-wrap items-end gap-4 p-4 text-sm">
        <label class="flex flex-col gap-1 text-zinc-600">
          <ng-container i18n="Date de l'état de rapprochement">Au</ng-container>
          <input type="date" class="input w-auto" data-champ="au" [value]="etat()?.au ?? ''" (change)="chargerEtat($any($event.target).value)" />
        </label>
        <button type="button" class="btn btn-secondary ml-auto" data-action="apercu-etat" [disabled]="!etat()" (click)="ouvrirApercu()">
          <app-icon name="printer" class="size-4" />
          <ng-container i18n>Aperçu et impression</ng-container>
        </button>
      </section>
      @if (etat(); as e) {
        <section class="card overflow-x-auto" data-rapprochement="etat">
          <table class="data-table">
            <tbody>
              <tr class="font-medium">
                <td colspan="3" i18n="État de rapprochement">Solde de la banque au {{ e.au | dateApp: "courte" // i18n(ph="date") }} d'après les relevés</td>
                <td class="text-right tabular-nums" data-etat="solde-releve">
                  @if (e.soldeReleve === null) {
                    <ng-container i18n="accord avec « solde »|Solde de la banque sans relevé">inconnu</ng-container>
                  } @else {
                    {{ euros(e.soldeReleve) | currency: "EUR" }}
                  }
                </td>
              </tr>
              <tr>
                <td colspan="3" i18n="solde comptable|État de rapprochement">Solde du compte {{ e.compte // i18n(ph="compte") }}</td>
                <td class="text-right tabular-nums" data-etat="solde-comptable">{{ euros(e.soldeComptable) | currency: "EUR" }}</td>
              </tr>
              <tr class="bg-zinc-50">
                <td colspan="4" class="font-medium" i18n="écriture comptable|État de rapprochement, avec leur nombre">
                  Écritures pas encore passées en banque ({{ e.ecritures.length // i18n(ph="nombre") }})
                </td>
              </tr>
              @for (l of e.ecritures; track l.id) {
                <tr>
                  <td class="w-24 text-sm">{{ l.date | dateApp: "courte" }}</td>
                  <td class="w-36 text-sm">{{ l.pieceRef }}</td>
                  <td class="text-sm">{{ l.libelle }}</td>
                  <td class="text-right tabular-nums">{{ euros(l.montant) | currency: "EUR" }}</td>
                </tr>
              }
              <tr class="bg-zinc-50">
                <td colspan="4" class="font-medium" i18n="État de rapprochement, avec leur nombre">
                  Opérations du relevé pas encore comptabilisées ({{ e.releve.length // i18n(ph="nombre") }})
                </td>
              </tr>
              @for (l of e.releve; track l.id) {
                <tr>
                  <td class="text-sm">{{ l.date | dateApp: "courte" }}</td>
                  <td class="text-sm">{{ l.reference ?? "" }}</td>
                  <td class="text-sm">{{ l.libelle }}</td>
                  <td class="text-right tabular-nums">{{ euros(l.montant) | currency: "EUR" }}</td>
                </tr>
              }
              <tr class="font-medium">
                <td colspan="3" i18n="État de rapprochement">Solde rapproché</td>
                <td class="text-right tabular-nums">{{ euros(e.soldeRapproche) | currency: "EUR" }}</td>
              </tr>
            </tbody>
            <tfoot>
              <tr class="font-semibold">
                <td colspan="3" i18n="État de rapprochement">Écart avec la banque</td>
                <td class="text-right tabular-nums" data-etat="ecart" [class.text-emerald-700]="e.ecart === 0" [class.text-rose-700]="e.ecart !== null && e.ecart !== 0">
                  {{ e.ecart === null ? "—" : (euros(e.ecart) | currency: "EUR") }}
                </td>
              </tr>
            </tfoot>
          </table>
        </section>
      }
    }

    @if (ref(); as r) {
      <datalist id="comptes-rapprochement">
        @for (c of comptesActifs(); track c.numero) {
          <option [value]="c.numero">{{ c.numero }} · {{ c.libelle }}</option>
        }
      </datalist>
      <datalist id="clients-rapprochement">
        @for (t of clients(); track t.id) {
          <option [value]="texte(t)"></option>
        }
      </datalist>
      <datalist id="fournisseurs-rapprochement">
        @for (t of fournisseurs(); track t.id) {
          <option [value]="texte(t)"></option>
        }
      </datalist>
    }
    @if (apercu(); as a) {
      <app-apercu-pdf [chargeur]="a" [enregistrable]="true" (fermer)="apercu.set(null)" />
    }
  `,
})
export class RapprochementComponent {
  private readonly service = inject(ComptaService);
  private readonly parametres = inject(ParametresService);
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);
  private readonly preferences = inject(PreferencesService);

  protected readonly banques = signal<Banque[]>([]);
  protected readonly banqueId = signal<number | null>(null);
  protected readonly vue = signal<Vue>("a_pointer");
  protected readonly ref = signal<Referentiel | null>(null);
  protected readonly tableau = signal<TableauRapprochement | null>(null);
  protected readonly releves = signal<ReleveResume[]>([]);
  protected readonly etat = signal<EtatRapprochement | null>(null);
  protected readonly choixReleve = signal<ReadonlySet<number>>(new Set());
  protected readonly choixEcritures = signal<ReadonlySet<number>>(new Set());
  protected readonly analyse = signal<AnalyseReleve | null>(null);
  protected readonly correspondance = signal<CorrespondanceCsv | null>(null);
  private chemin: string | null = null;
  protected readonly bilan = signal<BilanImport | null>(null);
  protected readonly saisie = signal<SaisieOperation | null>(null);
  protected readonly erreur = signal<string | null>(null);
  protected readonly envoi = signal(false);
  protected readonly apercu = signal<(() => Promise<Apercu>) | null>(null);

  protected readonly euros = euros;
  protected readonly texte = texteTiers;
  protected readonly genre = (compte: string) => genreTiers(compte.trim());
  protected readonly formats = LIBELLES_FORMAT_RELEVE;
  protected readonly modes: Record<string, string> = {
    auto: $localize`:Mode d'un pointage:Automatique`,
    manuel: $localize`:Mode d'un pointage:À la main`,
    anterieur: $localize`:Mode d'un pointage, écritures d'avant le premier relevé:Avant le premier relevé`,
  };
  protected readonly champsCsv: { cle: keyof CorrespondanceCsv; libelle: string; facultatif: boolean }[] = [
    { cle: "colonneDate", libelle: $localize`:Colonne d'un relevé CSV:Date`, facultatif: false },
    { cle: "colonneLibelle", libelle: $localize`:Colonne d'un relevé CSV:Libellé`, facultatif: false },
    { cle: "colonneMontant", libelle: $localize`:Colonne d'un relevé CSV:Montant (signé)`, facultatif: true },
    { cle: "colonneDebit", libelle: $localize`:Colonne d'un relevé CSV:Débit`, facultatif: true },
    { cle: "colonneCredit", libelle: $localize`:Colonne d'un relevé CSV:Crédit`, facultatif: true },
    { cle: "colonneReference", libelle: $localize`:Colonne d'un relevé CSV:Référence`, facultatif: true },
  ];
  protected readonly textes = {
    choisir: (quoi: string) => $localize`:Libellé accessible de la case à cocher d'une ligne:Choisir ${quoi}:piece:`,
    supprimerReleve: (fichier: string) => $localize`:Libellé accessible du bouton:Supprimer le relevé ${fichier}:fichier:`,
  };

  protected readonly onglets = computed(() => [
    { id: "a_pointer", libelle: $localize`:Onglet du rapprochement bancaire:À pointer`, nombre: this.tableau()?.releve.length ?? null },
    { id: "pointees", libelle: $localize`:accord avec « opération »|Onglet du rapprochement bancaire:Pointées` },
    { id: "releves", libelle: $localize`:Onglet du rapprochement bancaire:Relevés` },
    { id: "etat", libelle: $localize`:Onglet du rapprochement bancaire:État de rapprochement` },
  ]);
  protected readonly comptesActifs = computed(() => this.ref()?.comptes.filter((c) => c.actif) ?? []);
  protected readonly clients = computed(() => this.ref()?.tiers.filter((t) => t.genre === "client" && !t.archive) ?? []);
  protected readonly fournisseurs = computed(() => this.ref()?.tiers.filter((t) => t.genre === "fournisseur" && !t.archive) ?? []);
  protected readonly connues = computed(() => this.tableau()?.releve.filter((l) => l.contrepartie).length ?? 0);
  protected readonly totaux = computed(() => {
    const t = this.tableau();
    return totauxPointage(t?.releve.filter((l) => this.choixReleve().has(l.id)) ?? [], t?.ecritures.filter((l) => this.choixEcritures().has(l.id)) ?? []);
  });

  constructor() {
    void this.demarrer();
  }

  private async demarrer(): Promise<void> {
    if (!this.service.disponible) {
      this.erreur.set(versErreurApp(null).message);
      return;
    }
    try {
      const [banques, ref, memorisee] = await Promise.all([
        this.parametres.listerBanques(),
        this.service.referentiel(),
        this.preferences.lire<number | null>(CLE_BANQUE, null),
      ]);
      const actives = banques.filter((b) => b.actif);
      this.banques.set(actives);
      this.ref.set(ref);
      const q = this.route.snapshot.queryParamMap;
      const demandee = Number(q.get("banque")) || memorisee || null;
      this.banqueId.set(actives.find((b) => b.id === demandee)?.id ?? actives.find((b) => b.parDefaut)?.id ?? actives[0]?.id ?? null);
      const vue = q.get("vue");
      if (vue === "pointees" || vue === "releves" || vue === "etat") this.vue.set(vue);
      const aPointer = Number(q.get("pointer")) || null;
      if (aPointer) {
        const ok = await this.service.pointerOperation(aPointer);
        if (ok) this.notifications.succes($localize`:règlement client|Au retour de la saisie d'un règlement:Opération pointée avec son règlement.`);
        else this.notifications.info($localize`L'opération n'a pas pu être pointée d'elle-même : pointez-la à la main.`);
        void this.router.navigate([], { queryParams: { pointer: null, banque: this.banqueId() }, queryParamsHandling: "merge", replaceUrl: true });
      }
      if (!this.banqueId()) {
        this.erreur.set($localize`:Trésorerie › Banque › Banques est un chemin du menu:Aucune banque active : ajoutez-en une dans Trésorerie › Banque › Banques.`);
        return;
      }
      await this.charger();
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected changerBanque(id: number): void {
    this.banqueId.set(id);
    void this.preferences.ecrire(CLE_BANQUE, id).catch(() => undefined);
    this.bilan.set(null);
    this.saisie.set(null);
    void this.charger();
  }

  protected changerVue(vue: Vue): void {
    this.vue.set(vue);
    void this.charger();
  }

  protected basculer(choix: typeof this.choixReleve, id: number): void {
    const s = new Set(choix());
    if (s.has(id)) s.delete(id);
    else s.add(id);
    choix.set(s);
  }

  protected async charger(): Promise<void> {
    const banque = this.banqueId();
    if (!banque) return;
    try {
      if (this.vue() === "releves") this.releves.set(await this.service.releves(banque));
      else if (this.vue() === "etat") await this.chargerEtat(null);
      this.tableau.set(await this.service.rapprochement(banque, this.vue() === "pointees"));
      this.choixReleve.set(new Set());
      this.choixEcritures.set(new Set());
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected async chargerEtat(au: string | null): Promise<void> {
    const banque = this.banqueId();
    if (!banque) return;
    try {
      this.etat.set(await this.service.etatRapprochement(banque, au || null));
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  // --- Import ----------------------------------------------------------------------------------

  protected async choisirFichier(): Promise<void> {
    const banque = this.banqueId();
    if (!banque) return;
    const chemin = await choisirFichierAOuvrir({
      titre: $localize`:Titre de la fenêtre d'ouverture:Importer un relevé bancaire`,
      filtres: [{ name: $localize`:Type de fichier dans la fenêtre d'ouverture:Relevés (OFX, CAMT.053, CFONB, CSV)`, extensions: ["ofx", "qfx", "xml", "txt", "cfonb", "dat", "csv"] }],
    });
    if (!chemin) return;
    this.chemin = chemin;
    this.bilan.set(null);
    try {
      const a = await this.service.analyserReleve(banque, chemin);
      if (a.csv) {
        this.analyse.set(a);
        this.correspondance.set({ ...a.csv.correspondance });
      } else {
        this.analyse.set(null);
        await this.importer();
      }
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected colonne(cle: keyof CorrespondanceCsv): unknown {
    return this.correspondance()?.[cle] ?? null;
  }

  protected poserColonne(cle: keyof CorrespondanceCsv, valeur: number | null): void {
    const c = this.correspondance();
    if (!c) return;
    const suite = { ...c, [cle]: valeur };
    // Un montant signé, ou débit et crédit.
    if (cle === "colonneMontant" && valeur !== null) Object.assign(suite, { colonneDebit: null, colonneCredit: null });
    if ((cle === "colonneDebit" || cle === "colonneCredit") && valeur !== null) suite.colonneMontant = null;
    this.correspondance.set(suite);
  }

  protected poserEntete(valeur: number): void {
    const c = this.correspondance();
    if (c) this.correspondance.set({ ...c, lignesEntete: Math.max(0, Number(valeur) || 0) });
  }

  protected async importer(): Promise<void> {
    const banque = this.banqueId();
    if (!banque || !this.chemin) return;
    this.envoi.set(true);
    try {
      const b = await this.service.importerReleve(banque, this.chemin, this.analyse()?.csv ? this.correspondance() : null);
      this.bilan.set(b);
      this.analyse.set(null);
      this.vue.set("a_pointer");
      await this.charger();
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  // --- Pointage ------------------------------------------------------------------------------

  protected async executer(action: () => Promise<string | null>): Promise<void> {
    this.envoi.set(true);
    try {
      const message = await action();
      if (message) this.notifications.succes(message);
      await this.charger();
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  protected readonly pointer = async (): Promise<string> => {
    await this.service.pointer(this.banqueId()!, [...this.choixReleve()], [...this.choixEcritures()]);
    return $localize`:Après le pointage d'opérations et d'écritures:Pointé.`;
  };

  protected readonly pointerAuto = async (): Promise<string> => {
    const n = await this.service.pointerAutomatiquement(this.banqueId()!);
    if (!n) return $localize`Rien de plus ne se pointe tout seul.`;
    return selonNombre(n, {
      one: $localize`:Après Pointer automatiquement:${n}:nombre: pointage automatique.`,
      other: $localize`:Après Pointer automatiquement:${n}:nombre: pointages automatiques.`,
    });
  };

  protected readonly ecrituresConnues = async (): Promise<string> => {
    const r = await this.service.creerEcrituresConnues(this.banqueId()!);
    if (r.erreurs.length) this.erreur.set(r.erreurs.join(" "));
    return selonNombre(r.creees, {
      one: $localize`:écriture comptable|Après la création des écritures connues:${r.creees}:nombre: écriture créée et pointée.`,
      other: $localize`:écriture comptable|Après la création des écritures connues:${r.creees}:nombre: écritures créées et pointées.`,
    });
  };

  protected readonly anterieures = async (): Promise<string> => {
    const r = await this.service.pointerAnterieures(this.banqueId()!);
    if (r.avertissement) this.erreur.set(r.avertissement);
    return selonNombre(r.pointees, {
      one: $localize`:écriture comptable|Après le pointage des écritures d'avant le premier relevé:${r.pointees}:nombre: écriture d'avant le premier relevé pointée.`,
      other: $localize`:écriture comptable|Après le pointage des écritures d'avant le premier relevé:${r.pointees}:nombre: écritures d'avant le premier relevé pointées.`,
    });
  };

  protected depointer(id: number): () => Promise<string> {
    return async () => {
      await this.service.depointer(id);
      return $localize`:Après le dépointage:Dépointé.`;
    };
  }

  // --- Depuis une opération -------------------------------------------------------------------

  protected async ouvrirSaisie(l: LigneReleve): Promise<void> {
    let compte = l.contrepartie ?? "";
    try {
      if (!compte) compte = (await this.service.suggestionReleve(l.id)).compte ?? "";
    } catch {
      // Sans proposition : le compte reste à choisir.
    }
    this.saisie.set({ ligne: l, compte, libelle: l.libelle, tiers: "", retenir: true });
  }

  protected async creerEcriture(): Promise<void> {
    const s = this.saisie();
    if (!s) return;
    const g = genreTiers(s.compte.trim());
    const t = g ? tiersSaisi(this.ref()?.tiers ?? [], g, s.tiers) : null;
    await this.executer(async () => {
      await this.service.creerEcritureReleve({
        ligneId: s.ligne.id,
        compte: s.compte.trim(),
        libelle: s.libelle,
        clientId: t?.genre === "client" ? t.id : null,
        fournisseurId: t?.genre === "fournisseur" ? t.id : null,
        retenir: s.retenir,
      });
      this.saisie.set(null);
      return $localize`:écriture comptable|Après la création de l'écriture d'une opération:Écriture créée et pointée.`;
    });
  }

  protected async ouvrirFormulaire(l: LigneReleve): Promise<void> {
    try {
      const s = await this.service.suggestionReleve(l.id);
      const lien = lienDepuisOperation(l, this.banqueId()!, s);
      await this.router.navigate([lien.route], { queryParams: lien.queryParams });
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  // --- Relevés et état -------------------------------------------------------------------------

  protected async supprimerReleve(r: ReleveResume): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`Supprimer ce relevé ?`,
      message: selonNombre(r.operations, {
        one: $localize`:Confirmation de la suppression d'un relevé bancaire:L'opération du relevé « ${r.fichier}:fichier: » est supprimée et son pointage défait. Les écritures restent.`,
        other: $localize`:Confirmation de la suppression d'un relevé bancaire:Les ${r.operations}:nombre: opérations du relevé « ${r.fichier}:fichier: » sont supprimées et leurs pointages défaits. Les écritures restent.`,
      }),
      libelleConfirmer: $localize`:Bouton qui confirme la suppression:Supprimer`,
      danger: true,
    });
    if (!ok) return;
    await this.executer(async () => {
      await this.service.supprimerReleve(r.id);
      return $localize`Relevé supprimé.`;
    });
  }

  protected ouvrirApercu(): void {
    const banque = this.banqueId();
    const au = this.etat()?.au ?? null;
    if (banque) this.apercu.set(() => this.service.apercuEtatRapprochement(banque, au));
  }
}
