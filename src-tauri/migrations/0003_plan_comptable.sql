-- 0003 : plan comptable et journaux
-- Les comptes du PCG 2025 sont insérés par 0003_plan_comptable_donnees.sql (fichier généré).

CREATE TABLE comptes (
    numero  TEXT    PRIMARY KEY
            CHECK (length(numero) BETWEEN 2 AND 12
                   AND numero NOT GLOB '*[^0-9]*'
                   AND substr(numero, 1, 1) BETWEEN '1' AND '8'),
    libelle TEXT    NOT NULL CHECK (length(trim(libelle)) > 0),
    -- 'pcg' : compte du plan comptable général (désactivable, non supprimable)
    -- 'utilisateur' : compte créé dans l'application (supprimable tant qu'il n'est pas utilisé)
    origine TEXT    NOT NULL DEFAULT 'utilisateur' CHECK (origine IN ('pcg', 'utilisateur')),
    actif   INTEGER NOT NULL DEFAULT 1 CHECK (actif IN (0, 1))
);

CREATE TABLE journaux (
    code    TEXT    PRIMARY KEY CHECK (length(code) BETWEEN 1 AND 6 AND code NOT GLOB '*[^A-Z0-9]*'),
    libelle TEXT    NOT NULL CHECK (length(trim(libelle)) > 0),
    type    TEXT    NOT NULL CHECK (type IN ('achats', 'ventes', 'banque', 'caisse', 'od', 'an')),
    actif   INTEGER NOT NULL DEFAULT 1 CHECK (actif IN (0, 1))
);

INSERT INTO journaux (code, libelle, type) VALUES
    ('HA', 'Achats', 'achats'),
    ('VE', 'Ventes', 'ventes'),
    ('BQ', 'Banque', 'banque'),
    ('CA', 'Caisse', 'caisse'),
    ('OD', 'Opérations diverses', 'od'),
    ('AN', 'À-nouveaux', 'an');
