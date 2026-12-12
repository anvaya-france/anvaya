import { describe, expect, it } from "vitest";

import {
  avecReponse,
  bornes,
  delaiLisible,
  etapeDuSousProduit,
  fichierDe,
  filtrerReponses,
  libelleQuantite,
  libelleSurcout,
  nombreSaisi,
  reponseSaisie,
  saisieVide,
  tailleLisible,
  valeurLisible,
} from "./configurateur.logique";
import { EtapeEtat, QuestionEtat, ReponseEtat } from "./configurateur.model";

const reponse = (code: string, extra: Partial<ReponseEtat> = {}): ReponseEtat => ({
  code,
  libelle: code.toUpperCase(),
  description: null,
  disponible: true,
  deSerie: false,
  surcout: null,
  visuel: null,
  quantite: null,
  ...extra,
});

const question = (extra: Partial<QuestionEtat>): QuestionEtat => ({
  chemin: "q",
  code: "q",
  type: "texte",
  libelle: "Q",
  aide: null,
  exemple: null,
  obligatoire: false,
  valeur: null,
  fixeePar: null,
  unite: null,
  min: null,
  max: null,
  pas: null,
  choixMin: null,
  choixMax: null,
  reponses: [],
  erreur: null,
  ...extra,
});

describe("saisie d'une configuration", () => {
  it("pose et retire une réponse, y compris dans un sous-produit, sans toucher l'original", () => {
    const vide = saisieVide();
    const a = avecReponse(vide, "largeur", 1200);
    expect(a.reponses).toEqual({ largeur: 1200 });
    expect(vide.reponses).toEqual({});
    const b = avecReponse(a, "vantaux[2].ouverture", "soufflet");
    expect(b.sousProduits["vantaux"]).toEqual([saisieVide(), { reponses: { ouverture: "soufflet" }, sousProduits: {} }]);
    expect(reponseSaisie(b, "vantaux[2].ouverture")).toBe("soufflet");
    expect(reponseSaisie(b, "vantaux[1].ouverture")).toBeUndefined();
    const c = avecReponse(b, "largeur", undefined);
    expect("largeur" in c.reponses).toBe(false);
    expect(avecReponse(b, "vantaux[2].ouverture", null).sousProduits["vantaux"][1].reponses).toEqual({ ouverture: null });
  });

  it("lit les nombres tapés à la française", () => {
    expect([nombreSaisi("1 200"), nombreSaisi("1200,5"), nombreSaisi("12x"), nombreSaisi("")]).toEqual([1200, 1200.5, null, null]);
  });
});

describe("affichage", () => {
  it("écrit les plus-values, les délais et les bornes", () => {
    expect(libelleSurcout(reponse("std", { deSerie: true, surcout: 0 }))).toBe("de série");
    expect(libelleSurcout(reponse("cle", { surcout: 150_000 }))).toMatch(/^\+ 15,00\s€$/);
    expect(libelleSurcout(reponse("fixe", { surcout: -300_000 }))).toMatch(/^− 30,00\s€$/);
    expect(libelleSurcout(reponse("x", { surcout: 0 }))).toBe("inclus");
    expect(libelleSurcout(reponse("x"))).toBeNull();
    expect([delaiLisible(28), delaiLisible(7), delaiLisible(10), delaiLisible(0)]).toEqual(["4 semaines", "1 semaine", "10 jours", "immédiat"]);
    expect(bornes(question({ min: 400, max: 2400, unite: "mm" }))).toBe("Entre 400 et 2 400 mm");
  });

  it("donne la valeur lisible d'une question et l'étape d'un vantail", () => {
    const choix = question({ type: "choix_unique", valeur: "cle", reponses: [reponse("std"), reponse("cle")] });
    expect(valeurLisible(choix)).toBe("CLE");
    expect(valeurLisible(question({ type: "nombre", valeur: 1200, unite: "mm" }))).toBe("1 200 mm");
    expect(valeurLisible(question({ type: "booleen", valeur: true }))).toBe("oui");
    expect(valeurLisible(question({ valeur: null }))).toBe("—");
    const etapes: EtapeEtat[] = [
      { code: "dimensions", libelle: "Dimensions", description: null, facultative: false, complete: true, questions: [], emplacement: null },
      {
        code: "vantaux",
        libelle: "Ouvertures",
        description: null,
        facultative: false,
        complete: true,
        questions: [],
        emplacement: {
          code: "vantaux",
          nombre: 2,
          instances: [
            { chemin: "vantaux[1]", libelle: "Vantail 1", questions: [] },
            { chemin: "vantaux[2]", libelle: "Vantail 2", questions: [] },
          ],
        },
      },
    ];
    expect(etapeDuSousProduit(etapes, "vantaux[2]")).toEqual({ etape: 1, instance: 1 });
    expect(etapeDuSousProduit(etapes, "autre[1]")).toBeNull();
  });
});

describe("réponses « Fichier » (étape C7b)", () => {
  it("garde le fichier joint dans la saisie et lit son nom", () => {
    const s = avecReponse(saisieVide(), "vantaux[1].plan", { fichier: 12, nom: "plan.pdf" });
    expect(fichierDe(reponseSaisie(s, "vantaux[1].plan"))).toEqual({ fichier: 12, nom: "plan.pdf" });
    expect(fichierDe("plan.pdf")).toBeNull();
    expect(fichierDe(null)).toBeNull();
    expect(fichierDe(["a"])).toBeNull();
    expect(tailleLisible(21)).toBe("1 Ko");
    expect(tailleLisible(1_572_864)).toBe("1,5 Mo");
  });
});

describe("longues listes de réponses (étape G1)", () => {
  const liste = [
    reponse("cpu-r5-7600", { libelle: "Processeur AMD Ryzen 5 7600" }),
    reponse("cpu-i5-14400f", { libelle: "Processeur Intel Core i5-14400F", description: "Sans graphique intégré" }),
    reponse("cpu-i7-14700k", { libelle: "Processeur Intel Core i7-14700K" }),
  ];
  it("garde les réponses qui ont tous les mots, accents ignorés", () => {
    expect(filtrerReponses(liste, "intel i7").map((r) => r.code)).toEqual(["cpu-i7-14700k"]);
    expect(filtrerReponses(liste, "INTEGRE").map((r) => r.code)).toEqual(["cpu-i5-14400f"]);
    expect(filtrerReponses(liste, "  ").length).toBe(3);
  });
  it("garde toujours la réponse choisie", () => {
    expect(filtrerReponses(liste, "intel", ["cpu-r5-7600"]).map((r) => r.code)).toEqual(["cpu-r5-7600", "cpu-i5-14400f", "cpu-i7-14700k"]);
  });
  it("affiche la quantité quand elle n'est pas 1", () => {
    expect(libelleQuantite(null)).toBeNull();
    expect(libelleQuantite(1)).toBeNull();
    expect(libelleQuantite(2)).toBe("× 2");
    expect(libelleQuantite(1.5)).toBe("× 1,5");
  });
});
