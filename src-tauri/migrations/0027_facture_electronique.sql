-- Phase 12C : e-reporting et statut « Encaissée » (docs/facture-electronique.md).

-- Régime de TVA déclaré (hors franchise, qui se lit dans `regime_tva`) : il fixe le calendrier de
-- l'e-reporting (spécifications externes DGFiP v3.2, tableau 13) et se transmet à la plateforme.
ALTER TABLE societe ADD COLUMN regime_declaration TEXT
    CHECK (regime_declaration IS NULL OR regime_declaration IN ('reel_mensuel', 'reel_trimestriel', 'simplifie'));

-- Ce qui a été transmis à la plateforme : statut « Encaissée » (fr:212) d'une facture à une
-- entreprise, ventes et paiements de particuliers, factures et paiements internationaux. Ce qui
-- reste à transmettre se calcule depuis les documents et les règlements ; une ligne s'écrit à
-- chaque tentative, avec les données envoyées, et ne change plus.
CREATE TABLE declarations_pdp (
    id              INTEGER PRIMARY KEY,
    nature          TEXT    NOT NULL CHECK (nature IN ('encaissee', 'b2c_transaction', 'b2c_paiement', 'b2bint_facture', 'b2bint_paiement')),
    -- Ce qui est déclaré, par exemple `b2c_transaction:42:TPS1` ou `encaissee:17` (affectation).
    cle             TEXT    NOT NULL,
    document_id     INTEGER NOT NULL REFERENCES documents_vente (id),
    affectation_id  INTEGER REFERENCES affectations (id),
    date_operation  TEXT    NOT NULL,
    donnees         TEXT    NOT NULL,
    environnement   TEXT    NOT NULL CHECK (environnement IN ('sandbox', 'production')),
    statut          TEXT    NOT NULL CHECK (statut IN ('transmise', 'erreur')),
    identifiant_pdp TEXT,
    erreur          TEXT,
    transmis_le     TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    CHECK (statut <> 'erreur' OR erreur IS NOT NULL)
);
-- Une seule transmission réussie par élément et par environnement.
CREATE UNIQUE INDEX declarations_pdp_unique ON declarations_pdp (cle, environnement) WHERE statut = 'transmise';
CREATE INDEX declarations_pdp_document ON declarations_pdp (document_id);

CREATE TRIGGER declarations_pdp_figee BEFORE UPDATE ON declarations_pdp
BEGIN
    SELECT RAISE(ABORT, 'Une déclaration à la plateforme ne se modifie pas.');
END;

CREATE TRIGGER declarations_pdp_transmise_suppr BEFORE DELETE ON declarations_pdp WHEN OLD.statut = 'transmise'
BEGIN
    SELECT RAISE(ABORT, 'Une déclaration transmise à la plateforme ne se supprime pas.');
END;
