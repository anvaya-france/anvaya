-- 0006 : catalogue (phase 3) - unités, familles, articles et ouvrages, prix particuliers
-- (listes de prix, quantités, promotions), prix fournisseurs et remises clients.
--
-- Unités de prix : 1/10 000 € (comme le moteur de calcul) ; quantités et coefficients en
-- millièmes ; pourcentages (remise, perte) en centièmes.

-- ---------------------------------------------------------------------------
-- Unités de vente (référentiel, nécessaire à tout article).
-- ---------------------------------------------------------------------------
CREATE TABLE unites (
    id       INTEGER PRIMARY KEY,
    code     TEXT    NOT NULL COLLATE NOCASE UNIQUE CHECK (length(trim(code)) > 0),
    libelle  TEXT    NOT NULL CHECK (length(trim(libelle)) > 0),
    grandeur TEXT    NOT NULL DEFAULT 'piece'
             CHECK (grandeur IN ('piece', 'longueur', 'surface', 'volume', 'masse', 'contenance', 'temps', 'forfait')),
    actif    INTEGER NOT NULL DEFAULT 1 CHECK (actif IN (0, 1)),
    ordre    INTEGER NOT NULL DEFAULT 0
);
INSERT INTO unites (code, libelle, grandeur, ordre) VALUES
    ('u', 'unité', 'piece', 1),
    ('paire', 'paire', 'piece', 2),
    ('boîte', 'boîte', 'piece', 3),
    ('lot', 'lot', 'piece', 4),
    ('ml', 'mètre linéaire', 'longueur', 5),
    ('m²', 'mètre carré', 'surface', 6),
    ('m³', 'mètre cube', 'volume', 7),
    ('kg', 'kilogramme', 'masse', 8),
    ('l', 'litre', 'contenance', 9),
    ('h', 'heure', 'temps', 10),
    ('j', 'jour', 'temps', 11),
    ('forfait', 'forfait', 'forfait', 12);

-- ---------------------------------------------------------------------------
-- Familles d'articles (arborescence). Les comptes sont hérités par les articles ;
-- le taux de TVA et le coefficient ne servent qu'à préremplir un nouvel article.
-- ---------------------------------------------------------------------------
CREATE TABLE familles_articles (
    id           INTEGER PRIMARY KEY,
    parent_id    INTEGER REFERENCES familles_articles (id),
    nom          TEXT    NOT NULL CHECK (length(trim(nom)) > 0),
    compte_vente TEXT    REFERENCES comptes (numero),
    compte_achat TEXT    REFERENCES comptes (numero),
    taux_tva_id  INTEGER REFERENCES taux_tva (id),
    coefficient  INTEGER CHECK (coefficient IS NULL OR coefficient > 0),
    actif        INTEGER NOT NULL DEFAULT 1 CHECK (actif IN (0, 1)),
    ordre        INTEGER NOT NULL DEFAULT 0,
    CHECK (parent_id IS NULL OR parent_id <> id)
);
-- Un nom par niveau (les familles racines ont parent_id vide : coalesce pour les comparer).
CREATE UNIQUE INDEX familles_articles_nom ON familles_articles (coalesce(parent_id, 0), nom COLLATE NOCASE);
CREATE INDEX familles_articles_parent ON familles_articles (parent_id);

-- ---------------------------------------------------------------------------
-- Articles et ouvrages
-- ---------------------------------------------------------------------------
CREATE TABLE articles (
    id           INTEGER PRIMARY KEY,
    code         TEXT    NOT NULL COLLATE NOCASE UNIQUE CHECK (length(trim(code)) > 0),
    designation  TEXT    NOT NULL CHECK (length(trim(designation)) > 0),
    description  TEXT,
    nature       TEXT    NOT NULL
                 CHECK (nature IN ('fourniture', 'produit', 'main_oeuvre', 'prestation', 'sous_traitance', 'ouvrage')),
    famille_id   INTEGER REFERENCES familles_articles (id),
    unite_id     INTEGER NOT NULL REFERENCES unites (id),
    taux_tva_id  INTEGER NOT NULL REFERENCES taux_tva (id),
    prix_achat   INTEGER CHECK (prix_achat IS NULL OR prix_achat >= 0),   -- vide pour un ouvrage (calculé)
    mode_prix    TEXT    NOT NULL DEFAULT 'fixe' CHECK (mode_prix IN ('fixe', 'coefficient', 'composants')),
    coefficient  INTEGER CHECK (coefficient IS NULL OR coefficient > 0),
    prix_vente   INTEGER CHECK (prix_vente IS NULL OR prix_vente >= 0),   -- prix fixé (mode « fixe »)
    compte_vente TEXT    REFERENCES comptes (numero),
    compte_achat TEXT    REFERENCES comptes (numero),
    code_barre   TEXT,
    longueur     INTEGER CHECK (longueur IS NULL OR longueur > 0),        -- mm
    largeur      INTEGER CHECK (largeur IS NULL OR largeur > 0),
    epaisseur    INTEGER CHECK (epaisseur IS NULL OR epaisseur > 0),
    perte_defaut INTEGER NOT NULL DEFAULT 0 CHECK (perte_defaut BETWEEN 0 AND 10000),
    notes        TEXT,
    archive      INTEGER NOT NULL DEFAULT 0 CHECK (archive IN (0, 1)),
    cree_le      TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    modifie_le   TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    CHECK ((nature = 'ouvrage') = (prix_achat IS NULL)),
    CHECK (mode_prix <> 'composants' OR nature = 'ouvrage'),
    CHECK (mode_prix <> 'fixe' OR prix_vente IS NOT NULL),
    CHECK (mode_prix <> 'coefficient' OR coefficient IS NOT NULL)
);
CREATE INDEX articles_famille ON articles (famille_id);
CREATE INDEX articles_compte_vente ON articles (compte_vente);
CREATE INDEX articles_compte_achat ON articles (compte_achat);

-- Composition d'un ouvrage : quantités pour une unité de l'ouvrage, perte (chutes) en %.
CREATE TABLE articles_composants (
    id         INTEGER PRIMARY KEY,
    ouvrage_id INTEGER NOT NULL REFERENCES articles (id) ON DELETE CASCADE,
    article_id INTEGER NOT NULL REFERENCES articles (id),
    quantite   INTEGER NOT NULL CHECK (quantite > 0),
    perte      INTEGER NOT NULL DEFAULT 0 CHECK (perte BETWEEN 0 AND 10000),
    ordre      INTEGER NOT NULL DEFAULT 0,
    UNIQUE (ouvrage_id, article_id),
    CHECK (article_id <> ouvrage_id)
);
CREATE INDEX articles_composants_article ON articles_composants (article_id);

-- Prix particuliers : liste de prix (tarif_id), prix par quantité (tarif vide + quantité
-- minimale) et promotions (dates). Un prix net OU une remise sur le prix de base.
CREATE TABLE prix_particuliers (
    id           INTEGER PRIMARY KEY,
    article_id   INTEGER NOT NULL REFERENCES articles (id) ON DELETE CASCADE,
    tarif_id     INTEGER REFERENCES tarifs (id),
    quantite_min INTEGER NOT NULL DEFAULT 0 CHECK (quantite_min >= 0),
    prix         INTEGER CHECK (prix IS NULL OR prix >= 0),
    remise       INTEGER CHECK (remise IS NULL OR remise BETWEEN 1 AND 10000),
    debut        TEXT,   -- AAAA-MM-JJ
    fin          TEXT,
    libelle      TEXT,
    ordre        INTEGER NOT NULL DEFAULT 0,
    CHECK ((prix IS NULL) <> (remise IS NULL)),
    CHECK (fin IS NULL OR debut IS NULL OR fin >= debut)
);
CREATE UNIQUE INDEX prix_particuliers_unique
    ON prix_particuliers (article_id, coalesce(tarif_id, 0), quantite_min, coalesce(debut, ''), coalesce(fin, ''));
CREATE INDEX prix_particuliers_tarif ON prix_particuliers (tarif_id);

-- Prix fournisseurs : un par fournisseur ; le fournisseur principal donne le prix d'achat.
CREATE TABLE articles_fournisseurs (
    id              INTEGER PRIMARY KEY,
    article_id      INTEGER NOT NULL REFERENCES articles (id) ON DELETE CASCADE,
    fournisseur_id  INTEGER NOT NULL REFERENCES fournisseurs (id),
    reference       TEXT,
    prix_achat      INTEGER NOT NULL CHECK (prix_achat >= 0),   -- prix catalogue, par unité de l'article
    remise          INTEGER NOT NULL DEFAULT 0 CHECK (remise BETWEEN 0 AND 10000),
    conditionnement INTEGER CHECK (conditionnement IS NULL OR conditionnement > 0),   -- multiple de commande
    delai_jours     INTEGER CHECK (delai_jours IS NULL OR delai_jours >= 0),
    date_prix       TEXT,
    principal       INTEGER NOT NULL DEFAULT 0 CHECK (principal IN (0, 1)),
    ordre           INTEGER NOT NULL DEFAULT 0,
    UNIQUE (article_id, fournisseur_id)
);
CREATE UNIQUE INDEX articles_fournisseurs_principal ON articles_fournisseurs (article_id) WHERE principal = 1;
CREATE INDEX articles_fournisseurs_fournisseur ON articles_fournisseurs (fournisseur_id);

-- Remises d'un client sur un article ou une famille (sous-familles comprises).
CREATE TABLE remises_clients (
    id         INTEGER PRIMARY KEY,
    client_id  INTEGER NOT NULL REFERENCES clients (id) ON DELETE CASCADE,
    article_id INTEGER REFERENCES articles (id),
    famille_id INTEGER REFERENCES familles_articles (id),
    remise     INTEGER NOT NULL CHECK (remise BETWEEN 1 AND 10000),
    CHECK ((article_id IS NULL) <> (famille_id IS NULL)),
    UNIQUE (client_id, article_id),
    UNIQUE (client_id, famille_id)
);
CREATE INDEX remises_clients_article ON remises_clients (article_id);
CREATE INDEX remises_clients_famille ON remises_clients (famille_id);
