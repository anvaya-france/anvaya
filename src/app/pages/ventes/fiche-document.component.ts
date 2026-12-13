import { CurrencyPipe, DatePipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, effect, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { FormsModule } from "@angular/forms";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";
import { map } from "rxjs";

import { DECIMALES, depuisUnites, euros, versUnites } from "../../core/calcul/calcul";
import { versErreurApp } from "../../core/commande";
import {
  Action,
  DocumentDetail,
  INFO_LIVRAISON,
  INFO_TYPE_DOCUMENT,
  LIBELLES_CHAMPS_DOCUMENT,
  LIBELLES_ZONE,
  LigneVente,
  Mention,
  SuiviLigne,
  TypeDocument,
  ZoneMention,
  accorder,
  libelleNature,
} from "../../core/ventes/ventes.model";
import { ParametresService } from "../../core/parametres/parametres.service";
import { TransmissionPdp, classesBadgeStatutPdp } from "../../core/pdp/pdp.model";
import { PdpService } from "../../core/pdp/pdp.service";
import { VentesService } from "../../core/ventes/ventes.service";
import { libelleTotalTva } from "../../shared/grille-lignes/grille-lignes.component";
import { IconComponent } from "../../shared/icon.component";
import { EnvoiEmailComponent } from "../../shared/email/envoi-email";
import { EnvoisDocumentComponent } from "../../shared/email/envois-document";
import { EnvoiPdpComponent } from "../../shared/pdp/envoi-pdp";
import { TransmissionsPdpDocumentComponent } from "../../shared/pdp/transmissions-pdp-document";
import { ApercuPdfComponent } from "../../shared/impression/apercu-pdf";
import { ConfigurationLigneComponent } from "../../shared/configurateur/configuration-ligne";
import { FichiersDocumentComponent } from "../../shared/impression/fichiers-document";
import { HistoriqueAuditComponent } from "../../shared/tiers/historique-audit";
import { ConfirmationService } from "../../shared/ui/confirmation";
import { NotificationService } from "../../shared/ui/notifications";
import { Onglet, OngletsComponent } from "../../shared/ui/onglets";
import { BadgeEtatComponent } from "../../shared/ventes/badge-etat";
import { BadgePaiementComponent } from "../../shared/reglements/badge-paiement";
import { ReglementsDocumentComponent } from "../../shared/reglements/reglements-document";
import { EcheancierDocumentComponent } from "../../shared/ventes/echeancier-document";
import { TotauxAffiches, TotauxDocumentComponent } from "../../shared/ventes/totaux-document";

const ZONES: ZoneMention[] = ["entete", "totaux", "pied", "signature"];

const aujourdHui = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

/** Document de vente en lecture (`/devis/:id`) : actions selon l'état, lignes, totaux, mentions, historique. */
@Component({
  selector: "app-fiche-document",
  changeDetection: ChangeDetectionStrategy.OnPush,
  imports: [
    ApercuPdfComponent,
    EnvoiEmailComponent,
    EnvoisDocumentComponent,
    EnvoiPdpComponent,
    TransmissionsPdpDocumentComponent,
    FichiersDocumentComponent,
    CurrencyPipe,
    DatePipe,
    FormsModule,
    RouterLink,
    IconComponent,
    OngletsComponent,
    HistoriqueAuditComponent,
    BadgeEtatComponent,
    BadgePaiementComponent,
    ReglementsDocumentComponent,
    TotauxDocumentComponent,
    EcheancierDocumentComponent,
    ConfigurationLigneComponent,
  ],
  templateUrl: "./fiche-document.component.html",
})
export class FicheDocumentComponent {
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  private readonly service = inject(VentesService);
  private readonly pdp = inject(PdpService);
  private readonly confirmation = inject(ConfirmationService);
  private readonly notifications = inject(NotificationService);
  /** Vocabulaire de l'activité : travaux, livraison ou intervention (étape G2). */
  protected readonly vocabulaire = inject(ParametresService).vocabulaire;

  protected readonly type = this.route.snapshot.data["type"] as TypeDocument;
  protected readonly info = INFO_TYPE_DOCUMENT[this.type];
  protected readonly id = toSignal(this.route.paramMap.pipe(map((p) => Number(p.get("id")))), { requireSync: true });
  protected readonly doc = signal<DocumentDetail | null>(null);
  protected readonly erreur = signal<string | null>(null);
  protected readonly onglet = signal("document");
  protected readonly version = signal(0);
  /** Aperçu du PDF ouvert. */
  protected readonly apercu = signal(false);
  /** Change quand une version du PDF est archivée (onglet « Fichiers »). */
  protected readonly versionFichiers = signal(0);
  /** Boîte d'envoi par email ouverte. */
  protected readonly envoiEmail = signal(false);
  /** Boîte d'envoi électronique (PDP / Super PDP) ouverte. */
  protected readonly envoiPdp = signal(false);
  /** Dernière transmission PDP de la facture ou de l'avoir, pour le badge d'en-tête. */
  protected readonly derniereTransmissionPdp = signal<TransmissionPdp | null>(null);
  protected readonly classesStatutPdp = classesBadgeStatutPdp;
  /** Ligne configurée dont la configuration est affichée (étape C7a). */
  protected readonly configurationVue = signal<LigneVente | null>(null);

  /** Email envoyé : le document est relu (historique, versions, journal des envois). */
  protected apresEnvoi(d: DocumentDetail): void {
    this.envoiEmail.set(false);
    this.doc.set(d);
    this.version.update((v) => v + 1);
    this.versionFichiers.update((v) => v + 1);
  }

  /** Facture ou avoir transmis via PDP : rafraîchit le badge et le journal des transmissions. */
  protected apresEnvoiPdp(t: TransmissionPdp): void {
    this.envoiPdp.set(false);
    this.derniereTransmissionPdp.set(t);
    this.version.update((v) => v + 1);
    this.versionFichiers.update((v) => v + 1);
  }
  protected readonly envoi = signal(false);
  /** Petit formulaire ouvert sous l'en-tête (acceptation, refus, acompte, situation, émission, avoir). */
  protected readonly transition = signal<"accepter" | "refuser" | "acompte" | "situation" | "emettre" | "avoir" | null>(null);
  protected dateAcceptation = aujourdHui();
  protected motifRefus = "";
  protected acompteMode: "pourcentage" | "montant" = "pourcentage";
  protected acompteValeur = "30";
  protected avancementGlobal = "";
  protected dateEmission = aujourdHui();
  protected natureAvoir: "annulation" | "partiel" = "annulation";
  protected readonly libelleNature = libelleNature;

  protected readonly libellesChamps = LIBELLES_CHAMPS_DOCUMENT;
  protected readonly libellesZone = LIBELLES_ZONE;
  protected readonly euros = euros;
  protected readonly aujourdHui = aujourdHui();

  protected readonly infoLivraison = INFO_LIVRAISON;
  protected readonly accorder = accorder;

  protected readonly onglets = computed<Onglet[]>(() => {
    const d = this.doc();
    if (!d) return [];
    return [
      { id: "document", libelle: this.info.libelle, nombre: d.lignes.filter((l) => l.totalHt !== null && l.type !== "sous_total").length },
      ...(this.info.mentions ? [{ id: "mentions", libelle: "Mentions légales", nombre: d.mentions.length }] : []),
      ...(d.paiement || d.credit ? [{ id: "reglements", libelle: "Règlements", nombre: d.paiement?.affectations.length ?? d.credit?.imputations.length }] : []),
      ...(d.type === "devis" || d.type === "commande_client" ? [{ id: "echeancier", libelle: "Échéancier" }] : []),
      { id: "fichiers", libelle: "Fichiers" },
      { id: "historique", libelle: "Historique" },
    ];
  });

  /** Colonnes de suivi des livraisons (commande, bon de livraison issu d'une commande). */
  protected readonly avecSuivi = computed(() => (this.doc()?.suivi.length ?? 0) > 0);

  protected suiviDe(l: LigneVente): SuiviLigne | null {
    return this.doc()?.suivi.find((s) => s.ligneId === l.id) ?? null;
  }

  protected qte(q: number): string {
    return depuisUnites(q, DECIMALES.quantite);
  }

  protected readonly a = (action: Action) => this.doc()?.actions.includes(action) ?? false;

  protected readonly mentionsParZone = computed(() => {
    const mentions = this.doc()?.mentions ?? [];
    return ZONES.map((zone) => ({ zone, mentions: mentions.filter((m: Mention) => m.zone === zone) })).filter((z) => z.mentions.length);
  });

  protected readonly totaux = computed<TotauxAffiches | null>(() => {
    const d = this.doc();
    if (!d) return null;
    const t = d.totaux;
    return {
      totalBrutHt: t.totalBrutHt,
      remise: t.remiseHt,
      totalDeductionsHt: t.totalDeductionsHt,
      totalHt: t.totalHt,
      totalTva: t.totalTva,
      totalTtc: t.totalTtc,
      retenueGarantie: t.retenueGarantie,
      netAPayer: t.netAPayer,
      taux: d.tva.map((x, i) => ({ cle: String(i), libelle: libelleTotalTva(x.tauxTva, x.libelle), netHt: x.netHt, tva: x.tva })),
      cout: d.lignes.some((l) => l.coutUnitaire !== null) ? t.totalCout : null,
      ecoContributionHt: t.ecoContributionHt,
      ecoContributionTtc: t.ecoContributionTtc,
    };
  });

  protected readonly sources = computed(() => this.doc()?.liens.filter((l) => l.sens === "source") ?? []);
  protected readonly suites = computed(() => this.doc()?.liens.filter((l) => l.sens === "suite") ?? []);

  /** Acomptes reçus sur ce devis ou cette commande, pas encore affectés à une facture. */
  protected readonly acompteAFacturer = computed(() => this.doc()?.acomptesRecus.reduce((s, r) => s + r.libre, 0) ?? 0);

  constructor() {
    effect(() => void this.charger(this.id()));
  }

  /** Relit le document (imputations d'un avoir changées). */
  protected recharger(): void {
    void this.charger(this.id());
    this.version.update((v) => v + 1);
  }

  /** « Créer la facture d'acompte » d'un acompte reçu : formulaire d'acompte prérempli du montant TTC. */
  protected preparerFactureAcompte(): void {
    this.acompteMode = "montant";
    this.acompteValeur = depuisUnites(this.acompteAFacturer(), DECIMALES.montant);
    this.transition.set("acompte");
    window.scrollTo({ top: 0, behavior: "smooth" });
  }

  private async charger(id: number): Promise<void> {
    try {
      const d = await this.service.lire(id);
      this.doc.set(d);
      this.erreur.set(null);
      if ((d.type === "facture" || d.type === "avoir") && d.etat === "emis" && this.pdp.disponible) {
        try {
          const liste = await this.pdp.listerTransmissions(id);
          this.derniereTransmissionPdp.set(liste[0] ?? null);
        } catch {
          this.derniereTransmissionPdp.set(null);
        }
      } else {
        this.derniereTransmissionPdp.set(null);
      }
    } catch (e) {
      this.doc.set(null);
      this.derniereTransmissionPdp.set(null);
      this.erreur.set(versErreurApp(e).message);
    }
  }

  protected quantite(l: LigneVente): string {
    // Une déduction d'acompte n'a qu'un montant.
    return l.type === "deduction" ? "" : depuisUnites(l.quantite, DECIMALES.quantite);
  }

  protected prix(l: LigneVente): number {
    return l.prixUnitaire / 10_000;
  }

  protected remise(l: LigneVente): string {
    return l.remise ? `${depuisUnites(l.remise, DECIMALES.pourcentage)} %` : "";
  }

  protected taux(l: LigneVente): string {
    return l.tauxTvaId === null ? "-" : `${depuisUnites(l.tauxTva, DECIMALES.pourcentage)} %`;
  }

  protected lienDocument(type: TypeDocument, id: number): unknown[] {
    return [INFO_TYPE_DOCUMENT[type].route, id];
  }

  protected libelleType(type: TypeDocument): string {
    return INFO_TYPE_DOCUMENT[type].libelle;
  }

  private async executer(action: () => Promise<DocumentDetail>, message: string): Promise<void> {
    this.envoi.set(true);
    try {
      this.doc.set(await action());
      this.transition.set(null);
      this.version.update((v) => v + 1);
      this.notifications.succes(message);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  protected async finaliser(): Promise<void> {
    const d = this.doc();
    if (!d) return;
    // Règles de validation des devis (étape C7b) : un blocage empêche la finalisation.
    if (d.blocages?.length) {
      this.notifications.erreur(`Le devis ne peut pas être finalisé : ${d.blocages.join(" ; ")}`);
      return;
    }
    const attention = d.avertissements.length ? ` Points d'attention : ${d.avertissements.join(" ; ")}` : "";
    const ok = await this.confirmation.confirmer({
      titre: `Finaliser le ${this.info.libelle.toLowerCase()} ${d.numero} ?`,
      message:
        "Les mentions légales et l'identité de votre entreprise sont figées sur le document, prêt à être envoyé au client. Il reste modifiable jusqu'à sa réponse." +
        attention,
      libelleConfirmer: "Finaliser",
    });
    if (ok) await this.executer(() => this.service.changerEtat(d.id, "finaliser"), `${d.numero} est prêt à être envoyé.`);
  }

  protected async accepter(): Promise<void> {
    const d = this.doc();
    if (d) await this.executer(() => this.service.changerEtat(d.id, "accepter", { date: this.dateAcceptation }), `${d.numero} est accepté.`);
  }

  protected async refuser(): Promise<void> {
    const d = this.doc();
    if (d) await this.executer(() => this.service.changerEtat(d.id, "refuser", { motif: this.motifRefus }), `${d.numero} est refusé.`);
  }

  protected async reouvrir(): Promise<void> {
    const d = this.doc();
    if (!d) return;
    const message =
      d.type !== "devis"
        ? "La commande repasse « En cours » : ses quantités restant à livrer sont de nouveau attendues."
        : d.etat === "en_attente"
          ? "Le devis repasse « En cours » : ses mentions ne sont plus figées."
          : "Le devis repasse « En attente » de la réponse du client.";
    const ok = await this.confirmation.confirmer({ titre: `Rouvrir ${d.numero} ?`, message, libelleConfirmer: "Rouvrir" });
    if (ok) await this.executer(() => this.service.changerEtat(d.id, "reouvrir"), `${d.numero} est rouvert.`);
  }

  /** Devis → commande (ouvre la commande), commande → bon de livraison (ouvre le bon à ajuster). */
  protected async transformer(vers: TypeDocument): Promise<void> {
    const d = this.doc();
    if (!d) return;
    const versCommande = vers === "commande_client";
    const ok = await this.confirmation.confirmer(
      versCommande
        ? {
            titre: `Créer la commande du devis ${d.numero} ?`,
            message:
              d.etat === "en_attente"
                ? "Le devis est accepté aujourd'hui et ses lignes sont reprises dans une nouvelle commande."
                : "Les lignes du devis sont reprises dans une nouvelle commande.",
            libelleConfirmer: "Créer la commande",
          }
        : {
            titre: `Créer un bon de livraison pour ${d.numero} ?`,
            message:
              "Les marchandises restant à livrer sont reprises dans un bon de livraison en préparation. Ajustez ensuite les quantités réellement livrées.",
            libelleConfirmer: "Créer le bon de livraison",
          },
    );
    if (!ok) return;
    this.envoi.set(true);
    try {
      const nouveau = await this.service.transformer(d.id, vers);
      const info = INFO_TYPE_DOCUMENT[vers];
      this.notifications.succes(`${info.libelle} ${nouveau.numero} ${accorder(vers, "créé")} à partir de ${d.numero}.`);
      await this.router.navigate(versCommande ? [info.route, nouveau.id] : [info.route, nouveau.id, "modifier"]);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  /** Clôturer, annuler, valider, dévalider : confirmation puis changement d'état. */
  protected async changer(action: "cloturer" | "annuler" | "valider" | "devalider"): Promise<void> {
    const d = this.doc();
    if (!d) return;
    const textes = {
      cloturer: {
        titre: `Clôturer la commande ${d.numero} ?`,
        message: "Les quantités restant à livrer sont abandonnées : elles disparaissent des éléments en attente de livraison. Vous pourrez rouvrir la commande.",
        libelleConfirmer: "Clôturer",
        succes: `${d.numero} est clôturée.`,
      },
      annuler: {
        titre: `Annuler la commande ${d.numero} ?`,
        message: "Rien n'a été livré. La commande reste dans la liste, marquée « Annulée » ; son devis peut recevoir une nouvelle commande.",
        libelleConfirmer: "Annuler la commande",
        succes: `${d.numero} est annulée.`,
      },
      valider: {
        titre: `Valider la livraison ${d.numero} ?`,
        message: "Les quantités de ce bon sont comptées comme livrées sur la commande. Il ne sera plus modifiable (vous pourrez le dévalider).",
        libelleConfirmer: "Valider",
        succes: `${d.numero} est validé.`,
      },
      devalider: {
        titre: `Dévalider ${d.numero} ?`,
        message: "Le bon repasse en préparation : ses quantités ne sont plus comptées comme livrées, et il redevient modifiable.",
        libelleConfirmer: "Dévalider",
        succes: `${d.numero} est de nouveau en préparation.`,
      },
    }[action];
    const ok = await this.confirmation.confirmer({ ...textes, danger: action === "annuler" });
    if (ok) await this.executer(() => this.service.changerEtat(d.id, action), textes.succes);
  }

  /** Une facture vient d'être créée : la saisir (quantités, avancement) ou la relire. */
  private async ouvrirFacture(d: DocumentDetail, aSaisir: boolean, message: string): Promise<void> {
    this.notifications.succes(message);
    await this.router.navigate(aSaisir ? [INFO_TYPE_DOCUMENT[d.type].route, d.id, "modifier"] : [INFO_TYPE_DOCUMENT[d.type].route, d.id]);
  }

  private async essayer(action: () => Promise<void>): Promise<void> {
    this.envoi.set(true);
    try {
      await action();
      this.transition.set(null);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    } finally {
      this.envoi.set(false);
    }
  }

  /** Facturer les quantités : un bon de livraison, ou ce qui reste sur un devis ou une commande. */
  protected async facturer(): Promise<void> {
    const d = this.doc();
    if (!d) return;
    await this.essayer(async () => {
      const f = d.type === "bon_livraison" ? await this.service.facturerBons([d.id]) : await this.service.facturer(d.id, { nature: "standard" });
      await this.ouvrirFacture(f, d.type !== "bon_livraison", `Facture en brouillon créée pour ${d.numero}.`);
    });
  }

  protected async facturerAcompte(): Promise<void> {
    const d = this.doc();
    if (!d) return;
    const decimales = this.acompteMode === "montant" ? DECIMALES.montant : DECIMALES.pourcentage;
    const valeur = versUnites(this.acompteValeur, decimales);
    if (!valeur || valeur <= 0) {
      this.notifications.erreur("Indiquez le montant ou le pourcentage de l'acompte.");
      return;
    }
    await this.essayer(async () => {
      const f = await this.service.facturer(d.id, {
        nature: "acompte",
        acomptePourcent: this.acompteMode === "pourcentage" ? valeur : null,
        acompteMontantTtc: this.acompteMode === "montant" ? valeur : null,
      });
      await this.ouvrirFacture(f, false, `Facture d'acompte en brouillon créée pour ${d.numero}.`);
    });
  }

  protected async facturerSituation(): Promise<void> {
    const d = this.doc();
    if (!d) return;
    const avancement = this.avancementGlobal.trim() ? versUnites(this.avancementGlobal, DECIMALES.pourcentage) : null;
    await this.essayer(async () => {
      const f = await this.service.facturer(d.id, { nature: "situation", avancement });
      await this.ouvrirFacture(f, true, `Situation n° ${f.situationNumero} en brouillon : indiquez l'avancement de chaque ligne.`);
    });
  }

  protected async facturerSolde(): Promise<void> {
    const d = this.doc();
    if (!d) return;
    const ok = await this.confirmation.confirmer({
      titre: `Facturer le solde de ${d.numero} ?`,
      message: "La facture de solde reprend tout ce qui reste à facturer et déduit les acomptes émis.",
      libelleConfirmer: "Facturer le solde",
    });
    if (ok) {
      await this.essayer(async () => {
        const f = await this.service.facturer(d.id, { nature: "solde" });
        await this.ouvrirFacture(f, false, `Facture de solde en brouillon créée pour ${d.numero}.`);
      });
    }
  }

  protected async emettre(): Promise<void> {
    const d = this.doc();
    if (d) await this.executer(() => this.service.emettre(d.id, this.dateEmission), `${this.info.libelle} émis${this.info.feminin ? "e" : ""}.`);
  }

  protected async crediter(): Promise<void> {
    const d = this.doc();
    if (!d) return;
    await this.essayer(async () => {
      const avoir = await this.service.crediter(d.id, this.natureAvoir);
      await this.ouvrirFacture(avoir, this.natureAvoir === "partiel", `Avoir en brouillon créé sur ${d.numero}.`);
    });
  }

  protected async dupliquer(): Promise<void> {
    const d = this.doc();
    if (!d) return;
    try {
      const copie = await this.service.dupliquer(d.id);
      this.notifications.succes(`${copie.numero} ${accorder(this.type, "créé")} à partir de ${d.numero}.`);
      await this.router.navigate([this.info.route, copie.id]);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async supprimer(): Promise<void> {
    const d = this.doc();
    if (!d) return;
    const ok = await this.confirmation.confirmer({
      titre: `Supprimer ${d.numero ?? "ce brouillon"} ?`,
      message: `Le document de ${d.clientNom} sera supprimé définitivement. Son numéro ne sera pas réattribué.`,
      libelleConfirmer: "Supprimer",
      danger: true,
    });
    if (!ok) return;
    try {
      await this.service.supprimer(d.id);
      this.notifications.succes(`${d.numero ?? "Le brouillon"} a été ${accorder(this.type, "supprimé")}.`);
      await this.router.navigateByUrl(this.info.route);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
