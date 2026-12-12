import { Injectable } from "@angular/core";

import { appeler, baseDisponible } from "../commande";
import {
  ParametresPdp,
  PreparationEnvoiPdp,
  RapportValidationPdp,
  ResultatAnnuairePdp,
  ResultatTestPdp,
  SaisieParametresPdp,
  TransmissionPdp,
} from "./pdp.model";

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
}
