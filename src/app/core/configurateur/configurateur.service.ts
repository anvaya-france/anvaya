import { Injectable } from "@angular/core";

import { appeler, baseDisponible } from "../commande";
import { BilanExemple, DemandeConfiguration, EtatConfiguration, Exemple, ExempleDisponible, FichierJoint, ProduitConfigurable } from "./configurateur.model";

/** Configurateur (étape C6) : le serveur évalue toute la configuration à chaque changement. */
@Injectable({ providedIn: "root" })
export class ConfigurateurService {
  readonly disponible = baseDisponible;

  evaluer(demande: DemandeConfiguration): Promise<EtatConfiguration> {
    return appeler<EtatConfiguration>("evaluer_configuration", { demande });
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
  ouvrirFichier(fichier: number, nom: string | null = null): Promise<void> {
    return appeler<void>("ouvrir_fichier_configuration", { fichier, nom });
  }
}
