-- 0051 : société d'essai (conformité anti-fraude, « mode école » du BOI-TVA-DECLA-30-10-30
-- § 150 ; docs/conformite.md « Société d'essai »).
--
-- Une société d'essai sert à se former : ses enregistrements scellés portent la marque d'essai,
-- et rien ne part vers la plateforme de facturation électronique. Le choix est définitif : une
-- société d'essai le reste, et une société qui a déjà des ventes ou des règlements scellés ne
-- devient pas une société d'essai.

ALTER TABLE societe ADD COLUMN essai INTEGER NOT NULL DEFAULT 0 CHECK (essai IN (0, 1));

CREATE TRIGGER societe_essai BEFORE UPDATE OF essai ON societe
BEGIN
    SELECT RAISE(ABORT, 'Une société d''essai le reste.')
     WHERE OLD.essai = 1 AND NEW.essai = 0;
    SELECT RAISE(ABORT, 'Cette société a déjà des ventes ou des règlements scellés : elle ne devient pas une société d''essai.')
     WHERE OLD.essai = 0 AND NEW.essai = 1
       AND EXISTS (SELECT 1 FROM journal_scelle
                    WHERE type IN ('facture', 'avoir', 'encaissement', 'remboursement',
                                   'reprise_facture', 'reprise_avoir', 'reprise_encaissement', 'reprise_remboursement'));
END;
