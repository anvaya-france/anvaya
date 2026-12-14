-- 0032 : comptabilité générale, étape 10A (docs/comptabilite.md).
--
-- Les écritures automatiques se déduisent des documents (factures, avoirs, règlements, remises
-- de chèques…) tant qu'elles ne sont pas validées : des déclencheurs notent ce qui a changé dans
-- une file (`compta_a_recalculer`), qu'anvaya traite avant toute lecture de la comptabilité.
-- Une écriture validée ne change plus : un changement ultérieur de sa source donne une
-- contre-passation et une nouvelle écriture.

-- Réglages de la comptabilité (une seule ligne).
CREATE TABLE parametres_comptabilite (
    id                INTEGER PRIMARY KEY CHECK (id = 1),
    -- Début de la comptabilité dans anvaya : rien n'est comptabilisé avant (l'ancien logiciel).
    debut             TEXT    NOT NULL,
    -- Rien ne peut plus être daté de ce jour ou avant (validation, étape 10D).
    date_verrouillage TEXT,
    journal_ventes    TEXT    NOT NULL DEFAULT 'VE' REFERENCES journaux (code),
    journal_achats    TEXT    NOT NULL DEFAULT 'HA' REFERENCES journaux (code),
    journal_banque    TEXT    NOT NULL DEFAULT 'BQ' REFERENCES journaux (code),
    journal_caisse    TEXT    NOT NULL DEFAULT 'CA' REFERENCES journaux (code),
    journal_od        TEXT    NOT NULL DEFAULT 'OD' REFERENCES journaux (code),
    journal_ouverture TEXT    NOT NULL DEFAULT 'AN' REFERENCES journaux (code)
);
-- Par défaut : le début de l'exercice en cours.
INSERT INTO parametres_comptabilite (id, debut) VALUES (1, coalesce(
    (SELECT date_debut FROM exercices WHERE date('now', 'localtime') BETWEEN date_debut AND date_fin ORDER BY date_debut LIMIT 1),
    (SELECT min(date_debut) FROM exercices WHERE cloture = 0),
    strftime('%Y', 'now', 'localtime') || '-01-01'));

-- TVA sur les encaissements (décision du 2026-12-14) : la TVA des services attend le paiement.
INSERT OR IGNORE INTO comptes (numero, libelle, origine) VALUES
    ('44574', 'TVA collectée en attente d''encaissement', 'utilisateur'),
    ('44564', 'TVA déductible en attente de paiement', 'utilisateur');
INSERT OR IGNORE INTO comptes_defaut (cle, compte) VALUES
    ('tva_collectee_attente', '44574'),
    ('tva_deductible_attente', '44564');

CREATE TABLE ecritures (
    id                 INTEGER PRIMARY KEY,
    journal            TEXT    NOT NULL REFERENCES journaux (code),
    date               TEXT    NOT NULL,                 -- EcritureDate
    piece_ref          TEXT    NOT NULL,
    piece_date         TEXT    NOT NULL,
    libelle            TEXT    NOT NULL,
    origine            TEXT    NOT NULL CHECK (origine IN ('auto', 'manuelle', 'import', 'releve', 'ouverture')),
    -- Écriture automatique : sa source (`vente:12`, `reglement:5`, `tva_enc:2026-11`…) et sa clé
    -- (`reglement:5:rejet`…), une source pouvant donner plusieurs écritures.
    source             TEXT,
    cle                TEXT,
    role               TEXT    NOT NULL DEFAULT 'normale' CHECK (role IN ('normale', 'contrepassation')),
    contrepassation_de INTEGER REFERENCES ecritures (id),
    exercice_id        INTEGER NOT NULL REFERENCES exercices (id),
    -- Numéro définitif, donné à la validation (étape 10D).
    numero             TEXT,
    validee_le         TEXT,
    exportee_le        TEXT,
    cree_le            TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    modifie_le         TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    CHECK (origine <> 'auto' OR (source IS NOT NULL AND cle IS NOT NULL)),
    CHECK (role = 'normale' OR contrepassation_de IS NOT NULL)
);
-- Une seule écriture en cours (pas encore validée) par clé et par rôle.
CREATE UNIQUE INDEX ecritures_en_cours ON ecritures (cle, role) WHERE cle IS NOT NULL AND validee_le IS NULL;
CREATE INDEX ecritures_source ON ecritures (source) WHERE source IS NOT NULL;
CREATE INDEX ecritures_date ON ecritures (date);
CREATE INDEX ecritures_journal ON ecritures (journal, date);
CREATE UNIQUE INDEX ecritures_numero ON ecritures (exercice_id, numero) WHERE numero IS NOT NULL;

CREATE TABLE ecritures_lignes (
    id             INTEGER PRIMARY KEY,
    ecriture_id    INTEGER NOT NULL REFERENCES ecritures (id) ON DELETE CASCADE,
    ordre          INTEGER NOT NULL,
    compte         TEXT    NOT NULL REFERENCES comptes (numero),
    -- Compte auxiliaire : le client ou le fournisseur (son code).
    client_id      INTEGER REFERENCES clients (id),
    fournisseur_id INTEGER REFERENCES fournisseurs (id),
    libelle        TEXT    NOT NULL,
    debit          INTEGER NOT NULL DEFAULT 0 CHECK (debit >= 0),
    credit         INTEGER NOT NULL DEFAULT 0 CHECK (credit >= 0),
    echeance       TEXT,
    CHECK ((debit = 0) <> (credit = 0)),
    CHECK (client_id IS NULL OR fournisseur_id IS NULL)
);
CREATE INDEX ecritures_lignes_ecriture ON ecritures_lignes (ecriture_id, ordre);
CREATE INDEX ecritures_lignes_compte ON ecritures_lignes (compte);
CREATE INDEX ecritures_lignes_client ON ecritures_lignes (client_id) WHERE client_id IS NOT NULL;
CREATE INDEX ecritures_lignes_fournisseur ON ecritures_lignes (fournisseur_id) WHERE fournisseur_id IS NOT NULL;

-- Une écriture validée ne change plus et ne se supprime pas (seule sa date d'export s'écrit).
CREATE TRIGGER ecritures_validee_figee BEFORE UPDATE OF journal, date, piece_ref, piece_date, libelle, origine, source, cle, role,
    contrepassation_de, exercice_id, numero, validee_le ON ecritures
WHEN OLD.validee_le IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'Une écriture validée ne se modifie pas.');
END;

CREATE TRIGGER ecritures_validee_conservee BEFORE DELETE ON ecritures WHEN OLD.validee_le IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'Une écriture validée ne se supprime pas.');
END;

-- Une écriture se valide équilibrée, avec au moins deux lignes.
CREATE TRIGGER ecritures_validation_equilibree BEFORE UPDATE OF validee_le ON ecritures
WHEN NEW.validee_le IS NOT NULL AND OLD.validee_le IS NULL
 AND ((SELECT count(*) FROM ecritures_lignes WHERE ecriture_id = NEW.id) < 2
      OR (SELECT sum(debit) - sum(credit) FROM ecritures_lignes WHERE ecriture_id = NEW.id) <> 0)
BEGIN
    SELECT RAISE(ABORT, 'Une écriture déséquilibrée ne se valide pas.');
END;

-- Date dans un exercice ouvert (celui de l'écriture) et après la date de verrouillage.
CREATE TRIGGER ecritures_date_ajout BEFORE INSERT ON ecritures
BEGIN
    SELECT RAISE(ABORT, 'Cette date est verrouillée : la comptabilité est validée jusqu''à cette date.')
     WHERE NEW.date <= (SELECT date_verrouillage FROM parametres_comptabilite WHERE id = 1);
    SELECT RAISE(ABORT, 'La date de l''écriture n''appartient pas à son exercice, ou l''exercice est clôturé.')
     WHERE NOT EXISTS (SELECT 1 FROM exercices x WHERE x.id = NEW.exercice_id AND x.cloture = 0
                                                   AND NEW.date BETWEEN x.date_debut AND x.date_fin);
END;

CREATE TRIGGER ecritures_date_maj BEFORE UPDATE OF date, exercice_id ON ecritures
WHEN OLD.validee_le IS NULL
BEGIN
    SELECT RAISE(ABORT, 'Cette date est verrouillée : la comptabilité est validée jusqu''à cette date.')
     WHERE NEW.date <= (SELECT date_verrouillage FROM parametres_comptabilite WHERE id = 1);
    SELECT RAISE(ABORT, 'La date de l''écriture n''appartient pas à son exercice, ou l''exercice est clôturé.')
     WHERE NOT EXISTS (SELECT 1 FROM exercices x WHERE x.id = NEW.exercice_id AND x.cloture = 0
                                                   AND NEW.date BETWEEN x.date_debut AND x.date_fin);
END;

-- Les lignes d'une écriture validée ne changent plus.
CREATE TRIGGER ecritures_lignes_figees_ajout BEFORE INSERT ON ecritures_lignes
WHEN (SELECT validee_le FROM ecritures WHERE id = NEW.ecriture_id) IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'Une écriture validée ne se modifie pas.');
END;

CREATE TRIGGER ecritures_lignes_figees_maj BEFORE UPDATE OF ecriture_id, ordre, compte, client_id, fournisseur_id, libelle, debit,
    credit, echeance ON ecritures_lignes
WHEN (SELECT validee_le FROM ecritures WHERE id = OLD.ecriture_id) IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'Une écriture validée ne se modifie pas.');
END;

CREATE TRIGGER ecritures_lignes_figees_suppr BEFORE DELETE ON ecritures_lignes
WHEN (SELECT validee_le FROM ecritures WHERE id = OLD.ecriture_id) IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'Une écriture validée ne se supprime pas.');
END;

-- Ce qui est à recalculer : `source` (le document a changé : une écriture validée est
-- contre-passée si elle ne correspond plus), `parametres` (un réglage a changé : seules les
-- écritures pas encore validées sont refaites). `*` : tout.
CREATE TABLE compta_a_recalculer (
    cle   TEXT NOT NULL,
    motif TEXT NOT NULL CHECK (motif IN ('source', 'parametres')),
    PRIMARY KEY (cle, motif)
) WITHOUT ROWID;
-- Les documents déjà là : comptabilisés au premier affichage de la comptabilité.
INSERT INTO compta_a_recalculer (cle, motif) VALUES ('*', 'parametres');

-- Anomalies trouvées en calculant une source (compte manquant, écriture déséquilibrée…).
CREATE TABLE compta_anomalies (
    id       INTEGER PRIMARY KEY,
    source   TEXT    NOT NULL,
    gravite  TEXT    NOT NULL CHECK (gravite IN ('erreur', 'avertissement')),
    message  TEXT    NOT NULL
);
CREATE INDEX compta_anomalies_source ON compta_anomalies (source);

-- --- Ventes : factures et avoirs émis -----------------------------------------------------------
CREATE TRIGGER compta_vente_maj AFTER UPDATE OF etat, date, numero, net_a_payer, total_ttc ON documents_vente
WHEN NEW.type IN ('facture', 'avoir') AND NEW.etat = 'emis'
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('vente:' || NEW.id, 'source');
END;

CREATE TRIGGER compta_echeance_ajout AFTER INSERT ON echeances_clients
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('vente:' || NEW.document_id, 'source');
END;

-- --- Règlements, affectations, remises de chèques ----------------------------------------------
CREATE TRIGGER compta_reglement_ajout AFTER INSERT ON reglements_clients
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('reglement:' || NEW.id, 'source');
END;

CREATE TRIGGER compta_reglement_maj AFTER UPDATE OF client_id, sens, date, moyen, montant, banque_id, date_rejet, remise_id
    ON reglements_clients
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('reglement:' || NEW.id, 'source');
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('tva_enc:' || substr(NEW.date, 1, 7), 'source');
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'tva_enc:' || substr(NEW.date_rejet, 1, 7), 'source' WHERE NEW.date_rejet IS NOT NULL;
END;

CREATE TRIGGER compta_reglement_suppr AFTER DELETE ON reglements_clients
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('reglement:' || OLD.id, 'source');
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('tva_enc:' || substr(OLD.date, 1, 7), 'source');
END;

CREATE TRIGGER compta_affectation_ajout AFTER INSERT ON affectations
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'reglement:' || NEW.reglement_id, 'source' WHERE NEW.reglement_id IS NOT NULL;
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'reglement:' || NEW.remboursement_id, 'source' WHERE NEW.remboursement_id IS NOT NULL;
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'ecart:' || NEW.id, 'source' WHERE NEW.credit_type = 'ecart' OR NEW.debit_type = 'ecart';
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('tva_enc:' || substr(NEW.date, 1, 7), 'source');
END;

CREATE TRIGGER compta_affectation_maj AFTER UPDATE OF montant, date, annulee_le, echeance_id ON affectations
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'reglement:' || NEW.reglement_id, 'source' WHERE NEW.reglement_id IS NOT NULL;
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'ecart:' || NEW.id, 'source' WHERE NEW.credit_type = 'ecart' OR NEW.debit_type = 'ecart';
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('tva_enc:' || substr(NEW.date, 1, 7), 'source');
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'tva_enc:' || substr(NEW.annulee_le, 1, 7), 'source' WHERE NEW.annulee_le IS NOT NULL;
END;

CREATE TRIGGER compta_affectation_suppr AFTER DELETE ON affectations
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'reglement:' || OLD.reglement_id, 'source' WHERE OLD.reglement_id IS NOT NULL;
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'ecart:' || OLD.id, 'source' WHERE OLD.credit_type = 'ecart' OR OLD.debit_type = 'ecart';
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('tva_enc:' || substr(OLD.date, 1, 7), 'source');
END;

CREATE TRIGGER compta_remise_ajout AFTER INSERT ON remises_cheques
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('remise:' || NEW.id, 'source');
END;

CREATE TRIGGER compta_remise_maj AFTER UPDATE ON remises_cheques
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('remise:' || NEW.id, 'source');
    -- Un chèque rejeté après sa remise se reprend sur la banque, avant sur 5112.
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'reglement:' || r.id, 'source' FROM reglements_clients r WHERE r.remise_id = NEW.id;
END;

CREATE TRIGGER compta_remise_suppr AFTER DELETE ON remises_cheques
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('remise:' || OLD.id, 'source');
END;

-- --- Réglages qui choisissent les comptes : seules les écritures pas encore validées changent ----
CREATE TRIGGER compta_taux_tva AFTER UPDATE ON taux_tva
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('*', 'parametres');
END;

CREATE TRIGGER compta_banques_ajout AFTER INSERT ON banques
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('*', 'parametres');
END;

CREATE TRIGGER compta_banques_maj AFTER UPDATE ON banques
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('*', 'parametres');
END;

CREATE TRIGGER compta_moyens AFTER UPDATE ON moyens_paiement
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('*', 'parametres');
END;

CREATE TRIGGER compta_comptes_defaut_ajout AFTER INSERT ON comptes_defaut
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('*', 'parametres');
END;

CREATE TRIGGER compta_comptes_defaut_maj AFTER UPDATE ON comptes_defaut
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('*', 'parametres');
END;

CREATE TRIGGER compta_categories AFTER UPDATE ON categories_comptables
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('*', 'parametres');
END;

CREATE TRIGGER compta_clients_compte AFTER UPDATE OF compte_collectif ON clients
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('*', 'parametres');
END;

CREATE TRIGGER compta_societe AFTER UPDATE OF tva_sur_debits ON societe
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('*', 'parametres');
END;

CREATE TRIGGER compta_parametres AFTER UPDATE ON parametres_comptabilite
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('*', 'parametres');
END;

CREATE TRIGGER compta_exercices AFTER UPDATE OF date_debut, date_fin, cloture ON exercices
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('*', 'parametres');
END;
