-- 0030 : paiements fournisseurs (phase 7D, docs/achats.md) - échéances, paiements, affectations,
-- virements SEPA.
--
-- Comme les règlements clients (0024) : ce qui est dû au fournisseur se lit dans
-- `echeances_fournisseurs` (une par facture enregistrée), ce qui lui est payé dans
-- `paiements_fournisseurs`, et `affectations_fournisseurs` dit quel crédit (paiement, avoir du
-- fournisseur) solde quel débit (échéance, remboursement reçu du fournisseur).

-- Format des fichiers de virement de chaque banque (pain.001.001.09 par défaut, .03 pour les
-- banques qui ne lisent pas encore le format de 2019).
ALTER TABLE banques ADD COLUMN format_sepa TEXT NOT NULL DEFAULT 'pain.001.001.09'
    CHECK (format_sepa IN ('pain.001.001.09', 'pain.001.001.03'));

-- Une échéance par facture fournisseur enregistrée : son TTC à sa date d'échéance. Créée à
-- l'enregistrement ; retirée si la facture est rouverte (seulement sans paiement).
CREATE TABLE echeances_fournisseurs (
    id             INTEGER PRIMARY KEY,
    document_id    INTEGER NOT NULL UNIQUE REFERENCES documents_achat (id),
    fournisseur_id INTEGER NOT NULL REFERENCES fournisseurs (id),
    date_echeance  TEXT    NOT NULL,
    montant        INTEGER NOT NULL CHECK (montant > 0),
    moyen_prevu    TEXT    REFERENCES moyens_paiement (code),
    cree_le        TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
CREATE INDEX echeances_fournisseurs_fournisseur ON echeances_fournisseurs (fournisseur_id, date_echeance);

-- Virements SEPA préparés (fichier pain.001 à déposer à la banque). Exporté, un virement ne
-- change plus.
CREATE TABLE virements_sepa (
    id             INTEGER PRIMARY KEY,
    numero         TEXT    NOT NULL UNIQUE,
    banque_id      INTEGER NOT NULL REFERENCES banques (id),
    date_execution TEXT    NOT NULL,
    format         TEXT    NOT NULL CHECK (format IN ('pain.001.001.09', 'pain.001.001.03')),
    etat           TEXT    NOT NULL DEFAULT 'prepare' CHECK (etat IN ('prepare', 'exporte')),
    nombre         INTEGER NOT NULL CHECK (nombre > 0),
    total          INTEGER NOT NULL CHECK (total > 0),
    nom_fichier    TEXT    NOT NULL,
    contenu        BLOB    NOT NULL,
    sha256         TEXT    NOT NULL CHECK (length(sha256) = 64),
    cree_le        TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    exporte_le     TEXT
);

-- Paiements aux fournisseurs ; « remboursement » : de l'argent reçu du fournisseur (avoir remboursé).
CREATE TABLE paiements_fournisseurs (
    id             INTEGER PRIMARY KEY,
    numero         TEXT    NOT NULL UNIQUE,
    sens           TEXT    NOT NULL DEFAULT 'paiement' CHECK (sens IN ('paiement', 'remboursement')),
    fournisseur_id INTEGER NOT NULL REFERENCES fournisseurs (id),
    date           TEXT    NOT NULL,
    moyen          TEXT    NOT NULL REFERENCES moyens_paiement (code),
    montant        INTEGER NOT NULL CHECK (montant > 0),
    -- Notre banque (vide : espèces).
    banque_id      INTEGER REFERENCES banques (id),
    -- Numéro du chèque, référence du virement ou de la traite.
    reference      TEXT,
    -- Débité de notre compte le : à saisir pour un chèque émis ; l'échéance d'une traite ; la date
    -- d'exécution d'un virement.
    date_debit     TEXT,
    virement_id    INTEGER REFERENCES virements_sepa (id),
    remarque       TEXT,
    cree_le        TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    modifie_le     TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    CHECK (moyen <> 'especes' OR banque_id IS NULL),
    CHECK (virement_id IS NULL OR (moyen = 'virement' AND sens = 'paiement'))
);
CREATE INDEX paiements_fournisseurs_fournisseur ON paiements_fournisseurs (fournisseur_id, date);
CREATE INDEX paiements_fournisseurs_virement ON paiements_fournisseurs (virement_id) WHERE virement_id IS NOT NULL;

-- Ce qui solde quoi. Crédits : un paiement, ou un avoir du fournisseur (imputé en payant : il
-- garde alors ce paiement, qui l'emporte s'il est supprimé) ; débits : une échéance, ou un
-- remboursement reçu du fournisseur (qui consomme un avoir).
CREATE TABLE affectations_fournisseurs (
    id               INTEGER PRIMARY KEY,
    credit_type      TEXT    NOT NULL CHECK (credit_type IN ('paiement', 'avoir')),
    paiement_id      INTEGER REFERENCES paiements_fournisseurs (id) ON DELETE CASCADE,
    avoir_id         INTEGER REFERENCES documents_achat (id),
    debit_type       TEXT    NOT NULL CHECK (debit_type IN ('echeance', 'remboursement')),
    echeance_id      INTEGER REFERENCES echeances_fournisseurs (id),
    remboursement_id INTEGER REFERENCES paiements_fournisseurs (id) ON DELETE CASCADE,
    montant          INTEGER NOT NULL CHECK (montant > 0),
    date             TEXT    NOT NULL,
    cree_le          TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    CHECK (credit_type <> 'paiement' OR paiement_id IS NOT NULL),
    CHECK ((credit_type = 'avoir') = (avoir_id IS NOT NULL)),
    CHECK ((debit_type = 'echeance') = (echeance_id IS NOT NULL)),
    CHECK ((debit_type = 'remboursement') = (remboursement_id IS NOT NULL)),
    CHECK (debit_type <> 'remboursement' OR credit_type = 'avoir')
);
CREATE INDEX affectations_fournisseurs_echeance ON affectations_fournisseurs (echeance_id) WHERE echeance_id IS NOT NULL;
CREATE INDEX affectations_fournisseurs_paiement ON affectations_fournisseurs (paiement_id) WHERE paiement_id IS NOT NULL;
CREATE INDEX affectations_fournisseurs_avoir ON affectations_fournisseurs (avoir_id) WHERE avoir_id IS NOT NULL;

CREATE TRIGGER echeances_fournisseurs_facture BEFORE INSERT ON echeances_fournisseurs
WHEN NOT EXISTS (SELECT 1 FROM documents_achat d
                  WHERE d.id = NEW.document_id AND d.type = 'facture_fournisseur' AND d.etat = 'enregistree'
                    AND d.fournisseur_id = NEW.fournisseur_id)
BEGIN
    SELECT RAISE(ABORT, 'Une échéance se rattache à une facture fournisseur enregistrée de ce fournisseur.');
END;

CREATE TRIGGER echeances_fournisseurs_fixes BEFORE UPDATE OF document_id, fournisseur_id, date_echeance, montant ON echeances_fournisseurs
BEGIN
    SELECT RAISE(ABORT, 'Une échéance fournisseur ne se modifie pas : rouvrez la facture.');
END;

CREATE TRIGGER echeances_fournisseurs_payees BEFORE DELETE ON echeances_fournisseurs
WHEN EXISTS (SELECT 1 FROM affectations_fournisseurs a WHERE a.echeance_id = OLD.id)
BEGIN
    SELECT RAISE(ABORT, 'Cette facture est payée (au moins en partie) : retirez d''abord ses paiements.');
END;

CREATE TRIGGER virements_sepa_exporte BEFORE UPDATE ON virements_sepa
WHEN OLD.etat = 'exporte'
BEGIN
    SELECT RAISE(ABORT, 'Un virement SEPA exporté ne change plus.');
END;

CREATE TRIGGER virements_sepa_exporte_suppr BEFORE DELETE ON virements_sepa
WHEN OLD.etat = 'exporte'
BEGIN
    SELECT RAISE(ABORT, 'Un virement SEPA exporté ne se supprime pas.');
END;

-- Un paiement d'un virement exporté (le fichier est à la banque) ne change plus.
CREATE TRIGGER paiements_fournisseurs_exportes BEFORE UPDATE OF fournisseur_id, date, moyen, montant, banque_id, virement_id ON paiements_fournisseurs
WHEN OLD.virement_id IS NOT NULL AND (SELECT etat FROM virements_sepa WHERE id = OLD.virement_id) = 'exporte'
BEGIN
    SELECT RAISE(ABORT, 'Ce paiement fait partie d''un virement SEPA exporté : il ne change plus.');
END;

CREATE TRIGGER paiements_fournisseurs_exportes_suppr BEFORE DELETE ON paiements_fournisseurs
WHEN OLD.virement_id IS NOT NULL AND (SELECT etat FROM virements_sepa WHERE id = OLD.virement_id) = 'exporte'
BEGIN
    SELECT RAISE(ABORT, 'Ce paiement fait partie d''un virement SEPA exporté : il ne se supprime pas.');
END;

-- Garde-fous : jamais plus affecté que chaque pièce, toujours le même fournisseur.
CREATE TRIGGER affectations_fournisseurs_controle BEFORE INSERT ON affectations_fournisseurs
BEGIN
    SELECT RAISE(ABORT, 'Ce paiement n''est pas un paiement au fournisseur.')
     WHERE NEW.credit_type = 'paiement'
       AND NOT EXISTS (SELECT 1 FROM paiements_fournisseurs p WHERE p.id = NEW.paiement_id AND p.sens = 'paiement');
    SELECT RAISE(ABORT, 'Seul un avoir fournisseur enregistré s''impute.')
     WHERE NEW.credit_type = 'avoir'
       AND NOT EXISTS (SELECT 1 FROM documents_achat d WHERE d.id = NEW.avoir_id AND d.type = 'avoir_fournisseur' AND d.etat = 'enregistree');
    SELECT RAISE(ABORT, 'Ce paiement n''est pas un remboursement reçu.')
     WHERE NEW.debit_type = 'remboursement'
       AND NOT EXISTS (SELECT 1 FROM paiements_fournisseurs p WHERE p.id = NEW.remboursement_id AND p.sens = 'remboursement');
    SELECT RAISE(ABORT, 'Le montant affecté dépasse le reste à payer de la facture.')
     WHERE NEW.debit_type = 'echeance'
       AND (SELECT montant FROM echeances_fournisseurs WHERE id = NEW.echeance_id)
           < NEW.montant + coalesce((SELECT sum(a.montant) FROM affectations_fournisseurs a WHERE a.echeance_id = NEW.echeance_id), 0);
    SELECT RAISE(ABORT, 'Le montant affecté dépasse le paiement.')
     WHERE NEW.credit_type = 'paiement'
       AND (SELECT montant FROM paiements_fournisseurs WHERE id = NEW.paiement_id)
           < NEW.montant + coalesce((SELECT sum(a.montant) FROM affectations_fournisseurs a
                                      WHERE a.paiement_id = NEW.paiement_id AND a.credit_type = 'paiement'), 0);
    SELECT RAISE(ABORT, 'Le montant imputé dépasse l''avoir.')
     WHERE NEW.credit_type = 'avoir'
       AND (SELECT total_ttc FROM documents_achat WHERE id = NEW.avoir_id)
           < NEW.montant + coalesce((SELECT sum(a.montant) FROM affectations_fournisseurs a WHERE a.avoir_id = NEW.avoir_id), 0);
    SELECT RAISE(ABORT, 'Le montant affecté dépasse le remboursement.')
     WHERE NEW.debit_type = 'remboursement'
       AND (SELECT montant FROM paiements_fournisseurs WHERE id = NEW.remboursement_id)
           < NEW.montant + coalesce((SELECT sum(a.montant) FROM affectations_fournisseurs a WHERE a.remboursement_id = NEW.remboursement_id), 0);
    SELECT RAISE(ABORT, 'Le crédit et la dette doivent être du même fournisseur.')
     WHERE coalesce((SELECT fournisseur_id FROM paiements_fournisseurs WHERE id = NEW.paiement_id AND NEW.credit_type = 'paiement'),
                    (SELECT fournisseur_id FROM documents_achat WHERE id = NEW.avoir_id))
           <> coalesce((SELECT fournisseur_id FROM echeances_fournisseurs WHERE id = NEW.echeance_id),
                       (SELECT fournisseur_id FROM paiements_fournisseurs WHERE id = NEW.remboursement_id));
END;

CREATE TRIGGER affectations_fournisseurs_fixes BEFORE UPDATE ON affectations_fournisseurs
BEGIN
    SELECT RAISE(ABORT, 'Une affectation ne se modifie pas : supprimez le paiement et refaites-le.');
END;

-- Un avoir imputé (ou remboursé) ne se rouvre plus.
CREATE TRIGGER documents_achat_avoir_impute BEFORE UPDATE OF etat ON documents_achat
WHEN OLD.type = 'avoir_fournisseur' AND OLD.etat = 'enregistree' AND NEW.etat <> 'enregistree'
     AND EXISTS (SELECT 1 FROM affectations_fournisseurs a WHERE a.avoir_id = OLD.id)
BEGIN
    SELECT RAISE(ABORT, 'Cet avoir est imputé ou remboursé : il ne se rouvre plus.');
END;

-- Reste à payer de chaque échéance.
CREATE VIEW echeances_fournisseurs_restes AS
SELECT e.*,
       e.montant - coalesce((SELECT sum(a.montant) FROM affectations_fournisseurs a WHERE a.echeance_id = e.id), 0) AS reste
  FROM echeances_fournisseurs e;

INSERT INTO sequences (cle, format, remise_a_zero) VALUES
    ('paiement_fournisseur', 'PF{AAAA}-{N:5}', 'annuelle'),
    ('virement_sepa', 'VS{AAAA}-{N:3}', 'annuelle')
ON CONFLICT (cle) DO NOTHING;

-- Reprise des factures fournisseurs déjà enregistrées (étape 7C).
INSERT INTO echeances_fournisseurs (document_id, fournisseur_id, date_echeance, montant, moyen_prevu)
SELECT d.id, d.fournisseur_id, coalesce(d.date_echeance, d.date), d.total_ttc, cp.moyen
  FROM documents_achat d
  LEFT JOIN conditions_paiement cp ON cp.id = d.condition_paiement_id
 WHERE d.type = 'facture_fournisseur' AND d.etat = 'enregistree' AND d.total_ttc > 0;
