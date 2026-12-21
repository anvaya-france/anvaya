import { ChangeDetectionStrategy, Component, computed, effect, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { ActivatedRoute, RouterLink } from "@angular/router";
import { map } from "rxjs";

import { ClientDetail, INFO_TYPE, libelleFormeJuridique } from "../../../core/clients/client.model";
import { ClientsService } from "../../../core/clients/clients.service";
import { versErreurApp } from "../../../core/commande";
import { euros } from "../../../core/tiers/tiers.model";
import { initiales } from "../../../core/utils";
import { IconComponent } from "../../../shared/icon.component";
import { CarteAdresseComponent, CartesContactsComponent, LienContactComponent } from "../../../shared/tiers/affichage-tiers";
import { EnteteFicheComponent } from "../../../shared/tiers/entete-fiche";
import { HistoriqueAuditComponent } from "../../../shared/tiers/historique-audit";
import { ConfirmationService } from "../../../shared/ui/confirmation";
import { NotificationService } from "../../../shared/ui/notifications";
import { Onglet, OngletsComponent } from "../../../shared/ui/onglets";
import { ibanLisible } from "../../structure/banques.component";
import { SituationClient } from "../../../core/reglements/reglements.model";
import { ReglementsService } from "../../../core/reglements/reglements.service";
import { CompteClientComponent } from "../../../shared/reglements/compte-client";
import { ChoixModeleImpressionComponent } from "../../../shared/impression/choix-modele";
import { formaterNombre } from "../../../core/i18n/nombres";
import { DateAppPipe } from "../../../core/i18n/dates";
import { infoLangue, Langue } from "../../../core/i18n/langue";
import { nomPays } from "../../../core/pays/pays";

/** Fiche d'un client (`/clients/:id`) : en-tête, onglets Informations, Adresses, Contacts, Historique. */
@Component({
  selector: "app-fiche-client",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    DateAppPipe,
    RouterLink,
    IconComponent,
    EnteteFicheComponent,
    OngletsComponent,
    CarteAdresseComponent,
    CartesContactsComponent,
    LienContactComponent,
    HistoriqueAuditComponent,
    CompteClientComponent,
    ChoixModeleImpressionComponent,
  ],
  templateUrl: "./fiche-client.component.html",
})
export class FicheClientComponent {
  private readonly route = inject(ActivatedRoute);
  private readonly service = inject(ClientsService);
  private readonly reglements = inject(ReglementsService);
  private readonly confirmation = inject(ConfirmationService);
  private readonly notifications = inject(NotificationService);

  /** Lu dans l'adresse : la page peut passer d'un client à un autre sans être recréée. */
  protected readonly id = toSignal(this.route.paramMap.pipe(map((p) => Number(p.get("id")))), { requireSync: true });
  protected readonly fiche = signal<ClientDetail | null>(null);
  protected readonly erreur = signal<string | null>(null);
  protected readonly onglet = signal("informations");
  /** Compte du client : reste dû, échu, crédits (phase 6). */
  protected readonly situation = signal<SituationClient | null>(null);
  /** Incrémenté après un archivage : l'historique se recharge. */
  protected readonly version = signal(0);

  protected readonly info = computed(() => {
    const f = this.fiche();
    return f ? INFO_TYPE[f.type] : null;
  });
  protected readonly initiales = computed(() => initiales((this.fiche()?.nomAffiche ?? "").replace(/^M\. et Mme /, "")));
  protected readonly onglets = computed<Onglet[]>(() => {
    const f = this.fiche();
    if (!f) return [];
    return [
      { id: "informations", libelle: $localize`:Onglet:Informations` },
      { id: "compte", libelle: $localize`:Onglet, compte du client:Compte`, nombre: this.situation()?.echeances.length ?? null },
      { id: "adresses", libelle: $localize`:Onglet:Adresses`, nombre: (f.adresse ? 1 : 0) + f.autresAdresses.length },
      ...(f.type === "particulier" ? [] : [{ id: "contacts", libelle: $localize`:Onglet:Contacts`, nombre: f.contacts.length }]),
      { id: "tarifs", libelle: $localize`:Onglet:Tarifs et remises`, nombre: f.remises.length },
      { id: "historique", libelle: $localize`:Onglet:Historique` },
    ];
  });
  protected readonly facturation = computed(() => this.fiche()?.autresAdresses.filter((a) => a.type === "facturation") ?? []);
  protected readonly livraison = computed(() => this.fiche()?.autresAdresses.filter((a) => a.type === "livraison") ?? []);
  protected readonly autres = computed(() => this.fiche()?.autresAdresses.filter((a) => a.type === "autre") ?? []);

  protected readonly euros = euros;
  protected readonly nomPays = nomPays;
  protected readonly nomLangue = (code: Langue) => infoLangue(code).nom;
  /** Remise en centièmes de % → « 12,5 % ». */
  protected readonly pct = (r: number) => formaterNombre(r / 10000, { style: "percent", maximumFractionDigits: 2 });
  protected readonly libelleForme = libelleFormeJuridique;
  protected readonly ibanLisible = ibanLisible;

  constructor() {
    effect(() => {
      const id = this.id();
      void this.charger(id);
    });
  }

  private async charger(id: number): Promise<void> {
    try {
      this.fiche.set(await this.service.lire(id));
      this.erreur.set(null);
      this.situation.set(await this.reglements.situationClient(id).catch(() => null));
    } catch (e) {
      this.fiche.set(null);
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected async archiver(): Promise<void> {
    const f = this.fiche();
    if (!f) return;
    const ok = await this.confirmation.confirmer({
      titre: $localize`Archiver ce client ?`,
      message: $localize`« ${f.nomAffiche}:nom: » n'apparaîtra plus dans la liste. Ses informations sont conservées et vous pourrez le restaurer à tout moment.`,
      libelleConfirmer: $localize`:Bouton de confirmation:Archiver`,
    });
    if (!ok) return;
    await this.changerArchive(() => this.service.archiver(f.id), $localize`:accord avec « client »|:« ${f.nomAffiche}:nom: » a été archivé.`);
  }

  protected async restaurer(): Promise<void> {
    const f = this.fiche();
    if (f) await this.changerArchive(() => this.service.restaurer(f.id), $localize`:accord avec « client »|:« ${f.nomAffiche}:nom: » est de nouveau actif.`);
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
