-- 0033 : comptabilité, étape 10B (docs/comptabilite.md) : achats, paiements fournisseurs,
-- virements SEPA, traites, TVA autoliquidée, TVA sur les décaissements, à-nouveaux du début de
-- la comptabilité dans anvaya.

-- Le fournisseur a opté pour la TVA sur les débits : la TVA de ses services se déduit à la
-- facture, sans attendre le paiement.
ALTER TABLE fournisseurs ADD COLUMN tva_sur_debits INTEGER NOT NULL DEFAULT 0 CHECK (tva_sur_debits IN (0, 1));

-- Taux de la TVA autoliquidée sur les achats d'un fournisseur de cette catégorie (AE, K), en
-- centièmes de pourcent.
ALTER TABLE categories_comptables ADD COLUMN taux_autoliquidation INTEGER NOT NULL DEFAULT 2000
    CHECK (taux_autoliquidation BETWEEN 0 AND 10000);

INSERT OR IGNORE INTO comptes_defaut (cle, compte) VALUES
    ('effets_a_payer', '403'),
    ('tva_autoliquidee', '44571');

-- --- Achats : factures et avoirs fournisseurs enregistrés ----------------------------------------
CREATE TRIGGER compta_achat_maj AFTER UPDATE OF etat, date, numero, total_ttc, fournisseur_id, categorie_comptable_id ON documents_achat
WHEN NEW.type IN ('facture_fournisseur', 'avoir_fournisseur')
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('achat:' || NEW.id, 'source');
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('ouv_achat:' || NEW.id, 'source');
END;

-- --- Paiements fournisseurs, affectations, virements SEPA ---------------------------------------
CREATE TRIGGER compta_paiement_ajout AFTER INSERT ON paiements_fournisseurs
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('paiement:' || NEW.id, 'source');
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'virement:' || NEW.virement_id, 'source' WHERE NEW.virement_id IS NOT NULL;
END;

CREATE TRIGGER compta_paiement_maj AFTER UPDATE OF sens, fournisseur_id, date, moyen, montant, banque_id, date_debit, virement_id
    ON paiements_fournisseurs
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('paiement:' || NEW.id, 'source');
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'virement:' || NEW.virement_id, 'source' WHERE NEW.virement_id IS NOT NULL;
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'virement:' || OLD.virement_id, 'source' WHERE OLD.virement_id IS NOT NULL;
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('tva_dec:' || substr(NEW.date, 1, 7), 'source');
END;

CREATE TRIGGER compta_paiement_suppr AFTER DELETE ON paiements_fournisseurs
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('paiement:' || OLD.id, 'source');
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'virement:' || OLD.virement_id, 'source' WHERE OLD.virement_id IS NOT NULL;
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('tva_dec:' || substr(OLD.date, 1, 7), 'source');
END;

CREATE TRIGGER compta_affectation_fournisseur_ajout AFTER INSERT ON affectations_fournisseurs
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('tva_dec:' || substr(NEW.date, 1, 7), 'source');
    -- Avant le début de la comptabilité : ce qui restait dû à ce jour change.
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'ouv_achat:' || e.document_id, 'source' FROM echeances_fournisseurs e
         WHERE e.id = NEW.echeance_id AND NEW.date < (SELECT debut FROM parametres_comptabilite WHERE id = 1);
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'ouv_achat:' || NEW.avoir_id, 'source'
         WHERE NEW.avoir_id IS NOT NULL AND NEW.date < (SELECT debut FROM parametres_comptabilite WHERE id = 1);
END;

CREATE TRIGGER compta_affectation_fournisseur_suppr AFTER DELETE ON affectations_fournisseurs
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('tva_dec:' || substr(OLD.date, 1, 7), 'source');
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'ouv_achat:' || e.document_id, 'source' FROM echeances_fournisseurs e
         WHERE e.id = OLD.echeance_id AND OLD.date < (SELECT debut FROM parametres_comptabilite WHERE id = 1);
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'ouv_achat:' || OLD.avoir_id, 'source'
         WHERE OLD.avoir_id IS NOT NULL AND OLD.date < (SELECT debut FROM parametres_comptabilite WHERE id = 1);
END;

CREATE TRIGGER compta_virement_ajout AFTER INSERT ON virements_sepa
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('virement:' || NEW.id, 'source');
END;

CREATE TRIGGER compta_virement_maj AFTER UPDATE OF banque_id, date_execution, total ON virements_sepa
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('virement:' || NEW.id, 'source');
END;

CREATE TRIGGER compta_virement_suppr AFTER DELETE ON virements_sepa
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('virement:' || OLD.id, 'source');
END;

-- --- À-nouveaux : pièces d'avant le début de la comptabilité dans anvaya ------------------------
CREATE TRIGGER compta_ouverture_vente AFTER UPDATE OF etat, date ON documents_vente
WHEN NEW.type IN ('facture', 'avoir') AND NEW.etat = 'emis'
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('ouv_vente:' || NEW.id, 'source');
END;

CREATE TRIGGER compta_ouverture_reglement AFTER INSERT ON reglements_clients
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('ouv_reglement:' || NEW.id, 'source');
END;

CREATE TRIGGER compta_ouverture_reglement_maj AFTER UPDATE OF client_id, sens, date, montant, date_rejet ON reglements_clients
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('ouv_reglement:' || NEW.id, 'source');
END;

CREATE TRIGGER compta_ouverture_reglement_suppr AFTER DELETE ON reglements_clients
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('ouv_reglement:' || OLD.id, 'source');
END;

CREATE TRIGGER compta_ouverture_affectation AFTER INSERT ON affectations
WHEN NEW.date < (SELECT debut FROM parametres_comptabilite WHERE id = 1)
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'ouv_vente:' || e.document_id, 'source' FROM echeances_clients e WHERE e.id = NEW.echeance_id;
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'ouv_vente:' || NEW.avoir_id, 'source' WHERE NEW.avoir_id IS NOT NULL;
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'ouv_reglement:' || NEW.reglement_id, 'source' WHERE NEW.reglement_id IS NOT NULL;
END;

CREATE TRIGGER compta_ouverture_affectation_maj AFTER UPDATE OF montant, date, annulee_le ON affectations
WHEN OLD.date < (SELECT debut FROM parametres_comptabilite WHERE id = 1)
  OR NEW.date < (SELECT debut FROM parametres_comptabilite WHERE id = 1)
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'ouv_vente:' || e.document_id, 'source' FROM echeances_clients e WHERE e.id = NEW.echeance_id;
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'ouv_vente:' || NEW.avoir_id, 'source' WHERE NEW.avoir_id IS NOT NULL;
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'ouv_reglement:' || NEW.reglement_id, 'source' WHERE NEW.reglement_id IS NOT NULL;
END;

CREATE TRIGGER compta_ouverture_affectation_suppr AFTER DELETE ON affectations
WHEN OLD.date < (SELECT debut FROM parametres_comptabilite WHERE id = 1)
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'ouv_vente:' || e.document_id, 'source' FROM echeances_clients e WHERE e.id = OLD.echeance_id;
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'ouv_vente:' || OLD.avoir_id, 'source' WHERE OLD.avoir_id IS NOT NULL;
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'ouv_reglement:' || OLD.reglement_id, 'source' WHERE OLD.reglement_id IS NOT NULL;
END;

-- --- Réglages d'un fournisseur ou d'une catégorie : seules les écritures provisoires changent ---
CREATE TRIGGER compta_fournisseur AFTER UPDATE OF compte_collectif, tva_sur_debits ON fournisseurs
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'achat:' || d.id, 'parametres' FROM documents_achat d
         WHERE d.fournisseur_id = NEW.id AND d.type IN ('facture_fournisseur', 'avoir_fournisseur') AND d.etat = 'enregistree';
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif)
        SELECT 'paiement:' || p.id, 'parametres' FROM paiements_fournisseurs p WHERE p.fournisseur_id = NEW.id;
END;

-- Les achats et paiements déjà là, les à-nouveaux : comptabilisés à la première ouverture.
INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('*', 'parametres');
