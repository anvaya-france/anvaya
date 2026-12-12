import { Injectable, computed, signal } from "@angular/core";

import {
  Client,
  Devis,
  DevisDetail,
} from "./models";
import { ilYA } from "./utils";

const CLIENTS: Client[] = [
  { id: "c1", nom: "Martin Dupont", type: "Particulier", email: "martin.dupont@exemple.fr", telephone: "06 12 45 78 90", ville: "Lyon" },
  { id: "c2", nom: "Sophie Bernard", type: "Particulier", email: "sophie.bernard@exemple.fr", telephone: "06 23 56 89 01", ville: "Annecy" },
  { id: "c3", nom: "Boulangerie Lefèvre", contact: "Julien Lefèvre", type: "Professionnel", email: "contact@boulangerie-lefevre.exemple.fr", telephone: "04 78 12 34 56", ville: "Villeurbanne" },
  { id: "c4", nom: "SCI Les Tilleuls", contact: "Claire Moreau", type: "Professionnel", email: "c.moreau@sci-tilleuls.exemple.fr", telephone: "04 76 45 67 89", ville: "Grenoble" },
  { id: "c5", nom: "Thomas Girard", type: "Particulier", email: "thomas.girard@exemple.fr", telephone: "07 81 23 45 67", ville: "Chambéry" },
  { id: "c6", nom: "Hôtel du Lac", contact: "Nathalie Roux", type: "Professionnel", email: "direction@hoteldulac.exemple.fr", telephone: "04 50 70 12 34", ville: "Évian-les-Bains" },
  { id: "c7", nom: "Camille Fournier", type: "Particulier", email: "camille.fournier@exemple.fr", telephone: "06 45 67 12 89", ville: "Bourg-en-Bresse" },
  { id: "c8", nom: "Mairie de Saint-Genis", contact: "Service technique", type: "Professionnel", email: "technique@saint-genis.exemple.fr", telephone: "04 78 56 23 10", ville: "Saint-Genis-Laval" },
  { id: "c9", nom: "Antoine Mercier", type: "Particulier", email: "antoine.mercier@exemple.fr", telephone: "06 98 76 54 32", ville: "Valence" },
];

type DevisSource = Omit<Devis, "id" | "numero" | "date"> & { joursAvant: number };

/** Du plus ancien au plus récent : l'ordre donne la numérotation. */
const DEVIS_SOURCE: DevisSource[] = [
  { clientId: "c8", objet: "Remplacement des portes de l'école", joursAvant: 118, montantHT: 18450, tauxTVA: 20, statut: "accepte" },
  { clientId: "c2", objet: "Bibliothèque murale sur mesure", joursAvant: 96, montantHT: 3280, tauxTVA: 10, statut: "refuse" },
  { clientId: "c6", objet: "Agencement de 12 chambres", joursAvant: 74, montantHT: 26900, tauxTVA: 20, statut: "accepte" },
  { clientId: "c9", objet: "Parc de 8 PC de bureau assemblés", joursAvant: 58, montantHT: 8450, tauxTVA: 20, statut: "accepte" },
  { clientId: "c5", objet: "Volets battants en mélèze (6 paires)", joursAvant: 47, montantHT: 5620, tauxTVA: 10, statut: "refuse" },
  { clientId: "c4", objet: "Parquet massif chêne, 60 m²", joursAvant: 39, montantHT: 11760, tauxTVA: 10, statut: "accepte" },
  { clientId: "c3", objet: "Comptoir et agencement de boutique", joursAvant: 27, montantHT: 12600, tauxTVA: 20, statut: "accepte" },
  { clientId: "c1", objet: "Escalier quart tournant en chêne", joursAvant: 19, montantHT: 9350, tauxTVA: 10, statut: "accepte" },
  { clientId: "c7", objet: "Trois vélos de ville sur mesure", joursAvant: 14, montantHT: 4980, tauxTVA: 20, statut: "envoye" },
  { clientId: "c6", objet: "Pergola en douglas, terrasse du restaurant", joursAvant: 9, montantHT: 11200, tauxTVA: 20, statut: "envoye" },
  { clientId: "c2", objet: "Mise à niveau de 4 ordinateurs", joursAvant: 6, montantHT: 2740, tauxTVA: 20, statut: "accepte" },
  { clientId: "c1", objet: "Terrasse en mélèze, 25 m²", joursAvant: 4, montantHT: 6150, tauxTVA: 10, statut: "envoye" },
  { clientId: "c4", objet: "Remplacement des fenêtres bois", joursAvant: 2, montantHT: 14300, tauxTVA: 10, statut: "envoye" },
  { clientId: "c5", objet: "Porte d'entrée en chêne", joursAvant: 1, montantHT: 3890, tauxTVA: 10, statut: "brouillon" },
  { clientId: "c9", objet: "Cuisine sur mesure en frêne", joursAvant: 0, montantHT: 15400, tauxTVA: 10, statut: "brouillon" },
];

const DEVIS: Devis[] = DEVIS_SOURCE.map(({ joursAvant, ...d }, i) => {
  const date = ilYA(joursAvant);
  const numero = `DEV-${date.getFullYear()}-${String(i + 101).padStart(4, "0")}`;
  return { ...d, id: `d${i + 1}`, numero, date };
});

/**
 * Données de démonstration en mémoire.
 * À remplacer plus tard par un vrai stockage (API, base locale Tauri…).
 */
@Injectable({ providedIn: "root" })
export class MockDataService {
  readonly clients = signal<readonly Client[]>(CLIENTS).asReadonly();
  readonly devis = signal<readonly Devis[]>(DEVIS).asReadonly();

  private readonly clientsParId = computed(
    () => new Map(this.clients().map((c) => [c.id, c])),
  );

  /** Devis avec client et montant TTC, du plus récent au plus ancien. */
  readonly devisDetails = computed<DevisDetail[]>(() => {
    const parId = this.clientsParId();
    return this.devis()
      .map((d) => ({
        ...d,
        client: parId.get(d.clientId)!,
        montantTTC: Math.round(d.montantHT * (1 + d.tauxTVA / 100) * 100) / 100,
      }))
      .sort((a, b) => b.date.getTime() - a.date.getTime());
  });
}
