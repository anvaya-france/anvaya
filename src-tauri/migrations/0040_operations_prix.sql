-- Étape U6 : opérations sur les prix en masse (hausse, baisse, arrondi), datées et annulables.
-- Règles : docs/catalogue.md « Opérations sur les prix ».

-- Une opération : sa sélection, les prix visés et le calcul (JSON), sa date d'effet. Programmée
-- tant que sa date n'est pas atteinte ; appliquée (avec la copie de la base faite avant) ; annulée.
CREATE TABLE operations_prix (
    id              INTEGER PRIMARY KEY,
    libelle         TEXT    NOT NULL CHECK (length(trim(libelle)) > 0),
    selection       TEXT    NOT NULL CHECK (json_valid(selection)),
    cibles          TEXT    NOT NULL CHECK (json_valid(cibles)),
    calcul          TEXT    NOT NULL CHECK (json_valid(calcul)),
    date_effet      TEXT    NOT NULL CHECK (date(date_effet) = date_effet),
    publier_modeles INTEGER NOT NULL DEFAULT 0 CHECK (publier_modeles IN (0, 1)),
    etat            TEXT    NOT NULL DEFAULT 'programmee' CHECK (etat IN ('programmee', 'appliquee', 'annulee')),
    cree_le         TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    appliquee_le    TEXT,
    annulee_le      TEXT,
    sauvegarde      TEXT,
    bilan           TEXT    CHECK (bilan IS NULL OR json_valid(bilan))
);
CREATE INDEX operations_prix_etat ON operations_prix (etat, date_effet);

-- Chaque prix changé : où (genre et ligne de sa table), l'ancien et le nouveau, pour l'annuler.
CREATE TABLE operations_prix_lignes (
    id           INTEGER PRIMARY KEY,
    operation_id INTEGER NOT NULL REFERENCES operations_prix (id) ON DELETE CASCADE,
    genre        TEXT    NOT NULL
                 CHECK (genre IN ('prix_vente', 'prix_achat', 'prix_fournisseur', 'coefficient', 'bareme', 'grille', 'liste')),
    objet_id     INTEGER NOT NULL,
    article_id   INTEGER REFERENCES articles (id) ON DELETE SET NULL,
    libelle      TEXT    NOT NULL,
    ancien       INTEGER NOT NULL,
    nouveau      INTEGER NOT NULL,
    etat         TEXT    NOT NULL CHECK (etat IN ('appliquee', 'ignoree', 'annulee', 'gardee')),
    motif        TEXT
);
CREATE INDEX operations_prix_lignes_operation ON operations_prix_lignes (operation_id);
CREATE INDEX operations_prix_lignes_article ON operations_prix_lignes (article_id) WHERE article_id IS NOT NULL;
