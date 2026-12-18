import source from "../../../locale/messages.json";
import enGb from "../../../locale/messages.en-GB.json";
import esEs from "../../../locale/messages.es-ES.json";
import { MOTIFS_BOUTONS, natureLibelle } from "./observateur";

/**
 * Sécurité de Clippy dans toutes les langues : un bouton dont le libellé français écrit en base
 * (« Enregistrer », « Supprimer », « Émettre la facture »…) doit rester reconnu comme tel une fois
 * traduit. Sinon Clippy pourrait cliquer dessus. Seuls les libellés courts (6 mots au plus, ceux
 * des boutons) sont contrôlés.
 */
describe("Clippy : libellés d'écriture dans chaque langue", () => {
  const messages = Object.entries((source as { translations: Record<string, string> }).translations);
  const ecritures = messages.filter(([, texte]) => texte.split(/\s+/).length <= 6 && natureLibelle(texte, [MOTIFS_BOUTONS.fr]) === "ecriture");

  it("repère des libellés d'écriture dans la source française", () => {
    expect(natureLibelle("Enregistrer", [MOTIFS_BOUTONS.fr])).toBe("ecriture");
    expect(natureLibelle("Save", [MOTIFS_BOUTONS.fr, MOTIFS_BOUTONS["en-GB"]])).toBe("ecriture");
    expect(natureLibelle("Eliminar", [MOTIFS_BOUTONS.fr, MOTIFS_BOUTONS["es-ES"]])).toBe("ecriture");
    expect(natureLibelle("Nouveau devis", [MOTIFS_BOUTONS.fr])).toBe("ouverture");
  });

  for (const [langue, cible] of [["en-GB", enGb], ["es-ES", esEs]] as const) {
    it(`${langue} : chaque libellé d'écriture traduit reste une écriture`, () => {
      const traductions = (cible as { translations: Record<string, string> }).translations;
      const breches = ecritures
        .filter(([id]) => traductions[id] !== undefined)
        .filter(([id]) => natureLibelle(traductions[id], [MOTIFS_BOUTONS.fr, MOTIFS_BOUTONS[langue]]) !== "ecriture")
        .map(([id, texte]) => `« ${texte} » → « ${traductions[id]} » (${id})`);
      expect(breches, "Ajouter le verbe à MOTIFS_BOUTONS ou reprendre la traduction").toEqual([]);
    });
  }
});
