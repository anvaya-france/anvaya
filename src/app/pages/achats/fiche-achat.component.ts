import { DomSanitizer, SafeResourceUrl } from "@angular/platform-browser";
import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { FormsModule } from "@angular/forms";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";
import { map } from "rxjs";

import {
  ActionAchat,
  DocumentAchat,
  INFO_ETAT_ACHAT,
  INFO_RECEPTION,
  INFO_TYPE_ACHAT,
  LIBELLES_LIEU_LIVRAISON,
  LigneAchat,
  SuiviLigneAchat,
  TypeAchat,
  LienAchat,
  libelleEtatAchat,
  pieceAffichee,
  texteLienAchat,
  texteSuiviAchat,
} from "../../core/achats/achats.model";
import { AchatsService } from "../../core/achats/achats.service";
import { DECIMALES, depuisUnites, euros, versUnites } from "../../core/calcul/calcul";
import { MoyenPaiement } from "../../core/parametres/parametres.model";
import { ParametresService } from "../../core/parametres/parametres.service";
import { versErreurApp } from "../../core/commande";
import { EnvoiEmail } from "../../core/email/email.model";
import { Apercu, ImpressionService } from "../../core/impression/impression.service";
import { choisirFichierAOuvrir, nomFichier } from "../../core/dialogues";
import { INFO_TYPE_DOCUMENT } from "../../core/ventes/ventes.model";
import { SourceEnvoi, EnvoiEmailComponent } from "../../shared/email/envoi-email";
import { IconComponent } from "../../shared/icon.component";
import { EcrituresSourceComponent } from "../../shared/compta/ecritures-source";
import { ApercuPdfComponent } from "../../shared/impression/apercu-pdf";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { NotificationService } from "../../shared/ui/notifications";
import { ChoixModeleImpressionComponent } from "../../shared/impression/choix-modele";
import { infoLangue, Langue, localeCourante } from "../../core/i18n/langue";
import { DateAppPipe } from "../../core/i18n/dates";
import { selonNombre } from "../../core/i18n/pluriel";

type Transition = "refuser" | "cloturer" | "annuler";

const TEXTES_TRANSITION: Record<Transition, { titre: string; bouton: string; placeholder: string }> = {
  refuser: {
    titre: $localize`:Motif du refus d'une demande de prix:Refuser la demande de prix - motif`,
    bouton: $localize`:Refus d'une demande de prix:Refuser`,
    placeholder: $localize`Prix trop élevés, délai trop long…`,
  },
  cloturer: {
    titre: $localize`:clôture d'une commande|Motif de la clôture d'une commande fournisseur:Clôturer la commande : le reste à recevoir est abandonné - motif`,
    bouton: $localize`:clôture d'une commande|Bouton:Clôturer`,
    placeholder: $localize`Reste abandonné, article plus fabriqué…`,
  },
  annuler: {
    titre: $localize`:annuler un document|Motif de l'annulation d'une commande fournisseur:Annuler la commande - motif`,
    bouton: $localize`:annuler un document|Bouton:Annuler la commande`,
    placeholder: $localize`Commande passée ailleurs…`,
  },
};

/** Fiche d'une demande de prix, d'une commande fournisseur (7A), d'une réception (7B), d'une
 *  facture ou d'un avoir fournisseur (7C). */
@Component({
  selector: "app-fiche-achat",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, FormsModule, RouterLink, IconComponent, ApercuPdfComponent, EnvoiEmailComponent, EcrituresSourceComponent, ChoixModeleImpressionComponent],
  template: `
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    @if (doc(); as d) {
      <div class="mb-6 flex flex-wrap items-start justify-between gap-4">
        <div class="min-w-0">
          <div class="flex flex-wrap items-center gap-3">
            <h1 class="text-2xl font-semibold tracking-tight text-zinc-900">
              {{ info.libelle }} <span class="font-mono" data-achat="numero">{{ d.numero }}</span>
              @if (facture && d.numeroFournisseur) {
                <span class="ml-1 text-base font-normal text-zinc-500" data-achat="numero-fournisseur">n° {{ d.numeroFournisseur }}</span>
              }
            </h1>
            <span class="inline-flex rounded-full px-2.5 py-0.5 text-xs font-medium ring-1 ring-inset" [class]="badge(d)" [attr.data-etat-achat]="d.etat">{{ libelleEtat(d) }}</span>
            @if (receptionAffichee(d); as r) {
              <span class="inline-flex rounded-full px-2.5 py-0.5 text-xs font-medium ring-1 ring-inset" [class]="r.badge" [attr.data-reception]="d.reception">{{ r.libelle }}</span>
            }
          </div>
          <p class="mt-1 flex flex-wrap items-center gap-x-2 text-sm text-zinc-500">
            <a [routerLink]="['/fournisseurs', d.fournisseurId]" class="font-medium text-zinc-700 hover:text-brand-700 hover:underline" data-achat="fournisseur">{{ d.fournisseurNom }}</a>
            <span aria-hidden="true">·</span>
            <span>{{ d.date | dateApp: "longue" }}</span>
            @if (d.objet) {
              <span aria-hidden="true">·</span>
              <span>{{ d.objet }}</span>
            }
          </p>
        </div>
        <div class="flex flex-wrap gap-2">
          @if (a("enregistrer")) {
            <button type="button" class="btn btn-primary" data-action="enregistrer_facture" [disabled]="envoi()" (click)="enregistrerFacture()">
              <app-icon name="check" class="size-4" />
              @if (d.type === "avoir_fournisseur") {
                <ng-container i18n>Enregistrer l'avoir</ng-container>
              } @else {
                <ng-container i18n>Enregistrer la facture</ng-container>
              }
            </button>
          }
          @if (a("facturer")) {
            <button type="button" class="btn btn-primary" data-action="facturer" [disabled]="envoi()" (click)="facturer()">
              <app-icon name="file-text" class="size-4" />
              <ng-container i18n="Bouton qui crée la facture fournisseur d'une commande ou d'une réception">Facturer</ng-container>
            </button>
          }
          @if (a("creer_avoir")) {
            <button type="button" class="btn btn-secondary" data-action="creer_avoir_fournisseur" [disabled]="envoi()" (click)="crediter()">
              <app-icon name="rotate-ccw" class="size-4" />
              <ng-container i18n>Créer un avoir</ng-container>
            </button>
          }
          @if (a("receptionner")) {
            <button type="button" class="btn btn-primary" data-action="receptionner" [disabled]="envoi()" (click)="receptionner()">
              <app-icon name="truck" class="size-4" />
              <ng-container i18n="Bouton qui prépare la réception d'une commande fournisseur">Réceptionner</ng-container>
            </button>
          }
          @if (a("valider")) {
            <button type="button" class="btn btn-primary" data-action="valider" [disabled]="envoi()" (click)="valider()">
              <app-icon name="check" class="size-4" />
              <ng-container i18n>Valider la réception</ng-container>
            </button>
          }
          @if (!facture) {
            <button type="button" class="btn btn-secondary" data-action="apercu" (click)="apercu.set(true)">
              <app-icon name="printer" class="size-4" />
              <ng-container i18n="Bouton, aperçu avant impression">Aperçu</ng-container>
            </button>
          }
          @if (a("envoyer_email")) {
            <button type="button" class="btn btn-secondary" data-action="envoyer_email" (click)="envoiEmail.set(true)">
              <app-icon name="mail" class="size-4" />
              <ng-container i18n>Envoyer par email</ng-container>
            </button>
          }
          @if (a("marquer_envoyee")) {
            <button type="button" class="btn btn-secondary" data-action="marquer_envoyee" [disabled]="envoi()" (click)="changer('marquer_envoyee')">
              @if (d.type === "commande_fournisseur") {
                <ng-container i18n="accord avec « commande fournisseur »|Bouton">Marquer comme envoyée</ng-container>
              } @else {
                <ng-container i18n="accord avec « demande de prix »|Bouton">Marquer comme envoyée</ng-container>
              }
            </button>
          }
          @if (a("accepter")) {
            <button type="button" class="btn btn-primary" data-action="accepter_commander" [disabled]="envoi()" (click)="accepter()">
              <app-icon name="check" class="size-4" />
              <ng-container i18n>Accepter et commander</ng-container>
            </button>
          }
          @if (a("refuser")) {
            <button type="button" class="btn btn-secondary" data-action="refuser" (click)="ouvrirTransition('refuser')" i18n="Refus d'une demande de prix">Refuser…</button>
          }
          @if (a("cloturer")) {
            <button type="button" class="btn btn-secondary" data-action="cloturer" (click)="ouvrirTransition('cloturer')" i18n="clôture d'une commande|Bouton">Clôturer…</button>
          }
          @if (a("annuler")) {
            <button type="button" class="btn btn-secondary text-rose-700" data-action="annuler" (click)="ouvrirTransition('annuler')" i18n="annuler un document|Bouton">Annuler…</button>
          }
          @if (a("rouvrir")) {
            <button type="button" class="btn btn-secondary" data-action="rouvrir" [disabled]="envoi()" (click)="changer('rouvrir')" i18n="Bouton qui rouvre un document">Rouvrir</button>
          }
          @if (a("modifier")) {
            <a [routerLink]="[info.route, d.id, 'modifier']" class="btn btn-secondary" data-action="modifier">
              <app-icon name="pencil" class="size-4" />
              <ng-container i18n="Bouton">Modifier</ng-container>
            </a>
          }
          @if (a("dupliquer")) {
            <button type="button" class="btn btn-secondary" data-action="dupliquer" [disabled]="envoi()" (click)="dupliquer()">
              <app-icon name="copy" class="size-4" />
              <ng-container i18n="Bouton">Dupliquer</ng-container>
            </button>
          }
          @if (a("supprimer")) {
            <button type="button" class="btn btn-secondary text-rose-700" data-action="supprimer" (click)="supprimer()">
              <app-icon name="trash" class="size-4" />
              <ng-container i18n="Bouton">Supprimer</ng-container>
            </button>
          }
        </div>
      </div>

      @if (transition(); as t) {
        <form class="card mb-6 flex flex-wrap items-end gap-4 p-4" [attr.data-transition]="t" (ngSubmit)="confirmerTransition(t)">
          <label class="block min-w-72 flex-1">
            <span class="label">{{ textes[t].titre }}</span>
            <input class="input" name="motif" [(ngModel)]="motif" [placeholder]="textes[t].placeholder" />
          </label>
          <div class="flex gap-2">
            <button type="button" class="btn btn-secondary" (click)="transition.set(null)" i18n="Bouton qui ferme le formulaire sans rien faire">Retour</button>
            <button type="submit" class="btn btn-primary" [disabled]="envoi()">{{ textes[t].bouton }}</button>
          </div>
        </form>
      }
      @if (d.motif && (d.etat === "refusee" || d.etat === "cloturee" || d.etat === "annulee")) {
        <div class="mb-4 rounded-lg border border-zinc-200 bg-zinc-50 p-4 text-sm text-zinc-700" role="note" data-achat="motif" i18n="Motif d'un refus, d'une clôture ou d'une annulation">{{ libelleEtat(d) // i18n(ph="etat") }} : {{ d.motif // i18n(ph="motif") }}</div>
      }

      <div class="grid gap-6 lg:grid-cols-3">
        <section class="card p-5 lg:col-span-2">
          <table class="w-full text-sm" data-achat="lignes">
            <thead class="text-left text-xs text-zinc-500">
              <tr>
                <th class="py-2 pr-2" i18n="Colonne, référence de l'article">Réf.</th>
                <th class="py-2 pr-2" i18n="Colonne">Désignation</th>
                <th class="py-2 pr-2 text-right" i18n="Colonne">Quantité</th>
                @if (suiviVisible(d)) {
                  <th class="py-2 pr-2 text-right" i18n="Colonne, quantité reçue">Reçu</th>
                  <th class="py-2 pr-2 text-right" i18n="Colonne, quantité qui reste à recevoir">Reste</th>
                  @if (factureVisible(d)) {
                    <th class="py-2 pr-2 text-right" i18n="Colonne, quantité facturée">Facturé</th>
                  }
                }
                @if (avecPrix) {
                  <th class="py-2 pr-2 text-right" i18n="Colonne">Prix HT</th>
                  <th class="py-2 pr-2 text-right" i18n="remise de prix|Colonne">Remise</th>
                  <th class="py-2 text-right" i18n="Colonne">Total HT</th>
                }
              </tr>
            </thead>
            <tbody class="divide-y divide-zinc-100">
              @for (l of d.lignes; track l.id) {
                <tr [class.font-medium]="l.type === 'titre'" [attr.data-ligne-achat]="l.id">
                  <td class="py-2 pr-2 font-mono text-xs text-zinc-500">{{ l.code }}</td>
                  <td class="py-2 pr-2">
                    {{ l.designation }}
                    @if (l.description) {
                      <p class="text-xs text-zinc-500">{{ l.description }}</p>
                    }
                    @if (d.type === "bon_reception" && suiviDe(d, l); as s) {
                      <p class="text-xs text-zinc-500" data-suivi-reception>{{ texteSuivi(s, l.quantite, true, d.etat === "valide") }}</p>
                    }
                    @if (facture && l.compteAchat) {
                      <p class="text-xs text-zinc-500" data-compte i18n="Compte comptable d'achat de la ligne">Compte {{ l.compteAchat // i18n(ph="compte") }}</p>
                    }
                    @for (c of controlesDe(d, l); track $index) {
                      <p class="text-xs text-amber-700" data-controle>{{ c }}</p>
                    }
                  </td>
                  <td class="py-2 pr-2 text-right tabular-nums">{{ quantite(l) }}</td>
                  @if (suiviVisible(d)) {
                    @if (suiviDe(d, l); as s) {
                      <td class="py-2 pr-2 text-right tabular-nums" data-recu>{{ s.recevable || s.recu ? qte(s.recu) : "" }}</td>
                      <td class="py-2 pr-2 text-right tabular-nums" [class.text-amber-700]="s.recevable && s.reste > 0" data-reste>{{ s.recevable ? qte(s.reste) : "" }}</td>
                      @if (factureVisible(d)) {
                        <td class="py-2 pr-2 text-right tabular-nums" data-facture>{{ s.facture ? qte(s.facture) : "" }}</td>
                      }
                    } @else {
                      <td></td>
                      <td></td>
                      @if (factureVisible(d)) {
                        <td></td>
                      }
                    }
                  }
                  @if (avecPrix) {
                    <td class="py-2 pr-2 text-right tabular-nums">{{ prix(l) }}</td>
                    <td class="py-2 pr-2 text-right tabular-nums">{{ l.remise ? pourcent(l.remise) : "" }}</td>
                    <td class="py-2 text-right tabular-nums">{{ l.totalHt !== null ? montant(l.totalHt) : "" }}</td>
                  }
                </tr>
              }
            </tbody>
          </table>
          @if (avecPrix) {
            <dl class="mt-4 ml-auto w-64 space-y-1 text-sm" data-achat="totaux">
              <div class="flex justify-between"><dt i18n>Total HT</dt><dd class="tabular-nums">{{ montant(d.totalHt) }}</dd></div>
              @for (t of d.tva; track $index) {
                <div class="flex justify-between text-zinc-600"><dt i18n="Ligne de TVA des totaux, avec son taux">TVA {{ pourcent(t.tauxTva) // i18n(ph="taux") }}</dt><dd class="tabular-nums">{{ montant(t.tva) }}</dd></div>
              }
              <div class="flex justify-between font-semibold"><dt i18n>Total TTC</dt><dd class="tabular-nums">{{ montant(d.totalTtc) }}</dd></div>
            </dl>
          } @else if (d.type === "demande_prix") {
            <p class="mt-4 text-xs text-zinc-500" i18n>Une demande de prix part sans prix : le fournisseur répond avec les siens.</p>
          }
          @if (d.ecartsPrix.length) {
            <div class="mt-6 rounded-lg border border-sky-200 bg-sky-50 p-4" data-achat="ecarts-prix">
              <h2 class="text-sm font-medium text-sky-900" i18n>Prix d'achat différents de ceux connus chez {{ d.fournisseurNom // i18n(ph="fournisseur") }}</h2>
              <table class="mt-2 w-full text-sm">
                <tbody>
                  @for (e of d.ecartsPrix; track e.ligneId) {
                    <tr [attr.data-ecart]="e.ligneId">
                      <td class="w-8 py-1"><input type="checkbox" class="size-4 accent-brand-600" [checked]="ecartCoche(e.ligneId)" (change)="cocherEcart(e.ligneId)" [attr.aria-label]="libelleMettreAJour(e.designation)" /></td>
                      <td class="py-1 pr-2">
                        <span class="font-mono text-xs text-zinc-500">{{ e.code }}</span> {{ e.designation }}
                        @if (e.principal) {
                          <span class="text-xs text-zinc-500" i18n>(fournisseur principal : le prix d'achat de l'article suivra)</span>
                        }
                      </td>
                      <td class="py-1 pr-2 text-right tabular-nums text-zinc-500">{{ e.ancienNet !== null ? prixNet(e.ancienNet) : pasEncoreDePrix }}</td>
                      <td class="py-1 text-right font-medium tabular-nums">→ {{ prixNet(e.nouveauNet) }}</td>
                    </tr>
                  }
                </tbody>
              </table>
              <div class="mt-3 flex flex-wrap items-center justify-between gap-2">
                <p class="text-xs text-sky-900" i18n>Les devis, commandes et factures de vente déjà faits ne changent pas.</p>
                <button type="button" class="btn btn-primary" data-action="mettre_a_jour_prix" [disabled]="envoi() || !ecartsCoches().size" (click)="mettreAJourPrix()">
                  <ng-container i18n>Mettre à jour le prix d'achat</ng-container>
                </button>
              </div>
            </div>
          }
        </section>

        <aside class="space-y-4">
          @if (facture) {
          <section class="card space-y-2 p-5 text-sm" data-achat="piece">
            <div class="flex flex-wrap items-center justify-between gap-2">
              @if (d.type === "avoir_fournisseur") {
                <h2 class="font-medium text-zinc-900" i18n>Avoir du fournisseur</h2>
              } @else {
                <h2 class="font-medium text-zinc-900" i18n>Facture du fournisseur</h2>
              }
              <button type="button" class="btn btn-secondary" data-action="joindre_piece" [disabled]="envoi()" (click)="joindre()">
                <app-icon name="upload" class="size-4" />
                @if (piece(d)) {
                  <ng-container i18n="Remplacer la pièce jointe">Remplacer…</ng-container>
                } @else {
                  <ng-container i18n="Joindre un fichier">Joindre…</ng-container>
                }
              </button>
            </div>
            <dl class="grid grid-cols-2 gap-x-3 gap-y-1 text-zinc-600">
              <dt i18n="Numéro de la facture chez le fournisseur">N° du fournisseur</dt>
              <dd class="font-medium text-zinc-900" data-achat="n-fournisseur">{{ d.numeroFournisseur ?? aSaisir }}</dd>
              <dt i18n>Date</dt>
              <dd>{{ d.date | dateApp: "longue" }}</dd>
              @if (d.dateReception) {
                <dt i18n="accord avec « facture fournisseur »|Date de réception">Reçue le</dt>
                <dd>{{ d.dateReception | dateApp: "longue" }}</dd>
              }
              @if (d.dateEcheance && d.type === "facture_fournisseur") {
                <dt i18n="échéance (date)|">Échéance</dt>
                <dd class="font-medium text-zinc-900" data-achat="echeance">{{ d.dateEcheance | dateApp: "longue" }}</dd>
              }
              @if (d.enregistreLe) {
                <dt i18n="accord avec « facture fournisseur »|Date d'enregistrement">Enregistrée le</dt>
                <dd>{{ d.enregistreLe | dateApp: "longue" }}</dd>
              }
            </dl>
            @if (urlPiece(); as u) {
              <iframe [src]="u" class="block h-[60vh] w-full rounded border border-zinc-200 bg-white" title="Facture du fournisseur" i18n-title data-achat="apercu-piece"></iframe>
              @if (autresFichiers(d).length) {
                <p class="text-xs text-zinc-500">
                  <ng-container i18n>Autres fichiers :</ng-container>
                  @for (f of autresFichiers(d); track f.id) {
                    <button type="button" class="ml-1 text-brand-700 hover:underline" [attr.data-fichier]="f.id" (click)="voirFichier(f.id)">{{ f.nomFichier }} (v{{ f.version }})</button>
                  }
                </p>
              }
            } @else {
              <p class="text-zinc-500" i18n>Pas encore de facture jointe : joignez le PDF reçu ou une photo de la facture papier.</p>
            }
          </section>
          @if (d.reglement; as r) {
            <section class="card space-y-2 p-5 text-sm" data-achat="reglement">
              <div class="flex flex-wrap items-center justify-between gap-2">
                @if (d.type === "avoir_fournisseur") {
                  <h2 class="font-medium text-zinc-900" i18n>Imputations et remboursements</h2>
                } @else {
                  <h2 class="font-medium text-zinc-900" i18n="Paiements d'une facture fournisseur">Paiements</h2>
                }
                @if (d.type === "facture_fournisseur" && r.reste > 0) {
                  <a [routerLink]="['/paiements-fournisseurs', 'nouveau']" [queryParams]="{ factures: d.id }" class="btn btn-primary" data-action="payer_facture">
                    <app-icon name="euro" class="size-4" />
                    <ng-container i18n="Bouton qui paie une facture fournisseur">Payer…</ng-container>
                  </a>
                }
                @if (d.type === "avoir_fournisseur" && r.reste > 0) {
                  <button type="button" class="btn btn-secondary" data-action="remboursement_recu" (click)="ouvrirRemboursement(r.reste)" i18n>Remboursement reçu…</button>
                }
              </div>
              <dl class="grid grid-cols-2 gap-x-3 gap-y-1 text-zinc-600">
                @if (d.type === "avoir_fournisseur") {
                  <dt i18n="avoir (document)|Montant de l'avoir fournisseur">Avoir</dt>
                } @else {
                  <dt i18n="Montant de la facture fournisseur">À payer</dt>
                }
                <dd class="text-right tabular-nums">{{ montant(r.montant) }}</dd>
                @if (d.type === "avoir_fournisseur") {
                  <dt i18n="accord avec « avoir fournisseur »|Montant déjà imputé ou remboursé">Imputé ou remboursé</dt>
                } @else {
                  <dt i18n="Montant déjà payé">Payé</dt>
                }
                <dd class="text-right tabular-nums">{{ montant(r.regle) }}</dd>
                @if (d.type === "avoir_fournisseur") {
                  <dt class="font-medium text-zinc-900" i18n="Avoir fournisseur">Reste à imputer</dt>
                } @else {
                  <dt class="font-medium text-zinc-900" i18n>Reste à payer</dt>
                }
                <dd class="text-right font-semibold text-zinc-900 tabular-nums" data-achat="reste">{{ montant(r.reste) }}</dd>
              </dl>
              @for (a of r.affectations; track a.id) {
                <p class="text-xs text-zinc-600" data-affectation>
                  {{ a.date | dateApp: "moyenne" }} ·
                  @if (d.type === "avoir_fournisseur") {
                    @if (a.documentId) {
                      <ng-container i18n="accord avec « avoir fournisseur »|Imputation d'un avoir fournisseur">imputé sur la facture n° {{ a.numeroFournisseur // i18n(ph="numero") }}</ng-container>
                    } @else {
                      <ng-container i18n="Remboursement d'un avoir par le fournisseur">remboursement reçu</ng-container>
                    }
                  } @else if (a.creditType === "avoir") {
                    <ng-container i18n="avoir (document)|Avoir fournisseur déduit d'une facture"
                      >avoir <a [routerLink]="[routeAchat('avoir_fournisseur'), a.avoirId]" class="font-mono text-brand-700 hover:underline">{{ a.avoirNumero // i18n(ph="numero") }}</a> déduit</ng-container
                    >
                  } @else {
                    <ng-container i18n="règlement fournisseur|Paiement d'une facture fournisseur">paiement</ng-container>
                  }
                  @if (a.paiementId) {
                    &ngsp;<a [routerLink]="['/paiements-fournisseurs', a.paiementId]" class="font-mono text-brand-700 hover:underline">{{ a.paiementNumero }}</a>
                  }
                  : {{ montant(a.montant) }}
                </p>
              }
              @if (remboursement()) {
                <form class="space-y-2 border-t border-zinc-100 pt-3" data-achat="remboursement" (ngSubmit)="rembourser()">
                  <div class="grid grid-cols-2 gap-2">
                    <label class="block"><span class="label" i18n="Date de réception du remboursement">Reçu le</span><input type="date" class="input" name="dateRemb" [(ngModel)]="remb.date" /></label>
                    <label class="block"><span class="label" i18n>Montant (€)</span><input class="input text-right" inputmode="decimal" name="montantRemb" [(ngModel)]="remb.montant" data-remboursement="montant" /></label>
                    <label class="col-span-2 block">
                      <span class="label" i18n="Moyen de paiement">Moyen</span>
                      <select class="input" name="moyenRemb" [(ngModel)]="remb.moyen">
                        @for (m of moyens(); track m.code) {
                          <option [value]="m.code">{{ m.libelle }}</option>
                        }
                      </select>
                    </label>
                  </div>
                  <div class="flex justify-end gap-2">
                    <button type="button" class="btn btn-secondary" (click)="remboursement.set(false)" i18n="Bouton qui ferme le formulaire sans rien faire">Retour</button>
                    <button type="submit" class="btn btn-primary" [disabled]="envoi()" i18n>Enregistrer le remboursement</button>
                  </div>
                </form>
              }
            </section>
          }
          @if (d.etat === "enregistree") {
            <app-ecritures-source [sources]="['achat:' + d.id, 'ouv_achat:' + d.id]" [version]="versionEcritures()" />
          }
          } @else {
          <section class="card space-y-2 p-5 text-sm" data-achat="livraison">
            <h2 class="font-medium text-zinc-900" i18n>Livraison</h2>
            @if (d.type === "bon_reception") {
              <p class="text-zinc-600">
                @if (d.referenceFournisseur) {
                  <ng-container i18n="accord avec « réception »|Date de réception et bon de livraison du fournisseur"
                    >Reçue le {{ d.date | dateApp: "longue" // i18n(ph="date") }} · bon de livraison n° {{ d.referenceFournisseur // i18n(ph="numero") }}</ng-container
                  >
                } @else {
                  <ng-container i18n="accord avec « réception »|Date de réception">Reçue le {{ d.date | dateApp: "longue" // i18n(ph="date") }}</ng-container>
                }
              </p>
            } @else {
              <p class="text-zinc-600">
                @if (d.dateLivraison) {
                  <ng-container i18n="Lieu de livraison et date de livraison souhaitée"
                    >{{ lieux[d.lieuLivraison] // i18n(ph="lieu") }} · souhaitée le {{ d.dateLivraison | dateApp: "longue" // i18n(ph="date") }}</ng-container
                  >
                } @else {
                  <ng-container>{{ lieux[d.lieuLivraison] }}</ng-container>
                }
              </p>
            }
            @if (d.adresseLivraison) {
              <p class="whitespace-pre-line text-zinc-700">{{ d.adresseLivraison }}</p>
            }
          </section>
          }
          <section class="card space-y-1 p-5 text-sm">
            <h2 class="font-medium text-zinc-900" i18n>Fournisseur</h2>
            @if (d.contact) {
              <p i18n>À l'attention de {{ d.contact // i18n(ph="contact") }}</p>
            }
            @if (d.notreNumeroClient) {
              <p class="text-zinc-600" i18n="Notre numéro de client chez le fournisseur">Notre n° client : {{ d.notreNumeroClient // i18n(ph="numero") }}</p>
            }
            @if (d.referenceFournisseur && d.type !== "bon_reception") {
              <p class="text-zinc-600" i18n="Référence donnée par le fournisseur">Votre référence : {{ d.referenceFournisseur // i18n(ph="reference") }}</p>
            }
            @if (d.conditionPaiement) {
              <p class="text-zinc-600" i18n="Condition de paiement du fournisseur">Paiement : {{ d.conditionPaiement // i18n(ph="condition") }}</p>
            }
            @if (d.langue !== "fr" && !facture) {
              <p class="text-zinc-600" data-achat="langue" i18n="Langue du PDF et des e-mails du document">Langue : {{ nomLangue(d.langue) // i18n(ph="langue") }}</p>
            }
            @if (d.type === "demande_prix" || d.type === "commande_fournisseur" || d.type === "bon_reception") {
              <app-choix-modele-impression class="block pt-3" cible="achat" [id]="d.id" [typeDocument]="d.type" />
            }
          </section>
          @if (d.origineVente || d.liens.length) {
            <section class="card space-y-1 p-5 text-sm" data-achat="liens">
              <h2 class="font-medium text-zinc-900" i18n>Documents liés</h2>
              @if (d.origineVente; as o) {
                <p i18n="Document de vente pour lequel on achète, puis le client">
                  Pour
                  <a [routerLink]="[routeVente(o.type), o.id]" class="font-mono text-brand-700 hover:underline" data-achat="origine-vente">{{ o.numero ?? brouillon // i18n(ph="numero") }}</a>
                  ({{ o.clientNom // i18n(ph="client") }})
                </p>
              }
              @for (l of d.liens; track l.type + l.id) {
                <p [attr.data-lien-achat]="l.type">
                  {{ texteLien(l) }}
                  <a [routerLink]="[routeAchat(l.type), l.id]" class="font-mono text-brand-700 hover:underline">{{ l.numero }}</a>
                  @if (l.type === "bon_reception") {
                    <span class="ml-1 text-zinc-500">
                      @if (l.etat === "valide") {
                        <ng-container i18n="accord avec « réception »|État et date d'une réception liée">(validée, {{ l.date | dateApp: "moyenne" // i18n(ph="date") }})</ng-container>
                      } @else {
                        <ng-container i18n="État et date d'une réception liée">(en brouillon, {{ l.date | dateApp: "moyenne" // i18n(ph="date") }})</ng-container>
                      }
                    </span>
                  }
                </p>
              }
            </section>
          }
          @if (!facture && (d.fichiers.length || envois().length)) {
            <section class="card space-y-2 p-5 text-sm" data-achat="envois">
              <h2 class="font-medium text-zinc-900" i18n>Envois au fournisseur</h2>
              @for (e of envois(); track e.id) {
                <p [class]="e.statut === 'envoye' ? 'text-zinc-700' : 'text-rose-700'">
                  {{ e.envoyeLe | dateApp: "moyenneHeure" }} ·
                  @if (e.statut === "envoye") {
                    <ng-container i18n="accord avec « envoi »|État d'un envoi par e-mail">envoyé</ng-container>
                  } @else {
                    <ng-container i18n="État d'un envoi par e-mail">échec</ng-container>
                  }
                  @if (e.erreur) {
                    : {{ e.erreur }}
                  }
                </p>
              }
              @for (f of d.fichiers; track f.id) {
                <button type="button" class="block text-left text-brand-700 hover:underline" [attr.data-fichier]="f.id" (click)="voirFichier(f.id)">
                  <ng-container i18n="Nom et version d'un fichier">{{ f.nomFichier // i18n(ph="fichier") }} (version {{ f.version // i18n(ph="version") }})</ng-container>
                </button>
              }
            </section>
          }
          @if (d.notes || d.notesInternes) {
            <section class="card space-y-2 p-5 text-sm">
              @if (d.notes) {
                <p class="whitespace-pre-line">{{ d.notes }}</p>
              }
              @if (d.notesInternes) {
                <p class="whitespace-pre-line text-zinc-500">{{ d.notesInternes }}</p>
              }
            </section>
          }
        </aside>
      </div>

      @if (apercu()) {
        <app-apercu-pdf [chargeur]="chargeurApercu" [enregistrable]="true" (fermer)="apercu.set(false)" />
      }
      @if (fichierVu(); as charge) {
        <app-apercu-pdf [chargeur]="charge" (fermer)="fichierVu.set(null)" />
      }
      @if (envoiEmail()) {
        <app-envoi-email [source]="source()" (fermer)="envoiEmail.set(false)" (termine)="apresEnvoi()" />
      }
    }
  `,
})
export class FicheAchatComponent {
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  private readonly service = inject(AchatsService);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);

  protected readonly type = this.route.snapshot.data["type"] as TypeAchat;
  protected readonly info = INFO_TYPE_ACHAT[this.type];
  protected readonly nomLangue = (code: Langue) => infoLangue(code).nom;
  private readonly impression = inject(ImpressionService);
  private readonly parametres = inject(ParametresService);
  private readonly sanitizer = inject(DomSanitizer);
  /** L'écriture comptable se relit à chaque rechargement du document (enregistré, payé…). */
  protected readonly versionEcritures = signal(0);
  /** Facture ou avoir fournisseur : sa pièce, son numéro chez le fournisseur, son échéance. */
  protected readonly facture = this.type === "facture_fournisseur" || this.type === "avoir_fournisseur";
  protected readonly urlPiece = signal<SafeResourceUrl | null>(null);
  /** Avoir : saisie d'un remboursement reçu du fournisseur (7D). */
  protected readonly remboursement = signal(false);
  protected readonly moyens = signal<MoyenPaiement[]>([]);
  protected remb = { date: "", montant: "", moyen: "virement" };
  /** Écarts de prix cochés pour « Mettre à jour le prix d'achat » (tous d'abord). */
  protected readonly ecartsCoches = signal<ReadonlySet<number>>(new Set());
  /** Comme l'impression : une demande de prix (et une réception) n'affiche ni prix ni totaux. */
  protected readonly avecPrix = this.type !== "demande_prix" && this.type !== "bon_reception";
  protected readonly id = toSignal(this.route.paramMap.pipe(map((p) => Number(p.get("id")))), { requireSync: true });
  protected readonly doc = signal<DocumentAchat | null>(null);
  protected readonly envois = signal<EnvoiEmail[]>([]);
  protected readonly erreur = signal<string | null>(null);
  protected readonly envoi = signal(false);
  protected readonly apercu = signal(false);
  protected readonly envoiEmail = signal(false);
  protected readonly fichierVu = signal<(() => Promise<Apercu>) | null>(null);
  protected readonly transition = signal<Transition | null>(null);
  protected motif = "";
  protected readonly textes = TEXTES_TRANSITION;
  protected readonly lieux = LIBELLES_LIEU_LIVRAISON;

  protected readonly a = (action: ActionAchat) => this.doc()?.actions.includes(action) ?? false;
  protected readonly badge = (d: DocumentAchat) => INFO_ETAT_ACHAT[d.etat].badge;
  protected readonly libelleEtat = (d: DocumentAchat) => libelleEtatAchat(d.etat, d.type);
  protected readonly montant = (c: number) => new Intl.NumberFormat(localeCourante(), { style: "currency", currency: "EUR" }).format(euros(c));
  protected readonly pourcent = (p: number) => `${depuisUnites(p, DECIMALES.pourcentage)} %`;
  protected readonly quantite = (l: LigneAchat) =>
    l.type === "article" || l.type === "libre" ? (l.montant !== null ? "" : `${depuisUnites(l.quantite, DECIMALES.quantite)} ${l.unite ?? ""}`.trim()) : "";
  /** Prix unitaire (1/10 000 €) : deux décimales au moins, quatre au plus. */
  protected readonly prix = (l: LigneAchat) =>
    (l.type === "article" || l.type === "libre") && l.montant === null
      ? new Intl.NumberFormat(localeCourante(), { style: "currency", currency: "EUR", minimumFractionDigits: 2, maximumFractionDigits: 4 }).format(l.prixUnitaire / 10_000)
      : "";
  protected readonly qte = (q: number) => depuisUnites(q, DECIMALES.quantite);
  protected readonly texteSuivi = texteSuiviAchat;
  protected readonly suiviDe = (d: DocumentAchat, l: LigneAchat): SuiviLigneAchat | null => d.suivi.find((s) => s.ligneId === l.id) ?? null;
  /** Commande envoyée ou clôturée qui a quelque chose à recevoir : colonnes « Reçu » et « Reste ». */
  protected readonly suiviVisible = (d: DocumentAchat) =>
    d.type === "commande_fournisseur" && d.etat !== "brouillon" && d.etat !== "annulee" && d.suivi.some((s) => s.recevable);
  /** Avancement des réceptions d'une commande envoyée ou clôturée. */
  protected readonly receptionAffichee = (d: DocumentAchat) =>
    d.reception && d.reception !== "sans_objet" && (d.etat === "envoyee" || d.etat === "cloturee") ? INFO_RECEPTION[d.reception] : null;
  /** Une ligne de commande a déjà été facturée : colonne « Facturé ». */
  protected readonly factureVisible = (d: DocumentAchat) => d.suivi.some((s) => s.facture > 0);
  protected readonly controlesDe = (d: DocumentAchat, l: LigneAchat) => d.controles.filter((c) => c.ligneId === l.id).map((c) => c.message);
  protected readonly piece = (d: DocumentAchat) => pieceAffichee(d.fichiers);
  /** Les autres fichiers de la facture : versions précédentes de la pièce, fichiers reçus de la plateforme. */
  protected readonly autresFichiers = (d: DocumentAchat) => d.fichiers.filter((f) => f.origine !== "envoi" && f.id !== this.piece(d)?.id);
  protected readonly prixNet = (p: number) =>
    new Intl.NumberFormat(localeCourante(), { style: "currency", currency: "EUR", minimumFractionDigits: 2, maximumFractionDigits: 4 }).format(p / 10_000);
  protected readonly ecartCoche = (id: number) => this.ecartsCoches().has(id);
  protected readonly routeVente = (t: keyof typeof INFO_TYPE_DOCUMENT) => INFO_TYPE_DOCUMENT[t].route;
  protected readonly routeAchat = (t: TypeAchat) => INFO_TYPE_ACHAT[t].route;
  protected readonly texteLien = (l: LienAchat) => texteLienAchat(this.type, l.sens, l.type);
  protected readonly libelleMettreAJour = (designation: string) => $localize`:Case à cocher d'un écart de prix:Mettre à jour ${designation}:designation:`;
  protected readonly brouillon = $localize`:Document de vente en brouillon, à la place de son numéro:brouillon`;
  protected readonly pasEncoreDePrix = $localize`:Ancien prix d'achat inconnu:pas encore de prix`;
  protected readonly aSaisir = $localize`:Numéro de facture du fournisseur pas encore saisi:à saisir`;
  protected readonly chargeurApercu = () => this.service.apercu(this.id());
  protected readonly source = computed<SourceEnvoi>(() => {
    const id = this.id();
    return { preparer: () => this.service.preparerEnvoi(id), envoyer: (saisie) => this.service.envoyer(id, saisie) };
  });

  constructor() {
    void this.charger();
  }

  private async charger(): Promise<void> {
    try {
      const d = await this.service.lire(this.id());
      this.afficher(d);
      this.erreur.set(null);
      this.envois.set(await this.service.listerEnvois(d.id));
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  /** Le document relu : écarts de prix tous cochés, facture du fournisseur affichée. */
  private afficher(d: DocumentAchat): void {
    this.doc.set(d);
    this.versionEcritures.update((v) => v + 1);
    this.ecartsCoches.set(new Set(d.ecartsPrix.map((e) => e.ligneId)));
    void this.afficherPiece(d);
  }

  private async afficherPiece(d: DocumentAchat): Promise<void> {
    const p = this.facture ? this.piece(d) : null;
    if (!p) {
      this.urlPiece.set(null);
      return;
    }
    try {
      const a = await this.service.apercuFichier(p.id);
      this.urlPiece.set(this.sanitizer.bypassSecurityTrustResourceUrl(this.impression.urlApercu(a.jeton)));
    } catch {
      this.urlPiece.set(null);
    }
  }

  protected cocherEcart(id: number): void {
    const coches = new Set(this.ecartsCoches());
    if (coches.has(id)) coches.delete(id);
    else coches.add(id);
    this.ecartsCoches.set(coches);
  }

  protected apresEnvoi(): void {
    this.envoiEmail.set(false);
    if (this.info.textes.envoye) this.notifications.succes(this.info.textes.envoye);
    void this.charger();
  }

  protected voirFichier(id: number): void {
    this.fichierVu.set(() => this.service.apercuFichier(id));
  }

  protected ouvrirTransition(t: Transition): void {
    this.motif = "";
    this.transition.set(t);
  }

  private async executer(action: () => Promise<DocumentAchat>, message: string): Promise<void> {
    this.envoi.set(true);
    try {
      this.afficher(await action());
      this.transition.set(null);
      this.notifications.succes(message);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  protected changer(action: ActionAchat): void {
    const messages: Partial<Record<ActionAchat, string>> = {
      marquer_envoyee:
        this.type === "commande_fournisseur"
          ? $localize`:accord avec « commande fournisseur »|Commande fournisseur marquée comme envoyée:Marquée comme envoyée.`
          : $localize`:accord avec « demande de prix »|Demande de prix marquée comme envoyée:Marquée comme envoyée.`,
      rouvrir: this.info.textes.rouvert,
    };
    void this.executer(() => this.service.changerEtat(this.id(), action), messages[action] ?? $localize`:Action faite:Fait.`);
  }

  protected confirmerTransition(t: Transition): void {
    const messages: Record<Transition, string> = {
      refuser: $localize`Demande de prix refusée.`,
      cloturer: $localize`:clôture d'une commande|Commande fournisseur clôturée:Commande clôturée.`,
      annuler: $localize`:annuler un document|Commande fournisseur annulée:Commande annulée.`,
    };
    void this.executer(() => this.service.changerEtat(this.id(), t, this.motif.trim() || null), messages[t]);
  }

  protected async accepter(): Promise<void> {
    this.envoi.set(true);
    try {
      const commande = await this.service.accepterDemande(this.id());
      this.notifications.succes($localize`Commande ${commande.numero}:numero: créée en brouillon : complétez les prix de la réponse du fournisseur.`);
      await this.router.navigate([INFO_TYPE_ACHAT.commande_fournisseur.route, commande.id]);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  /** Enregistre la facture ou l'avoir : notre numéro, comptes figés, verrouillé. */
  protected enregistrerFacture(): void {
    const avoir = this.type === "avoir_fournisseur";
    void this.executer(
      () => this.service.enregistrerFacture(this.id()),
      avoir ? $localize`Avoir enregistré : c'est un crédit chez le fournisseur.` : $localize`Facture enregistrée : elle est à payer à son échéance.`,
    );
  }

  /** Facture en brouillon de la réception, ou de ce qui reste à facturer sur la commande. */
  protected async facturer(): Promise<void> {
    this.envoi.set(true);
    try {
      const f = this.type === "bon_reception" ? await this.service.facturerReceptions([this.id()]) : await this.service.facturerCommande(this.id());
      this.notifications.succes($localize`Facture en brouillon : saisissez le numéro et la date du fournisseur, joignez sa facture.`);
      await this.router.navigate([INFO_TYPE_ACHAT.facture_fournisseur.route, f.id, "modifier"]);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  protected async crediter(): Promise<void> {
    this.envoi.set(true);
    try {
      const avoir = await this.service.crediterFacture(this.id());
      this.notifications.succes($localize`Avoir en brouillon : gardez ce qui est rendu ou remis, et le numéro de l'avoir du fournisseur.`);
      await this.router.navigate([INFO_TYPE_ACHAT.avoir_fournisseur.route, avoir.id, "modifier"]);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  /** Joint la facture du fournisseur (PDF ou image) ; une nouvelle version si elle l'était déjà. */
  protected async joindre(): Promise<void> {
    const chemin = await choisirFichierAOuvrir({
      titre: $localize`:Titre de la fenêtre de choix du fichier:Facture du fournisseur`,
      filtres: [{ name: $localize`:Filtre de la fenêtre de choix du fichier:Facture (PDF ou image)`, extensions: ["pdf", "png", "jpg", "jpeg"] }],
    });
    if (chemin) void this.executer(() => this.service.joindrePiece(this.id(), chemin), $localize`:accord avec « facture »|Facture du fournisseur jointe:${nomFichier(chemin)}:fichier: jointe.`);
  }

  protected async ouvrirRemboursement(reste: number): Promise<void> {
    const d = new Date();
    this.remb = {
      date: `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`,
      montant: depuisUnites(reste, DECIMALES.montant),
      moyen: "virement",
    };
    if (!this.moyens().length) {
      try {
        this.moyens.set((await this.parametres.listerMoyens()).filter((m) => m.actif));
      } catch (e) {
        this.notifications.erreur(versErreurApp(e).message);
      }
    }
    this.remboursement.set(true);
  }

  /** Remboursement reçu du fournisseur sur cet avoir. */
  protected async rembourser(): Promise<void> {
    const montant = versUnites(this.remb.montant, DECIMALES.montant);
    if (montant === null) {
      this.notifications.erreur($localize`Montant invalide.`);
      return;
    }
    this.envoi.set(true);
    try {
      const p = await this.service.rembourser({ avoirId: this.id(), date: this.remb.date, moyen: this.remb.moyen, montant, banqueId: null, reference: null });
      this.remboursement.set(false);
      this.notifications.succes($localize`Remboursement ${p.numero}:numero: enregistré.`);
      await this.charger();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  protected mettreAJourPrix(): void {
    const lignes = [...this.ecartsCoches()];
    const n = lignes.length;
    void this.executer(() => this.service.mettreAJourPrix(this.id(), lignes), selonNombre(n, { one: $localize`:forme au singulier|:${n}:nombre: prix d'achat mis à jour.`, other: $localize`:forme au pluriel|:${n}:nombre: prix d'achat mis à jour.` }));
  }

  /** Une réception en brouillon reprend le reste à recevoir ; on y saisit ce qui est arrivé. */
  protected async receptionner(): Promise<void> {
    this.envoi.set(true);
    try {
      const br = await this.service.receptionner(this.id());
      this.notifications.succes($localize`Réception ${br.numero}:numero: préparée : indiquez ce qui est arrivé, puis validez-la.`);
      await this.router.navigate([INFO_TYPE_ACHAT.bon_reception.route, br.id, "modifier"]);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  /** Valide la réception ; recevoir plus que commandé se confirme. */
  protected async valider(): Promise<void> {
    this.envoi.set(true);
    try {
      let d: DocumentAchat;
      try {
        d = await this.service.validerReception(this.id());
      } catch (e) {
        const erreur = versErreurApp(e);
        if (erreur.champ !== "depassement") throw e;
        const ok = await this.confirmation.confirmer({
          titre: $localize`Recevoir plus que commandé ?`,
          message: $localize`${erreur.message}:erreur: Validez si le fournisseur a bien livré ces quantités.`,
          libelleConfirmer: $localize`Valider quand même`,
        });
        if (!ok) return;
        d = await this.service.validerReception(this.id(), true);
      }
      this.doc.set(d);
      this.notifications.succes($localize`Réception validée : les quantités comptent comme reçues sur la commande.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  protected async dupliquer(): Promise<void> {
    try {
      const copie = await this.service.dupliquer(this.id());
      this.notifications.succes(this.info.textes.copieCreee(copie.numero ?? "", this.doc()?.numero ?? ""));
      await this.router.navigate([this.info.route, copie.id]);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async supprimer(): Promise<void> {
    const d = this.doc();
    if (!d) return;
    const ok = await this.confirmation.confirmer({
      titre: d.numero ? $localize`Supprimer ${d.numero}:numero: ?` : $localize`Supprimer le brouillon ?`,
      message: $localize`Le brouillon sera supprimé définitivement.`,
      libelleConfirmer: $localize`:Bouton:Supprimer`,
      danger: true,
    });
    if (!ok) return;
    try {
      await this.service.supprimer(d.id);
      this.notifications.succes(d.numero ? this.info.textes.supprime(d.numero) : $localize`Le brouillon a été supprimé.`);
      await this.router.navigateByUrl(this.info.route);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
