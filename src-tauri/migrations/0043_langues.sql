-- Langue des documents : un client ou un fournisseur reçoit ses devis, factures, relances et
-- e-mails dans sa langue (français, anglais britannique, espagnol d'Espagne). Les règles
-- restent françaises : seule la langue change.
--
-- La langue d'un document est copiée depuis le client ou le fournisseur à sa création, comme
-- l'adresse de facturation, et se fige avec lui : `documents_vente_emis_maj` refuse toute
-- modification d'un document émis, colonne ajoutée comprise.

ALTER TABLE clients ADD COLUMN langue TEXT NOT NULL DEFAULT 'fr' CHECK (langue IN ('fr', 'en-GB', 'es-ES'));
ALTER TABLE fournisseurs ADD COLUMN langue TEXT NOT NULL DEFAULT 'fr' CHECK (langue IN ('fr', 'en-GB', 'es-ES'));
ALTER TABLE documents_vente ADD COLUMN langue TEXT NOT NULL DEFAULT 'fr' CHECK (langue IN ('fr', 'en-GB', 'es-ES'));
ALTER TABLE documents_achat ADD COLUMN langue TEXT NOT NULL DEFAULT 'fr' CHECK (langue IN ('fr', 'en-GB', 'es-ES'));
ALTER TABLE relances ADD COLUMN langue TEXT NOT NULL DEFAULT 'fr' CHECK (langue IN ('fr', 'en-GB', 'es-ES'));

-- Une relance faite ne se modifie pas : sa langue rejoint les colonnes figées.
DROP TRIGGER relances_figees;
CREATE TRIGGER relances_figees BEFORE UPDATE OF numero, client_id, niveau, date, canal, destinataire, objet, corps, note,
                                               total_du, penalites, indemnites, taux_penalites, date_limite, donnees,
                                               langue ON relances
BEGIN
    SELECT RAISE(ABORT, 'Une relance faite ne se modifie pas.');
END;

-- Textes configurables (modèles d'e-mail, lettres de relance, mentions…) dans une autre langue
-- que le français, qui reste dans la colonne d'origine. Pour un paramètre unique
-- (`parametres_documents`, `parametres_relances`, `charte_impression`), `ligne_id` vaut 1.
-- Sans traduction, le document reprend le texte français.
CREATE TABLE textes_traduits (
    table_nom TEXT    NOT NULL,
    ligne_id  INTEGER NOT NULL,
    champ     TEXT    NOT NULL,
    langue    TEXT    NOT NULL CHECK (langue IN ('en-GB', 'es-ES')),
    texte     TEXT    NOT NULL,
    PRIMARY KEY (table_nom, ligne_id, champ, langue)
);
