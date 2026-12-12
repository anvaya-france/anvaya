-- 0016 : catalogues fournisseurs (étape C5a) : import de leurs tarifs, historique des imports,
-- données propres aux articles importés. Colonnes et tables ajoutées : rien d'existant ne change.

-- Réglages du dernier import réussi (JSON : feuille, ligne d'en-tête, encodage, séparateur,
-- correspondance des colonnes, unités et taux reconnus) et famille liée du catalogue entier
-- (ses articles sans famille liée plus proche en prennent les réglages).
ALTER TABLE catalogues ADD COLUMN reglages_import TEXT;
ALTER TABLE catalogues ADD COLUMN famille_liee_id INTEGER REFERENCES familles_articles (id);
CREATE INDEX catalogues_famille_liee ON catalogues (famille_liee_id) WHERE famille_liee_id IS NOT NULL;

-- Historique des imports d'un catalogue (et la copie de sécurité faite juste avant).
CREATE TABLE catalogues_imports (
    id              INTEGER PRIMARY KEY,
    catalogue_id    INTEGER NOT NULL REFERENCES catalogues (id) ON DELETE CASCADE,
    date            TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    fichier         TEXT    NOT NULL CHECK (length(trim(fichier)) > 0),
    format          TEXT    NOT NULL CHECK (format IN ('csv', 'xlsx', 'xls')),
    fabdis          TEXT,
    partiel         INTEGER NOT NULL DEFAULT 0 CHECK (partiel IN (0, 1)),
    lignes          INTEGER NOT NULL DEFAULT 0 CHECK (lignes >= 0),
    crees           INTEGER NOT NULL DEFAULT 0 CHECK (crees >= 0),
    modifies        INTEGER NOT NULL DEFAULT 0 CHECK (modifies >= 0),
    inchanges       INTEGER NOT NULL DEFAULT 0 CHECK (inchanges >= 0),
    reactives       INTEGER NOT NULL DEFAULT 0 CHECK (reactives >= 0),
    archives        INTEGER NOT NULL DEFAULT 0 CHECK (archives >= 0),
    erreurs         INTEGER NOT NULL DEFAULT 0 CHECK (erreurs >= 0),
    familles_creees INTEGER NOT NULL DEFAULT 0 CHECK (familles_creees >= 0),
    sauvegarde      TEXT
);
CREATE INDEX catalogues_imports_catalogue ON catalogues_imports (catalogue_id, id);

-- Ce que le fichier du fournisseur dit d'un article importé, hors de la fiche article :
-- marque, référence du fabricant, prix du fichier pour sa quantité de prix (QT de FAB-DIS ;
-- le prix public unitaire est articles.prix_vente), date du prix, état (actif, fin de vie,
-- arrêté), texte de recherche (minuscules sans accents) et empreinte de la ligne lue
-- (sha256 : une ligne inchangée n'est pas réécrite).
CREATE TABLE articles_importes (
    article_id          INTEGER PRIMARY KEY REFERENCES articles (id) ON DELETE CASCADE,
    marque              TEXT,
    reference_fabricant TEXT,
    prix_fichier        INTEGER CHECK (prix_fichier IS NULL OR prix_fichier >= 0),
    quantite_prix       INTEGER NOT NULL DEFAULT 1000 CHECK (quantite_prix > 0),
    date_prix           TEXT,
    etat                TEXT    NOT NULL DEFAULT 'actif' CHECK (etat IN ('actif', 'fin_de_vie', 'arrete')),
    recherche           TEXT    NOT NULL,
    empreinte           TEXT    NOT NULL CHECK (length(empreinte) = 64)
);

-- La liste des unités compte leurs articles.
CREATE INDEX articles_unite ON articles (unite_id);
