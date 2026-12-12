-- 0022 : métiers du bâtiment (étape G3). Règles : docs/activite.md.
--
-- 1. Métier principal et autres métiers d'une entreprise de travaux. Les codes viennent de la
--    liste de parametres/metiers.rs (vérifiés à l'enregistrement, pas ici : la liste peut
--    s'allonger sans migration). Une base existante n'a aucun métier.
ALTER TABLE societe ADD COLUMN metier TEXT;
ALTER TABLE societe ADD COLUMN autres_metiers TEXT NOT NULL DEFAULT '[]'
    CHECK (json_valid(autres_metiers) AND json_type(autres_metiers) = 'array');

-- 2. Qualifications professionnelles (RGE, Qualibat, Qualifelec…), imprimées au pied des devis
--    et des factures. Une qualification échue à la date du document n'est pas imprimée.
CREATE TABLE societe_qualifications (
    id              INTEGER PRIMARY KEY,
    ordre           INTEGER NOT NULL,
    nom             TEXT    NOT NULL CHECK (trim(nom) <> ''),
    numero          TEXT,
    domaine         TEXT,
    valide_jusqu_au TEXT    CHECK (valide_jusqu_au IS NULL OR valide_jusqu_au GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]')
);
