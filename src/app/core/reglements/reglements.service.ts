import { Injectable } from "@angular/core";

import { appeler, baseDisponible } from "../commande";
import type { PreparationEnvoi, SaisieEnvoi } from "../email/email.model";
import type { Apercu } from "../impression/impression.service";
import {
  BalanceAgee,
  CreditLibre,
  Debiteur,
  EcheanceOuverte,
  RemboursementResume,
  RemiseDetail,
  RemiseResume,
  SaisieRemboursement,
  SaisieRemise,
  ParametresReglements,
  ReglementDetail,
  ModeReleve,
  ReglementResume,
  ReleveClient,
  SaisieAffectation,
  SaisieReglement,
  SituationClient,
  SituationCompte,
} from "./reglements.model";

/** Accès aux règlements clients (commandes Rust de src-tauri/src/reglements). */
@Injectable({ providedIn: "root" })
export class ReglementsService {
  readonly disponible = baseDisponible;

  lister = (clientId: number | null = null, moyen: string | null = null) => appeler<ReglementResume[]>("lister_reglements", { clientId, moyen });
  lire = (id: number) => appeler<ReglementDetail>("lire_reglement", { id });
  creer = (saisie: SaisieReglement) => appeler<ReglementDetail>("creer_reglement", { saisie });
  /** Nouvelle répartition sur les factures (et remarque, acompte rattaché) : ce qui a été reçu ne change pas. */
  repartir = (id: number, saisie: SaisieReglement) => appeler<ReglementDetail>("repartir_reglement", { id, saisie });
  /** Annule le règlement (erreur de saisie, avec le motif) et le remplace par la saisie : renvoie le nouveau. */
  corriger = (id: number, saisie: SaisieReglement, motif: string) => appeler<ReglementDetail>("corriger_reglement", { id, saisie, motif });
  /** Annule un règlement saisi par erreur : il reste, ne compte plus. */
  annuler = (id: number, motif: string) => appeler<ReglementDetail>("annuler_reglement", { id, motif });

  /** Échéances restant à payer : de tous les clients, ou d'un seul (`saufReglement` : ce qu'il affecte déjà compte comme dû). */
  echeancesOuvertes = (clientId: number | null = null, saufReglement: number | null = null) =>
    appeler<EcheanceOuverte[]>("lister_echeances_ouvertes", { clientId, saufReglement });

  situationClient = (clientId: number) => appeler<SituationClient>("situation_client", { clientId });
  imputerAvoir = (avoirId: number, imputations: SaisieAffectation[]) => appeler<void>("imputer_avoir", { avoirId, imputations });

  /** Règlement rejeté (chèque impayé…) : les factures qu'il réglait redeviennent dues. */
  rejeter = (id: number, date: string, motif: string) => appeler<ReglementDetail>("rejeter_reglement", { id, date, motif });

  // --- Remises de chèques ----------------------------------------------------------------
  chequesARemettre = (remise: number | null = null) => appeler<ReglementResume[]>("lister_cheques_a_remettre", { remise });
  listerRemises = () => appeler<RemiseResume[]>("lister_remises_cheques");
  lireRemise = (id: number) => appeler<RemiseDetail>("lire_remise_cheques", { id });
  creerRemise = (saisie: SaisieRemise) => appeler<RemiseDetail>("creer_remise_cheques", { saisie });
  modifierRemise = (id: number, saisie: SaisieRemise) => appeler<RemiseDetail>("modifier_remise_cheques", { id, saisie });
  supprimerRemise = (id: number) => appeler<void>("supprimer_remise_cheques", { id });
  validerRemise = (id: number) => appeler<RemiseDetail>("valider_remise_cheques", { id });

  // --- Remboursements ----------------------------------------------------------------------
  creditsClients = (clientId: number | null = null) => appeler<CreditLibre[]>("lister_credits_clients", { clientId });
  listerRemboursements = () => appeler<RemboursementResume[]>("lister_remboursements");
  creerRemboursement = (saisie: SaisieRemboursement) => appeler<RemboursementResume>("creer_remboursement", { saisie });
  /** Annule un remboursement saisi par erreur : le crédit redevient libre. */
  annulerRemboursement = (id: number, motif: string) => appeler<RemboursementResume>("annuler_remboursement", { id, motif });

  // --- Relevés et états (à une date) ---------------------------------------------------------
  releve = (clientId: number, du: string, au: string) => appeler<ReleveClient>("releve_client", { clientId, du, au });
  situationCompte = (clientId: number, au: string) => appeler<SituationCompte>("situation_compte", { clientId, au });
  apercuReleve = (clientId: number, mode: ModeReleve, du: string | null, au: string) =>
    appeler<Apercu>("apercu_releve", { clientId, mode, du, au });
  preparerEnvoiReleve = (clientId: number, mode: ModeReleve, au: string) =>
    appeler<PreparationEnvoi>("preparer_envoi_releve", { clientId, mode, au });
  envoyerReleve = (clientId: number, mode: ModeReleve, du: string | null, au: string, envoi: SaisieEnvoi) =>
    appeler<void>("envoyer_releve", { clientId, mode, du, au, envoi });
  balanceAgee = (au: string) => appeler<BalanceAgee>("balance_agee", { au });
  apercuBalanceAgee = (au: string) => appeler<Apercu>("apercu_balance_agee", { au });
  debiteurs = (au: string) => appeler<Debiteur[]>("lister_debiteurs", { au });
  apercuDebiteurs = (au: string) => appeler<Apercu>("apercu_debiteurs", { au });

  lireParametres = () => appeler<ParametresReglements>("lire_parametres_reglements");
  enregistrerParametres = (parametres: ParametresReglements) =>
    appeler<ParametresReglements>("enregistrer_parametres_reglements", { parametres });
}
