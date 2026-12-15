import { Injectable } from "@angular/core";

import { appeler, baseDisponible } from "../commande";
import { EssaiExpression, UsageExpression, VerificationExpression } from "./expression.model";

@Injectable({ providedIn: "root" })
export class ExpressionService {
  readonly disponible = baseDisponible;

  /**
   * Contrôle une formule. `ouvert` : tout code bien formé est accepté (essai) ; sinon les
   * codes du catalogue (et les sous-produits du modèle `modeleId`) ; `validation` : ligne.… et
   * document.… permis (règles de validation des devis).
   */
  verifier = (texte: string, usage: UsageExpression, options: { modeleId?: number | null; ouvert?: boolean; validation?: boolean; montants?: boolean } = {}) =>
    appeler<VerificationExpression>("verifier_expression", {
      texte,
      usage,
      modeleId: options.modeleId ?? null,
      ouvert: options.ouvert ?? false,
      validation: options.validation ?? false,
      montants: options.montants ?? false,
    });

  /** Essaie une formule avec des valeurs saisies (vide, oui/non, nombre, « a; b » pour une liste, texte). */
  essayer = (texte: string, usage: UsageExpression, valeurs: Record<string, string>) =>
    appeler<EssaiExpression>("essayer_expression", { texte, usage, valeurs });
}
