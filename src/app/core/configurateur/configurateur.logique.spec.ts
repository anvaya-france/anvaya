import { describe, expect, it } from "vitest";

import {
  avecReponse,
  avecVariante,
  bornes,
  changementsDeSaisie,
  delaiLisible,
  ecartDelaiLisible,
  ecartLisible,
  etapeDuSousProduit,
  fichierDe,
  filtrerReponses,
  libelleQuantite,
  libelleSurcout,
  lireListeCodes,
  motifsAffiches,
  nomPropose,
  nombreSaisi,
  questionAuChemin,
  reponsesAPlat,
  reponseSaisie,
  retenirVariante,
  saisieVide,
  SANS_MOTIF,
  sansVariante,
  sansVariantes,
  tailleLisible,
  valeurAvec,
  valeurLisible,
  varianteRenommee,
} from "./configurateur.logique";
import { EtapeEtat, QuestionEtat, ReponseEtat, SaisieConfiguration } from "./configurateur.model";

const reponse = (code: string, extra: Partial<ReponseEtat> = {}): ReponseEtat => ({
  code,
  libelle: code.toUpperCase(),
  description: null,
  disponible: true,
  indisponibilite: null,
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
  propositions: [],
  standards: [],
  exactes: false,
  horsStandard: false,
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
    // Espaces : des milliers seulement ; « 500 600 700 » ressemble à une liste (audit).
    expect([nombreSaisi("1 200 000"), nombreSaisi("500 600 700"), nombreSaisi("12 5")]).toEqual([1_200_000, null, null]);
    expect([nombreSaisi("1  200"), nombreSaisi("- 1200"), nombreSaisi("-1 200,5")]).toEqual([1200, -1200, -1200.5]);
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
    expect(bornes(question({ min: 400, max: 2400, pas: 1, unite: "mm" }))).toBe("Entre 400 et 2 400 mm");
    expect(bornes(question({ min: 64, max: 512, pas: 64, unite: "Go" }))).toBe("Entre 64 et 512 Go, par pas de 64 Go");
    expect(bornes(question({ pas: 0.5 }))).toBe("Par pas de 0,5");
    expect(bornes(question({}))).toBeNull();
  });

  it("donne la valeur lisible d'une question et l'étape d'un vantail", () => {
    const choix = question({ type: "choix_unique", valeur: "cle", reponses: [reponse("std"), reponse("cle")] });
    expect(valeurLisible(choix)).toBe("CLE");
    expect(valeurLisible(question({ type: "nombre", valeur: 1200, unite: "mm" }))).toBe("1 200 mm");
    expect(valeurLisible(question({ type: "booleen", valeur: true }))).toBe("oui");
    expect(valeurLisible(question({ valeur: null }))).toBe("-");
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

describe("réponses grisées expliquées (étape U1)", () => {
  const grisee = reponse("2v", {
    disponible: false,
    indisponibilite: {
      motifs: [
        { texte: "Largeur : au moins 700 mm (actuellement 600 mm)", technique: false },
        { texte: "Condition non remplie : largeur * hauteur > 2000000", technique: true },
      ],
    },
  });
  it("masque les formules citées en mode client", () => {
    expect(motifsAffiches(grisee, false)).toEqual(["Largeur : au moins 700 mm (actuellement 600 mm)", "Condition non remplie : largeur * hauteur > 2000000"]);
    expect(motifsAffiches(grisee, true)).toEqual(["Largeur : au moins 700 mm (actuellement 600 mm)"]);
  });
  it("écrit une phrase générale quand rien d'autre ne s'affiche", () => {
    const technique = reponse("x", { disponible: false, indisponibilite: { motifs: [{ texte: "Condition à revoir", technique: true }] } });
    expect(motifsAffiches(technique, true)).toEqual([SANS_MOTIF]);
    expect(motifsAffiches(reponse("y", { disponible: false }), false)).toEqual([SANS_MOTIF]);
  });
  it("choisit la réponse rendue possible, ajoutée aux autres pour un choix multiple", () => {
    expect(valeurAvec(question({ type: "choix_unique", valeur: "1v" }), grisee)).toBe("2v");
    expect(valeurAvec(question({ type: "choix_multiple", valeur: ["a"] }), grisee)).toEqual(["a", "2v"]);
    expect(valeurAvec(question({ type: "choix_multiple", valeur: null }), grisee)).toEqual(["2v"]);
    expect(valeurAvec(question({ type: "choix_multiple", valeur: ["2v"] }), grisee)).toEqual(["2v"]);
  });
});

describe("variantes (étape U4)", () => {
  const vitrage = question({ chemin: "vitrage", code: "vitrage", type: "choix_unique", libelle: "Vitrage", valeur: "dv", reponses: [reponse("dv", { libelle: "Double" }), reponse("tv", { libelle: "Triple" })] });
  const largeur = question({ chemin: "largeur", code: "largeur", type: "nombre", libelle: "Largeur", valeur: 1200, unite: "mm" });
  const ouverture = question({ chemin: "vantaux[2].ouverture", code: "ouverture", type: "choix_unique", valeur: "oscillo", reponses: [reponse("oscillo"), reponse("soufflet")] });
  const etapes: EtapeEtat[] = [
    { code: "a", libelle: "A", description: null, facultative: false, complete: true, questions: [vitrage, largeur], emplacement: null },
    {
      code: "b",
      libelle: "B",
      description: null,
      facultative: false,
      complete: true,
      questions: [],
      emplacement: { code: "vantaux", nombre: 2, instances: [{ chemin: "vantaux[2]", libelle: "Vantail 2", questions: [ouverture] }] },
    },
  ];
  const valeur = (chemin: string) => questionAuChemin(etapes, chemin)?.valeur;
  const base: SaisieConfiguration = { reponses: { largeur: 1200 }, sousProduits: {} };

  it("met les réponses à plat et trouve ce qui change, défauts compris", () => {
    const courante = avecReponse(avecReponse(avecReponse(base, "vitrage", "tv"), "vantaux[2].ouverture", "soufflet"), "largeur", undefined);
    expect(reponsesAPlat(courante)).toEqual({ vitrage: "tv", "vantaux[2].ouverture": "soufflet" });
    // La largeur retirée revient à sa valeur évaluée.
    expect(changementsDeSaisie(base, courante, valeur)).toEqual({ vitrage: "tv", "vantaux[2].ouverture": "soufflet", largeur: 1200 });
    expect(changementsDeSaisie(base, base, valeur)).toEqual({});
  });

  it("ajoute, renomme et retire des variantes sans toucher la saisie d'origine", () => {
    const a = avecVariante(base, { nom: " Triple ", reponses: { vitrage: "tv" } });
    expect(a.variantes).toEqual([{ nom: "Triple", reponses: { vitrage: "tv" } }]);
    expect(base.variantes).toBeUndefined();
    const b = varianteRenommee(avecVariante(a, { nom: "Large", reponses: { largeur: 1400 } }), 1, " Plus large ");
    expect(b.variantes?.map((v) => v.nom)).toEqual(["Triple", "Plus large"]);
    const c = sansVariante(sansVariante(b, 0), 0);
    expect("variantes" in c).toBe(false);
    expect(sansVariantes(b)).toEqual(base);
  });

  it("« Retenir » échange la variante et la configuration retenue, sans rien perdre", () => {
    const s = avecVariante(avecVariante(base, { nom: "Triple", reponses: { vitrage: "tv", "vantaux[2].ouverture": "soufflet" } }), { nom: "Large", reponses: { largeur: 1400 } });
    const r = retenirVariante(s, 0, valeur, "Double");
    expect(r.reponses).toEqual({ largeur: 1200, vitrage: "tv" });
    expect(reponseSaisie(r, "vantaux[2].ouverture")).toBe("soufflet");
    // L'ancienne configuration (défauts évalués compris) devient une variante à la même place.
    expect(r.variantes).toEqual([
      { nom: "Double", reponses: { vitrage: "dv", "vantaux[2].ouverture": "oscillo" } },
      { nom: "Large", reponses: { largeur: 1400 } },
    ]);
    expect(retenirVariante(s, 5, valeur, "x")).toBe(s);
  });

  it("propose un nom et écrit les écarts", () => {
    expect(nomPropose(etapes, ["vitrage"], 1)).toBe("Double");
    expect(nomPropose(etapes, ["largeur"], 2)).toBe("1 200 mm");
    expect(nomPropose(etapes, ["vitrage", "largeur"], 3)).toBe("Variante 3");
    expect(nomPropose(etapes, ["inconnue"], 4)).toBe("Variante 4");
    expect(ecartLisible(1_653_000)).toMatch(/^\+ 165,30\s€$/);
    expect(ecartLisible(-900_000)).toMatch(/^− 90,00\s€$/);
    expect(ecartLisible(0)).toBe("même prix");
    expect([ecartDelaiLisible(7), ecartDelaiLisible(-3), ecartDelaiLisible(0)]).toEqual(["+ 1 semaine", "− 3 jours", ""]);
  });
});

describe("codes de configuration collés (étape U5)", () => {
  it("lit un code par ligne, avec sa quantité avant ou après", () => {
    expect(lireListeCodes("3 × CH12001450\n2x pi08001200-FX\r\n\n  ME10001250  \nCH0800;1,5\nSO1200\t4\n0 x ZZ")).toEqual([
      { texte: "CH12001450", quantite: 3000, brut: "3 × CH12001450" },
      { texte: "pi08001200-FX", quantite: 2000, brut: "2x pi08001200-FX" },
      { texte: "ME10001250", quantite: null },
      { texte: "CH0800", quantite: 1500, brut: "CH0800;1,5" },
      { texte: "SO1200", quantite: 4000, brut: "SO1200\t4" },
      { texte: "0 x ZZ", quantite: null },
    ]);
    // « 1200×1450 » garde sa ligne entière : le serveur l'essaie d'abord comme un code (audit).
    expect(lireListeCodes("1200x1450\n2*FEN/CH\n2X FEN/CH\n1200×1450")).toEqual([
      { texte: "1200x1450", quantite: null },
      { texte: "FEN/CH", quantite: 2000, brut: "2*FEN/CH" },
      { texte: "FEN/CH", quantite: 2000, brut: "2X FEN/CH" },
      { texte: "1450", quantite: 1200000, brut: "1200×1450" },
    ]);
    expect(lireListeCodes("  \n ")).toEqual([]);
    // Une ligne pleine de tabulations se lit vite (audit : l'écran se figeait).
    const debut = Date.now();
    expect(lireListeCodes("A" + "\t".repeat(20_000) + "x")).toEqual([{ texte: "A" + "\t".repeat(20_000) + "x", quantite: null }]);
    expect(Date.now() - debut).toBeLessThan(1000);
  });
});
