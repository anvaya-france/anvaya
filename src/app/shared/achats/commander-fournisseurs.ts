import { ChangeDetectionStrategy, Component, OnInit, inject, input, output, signal } from "@angular/core";
import { FormsModule } from "@angular/forms";

import { DocumentAchatResume, LieuLivraison, LigneACommander, PropositionCommandes, arrondirAuConditionnement } from "../../core/achats/achats.model";
import { AchatsService } from "../../core/achats/achats.service";
import { DECIMALES, depuisUnites, versUnites } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import { FournisseursService } from "../../core/fournisseurs/fournisseurs.service";
import { IconComponent } from "../icon.component";
import { NotificationService } from "../ui/notifications";
import { formaterEuros } from "../../core/i18n/nombres";
import { selonNombre } from "../../core/i18n/pluriel";

/** Une ligne à commander, telle que l'utilisateur la règle. */
interface Choix {
  ligne: LigneACommander;
  coche: boolean;
  fournisseurId: number | null;
  quantite: string;
}

/**
 * « Commander aux fournisseurs » (phase 7A) sur un devis accepté ou une commande client en cours :
 * les fournitures à commander (composants des ouvrages compris), le fournisseur principal proposé,
 * la quantité arrondie à son conditionnement ; une commande en brouillon par fournisseur.
 */
@Component({
  selector: "app-commander-fournisseurs",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [FormsModule, IconComponent],
  template: `
    <dialog
      open
      class="fixed inset-0 z-40 m-auto w-[min(980px,96vw)] rounded-xl border border-zinc-200 p-0 shadow-2xl"
      aria-labelledby="commander-titre"
      data-commander
      (keydown.escape)="fermer.emit()"
    >
      <header class="flex items-center gap-3 border-b border-zinc-200 px-5 py-4">
        <app-icon name="truck" class="size-5 text-zinc-500" />
        <h2 id="commander-titre" class="font-medium text-zinc-900" i18n>Commander aux fournisseurs</h2>
        <button type="button" class="btn-icon ml-auto p-2" aria-label="Fermer" i18n-aria-label (click)="fermer.emit()">
          <app-icon name="x" class="size-5" />
        </button>
      </header>
      <div class="max-h-[70vh] space-y-4 overflow-auto p-5 text-sm">
        @if (erreur(); as message) {
          <p class="rounded-lg border border-rose-200 bg-rose-50 p-3 text-rose-800" role="alert">{{ message }}</p>
        }
        @if (proposition(); as p) {
          @for (a of p.avertissements; track a) {
            <p class="rounded-lg border border-amber-200 bg-amber-50 p-3 text-amber-900" data-commander="avertissement">{{ a }}</p>
          }
          @if (choix().length) {
            <table class="w-full" data-commander="lignes">
              <thead class="text-left text-xs text-zinc-500">
                <tr>
                  <th class="py-1 pr-2"></th>
                  <th class="py-1 pr-2" i18n="Colonne">Article</th>
                  <th class="py-1 pr-2 text-right" i18n="Colonne, quantité vendue">Vendu</th>
                  <th class="py-1 pr-2 text-right" i18n="Colonne, quantité déjà commandée">Déjà commandé</th>
                  <th class="py-1 pr-2" i18n="Colonne">Fournisseur</th>
                  <th class="py-1 text-right" i18n="Colonne, quantité à commander">À commander</th>
                </tr>
              </thead>
              <tbody class="divide-y divide-zinc-100">
                @for (c of choix(); track $index) {
                  <tr [attr.data-ligne-commande]="c.ligne.code">
                    <td class="py-2 pr-2"><input type="checkbox" [(ngModel)]="c.coche" [name]="'coche' + $index" [attr.aria-label]="aria.commander(c.ligne.designation)" /></td>
                    <td class="py-2 pr-2">
                      <span class="font-mono text-xs text-zinc-500">{{ c.ligne.code }}</span> {{ c.ligne.designation }}
                      @if (c.ligne.ouvrage) {
                        <p class="text-xs text-zinc-500" i18n="Ouvrage dont l'article est un composant">pour {{ c.ligne.ouvrage // i18n(ph="ouvrage") }}</p>
                      }
                    </td>
                    <td class="py-2 pr-2 text-right tabular-nums">{{ qte(c.ligne.quantiteVendue) }} {{ c.ligne.unite }}</td>
                    <td class="py-2 pr-2 text-right tabular-nums">{{ c.ligne.quantiteCommandee ? qte(c.ligne.quantiteCommandee) : "" }}</td>
                    <td class="py-2 pr-2">
                      <select class="input" [(ngModel)]="c.fournisseurId" [name]="'fournisseur' + $index" (ngModelChange)="fournisseurChange(c)" data-commander="fournisseur">
                        <option [ngValue]="null" disabled i18n="Liste déroulante sans choix">Choisir…</option>
                        @for (f of c.ligne.fournisseurs; track f.fournisseurId) {
                          <option [ngValue]="f.fournisseurId">{{ libelleFournisseur(f) }}</option>
                        }
                        @if (autres(c).length) {
                          <optgroup label="Autres fournisseurs" i18n-label>
                            @for (f of autres(c); track f.id) {
                              <option [ngValue]="f.id">{{ f.raisonSociale }}</option>
                            }
                          </optgroup>
                        }
                      </select>
                    </td>
                    <td class="py-2 text-right">
                      <input class="input w-24 text-right" [(ngModel)]="c.quantite" [name]="'quantite' + $index" [attr.aria-label]="aria.quantite(c.ligne.designation)" />
                    </td>
                  </tr>
                }
              </tbody>
            </table>
            <fieldset class="flex flex-wrap items-center gap-4">
              <legend class="label" i18n>Livraison</legend>
              <label class="flex items-center gap-2"><input type="radio" name="lieu" value="entreprise" [(ngModel)]="lieu" /> <ng-container i18n="Lieu de livraison">À l'entreprise</ng-container></label>
              @if (p.adresseChantier) {
                <label class="flex items-center gap-2" [title]="p.adresseChantier"><input type="radio" name="lieu" value="chantier" [(ngModel)]="lieu" data-commander="chantier" /> <ng-container i18n="Lieu de livraison">Sur le chantier du client</ng-container></label>
              }
              <label class="flex items-center gap-2">
                <ng-container i18n="accord avec « livraison »|Date de livraison souhaitée">Souhaitée le</ng-container>
                <input type="date" class="input w-auto" name="dateLivraison" [(ngModel)]="dateLivraison" />
              </label>
            </fieldset>
          }
        } @else if (!erreur()) {
          <p class="text-zinc-500" i18n>Recherche des fournitures à commander…</p>
        }
      </div>
      <footer class="flex flex-wrap items-center justify-end gap-2 border-t border-zinc-200 px-5 py-3">
        <p class="mr-auto text-xs text-zinc-500">{{ resume() }}</p>
        <button type="button" class="btn btn-secondary" (click)="fermer.emit()" i18n="Bouton qui ferme le dialogue">Fermer</button>
        <button type="button" class="btn btn-primary" data-commander="creer" [disabled]="envoi() || !nombreCommandes()" (click)="creer()">
          <ng-container i18n="Bouton qui crée les commandes fournisseurs"
            >{nombreCommandes(), plural, one {Créer la commande} other {Créer les {{ nombreCommandes() // i18n(ph="nombre") }} commandes}}</ng-container
          >
        </button>
      </footer>
    </dialog>
  `,
})
export class CommanderFournisseursComponent implements OnInit {
  private readonly service = inject(AchatsService);
  private readonly fournisseurs = inject(FournisseursService);
  private readonly notifications = inject(NotificationService);

  readonly documentVenteId = input.required<number>();
  readonly fermer = output<void>();
  readonly commandees = output<DocumentAchatResume[]>();

  protected readonly proposition = signal<PropositionCommandes | null>(null);
  protected readonly choix = signal<Choix[]>([]);
  protected readonly erreur = signal<string | null>(null);
  protected readonly envoi = signal(false);
  protected lieu: LieuLivraison = "entreprise";
  protected dateLivraison = "";

  protected readonly qte = (q: number) => depuisUnites(q, DECIMALES.quantite);
  /** Prix net (1/10 000 €). */
  protected readonly prix = (p: number) => formaterEuros(p / 10_000, { minimumFractionDigits: 2, maximumFractionDigits: 4 });
  /** Un fournisseur proposé : son nom, son prix net, « (principal) ». */
  protected readonly libelleFournisseur = (f: { nom: string; prixNet: number; principal: boolean }) =>
    f.principal
      ? $localize`:Fournisseur proposé, son prix net, fournisseur principal de l'article:${f.nom}:fournisseur: - ${this.prix(f.prixNet)}:prix: (principal)`
      : $localize`:Fournisseur proposé et son prix net:${f.nom}:fournisseur: - ${this.prix(f.prixNet)}:prix:`;
  /** Libellés accessibles d'une ligne (`designation` : l'article). */
  protected readonly aria = {
    commander: (designation: string) => $localize`:Case à cocher d'un article à commander:Commander ${designation}:designation:`,
    quantite: (designation: string) => $localize`:Quantité à commander d'un article:Quantité ${designation}:designation:`,
  };

  /** Recalculés à chaque changement de case, de fournisseur ou de quantité (événements du dialogue). */
  protected nombreCommandes(): number {
    return new Set(this.choix().filter((c) => c.coche && c.fournisseurId !== null).map((c) => c.fournisseurId)).size;
  }

  protected resume(): string {
    const n = this.nombreCommandes();
    if (!n) return "";
    return selonNombre(n, {
      one: $localize`${n}:nombre: fournisseur : une commande en brouillon chacun, à vérifier puis envoyer.`,
      other: $localize`${n}:nombre: fournisseurs : une commande en brouillon chacun, à vérifier puis envoyer.`,
    });
  }

  ngOnInit(): void {
    void this.charger();
  }

  private async charger(): Promise<void> {
    try {
      await this.fournisseurs.charger(false);
      const p = await this.service.proposerCommandes(this.documentVenteId());
      this.proposition.set(p);
      this.choix.set(
        p.lignes.map((ligne) => ({ ligne, coche: ligne.fournisseurId !== null, fournisseurId: ligne.fournisseurId, quantite: this.qte(ligne.quantiteProposee) })),
      );
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    }
  }

  /** Fournisseurs qui ne vendent pas encore cet article (prix à saisir sur la commande). */
  protected autres(c: Choix) {
    const connus = new Set(c.ligne.fournisseurs.map((f) => f.fournisseurId));
    return this.fournisseurs.fournisseurs().filter((f) => !f.archive && !connus.has(f.id));
  }

  /** Nouveau fournisseur : la quantité suit son conditionnement. */
  protected fournisseurChange(c: Choix): void {
    const f = c.ligne.fournisseurs.find((x) => x.fournisseurId === c.fournisseurId);
    const reste = Math.max(c.ligne.quantiteVendue - c.ligne.quantiteCommandee, 0);
    c.quantite = this.qte(arrondirAuConditionnement(reste, f?.conditionnement ?? null));
    c.coche = true;
  }

  protected async creer(): Promise<void> {
    const lignes = [];
    for (const c of this.choix().filter((x) => x.coche)) {
      const quantite = versUnites(c.quantite, DECIMALES.quantite);
      if (c.fournisseurId === null || quantite === null || quantite <= 0) {
        this.erreur.set($localize`${c.ligne.designation}:designation: : choisissez le fournisseur et une quantité positive.`);
        return;
      }
      lignes.push({ ligneVenteId: c.ligne.ligneVenteId, articleId: c.ligne.articleId, fournisseurId: c.fournisseurId, quantite });
    }
    this.envoi.set(true);
    try {
      const commandes = await this.service.creerCommandes({
        documentVenteId: this.documentVenteId(),
        lieuLivraison: this.lieu,
        dateLivraison: this.dateLivraison || null,
        lignes,
      });
      this.notifications.succes(
        commandes.length > 1
          ? $localize`${commandes.length}:nombre: commandes fournisseurs créées en brouillon.`
          : $localize`Commande ${commandes[0]?.numero ?? ""}:numero: créée en brouillon.`,
      );
      this.commandees.emit(commandes);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }
}
