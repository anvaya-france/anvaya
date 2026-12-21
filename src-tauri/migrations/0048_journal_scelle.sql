-- 0048 : journal scellé (conformité anti-fraude, art. 286-I-3° bis du CGI ; docs/conformite.md).
--
-- Chaque vente, encaissement, annulation, correction et chaque réglage qui touche les montants
-- y ajoute un enregistrement, dans la transaction de l'opération : son contenu (JSON canonique),
-- qui et où (opérateur, compte Windows, poste), la version d'anvaya, les totaux perpétuels après
-- lui, l'empreinte de l'enregistrement précédent, sa propre empreinte (SHA-256) et sa signature
-- Ed25519. Une ligne modifiée casse la chaîne qui suit : la vérification le dit.
-- Les clés publiques des postes qui ont signé sont gardées (`cles_scellement`).

-- Qui a fait l'opération tracée (nom d'opérateur choisi dans anvaya).
ALTER TABLE journal_audit ADD COLUMN operateur TEXT;

CREATE TABLE cles_scellement (
    id           INTEGER PRIMARY KEY,
    -- Clé publique Ed25519, 64 caractères hexadécimaux.
    cle_publique TEXT    NOT NULL UNIQUE CHECK (length(cle_publique) = 64),
    poste        TEXT    NOT NULL,
    creee_le     TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE TRIGGER cles_scellement_figees BEFORE UPDATE ON cles_scellement
BEGIN
    SELECT RAISE(ABORT, 'Une clé de scellement ne se modifie pas.');
END;

CREATE TRIGGER cles_scellement_conservees BEFORE DELETE ON cles_scellement
BEGIN
    SELECT RAISE(ABORT, 'Une clé de scellement ne se supprime pas.');
END;

CREATE TABLE journal_scelle (
    -- 1, 2, 3… sans trou.
    numero                     INTEGER PRIMARY KEY,
    -- UTC, à la seconde.
    horodatage                 TEXT    NOT NULL,
    type                       TEXT    NOT NULL,
    entite                     TEXT,
    entite_id                  INTEGER,
    -- JSON canonique (clés triées, sans espace).
    contenu                    TEXT    NOT NULL,
    operateur                  TEXT    NOT NULL,
    compte                     TEXT    NOT NULL,
    poste                      TEXT    NOT NULL,
    version                    TEXT    NOT NULL,
    -- `officiel`, `non officiel` ou `developpement` (docs/conformite.md).
    build                      TEXT    NOT NULL,
    essai                      INTEGER NOT NULL DEFAULT 0 CHECK (essai IN (0, 1)),
    -- Totaux perpétuels après cet enregistrement, en centimes : valeur nette et valeur absolue.
    total_ventes               INTEGER NOT NULL,
    total_ventes_absolu        INTEGER NOT NULL,
    total_encaissements        INTEGER NOT NULL,
    total_encaissements_absolu INTEGER NOT NULL,
    precedente                 TEXT    NOT NULL CHECK (length(precedente) = 64),
    empreinte                  TEXT    NOT NULL UNIQUE CHECK (length(empreinte) = 64),
    cle_id                     INTEGER NOT NULL REFERENCES cles_scellement (id),
    signature                  TEXT    NOT NULL CHECK (length(signature) = 128)
);
CREATE INDEX journal_scelle_entite ON journal_scelle (entite, entite_id) WHERE entite IS NOT NULL;

-- Un enregistrement ne s'ajoute qu'à la suite du dernier, et ne change plus.
CREATE TRIGGER journal_scelle_suite BEFORE INSERT ON journal_scelle
BEGIN
    SELECT RAISE(ABORT, 'Un enregistrement scellé suit le dernier, sans trou.')
     WHERE NEW.numero <> coalesce((SELECT max(numero) FROM journal_scelle), 0) + 1
        OR NEW.precedente <> coalesce((SELECT empreinte FROM journal_scelle ORDER BY numero DESC LIMIT 1),
                                      '0000000000000000000000000000000000000000000000000000000000000000');
END;

CREATE TRIGGER journal_scelle_fige BEFORE UPDATE ON journal_scelle
BEGIN
    SELECT RAISE(ABORT, 'Un enregistrement scellé ne se modifie pas.');
END;

CREATE TRIGGER journal_scelle_conserve BEFORE DELETE ON journal_scelle
BEGIN
    SELECT RAISE(ABORT, 'Un enregistrement scellé ne se supprime pas.');
END;
