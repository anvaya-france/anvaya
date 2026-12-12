-- 0008 : facturation — contrat facturé, acomptes en montant, échéancier de facturation.
--
-- Pas de reconstruction de table : les déclencheurs d'inaltérabilité de 0007 restent en place.
-- Tout ce qu'écrit l'émission d'une facture l'est tant qu'elle est encore en brouillon.

-- Devis ou commande facturé (acomptes, situations, solde, échéancier). Vide pour une facture
-- libre ou pour des bons de livraison de plusieurs commandes. Un avoir reprend celui de sa facture.
ALTER TABLE documents_vente ADD COLUMN contrat_id INTEGER REFERENCES documents_vente (id);
CREATE INDEX documents_vente_contrat ON documents_vente (contrat_id) WHERE contrat_id IS NOT NULL;

-- Facture d'acompte d'un montant TTC fixe (sinon : acompte_pourcent).
ALTER TABLE documents_vente ADD COLUMN acompte_montant_ttc INTEGER
    CHECK (acompte_montant_ttc IS NULL OR acompte_montant_ttc > 0);

-- Un seul avoir d'annulation par facture ; une situation n° N par contrat.
CREATE UNIQUE INDEX documents_vente_annulation ON documents_vente (facture_origine_id)
    WHERE nature_avoir = 'annulation';
CREATE UNIQUE INDEX documents_vente_situation ON documents_vente (contrat_id, situation_numero)
    WHERE situation_numero IS NOT NULL;

-- Échéancier de facturation d'un devis ou d'une commande. « Générer les factures
-- prévisionnelles » crée une facture en brouillon par échéance (facture_id).
CREATE TABLE echeances_facturation (
    id                    INTEGER PRIMARY KEY,
    document_id           INTEGER NOT NULL REFERENCES documents_vente (id) ON DELETE CASCADE,
    ordre                 INTEGER NOT NULL,
    libelle               TEXT    NOT NULL CHECK (length(trim(libelle)) > 0),
    nature                TEXT    NOT NULL CHECK (nature IN ('acompte', 'situation', 'solde')),
    -- Acompte : pourcentage du contrat ; situation : avancement cumulé visé (centièmes de %).
    pourcent              INTEGER CHECK (pourcent IS NULL OR pourcent BETWEEN 1 AND 10000),
    -- Acompte d'un montant fixe (centimes TTC).
    montant_ttc           INTEGER CHECK (montant_ttc IS NULL OR montant_ttc > 0),
    date_prevue           TEXT    NOT NULL,
    condition_paiement_id INTEGER REFERENCES conditions_paiement (id),
    facture_id            INTEGER REFERENCES documents_vente (id) ON DELETE SET NULL,
    CHECK (nature <> 'acompte' OR ((pourcent IS NULL) <> (montant_ttc IS NULL))),
    CHECK (nature <> 'situation' OR (pourcent IS NOT NULL AND montant_ttc IS NULL)),
    CHECK (nature <> 'solde' OR (pourcent IS NULL AND montant_ttc IS NULL))
);
CREATE INDEX echeances_facturation_document ON echeances_facturation (document_id, ordre);
CREATE UNIQUE INDEX echeances_facturation_facture ON echeances_facturation (facture_id) WHERE facture_id IS NOT NULL;
