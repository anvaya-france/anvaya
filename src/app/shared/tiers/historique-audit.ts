import { ChangeDetectionStrategy, Component, effect, input, signal } from "@angular/core";

import { appeler } from "../../core/commande";
import { LIBELLES_CHAMPS } from "../../core/tiers/tiers.model";
import { LIBELLES_TRANSITION } from "../../core/ventes/ventes.model";
import { DateAppPipe } from "../../core/i18n/dates";

interface EvenementAudit {
  id: number;
  date: string;
  action: string;
  details: {
    champs?: string[];
    code?: string;
    numero?: string | null;
    action?: string;
    depuis?: { numero?: string | null } | null;
    /** Motif d'un rejet ou d'une annulation. */
    motif?: string | null;
    /** Règlement corrigé : celui qui le remplace ; nouveau règlement : celui qu'il corrige. */
    remplacePar?: string | null;
    remplace?: string | null;
  } | null;
}

/** Modifications qui portent un nom : rejet, annulation, correction, nouvelle répartition (règlements), imputation (avoirs). */
function actionNommee(details: NonNullable<EvenementAudit["details"]>): string | null {
  switch (details.action) {
    case "rejeter":
      return $localize`:Historique d'un règlement:Rejet (impayé)`;
    case "annuler":
      return $localize`:Historique d'un règlement ou d'un remboursement:Annulation (erreur de saisie)`;
    case "corriger":
      return details.remplacePar
        ? $localize`:Historique d'un règlement corrigé:Annulation, remplacé par ${details.remplacePar}:numero:`
        : $localize`:Historique d'un règlement ou d'un remboursement:Annulation (erreur de saisie)`;
    case "repartir":
      return $localize`:Historique d'un règlement:Nouvelle répartition sur les factures`;
    case "imputer":
      return $localize`:Historique d'un avoir:Imputation sur des factures`;
    default:
      return null;
  }
}

/** Phrase affichée pour un événement du journal (« Modification : Email, Adresses »). */
export function decrireEvenement(
  e: Pick<EvenementAudit, "action" | "details">,
  libelles: Record<string, string> = LIBELLES_CHAMPS,
): string {
  switch (e.action) {
    case "creation":
      if (e.details?.code) return $localize`:Historique d'une fiche:Création (code ${e.details.code}:code:)`;
      if (e.details?.numero && e.details.remplace) {
        return $localize`:Historique d'un règlement qui en corrige un autre:Création (n° ${e.details.numero}:numero:, corrige ${e.details.remplace}:corrige:)`;
      }
      if (e.details?.numero && e.details.depuis?.numero) {
        return $localize`:Historique d'une fiche:Création (n° ${e.details.numero}:numero:, depuis ${e.details.depuis.numero}:origine:)`;
      }
      return e.details?.numero
        ? $localize`:Historique d'une fiche:Création (n° ${e.details.numero}:numero:)`
        : $localize`:Historique d'une fiche:Création`;
    case "modification": {
      const nommee = e.details ? actionNommee(e.details) : null;
      if (nommee) {
        return e.details?.motif ? $localize`:Historique, l'action puis son motif:${nommee}:action: : ${e.details.motif}:motif:` : nommee;
      }
      if (!e.details?.champs?.length) return $localize`:Historique d'une fiche:Modification`;
      const champs = e.details.champs.map((c) => libelles[c] ?? c).join(", ");
      return $localize`:Historique d'une fiche:Modification : ${champs}:champs:`;
    }
    case "archivage":
      return $localize`:Historique d'une fiche:Archivage`;
    case "restauration":
      return $localize`:Historique d'une fiche:Restauration`;
    case "validation":
      return (e.details?.action && LIBELLES_TRANSITION[e.details.action]) || $localize`:Historique d'une fiche:Changement d'état`;
    case "suppression":
      return $localize`:Historique d'une fiche:Suppression`;
    default:
      return e.action;
  }
}

/** Historique d'une fiche, du plus récent au plus ancien (journal d'audit). */
@Component({
  selector: "app-historique-audit",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe],
  template: `
    @if (evenements().length) {
      <ol class="relative space-y-5 border-l border-zinc-200 pl-6" data-historique>
        @for (e of evenements(); track e.id) {
          <li class="relative">
            <span class="absolute top-1.5 -left-[1.69rem] size-2.5 rounded-full border-2 border-white bg-brand-500 ring-1 ring-zinc-200"></span>
            <p class="text-sm font-medium text-zinc-900">{{ decrire(e, libelles() ?? undefined) }}</p>
            <p class="text-xs text-zinc-500">{{ e.date | dateApp: "longueJourHeure" }}</p>
          </li>
        }
      </ol>
    } @else {
      <p class="text-sm text-zinc-500" i18n>Aucun événement enregistré.</p>
    }
  `,
})
export class HistoriqueAuditComponent {
  readonly entite = input.required<string>();
  readonly id = input.required<number>();
  /** Change pour forcer un rechargement (ex. après une modification). */
  readonly version = input<unknown>(null);
  /** Noms des champs (par défaut ceux des fiches clients et fournisseurs). */
  readonly libelles = input<Record<string, string> | null>(null);

  protected readonly evenements = signal<EvenementAudit[]>([]);
  protected readonly decrire = decrireEvenement;

  constructor() {
    effect(() => {
      const entite = this.entite();
      const id = this.id();
      this.version();
      void appeler<EvenementAudit[]>("historique_entite", { entite, id })
        .then((liste) => this.evenements.set([...liste].reverse()))
        .catch(() => this.evenements.set([]));
    });
  }
}
