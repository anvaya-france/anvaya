import { Injectable } from "@angular/core";

import { appeler, baseDisponible } from "../commande";
import { EnvoiEmail, PreparationEnvoi, SaisieEnvoi } from "../email/email.model";
import { Apercu } from "../impression/impression.service";
import {
  ActionAchat,
  AvoirDisponible,
  CompteFournisseur,
  EcheanceFournisseur,
  PaiementDetail,
  PaiementResume,
  ResultatPaiement,
  SaisiePaiement,
  SaisieRemboursement,
  SaisieVirement,
  VirementSepa,
  DemandeCommandes,
  DocumentAchat,
  DocumentAchatResume,
  ElementARecevoir,
  LigneAchatPreparee,
  PropositionCommandes,
  SaisieAchat,
  SuiviAchatVente,
  TypeAchat,
} from "./achats.model";

/** Commandes Tauri des documents d'achat (phase 7). */
@Injectable({ providedIn: "root" })
export class AchatsService {
  readonly disponible = baseDisponible;

  lister = (typeDocument: TypeAchat) => appeler<DocumentAchatResume[]>("lister_documents_achat", { typeDocument });
  lire = (id: number) => appeler<DocumentAchat>("lire_document_achat", { id });
  creer = (saisie: SaisieAchat) => appeler<DocumentAchat>("creer_document_achat", { saisie });
  modifier = (id: number, saisie: SaisieAchat) => appeler<DocumentAchat>("modifier_document_achat", { id, saisie });
  supprimer = (id: number) => appeler<void>("supprimer_document_achat", { id });
  changerEtat = (id: number, action: ActionAchat, motif: string | null = null) =>
    appeler<DocumentAchat>("changer_etat_document_achat", { id, action, motif });
  accepterDemande = (id: number) => appeler<DocumentAchat>("accepter_demande_prix", { id });
  dupliquer = (id: number) => appeler<DocumentAchat>("dupliquer_document_achat", { id });
  preparerLigne = (fournisseurId: number | null, articleId: number) =>
    appeler<LigneAchatPreparee>("preparer_ligne_achat", { fournisseurId, articleId });
  proposerCommandes = (documentVenteId: number) => appeler<PropositionCommandes>("proposer_commandes_fournisseurs", { documentVenteId });
  creerCommandes = (demande: DemandeCommandes) => appeler<DocumentAchatResume[]>("creer_commandes_fournisseurs", { demande });
  commandesDuDocumentVente = (documentVenteId: number) => appeler<DocumentAchatResume[]>("commandes_du_document_vente", { documentVenteId });
  /** Commandé et reçu pour les lignes d'un devis ou d'une commande client. */
  suiviAchatsVente = (documentVenteId: number) => appeler<SuiviAchatVente[]>("suivi_achats_vente", { documentVenteId });
  /** Réception en brouillon de ce qui reste à recevoir sur la commande. */
  receptionner = (id: number) => appeler<DocumentAchat>("receptionner_commande", { id });
  /** `confirmer` : recevoir plus que commandé est voulu (sinon erreur sur le champ `depassement`). */
  validerReception = (id: number, confirmer = false) => appeler<DocumentAchat>("valider_reception", { id, confirmer });
  elementsARecevoir = () => appeler<ElementARecevoir[]>("elements_a_recevoir");
  /** Facture en brouillon des réceptions validées (un seul fournisseur). */
  facturerReceptions = (ids: number[]) => appeler<DocumentAchat>("facturer_receptions", { ids });
  /** Facture en brouillon de ce qui reste à facturer sur la commande. */
  facturerCommande = (id: number) => appeler<DocumentAchat>("facturer_commande_fournisseur", { id });
  enregistrerFacture = (id: number) => appeler<DocumentAchat>("enregistrer_facture_achat", { id });
  crediterFacture = (id: number) => appeler<DocumentAchat>("crediter_facture_achat", { id });
  mettreAJourPrix = (id: number, lignes: number[]) => appeler<DocumentAchat>("mettre_a_jour_prix_achat", { id, lignes });
  /** Joint la facture du fournisseur (PDF ou image) lue à `chemin`. */
  joindrePiece = (id: number, chemin: string) => appeler<DocumentAchat>("joindre_piece_achat", { id, chemin });
  echeanceFacture = (fournisseurId: number, date: string) => appeler<string | null>("echeance_facture_achat", { fournisseurId, date });

  // Paiements fournisseurs et virements SEPA (7D)
  echeancesOuvertes = (fournisseurId: number | null = null) => appeler<EcheanceFournisseur[]>("echeances_fournisseurs_ouvertes", { fournisseurId });
  avoirsDisponibles = (fournisseurId: number) => appeler<AvoirDisponible[]>("avoirs_fournisseur_disponibles", { fournisseurId });
  payer = (saisie: SaisiePaiement) => appeler<ResultatPaiement>("payer_fournisseur", { saisie });
  listerPaiements = (fournisseurId: number | null = null) => appeler<PaiementResume[]>("lister_paiements_fournisseurs", { fournisseurId });
  lirePaiement = (id: number) => appeler<PaiementDetail>("lire_paiement_fournisseur", { id });
  supprimerPaiement = (id: number) => appeler<void>("supprimer_paiement_fournisseur", { id });
  debiter = (id: number, date: string | null) => appeler<PaiementDetail>("debiter_paiement_fournisseur", { id, date });
  rembourser = (saisie: SaisieRemboursement) => appeler<PaiementDetail>("rembourser_avoir_fournisseur", { saisie });
  compte = (fournisseurId: number, au: string | null = null) => appeler<CompteFournisseur>("compte_fournisseur", { fournisseurId, au });
  preparerVirement = (saisie: SaisieVirement) => appeler<VirementSepa>("preparer_virement_sepa", { saisie });
  listerVirements = () => appeler<VirementSepa[]>("lister_virements_sepa");
  lireVirement = (id: number) => appeler<VirementSepa>("lire_virement_sepa", { id });
  enregistrerFichierVirement = (id: number, chemin: string) => appeler<void>("enregistrer_fichier_virement", { id, chemin });
  marquerExporte = (id: number) => appeler<VirementSepa>("marquer_virement_exporte", { id });
  supprimerVirement = (id: number) => appeler<void>("supprimer_virement_sepa", { id });
  apercu = (id: number) => appeler<Apercu>("apercu_document_achat", { id });
  apercuFichier = (fichierId: number) => appeler<Apercu>("apercu_fichier_achat", { fichierId });
  preparerEnvoi = (id: number, modeleId: number | null = null) => appeler<PreparationEnvoi>("preparer_envoi_achat", { id, modeleId });
  envoyer = (id: number, envoi: SaisieEnvoi) => appeler<DocumentAchat>("envoyer_document_achat", { id, envoi });
  listerEnvois = (id: number) => appeler<EnvoiEmail[]>("lister_envois_achat", { id });
}
