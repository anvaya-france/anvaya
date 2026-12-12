/** Logique de l'arborescence des familles d'articles (sans Angular, testée seule). */

/** Ce que l'arbre lit d'une famille (famille du catalogue propre ou d'un catalogue fournisseur). */
export interface FamilleArbre {
  id: number | null;
  parentId: number | null;
  nom: string;
  actif: boolean;
}

export interface NoeudFamille<F extends FamilleArbre = FamilleArbre> {
  famille: F;
  id: number;
  niveau: number;
  enfants: NoeudFamille<F>[];
  /** Articles de la famille et de ses sous-familles. */
  total: number;
}

const idDe = (f: FamilleArbre) => f.id ?? 0;

/**
 * Arbre trié comme la liste reçue (ordre, nom). `nombres` : articles par famille
 * (directement rangés) ; le total d'un nœud inclut ses sous-familles. En temps linéaire :
 * un catalogue fournisseur peut avoir des milliers de familles.
 */
export function construireArbre<F extends FamilleArbre>(familles: readonly F[], nombres = new Map<number, number>()): NoeudFamille<F>[] {
  const ids = new Set(familles.map(idDe));
  const enfantsDe = new Map<number | null, F[]>();
  for (const f of familles) {
    const parent = f.parentId !== null && ids.has(f.parentId) ? f.parentId : null;
    const liste = enfantsDe.get(parent);
    if (liste) liste.push(f);
    else enfantsDe.set(parent, [f]);
  }
  const vus = new Set<number>();
  const construire = (parent: number | null, niveau: number): NoeudFamille<F>[] => {
    const noeuds: NoeudFamille<F>[] = [];
    for (const f of enfantsDe.get(parent) ?? []) {
      if (vus.has(idDe(f))) continue;
      vus.add(idDe(f));
      const enfants = construire(idDe(f), niveau + 1);
      const total = (nombres.get(idDe(f)) ?? 0) + enfants.reduce((s, e) => s + e.total, 0);
      noeuds.push({ famille: f, id: idDe(f), niveau, enfants, total });
    }
    return noeuds;
  };
  return construire(null, 0);
}

/** La famille et toutes ses sous-familles. */
export function descendants(familles: readonly FamilleArbre[], id: number): Set<number> {
  const enfantsDe = new Map<number, number[]>();
  for (const f of familles) {
    if (f.parentId === null) continue;
    const liste = enfantsDe.get(f.parentId);
    if (liste) liste.push(idDe(f));
    else enfantsDe.set(f.parentId, [idDe(f)]);
  }
  const resultat = new Set<number>([id]);
  const pile = [id];
  while (pile.length) {
    for (const enfant of enfantsDe.get(pile.pop()!) ?? []) {
      if (!resultat.has(enfant)) {
        resultat.add(enfant);
        pile.push(enfant);
      }
    }
  }
  return resultat;
}

/** « Bois massif › Chêne ». */
export function chemin(familles: readonly FamilleArbre[], id: number | null): string {
  const noms: string[] = [];
  const vus = new Set<number>();
  let courante = familles.find((f) => f.id === id);
  while (courante && !vus.has(idDe(courante))) {
    vus.add(idDe(courante));
    noms.unshift(courante.nom);
    const parent = courante.parentId;
    courante = parent === null ? undefined : familles.find((f) => f.id === parent);
  }
  return noms.join(" › ");
}

/**
 * Options d'une liste déroulante, dans l'ordre de l'arbre, avec un retrait par niveau
 * (« — Chêne »). `exclure` retire une famille et ses sous-familles (choix d'un parent).
 */
export function optionsIndentees(familles: readonly FamilleArbre[], exclure: number | null = null): { id: number; libelle: string }[] {
  const exclues = exclure === null ? new Set<number>() : descendants(familles, exclure);
  const options: { id: number; libelle: string }[] = [];
  const parcourir = (noeuds: NoeudFamille<FamilleArbre>[]) => {
    for (const n of noeuds) {
      if (exclues.has(n.id)) continue;
      options.push({ id: n.id, libelle: `${"— ".repeat(n.niveau)}${n.famille.nom}` });
      parcourir(n.enfants);
    }
  };
  parcourir(construireArbre(familles));
  return options;
}

/** Nombre d'articles rangés directement dans chaque famille. */
export function compterParFamille(articles: readonly { familleId: number | null }[]): Map<number, number> {
  const nombres = new Map<number, number>();
  for (const a of articles) {
    if (a.familleId !== null) nombres.set(a.familleId, (nombres.get(a.familleId) ?? 0) + 1);
  }
  return nombres;
}
