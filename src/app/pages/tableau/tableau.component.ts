import {
  CurrencyPipe,
  DatePipe,
  formatCurrency,
  formatDate,
  formatPercent,
} from "@angular/common";
import {
  ChangeDetectionStrategy,
  Component,
  LOCALE_ID,
  computed,
  inject,
} from "@angular/core";
import { RouterLink } from "@angular/router";

import { MockDataService } from "../../core/mock-data.service";
import { ParametresService } from "../../core/parametres/parametres.service";
import { DevisDetail, DevisStatut } from "../../core/models";
import { joursDepuis } from "../../core/utils";
import { IconComponent, IconName } from "../../shared/icon.component";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { StatusBadgeComponent } from "../../shared/status-badge.component";

interface Kpi {
  label: string;
  icon: IconName;
  valeur: string;
  /** Variation signée par rapport à une période nommée. */
  variation?: { texte: string; hausse: boolean; favorable: boolean };
  detail: string;
}

interface Activite {
  id: string;
  icon: IconName;
  iconClass: string;
  texte: string;
  quand: string;
}

const ACTIVITE_PAR_STATUT: Record<
  DevisStatut,
  { icon: IconName; iconClass: string; texte: (d: DevisDetail) => string }
> = {
  brouillon: {
    icon: "pencil",
    iconClass: "bg-zinc-100 text-zinc-600",
    texte: (d) => `Devis ${d.numero} créé pour ${d.client.nom}`,
  },
  envoye: {
    icon: "send",
    iconClass: "bg-sky-50 text-sky-600",
    texte: (d) => `Devis ${d.numero} envoyé à ${d.client.nom}`,
  },
  accepte: {
    icon: "check",
    iconClass: "bg-emerald-50 text-emerald-600",
    texte: (d) => `${d.client.nom} a accepté le devis ${d.numero}`,
  },
  refuse: {
    icon: "x",
    iconClass: "bg-rose-50 text-rose-600",
    texte: (d) => `${d.client.nom} a refusé le devis ${d.numero}`,
  },
};

const somme = (liste: DevisDetail[]) => liste.reduce((s, d) => s + d.montantTTC, 0);

@Component({
  selector: "app-tableau",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [CurrencyPipe, DatePipe, RouterLink, IconComponent, PageHeaderComponent, StatusBadgeComponent],
  templateUrl: "./tableau.component.html",
})
export class TableauComponent {
  private readonly data = inject(MockDataService);
  private readonly parametres = inject(ParametresService);
  /** Mentions légales encore absentes de la fiche entreprise. */
  protected readonly mentionsManquantes = computed(() => (this.parametres.etat()?.mentionsManquantes ?? []).map((m) => m.libelle));
  private readonly locale = inject(LOCALE_ID);
  private readonly relatif = new Intl.RelativeTimeFormat("fr", { numeric: "auto" });

  protected readonly sousTitre =
    "Aperçu de l'activité de votre atelier · " +
    formatDate(new Date(), "EEEE d MMMM y", this.locale);

  protected readonly kpis = computed<Kpi[]>(() => {
    const devis = this.data.devisDetails();
    const acceptes = devis.filter((d) => d.statut === "accepte");
    const refuses = devis.filter((d) => d.statut === "refuse");
    const enAttente = devis.filter((d) => d.statut === "envoye");

    const ca30 = somme(acceptes.filter((d) => joursDepuis(d.date) < 30));
    const caPrecedent = somme(
      acceptes.filter((d) => joursDepuis(d.date) >= 30 && joursDepuis(d.date) < 60),
    );
    const evolution = caPrecedent ? (ca30 - caPrecedent) / caPrecedent : null;

    const traites = acceptes.length + refuses.length;
    const taux = traites ? acceptes.length / traites : 0;

    const actifs = new Set(
      devis.filter((d) => joursDepuis(d.date) < 90).map((d) => d.clientId),
    ).size;

    return [
      {
        label: "Chiffre d'affaires signé",
        icon: "euro",
        valeur: this.euros(ca30),
        variation:
          evolution === null
            ? undefined
            : {
                texte: (evolution >= 0 ? "+" : "") + formatPercent(evolution, this.locale, "1.0-1"),
                hausse: evolution >= 0,
                favorable: evolution >= 0,
              },
        detail: "vs 30 jours précédents",
      },
      {
        label: "Devis en attente",
        icon: "clock",
        valeur: String(enAttente.length),
        detail: `${this.euros(somme(enAttente))} TTC à signer`,
      },
      {
        label: "Taux de conversion",
        icon: "percent",
        valeur: formatPercent(taux, this.locale, "1.0-0"),
        detail: `${acceptes.length} acceptés sur ${traites} devis traités`,
      },
      {
        label: "Clients actifs",
        icon: "users",
        valeur: String(actifs),
        detail: `sur ${this.data.clients().length} clients · 90 derniers jours`,
      },
    ];
  });

  protected readonly devisRecents = computed(() => this.data.devisDetails().slice(0, 5));

  protected readonly activites = computed<Activite[]>(() =>
    this.data
      .devisDetails()
      .slice(0, 5)
      .map((d) => {
        const style = ACTIVITE_PAR_STATUT[d.statut];
        return {
          id: d.id,
          icon: style.icon,
          iconClass: style.iconClass,
          texte: style.texte(d),
          quand: this.relatif.format(-joursDepuis(d.date), "day"),
        };
      }),
  );

  private euros(valeur: number): string {
    return formatCurrency(valeur, this.locale, "€", "EUR", "1.0-0");
  }
}
