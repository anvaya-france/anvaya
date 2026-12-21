-- 0049 : restauration tracée (conformité anti-fraude ; docs/conformite.md « Restauration »).
--
-- Restaurer une sauvegarde plus ancienne écarte les ventes et les règlements enregistrés depuis.
-- Ils sont recopiés ici depuis la copie de sécurité prise juste avant (lecture seule), avec la
-- restauration qui les a écartés ; leurs numéros ne sont jamais réattribués (les compteurs ne
-- reculent pas) et la restauration est scellée au journal.

CREATE TABLE pieces_ecartees (
    id              INTEGER PRIMARY KEY,
    -- Quand la restauration a eu lieu (UTC), et le numéro de son enregistrement scellé.
    restauration_le TEXT    NOT NULL,
    scellement      INTEGER,
    -- Fichier restauré, et copie de sécurité de la base d'avant (dossier des sauvegardes).
    sauvegarde      TEXT    NOT NULL,
    copie_avant     TEXT    NOT NULL,
    -- `facture`, `avoir`, `encaissement`, `remboursement`.
    type            TEXT    NOT NULL,
    numero          TEXT    NOT NULL,
    date            TEXT,
    montant         INTEGER,
    -- Contenu de la pièce, tel que le journal scellé le calcule (docs/conformite.md).
    contenu         TEXT    NOT NULL
);
CREATE INDEX pieces_ecartees_restauration ON pieces_ecartees (restauration_le);

CREATE TRIGGER pieces_ecartees_figees BEFORE UPDATE ON pieces_ecartees
BEGIN
    SELECT RAISE(ABORT, 'Une pièce écartée par une restauration ne se modifie pas.');
END;

CREATE TRIGGER pieces_ecartees_conservees BEFORE DELETE ON pieces_ecartees
BEGIN
    SELECT RAISE(ABORT, 'Une pièce écartée par une restauration ne se supprime pas.');
END;
