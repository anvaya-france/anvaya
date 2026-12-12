-- 0004 : paramètres de l'entreprise (Fichier › Préférences)

-- Entreprise : une seule ligne.
CREATE TABLE societe (
    id               INTEGER PRIMARY KEY CHECK (id = 1),
    forme_juridique  TEXT    NOT NULL DEFAULT 'EI'
                     CHECK (forme_juridique IN ('EI', 'micro', 'EIRL', 'EURL', 'SARL', 'SASU', 'SAS', 'SA', 'SNC', 'SCOP', 'autre')),
    raison_sociale   TEXT    NOT NULL DEFAULT '',
    nom_commercial   TEXT,
    siret            TEXT    CHECK (siret IS NULL OR (length(siret) = 14 AND siret NOT GLOB '*[^0-9]*')),
    tva_intracom     TEXT,
    code_ape         TEXT,
    immatriculation  TEXT,   -- ex. « RCS Lyon 123 456 789 » ou « RM 69 123 456 789 »
    capital          INTEGER CHECK (capital IS NULL OR capital >= 0),   -- centimes
    adresse_ligne1   TEXT,
    adresse_ligne2   TEXT,
    code_postal      TEXT,
    ville            TEXT,
    pays             TEXT    NOT NULL DEFAULT 'France',
    telephone        TEXT,
    email            TEXT,
    site_web         TEXT,
    -- TVA : régime normal ou franchise en base (« TVA non applicable, art. 293 B du CGI »),
    -- et option pour le paiement de la TVA d'après les débits (prestations de services).
    regime_tva       TEXT    NOT NULL DEFAULT 'normal' CHECK (regime_tva IN ('normal', 'franchise')),
    tva_sur_debits   INTEGER NOT NULL DEFAULT 0 CHECK (tva_sur_debits IN (0, 1)),
    -- Assurance professionnelle (décennale / RC Pro), obligatoire sur les devis et factures du bâtiment.
    assurance_nom     TEXT,
    assurance_adresse TEXT,
    assurance_police  TEXT,
    assurance_zone    TEXT,
    -- Médiateur de la consommation (ventes aux particuliers).
    mediateur_nom    TEXT,
    mediateur_site   TEXT,
    ics              TEXT,   -- identifiant créancier SEPA
    logo             BLOB,
    logo_type        TEXT    CHECK (logo_type IS NULL OR logo_type IN ('image/png', 'image/jpeg', 'image/webp')),
    configuree       INTEGER NOT NULL DEFAULT 0 CHECK (configuree IN (0, 1)),
    modifie_le       TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
INSERT INTO societe (id) VALUES (1);

-- Exercices comptables. Le premier est l'année civile en cours, modifiable dans l'assistant.
CREATE TABLE exercices (
    id           INTEGER PRIMARY KEY,
    date_debut   TEXT    NOT NULL,
    date_fin     TEXT    NOT NULL,
    cloture      INTEGER NOT NULL DEFAULT 0 CHECK (cloture IN (0, 1)),
    date_cloture TEXT,
    CHECK (date_fin > date_debut)
);
INSERT INTO exercices (date_debut, date_fin) VALUES
    (strftime('%Y', 'now', 'localtime') || '-01-01', strftime('%Y', 'now', 'localtime') || '-12-31');

-- Taux de TVA (en centièmes de pourcent).
CREATE TABLE taux_tva (
    id                INTEGER PRIMARY KEY,
    libelle           TEXT    NOT NULL CHECK (length(trim(libelle)) > 0),
    taux              INTEGER NOT NULL CHECK (taux BETWEEN 0 AND 10000),
    compte_collecte   TEXT    REFERENCES comptes (numero),
    compte_deductible TEXT    REFERENCES comptes (numero),
    mention           TEXT,   -- mention imprimée sur les documents (ex. autoliquidation)
    par_defaut        INTEGER NOT NULL DEFAULT 0 CHECK (par_defaut IN (0, 1)),
    actif             INTEGER NOT NULL DEFAULT 1 CHECK (actif IN (0, 1)),
    ordre             INTEGER NOT NULL DEFAULT 0,
    CHECK (par_defaut = 0 OR actif = 1)
);
CREATE UNIQUE INDEX taux_tva_un_seul_defaut ON taux_tva (par_defaut) WHERE par_defaut = 1;

INSERT INTO taux_tva (libelle, taux, compte_collecte, compte_deductible, mention, par_defaut, actif, ordre) VALUES
    ('TVA 20 %', 2000, '44571', '44566', NULL, 1, 1, 1),
    ('TVA 10 %', 1000, '44571', '44566', NULL, 0, 1, 2),
    ('TVA 5,5 %', 550, '44571', '44566', NULL, 0, 1, 3),
    ('TVA 2,1 %', 210, '44571', '44566', NULL, 0, 0, 4),
    ('Autoliquidation (sous-traitance BTP)', 0, NULL, NULL,
        'Autoliquidation : TVA due par le preneur (art. 283-2 nonies du CGI).', 0, 1, 5),
    ('Exonérée', 0, NULL, NULL, 'Exonération de TVA.', 0, 1, 6);

-- Moyens de paiement : liste fixe, comptes modifiables.
CREATE TABLE moyens_paiement (
    code    TEXT    PRIMARY KEY CHECK (code IN ('cheque', 'virement', 'carte', 'especes', 'prelevement', 'traite')),
    libelle TEXT    NOT NULL,
    compte  TEXT    REFERENCES comptes (numero),
    actif   INTEGER NOT NULL DEFAULT 1 CHECK (actif IN (0, 1)),
    ordre   INTEGER NOT NULL DEFAULT 0
);
INSERT INTO moyens_paiement (code, libelle, compte, ordre) VALUES
    ('virement', 'Virement', '512', 1),
    ('cheque', 'Chèque', '5112', 2),
    ('carte', 'Carte bancaire', '512', 3),
    ('especes', 'Espèces', '53', 4),
    ('prelevement', 'Prélèvement SEPA', '512', 5),
    ('traite', 'Traite / LCR', '5113', 6);

-- Conditions de paiement. Délai légal entre professionnels (art. L441-10 du Code de commerce) :
-- 60 jours après la date de facture, ou 45 jours fin de mois.
CREATE TABLE conditions_paiement (
    id           INTEGER PRIMARY KEY,
    libelle      TEXT    NOT NULL CHECK (length(trim(libelle)) > 0),
    jours        INTEGER NOT NULL DEFAULT 0 CHECK (jours BETWEEN 0 AND 60),
    fin_de_mois  INTEGER NOT NULL DEFAULT 0 CHECK (fin_de_mois IN (0, 1)),
    jour_du_mois INTEGER CHECK (jour_du_mois IS NULL OR jour_du_mois BETWEEN 1 AND 31),
    moyen        TEXT    REFERENCES moyens_paiement (code),
    actif        INTEGER NOT NULL DEFAULT 1 CHECK (actif IN (0, 1)),
    ordre        INTEGER NOT NULL DEFAULT 0,
    CHECK (fin_de_mois = 0 OR jours <= 45),
    CHECK (jour_du_mois IS NULL OR (fin_de_mois = 0 AND jours <= 30))
);
INSERT INTO conditions_paiement (libelle, jours, fin_de_mois, moyen, ordre) VALUES
    ('À réception', 0, 0, 'virement', 1),
    ('30 jours', 30, 0, 'virement', 2),
    ('30 jours fin de mois', 30, 1, 'virement', 3),
    ('45 jours fin de mois', 45, 1, 'virement', 4),
    ('60 jours', 60, 0, 'virement', 5);

-- Banques de l'entreprise. La banque par défaut fournit le RIB imprimé sur les documents.
CREATE TABLE banques (
    id            INTEGER PRIMARY KEY,
    nom           TEXT    NOT NULL CHECK (length(trim(nom)) > 0),
    domiciliation TEXT,
    iban          TEXT,
    bic           TEXT,
    compte        TEXT    REFERENCES comptes (numero),
    journal       TEXT    REFERENCES journaux (code),
    par_defaut    INTEGER NOT NULL DEFAULT 0 CHECK (par_defaut IN (0, 1)),
    actif         INTEGER NOT NULL DEFAULT 1 CHECK (actif IN (0, 1)),
    CHECK (par_defaut = 0 OR actif = 1)
);
CREATE UNIQUE INDEX banques_une_seule_par_defaut ON banques (par_defaut) WHERE par_defaut = 1;

-- Comptes utilisés par défaut par les écritures automatiques (équivalent de PREFS_COMPTE).
CREATE TABLE comptes_defaut (
    cle    TEXT PRIMARY KEY,
    compte TEXT NOT NULL REFERENCES comptes (numero)
);
INSERT INTO comptes_defaut (cle, compte) VALUES
    ('clients', '411'),
    ('fournisseurs', '401'),
    ('vente_produits', '701'),
    ('travaux', '704'),
    ('vente_services', '706'),
    ('vente_marchandises', '707'),
    ('port_vente', '7085'),
    ('achats_matieres', '601'),
    ('achats_marchandises', '607'),
    ('sous_traitance', '604'),
    ('port_achat', '6241'),
    ('tva_collectee', '44571'),
    ('tva_deductible', '44566'),
    ('tva_immobilisations', '44562'),
    ('tva_intracom', '4452'),
    ('avances_clients', '4191'),
    ('retenues_garantie', '4117'),
    ('cheques_a_encaisser', '5112'),
    ('caisse', '53'),
    ('banque', '512'),
    ('ecarts_reglement_charge', '658'),
    ('ecarts_reglement_produit', '758'),
    ('resultat_benefice', '120'),
    ('resultat_perte', '129'),
    ('bilan_ouverture', '890'),
    ('bilan_cloture', '891');

-- Réglages des documents commerciaux : une seule ligne.
CREATE TABLE parametres_documents (
    id                         INTEGER PRIMARY KEY CHECK (id = 1),
    validite_devis_jours       INTEGER NOT NULL DEFAULT 30 CHECK (validite_devis_jours BETWEEN 1 AND 365),
    acompte_pourcent           INTEGER NOT NULL DEFAULT 3000 CHECK (acompte_pourcent BETWEEN 0 AND 10000),
    retenue_garantie_active    INTEGER NOT NULL DEFAULT 0 CHECK (retenue_garantie_active IN (0, 1)),
    -- Retenue de garantie : 5 % au plus (loi n° 71-584 du 16 juillet 1971).
    retenue_garantie_pourcent  INTEGER NOT NULL DEFAULT 500 CHECK (retenue_garantie_pourcent BETWEEN 0 AND 500),
    penalites_retard           TEXT    NOT NULL DEFAULT
        'En cas de retard de paiement, des pénalités égales à trois fois le taux d''intérêt légal sont exigibles (art. L441-10 du Code de commerce).',
    indemnite_recouvrement     INTEGER NOT NULL DEFAULT 1 CHECK (indemnite_recouvrement IN (0, 1)),
    escompte                   TEXT    NOT NULL DEFAULT 'Pas d''escompte pour paiement anticipé.',
    mentions_devis             TEXT    NOT NULL DEFAULT 'Devis gratuit. Bon pour accord : date, signature et mention « Bon pour travaux ».',
    mentions_facture           TEXT    NOT NULL DEFAULT '',
    conditions_generales       TEXT    NOT NULL DEFAULT '',
    condition_clients          INTEGER REFERENCES conditions_paiement (id),
    condition_fournisseurs     INTEGER REFERENCES conditions_paiement (id)
);
INSERT INTO parametres_documents (id, condition_clients, condition_fournisseurs) VALUES (1, 1, 3);

-- Numérotation des documents (table créée en 0002).
INSERT INTO sequences (cle, format, remise_a_zero) VALUES
    ('devis', 'D{AAAA}-{N:4}', 'annuelle'),
    ('commande_client', 'C{AAAA}-{N:4}', 'annuelle'),
    ('bon_livraison', 'BL{AAAA}-{N:4}', 'annuelle'),
    ('facture', 'F{AAAA}-{N:5}', 'annuelle'),
    ('avoir', 'AV{AAAA}-{N:4}', 'annuelle'),
    ('commande_fournisseur', 'CF{AAAA}-{N:4}', 'annuelle'),
    ('bon_reception', 'BR{AAAA}-{N:4}', 'annuelle'),
    ('demande_prix', 'DP{AAAA}-{N:4}', 'annuelle'),
    ('facture_fournisseur', 'FF{AAAA}-{N:5}', 'annuelle'),
    ('relance', 'R{AAAA}-{N:4}', 'annuelle'),
    ('affaire', 'A{AAAA}-{N:3}', 'annuelle'),
    ('client', 'CLI{N:5}', 'jamais'),
    ('article', 'ART{N:5}', 'jamais')
ON CONFLICT (cle) DO NOTHING;

-- Clients : le taux de TVA par défaut n'est plus limité à 20/10/5,5/0 %, mais vérifié
-- par l'application parmi les taux actifs. Reconstruction de la table (clés étrangères
-- désactivées pendant les migrations, contrôlées ensuite par PRAGMA foreign_key_check).
CREATE TABLE clients_nouveau (
    id                    INTEGER PRIMARY KEY,
    type                  TEXT    NOT NULL
                          CHECK (type IN ('particulier', 'entreprise', 'collectivite', 'association', 'copropriete')),
    civilite              TEXT    CHECK (civilite IN ('M.', 'Mme', 'M. et Mme')),
    nom                   TEXT,
    prenom                TEXT,
    raison_sociale        TEXT,
    forme_juridique       TEXT,
    siret                 TEXT    CHECK (siret IS NULL OR (length(siret) = 14 AND siret NOT GLOB '*[^0-9]*')),
    tva_intracom          TEXT,
    rna                   TEXT,
    code_service          TEXT,
    immatriculation_copro TEXT,
    syndic                TEXT,
    email                 TEXT,
    telephone             TEXT,
    mobile                TEXT,
    adresse_ligne1        TEXT,
    adresse_ligne2        TEXT,
    code_postal           TEXT,
    ville                 TEXT,
    pays                  TEXT    NOT NULL DEFAULT 'France',
    taux_tva_defaut       REAL    CHECK (taux_tva_defaut IS NULL OR taux_tva_defaut BETWEEN 0 AND 100),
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
INSERT INTO clients_nouveau SELECT * FROM clients;
DROP TABLE clients;
ALTER TABLE clients_nouveau RENAME TO clients;
CREATE UNIQUE INDEX clients_siret_unique ON clients (siret) WHERE siret IS NOT NULL;
CREATE INDEX clients_type ON clients (type);
