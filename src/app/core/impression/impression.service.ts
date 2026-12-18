import { Injectable } from "@angular/core";
import { convertFileSrc } from "@tauri-apps/api/core";

import { appeler } from "../commande";

/** Aperçu d'un PDF : servi par le protocole `apercu` de l'application. */
export interface Apercu {
  jeton: string;
  nom: string;
  /** Original figé d'une facture ou d'un avoir émis : il ne change plus. */
  fige: boolean;
  avertissements: string[];
}

/** Version archivée du PDF d'un document. */
export interface FichierDocument {
  id: number;
  documentId: number;
  version: number;
  origine: "emission" | "reconstitution" | "finalisation" | "envoi" | "export";
  nomFichier: string;
  sha256: string;
  taille: number;
  facturx: boolean;
  modele: string;
  creeLe: string;
}

/** PDF qui n'est pas un document de vente (phase 6) : bordereau de remise, reçu de paiement, relance, relevé envoyé. */
export type TypePiece = "remise_cheques" | "recu" | "relance" | "releve";
export interface RefPiece {
  type: TypePiece;
  id: number;
}

export interface ReglagesImpression {
  /** Dossier choisi ; `null` : le dossier par défaut. */
  dossier: string | null;
  dossierDefaut: string;
  copieAutomatique: boolean;
}

export const LIBELLES_ORIGINE: Record<FichierDocument["origine"], string> = {
  emission: $localize`:Origine d'un fichier PDF d'un document:Émission`,
  reconstitution: $localize`:Origine d'un fichier PDF d'un document:Original reconstitué`,
  finalisation: $localize`:Origine d'un fichier PDF d'un document:Finalisation`,
  envoi: $localize`:Origine d'un fichier PDF d'un document:Envoi par email`,
  export: $localize`:accord avec « fichier »|Origine d'un fichier PDF d'un document:Enregistré`,
};

@Injectable({ providedIn: "root" })
export class ImpressionService {
  apercu(id: number): Promise<Apercu> {
    return appeler<Apercu>("apercu_document_vente", { id });
  }

  /** Adresse du PDF pour la visionneuse (`http://apercu.localhost/<jeton>` sous Windows). */
  urlApercu(jeton: string): string {
    return convertFileSrc(jeton, "apercu");
  }

  enregistrer(id: number, chemin: string): Promise<void> {
    return appeler<void>("enregistrer_pdf_document_vente", { id, chemin });
  }

  /** Écrit le PDF dans le dossier des documents et l'ouvre ; renvoie son chemin. */
  ouvrir(id: number): Promise<string> {
    return appeler<string>("ouvrir_pdf_document_vente", { id });
  }

  /** Enregistre le PDF d'un aperçu (relevé, balance âgée…) sous le chemin choisi. */
  enregistrerApercu(jeton: string, chemin: string): Promise<void> {
    return appeler<void>("enregistrer_apercu", { jeton, chemin });
  }

  apercuPiece(piece: RefPiece): Promise<Apercu> {
    return appeler<Apercu>("apercu_piece", { typePiece: piece.type, id: piece.id });
  }

  enregistrerPiece(piece: RefPiece, chemin: string): Promise<void> {
    return appeler<void>("enregistrer_pdf_piece", { typePiece: piece.type, id: piece.id, chemin });
  }

  ouvrirPiece(piece: RefPiece): Promise<string> {
    return appeler<string>("ouvrir_pdf_piece", { typePiece: piece.type, id: piece.id });
  }

  fichiers(id: number): Promise<FichierDocument[]> {
    return appeler<FichierDocument[]>("lister_fichiers_document", { id });
  }

  enregistrerFichier(id: number, chemin: string): Promise<void> {
    return appeler<void>("enregistrer_fichier_archive", { id, chemin });
  }

  reglages(): Promise<ReglagesImpression> {
    return appeler<ReglagesImpression>("lire_reglages_impression");
  }

  enregistrerReglages(reglages: ReglagesImpression): Promise<ReglagesImpression> {
    return appeler<ReglagesImpression>("enregistrer_reglages_impression", { reglagesSaisis: reglages });
  }
}
