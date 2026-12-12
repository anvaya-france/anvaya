-- 0001 : clients et leurs contacts
--
-- Une seule table pour tous les types de client : les colonnes propres à un
-- type restent NULL pour les autres. Le type pilote les champs obligatoires.

CREATE TABLE clients (
    id                    INTEGER PRIMARY KEY,
    type                  TEXT    NOT NULL
                          CHECK (type IN ('particulier', 'entreprise', 'collectivite', 'association', 'copropriete')),

    -- Particulier
    civilite              TEXT    CHECK (civilite IN ('M.', 'Mme', 'M. et Mme')),
    nom                   TEXT,
    prenom                TEXT,

    -- Personnes morales (entreprise, collectivité, association, copropriété)
    raison_sociale        TEXT,
    forme_juridique       TEXT,   -- SARL, SAS… ou type d'entité publique (Commune, Département…)
    siret                 TEXT    CHECK (siret IS NULL OR (length(siret) = 14 AND siret NOT GLOB '*[^0-9]*')),
    tva_intracom          TEXT,
    rna                   TEXT,   -- Association : numéro RNA (W + 9 caractères)
    code_service          TEXT,   -- Collectivité : code service Chorus Pro
    immatriculation_copro TEXT,   -- Copropriété : n° au registre national des copropriétés
    syndic                TEXT,   -- Copropriété : nom du syndic

    -- Coordonnées et adresse de facturation
    email                 TEXT,
    telephone             TEXT,
    mobile                TEXT,
    adresse_ligne1        TEXT,
    adresse_ligne2        TEXT,
    code_postal           TEXT,
    ville                 TEXT,
    pays                  TEXT    NOT NULL DEFAULT 'France',

    -- Conditions commerciales par défaut
    taux_tva_defaut       REAL    CHECK (taux_tva_defaut IS NULL OR taux_tva_defaut IN (20, 10, 5.5, 0)),
    delai_paiement_jours  INTEGER CHECK (delai_paiement_jours IS NULL OR delai_paiement_jours BETWEEN 0 AND 60),
    autoliquidation       INTEGER NOT NULL DEFAULT 0 CHECK (autoliquidation IN (0, 1)),

    notes                 TEXT,
    archive               INTEGER NOT NULL DEFAULT 0 CHECK (archive IN (0, 1)),
    cree_le               TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    modifie_le            TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),

    CHECK (
        (type = 'particulier' AND nom IS NOT NULL)
        OR (type <> 'particulier' AND raison_sociale IS NOT NULL)
    )
);

CREATE UNIQUE INDEX clients_siret_unique ON clients (siret) WHERE siret IS NOT NULL;
CREATE INDEX clients_type ON clients (type);

CREATE TABLE contacts (
    id         INTEGER PRIMARY KEY,
    client_id  INTEGER NOT NULL REFERENCES clients (id) ON DELETE CASCADE,
    civilite   TEXT    CHECK (civilite IN ('M.', 'Mme')),
    nom        TEXT    NOT NULL,
    prenom     TEXT,
    fonction   TEXT,
    email      TEXT,
    telephone  TEXT,
    principal  INTEGER NOT NULL DEFAULT 0 CHECK (principal IN (0, 1))
);

CREATE INDEX contacts_client ON contacts (client_id);
