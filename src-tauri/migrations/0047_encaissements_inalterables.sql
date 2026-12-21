-- 0047 : encaissements inaltérables (conformité anti-fraude, art. 286-I-3° bis du CGI ;
-- docs/reglements.md « Corriger un règlement »).
--
-- Un règlement enregistré (encaissement ou remboursement) ne se modifie plus et ne se supprime
-- plus : ce qui a été reçu reste tel quel. Une erreur se corrige en l'annulant, avec un motif ;
-- il reste en base et ne compte plus nulle part. Un nouveau règlement le remplace s'il y a lieu.
-- Un impayé reste un rejet, qui ne compte plus à partir de sa date.
--   - `nature_rejet` : `impaye` (rejet à `date_rejet`) ou `erreur` (annulation : `date_rejet`
--     est la date du règlement lui-même, il n'a jamais compté) ;
--   - `rejet_enregistre_le` : quand le rejet ou l'annulation a été saisi ;
--   - `remplace_id` : le règlement annulé que celui-ci corrige.
-- Une affectation ne se supprime plus : elle s'annule (`annulee_le`, et quand :
-- `annulation_enregistree_le`). Annulée à sa propre date ou avant, elle n'a jamais été en
-- vigueur : c'est une répartition corrigée.

ALTER TABLE reglements_clients ADD COLUMN nature_rejet TEXT CHECK (nature_rejet IN ('impaye', 'erreur'));
ALTER TABLE reglements_clients ADD COLUMN rejet_enregistre_le TEXT;
ALTER TABLE reglements_clients ADD COLUMN remplace_id INTEGER REFERENCES reglements_clients (id);
ALTER TABLE affectations ADD COLUMN annulation_enregistree_le TEXT;

-- Reprise : les rejets déjà enregistrés sont des impayés.
UPDATE reglements_clients SET nature_rejet = 'impaye', rejet_enregistre_le = modifie_le WHERE date_rejet IS NOT NULL;
UPDATE affectations SET annulation_enregistree_le = annulee_le || 'T00:00:00Z' WHERE annulee_le IS NOT NULL;

-- Un règlement annulé n'est remplacé qu'une fois.
CREATE UNIQUE INDEX reglements_clients_remplace ON reglements_clients (remplace_id) WHERE remplace_id IS NOT NULL;

-- Ce qui a été reçu ne change plus. Seuls changent : la remarque, l'acompte rattaché, la date
-- avant laquelle un chèque ne se remet pas (jusqu'à sa remise), son bordereau, la banque d'un
-- chèque (posée à la remise), le rejet ou l'annulation.
CREATE TRIGGER reglements_clients_fige BEFORE UPDATE ON reglements_clients
WHEN NEW.numero IS NOT OLD.numero OR NEW.sens IS NOT OLD.sens OR NEW.client_id IS NOT OLD.client_id
  OR NEW.date IS NOT OLD.date OR NEW.moyen IS NOT OLD.moyen OR NEW.montant IS NOT OLD.montant
  OR NEW.reference IS NOT OLD.reference OR NEW.tireur IS NOT OLD.tireur
  OR NEW.banque_emettrice IS NOT OLD.banque_emettrice OR NEW.remplace_id IS NOT OLD.remplace_id
  OR NEW.cree_le IS NOT OLD.cree_le
  OR (NEW.banque_id IS NOT OLD.banque_id AND NOT (OLD.moyen = 'cheque' AND OLD.banque_id IS NULL))
BEGIN
    SELECT RAISE(ABORT, 'Un règlement enregistré ne se modifie pas : annulez-le et saisissez-le de nouveau.');
END;

CREATE TRIGGER reglements_clients_conserves BEFORE DELETE ON reglements_clients
BEGIN
    SELECT RAISE(ABORT, 'Un règlement ne se supprime pas : annulez-le.');
END;

-- Un rejet ou une annulation : une seule fois, daté, avec sa nature et son motif.
CREATE TRIGGER reglements_clients_annulation
BEFORE UPDATE OF date_rejet, motif_rejet, nature_rejet, rejet_enregistre_le ON reglements_clients
BEGIN
    SELECT RAISE(ABORT, 'Un règlement rejeté ou annulé le reste.')
     WHERE OLD.date_rejet IS NOT NULL
       AND (NEW.date_rejet IS NOT OLD.date_rejet OR NEW.motif_rejet IS NOT OLD.motif_rejet
            OR NEW.nature_rejet IS NOT OLD.nature_rejet OR NEW.rejet_enregistre_le IS NOT OLD.rejet_enregistre_le);
    SELECT RAISE(ABORT, 'Un rejet ou une annulation a une nature, une date de saisie et un motif.')
     WHERE OLD.date_rejet IS NULL AND NEW.date_rejet IS NOT NULL
       AND (NEW.nature_rejet IS NULL OR NEW.rejet_enregistre_le IS NULL OR trim(coalesce(NEW.motif_rejet, '')) = '');
    SELECT RAISE(ABORT, 'Seul un règlement rejeté ou annulé a une nature et un motif de rejet.')
     WHERE NEW.date_rejet IS NULL
       AND (NEW.nature_rejet IS NOT NULL OR NEW.motif_rejet IS NOT NULL OR NEW.rejet_enregistre_le IS NOT NULL);
    SELECT RAISE(ABORT, 'Un règlement annulé pour erreur ne compte plus dès sa propre date.')
     WHERE NEW.nature_rejet = 'erreur' AND NEW.date_rejet IS NOT OLD.date;
    SELECT RAISE(ABORT, 'Un remboursement ne se rejette pas : il s''annule.')
     WHERE NEW.nature_rejet = 'impaye' AND OLD.sens = 'remboursement';
END;

-- Une affectation s'annule, une seule fois, avec la date de saisie ; elle ne se supprime pas.
CREATE TRIGGER affectations_conservees BEFORE DELETE ON affectations
BEGIN
    SELECT RAISE(ABORT, 'Une affectation ne se supprime pas : elle s''annule.');
END;

CREATE TRIGGER affectations_annulation BEFORE UPDATE OF annulee_le, annulation_enregistree_le ON affectations
BEGIN
    SELECT RAISE(ABORT, 'Une affectation annulée le reste.')
     WHERE OLD.annulee_le IS NOT NULL
       AND (NEW.annulee_le IS NOT OLD.annulee_le OR NEW.annulation_enregistree_le IS NOT OLD.annulation_enregistree_le);
    SELECT RAISE(ABORT, 'L''annulation d''une affectation a une date de saisie.')
     WHERE (NEW.annulee_le IS NULL) <> (NEW.annulation_enregistree_le IS NULL);
END;

CREATE TRIGGER affectations_tva_figees BEFORE UPDATE ON affectations_tva
BEGIN
    SELECT RAISE(ABORT, 'La ventilation de TVA d''une affectation ne se modifie pas.');
END;

CREATE TRIGGER affectations_tva_conservees BEFORE DELETE ON affectations_tva
BEGIN
    SELECT RAISE(ABORT, 'La ventilation de TVA d''une affectation ne se supprime pas.');
END;
