-- 0050 : archives fiscales (conformité anti-fraude ; docs/conformite.md « Archives fiscales »).
-- Chaque archive générée est notée ici et scellée au journal (`archive`). Rien ne se modifie.

CREATE TABLE archives_fiscales (
    id              INTEGER PRIMARY KEY,
    du              TEXT    NOT NULL,
    au              TEXT    NOT NULL,
    fichier         TEXT    NOT NULL,
    chemin          TEXT    NOT NULL,
    sha256          TEXT    NOT NULL CHECK (length(sha256) = 64),
    enregistrements INTEGER NOT NULL,
    creee_le        TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE TRIGGER archives_fiscales_figees BEFORE UPDATE ON archives_fiscales
BEGIN
    SELECT RAISE(ABORT, 'Une archive fiscale générée ne se modifie pas.');
END;

CREATE TRIGGER archives_fiscales_conservees BEFORE DELETE ON archives_fiscales
BEGIN
    SELECT RAISE(ABORT, 'Une archive fiscale générée ne se retire pas de la liste.');
END;
