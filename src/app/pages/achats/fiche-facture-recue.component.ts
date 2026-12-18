import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { FormsModule } from "@angular/forms";
import { DomSanitizer, SafeResourceUrl } from "@angular/platform-browser";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";
import { map } from "rxjs";

import { DECIMALES, depuisUnites, euros } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { choisirFichierAEnregistrer } from "../../core/dialogues";
import { ImpressionService } from "../../core/impression/impression.service";
import { PdpService } from "../../core/pdp/pdp.service";
import {
  ActionRecue,
  FactureRecue,
  FichierRecu,
  INFO_ETAT_RECUE,
  MOTIFS_REPONSE,
  ReponseRecue,
  TEXTES_REPONSE,
} from "../../core/pdp/reception.model";
import { IconComponent } from "../../shared/icon.component";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { NotificationService } from "../../shared/ui/notifications";
import { localeCourante } from "../../core/i18n/langue";
import { DateAppPipe } from "../../core/i18n/dates";

/**
 * Fiche d'une facture reçue par la plateforme (étape 7E) : le rendu PDF et les données lues,
 * « Créer le fournisseur », « Enregistrer la facture d'achat », et les réponses au fournisseur
 * (approuvée, en litige, refusée, paiement transmis), envoyées sur un clic.
 */
@Component({
  selector: "app-fiche-facture-recue",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, FormsModule, RouterLink, IconComponent],
  template: `
    @if (erreur(); as message) {
      <div class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-4 text-sm text-amber-900" role="alert">{{ message }}</div>
    }
    @if (f(); as f) {
      <div class="mb-6 flex flex-wrap items-start justify-between gap-4">
        <div>
          <p class="text-sm text-zinc-500"><a routerLink="/factures-recues" class="hover:underline" i18n>Factures reçues</a></p>
          <h1 class="text-2xl font-semibold tracking-tight text-zinc-900">
            @if (f.avoir) {
              <ng-container i18n="avoir (document)|Titre, avoir reçu et son numéro">Avoir <span class="font-mono" data-recue="numero">{{ f.numero // i18n(ph="numero") }}</span></ng-container>
            } @else {
              <ng-container i18n="Titre, facture reçue et son numéro">Facture <span class="font-mono" data-recue="numero">{{ f.numero // i18n(ph="numero") }}</span></ng-container>
            }
            <span class="ml-2 inline-flex rounded-full px-2 py-0.5 align-middle text-xs font-medium ring-1 ring-inset" [class]="etat(f).badge" data-recue="etat">{{ etat(f).libelle }}</span>
          </h1>
          <p class="mt-1 text-sm text-zinc-500">
            <ng-container i18n="Fournisseur, date et total d'une facture reçue"
              >{{ f.fournisseurNom // i18n(ph="fournisseur") }} · {{ f.dateEmission | dateApp: "longue" // i18n(ph="date") }} · {{ montant(f.totalTtc) // i18n(ph="montant") }} TTC</ng-container
            >
          </p>
        </div>
        <div class="flex flex-wrap gap-2">
          @if (a("creer_fournisseur")) {
            <a [routerLink]="['/fournisseurs/nouveau']" [queryParams]="{ factureRecue: f.id }" class="btn btn-primary" data-action="creer-fournisseur">
              <app-icon name="user" class="size-4" />
              <ng-container i18n>Créer le fournisseur</ng-container>
            </a>
          }
          @if (a("enregistrer")) {
            <button type="button" class="btn btn-primary" data-action="enregistrer-recue" [disabled]="envoi()" (click)="enregistrer()">
              <app-icon name="file-check" class="size-4" />
              @if (f.avoir) {
                <ng-container i18n>Enregistrer l'avoir d'achat</ng-container>
              } @else {
                <ng-container i18n>Enregistrer la facture d'achat</ng-container>
              }
            </button>
          }
          @if (f.documentAchatId) {
            <a [routerLink]="[routeDocument(f), f.documentAchatId]" class="btn btn-secondary" data-action="voir-facture-achat">
              <app-icon name="file-text" class="size-4" />
              {{ f.documentNumero ?? brouillon }}
            </a>
          }
          @for (r of reponses(f); track r) {
            <button type="button" class="btn btn-secondary" [attr.data-action]="'reponse-' + r" [disabled]="envoi()" (click)="ouvrirReponse(r)">
              {{ textes[r].bouton }}
            </button>
          }
        </div>
      </div>

      @if (f.etat === "refusee") {
        <p class="mb-4 rounded-lg border border-rose-200 bg-rose-50 p-3 text-sm text-rose-900" data-recue="refusee" i18n>
          Facture refusée : le refus est définitif. Le fournisseur doit émettre un avoir ; elle ne s'enregistre pas en facture d'achat.
        </p>
      }
      @if (!f.fournisseurId && f.etat !== "refusee") {
        <p class="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-3 text-sm text-amber-900" data-recue="fournisseur-inconnu" i18n>
          Ce fournisseur n'est pas encore dans anvaya (SIREN {{ f.fournisseurSiren ?? nonIndique // i18n(ph="siren") }}) : créez-le, sa fiche est préremplie d'après la facture.
        </p>
      }

      <div class="grid gap-6 lg:grid-cols-2">
        <section class="space-y-2">
          @if (urlPdf(); as u) {
            <iframe [src]="u" class="block h-[75vh] w-full rounded border border-zinc-200 bg-white" title="Facture reçue" i18n-title data-recue="apercu"></iframe>
          } @else {
            <p class="rounded-lg border border-zinc-200 bg-zinc-50 p-4 text-sm text-zinc-600" i18n>Pas de rendu PDF pour cette facture : enregistrez le fichier d'origine ci-dessous.</p>
          }
          <p class="text-xs text-zinc-500">
            <ng-container i18n>Fichiers reçus :</ng-container>
            @for (x of f.fichiers; track x.id) {
              <button type="button" class="ml-1 text-brand-700 hover:underline" data-action="enregistrer-fichier-recu" [attr.data-fichier-recu]="x.format" (click)="enregistrerFichier(x)">
                @if (x.format === "original") {
                  <ng-container i18n="Fichier reçu de la plateforme, avec son nom">Fichier d'origine ({{ x.nomFichier // i18n(ph="fichier") }})</ng-container>
                } @else {
                  <ng-container i18n="Fichier reçu de la plateforme, avec son nom">Rendu PDF ({{ x.nomFichier // i18n(ph="fichier") }})</ng-container>
                }
              </button>
            }
          </p>
        </section>

        <div class="space-y-6 text-sm">
          <section class="rounded-xl border border-zinc-200 bg-white p-5">
            <h2 class="mb-3 font-medium text-zinc-900" i18n>Fournisseur</h2>
            <dl class="grid grid-cols-[10rem_1fr] gap-x-4 gap-y-1.5 text-zinc-600">
              <dt i18n>Nom</dt>
              <dd class="text-zinc-900">{{ f.fournisseurNom }}</dd>
              @if (f.fournisseurId) {
                <dt i18n="Fiche du fournisseur dans anvaya">Dans anvaya</dt>
                <dd>
                  <a [routerLink]="['/fournisseurs', f.fournisseurId]" class="font-medium text-brand-700 hover:underline" data-recue="fournisseur">
                    {{ f.fournisseurRaisonSociale }} ({{ f.fournisseurCode }})
                  </a>
                </dd>
              }
              <dt i18n>SIREN</dt>
              <dd class="font-mono">{{ f.fournisseurSiren ?? "-" }}</dd>
              @if (f.fournisseurTva) {
                <dt i18n>N° de TVA</dt>
                <dd class="font-mono">{{ f.fournisseurTva }}</dd>
              }
              @if (f.fournisseurAdresse) {
                <dt i18n>Adresse</dt>
                <dd>{{ f.fournisseurAdresse }}</dd>
              }
              @if (f.iban) {
                <dt i18n>IBAN</dt>
                <dd class="font-mono">{{ f.iban }}</dd>
              }
            </dl>
          </section>

          <section class="rounded-xl border border-zinc-200 bg-white p-5">
            @if (f.avoir) {
              <h2 class="mb-3 font-medium text-zinc-900" i18n="avoir (document)|Titre de section">Avoir</h2>
            } @else {
              <h2 class="mb-3 font-medium text-zinc-900" i18n="Titre de section">Facture</h2>
            }
            <dl class="grid grid-cols-[10rem_1fr] gap-x-4 gap-y-1.5 text-zinc-600">
              <dt i18n>Numéro</dt>
              <dd class="font-mono text-zinc-900">{{ f.numero }}</dd>
              <dt i18n>Date</dt>
              <dd>{{ f.dateEmission | dateApp: "longue" }}</dd>
              @if (f.dateEcheance) {
                <dt i18n="échéance (date)|">Échéance</dt>
                <dd class="font-medium text-zinc-900">{{ f.dateEcheance | dateApp: "longue" }}</dd>
              }
              @if (f.conditionsPaiement) {
                <dt i18n="Conditions de paiement">Conditions</dt>
                <dd>{{ f.conditionsPaiement }}</dd>
              }
              @if (f.referenceCommande) {
                <dt i18n="Notre commande citée par le fournisseur">Votre commande</dt>
                <dd>
                  @if (f.commandeId) {
                    <a [routerLink]="['/commandes-fournisseurs', f.commandeId]" class="font-mono text-brand-700 hover:underline" data-recue="commande">{{ f.commandeNumero }}</a>
                  } @else {
                    <span class="font-mono">{{ f.referenceCommande }}</span><span class="ml-1 text-xs text-zinc-500" i18n="accord avec « commande »|Commande citée introuvable">(pas retrouvée)</span>
                  }
                </dd>
              }
              <dt i18n>Total HT</dt>
              <dd class="tabular-nums">{{ montant(f.totalHt) }}</dd>
              <dt i18n="Total de la TVA">TVA</dt>
              <dd class="tabular-nums">{{ montant(f.totalTva) }}</dd>
              <dt i18n>Total TTC</dt>
              <dd class="font-medium text-zinc-900 tabular-nums" data-recue="total">{{ montant(f.totalTtc) }}</dd>
              @if (f.aPayer !== f.totalTtc) {
                <dt i18n>Net à payer</dt>
                <dd class="tabular-nums">{{ montant(f.aPayer) }}</dd>
              }
              @if (f.devise !== "EUR") {
                <dt i18n>Devise</dt>
                <dd>{{ f.devise }}</dd>
              }
            </dl>
            @for (n of f.notes; track $index) {
              <p class="mt-2 text-xs text-zinc-500">{{ n }}</p>
            }
          </section>

          @if (f.lignes.length) {
            <section class="overflow-x-auto rounded-xl border border-zinc-200 bg-white">
              <table class="w-full text-left text-sm" data-recue="lignes">
                <thead class="bg-zinc-50 text-xs text-zinc-500">
                  <tr>
                    <th class="px-3 py-2 font-medium" i18n="Colonne">Désignation</th>
                    <th class="px-3 py-2 text-right font-medium" i18n="Colonne">Quantité</th>
                    <th class="px-3 py-2 text-right font-medium" i18n="Colonne">Prix net</th>
                    <th class="px-3 py-2 text-right font-medium" i18n="Colonne">TVA</th>
                    <th class="px-3 py-2 text-right font-medium" i18n="Colonne">Total HT</th>
                  </tr>
                </thead>
                <tbody class="divide-y divide-zinc-100">
                  @for (l of f.lignes; track $index) {
                    <tr>
                      <td class="px-3 py-2">
                        {{ l.designation }}
                        @if (l.reference) {
                          <span class="ml-1 font-mono text-xs text-zinc-500">{{ l.reference }}</span>
                        }
                      </td>
                      <td class="px-3 py-2 text-right tabular-nums">{{ quantite(l.quantite) }}</td>
                      <td class="px-3 py-2 text-right tabular-nums">{{ l.prixUnitaire === null ? "" : prix(l.prixUnitaire) }}</td>
                      <td class="px-3 py-2 text-right tabular-nums">{{ taux(l.tauxTva) }}</td>
                      <td class="px-3 py-2 text-right tabular-nums">{{ montant(l.totalHt) }}</td>
                    </tr>
                  }
                </tbody>
              </table>
            </section>
          }

          @if (f.tva.length) {
            <section class="rounded-xl border border-zinc-200 bg-white p-5">
              <h2 class="mb-2 font-medium text-zinc-900" i18n="Titre de section">TVA</h2>
              <ul class="space-y-1 text-zinc-600">
                @for (t of f.tva; track $index) {
                  <li class="tabular-nums">
                    <ng-container i18n="Ligne de TVA d'une facture reçue, taux et catégorie"
                      >{{ tauxEtCategorie(t) // i18n(ph="taux") }} : base {{ montant(t.baseHt) // i18n(ph="base") }}, TVA {{ montant(t.tva) // i18n(ph="tva") }}</ng-container
                    >
                    @if (t.motifExoneration) {
                      <span class="text-xs text-zinc-500">· {{ t.motifExoneration }}</span>
                    }
                  </li>
                }
              </ul>
            </section>
          }

          <section class="rounded-xl border border-zinc-200 bg-white p-5" data-recue="historique">
            <h2 class="mb-2 font-medium text-zinc-900" i18n>Historique sur la plateforme</h2>
            @if (f.evenements.length) {
              <ol class="space-y-2">
                @for (e of evenementsRecents(f); track e.id) {
                  <li>
                    <p><span class="font-medium text-zinc-900">{{ e.libelle }}</span><span class="ml-2 text-xs text-zinc-500">{{ e.date | dateApp: "moyenneHeure" }} · {{ e.code }}</span></p>
                    @if (e.motif) {
                      <p class="text-xs text-zinc-600" i18n="Motif d'un statut de la plateforme">Motif : {{ libelleMotif(e.motif) // i18n(ph="motif") }}</p>
                    }
                    @for (n of e.notes; track $index) {
                      <p class="text-xs text-zinc-600" i18n="Note citée, entre guillemets">« {{ n // i18n(ph="note") }} »</p>
                    }
                  </li>
                }
              </ol>
            } @else {
              <p class="text-zinc-500" i18n>Aucun statut reçu.</p>
            }
          </section>
        </div>
      </div>

      @if (reponse(); as r) {
        <dialog
          open
          class="fixed inset-0 z-40 m-auto w-[min(560px,95vw)] rounded-xl border border-zinc-200 p-0 shadow-2xl"
          aria-labelledby="reponse-titre"
          data-recue="reponse"
          (keydown.escape)="reponse.set(null)"
        >
          <header class="flex items-center gap-3 border-b border-zinc-200 px-5 py-4">
            <h2 id="reponse-titre" class="font-medium text-zinc-900">{{ textes[r].titre(f.numero) }}</h2>
            <button type="button" class="btn-icon ml-auto p-2" aria-label="Fermer" i18n-aria-label (click)="reponse.set(null)">
              <app-icon name="x" class="size-5" />
            </button>
          </header>
          <div class="space-y-4 p-5 text-sm">
            @switch (r) {
              @case ("approuvee") {
                <p class="text-zinc-600" i18n>{{ f.fournisseurNom // i18n(ph="fournisseur") }} sera informé par la plateforme que vous approuvez cette facture.</p>
              }
              @case ("paiement_transmis") {
                <p class="text-zinc-600" i18n>{{ f.fournisseurNom // i18n(ph="fournisseur") }} sera informé par la plateforme que vous avez payé cette facture ({{ montant(f.totalTtc) // i18n(ph="montant") }}).</p>
              }
              @case ("refusee") {
                <p class="text-zinc-600" i18n>Un refus est définitif : le fournisseur devra émettre un avoir. Pour une erreur qui se corrige, préférez « Mettre en litige ».</p>
              }
            }
            @if (textes[r].motif) {
              <label class="block">
                <span class="label" i18n="Motif d'une réponse au fournisseur">Motif</span>
                <select class="input" name="motif" [(ngModel)]="motif" data-recue="motif">
                  <option value="" i18n="Liste déroulante sans choix">Choisir…</option>
                  @for (m of motifs; track m.code) {
                    <option [value]="m.code">{{ m.libelle }}</option>
                  }
                </select>
              </label>
            }
            <label class="block">
              @if (textes[r].motif) {
                <span class="label" i18n>Commentaire pour le fournisseur</span>
              } @else {
                <span class="label" i18n>Commentaire (facultatif)</span>
              }
              <textarea class="input min-h-24" name="commentaire" [(ngModel)]="commentaire" data-recue="commentaire"></textarea>
            </label>
            @if (erreurReponse(); as m) {
              <p class="text-sm text-rose-700" role="alert">{{ m }}</p>
            }
          </div>
          <footer class="flex justify-end gap-2 border-t border-zinc-200 px-5 py-3">
            <button type="button" class="btn btn-secondary" (click)="reponse.set(null)" i18n="bouton annuler|Ferme le dialogue sans rien faire">Annuler</button>
            <button type="button" class="btn" [class]="r === 'refusee' ? 'btn bg-rose-600 text-white hover:bg-rose-500' : 'btn btn-primary'" data-action="envoyer-reponse" [disabled]="envoi()" (click)="repondre(r)">
              <app-icon name="send" class="size-4" />
              <ng-container i18n>Envoyer au fournisseur</ng-container>
            </button>
          </footer>
        </dialog>
      }
    }
  `,
})
export class FicheFactureRecueComponent {
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  private readonly pdp = inject(PdpService);
  private readonly impression = inject(ImpressionService);
  private readonly sanitizer = inject(DomSanitizer);
  private readonly notifications = inject(NotificationService);
  private readonly confirmation = inject(ConfirmationService);

  protected readonly id = toSignal(this.route.paramMap.pipe(map((p) => Number(p.get("id")))), { requireSync: true });
  protected readonly f = signal<FactureRecue | null>(null);
  protected readonly urlPdf = signal<SafeResourceUrl | null>(null);
  protected readonly erreur = signal<string | null>(null);
  protected readonly envoi = signal(false);
  protected readonly reponse = signal<ReponseRecue | null>(null);
  protected readonly erreurReponse = signal<string | null>(null);
  protected motif = "";
  protected commentaire = "";
  protected readonly textes = TEXTES_REPONSE;
  protected readonly motifs = MOTIFS_REPONSE;

  protected readonly a = (action: ActionRecue) => this.f()?.actions.includes(action) ?? false;
  protected readonly etat = (f: FactureRecue) => INFO_ETAT_RECUE[f.etat];
  protected readonly montant = (c: number) => new Intl.NumberFormat(localeCourante(), { style: "currency", currency: "EUR" }).format(euros(c));
  protected readonly quantite = (q: number) => depuisUnites(q, DECIMALES.quantite);
  protected readonly prix = (p: number) => new Intl.NumberFormat(localeCourante(), { style: "currency", currency: "EUR", minimumFractionDigits: 2, maximumFractionDigits: 4 }).format(p / 10_000);
  protected readonly taux = (t: number) => `${depuisUnites(t, DECIMALES.pourcentage)} %`;
  /** Taux et, hors catégorie standard (S), sa catégorie de TVA : « 0 % (AE) ». */
  protected readonly tauxEtCategorie = (t: { taux: number; categorie: string | null }) =>
    t.categorie && t.categorie !== "S" ? `${this.taux(t.taux)} (${t.categorie})` : this.taux(t.taux);
  protected readonly brouillon = $localize`:État d'un document:Brouillon`;
  protected readonly nonIndique = $localize`:accord avec « SIREN »|SIREN absent de la facture:non indiqué`;
  protected readonly routeDocument = (f: FactureRecue) => (f.avoir ? "/avoirs-fournisseurs" : "/factures-fournisseurs");
  protected readonly evenementsRecents = (f: FactureRecue) => [...f.evenements].reverse();
  protected readonly libelleMotif = (code: string) => MOTIFS_REPONSE.find((m) => m.code === code)?.libelle ?? code;
  /** Les réponses possibles, dans l'ordre des boutons. */
  protected readonly reponses = (f: FactureRecue): ReponseRecue[] => {
    const ordre: [ActionRecue, ReponseRecue][] = [
      ["approuver", "approuvee"],
      ["paiement_transmis", "paiement_transmis"],
      ["mettre_en_litige", "en_litige"],
      ["refuser", "refusee"],
    ];
    return ordre.filter(([a]) => f.actions.includes(a)).map(([, r]) => r);
  };

  constructor() {
    void this.charger();
  }

  private async charger(): Promise<void> {
    try {
      this.afficher(await this.pdp.lireRecue(this.id()));
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  private afficher(f: FactureRecue): void {
    const pdfAvant = this.f()?.pdfId;
    this.f.set(f);
    if (f.pdfId !== pdfAvant) void this.afficherPdf(f.pdfId);
  }

  private async afficherPdf(id: number | null): Promise<void> {
    if (id === null) {
      this.urlPdf.set(null);
      return;
    }
    try {
      const a = await this.pdp.apercuFichierRecu(id);
      this.urlPdf.set(this.sanitizer.bypassSecurityTrustResourceUrl(this.impression.urlApercu(a.jeton)));
    } catch {
      this.urlPdf.set(null);
    }
  }

  protected async enregistrerFichier(x: FichierRecu): Promise<void> {
    const extension = x.nomFichier.split(".").pop() ?? "xml";
    const chemin = await choisirFichierAEnregistrer({
      titre: $localize`Enregistrer le fichier reçu`,
      nomParDefaut: x.nomFichier,
      filtres: [{ name: extension.toUpperCase(), extensions: [extension] }],
    });
    if (!chemin) return;
    try {
      await this.pdp.enregistrerFichierRecu(x.id, chemin);
      this.notifications.succes($localize`Fichier enregistré.`);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  /** La facture (ou l'avoir) d'achat en brouillon, à vérifier puis enregistrer. */
  protected async enregistrer(): Promise<void> {
    const f = this.f();
    if (!f) return;
    this.envoi.set(true);
    try {
      const d = await this.pdp.enregistrerRecue(f.id);
      this.notifications.succes(
        f.avoir
          ? $localize`Avoir d'achat préparé : vérifiez-le puis enregistrez-le.`
          : $localize`Facture d'achat préparée : vérifiez-la puis enregistrez-la.`,
      );
      await this.router.navigate([this.routeDocument(f), d.id, "modifier"]);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  protected ouvrirReponse(r: ReponseRecue): void {
    this.motif = "";
    this.commentaire = "";
    this.erreurReponse.set(null);
    this.reponse.set(r);
  }

  protected async repondre(r: ReponseRecue): Promise<void> {
    const f = this.f();
    if (!f) return;
    if (TEXTES_REPONSE[r].motif && !this.motif) {
      this.erreurReponse.set($localize`Choisissez le motif.`);
      return;
    }
    if (TEXTES_REPONSE[r].motif && !this.commentaire.trim()) {
      this.erreurReponse.set($localize`Expliquez en quelques mots au fournisseur ce qui ne va pas.`);
      return;
    }
    if (r === "refusee") {
      const ok = await this.confirmation.confirmer({
        titre: $localize`Refuser définitivement ?`,
        message: $localize`Le refus de la facture ${f.numero}:numero: ne pourra pas être annulé.`,
        libelleConfirmer: $localize`:Refus d'une facture reçue:Refuser`,
        danger: true,
      });
      if (!ok) return;
    }
    this.envoi.set(true);
    try {
      const apres = await this.pdp.repondreRecue(f.id, { reponse: r, motif: this.motif || null, commentaire: this.commentaire.trim() || null });
      this.reponse.set(null);
      this.afficher(apres);
      this.notifications.succes(TEXTES_REPONSE[r].succes);
    } catch (e) {
      this.erreurReponse.set(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }
}
