import { CurrencyPipe } from "@angular/common";
import { ChangeDetectionStrategy, Component, computed, effect, inject, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { FormsModule } from "@angular/forms";
import { ActivatedRoute, Router, RouterLink } from "@angular/router";
import { map } from "rxjs";

import { DocumentAchatResume, INFO_RECEPTION, INFO_TYPE_ACHAT, SuiviAchatVente, libelleEtatAchat } from "../../core/achats/achats.model";
import { AchatsService } from "../../core/achats/achats.service";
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
  badgeCircuit,
  libelleNature,
  rappelPlateforme,
  transmissionObligatoire,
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
import { CommanderFournisseursComponent } from "../../shared/achats/commander-fournisseurs";
import { BadgePaiementComponent } from "../../shared/reglements/badge-paiement";
import { ReglementsDocumentComponent } from "../../shared/reglements/reglements-document";
import { DeclarationsDocumentComponent } from "../../shared/pdp/declarations-document";
import { EcrituresSourceComponent } from "../../shared/compta/ecritures-source";
import { EcheancierDocumentComponent } from "../../shared/ventes/echeancier-document";
import { TotauxAffiches, TotauxDocumentComponent } from "../../shared/ventes/totaux-document";
import { ChoixModeleImpressionComponent } from "../../shared/impression/choix-modele";
import { DateAppPipe } from "../../core/i18n/dates";
import { infoLangue, Langue } from "../../core/i18n/langue";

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
    DateAppPipe,
    ApercuPdfComponent,
    ChoixModeleImpressionComponent,
    EnvoiEmailComponent,
    EnvoisDocumentComponent,
    EnvoiPdpComponent,
    TransmissionsPdpDocumentComponent,
    FichiersDocumentComponent,
    CurrencyPipe,
    FormsModule,
    RouterLink,
    IconComponent,
    OngletsComponent,
    HistoriqueAuditComponent,
    BadgeEtatComponent,
    BadgePaiementComponent,
    ReglementsDocumentComponent,
    DeclarationsDocumentComponent,
    EcrituresSourceComponent,
    TotauxDocumentComponent,
    EcheancierDocumentComponent,
    ConfigurationLigneComponent,
    CommanderFournisseursComponent,
  ],
  templateUrl: "./fiche-document.component.html",
})
export class FicheDocumentComponent {
  private readonly route = inject(ActivatedRoute);
  private readonly router = inject(Router);
  private readonly service = inject(VentesService);
  private readonly pdp = inject(PdpService);
  private readonly achats = inject(AchatsService);
  private readonly confirmation = inject(ConfirmationService);
  private readonly notifications = inject(NotificationService);
  /** Vocabulaire de l'activité : travaux, livraison ou intervention (étape G2). */
  private readonly parametres = inject(ParametresService);
  protected readonly vocabulaire = this.parametres.vocabulaire;
  /** Numéro d'un document pas encore numéroté. */
  protected readonly libelleBrouillon = $localize`:Document sans numéro:Brouillon`;
  /** Adresse absente : quelle phrase afficher (une par lieu, pour l'accord). */
  protected readonly lieuManquant = computed<"livraison" | "intervention" | "lieuIntervention" | "travaux">(() => {
    if (this.type === "bon_livraison") return "livraison";
    switch (this.parametres.activite()) {
      case "fabrication_vente":
        return "livraison";
      case "services":
        return "intervention";
      default:
        return this.parametres.etat()?.intervention ? "lieuIntervention" : "travaux";
    }
  });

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
  /** Commandes fournisseurs passées pour ce devis ou cette commande client (phase 7A). */
  protected readonly commandesFournisseurs = signal<DocumentAchatResume[]>([]);
  /** Commandé et reçu chez les fournisseurs, par ligne (phase 7B). */
  protected readonly suiviAchats = signal<SuiviAchatVente[]>([]);
  /** Boîte « Commander aux fournisseurs » ouverte. */
  protected readonly commanderFournisseurs = signal(false);
  protected readonly etatAchat = libelleEtatAchat;
  protected readonly routeCommandeFournisseur = INFO_TYPE_ACHAT.commande_fournisseur.route;
  /** Devis accepté ou commande client en cours : ses fournitures se commandent aux fournisseurs. */
  protected readonly peutCommanderFournisseurs = computed(() => {
    const d = this.doc();
    return !!d && ((d.type === "devis" && d.etat === "accepte") || (d.type === "commande_client" && d.etat === "en_cours"));
  });

  /** Commandes créées : la carte « Commandes fournisseurs » est relue. */
  protected apresCommandes(): void {
    this.commanderFournisseurs.set(false);
    void this.chargerCommandesFournisseurs(this.id());
  }

  private async chargerCommandesFournisseurs(id: number): Promise<void> {
    try {
      const [commandes, suivi] = await Promise.all([this.achats.commandesDuDocumentVente(id), this.achats.suiviAchatsVente(id)]);
      this.commandesFournisseurs.set(commandes);
      this.suiviAchats.set(suivi);
    } catch {
      this.commandesFournisseurs.set([]);
      this.suiviAchats.set([]);
    }
  }

  /** « Fournisseur : commandé 15 u · reçu 10 u » sous la ligne ; les composants d'un ouvrage, un par un. */
  protected achatsDe(l: LigneVente): string | null {
    const liste = this.suiviAchats().filter((s) => s.ligneVenteId === l.id);
    if (!liste.length) return null;
    const q = (x: number, unite: string | null) => `${depuisUnites(x, DECIMALES.quantite)}${unite ? ` ${unite}` : ""}`;
    if (liste.length === 1 && liste[0].articleId === l.articleId) {
      const s = liste[0];
      return $localize`Fournisseur : commandé ${q(s.commande, s.unite)}:commande: · reçu ${q(s.recu, s.unite)}:recu:`;
    }
    const composants = liste
      .map((s) => $localize`:Commandes fournisseurs d'un composant d'ouvrage:${s.code ?? s.designation}:article: commandé ${q(s.commande, s.unite)}:commande:, reçu ${q(s.recu, s.unite)}:recu:`)
      .join(" · ");
    return $localize`Fournitures : ${composants}:composants:`;
  }

  /** Avancement des réceptions d'une commande fournisseur envoyée ou clôturée. */
  protected receptionDe(c: DocumentAchatResume): string | null {
    return c.reception && c.reception !== "sans_objet" && (c.etat === "envoyee" || c.etat === "cloturee") ? INFO_RECEPTION[c.reception].libelle : null;
  }

  /** Ligne configurée dont la configuration est affichée (étape C7a). */
  protected readonly configurationVue = signal<LigneVente | null>(null);

  /** Email envoyé : le document est relu (historique, versions, journal des envois). */
  protected apresEnvoi(d: DocumentDetail): void {
    this.envoiEmail.set(false);
    this.doc.set(d);
    this.version.update((v) => v + 1);
    this.versionFichiers.update((v) => v + 1);
  }

  /** Facture ou avoir transmis via PDP : rafraîchit l'état, le badge et le journal des transmissions. */
  protected apresEnvoiPdp(t: TransmissionPdp): void {
    this.envoiPdp.set(false);
    this.derniereTransmissionPdp.set(t);
    this.version.update((v) => v + 1);
    this.versionFichiers.update((v) => v + 1);
    void this.charger(t.documentId, false);
  }

  /** Bandeau de la plateforme d'un document émis (à transmettre, refusé, rejeté, avoir interne). */
  protected readonly rappel = computed(() => {
    const d = this.doc();
    return d?.etat === "emis" ? rappelPlateforme(d) : null;
  });
  /** Motif du refus ou du rejet, tel que la plateforme l'a donné. */
  protected readonly motifPlateforme = computed(() => {
    const d = this.doc();
    return d?.plateforme === "refusee" || d?.plateforme === "rejetee" ? (this.derniereTransmissionPdp()?.erreur ?? null) : null;
  });
  protected readonly classesRappel = {
    info: "border-sky-200 bg-sky-50 text-sky-900",
    ambre: "border-amber-200 bg-amber-50 text-amber-900",
    rose: "border-rose-200 bg-rose-50 text-rose-800",
    gris: "border-zinc-200 bg-zinc-50 text-zinc-700",
  };

  /** Facture refusée ou rejetée : l'avoir d'annulation (interne), proposé sous l'en-tête. */
  protected preparerAvoirInterne(): void {
    this.natureAvoir = "annulation";
    this.transition.set("avoir");
    window.scrollTo({ top: 0, behavior: "smooth" });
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
  protected readonly nomLangue = (code: Langue) => infoLangue(code).nom;
  protected readonly aujourdHui = aujourdHui();

  protected readonly infoLivraison = INFO_LIVRAISON;
  protected readonly badgeCircuit = badgeCircuit;

  protected readonly onglets = computed<Onglet[]>(() => {
    const d = this.doc();
    if (!d) return [];
    return [
      { id: "document", libelle: this.info.libelle, nombre: d.lignes.filter((l) => l.totalHt !== null && l.type !== "sous_total").length },
      ...(this.info.mentions ? [{ id: "mentions", libelle: $localize`Mentions légales`, nombre: d.mentions.length }] : []),
      ...(d.paiement || d.credit ? [{ id: "reglements", libelle: $localize`:règlement client|Onglet de la fiche d'un document:Règlements`, nombre: d.paiement?.affectations.length ?? d.credit?.imputations.length }] : []),
      ...(d.type === "devis" || d.type === "commande_client" ? [{ id: "echeancier", libelle: $localize`:Onglet de la fiche d'un document:Échéancier` }] : []),
      { id: "fichiers", libelle: $localize`:Onglet de la fiche d'un document:Fichiers` },
      { id: "historique", libelle: $localize`:Onglet de la fiche d'un document:Historique` },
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

  /** `actualiser` : un document en cours auprès de la plateforme fait actualiser les statuts. */
  private async charger(id: number, actualiser = true): Promise<void> {
    try {
      const d = await this.service.lire(id);
      this.doc.set(d);
      if (actualiser && d.plateforme === "en_cours") void this.actualiserPlateforme(id);
      if (d.type === "devis" || d.type === "commande_client") void this.chargerCommandesFournisseurs(id);
      else {
        this.commandesFournisseurs.set([]);
        this.suiviAchats.set([]);
      }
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

  /** Statuts de la plateforme (au plus toutes les deux minutes) ; relit la fiche si un état a changé. */
  private async actualiserPlateforme(id: number): Promise<void> {
    if (await this.pdp.actualiserSiBesoin()) await this.charger(id, false);
  }

  protected quantite(l: LigneVente): string {
    // Une déduction d'acompte n'a qu'un montant.
    return l.type === "deduction" ? "" : depuisUnites(l.quantite, DECIMALES.quantite);
  }

  protected prix(l: LigneVente): number {
    return l.prixUnitaire / 10_000;
  }

  protected remise(l: LigneVente): string {
    return l.remise ? this.pourcent(l.remise) : "";
  }

  protected taux(l: LigneVente): string {
    return l.tauxTvaId === null ? "-" : this.pourcent(l.tauxTva);
  }

  /** Centièmes de % → « 5,5 % » (place du signe selon la langue). */
  protected pourcent(centiemes: number): string {
    return $localize`:Pourcentage:${depuisUnites(centiemes, DECIMALES.pourcentage)}:valeur: %`;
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
      this.notifications.erreur($localize`Le devis ne peut pas être finalisé : ${d.blocages.join(" ; ")}:blocages:`);
      return;
    }
    const attention = d.avertissements.join(" ; ");
    const ok = await this.confirmation.confirmer({
      titre: this.info.textes.finaliser(d.numero ?? ""),
      message: attention
        ? $localize`Les mentions légales et l'identité de votre entreprise sont figées sur le document, prêt à être envoyé au client. Il reste modifiable jusqu'à sa réponse. Points d'attention : ${attention}:avertissements:`
        : $localize`Les mentions légales et l'identité de votre entreprise sont figées sur le document, prêt à être envoyé au client. Il reste modifiable jusqu'à sa réponse.`,
      libelleConfirmer: $localize`:Bouton qui finalise un devis:Finaliser`,
    });
    if (ok) await this.executer(() => this.service.changerEtat(d.id, "finaliser"), $localize`:accord avec « devis »|:${d.numero}:numero: est prêt à être envoyé.`);
  }

  protected async accepter(): Promise<void> {
    const d = this.doc();
    if (d) await this.executer(() => this.service.changerEtat(d.id, "accepter", { date: this.dateAcceptation }), $localize`:accord avec « devis »|:${d.numero}:numero: est accepté.`);
  }

  protected async refuser(): Promise<void> {
    const d = this.doc();
    if (d) await this.executer(() => this.service.changerEtat(d.id, "refuser", { motif: this.motifRefus }), $localize`:accord avec « devis »|:${d.numero}:numero: est refusé.`);
  }

  protected async reouvrir(): Promise<void> {
    const d = this.doc();
    if (!d) return;
    const message =
      d.type !== "devis"
        ? $localize`La commande repasse « En cours » : ses quantités restant à livrer sont de nouveau attendues.`
        : d.etat === "en_attente"
          ? $localize`Le devis repasse « En cours » : ses mentions ne sont plus figées.`
          : $localize`Le devis repasse « En attente » de la réponse du client.`;
    const ok = await this.confirmation.confirmer({
      titre: $localize`Rouvrir ${d.numero}:numero: ?`,
      message,
      libelleConfirmer: $localize`:Bouton qui rouvre un document:Rouvrir`,
    });
    const succes =
      d.type === "devis"
        ? $localize`:accord avec « devis »|:${d.numero}:numero: est rouvert.`
        : $localize`:accord avec « commande »|:${d.numero}:numero: est rouverte.`;
    if (ok) await this.executer(() => this.service.changerEtat(d.id, "reouvrir"), succes);
  }

  /** Devis → commande (ouvre la commande), commande → bon de livraison (ouvre le bon à ajuster). */
  protected async transformer(vers: TypeDocument): Promise<void> {
    const d = this.doc();
    if (!d) return;
    const versCommande = vers === "commande_client";
    const ok = await this.confirmation.confirmer(
      versCommande
        ? {
            titre: $localize`Créer la commande du devis ${d.numero}:numero: ?`,
            message:
              d.etat === "en_attente"
                ? $localize`Le devis est accepté aujourd'hui et ses lignes sont reprises dans une nouvelle commande.`
                : $localize`Les lignes du devis sont reprises dans une nouvelle commande.`,
            libelleConfirmer: $localize`Créer la commande`,
          }
        : {
            titre: $localize`Créer un bon de livraison pour ${d.numero}:numero: ?`,
            message: $localize`Les marchandises restant à livrer sont reprises dans un bon de livraison en préparation. Ajustez ensuite les quantités réellement livrées.`,
            libelleConfirmer: $localize`Créer le bon de livraison`,
          },
    );
    if (!ok) return;
    this.envoi.set(true);
    try {
      const nouveau = await this.service.transformer(d.id, vers);
      const info = INFO_TYPE_DOCUMENT[vers];
      this.notifications.succes(info.textes.creeDepuis(nouveau.numero ?? "", d.numero ?? ""));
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
        titre: $localize`:clôture d'une commande|:Clôturer la commande ${d.numero}:numero: ?`,
        message: $localize`:clôture d'une commande|:Les quantités restant à livrer sont abandonnées : elles disparaissent des éléments en attente de livraison. Vous pourrez rouvrir la commande.`,
        libelleConfirmer: $localize`:clôture d'une commande|Bouton:Clôturer`,
        succes: $localize`:accord avec « commande »|clôture d'une commande:${d.numero}:numero: est clôturée.`,
      },
      annuler: {
        titre: $localize`:annuler un document|:Annuler la commande ${d.numero}:numero: ?`,
        message: $localize`:annuler un document|:Rien n'a été livré. La commande reste dans la liste, marquée « Annulée » ; son devis peut recevoir une nouvelle commande.`,
        libelleConfirmer: $localize`:annuler un document|:Annuler la commande`,
        succes: $localize`:accord avec « commande »|annuler un document:${d.numero}:numero: est annulée.`,
      },
      valider: {
        titre: $localize`Valider la livraison ${d.numero}:numero: ?`,
        message: $localize`Les quantités de ce bon sont comptées comme livrées sur la commande. Il ne sera plus modifiable (vous pourrez le dévalider).`,
        libelleConfirmer: $localize`:Bouton qui valide un bon de livraison:Valider`,
        succes: $localize`:accord avec « bon de livraison »|:${d.numero}:numero: est validé.`,
      },
      devalider: {
        titre: $localize`Dévalider ${d.numero}:numero: ?`,
        message: $localize`Le bon repasse en préparation : ses quantités ne sont plus comptées comme livrées, et il redevient modifiable.`,
        libelleConfirmer: $localize`:Bouton qui dévalide un bon de livraison:Dévalider`,
        succes: $localize`:accord avec « bon de livraison »|:${d.numero}:numero: est de nouveau en préparation.`,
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
      await this.ouvrirFacture(f, d.type !== "bon_livraison", $localize`Facture en brouillon créée pour ${d.numero}:numero:.`);
    });
  }

  protected async facturerAcompte(): Promise<void> {
    const d = this.doc();
    if (!d) return;
    const decimales = this.acompteMode === "montant" ? DECIMALES.montant : DECIMALES.pourcentage;
    const valeur = versUnites(this.acompteValeur, decimales);
    if (!valeur || valeur <= 0) {
      this.notifications.erreur($localize`Indiquez le montant ou le pourcentage de l'acompte.`);
      return;
    }
    await this.essayer(async () => {
      const f = await this.service.facturer(d.id, {
        nature: "acompte",
        acomptePourcent: this.acompteMode === "pourcentage" ? valeur : null,
        acompteMontantTtc: this.acompteMode === "montant" ? valeur : null,
      });
      await this.ouvrirFacture(f, false, $localize`Facture d'acompte en brouillon créée pour ${d.numero}:numero:.`);
    });
  }

  protected async facturerSituation(): Promise<void> {
    const d = this.doc();
    if (!d) return;
    const avancement = this.avancementGlobal.trim() ? versUnites(this.avancementGlobal, DECIMALES.pourcentage) : null;
    await this.essayer(async () => {
      const f = await this.service.facturer(d.id, { nature: "situation", avancement });
      await this.ouvrirFacture(f, true, $localize`Situation n° ${f.situationNumero}:numero: en brouillon : indiquez l'avancement de chaque ligne.`);
    });
  }

  protected async facturerSolde(): Promise<void> {
    const d = this.doc();
    if (!d) return;
    const ok = await this.confirmation.confirmer({
      titre: $localize`:facture de solde|:Facturer le solde de ${d.numero}:numero: ?`,
      message: $localize`:facture de solde|:La facture de solde reprend tout ce qui reste à facturer et déduit les acomptes émis.`,
      libelleConfirmer: $localize`:facture de solde|:Facturer le solde`,
    });
    if (ok) {
      await this.essayer(async () => {
        const f = await this.service.facturer(d.id, { nature: "solde" });
        await this.ouvrirFacture(f, false, $localize`:facture de solde|:Facture de solde en brouillon créée pour ${d.numero}:numero:.`);
      });
    }
  }

  protected async emettre(): Promise<void> {
    const d = this.doc();
    if (!d) return;
    await this.executer(() => this.service.emettre(d.id, this.dateEmission), this.info.textes.emis);
    // Une facture à une entreprise ou à un organisme public : rappel de la transmission.
    const e = this.doc();
    if (e?.etat === "emis" && e.circuit && e.plateforme === "non_transmise") {
      const obligatoire = transmissionObligatoire(e.circuit, e.date);
      const numero = e.numero ?? "";
      const texte =
        e.type === "avoir"
          ? obligatoire
            ? $localize`:avoir (document)|:Avoir ${numero}:numero: à transmettre par la plateforme agréée.`
            : $localize`:avoir (document)|:Avoir ${numero}:numero: à transmettre par la plateforme agréée (obligatoire à partir du 1er septembre 2027).`
          : obligatoire
            ? $localize`Facture ${numero}:numero: à transmettre par la plateforme agréée.`
            : $localize`Facture ${numero}:numero: à transmettre par la plateforme agréée (obligatoire à partir du 1er septembre 2027).`;
      this.notifications.info(
        texte,
        e.actions.includes("envoyer_pdp") ? { libelle: $localize`Envoyer via PDP`, executer: () => this.envoiPdp.set(true) } : undefined,
      );
    }
  }

  protected async crediter(): Promise<void> {
    const d = this.doc();
    if (!d) return;
    await this.essayer(async () => {
      const avoir = await this.service.crediter(d.id, this.natureAvoir);
      await this.ouvrirFacture(avoir, this.natureAvoir === "partiel", $localize`:avoir (document)|:Avoir en brouillon créé sur ${d.numero}:numero:.`);
    });
  }

  protected async dupliquer(): Promise<void> {
    const d = this.doc();
    if (!d) return;
    try {
      const copie = await this.service.dupliquer(d.id);
      this.notifications.succes(this.info.textes.copieCreee(copie.numero ?? "", d.numero ?? ""));
      await this.router.navigate([this.info.route, copie.id]);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }

  protected async supprimer(): Promise<void> {
    const d = this.doc();
    if (!d) return;
    const ok = await this.confirmation.confirmer({
      titre: d.numero ? $localize`Supprimer ${d.numero}:numero: ?` : $localize`Supprimer ce brouillon ?`,
      message: $localize`Le document de ${d.clientNom}:client: sera supprimé définitivement. Son numéro ne sera pas réattribué.`,
      libelleConfirmer: $localize`:Bouton qui supprime:Supprimer`,
      danger: true,
    });
    if (!ok) return;
    try {
      await this.service.supprimer(d.id);
      this.notifications.succes(d.numero ? this.info.textes.supprime(d.numero) : $localize`Le brouillon a été supprimé.`);
      await this.router.navigateByUrl(this.info.route);
    } catch (e) {
      this.notifications.erreur(versErreurApp(e).message);
    }
  }
}
