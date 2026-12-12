-- Transmissions de factures et avoirs électroniques vers une Plateforme de Dématérialisation
-- Partenaire (PDP / Plateforme Agréée, ex. Super PDP).

CREATE TABLE transmissions_pdp (
    id                 INTEGER PRIMARY KEY,
    document_id        INTEGER NOT NULL REFERENCES documents_vente(id) ON DELETE CASCADE,
    fichier_id         INTEGER REFERENCES documents_fichiers(id) ON DELETE SET NULL,
    fournisseur        TEXT NOT NULL DEFAULT 'superpdp',
    environnement      TEXT NOT NULL CHECK (environnement IN ('sandbox', 'production')),
    identifiant_pdp    TEXT,
    reference_externe  TEXT,
    regle_traitement   TEXT,
    statut_code        TEXT NOT NULL,
    statut_libelle     TEXT NOT NULL,
    evenements_json    TEXT NOT NULL DEFAULT '[]',
    erreur             TEXT,
    envoye_le          TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    mis_a_jour_le      TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE INDEX idx_transmissions_pdp_document ON transmissions_pdp (document_id, id DESC);
CREATE INDEX idx_transmissions_pdp_externe ON transmissions_pdp (fournisseur, identifiant_pdp)
    WHERE identifiant_pdp IS NOT NULL;
