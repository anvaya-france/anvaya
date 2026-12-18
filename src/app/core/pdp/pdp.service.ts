import { Injectable, inject } from "@angular/core";

import { NotificationService } from "../../shared/ui/notifications";
import { appeler, baseDisponible } from "../commande";
import {
  ActualisationPdp,
  ChangementPdp,
  ElementEreporting,
  RegimeDeclaration,
  ResultatDeclaration,
  ResultatRegime,
  TableauEreporting,
  ParametresPdp,
  PreparationEnvoiPdp,
  RapportValidationPdp,
  ResultatAnnuairePdp,
  ResultatTestPdp,
  SaisieParametresPdp,
  SuiviPlateforme,
  TransmissionPdp,
  messageChangement,
} from "./pdp.model";
import {
  FactureRecue,
  FactureRecueResume,
  FournisseurPropose,
  ReceptionPdp,
  SaisieReponseRecue,
  messageReception,
} from "./reception.model";
import { Apercu } from "../impression/impression.service";
import { DocumentAchat } from "../achats/achats.model";

/** Délai entre deux actualisations automatiques (à l'ouverture d'un écran). */
const INTERVALLE_ACTUALISATION = 2 * 60_000;

/** Service d'accès aux commandes Tauri PDP (Super PDP). */
@Injectable({ providedIn: "root" })
export class PdpService {
  readonly disponible = baseDisponible;

  lireParametres = () => appeler<ParametresPdp>("lire_parametres_pdp");

  enregistrerParametres = (saisie: SaisieParametresPdp) =>
    appeler<ParametresPdp>("enregistrer_parametres_pdp", { saisie });

  effacerSecret = () => appeler<ParametresPdp>("effacer_secret_pdp");

  testerConnexion = () => appeler<ResultatTestPdp>("tester_connexion_pdp");

  preparerEnvoi = (documentId: number) =>
    appeler<PreparationEnvoiPdp>("preparer_envoi_pdp", { documentId });

  verifierAnnuaire = (documentId: number) =>
    appeler<ResultatAnnuairePdp>("verifier_annuaire_pdp", { documentId });

  validerFacturx = (documentId: number) =>
    appeler<RapportValidationPdp>("valider_facturx_pdp", { documentId });

  envoyerDocument = (
    documentId: number,
    options?: { forcerDoublon?: boolean; desactiverPrecontrole?: boolean },
  ) =>
    appeler<TransmissionPdp>("envoyer_document_pdp", {
      documentId,
      forcerDoublon: options?.forcerDoublon ?? false,
      desactiverPrecontrole: options?.desactiverPrecontrole ?? null,
    });

  actualiserStatut = (transmissionId: number) =>
    appeler<TransmissionPdp>("actualiser_statut_pdp", { transmissionId });

  listerTransmissions = (documentId: number) =>
    appeler<TransmissionPdp[]>("lister_transmissions_pdp", { documentId });

  private readonly notifications = inject(NotificationService);
  private derniereActualisation = 0;

  listerATransmettre = () => appeler<SuiviPlateforme>("lister_a_transmettre_pdp");

  /** E-reporting (étape 12C) : ce qui est à déclarer entre deux jours (AAAA-MM-JJ). */
  listerEreporting = (du: string, au: string) => appeler<TableauEreporting>("lister_ereporting_pdp", { du, au });

  ereportingDocument = (documentId: number) => appeler<ElementEreporting[]>("ereporting_document_pdp", { documentId });

  transmettreEreporting = (cles: string[]) => appeler<ResultatDeclaration[]>("transmettre_ereporting_pdp", { cles });

  /** Enregistre le régime (`null` : retransmet seulement celui en place) et le transmet à Super PDP. */
  enregistrerRegime = (regime: RegimeDeclaration | null) => appeler<ResultatRegime>("enregistrer_regime_pdp", { regime });

  /** Préférences : le régime de TVA déclaré et l'option sur les débits. */
  lireRegime = () => appeler<{ regime: RegimeDeclaration | null; tvaSurDebits: boolean }>("lire_regime_pdp");

  /** Préférences : l'adresse de réception de l'entreprise (0225:SIREN) à l'annuaire. */
  verifierReception = () => appeler<ResultatAnnuairePdp>("verifier_reception_pdp");

  /** Ce que Super PDP enverra à l'administration pour la période de cette date (XML) ; `BY` : nos achats. */
  apercuEreporting = (date: string, kind: "transaction" | "payment", roleCode: "SE" | "BY" = "SE") =>
    appeler<string>("apercu_ereporting_pdp", { date, kind, roleCode });

  // Factures reçues des fournisseurs (étape 7E).
  private derniereReception = 0;
  /** Lecture en cours : un second appel l'attend au lieu de tout relire en même temps. */
  private receptionEnCours: Promise<ReceptionPdp> | null = null;

  listerRecues = () => appeler<FactureRecueResume[]>("lister_factures_recues_pdp");
  lireRecue = (id: number) => appeler<FactureRecue>("lire_facture_recue_pdp", { id });
  apercuFichierRecu = (fichierId: number) => appeler<Apercu>("apercu_fichier_recu_pdp", { fichierId });
  enregistrerFichierRecu = (fichierId: number, chemin: string) => appeler<void>("enregistrer_fichier_recu_pdp", { fichierId, chemin });
  fournisseurPropose = (id: number) => appeler<FournisseurPropose>("fournisseur_propose_pdp", { id });
  lierFournisseurRecu = (id: number, fournisseurId: number) => appeler<FactureRecue>("lier_fournisseur_recu_pdp", { id, fournisseurId });
  /** « Enregistrer la facture d'achat » : la facture fournisseur préremplie, en brouillon. */
  enregistrerRecue = (id: number) => appeler<DocumentAchat>("enregistrer_facture_recue_pdp", { id });
  /** Envoyé à la plateforme sur ce seul clic. */
  repondreRecue = (id: number, saisie: SaisieReponseRecue) => appeler<FactureRecue>("repondre_facture_recue_pdp", { id, saisie });

  /** « Actualiser » : les nouvelles factures reçues et leurs statuts ; une nouvelle est notifiée. */
  synchroniserRecues(): Promise<ReceptionPdp> {
    this.derniereReception = Date.now();
    this.receptionEnCours ??= appeler<ReceptionPdp>("synchroniser_factures_recues_pdp")
      .then((r) => {
        const message = messageReception(r);
        if (message) this.notifications.info(message);
        return r;
      })
      .finally(() => (this.receptionEnCours = null));
    return this.receptionEnCours;
  }

  /**
   * À l'ouverture des factures reçues, des factures fournisseurs ou des factures à payer : au plus
   * une fois toutes les deux minutes, et rien si Super PDP n'est pas configuré. Vrai si une facture
   * est arrivée ou a changé.
   */
  async synchroniserRecuesSiBesoin(): Promise<boolean> {
    if (!this.disponible || Date.now() - this.derniereReception < INTERVALLE_ACTUALISATION) return false;
    this.derniereReception = Date.now();
    try {
      if (!(await this.lireParametres()).configure) return false;
      const r = await this.synchroniserRecues();
      return r.nouvelles + r.misesAJour > 0;
    } catch {
      return false;
    }
  }

  /** « Actualiser les statuts » : toutes les factures en un appel ; les changements sont notifiés. */
  async actualiserStatuts(): Promise<ActualisationPdp> {
    this.derniereActualisation = Date.now();
    const r = await appeler<ActualisationPdp>("actualiser_statuts_pdp");
    this.notifier(r.changements);
    const recues = r.recues ? messageReception(r.recues) : null;
    if (recues) this.notifications.info(recues);
    return r;
  }

  /**
   * À l'ouverture d'une liste de factures ou d'une fiche : au plus une fois toutes les deux minutes,
   * et rien si Super PDP n'est pas configuré (pas de tâche de fond). Vrai si un état a changé.
   */
  async actualiserSiBesoin(): Promise<boolean> {
    if (!this.disponible || Date.now() - this.derniereActualisation < INTERVALLE_ACTUALISATION) return false;
    this.derniereActualisation = Date.now();
    try {
      if (!(await this.lireParametres()).configure) return false;
      return (await this.actualiserStatuts()).changements.length > 0;
    } catch {
      return false;
    }
  }

  /** Refus et rejets un par un (trois au plus), le reste en un seul message. */
  private notifier(changements: ChangementPdp[]): void {
    const messages = changements.map(messageChangement);
    const montres = messages.filter((m) => m.type === "erreur").slice(0, 3);
    for (const m of montres) this.notifications.erreur(m.message);
    const reste = messages.filter((m) => !montres.includes(m));
    if (reste.length === 1) {
      const m = reste[0];
      if (m.type === "succes") this.notifications.succes(m.message);
      else if (m.type === "erreur") this.notifications.erreur(m.message);
      else this.notifications.info(m.message);
    } else if (reste.length > 1) {
      const n = reste.length;
      this.notifications.info(
        montres.length
          ? $localize`${n}:nombre: autres documents ont changé d'état auprès de la plateforme.`
          : $localize`${n}:nombre: documents ont changé d'état auprès de la plateforme.`,
      );
    }
  }
}
