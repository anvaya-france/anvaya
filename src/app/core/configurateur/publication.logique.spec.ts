import { describe, expect, it } from "vitest";

import { EtatPublication, PublicationArticle, ResultatCas, VersionModele } from "./admin.model";
import { jourFr, libelleEtatVersion, libelleStatutCas, publicationBloquee, resumePublication } from "./publication.logique";

const version = (numero: number, dateEffet: string, etat: VersionModele["etat"]): VersionModele => ({
  id: numero * 10,
  numero,
  dateEffet,
  publieLe: `${dateEffet}T08:00:00Z`,
  note: null,
  sourceNumero: null,
  articles: 1,
  etat,
});

const article = (extra: Partial<PublicationArticle> = {}): PublicationArticle => ({
  articleId: 1,
  code: "FEN",
  designation: "Fenêtre",
  version: null,
  modifie: false,
  ...extra,
});

const etat = (versions: VersionModele[], articles: PublicationArticle[]): EtatPublication => ({ aujourdhui: "2026-12-15", versions, articles });

describe("publication des modèles (étape U2)", () => {
  it("écrit les dates, les états et les statuts", () => {
    expect(jourFr("2026-12-15")).toBe("15/12/2026");
    expect(jourFr("2026-12-15T08:00:00Z")).toBe("15/12/2026");
    expect([libelleEtatVersion("en_vigueur"), libelleEtatVersion("programmee"), libelleEtatVersion("ancienne")]).toEqual(["En vigueur", "Programmée", "Ancienne"]);
    expect(libelleStatutCas("ecart")).toBe("Autre prix");
    expect(libelleStatutCas("hors_modele")).toBe("Article retiré du modèle");
  });

  it("résume l'état : jamais publié, en vigueur, modifié, programmé", () => {
    expect(resumePublication(etat([], []))).toBeNull();
    expect(resumePublication(etat([], [article()]))).toEqual({ texte: "Jamais publié : les devis utilisent ce que vous enregistrez.", ton: "neutre" });
    const v1 = version(1, "2026-12-10", "en_vigueur");
    expect(resumePublication(etat([v1], [article({ version: 1 })]))).toEqual({ texte: "Version 1 en vigueur depuis le 10/12/2026.", ton: "info" });
    expect(resumePublication(etat([v1], [article({ version: 1, modifie: true })]))?.texte).toBe(
      "Modifications non publiées : les devis utilisent la version 1 du 10/12/2026.",
    );
    expect(resumePublication(etat([v1], [article({ version: 1 }), article({ articleId: 2 })]))).toEqual({
      texte: "1 article pas encore publié : les devis utilisent la version 1 du 10/12/2026.",
      ton: "alerte",
    });
    const v2 = version(2, "2027-01-04", "programmee");
    expect(resumePublication(etat([v2, v1], [article({ version: 1 })]))?.texte).toBe("Version 1 en vigueur depuis le 10/12/2026. Version 2 programmée le 04/01/2027.");
  });

  it("bloque la publication tant qu'un cas ne donne pas son prix", () => {
    const cas = (statut: ResultatCas["statut"]): ResultatCas => ({ casId: 1, nom: "c", articleDesignation: "a", prixAttendu: 1, prixObtenu: 1, statut, message: null });
    expect(publicationBloquee([cas("ok"), cas("ok")])).toBe(false);
    expect(publicationBloquee([cas("ok"), cas("ecart")])).toBe(true);
    expect(publicationBloquee([cas("ok"), cas("hors_modele")])).toBe(false);
    expect(publicationBloquee([])).toBe(false);
  });
});
