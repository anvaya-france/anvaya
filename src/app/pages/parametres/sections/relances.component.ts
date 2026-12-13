import { ChangeDetectionStrategy, Component, inject, signal } from "@angular/core";
import { FormsModule } from "@angular/forms";

import { DECIMALES, depuisUnites, versUnites } from "../../../core/calcul/calcul";
import { versErreurApp } from "../../../core/commande";
import { insererAuCurseur } from "../../../core/email/email.model";
import { ParametresService } from "../../../core/parametres/parametres.service";
import { ReglagesRelances, VariableRelance } from "../../../core/relances/relances.model";
import { RelancesService } from "../../../core/relances/relances.service";
import { SectionFormulaireComponent } from "../../../shared/ui/mise-en-page";
import { NotificationService } from "../../../shared/ui/notifications";

/** Préférences › Relances : pénalités, délais et textes des trois niveaux de relance (phase 6C). */
@Component({
  selector: "app-param-relances",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [FormsModule, SectionFormulaireComponent],
  template: `
    @if (reglages(); as r) {
      <form class="space-y-8" data-parametres="relances" (ngSubmit)="enregistrer(r)">
        <app-section-formulaire titre="Pénalités et délais" description="Pénalités et indemnité réclamées aux clients professionnels, délai laissé au client, rythme des relances.">
          <div class="card grid gap-5 p-6 sm:grid-cols-6">
            <label class="block sm:col-span-2">
              <span class="label">Taux annuel des pénalités</span>
              <span class="relative block">
                <input class="input pr-8 text-right tabular-nums" inputmode="decimal" name="taux" data-champ="taux" [(ngModel)]="taux" />
                <span class="pointer-events-none absolute inset-y-0 right-3 flex items-center text-sm text-zinc-500">%</span>
              </span>
            </label>
            <div class="text-xs text-zinc-500 sm:col-span-4">
              <p>Au moins 3 fois le taux d'intérêt légal (8,25 % au 2nd semestre 2026), ou le taux de la BCE majoré de 10 points : à mettre à jour chaque semestre.</p>
              @if (mentionFacture()) {
                <p class="mt-1">Mention imprimée sur vos factures : « {{ mentionFacture() }} »</p>
              }
            </div>
            <label class="flex items-center gap-2 text-sm text-zinc-700 sm:col-span-6">
              <input type="checkbox" class="size-4 accent-brand-600" name="indemnite" [(ngModel)]="r.parametres.indemnite" />
              Réclamer l'indemnité forfaitaire de 40 € par facture (art. D441-5 du Code de commerce)
            </label>
            <label class="block sm:col-span-2">
              <span class="label">Délai laissé au client</span>
              <span class="relative block">
                <input type="number" min="0" max="90" class="input pr-12 text-right" name="delai" data-champ="delai-paiement" [(ngModel)]="r.parametres.delaiPaiementJours" />
                <span class="pointer-events-none absolute inset-y-0 right-3 flex items-center text-sm text-zinc-500">jours</span>
              </span>
            </label>
            <label class="block sm:col-span-2">
              <span class="label">Pas de relance en dessous de</span>
              <span class="relative block">
                <input class="input pr-8 text-right tabular-nums" inputmode="decimal" name="minimum" [(ngModel)]="minimum" />
                <span class="pointer-events-none absolute inset-y-0 right-3 flex items-center text-sm text-zinc-500">€</span>
              </span>
            </label>
            <label class="block sm:col-span-2">
              <span class="label">Entre deux relances d'un client</span>
              <span class="relative block">
                <input type="number" min="0" max="365" class="input pr-12 text-right" name="intervalle" data-champ="intervalle" [(ngModel)]="r.parametres.intervalleMinJours" />
                <span class="pointer-events-none absolute inset-y-0 right-3 flex items-center text-sm text-zinc-500">jours</span>
              </span>
            </label>
          </div>
        </app-section-formulaire>

        <app-section-formulaire titre="Niveaux de relance" description="Chaque niveau est proposé quand le retard atteint son délai. Les textes reçoivent les variables ci-dessous ; la variable « tableau » place le tableau des factures dans la lettre.">
          <div class="card p-6">
            <div class="mb-5 flex gap-2" role="tablist">
              @for (n of r.niveaux; track n.niveau; let i = $index) {
                <button type="button" role="tab" class="rounded-lg px-3 py-1.5 text-sm font-medium" [class]="actif() === i ? 'bg-brand-50 text-brand-800' : 'text-zinc-600 hover:bg-zinc-50'" [attr.aria-selected]="actif() === i" [attr.data-niveau-onglet]="n.niveau" (click)="actif.set(i)">
                  {{ n.niveau }}. {{ n.libelle }}
                </button>
              }
            </div>
            @for (n of r.niveaux; track n.niveau; let i = $index) {
              @if (actif() === i) {
                <div class="grid gap-5 sm:grid-cols-6" [attr.data-niveau]="n.niveau">
                  <label class="block sm:col-span-3">
                    <span class="label">Libellé</span>
                    <input class="input" [name]="'libelle' + i" [(ngModel)]="n.libelle" />
                  </label>
                  <label class="block sm:col-span-1">
                    <span class="label">Retard</span>
                    <input type="number" min="0" max="365" class="input text-right" [name]="'delai' + i" [attr.data-champ]="'delai-' + n.niveau" [(ngModel)]="n.delaiJours" />
                  </label>
                  <label class="block sm:col-span-2">
                    <span class="label">Canal proposé</span>
                    <select class="input" [name]="'canal' + i" [(ngModel)]="n.canal">
                      <option value="email">Email</option>
                      <option value="lettre">Lettre</option>
                    </select>
                  </label>
                  <div class="flex flex-wrap gap-x-6 gap-y-2 text-sm text-zinc-700 sm:col-span-6">
                    <label class="flex items-center gap-2"><input type="checkbox" class="size-4 accent-brand-600" [name]="'joindre' + i" [(ngModel)]="n.joindreFactures" /> Joindre les factures à l'email</label>
                    <label class="flex items-center gap-2"><input type="checkbox" class="size-4 accent-brand-600" [name]="'penalites' + i" [(ngModel)]="n.penalites" /> Réclamer pénalités et indemnité (professionnels)</label>
                    <label class="flex items-center gap-2"><input type="checkbox" class="size-4 accent-brand-600" [name]="'recommande' + i" [(ngModel)]="n.recommande" /> Lettre recommandée avec accusé de réception</label>
                  </div>
                  <label class="block sm:col-span-6">
                    <span class="label">Objet de la lettre</span>
                    <input class="input" [name]="'objetLettre' + i" [(ngModel)]="n.objetLettre" (focus)="cibler($event)" />
                  </label>
                  <label class="block sm:col-span-6">
                    <span class="label">Texte de la lettre</span>
                    <textarea rows="10" class="input resize-y font-mono text-sm" [name]="'corpsLettre' + i" [(ngModel)]="n.corpsLettre" (focus)="cibler($event)"></textarea>
                  </label>
                  <label class="block sm:col-span-6">
                    <span class="label">Objet de l'email</span>
                    <input class="input" [name]="'objetEmail' + i" [(ngModel)]="n.objetEmail" (focus)="cibler($event)" />
                  </label>
                  <label class="block sm:col-span-6">
                    <span class="label">Texte de l'email</span>
                    <textarea rows="9" class="input resize-y font-mono text-sm" [name]="'corpsEmail' + i" [(ngModel)]="n.corpsEmail" (focus)="cibler($event)"></textarea>
                  </label>
                </div>
              }
            }
            <div class="mt-5" data-relances="variables">
              <p class="label">Insérer une variable</p>
              <div class="flex flex-wrap gap-1.5">
                @for (v of variables(); track v.nom) {
                  <button type="button" class="rounded-md border border-zinc-200 bg-zinc-50 px-2 py-0.5 font-mono text-xs text-zinc-700 hover:bg-brand-50" [title]="v.description" (mousedown)="$event.preventDefault()" (click)="inserer(v.nom)">
                    {{ accolades(v.nom) }}
                  </button>
                }
              </div>
            </div>
          </div>
        </app-section-formulaire>

        <app-section-formulaire titre="Email du relevé de compte" description="Proposé à l'envoi d'un relevé ou d'une situation de compte. Variables entre accolades : formule, client, entreprise, solde, date, signature.">
          <div class="card grid gap-5 p-6">
            <label class="block">
              <span class="label">Objet</span>
              <input class="input" name="objetReleve" [(ngModel)]="r.parametres.objetReleve" />
            </label>
            <label class="block">
              <span class="label">Texte</span>
              <textarea rows="6" class="input resize-y font-mono text-sm" name="corpsReleve" [(ngModel)]="r.parametres.corpsReleve"></textarea>
            </label>
          </div>
        </app-section-formulaire>

        <div class="flex justify-end">
          <button type="submit" class="btn btn-primary" data-action="enregistrer-relances" [disabled]="envoi()">Enregistrer</button>
        </div>
      </form>
    }
  `,
})
export class RelancesParamComponent {
  private readonly service = inject(RelancesService);
  private readonly parametres = inject(ParametresService);
  private readonly notifications = inject(NotificationService);

  protected readonly reglages = signal<ReglagesRelances | null>(null);
  protected readonly variables = signal<VariableRelance[]>([]);
  protected readonly mentionFacture = signal<string | null>(null);
  protected readonly actif = signal(0);
  protected readonly envoi = signal(false);
  protected readonly accolades = (nom: string) => `{${nom}}`;
  /** Taux (%) et montant minimum (€) saisis en texte. */
  protected taux = "";
  protected minimum = "";
  private cible: HTMLInputElement | HTMLTextAreaElement | null = null;

  constructor() {
    if (this.service.disponible) void this.charger();
  }

  private async charger(): Promise<void> {
    try {
      const [r, variables, documents] = await Promise.all([this.service.lireReglages(), this.service.variables(), this.parametres.lireDocuments()]);
      this.taux = depuisUnites(r.parametres.tauxPenalites, DECIMALES.pourcentage);
      this.minimum = depuisUnites(r.parametres.montantMinimum, DECIMALES.montant);
      this.reglages.set(r);
      this.variables.set(variables);
      this.mentionFacture.set(documents.penalitesRetard);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected cibler(e: FocusEvent): void {
    this.cible = e.target as HTMLInputElement | HTMLTextAreaElement;
  }

  /** Insère la variable à la place du curseur dans le dernier texte choisi. */
  protected inserer(nom: string): void {
    const el = this.cible;
    if (!el) {
      this.notifications.erreur("Cliquez d'abord dans un objet ou un texte.");
      return;
    }
    const r = insererAuCurseur(el.value, el.selectionStart ?? el.value.length, el.selectionEnd ?? el.value.length, `{${nom}}`);
    el.value = r.valeur;
    el.dispatchEvent(new Event("input", { bubbles: true }));
    el.focus();
    el.setSelectionRange(r.curseur, r.curseur);
  }

  protected async enregistrer(r: ReglagesRelances): Promise<void> {
    const taux = versUnites(this.taux, DECIMALES.pourcentage);
    const minimum = versUnites(this.minimum || "0", DECIMALES.montant);
    if (taux === null || minimum === null) {
      this.notifications.erreur("Taux ou montant minimum invalide (ex. 8,25 et 0).");
      return;
    }
    this.envoi.set(true);
    try {
      const enregistres = await this.service.enregistrerReglages({
        parametres: { ...r.parametres, tauxPenalites: taux, montantMinimum: minimum, delaiPaiementJours: Number(r.parametres.delaiPaiementJours), intervalleMinJours: Number(r.parametres.intervalleMinJours) },
        niveaux: r.niveaux.map((n) => ({ ...n, delaiJours: Number(n.delaiJours) })),
      });
      this.reglages.set(enregistres);
      this.notifications.succes("Réglages des relances enregistrés.");
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }
}
