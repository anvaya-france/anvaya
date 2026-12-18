import { Injectable } from "@angular/core";

import { appeler, baseDisponible } from "../commande";
import { choisirFichierAEnregistrer } from "../dialogues";
import {
  BilanExemple,
  CodeLu,
  DemandeConfiguration,
  EtatConfiguration,
  Exemple,
  ExempleDisponible,
  FichierJoint,
  ProduitConfigurable,
  ResultatDeblocage,
} from "./configurateur.model";

/** Configurateur (étape C6) : le serveur évalue toute la configuration à chaque changement. */
@Injectable({ providedIn: "root" })
export class ConfigurateurService {
  readonly disponible = baseDisponible;

  evaluer(demande: DemandeConfiguration): Promise<EtatConfiguration> {
    return appeler<EtatConfiguration>("evaluer_configuration", { demande });
  }

  /**
   * Ce qui rend possible la réponse grisée `reponse` de la question `chemin` ; sans réponse,
   * la valeur acceptée la plus proche du nombre refusé de cette question (étape U1).
   */
  debloquer(demande: DemandeConfiguration, chemin: string, reponse: string | null): Promise<ResultatDeblocage> {
    return appeler<ResultatDeblocage>("debloquer_configuration", { demande, chemin, reponse });
  }

  /**
   * Relit un code de configuration (étape U5) : avec le gabarit de l'article donné, ou, sans
   * article, avec ceux de tous les produits configurables ; `date` : celle du document.
   */
  lireCode(texte: string, articleId: number | null, date: string | null = null, brouillon = false): Promise<CodeLu> {
    return appeler<CodeLu>("lire_code_configuration", { texte, articleId, date, brouillon });
  }

  lister(): Promise<ProduitConfigurable[]> {
    return appeler<ProduitConfigurable[]>("lister_produits_configurables");
  }

  installerExemple(exemple: Exemple = "fenetre"): Promise<BilanExemple> {
    return appeler<BilanExemple>("installer_exemple_configurateur", { exemple });
  }
  listerExemples(): Promise<ExempleDisponible[]> {
    return appeler<ExempleDisponible[]>("lister_exemples_configurateur");
  }

  /** Fichiers joints aux réponses « Fichier » (étape C7b). */
  ajouterFichier(chemin: string): Promise<FichierJoint> {
    return appeler<FichierJoint>("ajouter_fichier_configuration", { chemin });
  }
  /** Ouvre une copie temporaire ; refusé pour un type qui pourrait lancer un programme. */
  ouvrirFichier(fichier: number): Promise<void> {
    return appeler<void>("ouvrir_fichier_configuration", { fichier });
  }
  /** « Enregistrer sous… » d'un fichier joint (même extension) ; le chemin choisi, `null` si annulé. */
  async enregistrerFichierSous(fichier: number, nom: string): Promise<string | null> {
    const extension = nom.includes(".") ? nom.split(".").pop()! : "";
    const chemin = await choisirFichierAEnregistrer({
      titre: $localize`:Titre de la fenêtre « Enregistrer sous »:Enregistrer le fichier joint`,
      nomParDefaut: nom,
      filtres: extension ? [{ name: $localize`:Filtre de la fenêtre « Enregistrer sous »:Fichier .${extension}:extension:`, extensions: [extension] }] : [],
    });
    if (!chemin) return null;
    await appeler<void>("enregistrer_fichier_configuration", { fichier, chemin });
    return chemin;
  }
}
