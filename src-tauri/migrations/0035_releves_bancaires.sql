-- 0035 : comptabilité générale, étape 10E (docs/comptabilite.md) : relevés bancaires et
-- rapprochement.
--
-- Un relevé importé (OFX, CAMT.053, CFONB 120, CSV) donne ses opérations ; un pointage relie des
-- opérations du relevé aux lignes d'écritures du compte de la banque qui leur correspondent (même
-- total). Montants en centimes, positifs pour une entrée d'argent (crédit du relevé, débit du 512).

CREATE TABLE releves_bancaires (
    id          INTEGER PRIMARY KEY,
    banque_id   INTEGER NOT NULL REFERENCES banques (id),
    format      TEXT    NOT NULL CHECK (format IN ('ofx', 'camt053', 'cfonb120', 'csv')),
    fichier     TEXT    NOT NULL,
    -- SHA-256 du fichier : le même fichier ne s'importe pas deux fois.
    empreinte   TEXT    NOT NULL,
    -- Identifiant du relevé dans le fichier (CAMT : Stmt/Id) et compte lu (IBAN ou numéro).
    identifiant TEXT,
    compte      TEXT,
    date_debut  TEXT    NOT NULL,
    date_fin    TEXT    NOT NULL,
    solde_debut INTEGER,
    solde_fin   INTEGER,
    importe_le  TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
CREATE INDEX releves_bancaires_banque ON releves_bancaires (banque_id, date_fin);
CREATE INDEX releves_bancaires_empreinte ON releves_bancaires (banque_id, empreinte);

-- Un pointage : `auto` (rapprochement automatique), `manuel`, ou `anterieur` (écritures d'avant
-- le premier relevé, rapprochées dans l'ancien logiciel : sans opération de relevé).
CREATE TABLE pointages (
    id        INTEGER PRIMARY KEY,
    banque_id INTEGER NOT NULL REFERENCES banques (id),
    mode      TEXT    NOT NULL CHECK (mode IN ('auto', 'manuel', 'anterieur')),
    cree_le   TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE TABLE releves_lignes (
    id          INTEGER PRIMARY KEY,
    releve_id   INTEGER NOT NULL REFERENCES releves_bancaires (id) ON DELETE CASCADE,
    banque_id   INTEGER NOT NULL REFERENCES banques (id),
    ordre       INTEGER NOT NULL,
    date        TEXT    NOT NULL,
    date_valeur TEXT,
    montant     INTEGER NOT NULL CHECK (montant <> 0),
    libelle     TEXT    NOT NULL,
    reference   TEXT,
    -- Identifiant de l'opération dans les fichiers de la banque (OFX : FITID ; CAMT : AcctSvcrRef).
    identifiant TEXT,
    -- L'identifiant, sinon date, montant, libellé et rang parmi les opérations identiques du fichier :
    -- une opération déjà importée (relevés qui se recouvrent) ne l'est pas deux fois.
    cle_doublon TEXT    NOT NULL,
    pointage_id INTEGER REFERENCES pointages (id) ON DELETE SET NULL
);
CREATE UNIQUE INDEX releves_lignes_doublon ON releves_lignes (banque_id, cle_doublon);
CREATE INDEX releves_lignes_banque ON releves_lignes (banque_id, date);
CREATE INDEX releves_lignes_pointage ON releves_lignes (pointage_id) WHERE pointage_id IS NOT NULL;

-- Le pointage d'une ligne d'écriture reste modifiable sur une écriture validée.
ALTER TABLE ecritures_lignes ADD COLUMN pointage_id INTEGER REFERENCES pointages (id) ON DELETE SET NULL;
CREATE INDEX ecritures_lignes_pointage ON ecritures_lignes (pointage_id) WHERE pointage_id IS NOT NULL;

-- Correspondance des colonnes d'un relevé CSV, retenue par banque (JSON).
CREATE TABLE releves_csv (
    banque_id      INTEGER PRIMARY KEY REFERENCES banques (id),
    correspondance TEXT    NOT NULL
);

-- Contrepartie retenue pour un libellé d'opération (frais, agios, cotisation…), par banque.
CREATE TABLE releves_contreparties (
    banque_id INTEGER NOT NULL REFERENCES banques (id),
    motif     TEXT    NOT NULL,
    compte    TEXT    NOT NULL REFERENCES comptes (numero),
    PRIMARY KEY (banque_id, motif)
) WITHOUT ROWID;
