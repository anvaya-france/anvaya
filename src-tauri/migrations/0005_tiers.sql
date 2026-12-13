-- 0005 : tiers (phase 2) - clients complets, fournisseurs, adresses, contacts,
-- catégories comptables, tarifs et commerciaux.
--
-- Exécutée avec les clés étrangères désactivées (voir db.rs) : les tables `clients`
-- et `contacts` sont reconstruites, puis tout est vérifié par PRAGMA foreign_key_check.

-- ---------------------------------------------------------------------------
-- Numérotation des codes de tiers : jamais remise à zéro (ils servent de compte
-- auxiliaire en comptabilité et ne doivent jamais être réattribués).
-- ---------------------------------------------------------------------------
INSERT INTO sequences (cle, format, remise_a_zero) VALUES ('fournisseur', 'FRS{N:5}', 'jamais')
ON CONFLICT (cle) DO NOTHING;
UPDATE sequences SET remise_a_zero = 'jamais', periode = NULL WHERE cle IN ('client', 'fournisseur', 'article');

-- ---------------------------------------------------------------------------
-- Taux à 0 % nécessaires aux catégories comptables (recréés s'ils ont été supprimés).
-- ---------------------------------------------------------------------------
INSERT INTO taux_tva (libelle, taux, mention, par_defaut, actif, ordre)
SELECT 'Autoliquidation (sous-traitance BTP)', 0,
       'Autoliquidation : TVA due par le preneur (art. 283-2 nonies du CGI).', 0, 1, 5
 WHERE NOT EXISTS (SELECT 1 FROM taux_tva WHERE taux = 0 AND mention LIKE '%283-2 nonies%');
INSERT INTO taux_tva (libelle, taux, mention, par_defaut, actif, ordre)
SELECT 'Exonérée', 0, 'Exonération de TVA.', 0, 1, 6
 WHERE NOT EXISTS (SELECT 1 FROM taux_tva WHERE taux = 0 AND coalesce(mention, '') NOT LIKE '%283-2 nonies%');

-- ---------------------------------------------------------------------------
-- Référentiels (Structure)
-- ---------------------------------------------------------------------------

-- Catégorie comptable d'un tiers : régime de TVA particulier (autoliquidation, UE,
-- export) et comptes de vente / d'achat propres. Sans catégorie : TVA française normale.
CREATE TABLE categories_comptables (
    id                       INTEGER PRIMARY KEY,
    nom                      TEXT    NOT NULL COLLATE NOCASE UNIQUE CHECK (length(trim(nom)) > 0),
    taux_tva_vente_id        INTEGER REFERENCES taux_tva (id),
    taux_tva_achat_id        INTEGER REFERENCES taux_tva (id),
    compte_vente             TEXT    REFERENCES comptes (numero),
    compte_achat             TEXT    REFERENCES comptes (numero),
    mention                  TEXT,   -- imprimée sur les documents ; à défaut, celle du taux
    professionnels_seulement INTEGER NOT NULL DEFAULT 0 CHECK (professionnels_seulement IN (0, 1)),
    actif                    INTEGER NOT NULL DEFAULT 1 CHECK (actif IN (0, 1)),
    ordre                    INTEGER NOT NULL DEFAULT 0
);

INSERT INTO categories_comptables (nom, taux_tva_vente_id, mention, professionnels_seulement, ordre)
SELECT 'Sous-traitance BTP (autoliquidation)',
       (SELECT id FROM taux_tva WHERE taux = 0 AND mention LIKE '%283-2 nonies%' ORDER BY actif DESC, id LIMIT 1),
       NULL, 1, 1;
INSERT INTO categories_comptables (nom, taux_tva_vente_id, mention, professionnels_seulement, ordre)
SELECT 'Union européenne',
       (SELECT id FROM taux_tva WHERE taux = 0 AND coalesce(mention, '') NOT LIKE '%283-2 nonies%' ORDER BY actif DESC, id LIMIT 1),
       'Exonération de TVA, art. 262 ter I du CGI.', 1, 2;
INSERT INTO categories_comptables (nom, taux_tva_vente_id, mention, professionnels_seulement, ordre)
SELECT 'Export hors UE',
       (SELECT id FROM taux_tva WHERE taux = 0 AND coalesce(mention, '') NOT LIKE '%283-2 nonies%' ORDER BY actif DESC, id LIMIT 1),
       'Exonération de TVA, art. 262 I du CGI.', 0, 3;

-- Tarifs (listes de prix) : les prix par article arrivent avec le catalogue (phase 3).
CREATE TABLE tarifs (
    id     INTEGER PRIMARY KEY,
    nom    TEXT    NOT NULL COLLATE NOCASE UNIQUE CHECK (length(trim(nom)) > 0),
    notes  TEXT,
    actif  INTEGER NOT NULL DEFAULT 1 CHECK (actif IN (0, 1)),
    ordre  INTEGER NOT NULL DEFAULT 0
);

-- Commerciaux (suivi des clients, puis des devis et factures en phase 4).
CREATE TABLE commerciaux (
    id        INTEGER PRIMARY KEY,
    civilite  TEXT    CHECK (civilite IN ('M.', 'Mme')),
    nom       TEXT    NOT NULL CHECK (length(trim(nom)) > 0),
    prenom    TEXT,
    fonction  TEXT,
    telephone TEXT,
    mobile    TEXT,
    email     TEXT,
    actif     INTEGER NOT NULL DEFAULT 1 CHECK (actif IN (0, 1))
);

-- ---------------------------------------------------------------------------
-- Conditions de paiement des clients existants : chaque ancien délai (en jours)
-- reçoit la condition de même règle, créée si besoin. Vide = paiement à réception.
-- ---------------------------------------------------------------------------
INSERT INTO conditions_paiement (libelle, jours, fin_de_mois, jour_du_mois, moyen, actif, ordre)
SELECT CASE WHEN d.jours = 0 THEN 'À réception' ELSE d.jours || ' jours' END,
       d.jours, 0, NULL,
       (SELECT code FROM moyens_paiement WHERE code = 'virement'),
       1, 100 + d.jours
  FROM (SELECT DISTINCT coalesce(delai_paiement_jours, 0) AS jours FROM clients) d
 WHERE NOT EXISTS (
       SELECT 1 FROM conditions_paiement cp
        WHERE cp.jours = d.jours AND cp.fin_de_mois = 0 AND cp.jour_du_mois IS NULL);

-- ---------------------------------------------------------------------------
-- Fournisseurs
-- ---------------------------------------------------------------------------
CREATE TABLE fournisseurs (
    id                     INTEGER PRIMARY KEY,
    code                   TEXT    NOT NULL UNIQUE,
    raison_sociale         TEXT    NOT NULL CHECK (length(trim(raison_sociale)) > 0),
    forme_juridique        TEXT,
    siret                  TEXT    CHECK (siret IS NULL OR (length(siret) = 14 AND siret NOT GLOB '*[^0-9]*')),
    tva_intracom           TEXT,
    email                  TEXT,
    telephone              TEXT,
    mobile                 TEXT,
    site_web               TEXT,
    iban                   TEXT,
    bic                    TEXT,
    condition_paiement_id  INTEGER REFERENCES conditions_paiement (id),
    compte_collectif       TEXT    NOT NULL REFERENCES comptes (numero),
    compte_charge          TEXT    REFERENCES comptes (numero),   -- compte de charge proposé aux achats
    categorie_comptable_id INTEGER REFERENCES categories_comptables (id),
    conditions_port        TEXT,
    notre_numero_client    TEXT,   -- notre numéro de client chez ce fournisseur
    notes                  TEXT,
    archive                INTEGER NOT NULL DEFAULT 0 CHECK (archive IN (0, 1)),
    cree_le                TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    modifie_le             TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
CREATE UNIQUE INDEX fournisseurs_siret_unique ON fournisseurs (siret) WHERE siret IS NOT NULL;
CREATE INDEX fournisseurs_compte ON fournisseurs (compte_collectif);
CREATE INDEX fournisseurs_compte_charge ON fournisseurs (compte_charge);

-- ---------------------------------------------------------------------------
-- Adresses des tiers. L'adresse principale (siège, domicile) est unique ; les
-- adresses de facturation et de livraison / chantier se rabattent sur elle.
-- ---------------------------------------------------------------------------
CREATE TABLE adresses (
    id             INTEGER PRIMARY KEY,
    client_id      INTEGER REFERENCES clients (id) ON DELETE CASCADE,
    fournisseur_id INTEGER REFERENCES fournisseurs (id) ON DELETE CASCADE,
    type           TEXT    NOT NULL
                   CHECK (type IN ('principale', 'facturation', 'livraison', 'enlevement', 'autre')),
    libelle        TEXT,
    destinataire   TEXT,
    ligne1         TEXT,
    ligne2         TEXT,
    code_postal    TEXT,
    ville          TEXT,
    pays           TEXT    NOT NULL DEFAULT 'France',
    par_defaut     INTEGER NOT NULL DEFAULT 0 CHECK (par_defaut IN (0, 1)),
    ordre          INTEGER NOT NULL DEFAULT 0,
    CHECK ((client_id IS NULL) <> (fournisseur_id IS NULL)),
    CHECK (type <> 'principale' OR par_defaut = 0)
);
CREATE INDEX adresses_client ON adresses (client_id);
CREATE INDEX adresses_fournisseur ON adresses (fournisseur_id);
CREATE UNIQUE INDEX adresses_client_principale ON adresses (client_id) WHERE type = 'principale';
CREATE UNIQUE INDEX adresses_client_defaut ON adresses (client_id, type) WHERE par_defaut = 1;
CREATE UNIQUE INDEX adresses_fournisseur_principale ON adresses (fournisseur_id) WHERE type = 'principale';
CREATE UNIQUE INDEX adresses_fournisseur_defaut ON adresses (fournisseur_id, type) WHERE par_defaut = 1;

INSERT INTO adresses (client_id, type, ligne1, ligne2, code_postal, ville, pays)
SELECT id, 'principale', adresse_ligne1, adresse_ligne2, code_postal, ville, pays
  FROM clients
 WHERE coalesce(adresse_ligne1, adresse_ligne2, code_postal, ville) IS NOT NULL;

-- ---------------------------------------------------------------------------
-- Contacts : rattachés à un client ou à un fournisseur ; un seul contact principal.
-- ---------------------------------------------------------------------------
CREATE TABLE contacts_nouveau (
    id             INTEGER PRIMARY KEY,
    client_id      INTEGER REFERENCES clients (id) ON DELETE CASCADE,
    fournisseur_id INTEGER REFERENCES fournisseurs (id) ON DELETE CASCADE,
    civilite       TEXT    CHECK (civilite IN ('M.', 'Mme')),
    nom            TEXT    NOT NULL,
    prenom         TEXT,
    fonction       TEXT,
    service        TEXT,
    email          TEXT,
    telephone      TEXT,
    mobile         TEXT,
    principal      INTEGER NOT NULL DEFAULT 0 CHECK (principal IN (0, 1)),
    CHECK ((client_id IS NULL) <> (fournisseur_id IS NULL))
);
INSERT INTO contacts_nouveau (id, client_id, civilite, nom, prenom, fonction, email, telephone, principal)
SELECT ct.id, ct.client_id, ct.civilite, ct.nom, ct.prenom, ct.fonction, ct.email, ct.telephone,
       CASE WHEN ct.principal = 1
             AND ct.id = (SELECT min(p.id) FROM contacts p WHERE p.client_id = ct.client_id AND p.principal = 1)
            THEN 1 ELSE 0 END
  FROM contacts ct;
DROP TABLE contacts;
ALTER TABLE contacts_nouveau RENAME TO contacts;
CREATE INDEX contacts_client ON contacts (client_id);
CREATE INDEX contacts_fournisseur ON contacts (fournisseur_id);
CREATE UNIQUE INDEX contacts_client_principal ON contacts (client_id) WHERE principal = 1;
CREATE UNIQUE INDEX contacts_fournisseur_principal ON contacts (fournisseur_id) WHERE principal = 1;

-- ---------------------------------------------------------------------------
-- Clients : code, compte collectif, conditions commerciales, blocage.
-- ---------------------------------------------------------------------------

-- Codes des clients existants, dans l'ordre de création, selon le format du compteur
-- `client` (jetons {AAAA}, {AA}, {MM}, {N} et {N:k}, comme commun/numerotation.rs).
CREATE TEMP TABLE codes_clients AS
SELECT id,
       replace(replace(
           replace(replace(replace(f, '{AAAA}', strftime('%Y', 'now', 'localtime')),
                           '{AA}', substr(strftime('%Y', 'now', 'localtime'), 3, 2)),
                   '{MM}', strftime('%m', 'now', 'localtime')),
           '{N}', n),
           CASE WHEN instr(f, '{N:') > 0
                THEN substr(f, instr(f, '{N:'), instr(substr(f, instr(f, '{N:')), '}'))
                ELSE '{N}' END,
           CASE WHEN instr(f, '{N:') > 0
                THEN printf('%0' || CAST(substr(f, instr(f, '{N:') + 3,
                                                instr(substr(f, instr(f, '{N:')), '}') - 4) AS INTEGER) || 'd', n)
                ELSE n END) AS code
  FROM (SELECT c.id, s.format AS f, s.prochain - 1 + ROW_NUMBER() OVER (ORDER BY c.id) AS n
          FROM clients c, sequences s
         WHERE s.cle = 'client');
UPDATE sequences SET prochain = prochain + (SELECT count(*) FROM clients) WHERE cle = 'client';

CREATE TABLE clients_nouveau (
    id                     INTEGER PRIMARY KEY,
    code                   TEXT    NOT NULL UNIQUE,
    type                   TEXT    NOT NULL
                           CHECK (type IN ('particulier', 'entreprise', 'collectivite', 'association', 'copropriete')),
    civilite               TEXT    CHECK (civilite IN ('M.', 'Mme', 'M. et Mme')),
    nom                    TEXT,
    prenom                 TEXT,
    raison_sociale         TEXT,
    forme_juridique        TEXT,
    siret                  TEXT    CHECK (siret IS NULL OR (length(siret) = 14 AND siret NOT GLOB '*[^0-9]*')),
    tva_intracom           TEXT,
    rna                    TEXT,
    code_service           TEXT,
    immatriculation_copro  TEXT,
    syndic                 TEXT,
    email                  TEXT,
    telephone              TEXT,
    mobile                 TEXT,
    site_web               TEXT,
    iban                   TEXT,
    bic                    TEXT,
    taux_tva_id            INTEGER REFERENCES taux_tva (id),        -- vide : taux par défaut de la société
    condition_paiement_id  INTEGER REFERENCES conditions_paiement (id),
    categorie_comptable_id INTEGER REFERENCES categories_comptables (id),
    tarif_id               INTEGER REFERENCES tarifs (id),
    commercial_id          INTEGER REFERENCES commerciaux (id),
    compte_collectif       TEXT    NOT NULL REFERENCES comptes (numero),
    encours_max            INTEGER CHECK (encours_max IS NULL OR encours_max >= 0),   -- centimes
    bloque                 INTEGER NOT NULL DEFAULT 0 CHECK (bloque IN (0, 1)),
    motif_blocage          TEXT,
    alerte                 TEXT,   -- message affiché quand le client est choisi sur un document
    notes                  TEXT,
    archive                INTEGER NOT NULL DEFAULT 0 CHECK (archive IN (0, 1)),
    cree_le                TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    modifie_le             TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    CHECK (
        (type = 'particulier' AND nom IS NOT NULL)
        OR (type <> 'particulier' AND raison_sociale IS NOT NULL)
    )
);

INSERT INTO clients_nouveau (
    id, code, type, civilite, nom, prenom, raison_sociale, forme_juridique, siret, tva_intracom,
    rna, code_service, immatriculation_copro, syndic, email, telephone, mobile,
    taux_tva_id, condition_paiement_id, categorie_comptable_id, compte_collectif,
    notes, archive, cree_le, modifie_le
)
SELECT c.id, k.code, c.type, c.civilite, c.nom, c.prenom, c.raison_sociale, c.forme_juridique, c.siret,
       c.tva_intracom, c.rna, c.code_service, c.immatriculation_copro, c.syndic, c.email, c.telephone, c.mobile,
       CASE
           WHEN c.autoliquidation = 1 THEN
               (SELECT t.id FROM taux_tva t WHERE t.taux = 0 AND t.mention LIKE '%283-2 nonies%'
                 ORDER BY t.actif DESC, t.id LIMIT 1)
           WHEN c.taux_tva_defaut IS NOT NULL THEN
               (SELECT t.id FROM taux_tva t
                 WHERE t.taux = CAST(round(c.taux_tva_defaut * 100) AS INTEGER)
                 ORDER BY (coalesce(t.mention, '') LIKE '%283-2 nonies%'), t.actif DESC, t.ordre, t.id LIMIT 1)
       END,
       (SELECT cp.id FROM conditions_paiement cp
         WHERE cp.jours = coalesce(c.delai_paiement_jours, 0) AND cp.fin_de_mois = 0 AND cp.jour_du_mois IS NULL
         ORDER BY cp.actif DESC, cp.ordre, cp.id LIMIT 1),
       CASE WHEN c.autoliquidation = 1 THEN
           (SELECT id FROM categories_comptables WHERE nom = 'Sous-traitance BTP (autoliquidation)')
       END,
       coalesce((SELECT d.compte FROM comptes_defaut d WHERE d.cle = 'clients'), '411'),
       c.notes, c.archive, c.cree_le, c.modifie_le
  FROM clients c
  JOIN codes_clients k ON k.id = c.id;

DROP TABLE codes_clients;
DROP TABLE clients;
ALTER TABLE clients_nouveau RENAME TO clients;
CREATE UNIQUE INDEX clients_siret_unique ON clients (siret) WHERE siret IS NOT NULL;
CREATE INDEX clients_type ON clients (type);
CREATE INDEX clients_compte ON clients (compte_collectif);
