import { Injectable } from "@angular/core";

import { appeler, baseDisponible } from "../commande";
import type { Apercu } from "../impression/impression.service";
import {
  DemandeRelance,
  Proposition,
  ReglagesRelances,
  RelanceResume,
  ResultatRelance,
  SaisieSuiviEcheance,
  SuspensionClient,
  VariableRelance,
} from "./relances.model";

/** Accès aux relances (commandes Rust de src-tauri/src/relances). */
@Injectable({ providedIn: "root" })
export class RelancesService {
  readonly disponible = baseDisponible;

  variables = () => appeler<VariableRelance[]>("variables_relances");
  lireReglages = () => appeler<ReglagesRelances>("lire_reglages_relances");
  enregistrerReglages = (reglages: ReglagesRelances) => appeler<ReglagesRelances>("enregistrer_reglages_relances", { reglages });

  /** Relances dues aujourd'hui. */
  aFaire = () => appeler<Proposition[]>("relances_a_faire");
  /** Relance d'un client à la demande (niveau choisi, ou le suivant). */
  proposition = (clientId: number, niveau: number | null = null) => appeler<Proposition>("proposition_relance", { clientId, niveau });
  apercuProposition = (clientId: number, niveau: number) => appeler<Apercu>("apercu_proposition_relance", { clientId, niveau });
  generer = (demandes: DemandeRelance[]) => appeler<ResultatRelance[]>("generer_relances", { demandes });
  renvoyer = (id: number) => appeler<RelanceResume>("renvoyer_relance", { id });
  lister = (clientId: number | null = null, documentId: number | null = null) => appeler<RelanceResume[]>("lister_relances", { clientId, documentId });
  imprimer = (ids: number[]) => appeler<Apercu>("imprimer_relances", { ids });

  modifierSuiviEcheance = (id: number, saisie: SaisieSuiviEcheance) => appeler<void>("modifier_suivi_echeance", { id, saisie });
  suspension = (clientId: number) => appeler<SuspensionClient>("lire_suspension_relances", { clientId });
  suspendre = (clientId: number, suspendues: boolean, motif: string | null) =>
    appeler<SuspensionClient>("suspendre_relances_client", { clientId, suspendues, motif });
}
