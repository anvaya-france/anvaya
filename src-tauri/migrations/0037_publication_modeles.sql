-- Étape U2 : brouillon, cas de test et publication datée des modèles de configuration.
-- Une version fige, pour chaque article qui utilise le modèle, ce qui définit ses choix et son
-- prix (modèle chargé avec les réglages de l'article, barèmes des réponses et de l'article) ;
-- un devis prend la version en vigueur à sa date. Règles : docs/configurateur.md.

-- Dernier numéro de version donné : une version programmée puis annulée ne rend pas le sien
-- (un devis daté après sa date d'effet a pu l'utiliser).
ALTER TABLE modeles_configuration ADD COLUMN derniere_version INTEGER NOT NULL DEFAULT 0;

CREATE TABLE modeles_versions (
    id            INTEGER PRIMARY KEY,
    modele_id     INTEGER NOT NULL REFERENCES modeles_configuration (id) ON DELETE CASCADE,
    numero        INTEGER NOT NULL CHECK (numero >= 1),
    date_effet    TEXT    NOT NULL CHECK (date_effet GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
    publie_le     TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    note          TEXT,
    -- Republication (retour arrière) : le numéro de la version reprise.
    source_numero INTEGER
);
CREATE UNIQUE INDEX modeles_versions_numero ON modeles_versions (modele_id, numero);
CREATE INDEX modeles_versions_effet ON modeles_versions (modele_id, date_effet);

-- Ce que la version fige pour un article (JSON, format `configurateur::publication`).
CREATE TABLE modeles_versions_articles (
    version_id INTEGER NOT NULL REFERENCES modeles_versions (id) ON DELETE CASCADE,
    article_id INTEGER NOT NULL REFERENCES articles (id) ON DELETE CASCADE,
    contenu    TEXT    NOT NULL CHECK (json_valid(contenu)),
    PRIMARY KEY (version_id, article_id)
);
CREATE INDEX modeles_versions_articles_article ON modeles_versions_articles (article_id);

-- Images des vignettes d'une version : gardées tant que la version existe.
CREATE TABLE modeles_versions_medias (
    version_id INTEGER NOT NULL REFERENCES modeles_versions (id) ON DELETE CASCADE,
    media_id   INTEGER NOT NULL REFERENCES medias (id),
    PRIMARY KEY (version_id, media_id)
);

-- Une version publiée ne change plus (une version programmée peut seulement être supprimée).
CREATE TRIGGER modeles_versions_figees BEFORE UPDATE ON modeles_versions
BEGIN
    SELECT RAISE(ABORT, 'Une version publiée ne se modifie pas.');
END;
CREATE TRIGGER modeles_versions_articles_figes BEFORE UPDATE ON modeles_versions_articles
BEGIN
    SELECT RAISE(ABORT, 'Une version publiée ne se modifie pas.');
END;

-- Cas de test : une configuration de référence et son prix attendu (prix catalogue HT
-- unitaire, 1/10 000 €), rejoués avant chaque publication.
CREATE TABLE modeles_cas_test (
    id           INTEGER PRIMARY KEY,
    modele_id    INTEGER NOT NULL REFERENCES modeles_configuration (id) ON DELETE CASCADE,
    article_id   INTEGER NOT NULL REFERENCES articles (id) ON DELETE CASCADE,
    nom          TEXT    NOT NULL CHECK (length(trim(nom)) > 0),
    saisie       TEXT    NOT NULL CHECK (json_valid(saisie)),
    quantite     INTEGER NOT NULL DEFAULT 1000 CHECK (quantite > 0),
    prix_attendu INTEGER NOT NULL,
    cree_le      TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    modifie_le   TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
CREATE UNIQUE INDEX modeles_cas_test_nom ON modeles_cas_test (modele_id, nom COLLATE NOCASE);
