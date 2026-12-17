import { Injectable } from "@angular/core";

import { appeler, baseDisponible } from "../commande";
import {
  AFacturer,
  Action,
  CodeColle,
  ContexteLignes,
  DemandeFacture,
  DemandeLigne,
  Echeance,
  EcheanceListe,
  NatureAvoir,
  DocumentDetail,
  DocumentResume,
  ElementALivrer,
  InfosClientDocument,
  LigneDeCode,
  LignePreparee,
  SaisieDocument,
  TableauDeBord,
  TypeDocument,
} from "./ventes.model";

/** Accès aux documents de vente (commandes Rust de src-tauri/src/ventes). */
@Injectable({ providedIn: "root" })
export class VentesService {
  readonly disponible = baseDisponible;

  lister = (typeDocument: TypeDocument) => appeler<DocumentResume[]>("lister_documents_vente", { typeDocument });
  lire = (id: number) => appeler<DocumentDetail>("lire_document_vente", { id });
  /** « Mon Tableau » : indicateurs des devis, derniers devis et activité récente. */
  tableauDeBord = () => appeler<TableauDeBord>("lire_tableau_de_bord");

  /** Formulaire d'un nouveau document : vide, pour un client, ou copié d'un autre. */
  preparer = (typeDocument: TypeDocument, clientId: number | null = null, depuis: number | null = null) =>
    appeler<SaisieDocument>("preparer_document_vente", { typeDocument, clientId, depuis });

  infosClient = (clientId: number) => appeler<InfosClientDocument>("infos_client_document", { clientId });

  preparerLignes = (contexte: ContexteLignes, demandes: DemandeLigne[]) =>
    appeler<LignePreparee[]>("preparer_lignes_vente", { contexte, demandes });
  /** Lignes configurées depuis une liste de codes collée (étape U5). */
  preparerLignesCodes = (contexte: ContexteLignes, codes: CodeColle[]) => appeler<LigneDeCode[]>("preparer_lignes_codes", { contexte, codes });

  creer = (saisie: SaisieDocument) => appeler<DocumentDetail>("creer_document_vente", { saisie });
  modifier = (id: number, saisie: SaisieDocument) => appeler<DocumentDetail>("modifier_document_vente", { id, saisie });
  supprimer = (id: number) => appeler<void>("supprimer_document_vente", { id });
  dupliquer = (id: number) => appeler<DocumentDetail>("dupliquer_document_vente", { id });

  changerEtat = (id: number, action: Action, details: { date?: string | null; motif?: string | null } | null = null) =>
    appeler<DocumentDetail>("changer_etat_document_vente", { id, action, details });

  /** Devis → commande, commande → bon de livraison : le nouveau document est enregistré aussitôt. */
  transformer = (id: number, vers: TypeDocument) => appeler<DocumentDetail>("transformer_document_vente", { id, vers });

  listerElementsALivrer = () => appeler<ElementALivrer[]>("lister_elements_a_livrer");

  // --- Factures et avoirs ---------------------------------------------------------
  facturer = (id: number, demande: DemandeFacture) => appeler<DocumentDetail>("facturer_document_vente", { id, demande });
  facturerBons = (bons: number[]) => appeler<DocumentDetail>("facturer_bons_livraison", { bons });
  crediter = (id: number, nature: NatureAvoir) => appeler<DocumentDetail>("crediter_facture", { id, nature });
  emettre = (id: number, date: string | null) => appeler<DocumentDetail>("emettre_document_vente", { id, date });
  listerAFacturer = () => appeler<AFacturer>("lister_a_facturer");

  // --- Échéancier --------------------------------------------------------------------
  lireEcheancier = (documentId: number) => appeler<Echeance[]>("lire_echeancier", { documentId });
  enregistrerEcheancier = (documentId: number, echeances: Echeance[]) =>
    appeler<Echeance[]>("enregistrer_echeancier", { documentId, echeances });
  genererPrevisionnelles = (documentId: number) => appeler<Echeance[]>("generer_factures_previsionnelles", { documentId });
  listerEcheances = () => appeler<EcheanceListe[]>("lister_echeances_facturation");
}
