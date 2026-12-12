-- 0002 : socle commun (numérotation, liens entre documents, journal d'audit, préférences)

-- Compteurs de numérotation des documents (devis, factures…).
-- Le numéro est attribué dans la même transaction que le document : pas de trou.
CREATE TABLE sequences (
    cle           TEXT    PRIMARY KEY,
    format        TEXT    NOT NULL,                      -- ex. 'FA-{AAAA}-{N:5}'
    remise_a_zero TEXT    NOT NULL DEFAULT 'jamais'
                  CHECK (remise_a_zero IN ('jamais', 'annuelle', 'mensuelle')),
    periode       TEXT,                                  -- '2026' ou '2026-12' du compteur en cours
    prochain      INTEGER NOT NULL DEFAULT 1 CHECK (prochain >= 1)
);

-- Transformations d'un document en un autre (devis → commande → facture…).
CREATE TABLE liens_documents (
    id          INTEGER PRIMARY KEY,
    source_type TEXT    NOT NULL,
    source_id   INTEGER NOT NULL,
    cible_type  TEXT    NOT NULL,
    cible_id    INTEGER NOT NULL,
    cree_le     TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    UNIQUE (source_type, source_id, cible_type, cible_id)
);
CREATE INDEX liens_documents_cible ON liens_documents (cible_type, cible_id);

-- Historique des opérations sur les données (qui n'est jamais modifié).
CREATE TABLE journal_audit (
    id        INTEGER PRIMARY KEY,
    date      TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    entite    TEXT    NOT NULL,
    entite_id INTEGER NOT NULL,
    action    TEXT    NOT NULL
              CHECK (action IN ('creation', 'modification', 'archivage', 'restauration', 'validation', 'suppression')),
    details   TEXT                                       -- JSON facultatif
);
CREATE INDEX journal_audit_entite ON journal_audit (entite, entite_id);

CREATE TRIGGER journal_audit_inalterable_maj BEFORE UPDATE ON journal_audit
BEGIN
    SELECT RAISE(ABORT, 'Le journal d''audit ne peut pas être modifié.');
END;
CREATE TRIGGER journal_audit_inalterable_suppr BEFORE DELETE ON journal_audit
BEGIN
    SELECT RAISE(ABORT, 'Le journal d''audit ne peut pas être supprimé.');
END;

-- Préférences de l'application (valeurs JSON) : colonnes des listes, menu, sauvegardes…
CREATE TABLE preferences (
    cle    TEXT PRIMARY KEY,
    valeur TEXT NOT NULL
);
