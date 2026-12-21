import { codePays, estPaysFrance, listePays, nomPays, paysConnu, rechercherPays, tvaDUnAutrePays } from "./pays";

describe("pays", () => {
  it("nomme un pays dans la langue de l'interface, et rend tel quel un texte inconnu", () => {
    expect(nomPays("RO", "fr-FR")).toBe("Roumanie");
    expect(nomPays("RO", "en-GB")).toBe("Romania");
    expect(nomPays("RO", "es-ES")).toBe("Rumanía");
    expect(nomPays("Atlantide", "fr-FR")).toBe("Atlantide");
    expect(paysConnu("RO") && !paysConnu("GP") && !paysConnu("AQ")).toBe(true);
  });

  it("met la France en tête, puis les pays proches", () => {
    const liste = listePays("fr-FR").map((p) => p.code);
    expect(liste[0]).toBe("FR");
    const proches = liste.slice(1, 33);
    expect(proches).toContain("RO");
    expect(proches).toContain("CH");
    expect(proches).not.toContain("US");
    expect(liste.indexOf("US")).toBeGreaterThan(liste.indexOf("RO"));
  });

  it("trouve un pays par son nom, sans accents ni casse, dans la langue de l'interface ou en français, ou par son code", () => {
    expect(rechercherPays("roum", "fr-FR")[0].code).toBe("RO");
    expect(rechercherPays("ROMANIA", "en-GB")[0].code).toBe("RO");
    expect(rechercherPays("roumanie", "en-GB")[0].code).toBe("RO");
    expect(rechercherPays("ro", "fr-FR").map((p) => p.code)).toContain("RO");
    expect(rechercherPays("etats", "fr-FR")[0].code).toBe("US");
    expect(rechercherPays("bas", "fr-FR").map((p) => p.code)).toContain("NL");
    expect(rechercherPays("", "fr-FR").length).toBe(listePays("fr-FR").length);
    expect(rechercherPays("zzz", "fr-FR")).toEqual([]);
  });

  it("reconnaît un nom ou un code saisi en entier", () => {
    expect(codePays("Roumanie", "fr-FR")).toBe("RO");
    expect(codePays("ro", "fr-FR")).toBe("RO");
    expect(codePays("Cote d'Ivoire", "fr-FR")).toBe("CI");
    expect(codePays("Atlantide", "fr-FR")).toBeNull();
    expect(estPaysFrance("FR") && estPaysFrance("France") && estPaysFrance("") && !estPaysFrance("RO")).toBe(true);
  });

  it("signale un numéro de TVA d'un autre pays de l'Union", () => {
    expect(tvaDUnAutrePays("RO", "RO12345678")).toBeNull();
    expect(tvaDUnAutrePays("RO", "BE0123456749")).toBe("BE");
    expect(tvaDUnAutrePays("GR", "EL123456789")).toBeNull();
    expect(tvaDUnAutrePays("CH", "CHE123456789")).toBeNull();
    expect(tvaDUnAutrePays("RO", "")).toBeNull();
  });
});
