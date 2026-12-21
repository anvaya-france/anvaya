import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";

import { euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { EtatConformite, LigneJournal, Rapport, libelleType } from "../../core/conformite/conformite.model";
import { ConformiteService } from "../../core/conformite/conformite.service";
import { DateAppPipe } from "../../core/i18n/dates";
import { IconComponent } from "../../shared/icon.component";
import type { Apercu } from "../../core/impression/impression.service";
import { ApercuPdfComponent } from "../../shared/impression/apercu-pdf";
import { ListeComponent } from "../../shared/liste/liste.component";
import { CelluleDirective } from "../../shared/liste/liste.directives";
import { ColonneListe, FiltreRapide } from "../../shared/liste/liste.types";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { NotificationService } from "../../shared/ui/notifications";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { PieceEcarteeRestauration, SauvegardeService } from "../../core/sauvegarde.service";
import { ArchiveFiscale, EtatHorodatage, LigneHorodatage, RapportArchive, TotauxPeriode } from "../../core/conformite/conformite.model";
import { choisirFichierAOuvrir } from "../../core/dialogues";
import { afficherDansLeDossier } from "../../core/externe";
import { formaterNombre } from "../../core/i18n/nombres";
import { ParametresService } from "../../core/parametres/parametres.service";

/**
 * Aide › Conformité (`/conformite`) : le journal scellé des ventes et des
 * encaissements (loi anti-fraude), son état, sa vérification complète, l'opérateur de ce poste.
 * C'est l'écran à montrer lors d'un contrôle. Règles : docs/conformite.md.
 */
@Component({
  selector: "app-conformite",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [CurrencyPipe, DateAppPipe, IconComponent, PageHeaderComponent, ListeComponent, CelluleDirective, ApercuPdfComponent],
  template: `
    <app-page-header
      title="Conformité"
      i18n-title="Titre de la page"
      subtitle="Journal scellé des ventes et des encaissements (loi anti-fraude, art. 286 du CGI)."
      i18n-subtitle="Sous-titre de la page Conformité, le CGI est le Code général des impôts français"
    >
      @if (etat()?.attestationSignee) {
        <button type="button" class="btn btn-secondary" data-action="apercu-attestation-signee" (click)="apercu.set(service.apercuAttestationSignee)">
          <app-icon name="printer" class="size-4" />
          <ng-container i18n="Bouton qui ouvre l'attestation de conformité signée par l'éditeur">Attestation signée</ng-container>
        </button>
        <button type="button" class="btn btn-secondary" data-action="apercu-volet2" (click)="apercu.set(service.apercuVolet2)">
          <app-icon name="printer" class="size-4" />
          <ng-container i18n="Bouton qui imprime le volet 2 de l'attestation, prérempli, à signer par l'entreprise">Volet 2 à signer</ng-container>
        </button>
      } @else {
        <button type="button" class="btn btn-secondary" data-action="apercu-attestation" (click)="apercu.set(service.apercuAttestation)">
          <app-icon name="printer" class="size-4" />
          <ng-container i18n="Bouton qui ouvre l'attestation de conformité de l'éditeur, préremplie pour la société">Attestation</ng-container>
        </button>
      }
      <button type="button" class="btn btn-secondary" data-action="apercu-verification" (click)="apercu.set(service.apercuVerification)">
        <app-icon name="printer" class="size-4" />
        <ng-container i18n="Bouton qui imprime le rapport de vérification complète du journal scellé">Rapport de vérification</ng-container>
      </button>
      <button type="button" class="btn btn-primary" data-action="verifier-conformite" [disabled]="verification()" (click)="verifier()">
        <app-icon name="check" class="size-4" />
        <ng-container i18n="Bouton qui lance la vérification complète du journal scellé">Vérifier maintenant</ng-container>
      </button>
    </app-page-header>

    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    @if (etat()?.nouvelleAttestation; as version) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert" data-conformite="nouvelle-attestation" i18n="Avertissement après une mise à jour majeure d'anvaya">
        anvaya {{ version // i18n(ph="version") }} est une nouvelle version majeure : l'attestation de l'éditeur de la version précédente ne la couvre plus. Téléchargez la nouvelle attestation sur le site d'anvaya, puis signez son volet 2 (bouton « Attestation »).
      </div>
    }
    @if (etat()?.attestationSignee; as empreinte) {
      <div class="mb-6 rounded-lg border border-sky-200 bg-sky-50 p-4 text-sm text-sky-900" role="note" data-conformite="attestation">
        <p i18n="Note sur l'attestation de conformité signée par l'éditeur">
          L'attestation signée de l'éditeur couvre cette version d'anvaya. Imprimez-la (« Attestation signée »), puis complétez et signez son volet 2 ; ou imprimez votre « Volet 2 à signer », déjà rempli, et joignez-le. Gardez l'ensemble, à présenter en cas de contrôle.
        </p>
        <!-- i18n-ignorer : sigle et empreinte -->
        <p class="mt-1 font-mono text-xs break-all text-sky-800" data-conformite="empreinte-attestation">SHA-256 {{ empreinte }}</p>
      </div>
    } @else {
      <div class="mb-6 rounded-lg border border-sky-200 bg-sky-50 p-4 text-sm text-sky-900" role="note" data-conformite="attestation" i18n="Note sur l'attestation de conformité de l'éditeur">
        Cette copie d'anvaya n'intègre pas l'attestation signée de l'éditeur : elle accompagne chaque version officielle, téléchargée sur le site d'anvaya. Le journal scellé est tenu.
      </div>
    }

    @if (etat(); as e) {
      @let r = rapportAffiche() ?? e.rapport;
      <div class="mb-6 grid gap-6 lg:grid-cols-2">
        <section class="card p-6" data-conformite="etat">
          <h2 class="flex items-center gap-2 text-base font-semibold text-zinc-900">
            @if (r.ok) {
              <span class="flex size-6 items-center justify-center rounded-full bg-emerald-100 text-emerald-700"><app-icon name="check" class="size-4" /></span>
              <ng-container i18n="État du journal scellé">Journal intact</ng-container>
            } @else {
              <span class="flex size-6 items-center justify-center rounded-full bg-rose-100 text-rose-700"><app-icon name="alert-circle" class="size-4" /></span>
              <ng-container i18n="État du journal scellé">Anomalies constatées</ng-container>
            }
          </h2>
          <p class="mt-1 text-xs text-zinc-500">
            @if (r.complete) {
              <ng-container i18n="Portée de la vérification du journal scellé">Vérification complète : chaîne, signatures, totaux, chaque pièce et les protections de la base.</ng-container>
            } @else {
              <ng-container i18n="Portée de la vérification du journal scellé">Contrôle rapide : chaîne, signatures, totaux et protections de la base. « Vérifier maintenant » compare aussi chaque pièce.</ng-container>
            }
          </p>
          <dl class="mt-4 grid grid-cols-2 gap-3 text-sm">
            <div>
              <dt class="text-zinc-500" i18n="Nombre d'enregistrements du journal scellé">Enregistrements</dt>
              <dd class="font-medium tabular-nums" data-conformite="enregistrements">{{ r.enregistrements }}</dd>
            </div>
            <div>
              <dt class="text-zinc-500" i18n="Date du premier enregistrement du journal scellé">Depuis le</dt>
              <dd class="font-medium">{{ r.premier | dateApp: "longue" }}</dd>
            </div>
            <div>
              <dt class="text-zinc-500" i18n="Total perpétuel des ventes, factures moins avoirs">Ventes depuis le début</dt>
              <dd class="font-medium tabular-nums">{{ euros(r.totaux.ventes) | currency }}</dd>
            </div>
            <div>
              <dt class="text-zinc-500" i18n="Total perpétuel des encaissements nets">Encaissements depuis le début</dt>
              <dd class="font-medium tabular-nums">{{ euros(r.totaux.encaissements) | currency }}</dd>
            </div>
            <div class="col-span-2">
              <dt class="text-zinc-500" i18n="Empreinte du dernier enregistrement du journal scellé">Empreinte du dernier enregistrement</dt>
              <dd class="font-mono text-xs break-all" data-conformite="tete">{{ r.tete ?? "-" }}</dd>
            </div>
          </dl>
          @if (r.anomalies.length) {
            <ul class="mt-4 space-y-2 text-sm" data-conformite="anomalies">
              @for (a of r.anomalies; track $index) {
                <li class="rounded-lg border p-3" [class]="a.gravite === 'erreur' ? 'border-rose-200 bg-rose-50 text-rose-800' : 'border-amber-200 bg-amber-50 text-amber-900'" [attr.data-anomalie]="a.code">
                  {{ a.message }}
                </li>
              }
            </ul>
          }
        </section>

        <section class="card p-6" data-conformite="poste">
          <h2 class="text-base font-semibold text-zinc-900" i18n="Titre de la section sur l'opérateur et l'ordinateur">Ce poste</h2>
          <p class="mt-1 text-xs text-zinc-500" i18n="Aide sur l'opérateur noté dans le journal scellé">Chaque vente et chaque encaissement notent le nom de l'opérateur, le compte Windows et l'ordinateur.</p>
          <form class="mt-4 flex flex-wrap items-end gap-3" (submit)="$event.preventDefault(); enregistrerOperateur()">
            <label class="block min-w-56 flex-1">
              <span class="label" i18n="Champ, nom de la personne qui enregistre les ventes">Opérateur</span>
              <input class="input" name="operateur" maxlength="60" [value]="nomOperateur()" (input)="nomOperateur.set($any($event.target).value)" [placeholder]="e.operateur.compte" />
            </label>
            <button type="submit" class="btn btn-secondary" data-action="enregistrer-operateur" i18n="Bouton qui enregistre le nom de l'opérateur">Enregistrer</button>
          </form>
          <dl class="mt-4 grid grid-cols-2 gap-3 text-sm">
            <div>
              <dt class="text-zinc-500" i18n="Compte Windows de la session">Compte Windows</dt>
              <dd class="font-medium">{{ e.operateur.compte }}</dd>
            </div>
            <div>
              <dt class="text-zinc-500" i18n="Nom de l'ordinateur">Ordinateur</dt>
              <dd class="font-medium">{{ e.operateur.poste }}</dd>
            </div>
            <div>
              <dt class="text-zinc-500" i18n="Version de l'application">Version</dt>
              <dd class="font-medium" data-conformite="build">{{ e.version }} · {{ libelleBuild(e.build) }}@if (e.commit) {<span class="ml-1 font-mono text-xs text-zinc-500">{{ e.commit }}</span>}</dd>
            </div>
            <div>
              <dt class="text-zinc-500" i18n="Clé publique de signature du journal">Clé de signature</dt>
              @if (e.cle) {
                <dd class="font-mono text-xs break-all">{{ e.cle }}</dd>
              } @else {
                <dd class="text-rose-700" data-conformite="sans-cle">{{ e.erreurCle }}</dd>
              }
            </div>
          </dl>
          <div class="mt-4 border-t border-zinc-100 pt-4 text-sm" data-conformite="essai">
            @if (e.essai) {
              <p class="font-medium text-sky-800" i18n="État d'une société d'essai">Société d'essai : ses ventes et ses règlements sont marqués comme des essais, et rien ne part vers la plateforme de facturation électronique.</p>
            } @else {
              <p class="text-xs text-zinc-500" i18n="Aide de la société d'essai">Pour vous former, une société d'essai marque toutes ses pièces comme des essais. Le choix est définitif, et n'est possible que tant que la société n'a ni vente ni règlement.</p>
              <button type="button" class="btn btn-secondary mt-2" data-action="declarer-essai" (click)="declarerEssai()" i18n="Bouton qui déclare la société comme société d'essai">Déclarer société d'essai…</button>
            }
          </div>
        </section>
      </div>
    }

    <div class="mb-6 grid gap-6 lg:grid-cols-2">
      <section class="card p-6" data-conformite="totaux">
        <h2 class="text-base font-semibold text-zinc-900" i18n="Titre de la section des totaux d'une période">Totaux d'une période</h2>
        <p class="mt-1 text-xs text-zinc-500" i18n="Aide de la section des totaux d'une période">Chiffre d'affaires par taux de TVA et encaissements par moyen de paiement, à fournir sur demande lors d'un contrôle.</p>
        <form class="mt-4 flex flex-wrap items-end gap-3" (submit)="$event.preventDefault(); calculerTotaux()">
          <label class="block">
            <span class="label" i18n="Champ, début de la période">Du</span>
            <input type="date" class="input" name="totauxDu" [value]="totauxDu()" (input)="totauxDu.set($any($event.target).value)" />
          </label>
          <label class="block">
            <span class="label" i18n="Champ, fin de la période">Au</span>
            <input type="date" class="input" name="totauxAu" [value]="totauxAu()" (input)="totauxAu.set($any($event.target).value)" />
          </label>
          <label class="block">
            <span class="label" i18n="Champ, date qui situe une pièce dans la période">Selon</span>
            <select class="input" name="totauxBase" [value]="totauxBase()" (change)="totauxBase.set($any($event.target).value)">
              <option value="piece" i18n="Option, situer les pièces par leur date">la date des pièces</option>
              <option value="enregistrement" i18n="Option, situer les pièces par leur date d'enregistrement au journal scellé">la date d'enregistrement</option>
            </select>
          </label>
          <button type="submit" class="btn btn-secondary" data-action="calculer-totaux" i18n="Bouton qui calcule les totaux d'une période">Calculer</button>
          <button type="button" class="btn btn-secondary" data-action="apercu-totaux" (click)="imprimerTotaux()">
            <app-icon name="printer" class="size-4" />
            <ng-container i18n="Bouton qui ouvre l'aperçu PDF des totaux d'une période">Aperçu et impression</ng-container>
          </button>
        </form>
        @if (totaux(); as t) {
          <dl class="mt-4 grid grid-cols-3 gap-3 text-sm" data-conformite="totaux-resultat">
            <div><dt class="text-zinc-500" i18n="Total HT des ventes de la période">Ventes HT</dt><dd class="font-medium tabular-nums">{{ euros(t.ventesHt) | currency }}</dd></div>
            <div><dt class="text-zinc-500" i18n="Total de la TVA des ventes de la période">TVA</dt><dd class="font-medium tabular-nums">{{ euros(t.ventesTva) | currency }}</dd></div>
            <div><dt class="text-zinc-500" i18n="Total TTC des ventes de la période">Ventes TTC</dt><dd class="font-medium tabular-nums" data-total="ventes-ttc">{{ euros(t.ventesTtc) | currency }}</dd></div>
            <div><dt class="text-zinc-500" i18n="Total des règlements reçus de la période">Encaissé</dt><dd class="font-medium tabular-nums">{{ euros(t.encaisse) | currency }}</dd></div>
            <div><dt class="text-zinc-500" i18n="Total des remboursements et des impayés de la période">Remboursé, rejeté</dt><dd class="font-medium tabular-nums">{{ euros(t.rembourse + t.rejete) | currency }}</dd></div>
            <div><dt class="text-zinc-500" i18n="Encaissements nets de la période">Encaissements nets</dt><dd class="font-medium tabular-nums">{{ euros(t.encaissementsNets) | currency }}</dd></div>
          </dl>
          <table class="mt-4 w-full text-sm">
            <thead>
              <tr class="border-b border-zinc-200 text-left text-xs font-medium tracking-wide text-zinc-500 uppercase">
                <th class="py-2 pr-4" i18n="Colonne">Taux de TVA</th>
                <th class="py-2 pr-4 text-right" i18n="Colonne">HT</th>
                <th class="py-2 pr-4 text-right" i18n="Colonne">TVA</th>
                <th class="py-2 text-right" i18n="Colonne">TTC</th>
              </tr>
            </thead>
            <tbody>
              @for (l of t.parTaux; track l.taux) {
                <tr class="border-b border-zinc-100">
                  <td class="py-2 pr-4">{{ pourcentage(l.taux) }}</td>
                  <td class="py-2 pr-4 text-right tabular-nums">{{ euros(l.ht) | currency }}</td>
                  <td class="py-2 pr-4 text-right tabular-nums">{{ euros(l.tva) | currency }}</td>
                  <td class="py-2 text-right tabular-nums">{{ euros(l.ttc) | currency }}</td>
                </tr>
              }
            </tbody>
          </table>
          <table class="mt-4 w-full text-sm">
            <thead>
              <tr class="border-b border-zinc-200 text-left text-xs font-medium tracking-wide text-zinc-500 uppercase">
                <th class="py-2 pr-4" i18n="Colonne, moyen de paiement">Moyen</th>
                <th class="py-2 text-right" i18n="Colonne, montant net encaissé">Net</th>
              </tr>
            </thead>
            <tbody>
              @for (l of t.parMoyen; track l.moyen) {
                <tr class="border-b border-zinc-100">
                  <td class="py-2 pr-4">{{ libelleMoyen(l.moyen) }}</td>
                  <td class="py-2 text-right tabular-nums">{{ euros(l.montant) | currency }}</td>
                </tr>
              }
            </tbody>
          </table>
        }
      </section>

      <section class="card p-6" data-conformite="archives">
        <div class="flex flex-wrap items-start justify-between gap-3">
          <div>
            <h2 class="text-base font-semibold text-zinc-900" i18n="Titre de la section des archives fiscales">Archives fiscales</h2>
            <p class="mt-1 text-xs text-zinc-500" i18n="Aide de la section des archives fiscales">
              Au moins une par exercice : un fichier ZIP signé, en formats ouverts, avec sa notice. Gardez-les six ans, hors de cet ordinateur (clé USB, Google Drive, votre comptable).
            </p>
          </div>
          <button type="button" class="btn btn-secondary" data-action="verifier-archive" (click)="verifierArchive()" i18n="Bouton qui vérifie un fichier d'archive fiscale">Vérifier une archive…</button>
        </div>
        <form class="mt-4 flex flex-wrap items-end gap-3" (submit)="$event.preventDefault(); genererArchive()">
          <label class="block">
            <span class="label" i18n="Champ, début de la période">Du</span>
            <input type="date" class="input" name="archiveDu" [value]="archiveDu()" (input)="archiveDu.set($any($event.target).value)" />
          </label>
          <label class="block">
            <span class="label" i18n="Champ, fin de la période">Au</span>
            <input type="date" class="input" name="archiveAu" [value]="archiveAu()" (input)="archiveAu.set($any($event.target).value)" />
          </label>
          <button type="submit" class="btn btn-primary" data-action="generer-archive" [disabled]="archivage()" i18n="Bouton qui génère l'archive fiscale de la période">Générer l'archive</button>
        </form>
        @if (rapportArchive(); as ra) {
          <div class="mt-4 rounded-lg border p-3 text-sm" [class]="ra.ok ? 'border-emerald-200 bg-emerald-50 text-emerald-900' : 'border-rose-200 bg-rose-50 text-rose-800'" data-conformite="rapport-archive">
            @if (ra.ok) {
              <p i18n="Résultat de la vérification d'une archive fiscale">Archive intacte : {{ ra.societe // i18n(ph="societe") }}, du {{ ra.du | dateApp: "courte" // i18n(ph="du") }} au {{ ra.au | dateApp: "courte" // i18n(ph="au") }}. Enregistrements vérifiés : {{ ra.enregistrements // i18n(ph="enregistrements") }}.</p>
            } @else {
              <ul class="list-disc pl-5">
                @for (m of ra.anomalies; track $index) {
                  <li>{{ m }}</li>
                }
              </ul>
            }
          </div>
        }
        <ul class="mt-4 divide-y divide-zinc-100 text-sm" data-conformite="liste-archives">
          @for (a of archives(); track a.id) {
            <li class="flex items-center justify-between gap-3 py-2">
              <span>
                <span class="font-medium">{{ a.du | dateApp: "courte" }} – {{ a.au | dateApp: "courte" }}</span>
                <span class="ml-2 font-mono text-xs text-zinc-500">{{ a.fichier }}</span>
              </span>
              <button type="button" class="text-xs font-medium text-brand-700 hover:underline" (click)="afficher(a.chemin)" i18n="Bouton qui montre le fichier dans l'explorateur">Afficher dans le dossier</button>
            </li>
          } @empty {
            <li class="py-2 text-zinc-500" i18n="Liste vide des archives fiscales">Aucune archive générée.</li>
          }
        </ul>
      </section>
    </div>

    @if (horodatage(); as h) {
      <section class="card mb-6 p-6" data-conformite="horodatage">
        <div class="flex flex-wrap items-start justify-between gap-3">
          <div class="max-w-3xl">
            <h2 class="text-base font-semibold text-zinc-900" i18n="Titre de la section de l'horodatage du journal chez un tiers">Horodatage chez un tiers</h2>
            <p class="mt-1 text-xs text-zinc-500" i18n="Aide de la section de l'horodatage chez un tiers">
              Chaque mois et à chaque archive fiscale, anvaya envoie l'empreinte de son journal scellé (64 caractères, aucune donnée de vente ni de client) à deux services d'horodatage gratuits : FreeTSA et OpenTimestamps (blockchain Bitcoin). Ils prouvent la date de vos enregistrements, même si l'ordinateur est remplacé. Facultatif : la loi ne l'exige pas.
            </p>
          </div>
          @if (!etat()?.essai) {
            <button type="button" class="btn btn-secondary" data-action="horodater-maintenant" [disabled]="!h.actif || horodatageEnCours()" (click)="horodaterMaintenant()" i18n="Bouton qui envoie tout de suite l'empreinte du journal aux services d'horodatage">Horodater maintenant</button>
          }
        </div>
        @if (etat()?.essai) {
          <p class="mt-4 text-sm text-zinc-600" i18n="Horodatage d'une société d'essai">Une société d'essai n'est pas horodatée chez un tiers.</p>
        } @else {
          <div class="mt-4 flex flex-wrap items-end gap-6">
            <label class="flex items-center gap-2 text-sm font-medium text-zinc-900">
              <input type="checkbox" data-action="basculer-horodatage" [checked]="h.actif" (change)="basculerHorodatage($any($event.target))" />
              <ng-container i18n="Case qui active l'horodatage du journal chez un tiers">Horodater le journal chez un tiers</ng-container>
            </label>
            <form class="flex flex-wrap items-end gap-3" (submit)="$event.preventDefault(); enregistrerAutorite()">
              <label class="block min-w-72">
                <span class="label" i18n="Champ facultatif, adresse d'une autre autorité d'horodatage">Autre autorité RFC 3161 (facultatif)</span>
                <input class="input" name="autorite" type="url" placeholder="https://…" [value]="autoriteSaisie()" (input)="autoriteSaisie.set($any($event.target).value)" />
              </label>
              <button type="submit" class="btn btn-secondary" data-action="enregistrer-autorite" [disabled]="!h.actif" i18n="Bouton qui enregistre l'adresse de l'autorité d'horodatage">Enregistrer</button>
            </form>
          </div>
          <dl class="mt-4 grid grid-cols-3 gap-3 text-sm">
            <div>
              <dt class="text-zinc-500" i18n="Date du dernier horodatage confirmé par un tiers">Dernier horodatage confirmé</dt>
              <dd class="font-medium" data-horodatage="dernier">{{ h.dernier ? (h.dernier | dateApp: "longue") : "-" }}</dd>
            </div>
            <div>
              <dt class="text-zinc-500" i18n="Nombre d'horodatages en attente de réponse">En attente</dt>
              <dd class="font-medium tabular-nums">{{ h.enAttente }}</dd>
            </div>
            <div>
              <dt class="text-zinc-500" i18n="Nombre d'horodatages refusés">Échecs</dt>
              <dd class="font-medium tabular-nums">{{ h.echecs }}</dd>
            </div>
          </dl>
          @if (!h.reseau) {
            <p class="mt-3 text-xs text-amber-800" data-horodatage="developpement" i18n="Note dans une version de développement">Version de développement : rien n'est envoyé aux services d'horodatage.</p>
          }
        }
        @if (h.lignes?.length) {
          <table class="mt-4 w-full text-sm" data-horodatage="liste">
            <thead>
              <tr class="border-b border-zinc-200 text-left text-xs font-medium tracking-wide text-zinc-500 uppercase">
                <th class="py-2 pr-4" i18n="Colonne, date de la demande d'horodatage">Demandé le</th>
                <th class="py-2 pr-4" i18n="Colonne, numéro de l'enregistrement horodaté">Enregistrement</th>
                <th class="py-2 pr-4" i18n="service d'horodatage|Colonne">Service</th>
                <th class="py-2 pr-4" i18n="Colonne">État</th>
                <th class="py-2" i18n="Colonne, date prouvée par le service d'horodatage">Date attestée</th>
              </tr>
            </thead>
            <tbody>
              @for (l of h.lignes; track l.id) {
                <tr class="border-b border-zinc-100" [attr.data-horodatage-etat]="l.etat">
                  <td class="py-2 pr-4">{{ l.demandeLe | dateApp: "courte" }}</td>
                  <td class="py-2 pr-4 tabular-nums">{{ l.numero }}</td>
                  <td class="py-2 pr-4">{{ libelleService(l) }}</td>
                  <td class="py-2 pr-4" [title]="l.derniereErreur ?? ''">{{ libelleEtatHorodatage(l.etat) }}</td>
                  <td class="py-2">{{ l.dateAttestee ? (l.dateAttestee | dateApp: "longue") : "-" }}</td>
                </tr>
              }
            </tbody>
          </table>
        }
      </section>
    }

    @if (ecartees().length) {
      <section class="card mb-6 p-6" data-conformite="ecartees">
        <h2 class="text-base font-semibold text-zinc-900" i18n="Titre de la liste des pièces écartées par une restauration">Pièces écartées par une restauration</h2>
        <p class="mt-1 text-xs text-zinc-500" i18n="Aide de la liste des pièces écartées par une restauration">
          Ventes et règlements enregistrés après la sauvegarde restaurée : ils sont gardés ici, en lecture seule, avec la copie de sécurité de la base d'avant. Leurs numéros ne sont pas réattribués.
        </p>
        <table class="mt-4 w-full text-sm">
          <thead>
            <tr class="border-b border-zinc-200 text-left text-xs font-medium tracking-wide text-zinc-500 uppercase">
              <th class="py-2 pr-4" i18n="Colonne, date de la restauration">Restauration</th>
              <th class="py-2 pr-4" i18n="Colonne">Type</th>
              <th class="py-2 pr-4" i18n="Colonne">Numéro</th>
              <th class="py-2 pr-4" i18n="Colonne">Date</th>
              <th class="py-2 pr-4 text-right" i18n="Colonne">Montant</th>
              <th class="py-2" i18n="Colonne, copie de la base faite avant la restauration">Copie de sécurité</th>
            </tr>
          </thead>
          <tbody>
            @for (p of ecartees(); track $index) {
              <tr class="border-b border-zinc-100" [attr.data-ecartee]="p.numero">
                <td class="py-2 pr-4">{{ p.restaurationLe | dateApp: "courte" }}</td>
                <td class="py-2 pr-4">{{ libelleType(p.type) }}</td>
                <td class="py-2 pr-4 font-mono">{{ p.numero }}</td>
                <td class="py-2 pr-4">{{ p.date | dateApp: "courte" }}</td>
                <td class="py-2 pr-4 text-right tabular-nums">{{ euros(p.montant ?? 0) | currency }}</td>
                <td class="py-2 font-mono text-xs">{{ p.copieAvant }}</td>
              </tr>
            }
          </tbody>
        </table>
      </section>
    }

    <h2 class="mb-3 text-base font-semibold text-zinc-900" i18n="Titre de la liste des enregistrements scellés">Journal scellé</h2>
    <app-liste
      cle="journal-scelle"
      titreExport="Journal scellé"
      i18n-titreExport="Titre du fichier exporté"
      colonneDate="horodatage"
      placeholderRecherche="Pièce, type, opérateur…"
      i18n-placeholderRecherche="Recherche dans le journal scellé"
      [colonnes]="colonnes"
      [lignes]="journal()"
      [cleLigne]="cle"
      [filtresRapides]="filtres"
      [chargement]="chargement()"
    >
      <ng-template appCellule="empreinte" let-l>
        <span class="font-mono text-xs" [title]="l.empreinte">{{ l.empreinte.slice(0, 12) }}…</span>
      </ng-template>
    </app-liste>

    @if (apercu(); as a) {
      <app-apercu-pdf [chargeur]="a" [enregistrable]="true" (fermer)="apercu.set(null)" />
    }
  `,
})
export class ConformiteComponent {
  protected readonly service = inject(ConformiteService);
  private readonly notifications = inject(NotificationService);
  protected readonly euros = euros;

  protected readonly etat = signal<EtatConformite | null>(null);
  /** Résultat de « Vérifier maintenant », qui remplace le contrôle rapide. */
  protected readonly rapportAffiche = signal<Rapport | null>(null);
  protected readonly journal = signal<LigneJournal[]>([]);
  /** Horodatage chez un tiers (étape F7). */
  protected readonly horodatage = signal<EtatHorodatage | null>(null);
  protected readonly autoriteSaisie = signal("");
  protected readonly horodatageEnCours = signal(false);
  /** Aperçu PDF ouvert : totaux, rapport de vérification ou attestation. */
  protected readonly apercu = signal<(() => Promise<Apercu>) | null>(null);
  protected readonly ecartees = signal<PieceEcarteeRestauration[]>([]);
  private readonly sauvegarde = inject(SauvegardeService);
  protected readonly libelleType = libelleType;
  private readonly parametres = inject(ParametresService);
  private readonly jour = (() => {
    const d = new Date();
    return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
  })();
  protected readonly totauxDu = signal(`${this.jour.slice(0, 7)}-01`);
  protected readonly totauxAu = signal(this.jour);
  protected readonly totauxBase = signal<"piece" | "enregistrement">("piece");
  protected readonly totaux = signal<TotauxPeriode | null>(null);
  protected readonly archiveDu = signal(`${this.jour.slice(0, 4)}-01-01`);
  protected readonly archiveAu = signal(this.jour);
  protected readonly archives = signal<ArchiveFiscale[]>([]);
  protected readonly archivage = signal(false);
  protected readonly rapportArchive = signal<RapportArchive | null>(null);
  private readonly moyens = signal<Record<string, string>>({});
  protected readonly afficher = afficherDansLeDossier;
  private readonly confirmation = inject(ConfirmationService);

  protected async declarerEssai(): Promise<void> {
    const ok = await this.confirmation.confirmer({
      titre: $localize`:Titre de la confirmation:Déclarer cette société comme société d'essai ?`,
      message: $localize`:Avant de déclarer une société d'essai:Toutes ses ventes et tous ses règlements seront marqués comme des essais, et rien ne partira vers la plateforme de facturation électronique. Ce choix est définitif. Pour votre vraie activité, utilisez une autre société.`,
      libelleConfirmer: $localize`:Bouton qui confirme la déclaration d'une société d'essai:Déclarer société d'essai`,
      danger: true,
    });
    if (!ok) return;
    try {
      this.etat.set(await this.service.declarerEssai());
      this.journal.set(await this.service.journal());
      this.notifications.succes($localize`:Société déclarée société d'essai:Cette société est désormais une société d'essai.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected pourcentage(taux: number): string {
    return formaterNombre(taux / 10000, { style: "percent", maximumFractionDigits: 2 });
  }

  protected libelleMoyen(code: string): string {
    return this.moyens()[code] ?? code;
  }

  protected async calculerTotaux(): Promise<void> {
    try {
      this.totaux.set(await this.service.totaux(this.totauxDu(), this.totauxAu(), this.totauxBase()));
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected imprimerTotaux(): void {
    const [du, au, base] = [this.totauxDu(), this.totauxAu(), this.totauxBase()];
    this.apercu.set(() => this.service.apercuTotaux(du, au, base));
  }

  protected async genererArchive(): Promise<void> {
    this.archivage.set(true);
    try {
      const a = await this.service.genererArchive(this.archiveDu(), this.archiveAu());
      this.notifications.succes($localize`:Archive fiscale générée:Archive fiscale générée : ${a.fichier}:fichier:.`);
      this.archives.set(await this.service.archives());
      // Vers les serveurs FTPS ou SFTP qui reçoivent les archives (le serveur du comptable…).
      void this.sauvegarde.envoyerDestinationsEnAttente().catch((e) => console.error(e));
      // L'archive est elle-même horodatée chez les tiers (si l'option est active).
      void this.service
        .horodaterEnAttente()
        .then(() => this.service.horodatage())
        .then((h) => this.horodatage.set(h))
        .catch((e) => console.error(e));
      this.journal.set(await this.service.journal());
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.archivage.set(false);
    }
  }

  protected libelleService(l: LigneHorodatage): string {
    if (l.service === "opentimestamps") return $localize`:Service d'horodatage ancré dans la blockchain Bitcoin:OpenTimestamps (Bitcoin)`;
    return l.detail?.autorite ?? l.url;
  }

  protected libelleEtatHorodatage(etat: LigneHorodatage["etat"]): string {
    switch (etat) {
      case "en_attente":
        return $localize`:État d'un horodatage:En attente`;
      case "provisoire":
        return $localize`:État d'un horodatage OpenTimestamps, avant le bloc Bitcoin:Provisoire (bloc Bitcoin attendu)`;
      case "confirme":
        return $localize`:État d'un horodatage:Confirmé`;
      default:
        return $localize`:État d'un horodatage:Échec`;
    }
  }

  /** Active ou coupe l'option, après confirmation : la décision est scellée. */
  protected async basculerHorodatage(caseACocher: HTMLInputElement): Promise<void> {
    const actif = caseACocher.checked;
    const ok = await this.confirmation.confirmer(
      actif
        ? {
            titre: $localize`:Titre de la confirmation:Horodater le journal chez un tiers ?`,
            message: $localize`:Avant d'activer l'horodatage chez un tiers:Chaque mois et à chaque archive fiscale, anvaya enverra l'empreinte de son journal scellé (64 caractères, aucune donnée de vente ni de client) à FreeTSA et aux calendriers OpenTimestamps. L'empreinte finira dans la blockchain Bitcoin, publique et ineffaçable ; ces services voient l'adresse IP de l'ordinateur. Ce choix est scellé dans le journal.`,
            libelleConfirmer: $localize`:Bouton qui active l'horodatage chez un tiers:Activer`,
          }
        : {
            titre: $localize`:Titre de la confirmation:Ne plus horodater le journal chez un tiers ?`,
            message: $localize`:Avant de couper l'horodatage chez un tiers:Les horodatages déjà obtenus restent valables. Les prochains mois et les prochaines archives fiscales ne seront plus datés par un tiers : une réécriture du journal serait plus difficile à démontrer. Ce choix est scellé dans le journal.`,
            libelleConfirmer: $localize`:Bouton qui coupe l'horodatage chez un tiers:Ne plus horodater`,
            danger: true,
          },
    );
    if (!ok) {
      caseACocher.checked = !actif;
      return;
    }
    await this.definirHorodatage(actif, this.horodatage()?.autorite ?? null);
  }

  protected async enregistrerAutorite(): Promise<void> {
    await this.definirHorodatage(true, this.autoriteSaisie().trim() || null);
  }

  private async definirHorodatage(actif: boolean, autorite: string | null): Promise<void> {
    try {
      const h = await this.service.definirHorodatage(actif, autorite);
      this.horodatage.set(h);
      this.autoriteSaisie.set(h.autorite ?? "");
      this.journal.set(await this.service.journal());
      await this.service.etat();
      this.notifications.succes(
        actif
          ? $localize`:Horodatage chez un tiers activé:Horodatage chez un tiers activé.`
          : $localize`:Horodatage chez un tiers coupé:Horodatage chez un tiers coupé.`,
      );
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
      this.horodatage.set(await this.service.horodatage().catch(() => this.horodatage()));
    }
  }

  protected async horodaterMaintenant(): Promise<void> {
    this.horodatageEnCours.set(true);
    try {
      const b = await this.service.horodaterMaintenant();
      if (!b.envoye) this.notifications.info($localize`:Version de développement:Version de développement : rien n'est envoyé aux services d'horodatage.`);
      else if (b.obtenus > 0) this.notifications.succes($localize`:Résultat de l'horodatage:Horodatage obtenu. En attente : ${b.enAttente}:nombre:.`);
      else this.notifications.info($localize`:Résultat de l'horodatage:Aucune réponse pour l'instant : l'horodatage sera retenté plus tard.`);
      this.horodatage.set(await this.service.horodatage());
      this.journal.set(await this.service.journal());
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.horodatageEnCours.set(false);
    }
  }

  protected async verifierArchive(): Promise<void> {
    const chemin = await choisirFichierAOuvrir({
      titre: $localize`:Titre de la boîte de dialogue:Vérifier une archive fiscale`,
      filtres: [{ name: $localize`:Type de fichier:Archive fiscale`, extensions: ["zip"] }],
    });
    if (!chemin) return;
    try {
      this.rapportArchive.set(await this.service.verifierArchive(chemin));
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
  protected readonly chargement = signal(false);
  protected readonly verification = signal(false);
  protected readonly erreur = signal<string | null>(null);
  protected readonly nomOperateur = signal("");
  protected readonly cle = (l: LigneJournal) => l.numero;

  protected readonly colonnes: ColonneListe<LigneJournal>[] = [
    { id: "numero", libelle: $localize`:Colonne, numéro d'ordre dans le journal scellé:N°`, type: "nombre", valeur: (l) => l.numero, largeur: "w-20" },
    { id: "horodatage", libelle: $localize`:Colonne, date et heure d'un enregistrement scellé:Le`, type: "date", valeur: (l) => l.horodatage, largeur: "w-40" },
    { id: "type", libelle: $localize`:Colonne:Type`, type: "statut", valeur: (l) => l.type, texte: (l) => libelleType(l.type), largeur: "w-52" },
    { id: "piece", libelle: $localize`:pièce comptable|Colonne:Pièce`, valeur: (l) => l.piece, largeur: "w-36" },
    { id: "operateur", libelle: $localize`:Colonne:Opérateur`, valeur: (l) => l.operateur, recherche: (l) => `${l.compte} ${l.poste}`, largeur: "w-36" },
    { id: "poste", libelle: $localize`:Colonne, nom de l'ordinateur:Ordinateur`, valeur: (l) => l.poste, visible: false },
    { id: "version", libelle: $localize`:Colonne:Version`, valeur: (l) => l.version, visible: false },
    { id: "ventes", libelle: $localize`:Colonne, total perpétuel des ventes:Ventes cumulées`, type: "montant", valeur: (l) => euros(l.totaux.ventes), largeur: "w-36" },
    { id: "encaissements", libelle: $localize`:Colonne, total perpétuel des encaissements:Encaissements cumulés`, type: "montant", valeur: (l) => euros(l.totaux.encaissements), largeur: "w-36" },
    { id: "empreinte", libelle: $localize`:Colonne, empreinte SHA-256 de l'enregistrement:Empreinte`, valeur: (l) => l.empreinte, largeur: "w-36" },
  ];

  protected readonly filtres: FiltreRapide<LigneJournal>[] = [
    { id: "tous", libelle: $localize`:accord avec « enregistrement »|Filtre qui montre tous les enregistrements:Tous`, filtre: () => true },
    {
      id: "pieces",
      libelle: $localize`:Filtre, enregistrements des ventes et des règlements:Ventes et règlements`,
      filtre: (l) => /^(reprise_)?(facture|avoir|encaissement|remboursement|annulation|rejet)$/.test(l.type),
    },
    { id: "reglages", libelle: $localize`:Filtre, enregistrements des réglages modifiés:Réglages`, filtre: (l) => l.type === "reglage" },
    {
      id: "evenements",
      libelle: $localize`:Filtre, enregistrements techniques du journal scellé:Événements`,
      filtre: (l) =>
        ["mise_en_service", "version", "cle", "horloge_en_recul", "declencheurs_reposes", "anomalie", "regression_detectee", "restauration", "base_ajoutee", "retrait"].includes(
          l.type,
        ),
    },
  ];

  constructor() {
    void this.charger();
  }

  protected libelleBuild(build: string): string {
    switch (build) {
      case "officiel":
        return $localize`:Nature du build d'anvaya:Version officielle`;
      case "developpement":
        return $localize`:Nature du build d'anvaya:Développement`;
      default:
        return $localize`:Nature du build d'anvaya:Version non officielle`;
    }
  }

  private async charger(): Promise<void> {
    if (!this.service.disponible) {
      this.erreur.set(versErreurApp(null).message);
      return;
    }
    this.chargement.set(true);
    try {
      const [etat, journal, ecartees, horodatage] = await Promise.all([
        this.service.etat(),
        this.service.journal(),
        this.sauvegarde.piecesEcartees(),
        this.service.horodatage(),
      ]);
      this.ecartees.set(ecartees);
      this.horodatage.set(horodatage);
      this.autoriteSaisie.set(horodatage.autorite ?? "");
      this.archives.set(await this.service.archives());
      this.parametres
        .listerMoyens()
        .then((m) => this.moyens.set(Object.fromEntries(m.map((x) => [x.code, x.libelle]))))
        .catch(() => undefined);
      this.etat.set(etat);
      this.nomOperateur.set(etat.operateur.nom === etat.operateur.compte ? "" : etat.operateur.nom);
      this.journal.set(journal);
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  protected async verifier(): Promise<void> {
    this.verification.set(true);
    try {
      const r = await this.service.verifier();
      this.rapportAffiche.set(r);
      if (r.ok) this.notifications.succes($localize`:Résultat de la vérification du journal scellé:Vérification terminée : le journal et les pièces sont intacts.`);
      else this.notifications.erreur($localize`:Résultat de la vérification du journal scellé:Vérification terminée : des anomalies ont été constatées.`);
      // Une anomalie constatée est elle-même scellée : le journal a pu s'allonger.
      this.journal.set(await this.service.journal());
      await this.service.etat();
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.verification.set(false);
    }
  }

  protected async enregistrerOperateur(): Promise<void> {
    try {
      const o = await this.service.definirOperateur(this.nomOperateur().trim() || null);
      this.etat.update((e) => (e ? { ...e, operateur: o } : e));
      this.notifications.succes($localize`:Nom de l'opérateur enregistré:Opérateur enregistré : ${o.nom}:nom:.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
