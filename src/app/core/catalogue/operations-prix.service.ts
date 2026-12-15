import { Injectable } from "@angular/core";

import { appeler } from "../commande";
import { ApercuOperation, BilanAnnulation, OperationPrix, SaisieOperation } from "./operations-prix.model";

/** Opérations sur les prix en masse (étape U6). */
@Injectable({ providedIn: "root" })
export class OperationsPrixService {
  apercu = (saisie: SaisieOperation) => appeler<ApercuOperation>("apercu_operation_prix", { saisie });
  /** Appliquée tout de suite (après une copie de la base) si sa date est aujourd'hui, programmée sinon. */
  creer = (saisie: SaisieOperation) => appeler<OperationPrix>("creer_operation_prix", { saisie });
  lister = () => appeler<OperationPrix[]>("lister_operations_prix");
  lire = (id: number) => appeler<OperationPrix>("lire_operation_prix", { id });
  appliquer = (id: number) => appeler<OperationPrix>("appliquer_operation_prix", { id });
  annuler = (id: number) => appeler<BilanAnnulation>("annuler_operation_prix", { id });
}
