import { describe, expect, it } from "vitest";

import {
  EMAIL_SUPPORT,
  construireMessageSupport,
  formaterDiagnosticAnonyme,
} from "./support.logique";

describe("Page Support - logique de message et diagnostic", () => {
  it("formate un diagnostic technique strictement anonyme", () => {
    const diag = formaterDiagnosticAnonyme({
      version: "0.1.0",
      versionSchema: 23,
      plateforme: "Win32",
    });

    expect(diag).toContain("anvaya v0.1.0");
    expect(diag).toContain("v23");
    expect(diag).toContain("Win32");
  });

  it("construit un lien mailto encodé avec diagnostic joint par défaut", () => {
    const res = construireMessageSupport({
      categorie: "pdp",
      message: "Nous utilisons une autre PDP.",
      joindreDiagnostic: true,
      diagnostic: { version: "0.1.0", versionSchema: 23, plateforme: "Win32" },
    });

    expect(res.sujet).toBe("[anvaya] Connexion d'une autre Plateforme Agréée (PDP)");
    expect(res.corps).toContain("Nous utilisons une autre PDP.");
    expect(res.corps).toContain("Diagnostic technique anonyme");
    expect(res.mailto.startsWith(`mailto:${EMAIL_SUPPORT}?subject=`)).toBe(true);
    expect(decodeURIComponent(res.mailto)).toContain("Nous utilisons une autre PDP.");
  });

  it("omet le diagnostic lorsque la case est décochée et utilise l'amorce si le message est vide", () => {
    const res = construireMessageSupport({
      categorie: "bug",
      message: "   ",
      joindreDiagnostic: false,
      diagnostic: { version: "0.1.0", versionSchema: 23, plateforme: "Win32" },
    });

    expect(res.sujet).toBe("[anvaya] Signalement de bug");
    expect(res.corps).toContain("Écran concerné");
    expect(res.corps).not.toContain("Diagnostic technique anonyme");
  });
});
