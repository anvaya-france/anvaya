import {
  appliquerCriteres,
  bornesPeriode,
  calculerTotaux,
  filtrerParPeriode,
  filtrerParRecherche,
  trier,
  valeurExport,
} from "./liste.logique";
import { ColonneListe } from "./liste.types";

interface Ligne {
  nom: string;
  ville: string | null;
  montant: number | null;
  date: string | null;
  statut: "ok" | "ko";
}

const lignes: Ligne[] = [
  { nom: "Hôtel du Lac", ville: "Évian", montant: 1200.5, date: "2026-12-03", statut: "ok" },
  { nom: "Dupont", ville: "Lyon", montant: 80, date: "2026-11-15", statut: "ko" },
  { nom: "boulangerie Lefèvre", ville: null, montant: null, date: "2025-06-01T10:00:00Z", statut: "ok" },
  { nom: "Atelier", ville: "Annecy", montant: 300, date: null, statut: "ko" },
];

const colonnes: ColonneListe<Ligne>[] = [
  { id: "nom", libelle: "Nom", valeur: (l) => l.nom, recherche: () => "mot-caché" },
  { id: "ville", libelle: "Ville", valeur: (l) => l.ville },
  { id: "montant", libelle: "Montant", type: "montant", valeur: (l) => l.montant, total: true },
  { id: "date", libelle: "Date", type: "date", valeur: (l) => l.date },
  {
    id: "statut",
    libelle: "Statut",
    type: "statut",
    valeur: (l) => l.statut,
    texte: (l) => (l.statut === "ok" ? "Accepté" : "Refusé"),
  },
];
const col = (id: string) => colonnes.find((c) => c.id === id)!;
const noms = (l: Ligne[]) => l.map((x) => x.nom);

describe("logique des listes", () => {
  it("cherche sans accents, tous les mots, y compris le texte supplémentaire", () => {
    expect(noms(filtrerParRecherche(lignes, colonnes, "evian"))).toEqual(["Hôtel du Lac"]);
    expect(noms(filtrerParRecherche(lignes, colonnes, "lac evian"))).toEqual(["Hôtel du Lac"]);
    expect(noms(filtrerParRecherche(lignes, colonnes, "refuse"))).toEqual(["Dupont", "Atelier"]);
    expect(filtrerParRecherche(lignes, colonnes, "mot-caché")).toHaveLength(4);
    expect(filtrerParRecherche(lignes, colonnes, "  ")).toHaveLength(4);
  });

  it("applique les critères avancés", () => {
    expect(noms(appliquerCriteres(lignes, colonnes, [{ colonne: "montant", operateur: "sup", valeur: "100" }]))).toEqual([
      "Hôtel du Lac",
      "Atelier",
    ]);
    expect(noms(appliquerCriteres(lignes, colonnes, [{ colonne: "ville", operateur: "vide", valeur: "" }]))).toEqual([
      "boulangerie Lefèvre",
    ]);
    expect(
      noms(
        appliquerCriteres(lignes, colonnes, [
          { colonne: "statut", operateur: "egal", valeur: "refusé" },
          { colonne: "montant", operateur: "inf", valeur: "100,5" },
        ]),
      ),
    ).toEqual(["Dupont"]);
    expect(noms(appliquerCriteres(lignes, colonnes, [{ colonne: "date", operateur: "inf", valeur: "2026-01-01" }]))).toEqual([
      "boulangerie Lefèvre",
    ]);
    // Critère sans valeur : ignoré
    expect(appliquerCriteres(lignes, colonnes, [{ colonne: "nom", operateur: "contient", valeur: "" }])).toHaveLength(4);
  });

  it("calcule les bornes des périodes", () => {
    const aujourdHui = new Date(2026, 11, 10); // 10 décembre 2026
    expect(bornesPeriode({ code: "mois" }, aujourdHui)).toEqual(["2026-12-01", "2026-12-31"]);
    expect(bornesPeriode({ code: "mois_dernier" }, aujourdHui)).toEqual(["2026-11-01", "2026-11-30"]);
    expect(bornesPeriode({ code: "trimestre" }, aujourdHui)).toEqual(["2026-10-01", "2026-12-31"]);
    expect(bornesPeriode({ code: "annee_derniere" }, aujourdHui)).toEqual(["2025-01-01", "2025-12-31"]);
    expect(bornesPeriode({ code: "mois_dernier" }, new Date(2026, 0, 15))).toEqual(["2025-12-01", "2025-12-31"]);
    expect(bornesPeriode({ code: "personnalisee", du: "2026-11-01" }, aujourdHui)).toEqual(["2026-11-01", null]);
  });

  it("filtre sur une période (les lignes sans date sont exclues)", () => {
    const aujourdHui = new Date(2026, 11, 10);
    expect(noms(filtrerParPeriode(lignes, col("date"), { code: "annee" }, aujourdHui))).toEqual([
      "Hôtel du Lac",
      "Dupont",
    ]);
    expect(filtrerParPeriode(lignes, col("date"), { code: "toutes" }, aujourdHui)).toHaveLength(4);
  });

  it("trie texte, nombres et dates, vides à la fin", () => {
    expect(noms(trier(lignes, col("nom"), "asc"))).toEqual(["Atelier", "boulangerie Lefèvre", "Dupont", "Hôtel du Lac"]);
    expect(noms(trier(lignes, col("montant"), "desc"))).toEqual(["Hôtel du Lac", "Atelier", "Dupont", "boulangerie Lefèvre"]);
    expect(noms(trier(lignes, col("date"), "asc"))).toEqual(["boulangerie Lefèvre", "Dupont", "Hôtel du Lac", "Atelier"]);
  });

  it("totalise au centime et prépare l'export", () => {
    expect(calculerTotaux(lignes, colonnes)).toEqual({ montant: 1580.5 });
    expect(valeurExport(col("statut"), lignes[0])).toBe("Accepté");
    expect(valeurExport(col("montant"), lignes[2])).toBeNull();
    expect(valeurExport(col("ville"), lignes[2])).toBeNull();
    expect(valeurExport(col("date"), lignes[0])).toBe("2026-12-03");
  });
});
