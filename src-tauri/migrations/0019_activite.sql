-- Application pour tout métier (étape G2) : activité de l'entreprise. Les mentions des
-- travaux du bâtiment (début et lieu des travaux, déchets, garantie décennale, attestation de
-- TVA réduite) ne valent que pour « travaux » ; une base existante le reste. Règles :
-- docs/activite.md.
ALTER TABLE societe ADD COLUMN activite TEXT NOT NULL DEFAULT 'travaux'
    CHECK (activite IN ('travaux', 'fabrication_vente', 'services'));
