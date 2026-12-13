-- 0024 : règlements clients (phase 6A) - échéances, encaissements, affectations.
--
-- Rien n'est écrit sur les factures émises (inaltérables, migration 0007) : ce qui est dû se lit
-- dans `echeances_clients`, ce qui est reçu dans `reglements_clients`, et `affectations` dit quel
-- crédit (encaissement, avoir, écart) solde quel débit (échéance, remboursement, écart).
-- Règles : docs/reglements.md.

-- Une ligne par somme due : le net à payer à l'échéance, la retenue de garantie à sa libération.
-- Créées dans la transaction d'émission ; montant et date ne changent jamais.
CREATE TABLE echeances_clients (
    id            INTEGER PRIMARY KEY,
    document_id   INTEGER NOT NULL REFERENCES documents_vente (id),
    client_id     INTEGER NOT NULL REFERENCES clients (id),
    nature        TEXT    NOT NULL CHECK (nature IN ('net', 'retenue')),
    date_echeance TEXT    NOT NULL,
    montant       INTEGER NOT NULL CHECK (montant > 0),
    -- Moyen prévu par les conditions de paiement de la facture (prélèvement SEPA : phase 15).
    moyen_prevu   TEXT    REFERENCES moyens_paiement (code),
    cree_le       TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
CREATE UNIQUE INDEX echeances_clients_document ON echeances_clients (document_id, nature);
CREATE INDEX echeances_clients_client ON echeances_clients (client_id, date_echeance);

CREATE TRIGGER echeances_clients_facture_emise BEFORE INSERT ON echeances_clients
WHEN NOT EXISTS (SELECT 1 FROM documents_vente d
                  WHERE d.id = NEW.document_id AND d.type = 'facture' AND d.etat = 'emis' AND d.client_id = NEW.client_id)
BEGIN
    SELECT RAISE(ABORT, 'Une échéance se rattache à une facture émise de ce client.');
END;

CREATE TRIGGER echeances_clients_fixes BEFORE UPDATE OF document_id, client_id, nature, date_echeance, montant ON echeances_clients
BEGIN
    SELECT RAISE(ABORT, 'Une échéance ne se modifie pas : établissez un avoir.');
END;

CREATE TRIGGER echeances_clients_conservees BEFORE DELETE ON echeances_clients
BEGIN
    SELECT RAISE(ABORT, 'Une échéance ne se supprime pas : établissez un avoir.');
END;

-- Règlements reçus (encaissements) ; les remboursements au client (sens « remboursement ») et
-- les remises de chèques arrivent à l'étape 6B.
CREATE TABLE reglements_clients (
    id               INTEGER PRIMARY KEY,
    numero           TEXT    NOT NULL UNIQUE,
    sens             TEXT    NOT NULL DEFAULT 'encaissement' CHECK (sens IN ('encaissement', 'remboursement')),
    client_id        INTEGER NOT NULL REFERENCES clients (id),
    date             TEXT    NOT NULL,
    moyen            TEXT    NOT NULL REFERENCES moyens_paiement (code),
    montant          INTEGER NOT NULL CHECK (montant > 0),
    -- Banque qui reçoit (vide : espèces, ou chèque pas encore remis en banque).
    banque_id        INTEGER REFERENCES banques (id),
    -- Référence du virement, numéro du chèque.
    reference        TEXT,
    tireur           TEXT,
    banque_emettrice TEXT,
    -- Chèque à ne pas remettre en banque avant cette date.
    deposer_apres_le TEXT,
    -- Acompte reçu sur un devis ou une commande, avant sa facture.
    document_lie_id  INTEGER REFERENCES documents_vente (id),
    remarque         TEXT,
    -- Chèque ou prélèvement rejeté (étape 6B) : ses affectations sont annulées à cette date.
    date_rejet       TEXT,
    motif_rejet      TEXT,
    cree_le          TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    modifie_le       TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    CHECK (moyen <> 'especes' OR banque_id IS NULL)
);
CREATE INDEX reglements_clients_client ON reglements_clients (client_id, date);
CREATE INDEX reglements_clients_date ON reglements_clients (date);
CREATE INDEX reglements_clients_document ON reglements_clients (document_lie_id) WHERE document_lie_id IS NOT NULL;

-- Ce qui solde quoi. Crédits : un encaissement, un avoir émis, ou un écart (petite différence
-- passée en charge, 658) ; débits : une échéance, un remboursement, ou un écart (trop-perçu passé
-- en produit, 758). Un écart créé en saisissant un règlement garde ce règlement (`reglement_id`),
-- qui l'emporte s'il est supprimé.
CREATE TABLE affectations (
    id               INTEGER PRIMARY KEY,
    credit_type      TEXT    NOT NULL CHECK (credit_type IN ('reglement', 'avoir', 'ecart')),
    reglement_id     INTEGER REFERENCES reglements_clients (id) ON DELETE CASCADE,
    avoir_id         INTEGER REFERENCES documents_vente (id),
    debit_type       TEXT    NOT NULL CHECK (debit_type IN ('echeance', 'remboursement', 'ecart')),
    echeance_id      INTEGER REFERENCES echeances_clients (id),
    remboursement_id INTEGER REFERENCES reglements_clients (id),
    montant          INTEGER NOT NULL CHECK (montant > 0),
    -- La plus tardive des deux pièces (un acompte reçu avant sa facture est affecté à la date de la facture).
    date             TEXT    NOT NULL,
    -- Annulée (chèque rejeté) : ne compte plus à partir de cette date.
    annulee_le       TEXT,
    cree_le          TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    CHECK (credit_type <> 'reglement' OR reglement_id IS NOT NULL),
    CHECK (credit_type <> 'avoir' OR (avoir_id IS NOT NULL AND reglement_id IS NULL)),
    CHECK (credit_type = 'avoir' OR avoir_id IS NULL),
    CHECK ((debit_type = 'echeance') = (echeance_id IS NOT NULL)),
    CHECK ((debit_type = 'remboursement') = (remboursement_id IS NOT NULL)),
    CHECK (NOT (credit_type = 'ecart' AND debit_type = 'ecart'))
);
CREATE INDEX affectations_echeance ON affectations (echeance_id) WHERE echeance_id IS NOT NULL;
CREATE INDEX affectations_reglement ON affectations (reglement_id) WHERE reglement_id IS NOT NULL;
CREATE INDEX affectations_avoir ON affectations (avoir_id) WHERE avoir_id IS NOT NULL;
CREATE INDEX affectations_remboursement ON affectations (remboursement_id) WHERE remboursement_id IS NOT NULL;

-- Garde-fous : jamais plus affecté que le montant de chaque pièce, toujours le même client.
CREATE TRIGGER affectations_controle BEFORE INSERT ON affectations
BEGIN
    SELECT RAISE(ABORT, 'Ce règlement n''est pas un encaissement.')
     WHERE NEW.credit_type = 'reglement'
       AND NOT EXISTS (SELECT 1 FROM reglements_clients r WHERE r.id = NEW.reglement_id AND r.sens = 'encaissement');
    SELECT RAISE(ABORT, 'Seul un avoir émis peut être imputé.')
     WHERE NEW.credit_type = 'avoir'
       AND NOT EXISTS (SELECT 1 FROM documents_vente d WHERE d.id = NEW.avoir_id AND d.type = 'avoir' AND d.etat = 'emis');
    SELECT RAISE(ABORT, 'Ce règlement n''est pas un remboursement.')
     WHERE NEW.debit_type = 'remboursement'
       AND NOT EXISTS (SELECT 1 FROM reglements_clients r WHERE r.id = NEW.remboursement_id AND r.sens = 'remboursement');
    SELECT RAISE(ABORT, 'Le montant affecté dépasse le reste dû de l''échéance.')
     WHERE NEW.debit_type = 'echeance'
       AND (SELECT montant FROM echeances_clients WHERE id = NEW.echeance_id)
           < NEW.montant + coalesce((SELECT sum(a.montant) FROM affectations a
                                      WHERE a.echeance_id = NEW.echeance_id AND a.annulee_le IS NULL), 0);
    SELECT RAISE(ABORT, 'Le montant affecté dépasse le règlement.')
     WHERE NEW.credit_type = 'reglement'
       AND (SELECT montant FROM reglements_clients WHERE id = NEW.reglement_id)
           < NEW.montant + coalesce((SELECT sum(a.montant) FROM affectations a
                                      WHERE a.reglement_id = NEW.reglement_id AND a.credit_type = 'reglement'
                                        AND a.annulee_le IS NULL), 0);
    SELECT RAISE(ABORT, 'Le montant imputé dépasse l''avoir.')
     WHERE NEW.credit_type = 'avoir'
       AND (SELECT total_ttc FROM documents_vente WHERE id = NEW.avoir_id)
           < NEW.montant + coalesce((SELECT sum(a.montant) FROM affectations a
                                      WHERE a.avoir_id = NEW.avoir_id AND a.annulee_le IS NULL), 0);
    SELECT RAISE(ABORT, 'Le montant affecté dépasse le remboursement.')
     WHERE NEW.debit_type = 'remboursement'
       AND (SELECT montant FROM reglements_clients WHERE id = NEW.remboursement_id)
           < NEW.montant + coalesce((SELECT sum(a.montant) FROM affectations a
                                      WHERE a.remboursement_id = NEW.remboursement_id AND a.annulee_le IS NULL), 0);
    SELECT RAISE(ABORT, 'Le crédit et la dette doivent être du même client.')
     WHERE coalesce((SELECT client_id FROM reglements_clients WHERE id = NEW.reglement_id),
                    (SELECT client_id FROM documents_vente WHERE id = NEW.avoir_id))
           <> coalesce((SELECT client_id FROM echeances_clients WHERE id = NEW.echeance_id),
                       (SELECT client_id FROM reglements_clients WHERE id = NEW.remboursement_id));
END;

CREATE TRIGGER affectations_fixes BEFORE UPDATE OF credit_type, reglement_id, avoir_id, debit_type, echeance_id,
                                                   remboursement_id, montant, date ON affectations
BEGIN
    SELECT RAISE(ABORT, 'Une affectation ne se modifie pas : supprimez-la et refaites-la.');
END;

-- Un règlement ne descend pas sous ce qui en est déjà affecté.
CREATE TRIGGER reglements_clients_montant BEFORE UPDATE OF montant, client_id ON reglements_clients
WHEN NEW.client_id <> OLD.client_id AND EXISTS (SELECT 1 FROM affectations a
                                                 WHERE (a.reglement_id = OLD.id OR a.remboursement_id = OLD.id))
  OR NEW.montant < coalesce((SELECT sum(a.montant) FROM affectations a
                              WHERE a.annulee_le IS NULL
                                AND ((a.reglement_id = OLD.id AND a.credit_type = 'reglement') OR a.remboursement_id = OLD.id)), 0)
BEGIN
    SELECT RAISE(ABORT, 'Retirez d''abord les affectations de ce règlement.');
END;

-- Ventilation par taux de TVA de ce qu'un encaissement solde sur une facture (TVA sur les
-- encaissements des prestations de services : déclaration CA3 en phase 11, statut « Encaissée »
-- de la facture électronique en phase 12).
CREATE TABLE affectations_tva (
    affectation_id INTEGER NOT NULL REFERENCES affectations (id) ON DELETE CASCADE,
    taux_tva_id    INTEGER REFERENCES taux_tva (id),
    taux           INTEGER NOT NULL,
    montant_ttc    INTEGER NOT NULL,
    base_ht        INTEGER NOT NULL,
    tva            INTEGER NOT NULL
);
CREATE INDEX affectations_tva_affectation ON affectations_tva (affectation_id);

-- Reste dû de chaque échéance (affectations en vigueur).
CREATE VIEW echeances_restes AS
SELECT e.*,
       e.montant - coalesce((SELECT sum(a.montant) FROM affectations a
                              WHERE a.echeance_id = e.id AND a.annulee_le IS NULL), 0) AS reste
  FROM echeances_clients e;

-- Crédits du client encore libres : encaissements non affectés (hors chèques rejetés) et avoirs non imputés.
CREATE VIEW credits_clients AS
SELECT 'reglement' AS type, r.id, r.client_id, r.date, r.numero, r.montant,
       r.montant - coalesce((SELECT sum(a.montant) FROM affectations a
                              WHERE a.reglement_id = r.id AND a.credit_type = 'reglement' AND a.annulee_le IS NULL), 0) AS libre
  FROM reglements_clients r
 WHERE r.sens = 'encaissement' AND r.date_rejet IS NULL
UNION ALL
SELECT 'avoir', d.id, d.client_id, d.date, d.numero, d.total_ttc,
       d.total_ttc - coalesce((SELECT sum(a.montant) FROM affectations a
                                WHERE a.avoir_id = d.id AND a.annulee_le IS NULL), 0)
  FROM documents_vente d
 WHERE d.type = 'avoir' AND d.etat = 'emis';

-- Réglages des règlements.
CREATE TABLE parametres_reglements (
    id         INTEGER PRIMARY KEY CHECK (id = 1),
    -- Écart de règlement toléré (centimes) : au-delà, établir un avoir.
    ecart_max  INTEGER NOT NULL DEFAULT 100 CHECK (ecart_max BETWEEN 0 AND 10000)
);
INSERT INTO parametres_reglements (id) VALUES (1);

INSERT INTO sequences (cle, format, remise_a_zero) VALUES ('reglement_client', 'RG{AAAA}-{N:5}', 'annuelle')
ON CONFLICT (cle) DO NOTHING;

-- Reprise des factures déjà émises : net à payer à l'échéance, retenue à sa libération
-- (un an après la facture si la date n'a pas été fixée).
INSERT INTO echeances_clients (document_id, client_id, nature, date_echeance, montant, moyen_prevu, cree_le)
SELECT d.id, d.client_id, 'net', coalesce(d.date_echeance, d.date), d.net_a_payer, cp.moyen, d.emis_le
  FROM documents_vente d
  LEFT JOIN conditions_paiement cp ON cp.id = d.condition_paiement_id
 WHERE d.type = 'facture' AND d.etat = 'emis' AND d.net_a_payer > 0;

INSERT INTO echeances_clients (document_id, client_id, nature, date_echeance, montant, moyen_prevu, cree_le)
SELECT d.id, d.client_id, 'retenue', coalesce(d.date_echeance_retenue, date(d.date, '+1 year')), d.retenue_garantie, cp.moyen, d.emis_le
  FROM documents_vente d
  LEFT JOIN conditions_paiement cp ON cp.id = d.condition_paiement_id
 WHERE d.type = 'facture' AND d.etat = 'emis' AND d.retenue_garantie > 0;

-- Reprise des avoirs émis : imputés sur leur facture, net d'abord puis retenue, dans l'ordre
-- des avoirs ; le surplus reste au crédit du client (même règle qu'à l'émission).
WITH avoirs AS (
    SELECT a.id, a.date, a.facture_origine_id AS facture, a.total_ttc AS ttc,
           coalesce(sum(a.total_ttc) OVER (PARTITION BY a.facture_origine_id ORDER BY a.date, a.id
                                            ROWS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING), 0) AS avant
      FROM documents_vente a
     WHERE a.type = 'avoir' AND a.etat = 'emis' AND a.facture_origine_id IS NOT NULL AND a.total_ttc > 0
),
imputations AS (
    SELECT v.id AS avoir, v.date, n.id AS net_id, coalesce(n.montant, 0) AS net, r.id AS retenue_id,
           coalesce(r.montant, 0) AS retenue, v.ttc, v.avant
      FROM avoirs v
      LEFT JOIN echeances_clients n ON n.document_id = v.facture AND n.nature = 'net'
      LEFT JOIN echeances_clients r ON r.document_id = v.facture AND r.nature = 'retenue'
),
parts AS (
    SELECT i.*, max(0, min(i.ttc, i.net - i.avant)) AS sur_net
      FROM imputations i
)
INSERT INTO affectations (credit_type, avoir_id, debit_type, echeance_id, montant, date)
SELECT 'avoir', avoir, 'echeance', net_id, sur_net, date FROM parts WHERE net_id IS NOT NULL AND sur_net > 0
UNION ALL
SELECT 'avoir', avoir, 'echeance', retenue_id,
       max(0, min(ttc - sur_net, retenue - max(0, avant - net))), date
  FROM parts
 WHERE retenue_id IS NOT NULL AND max(0, min(ttc - sur_net, retenue - max(0, avant - net))) > 0;
