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
import { localeCourante } from "../../core/i18n/langue";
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
      <app-icon name="arrow-left" class="size-4" /> {{ fiche()?.catalogue ?? "Catalogue" }}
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
          <span class="ml-2 rounded-full bg-zinc-100 px-2 py-0.5 align-middle text-xs font-medium text-zinc-600">Archivé</span>
        } @else if (a.etat === "fin_de_vie") {
          <span class="ml-2 rounded-full bg-amber-100 px-2 py-0.5 align-middle text-xs font-medium text-amber-800">Fin de vie</span>
        }
      </h1>
      <p class="mt-1 mb-6 text-sm text-zinc-500">
        <span class="font-mono">{{ a.code }}</span> ·
        <a [routerLink]="['/fournisseurs', a.fournisseurId]" class="hover:text-brand-700 hover:underline">{{ a.fournisseur }}</a>
        · lecture seule, mis à jour par l'import du catalogue
      </p>

      <div class="grid items-start gap-6 lg:grid-cols-2">
        <section class="card p-5" data-article-fiche="prix">
          <h2 class="mb-3 font-medium text-zinc-900">Prix</h2>
          <dl class="space-y-2 text-sm">
            <div class="flex justify-between gap-4">
              <dt class="text-zinc-600">Prix public HT</dt>
              <dd class="tabular-nums" data-prix="public">
                {{ a.prix.prixPublic === null ? "Sur demande" : (enEuros(a.prix.prixPublic) | currency: "EUR" : "symbol" : "1.2-4") }} / {{ a.unite }}
              </dd>
            </div>
            @if (a.quantitePrix !== 1000 && a.prixFichier !== null) {
              <div class="flex justify-between gap-4 text-xs text-zinc-500">
                <dt>Prix du fichier</dt>
                <dd>{{ enEuros(a.prixFichier) | currency: "EUR" : "symbol" : "1.2-4" }} pour {{ a.quantitePrix / 1000 }} {{ a.unite }}</dd>
              </div>
            }
            <div class="flex justify-between gap-4">
              <dt class="text-zinc-600">Remise fournisseur</dt>
              <dd class="tabular-nums" data-prix="remise">{{ a.prix.remise ? pourcent(a.prix.remise) : "-" }} <span class="text-xs text-zinc-500">({{ libelleOrigineRemise(a.prix.origineRemise) }})</span></dd>
            </div>
            <div class="flex justify-between gap-4">
              <dt class="text-zinc-600">Coût</dt>
              <dd class="tabular-nums" data-prix="cout">{{ enEuros(a.prix.cout) | currency: "EUR" : "symbol" : "1.2-4" }}</dd>
            </div>
            <div class="flex justify-between gap-4 border-t border-zinc-100 pt-2 font-medium">
              <dt class="text-zinc-900">Prix de vente HT</dt>
              <dd class="tabular-nums" data-prix="vente">{{ a.prix.surDemande ? "Sur demande" : (enEuros(a.prix.prixVente) | currency: "EUR" : "symbol" : "1.2-4") }}</dd>
            </div>
            <p class="text-xs text-zinc-500" data-prix="calcul">Calcul : {{ libelleCalcul(a.prix) }}.</p>
            @if (!a.prix.surDemande && a.prix.marge.tauxMarque !== null) {
              <div class="flex justify-between gap-4 text-xs text-zinc-500">
                <dt>Marge</dt>
                <dd>{{ enEuros(a.prix.marge.montant) | currency: "EUR" : "symbol" : "1.2-4" }} ({{ pourcent(a.prix.marge.tauxMarque) }} du prix)</dd>
              </div>
            }
          </dl>
        </section>

        <section class="card p-5" data-article-fiche="details">
          <h2 class="mb-3 font-medium text-zinc-900">Fiche</h2>
          <dl class="grid grid-cols-[10rem_1fr] gap-x-4 gap-y-2 text-sm">
            <dt class="text-zinc-600">Famille</dt>
            <dd>{{ a.famille ?? "-" }}</dd>
            <dt class="text-zinc-600">Famille liée</dt>
            <dd data-article-fiche="famille-liee">
              @if (a.prix.familleLiee; as l) {
                {{ l.chemin }} <span class="text-xs text-zinc-500">({{ l.depuis ? "depuis « " + l.depuis + " »" : "tout le catalogue" }})</span>
              } @else {
                Aucune : vendu au prix public
              }
            </dd>
            <dt class="text-zinc-600">TVA</dt>
            <dd>
              {{ a.tauxTva ?? "Celle du devis" }}
              <span class="text-xs text-zinc-500">{{ origineTva[a.prix.origineTva] }}</span>
            </dd>
            <dt class="text-zinc-600">Comptes</dt>
            <dd>
              {{ a.compteVente ?? "-" }} / {{ a.compteAchat ?? "-" }}
              @if (a.origineComptes) {
                <span class="text-xs text-zinc-500">({{ a.origineComptes }})</span>
              }
            </dd>
            <dt class="text-zinc-600">Unité</dt>
            <dd>{{ a.unite }}</dd>
            @if (a.marque) {
              <dt class="text-zinc-600">Marque</dt>
              <dd>{{ a.marque }}</dd>
            }
            @if (a.referenceFabricant) {
              <dt class="text-zinc-600">Réf. fabricant</dt>
              <dd class="font-mono">{{ a.referenceFabricant }}</dd>
            }
            @if (a.ean) {
              <dt class="text-zinc-600">EAN</dt>
              <dd class="font-mono">{{ a.ean }}</dd>
            }
            @if (a.datePrix) {
              <dt class="text-zinc-600">Date du prix</dt>
              <dd>{{ a.datePrix | dateApp: "longue" }}</dd>
            }
            <dt class="text-zinc-600">Mis à jour</dt>
            <dd>{{ a.modifieLe | dateApp: "moyenneHeure" }}</dd>
          </dl>
          @if (a.description) {
            <p class="mt-4 text-sm whitespace-pre-line text-zinc-700">{{ a.description }}</p>
          }
        </section>

        <section class="card p-5 lg:col-span-2" data-article-fiche="utilise">
          <h2 class="mb-1 font-medium text-zinc-900">Utilisé dans</h2>
          <p class="mb-3 text-xs text-zinc-500">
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
                      <span class="ml-1.5 rounded-full bg-zinc-100 px-2 py-0.5 text-xs text-zinc-600">Archivé</span>
                    }
                  </span>
                  <span class="text-zinc-500 tabular-nums">{{ quantite(o.quantite) }} {{ a.unite }} par unité</span>
                </li>
              }
            </ul>
          } @else {
            <p class="text-sm text-zinc-500">Cet article n'entre dans aucun ouvrage de « Mes articles ».</p>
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
    return (milliemes / 1000).toLocaleString(localeCourante(), { maximumFractionDigits: 3 });
  }
  protected readonly origineTva: Record<string, string> = {
    famille_liee: "(famille liée)",
    fichier: "(fichier du fournisseur)",
    aucune: "",
  };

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
