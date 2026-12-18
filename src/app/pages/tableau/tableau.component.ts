import { CurrencyPipe, formatCurrency, formatPercent } from "@angular/common";
import { ChangeDetectionStrategy, Component, LOCALE_ID, computed, inject, signal } from "@angular/core";
import { RouterLink } from "@angular/router";

import { MESSAGE_HORS_TAURI, versErreurApp } from "../../core/commande";
import { ParametresService } from "../../core/parametres/parametres.service";
import { EvenementDocument, EvenementVente, INFO_TYPE_DOCUMENT, PARTICIPES_EVENEMENT, TableauDeBord } from "../../core/ventes/ventes.model";
import { VentesService } from "../../core/ventes/ventes.service";
import { IconComponent, IconName } from "../../shared/icon.component";
import { PageHeaderComponent } from "../../shared/page-header.component";
import { BadgeEtatComponent } from "../../shared/ventes/badge-etat";
import { DateAppPipe, formaterDate } from "../../core/i18n/dates";
import { localeCourante } from "../../core/i18n/langue";
import { selonNombre } from "../../core/i18n/pluriel";

interface Kpi {
  id: string;
  label: string;
  icon: IconName;
  valeur: string;
  /** Variation signée par rapport à une période nommée. */
  variation?: { texte: string; hausse: boolean };
  detail: string;
}

interface Activite {
  cle: string;
  icon: IconName;
  iconClass: string;
  texte: string;
  client: string | null;
  quand: string;
  lien: (string | number)[] | null;
}

/** Pastille de chaque événement du journal retenu dans le fil ; son participe : `PARTICIPES_EVENEMENT`. */
const ACTIVITE: Record<EvenementDocument, { icon: IconName; iconClass: string }> = {
  creation: { icon: "plus", iconClass: "bg-zinc-100 text-zinc-600" },
  finaliser: { icon: "pencil", iconClass: "bg-sky-50 text-sky-600" },
  accepter: { icon: "check", iconClass: "bg-emerald-50 text-emerald-600" },
  refuser: { icon: "x", iconClass: "bg-rose-50 text-rose-600" },
  reouvrir: { icon: "rotate-ccw", iconClass: "bg-zinc-100 text-zinc-600" },
  valider: { icon: "check", iconClass: "bg-emerald-50 text-emerald-600" },
  devalider: { icon: "rotate-ccw", iconClass: "bg-zinc-100 text-zinc-600" },
  cloturer: { icon: "archive", iconClass: "bg-zinc-100 text-zinc-600" },
  annuler: { icon: "x", iconClass: "bg-rose-50 text-rose-600" },
  emettre: { icon: "file-check", iconClass: "bg-emerald-50 text-emerald-600" },
  envoyer_email: { icon: "send", iconClass: "bg-sky-50 text-sky-600" },
  suppression: { icon: "trash", iconClass: "bg-rose-50 text-rose-600" },
};

const JOUR = 86_400_000;

@Component({
  selector: "app-tableau",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [DateAppPipe, CurrencyPipe, RouterLink, IconComponent, PageHeaderComponent, BadgeEtatComponent],
  templateUrl: "./tableau.component.html",
})
export class TableauComponent {
  private readonly ventes = inject(VentesService);
  private readonly parametres = inject(ParametresService);
  private readonly locale = inject(LOCALE_ID);
  private readonly relatif = new Intl.RelativeTimeFormat(localeCourante(), { numeric: "auto" });

  /** Mentions légales encore absentes de la fiche entreprise. */
  protected readonly mentionsManquantes = computed(() => (this.parametres.etat()?.mentionsManquantes ?? []).map((m) => m.libelle));

  protected readonly sousTitre = $localize`Aperçu de votre activité · ${formaterDate(new Date(), "longueJour")}:date:`;

  protected readonly donnees = signal<TableauDeBord | null>(null);
  protected readonly chargement = signal(false);
  protected readonly erreur = signal<string | null>(null);

  protected readonly kpis = computed<Kpi[]>(() => {
    const t = this.donnees();
    if (!t) return [];
    const evolution = t.caSigne30jPrecedents ? (t.caSigne30j - t.caSigne30jPrecedents) / t.caSigne30jPrecedents : null;
    const traites = t.devisAcceptes + t.devisRefuses;
    const enAttente = this.euros(t.montantEnAttente);
    return [
      {
        id: "ca",
        label: $localize`Chiffre d'affaires signé`,
        icon: "euro",
        valeur: this.euros(t.caSigne30j),
        variation:
          evolution === null
            ? undefined
            : { texte: (evolution >= 0 ? "+" : "") + formatPercent(evolution, this.locale, "1.0-1"), hausse: evolution >= 0 },
        detail:
          evolution === null
            ? $localize`:Indicateur, suit le montant du chiffre d'affaires signé:HT · devis acceptés ces 30 derniers jours`
            : $localize`:Indicateur, suit la variation du chiffre d'affaires signé:HT · vs 30 jours précédents`,
      },
      {
        id: "attente",
        label: $localize`Devis en attente`,
        icon: "clock",
        valeur: String(t.devisEnAttente),
        detail: t.devisExpires
          ? selonNombre(t.devisExpires, {
              one: $localize`${enAttente}:montant: HT à signer · ${t.devisExpires}:expires: expiré`,
              other: $localize`${enAttente}:montant: HT à signer · ${t.devisExpires}:expires: expirés`,
            })
          : $localize`${enAttente}:montant: HT à signer`,
      },
      {
        id: "acceptation",
        label: $localize`Taux d'acceptation`,
        icon: "percent",
        valeur: traites ? formatPercent(t.devisAcceptes / traites, this.locale, "1.0-0") : "—",
        detail: traites ? this.texteAcceptation(t.devisAcceptes, traites) : $localize`Aucun devis accepté ou refusé`,
      },
      {
        id: "clients",
        label: $localize`Clients actifs`,
        icon: "users",
        valeur: String(t.clientsActifs),
        detail: selonNombre(t.clients, {
          one: $localize`:Indicateur, suit le nombre de clients actifs:sur ${t.clients}:clients: client · 90 derniers jours`,
          other: $localize`:Indicateur, suit le nombre de clients actifs:sur ${t.clients}:clients: clients · 90 derniers jours`,
        }),
      },
    ];
  });

  /** « 3 acceptés sur 5 devis traités » : chaque nombre accorde son mot. */
  private texteAcceptation(acceptes: number, traites: number): string {
    return selonNombre(traites, {
      one: selonNombre(acceptes, {
        one: $localize`:Indicateur du taux d'acceptation:${acceptes}:acceptes: accepté sur ${traites}:traites: devis traité`,
        other: $localize`:Indicateur du taux d'acceptation:${acceptes}:acceptes: acceptés sur ${traites}:traites: devis traité`,
      }),
      other: selonNombre(acceptes, {
        one: $localize`:Indicateur du taux d'acceptation:${acceptes}:acceptes: accepté sur ${traites}:traites: devis traités`,
        other: $localize`:Indicateur du taux d'acceptation:${acceptes}:acceptes: acceptés sur ${traites}:traites: devis traités`,
      }),
    });
  }

  protected readonly devisRecents = computed(() => this.donnees()?.devisRecents ?? []);

  protected readonly activites = computed<Activite[]>(() => (this.donnees()?.activite ?? []).map((e, i) => this.activite(e, i)));

  constructor() {
    void this.charger();
  }

  private async charger(): Promise<void> {
    if (!this.ventes.disponible) {
      this.erreur.set(MESSAGE_HORS_TAURI);
      return;
    }
    this.chargement.set(true);
    try {
      this.donnees.set(await this.ventes.tableauDeBord());
      this.erreur.set(null);
    } catch (e) {
      this.erreur.set(versErreurApp(e).message);
    } finally {
      this.chargement.set(false);
    }
  }

  private activite(e: EvenementVente, i: number): Activite {
    const info = INFO_TYPE_DOCUMENT[e.typeDocument];
    const action: EvenementDocument = e.action in ACTIVITE ? (e.action as EvenementDocument) : "creation";
    const style = ACTIVITE[action];
    const participe = PARTICIPES_EVENEMENT[e.typeDocument][action];
    return {
      cle: `${i}-${e.date}`,
      icon: style.icon,
      iconClass: style.iconClass,
      texte: e.numero
        ? $localize`:Activité récente, type, numéro, événement:${info.libelle}:document: ${e.numero}:numero: ${participe}:evenement:`
        : $localize`:Activité récente, type, événement:${info.libelle}:document: ${participe}:evenement:`,
      client: e.clientNom,
      quand: this.quand(e.date),
      lien: e.documentId === null ? null : [info.route, e.documentId],
    };
  }

  /** « à l'instant », « il y a 5 minutes », « il y a 3 heures », « hier », « il y a 4 jours ». */
  private quand(horodatage: string): string {
    const date = new Date(horodatage);
    if (Number.isNaN(date.getTime())) return "";
    const maintenant = new Date();
    const ecart = maintenant.getTime() - date.getTime();
    const debut = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
    const jours = Math.round((debut(maintenant) - debut(date)) / JOUR);
    if (jours > 0) return this.relatif.format(-jours, "day");
    if (ecart < 60_000) return $localize`:Activité récente, il y a moins d'une minute:à l'instant`;
    if (ecart < 3_600_000) return this.relatif.format(-Math.floor(ecart / 60_000), "minute");
    return this.relatif.format(-Math.floor(ecart / 3_600_000), "hour");
  }

  private euros(centimes: number): string {
    return formatCurrency(centimes / 100, this.locale, "€", "EUR", "1.0-0");
  }
}
