-- 0029 : factures et avoirs fournisseurs (phase 7C, docs/achats.md).
--
-- La facture d'un fournisseur se saisit dans documents_achat (type facture_fournisseur ou
-- avoir_fournisseur) : avec des lignes reprises des réceptions ou d'une commande, ou en saisie
-- rapide (une ligne par compte et taux, champ montant). « Enregistrer » lui donne notre numéro
-- (FF…, AF…), fige le compte d'achat de chaque ligne et la verrouille.

-- Le numéro et les dates du fournisseur ; la date du document (colonne date) est celle de sa facture.
ALTER TABLE documents_achat ADD COLUMN numero_fournisseur TEXT;   -- n° de la facture ou de l'avoir chez le fournisseur
ALTER TABLE documents_achat ADD COLUMN date_reception     TEXT;   -- reçue le
ALTER TABLE documents_achat ADD COLUMN date_echeance      TEXT;   -- à payer le (conditions du fournisseur, modifiable)
ALTER TABLE documents_achat ADD COLUMN enregistre_le      TEXT;

-- Doublons (règle DGFiP G1.42) : un fournisseur ne donne pas deux fois le même numéro la même
-- année. Le contrôle en Rust compare aussi le SIREN, pour deux fiches d'un même fournisseur.
CREATE UNIQUE INDEX documents_achat_numero_fournisseur
    ON documents_achat (type, fournisseur_id, upper(trim(numero_fournisseur)), substr(date, 1, 4))
    WHERE numero_fournisseur IS NOT NULL;

-- Une facture ou un avoir enregistré a notre numéro, celui du fournisseur et son échéance.
CREATE TRIGGER documents_achat_enregistre_complet BEFORE UPDATE OF etat ON documents_achat
WHEN NEW.type IN ('facture_fournisseur', 'avoir_fournisseur') AND NEW.etat = 'enregistree'
     AND (NEW.numero IS NULL OR NEW.numero_fournisseur IS NULL OR NEW.date_echeance IS NULL)
BEGIN
    SELECT RAISE(ABORT, 'Une facture fournisseur enregistrée a son numéro, celui du fournisseur et son échéance.');
END;

-- La facture du fournisseur jointe à un brouillon jamais enregistré peut s'en aller avec lui
-- (brouillon saisi en double) ; tout autre fichier reste.
DROP TRIGGER documents_achat_fichiers_suppr;
CREATE TRIGGER documents_achat_fichiers_suppr BEFORE DELETE ON documents_achat_fichiers
WHEN OLD.origine <> 'piece_fournisseur'
     OR NOT EXISTS (SELECT 1 FROM documents_achat d
                     WHERE d.id = OLD.document_id AND d.etat = 'brouillon' AND d.numero IS NULL
                       AND d.type IN ('facture_fournisseur', 'avoir_fournisseur'))
BEGIN
    SELECT RAISE(ABORT, 'Un fichier de document d''achat ne se supprime pas.');
END;

-- Écart de prix d'achat (centièmes de %) au-delà duquel une facture propose de mettre à jour le
-- prix du fournisseur ; 0 : toute différence.
ALTER TABLE parametres_documents ADD COLUMN tolerance_prix_achat INTEGER NOT NULL DEFAULT 0
    CHECK (tolerance_prix_achat BETWEEN 0 AND 10000);
