-- 0031 : factures fournisseurs reçues par la plateforme (phase 7E, docs/achats.md et
-- docs/facture-electronique.md « Réception »).
--
-- Les factures que les fournisseurs adressent à l'entreprise arrivent chez Super PDP ; anvaya
-- les lit (`GET /v1.beta/invoices?direction=in`), en garde les données et les fichiers tels
-- qu'ils sont arrivés, et l'utilisateur les enregistre en factures d'achat puis y répond
-- (approuvée, en litige, refusée, paiement transmis).

CREATE TABLE factures_recues_pdp (
    id                 INTEGER PRIMARY KEY,
    -- Identifiant Super PDP de la facture, dans cet environnement.
    identifiant_pdp    TEXT    NOT NULL,
    environnement      TEXT    NOT NULL CHECK (environnement IN ('sandbox', 'production')),
    -- 380 facture, 381 avoir, 384 rectificative… (UNTDID 1001).
    type_code          TEXT,
    numero             TEXT    NOT NULL,              -- n° de la facture chez le fournisseur
    date_emission      TEXT    NOT NULL,
    date_echeance      TEXT,
    fournisseur_nom    TEXT    NOT NULL,
    fournisseur_siren  TEXT,
    fournisseur_tva    TEXT,
    fournisseur_pays   TEXT,
    devise             TEXT    NOT NULL DEFAULT 'EUR',
    -- Montants en centimes, tels que la facture les donne.
    total_ht           INTEGER NOT NULL,
    total_tva          INTEGER NOT NULL,
    total_ttc          INTEGER NOT NULL,
    a_payer            INTEGER NOT NULL,
    reference_commande TEXT,                          -- BT-13 : notre commande, si le fournisseur la cite
    processing_rule    TEXT,
    -- Les données de la facture (modèle EN 16931 de Super PDP), figées.
    en_invoice         TEXT    NOT NULL,
    -- Cycle de vie : événements de la plateforme et nos réponses.
    evenements_json    TEXT    NOT NULL DEFAULT '[]',
    -- Fournisseur reconnu (SIREN, TVA) ou créé ; la facture d'achat qui l'enregistre.
    fournisseur_id     INTEGER REFERENCES fournisseurs (id),
    document_achat_id  INTEGER REFERENCES documents_achat (id) ON DELETE SET NULL,
    recue_le           TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    UNIQUE (identifiant_pdp, environnement)
);
CREATE INDEX factures_recues_pdp_siren ON factures_recues_pdp (fournisseur_siren) WHERE fournisseur_siren IS NOT NULL;
CREATE INDEX factures_recues_pdp_document ON factures_recues_pdp (document_achat_id) WHERE document_achat_id IS NOT NULL;

-- Ce qui est arrivé ne change plus ; une facture reçue ne se supprime pas.
CREATE TRIGGER factures_recues_pdp_figees BEFORE UPDATE OF identifiant_pdp, environnement, type_code, numero, date_emission,
    fournisseur_nom, fournisseur_siren, total_ht, total_tva, total_ttc, a_payer, en_invoice ON factures_recues_pdp
BEGIN
    SELECT RAISE(ABORT, 'Une facture reçue ne se modifie pas.');
END;

CREATE TRIGGER factures_recues_pdp_conservees BEFORE DELETE ON factures_recues_pdp
BEGIN
    SELECT RAISE(ABORT, 'Une facture reçue ne se supprime pas.');
END;

-- Le fichier d'origine (CII, UBL ou Factur-X) et son rendu lisible en PDF, tels que reçus.
CREATE TABLE factures_recues_fichiers (
    id               INTEGER PRIMARY KEY,
    facture_recue_id INTEGER NOT NULL REFERENCES factures_recues_pdp (id),
    format           TEXT    NOT NULL CHECK (format IN ('original', 'lisible')),
    nom_fichier      TEXT    NOT NULL,
    mime             TEXT    NOT NULL,
    sha256           TEXT    NOT NULL CHECK (length(sha256) = 64),
    taille           INTEGER NOT NULL,
    contenu          BLOB    NOT NULL,
    cree_le          TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    UNIQUE (facture_recue_id, format)
);

CREATE TRIGGER factures_recues_fichiers_maj BEFORE UPDATE ON factures_recues_fichiers
BEGIN
    SELECT RAISE(ABORT, 'Un fichier reçu de la plateforme ne se modifie pas.');
END;

CREATE TRIGGER factures_recues_fichiers_suppr BEFORE DELETE ON factures_recues_fichiers
BEGIN
    SELECT RAISE(ABORT, 'Un fichier reçu de la plateforme ne se supprime pas.');
END;

-- Un brouillon de facture jamais enregistré (0029) peut s'en aller avec ses copies des fichiers
-- reçus : les originaux restent dans `factures_recues_fichiers`.
DROP TRIGGER documents_achat_fichiers_suppr;
CREATE TRIGGER documents_achat_fichiers_suppr BEFORE DELETE ON documents_achat_fichiers
WHEN OLD.origine NOT IN ('piece_fournisseur', 'original_pdp', 'lisible_pdp')
     OR NOT EXISTS (SELECT 1 FROM documents_achat d
                     WHERE d.id = OLD.document_id AND d.etat = 'brouillon' AND d.numero IS NULL
                       AND d.type IN ('facture_fournisseur', 'avoir_fournisseur'))
BEGIN
    SELECT RAISE(ABORT, 'Un fichier de document d''achat ne se supprime pas.');
END;

-- E-reporting des achats à l'étranger (Bi2B, l'entreprise déclare en tant qu'acheteur) : les
-- déclarations gardent aussi un document d'achat et une affectation de paiement fournisseur.
CREATE TABLE declarations_pdp_nouveau (
    id                         INTEGER PRIMARY KEY,
    nature                     TEXT    NOT NULL CHECK (nature IN ('encaissee', 'b2c_transaction', 'b2c_paiement', 'b2bint_facture',
                                                                  'b2bint_paiement', 'b2bint_facture_achat', 'b2bint_paiement_achat')),
    cle                        TEXT    NOT NULL,
    document_id                INTEGER REFERENCES documents_vente (id),
    affectation_id             INTEGER REFERENCES affectations (id),
    document_achat_id          INTEGER REFERENCES documents_achat (id),
    -- Simple repère : un paiement fournisseur supprimé ne retire pas ce qui a été déclaré.
    affectation_fournisseur_id INTEGER,
    date_operation             TEXT    NOT NULL,
    donnees                    TEXT    NOT NULL,
    environnement              TEXT    NOT NULL CHECK (environnement IN ('sandbox', 'production')),
    statut                     TEXT    NOT NULL CHECK (statut IN ('transmise', 'erreur')),
    identifiant_pdp            TEXT,
    erreur                     TEXT,
    transmis_le                TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    CHECK (statut <> 'erreur' OR erreur IS NOT NULL),
    CHECK ((document_id IS NULL) <> (document_achat_id IS NULL))
);
INSERT INTO declarations_pdp_nouveau (id, nature, cle, document_id, affectation_id, date_operation, donnees, environnement, statut,
                                      identifiant_pdp, erreur, transmis_le)
SELECT id, nature, cle, document_id, affectation_id, date_operation, donnees, environnement, statut, identifiant_pdp, erreur, transmis_le
  FROM declarations_pdp;
DROP TABLE declarations_pdp;
ALTER TABLE declarations_pdp_nouveau RENAME TO declarations_pdp;
CREATE UNIQUE INDEX declarations_pdp_unique ON declarations_pdp (cle, environnement) WHERE statut = 'transmise';
CREATE INDEX declarations_pdp_document ON declarations_pdp (document_id) WHERE document_id IS NOT NULL;
CREATE INDEX declarations_pdp_document_achat ON declarations_pdp (document_achat_id) WHERE document_achat_id IS NOT NULL;

CREATE TRIGGER declarations_pdp_figee BEFORE UPDATE ON declarations_pdp
BEGIN
    SELECT RAISE(ABORT, 'Une déclaration à la plateforme ne se modifie pas.');
END;

CREATE TRIGGER declarations_pdp_transmise_suppr BEFORE DELETE ON declarations_pdp WHEN OLD.statut = 'transmise'
BEGIN
    SELECT RAISE(ABORT, 'Une déclaration transmise à la plateforme ne se supprime pas.');
END;
