import { Injectable } from "@angular/core";

import { appeler } from "./commande";
import { versDecimaleLocale } from "./i18n/nombres";

/** Miroir de src-tauri/src/sauvegarde.rs. */
export interface InfosBase {
  cheminBase: string;
  taille: number;
  versionSchema: number;
  dossierSauvegardes: string;
  conserver: number;
  derniereSauvegarde: string | null;
}

export interface InfoSauvegarde {
  nom: string;
  chemin: string;
  taille: number;
  /** Date locale `AAAA-MM-JJTHH:MM:SS`. */
  date: string | null;
  origine: "automatique" | "avant_restauration" | "avant_mise_a_jour" | "avant_import" | "avant_validation" | "avant_prix";
}

export interface EtatGoogleDrive {
  configure: boolean;
  connecte: boolean;
  compteNom: string | null;
  compteEmail: string | null;
  dossierNom: string;
  autoSync: boolean;
  conserver: number;
  derniereSynchro: string | null;
  clientIdMasque: string | null;
  utiliseClientIntegre: boolean;
  chiffrementActif: boolean;
  cleChiffrementEnregistree: boolean;
}

export interface ConfigGoogleDriveSaisie {
  clientId?: string | null;
  clientSecret?: string | null;
  effacerConfig?: boolean;
  autoSync?: boolean;
  conserver?: number;
  chiffrementActif?: boolean;
  phraseChiffrement?: string | null;
  effacerPhraseChiffrement?: boolean;
}

export interface SauvegardeDrive {
  id: string;
  nom: string;
  taille: number;
  date: string | null;
  chiffree: boolean;
}

@Injectable({ providedIn: "root" })
export class SauvegardeService {
  infos(): Promise<InfosBase> {
    return appeler("infos_base");
  }

  /** Sauvegarde manuelle vers un fichier choisi. */
  sauvegarder(chemin: string): Promise<void> {
    return appeler("sauvegarder", { chemin });
  }

  /** Sauvegarde dans le dossier des sauvegardes automatiques. */
  sauvegarderMaintenant(): Promise<string> {
    return appeler("sauvegarder_maintenant");
  }

  /** Remplace la base ; renvoie le chemin de la copie de sécurité faite juste avant. */
  restaurer(chemin: string): Promise<string> {
    return appeler("restaurer", { chemin });
  }

  listerAutomatiques(): Promise<InfoSauvegarde[]> {
    return appeler("lister_sauvegardes_auto");
  }

  // --- Google Drive ---

  etatGoogleDrive(): Promise<EtatGoogleDrive> {
    return appeler("gdrive_etat");
  }

  enregistrerConfigGoogleDrive(config: ConfigGoogleDriveSaisie): Promise<EtatGoogleDrive> {
    return appeler("gdrive_enregistrer_config", { config });
  }

  connecterGoogleDrive(): Promise<EtatGoogleDrive> {
    return appeler("gdrive_connecter");
  }

  deconnecterGoogleDrive(): Promise<EtatGoogleDrive> {
    return appeler("gdrive_deconnecter");
  }

  sauvegarderSurGoogleDrive(): Promise<SauvegardeDrive> {
    return appeler("gdrive_sauvegarder");
  }

  listerGoogleDrive(): Promise<SauvegardeDrive[]> {
    return appeler("gdrive_lister");
  }

  restaurerDepuisGoogleDrive(fileId: string, phraseSecrete?: string): Promise<string> {
    return appeler("gdrive_restaurer", { fileId, phraseSecrete: phraseSecrete?.trim() || null });
  }

  supprimerGoogleDrive(fileId: string): Promise<void> {
    return appeler("gdrive_supprimer", { fileId });
  }

  genererCleChiffrement(): Promise<string> {
    return appeler("gdrive_generer_cle_chiffrement");
  }
}

/** Taille lisible : « 124 Ko », « 1,2 Mo ». */
export function tailleLisible(octets: number): string {
  if (octets < 1024 * 1024) {
    const taille = Math.max(1, Math.round(octets / 1024));
    return $localize`:Taille en kilo-octets:${taille}:taille: Ko`;
  }
  const taille = versDecimaleLocale((octets / (1024 * 1024)).toFixed(1));
  return $localize`:Taille en mégaoctets:${taille}:taille: Mo`;
}
