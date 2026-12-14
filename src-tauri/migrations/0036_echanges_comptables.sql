-- 0036 : comptabilité générale, étape 10F (docs/comptabilite.md) : exports pour le comptable
-- (FEC, EBP, Sage, Quadratus, Cegid) et imports d'écritures (FEC, CSV ou Excel).

-- Historique des échanges : chaque fichier écrit ou lu.
CREATE TABLE echanges_comptables (
    id         INTEGER PRIMARY KEY,
    sens       TEXT    NOT NULL CHECK (sens IN ('export', 'import')),
    format     TEXT    NOT NULL,
    du         TEXT,
    au         TEXT,
    fichier    TEXT    NOT NULL,
    -- SHA-256 du fichier importé : le même fichier ne s'importe pas deux fois.
    empreinte  TEXT,
    ecritures  INTEGER NOT NULL DEFAULT 0,
    lignes     INTEGER NOT NULL DEFAULT 0,
    -- Réglages de l'échange (JSON) : journal, nouvelles seulement, comptes de tiers, mode d'import…
    details    TEXT,
    -- Import annulé : ses écritures (pas encore validées) sont supprimées.
    annule_le  TEXT,
    cree_le    TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
CREATE INDEX echanges_comptables_empreinte ON echanges_comptables (empreinte) WHERE empreinte IS NOT NULL;

-- L'import d'où vient une écriture (origine `import`).
ALTER TABLE ecritures ADD COLUMN echange_id INTEGER REFERENCES echanges_comptables (id);
CREATE INDEX ecritures_echange ON ecritures (echange_id) WHERE echange_id IS NOT NULL;
