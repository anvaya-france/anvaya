import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, effect, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { ActivatedRoute, RouterLink } from "@angular/router";
import { map } from "rxjs";

import type { FicheArticleFournisseur } from "../../core/catalogue/catalogues-fournisseurs.model";
import { CataloguesFournisseursService } from "../../core/catalogue/catalogues-fournisseurs.service";
import { enEuros } from "../../core/catalogue/calcul-catalogue";
import { libelleCalcul, libelleOrigineRemise, pourcent } from "../../core/catalogue/import.logique";
import { versErreurApp } from "../../core/commande";
import { SimulateurPrixComponent } from "../../shared/catalogue/simulateur-prix";
import { IconComponent } from "../../shared/icon.component";
import { formaterNombre } from "../../core/i18n/nombres";
import { DateAppPipe } from "../../core/i18n/dates";

/**
 * Article d'un catalogue fournisseur, en lecture seule (`/catalogues-fournisseurs/:id/articles/:articleId`) :
 * prix, fiche, ouvrages qui l'utilisent et prix proposé à un client (étape C5b).
 */
@Component({
  selector: "app-article-fournisseur",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, CurrencyPipe, RouterLink, IconComponent, SimulateurPrixComponent],
  template: `
    <a [routerLink]="['/catalogues-fournisseurs', catalogueId()]" class="mb-3 inline-flex items-center gap-1.5 text-sm font-medium text-zinc-500 hover:text-zinc-800">
      <app-icon name="arrow-left" class="size-4" /> {{ fiche()?.catalogue ?? libelleCatalogue }}
    </a>
    @if (erreur(); as m) {
      <div class="flex gap-3 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">
        <app-icon name="alert-circle" class="size-5 text-amber-600" />
        <p>{{ m }}</p>
      </div>
    }
    @if (fiche(); as a) {
      <h1 class="text-2xl font-semibold text-zinc-900" data-article-fiche="designation">
        {{ a.designation }}
        @if (a.archive) {
          <span class="ml-2 rounded-full bg-zinc-100 px-2 py-0.5 align-middle text-xs font-medium text-zinc-600" i18n="accord avec « article »|Article archivé">Archivé</span>
        } @else if (a.etat === "fin_de_vie") {
          <span class="ml-2 rounded-full bg-amber-100 px-2 py-0.5 align-middle text-xs font-medium text-amber-800" i18n="État d'un article du catalogue">Fin de vie</span>
        }
      </h1>
      <p class="mt-1 mb-6 text-sm text-zinc-500" i18n="accord avec « article »|Code, fournisseur et origine de l'article">
        <span class="font-mono">{{ a.code // i18n(ph="code") }}</span> ·
        <a [routerLink]="['/fournisseurs', a.fournisseurId]" class="hover:text-brand-700 hover:underline">{{ a.fournisseur // i18n(ph="fournisseur") }}</a>
        · lecture seule, mis à jour par l'import du catalogue
      </p>

      <div class="grid items-start gap-6 lg:grid-cols-2">
        <section class="card p-5" data-article-fiche="prix">
          <h2 class="mb-3 font-medium text-zinc-900" i18n="Titre de section">Prix</h2>
          <dl class="space-y-2 text-sm">
            <div class="flex justify-between gap-4">
              <dt class="text-zinc-600" i18n>Prix public HT</dt>
              <dd class="tabular-nums" data-prix="public">
                {{ a.prix.prixPublic === null ? surDemande : (enEuros(a.prix.prixPublic) | currency: "EUR" : "symbol" : "1.2-4") }} / {{ a.unite }}
              </dd>
            </div>
            @if (a.quantitePrix !== 1000 && a.prixFichier !== null) {
              <div class="flex justify-between gap-4 text-xs text-zinc-500">
                <dt i18n>Prix du fichier</dt>
                <dd i18n="Prix du fichier pour une quantité de référence"
                  >{{ enEuros(a.prixFichier) | currency: "EUR" : "symbol" : "1.2-4" // i18n(ph="prix") }} pour {{ a.quantitePrix / 1000 // i18n(ph="quantite") }} {{ a.unite // i18n(ph="unite") }}</dd
                >
              </div>
            }
            <div class="flex justify-between gap-4">
              <dt class="text-zinc-600" i18n="remise de prix|Remise du fournisseur">Remise fournisseur</dt>
              <dd class="tabular-nums" data-prix="remise">{{ a.prix.remise ? pourcent(a.prix.remise) : "-" }} <span class="text-xs text-zinc-500">({{ libelleOrigineRemise(a.prix.origineRemise) }})</span></dd>
            </div>
            <div class="flex justify-between gap-4">
              <dt class="text-zinc-600" i18n="Coût d'achat">Coût</dt>
              <dd class="tabular-nums" data-prix="cout">{{ enEuros(a.prix.cout) | currency: "EUR" : "symbol" : "1.2-4" }}</dd>
            </div>
            <div class="flex justify-between gap-4 border-t border-zinc-100 pt-2 font-medium">
              <dt class="text-zinc-900" i18n>Prix de vente HT</dt>
              <dd class="tabular-nums" data-prix="vente">{{ a.prix.surDemande ? surDemande : (enEuros(a.prix.prixVente) | currency: "EUR" : "symbol" : "1.2-4") }}</dd>
            </div>
            <p class="text-xs text-zinc-500" data-prix="calcul" i18n="Calcul du prix de vente">Calcul : {{ libelleCalcul(a.prix) // i18n(ph="calcul") }}.</p>
            @if (!a.prix.surDemande && a.prix.marge.tauxMarque !== null) {
              <div class="flex justify-between gap-4 text-xs text-zinc-500">
                <dt i18n>Marge</dt>
                <dd i18n="Marge et taux de marque"
                  >{{ enEuros(a.prix.marge.montant) | currency: "EUR" : "symbol" : "1.2-4" // i18n(ph="marge") }} ({{ pourcent(a.prix.marge.tauxMarque) // i18n(ph="taux") }} du prix)</dd
                >
              </div>
            }
          </dl>
        </section>

        <section class="card p-5" data-article-fiche="details">
          <h2 class="mb-3 font-medium text-zinc-900" i18n="Titre de section, fiche de l'article">Fiche</h2>
          <dl class="grid grid-cols-[10rem_1fr] gap-x-4 gap-y-2 text-sm">
            <dt class="text-zinc-600" i18n="Famille d'articles">Famille</dt>
            <dd>{{ a.famille ?? "-" }}</dd>
            <dt class="text-zinc-600" i18n>Famille liée</dt>
            <dd data-article-fiche="famille-liee">
              @if (a.prix.familleLiee; as l) {
                {{ l.chemin }}
                <span class="text-xs text-zinc-500">
                  @if (l.depuis) {
                    <ng-container i18n="Famille du catalogue d'où vient la liaison">(depuis « {{ l.depuis // i18n(ph="famille") }} »)</ng-container>
                  } @else {
                    <ng-container i18n="Liaison faite pour tout le catalogue">(tout le catalogue)</ng-container>
                  }
                </span>
              } @else {
                <ng-container i18n="accord avec « famille liée »|Pas de famille liée">Aucune : vendu au prix public</ng-container>
              }
            </dd>
            <dt class="text-zinc-600" i18n>TVA</dt>
            <dd>
              {{ a.tauxTva ?? tvaDuDevis }}
              <span class="text-xs text-zinc-500">{{ origineTva[a.prix.origineTva] }}</span>
            </dd>
            <dt class="text-zinc-600" i18n="Comptes comptables de vente et d'achat">Comptes</dt>
            <dd>
              {{ a.compteVente ?? "-" }} / {{ a.compteAchat ?? "-" }}
              @if (a.origineComptes) {
                <span class="text-xs text-zinc-500">({{ a.origineComptes }})</span>
              }
            </dd>
            <dt class="text-zinc-600" i18n>Unité</dt>
            <dd>{{ a.unite }}</dd>
            @if (a.marque) {
              <dt class="text-zinc-600" i18n>Marque</dt>
              <dd>{{ a.marque }}</dd>
            }
            @if (a.referenceFabricant) {
              <dt class="text-zinc-600" i18n="Référence du fabricant">Réf. fabricant</dt>
              <dd class="font-mono">{{ a.referenceFabricant }}</dd>
            }
            @if (a.ean) {
              <dt class="text-zinc-600" i18n>EAN</dt>
              <dd class="font-mono">{{ a.ean }}</dd>
            }
            @if (a.datePrix) {
              <dt class="text-zinc-600" i18n>Date du prix</dt>
              <dd>{{ a.datePrix | dateApp: "longue" }}</dd>
            }
            <dt class="text-zinc-600" i18n="accord avec « article »|Date de mise à jour">Mis à jour</dt>
            <dd>{{ a.modifieLe | dateApp: "moyenneHeure" }}</dd>
          </dl>
          @if (a.description) {
            <p class="mt-4 text-sm whitespace-pre-line text-zinc-700">{{ a.description }}</p>
          }
        </section>

        <section class="card p-5 lg:col-span-2" data-article-fiche="utilise">
          <h2 class="mb-1 font-medium text-zinc-900" i18n="accord avec « article »|Ouvrages qui utilisent l'article">Utilisé dans</h2>
          <p class="mb-3 text-xs text-zinc-500" i18n>
            Les ouvrages suivent son prix à chaque import. Sur un devis ou une facture, le prix reste celui de la ligne.
          </p>
          @if (a.utiliseDans.length) {
            <ul class="divide-y divide-zinc-100 text-sm">
              @for (o of a.utiliseDans; track o.id) {
                <li class="flex items-center justify-between gap-4 py-2" [attr.data-ouvrage]="o.code">
                  <span>
                    <a [routerLink]="['/bibliotheque', o.id]" class="font-medium text-zinc-900 hover:text-brand-700 hover:underline">{{ o.designation }}</a>
                    <span class="ml-1 font-mono text-xs text-zinc-400">{{ o.code }}</span>
                    @if (o.statut === "archive") {
                      <span class="ml-1.5 rounded-full bg-zinc-100 px-2 py-0.5 text-xs text-zinc-600" i18n="accord avec « ouvrage »|Ouvrage archivé">Archivé</span>
                    }
                  </span>
                  <span class="text-zinc-500 tabular-nums" i18n="Quantité de l'article par unité d'ouvrage"
                    >{{ quantite(o.quantite) // i18n(ph="quantite") }} {{ a.unite // i18n(ph="unite") }} par unité</span
                  >
                </li>
              }
            </ul>
          } @else {
            <p class="text-sm text-zinc-500" i18n>Cet article n'entre dans aucun ouvrage de « Mes articles ».</p>
          }
        </section>
      </div>
      @if (!a.archive) {
        <div class="mt-6">
          <app-simulateur-prix [articleId]="a.id" />
        </div>
      }
    }
  `,
})
export class ArticleFournisseurComponent {
  private readonly service = inject(CataloguesFournisseursService);
  private readonly route = inject(ActivatedRoute);
  protected readonly catalogueId = toSignal(this.route.paramMap.pipe(map((p) => Number(p.get("id")))), { requireSync: true });
  private readonly articleId = toSignal(this.route.paramMap.pipe(map((p) => Number(p.get("articleId")))), { requireSync: true });
  protected readonly fiche = signal<FicheArticleFournisseur | null>(null);
  protected readonly erreur = signal<string | null>(null);
  protected readonly enEuros = enEuros;
  protected readonly pourcent = pourcent;
  protected readonly libelleCalcul = libelleCalcul;
  protected readonly libelleOrigineRemise = libelleOrigineRemise;
  protected quantite(milliemes: number): string {
    return formaterNombre(milliemes / 1000, { maximumFractionDigits: 3 });
  }
  protected readonly origineTva: Record<string, string> = {
    famille_liee: $localize`:Origine du taux de TVA:(famille liée)`,
    fichier: $localize`:Origine du taux de TVA:(fichier du fournisseur)`,
    aucune: "",
  };
  protected readonly libelleCatalogue = $localize`:Retour au catalogue:Catalogue`;
  protected readonly surDemande = $localize`:Prix sur demande:Sur demande`;
  protected readonly tvaDuDevis = $localize`:accord avec « TVA »|Taux de TVA pris sur le devis:Celle du devis`;

  constructor() {
    effect(() => {
      const id = this.articleId();
      void this.service.lireArticle(id).then(
        (a) => {
          this.fiche.set(a);
          this.erreur.set(null);
        },
        (e) => this.erreur.set(versErreurApp(e).message),
      );
    });
  }
}
