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

/** Une vente ou un règlement de la base actuelle, absent de la sauvegarde à restaurer. */
export interface PieceEcartee {
  type: "facture" | "avoir" | "encaissement" | "remboursement";
  numero: string;
  date: string;
  montant: number;
}

export interface AnalyseRestauration {
  sirenActuel: string | null;
  sirenSauvegarde: string | null;
  memeSociete: boolean;
  ecartees: PieceEcartee[];
}

/** Une pièce écartée par une restauration, gardée dans la base (lecture seule). */
export interface PieceEcarteeRestauration {
  restaurationLe: string;
  sauvegarde: string;
  copieAvant: string;
  type: PieceEcartee["type"];
  numero: string;
  date: string | null;
  montant: number | null;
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

/** Destination hors site FTPS ou SFTP (serveur de l'utilisateur ou de son comptable). */
export interface Destination {
  id: string;
  nom: string;
  protocole: "ftps" | "sftp";
  hote: string;
  port: number;
  ftpsImplicite: boolean;
  utilisateur: string;
  dossier: string;
  /** Sauvegardes de la base, toujours chiffrées. */
  sauvegardes: boolean;
  /** Archives fiscales, en clair (faites pour être remises). */
  archives: boolean;
  conserver: number;
  /** SFTP : fichier de la clé privée OpenSSH. */
  clePrivee: string | null;
  /** Empreinte du serveur, confirmée à la première connexion. */
  empreinteServeur: string | null;
  actif: boolean;
  derniereSynchro: string | null;
  derniereErreur: string | null;
  enAttente: string[];
}

export interface EtatDestination extends Destination {
  motDePasseEnregistre: boolean;
  phraseCleEnregistree: boolean;
}

/** Formulaire « Destination » : mot de passe et phrase vides = inchangés. */
export interface SaisieDestination {
  id?: string | null;
  nom: string;
  protocole: "ftps" | "sftp";
  hote: string;
  port?: number | null;
  ftpsImplicite: boolean;
  utilisateur: string;
  dossier: string;
  sauvegardes: boolean;
  archives: boolean;
  conserver?: number | null;
  clePrivee?: string | null;
  motDePasse?: string | null;
  phraseCle?: string | null;
  empreinteServeur?: string | null;
  actif?: boolean;
}

export interface ResultatTestDestination {
  empreinte: string | null;
  /** Déjà épinglée, ou certificat reconnu par une autorité. */
  connue: boolean;
}

export interface BilanEnvoiDestination {
  envoyes: number;
  enAttente: number;
  erreurs: string[];
}

export interface SauvegardeDistante {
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

  /**
   * Remplace la base ; renvoie le chemin de la copie de sécurité faite juste avant. Si des ventes
   * ou des règlements seraient écartés, un motif est exigé (conformité anti-fraude).
   */
  restaurer(chemin: string, motif: string | null = null): Promise<string> {
    return appeler("restaurer", { chemin, motif });
  }

  /** Ce que restaurer ce fichier changerait : même société ? ventes et règlements écartés ? */
  analyserRestauration(chemin: string): Promise<AnalyseRestauration> {
    return appeler("analyser_restauration", { chemin });
  }

  /** Ventes et règlements écartés par des restaurations. */
  piecesEcartees(): Promise<PieceEcarteeRestauration[]> {
    return appeler("lister_pieces_ecartees");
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

  restaurerDepuisGoogleDrive(fileId: string, phraseSecrete?: string, motif: string | null = null): Promise<string> {
    return appeler("gdrive_restaurer", { fileId, phraseSecrete: phraseSecrete?.trim() || null, motif });
  }

  supprimerGoogleDrive(fileId: string): Promise<void> {
    return appeler("gdrive_supprimer", { fileId });
  }

  genererCleChiffrement(): Promise<string> {
    return appeler("gdrive_generer_cle_chiffrement");
  }

  // --- Destinations hors site (FTPS, SFTP) ---

  listerDestinations(): Promise<EtatDestination[]> {
    return appeler("destinations_lister");
  }

  enregistrerDestination(saisie: SaisieDestination): Promise<EtatDestination> {
    return appeler("destination_enregistrer", { saisie });
  }

  supprimerDestination(id: string): Promise<void> {
    return appeler("destination_supprimer", { id });
  }

  /** Teste la saisie en cours (rien n'est enregistré) ; renvoie l'empreinte du serveur à confirmer. */
  testerDestination(saisie: SaisieDestination): Promise<ResultatTestDestination> {
    return appeler("destination_tester", { saisie });
  }

  /** Envoie ce qui attend, vers toutes les destinations (au démarrage, après une sauvegarde ou une archive). */
  envoyerDestinationsEnAttente(): Promise<BilanEnvoiDestination> {
    return appeler("destinations_envoyer_en_attente");
  }

  /** « Envoyer maintenant » : une sauvegarde du moment, puis ce qui attend pour cette destination. */
  envoyerDestination(id: string): Promise<BilanEnvoiDestination> {
    return appeler("destination_envoyer", { id });
  }

  listerDistantes(id: string): Promise<SauvegardeDistante[]> {
    return appeler("destination_lister_distantes", { id });
  }

  restaurerDepuisDestination(id: string, nom: string, phraseSecrete: string | null = null, motif: string | null = null): Promise<string> {
    return appeler("destination_restaurer", { id, nom, phraseSecrete: phraseSecrete?.trim() || null, motif });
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
