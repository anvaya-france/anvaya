import { CompteFournisseurComponent } from "../../shared/achats/compte-fournisseur";
import { CurrencyPipe, DecimalPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, effect, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { ActivatedRoute, RouterLink } from "@angular/router";
import { map } from "rxjs";

import { ArticleDuFournisseur } from "../../core/catalogue/catalogue.model";
import { CatalogueService } from "../../core/catalogue/catalogue.service";
import { CataloguesFournisseursService } from "../../core/catalogue/catalogues-fournisseurs.service";
import { enEuros } from "../../core/catalogue/calcul-catalogue";
import { versErreurApp } from "../../core/commande";
import { FournisseurDetail } from "../../core/fournisseurs/fournisseur.model";
import { FournisseursService } from "../../core/fournisseurs/fournisseurs.service";
import { initiales } from "../../core/utils";
import { IconComponent } from "../../shared/icon.component";
import { CarteAdresseComponent, CartesContactsComponent, LienContactComponent } from "../../shared/tiers/affichage-tiers";
import { EnteteFicheComponent } from "../../shared/tiers/entete-fiche";
import { HistoriqueAuditComponent } from "../../shared/tiers/historique-audit";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { NotificationService } from "../../shared/ui/notifications";
import { Onglet, OngletsComponent } from "../../shared/ui/onglets";
import { ibanLisible } from "../structure/banques.component";
import { ChoixModeleImpressionComponent } from "../../shared/impression/choix-modele";
import { DateAppPipe } from "../../core/i18n/dates";
import { infoLangue, Langue } from "../../core/i18n/langue";
import { libelleFormeJuridique } from "../../core/clients/client.model";
import { nomPays } from "../../core/pays/pays";

/** Fiche d'un fournisseur (`/fournisseurs/:id`). */
@Component({
  selector: "app-fiche-fournisseur",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    DateAppPipe,
    DecimalPipe,
    CurrencyPipe,
    RouterLink,
    IconComponent,
    EnteteFicheComponent,
    OngletsComponent,
    CarteAdresseComponent,
    CartesContactsComponent,
    LienContactComponent,
    HistoriqueAuditComponent,
    CompteFournisseurComponent,
    ChoixModeleImpressionComponent,
  ],
  template: `
    @if (erreur(); as message) {
      <a routerLink="/fournisseurs" class="mb-3 inline-flex items-center gap-1.5 text-sm font-medium text-zinc-500 hover:text-zinc-800">
        <app-icon name="arrow-left" class="size-4" /> <ng-container i18n="Retour à la liste des fournisseurs">Fournisseurs</ng-container>
      </a>
      <div class="flex gap-3 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">
        <app-icon name="alert-circle" class="size-5 text-amber-600" />
        <p>{{ message }}</p>
      </div>
    }

    @if (fiche(); as f) {
      <app-entete-fiche
        retour="/fournisseurs"
        libelleRetour="Fournisseurs"
        i18n-libelleRetour="Retour à la liste des fournisseurs"
        [avatar]="couleurAvatar"
        [titre]="f.raisonSociale"
        [code]="f.code"
        [initiales]="initiales(f.raisonSociale)"
        [sousTitre]="sousTitre()"
        [archive]="f.archive"
      >
        <ng-container actions>
          @if (f.archive) {
            <button type="button" class="btn btn-secondary" data-fiche="restaurer" (click)="restaurer()">
              <app-icon name="rotate-ccw" class="size-4" /> <ng-container i18n="Bouton qui sort une fiche des archives">Restaurer</ng-container>
            </button>
          } @else {
            <button type="button" class="btn btn-secondary" data-fiche="archiver" (click)="archiver()">
              <app-icon name="archive" class="size-4" /> <ng-container i18n="Bouton">Archiver</ng-container>
            </button>
          }
          <a [routerLink]="['/fournisseurs', f.id, 'modifier']" class="btn btn-primary" data-fiche="modifier">
            <app-icon name="pencil" class="size-4" /> <ng-container i18n="Bouton">Modifier</ng-container>
          </a>
        </ng-container>
      </app-entete-fiche>

      <dl class="mb-6 grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <div class="card p-4">
          <dt class="text-xs font-medium tracking-wide text-zinc-500 uppercase" i18n="Compte comptable du fournisseur">Compte fournisseur</dt>
          <dd class="mt-1 font-mono text-sm text-zinc-900" data-fiche="compte">{{ f.compteCollectif }} · {{ f.code }}</dd>
        </div>
        <div class="card p-4">
          <dt class="text-xs font-medium tracking-wide text-zinc-500 uppercase" i18n="Conditions de paiement du fournisseur">Paiement</dt>
          <dd class="mt-1 text-sm text-zinc-900">{{ f.libelles.conditionPaiement ?? "-" }}</dd>
        </div>
        <div class="card p-4">
          <dt class="text-xs font-medium tracking-wide text-zinc-500 uppercase" i18n>Compte de charge</dt>
          <dd class="mt-1 text-sm text-zinc-900">
            @if (f.compteCharge) {
              <span class="font-mono">{{ f.compteCharge }}</span> {{ f.libelles.compteCharge }}
            } @else {
              -
            }
          </dd>
        </div>
        <div class="card p-4">
          <dt class="text-xs font-medium tracking-wide text-zinc-500 uppercase" i18n>Fournisseur depuis</dt>
          <dd class="mt-1 text-sm text-zinc-900">{{ f.creeLe | dateApp: "longue" }}</dd>
        </div>
      </dl>

      <app-onglets class="mb-6" [onglets]="onglets()" [(actif)]="onglet" />

      @switch (onglet()) {
        @case ("informations") {
          <div role="tabpanel" id="panneau-informations" aria-labelledby="onglet-informations" class="grid gap-6 lg:grid-cols-2">
            <section class="card p-6">
              <h2 class="mb-4 text-base font-semibold text-zinc-900" i18n>Identité et coordonnées</h2>
              <dl class="grid grid-cols-[10rem_1fr] gap-x-4 gap-y-3 text-sm">
                <dt class="text-zinc-500" i18n>Pays d'établissement</dt>
                <dd class="text-zinc-900" data-fiche="pays">{{ nomPays(f.pays) }}</dd>
                @if (f.siret) {
                  <dt class="text-zinc-500" i18n>SIRET</dt>
                  <dd class="font-mono text-zinc-900">{{ f.siret }}</dd>
                }
                @if (f.identifiantEntreprise) {
                  <dt class="text-zinc-500" i18n>N° d'identification</dt>
                  <dd class="font-mono text-zinc-900" data-fiche="identifiant">{{ f.identifiantEntreprise }}</dd>
                }
                @if (f.tvaIntracom) {
                  <dt class="text-zinc-500" i18n>N° de TVA</dt>
                  <dd class="font-mono text-zinc-900">{{ f.tvaIntracom }}</dd>
                }
                <dt class="text-zinc-500" i18n>Email</dt>
                <dd>
                  @if (f.email) {
                    <app-lien-contact type="email" [valeur]="f.email" />
                  } @else {
                    <span class="text-zinc-400">-</span>
                  }
                </dd>
                <dt class="text-zinc-500" i18n>Téléphone</dt>
                <dd>
                  @if (f.telephone) {
                    <app-lien-contact type="tel" [valeur]="f.telephone" />
                  } @else {
                    <span class="text-zinc-400">-</span>
                  }
                </dd>
                @if (f.siteWeb) {
                  <dt class="text-zinc-500" i18n>Site web</dt>
                  <dd class="text-zinc-900">{{ f.siteWeb }}</dd>
                }
              </dl>
            </section>
            <section class="card p-6">
              <h2 class="mb-4 text-base font-semibold text-zinc-900" i18n>Achats et comptabilité</h2>
              <dl class="grid grid-cols-[10rem_1fr] gap-x-4 gap-y-3 text-sm">
                <dt class="text-zinc-500" i18n>Catégorie comptable</dt>
                <dd class="text-zinc-900">{{ f.libelles.categorieComptable ?? tvaFrancaise }}</dd>
                <dt class="text-zinc-500" i18n="Notre numéro de client chez le fournisseur">Notre n° client</dt>
                <dd class="text-zinc-900" data-fiche="notre-numero">{{ f.notreNumeroClient ?? "-" }}</dd>
                <dt class="text-zinc-500" i18n>Conditions de port</dt>
                <dd class="text-zinc-900">{{ f.conditionsPort ?? "-" }}</dd>
                @if (f.langue !== "fr") {
                  <dt class="text-zinc-500" i18n>Langue des documents</dt>
                  <dd class="text-zinc-900" data-fiche="langue">{{ nomLangue(f.langue) }}</dd>
                }
                <dt class="text-zinc-500" i18n>Compte collectif</dt>
                <dd class="text-zinc-900"><span class="font-mono">{{ f.compteCollectif }}</span> {{ f.libelles.compteCollectif }}</dd>
                @if (f.iban) {
                  <dt class="text-zinc-500" i18n>IBAN</dt>
                  <dd class="font-mono text-zinc-900">{{ ibanLisible(f.iban) }}</dd>
                }
              </dl>
              <app-choix-modele-impression class="mt-4 block max-w-sm" cible="fournisseur" [id]="f.id" />
            </section>
            @if (f.notes) {
              <section class="card p-6 lg:col-span-2">
                <h2 class="mb-2 text-base font-semibold text-zinc-900" i18n>Notes internes</h2>
                <p class="text-sm whitespace-pre-line text-zinc-700">{{ f.notes }}</p>
              </section>
            }
          </div>
        }
        @case ("adresses") {
          <div role="tabpanel" id="panneau-adresses" aria-labelledby="onglet-adresses" class="grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
            @if (f.adresse; as principale) {
              <app-carte-adresse [adresse]="principale" />
            } @else {
              <div class="card p-5 text-sm text-zinc-500" i18n>Aucune adresse principale.</div>
            }
            @for (a of enlevement(); track a.id) {
              <app-carte-adresse [adresse]="a" />
            } @empty {
              <div class="card flex items-center p-5 text-sm text-zinc-500" data-fiche="enlevement-identique" i18n>
                Enlèvement : identique à l'adresse principale.
              </div>
            }
            @for (a of autres(); track a.id) {
              <app-carte-adresse [adresse]="a" />
            }
          </div>
        }
        @case ("contacts") {
          <div role="tabpanel" id="panneau-contacts" aria-labelledby="onglet-contacts">
            <app-cartes-contacts [contacts]="f.contacts" />
          </div>
        }
        @case ("articles") {
          <div role="tabpanel" id="panneau-articles" aria-labelledby="onglet-articles">
            <div class="card mb-4 flex flex-wrap items-center gap-3 p-4 text-sm" data-fiche="catalogues">
              <span class="font-medium text-zinc-900" i18n="Catalogues de tarifs du fournisseur">Catalogues</span>
              @for (c of catalogues(); track c.id) {
                <a [routerLink]="['/catalogues-fournisseurs', c.id]" class="rounded-full bg-brand-50 px-3 py-1 text-brand-800 hover:bg-brand-100">
                  <ng-container i18n="Catalogue de tarifs et son nombre d'articles"
                    >{c.articles, plural, one {{{ c.nom // i18n(ph="catalogue") }} · {{ c.articles | number // i18n(ph="nombre") }} article} other {{{ c.nom // i18n(ph="catalogue") }} · {{ c.articles | number // i18n(ph="nombre") }} articles}}</ng-container
                  >
                </a>
              } @empty {
                <span class="text-zinc-500" i18n>Aucun catalogue de tarifs importé.</span>
              }
              <a routerLink="/catalogues-fournisseurs" [queryParams]="{ fournisseur: f.id }" class="ml-auto font-medium text-brand-700 hover:underline" i18n>Nouveau catalogue…</a>
            </div>
            @if (articles().length) {
              <div class="card overflow-x-auto">
                <table class="data-table" data-fiche="articles">
                  <thead>
                    <tr>
                      <th i18n="Colonne">Article</th>
                      <th i18n="Colonne, référence chez le fournisseur">Référence</th>
                      <th class="text-right" i18n="Colonne">Prix catalogue</th>
                      <th class="text-right" i18n="Colonne">Prix net</th>
                      <th i18n="Colonne">Date du prix</th>
                    </tr>
                  </thead>
                  <tbody>
                    @for (a of articles(); track a.articleId) {
                      <tr>
                        <td>
                          <a [routerLink]="['/bibliotheque', a.articleId]" class="font-medium text-zinc-900 hover:text-brand-700 hover:underline">{{ a.designation }}</a>
                          <span class="ml-1 font-mono text-xs text-zinc-400">{{ a.code }}</span>
                          @if (a.principal) {
                            <span class="ml-1.5 rounded-full bg-brand-100 px-2 py-0.5 text-xs font-medium text-brand-800" i18n="accord avec « fournisseur »|Fournisseur principal de l'article">Principal</span>
                          }
                        </td>
                        <td class="font-mono text-xs">{{ a.reference ?? "-" }}</td>
                        <td class="text-right tabular-nums">{{ enEuros(a.prixAchat) | currency: "EUR" : "symbol" : "1.2-4" }} / {{ a.unite }}</td>
                        <td class="text-right tabular-nums">{{ enEuros(a.prixNet) | currency: "EUR" : "symbol" : "1.2-4" }}</td>
                        <td>{{ a.datePrix ? (a.datePrix | dateApp: "moyenne") : "-" }}</td>
                      </tr>
                    }
                  </tbody>
                </table>
              </div>
            } @else {
              <p class="card p-5 text-sm text-zinc-500" i18n>Aucun article. Les prix d'un fournisseur se saisissent dans la fiche de chaque article.</p>
            }
          </div>
        }
        @case ("compte") {
          <div role="tabpanel" id="panneau-compte" aria-labelledby="onglet-compte">
            <app-compte-fournisseur [fournisseurId]="f.id" />
          </div>
        }
        @case ("historique") {
          <div role="tabpanel" id="panneau-historique" aria-labelledby="onglet-historique" class="card p-6">
            <app-historique-audit entite="fournisseur" [id]="f.id" [version]="version()" />
          </div>
        }
      }
    }
  `,
})
export class FicheFournisseurComponent {
  private readonly route = inject(ActivatedRoute);
  private readonly service = inject(FournisseursService);
  private readonly confirmation = inject(ConfirmationService);
  private readonly notifications = inject(NotificationService);

  protected readonly id = toSignal(this.route.paramMap.pipe(map((p) => Number(p.get("id")))), { requireSync: true });
  protected readonly fiche = signal<FournisseurDetail | null>(null);
  protected readonly nomLangue = (code: Langue) => infoLangue(code).nom;
  protected readonly nomPays = nomPays;
  protected readonly erreur = signal<string | null>(null);
  protected readonly onglet = signal("informations");
  protected readonly version = signal(0);
  protected readonly initiales = initiales;
  protected readonly ibanLisible = ibanLisible;
  protected readonly enEuros = enEuros;
  protected readonly couleurAvatar = "bg-amber-100 text-amber-800";
  protected readonly tvaFrancaise = $localize`:Catégorie comptable par défaut:TVA française`;
  private readonly catalogue = inject(CatalogueService);
  protected readonly articles = signal<ArticleDuFournisseur[]>([]);
  private readonly cataloguesFournisseurs = inject(CataloguesFournisseursService);
  protected readonly catalogues = computed(() => this.cataloguesFournisseurs.catalogues().filter((c) => c.fournisseurId === this.id()));

  protected readonly onglets = computed<Onglet[]>(() => {
    const f = this.fiche();
    if (!f) return [];
    return [
      { id: "informations", libelle: $localize`:Onglet d'une fiche:Informations` },
      { id: "adresses", libelle: $localize`:Onglet d'une fiche:Adresses`, nombre: (f.adresse ? 1 : 0) + f.autresAdresses.length },
      { id: "contacts", libelle: $localize`:Onglet d'une fiche:Contacts`, nombre: f.contacts.length },
      { id: "articles", libelle: $localize`:Onglet d'une fiche:Articles`, nombre: this.articles().length },
      { id: "compte", libelle: $localize`:Onglet d'une fiche fournisseur, son compte:Compte` },
      { id: "historique", libelle: $localize`:Onglet d'une fiche:Historique` },
    ];
  });
  protected readonly sousTitre = computed(() => {
    const f = this.fiche();
    return [f?.formeJuridique ? libelleFormeJuridique(f.formeJuridique) : null, f?.adresse?.ville].filter(Boolean).join(" · ") || null;
  });
  protected readonly enlevement = computed(() => this.fiche()?.autresAdresses.filter((a) => a.type === "enlevement") ?? []);
  protected readonly autres = computed(() => this.fiche()?.autresAdresses.filter((a) => a.type === "autre") ?? []);

  constructor() {
    effect(() => {
      void this.charger(this.id());
    });
  }

  private async charger(id: number): Promise<void> {
    try {
      const [fiche, articles] = await Promise.all([this.service.lire(id), this.catalogue.listerArticlesFournisseur(id), this.cataloguesFournisseurs.charger()]);
      this.articles.set(articles);
      this.fiche.set(fiche);
      this.erreur.set(null);
    } catch (e) {
      this.fiche.set(null);
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected async archiver(): Promise<void> {
    const f = this.fiche();
    if (!f) return;
    const ok = await this.confirmation.confirmer({
      titre: $localize`Archiver ce fournisseur ?`,
      message: $localize`« ${f.raisonSociale}:nom: » n'apparaîtra plus dans la liste. Ses informations sont conservées.`,
      libelleConfirmer: $localize`:Bouton:Archiver`,
    });
    if (ok) await this.changerArchive(() => this.service.archiver(f.id), $localize`:accord avec « fournisseur »|Fournisseur archivé:« ${f.raisonSociale}:nom: » a été archivé.`);
  }

  protected async restaurer(): Promise<void> {
    const f = this.fiche();
    if (f) await this.changerArchive(() => this.service.restaurer(f.id), $localize`:accord avec « fournisseur »|Fournisseur restauré:« ${f.raisonSociale}:nom: » est de nouveau actif.`);
  }

  private async changerArchive(action: () => Promise<void>, message: string): Promise<void> {
    try {
      await action();
      await this.charger(this.id());
      this.version.update((v) => v + 1);
      this.notifications.succes(message);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
