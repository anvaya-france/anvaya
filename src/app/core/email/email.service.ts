import { Injectable, signal } from "@angular/core";

import { appeler, baseDisponible } from "../commande";
import { DocumentDetail } from "../ventes/ventes.model";
import {
  ConfigMicrosoftGraphSaisie,
  EnvoiEmail,
  ModeleEmail,
  ParametresEmail,
  PreparationEnvoi,
  SaisieEnvoi,
  VariableModele,
} from "./email.model";

@Injectable({ providedIn: "root" })
export class EmailService {
  readonly disponible = baseDisponible;
  readonly modeles = signal<ModeleEmail[]>([]);

  lireParametres = () => appeler<ParametresEmail>("lire_parametres_email");
  /** `motDePasse` : `null` le garde, `""` l'efface. */
  enregistrerParametres = (parametres: ParametresEmail, motDePasse: string | null) =>
    appeler<ParametresEmail>("enregistrer_parametres_email", { parametresSaisis: parametres, motDePasse });
  enregistrerConfigMicrosoftGraph = (config: ConfigMicrosoftGraphSaisie) =>
    appeler<ParametresEmail>("msgraph_enregistrer_config", { config });
  connecterMicrosoftGraph = () => appeler<ParametresEmail>("msgraph_connecter");
  deconnecterMicrosoftGraph = () => appeler<ParametresEmail>("msgraph_deconnecter");
  /** Envoie un email de test ; renvoie l'adresse destinataire. */
  tester = () => appeler<string>("tester_email");

  variables = () => appeler<VariableModele[]>("variables_modeles_email");

  async chargerModeles(): Promise<void> {
    this.modeles.set(await appeler<ModeleEmail[]>("lister_modeles_email"));
  }

  async enregistrerModele(modele: ModeleEmail): Promise<void> {
    await appeler<number>("enregistrer_modele_email", { modele });
    await this.chargerModeles();
  }

  async supprimerModele(id: number): Promise<void> {
    await appeler<void>("supprimer_modele_email", { id });
    await this.chargerModeles();
  }

  preparer = (id: number, modeleId: number | null) => appeler<PreparationEnvoi>("preparer_envoi_document", { id, modeleId });
  envoyer = (id: number, envoi: SaisieEnvoi) => appeler<DocumentDetail>("envoyer_document_vente", { id, envoi });
  envois = (id: number) => appeler<EnvoiEmail[]>("lister_envois_document", { id });
}
