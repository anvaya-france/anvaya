-- 0009 : impression - fichiers PDF produits (archive et historique des versions), adresses
-- structurées sur les documents (facture électronique), options d'impression.

-- Fichiers produits pour un document de vente.
--   emission       : PDF d'une facture ou d'un avoir, produit à l'émission ; il ne change plus jamais.
--   reconstitution : PDF d'un document émis avant l'impression (produit une seule fois, ensuite servi tel quel).
--   finalisation   : PDF d'un devis à sa finalisation.
--   envoi / export : PDF envoyé par email ou enregistré par l'utilisateur.
-- Une même version (même empreinte) n'est stockée qu'une fois par document.
CREATE TABLE documents_fichiers (
    id           INTEGER PRIMARY KEY,
    document_id  INTEGER NOT NULL REFERENCES documents_vente (id) ON DELETE CASCADE,
    version      INTEGER NOT NULL CHECK (version >= 1),
    origine      TEXT    NOT NULL CHECK (origine IN ('emission', 'reconstitution', 'finalisation', 'envoi', 'export')),
    nom_fichier  TEXT    NOT NULL,
    sha256       TEXT    NOT NULL CHECK (length(sha256) = 64),
    taille       INTEGER NOT NULL CHECK (taille > 0),
    contenu      BLOB    NOT NULL,
    facturx      INTEGER NOT NULL DEFAULT 0 CHECK (facturx IN (0, 1)),
    -- Version des modèles d'impression qui ont produit le fichier.
    modele       TEXT    NOT NULL,
    cree_le      TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    UNIQUE (document_id, version),
    UNIQUE (document_id, sha256)
);
CREATE INDEX documents_fichiers_document ON documents_fichiers (document_id);

-- Un fichier stocké ne change jamais.
CREATE TRIGGER documents_fichiers_maj BEFORE UPDATE ON documents_fichiers
BEGIN
    SELECT RAISE(ABORT, 'Un fichier archivé ne peut pas être modifié.');
END;
-- Les fichiers d'une facture ou d'un avoir émis sont conservés.
CREATE TRIGGER documents_fichiers_suppr BEFORE DELETE ON documents_fichiers
WHEN (SELECT etat FROM documents_vente WHERE id = OLD.document_id) = 'emis'
BEGIN
    SELECT RAISE(ABORT, 'Le PDF d''un document émis est conservé : il ne peut pas être supprimé.');
END;
-- Après l'émission, plus aucun fichier ne s'ajoute, sauf la reconstitution unique d'un document
-- émis avant l'impression.
CREATE TRIGGER documents_fichiers_emis_ajout BEFORE INSERT ON documents_fichiers
WHEN (SELECT etat FROM documents_vente WHERE id = NEW.document_id) = 'emis'
 AND (NEW.origine <> 'reconstitution'
      OR EXISTS (SELECT 1 FROM documents_fichiers WHERE document_id = NEW.document_id))
BEGIN
    SELECT RAISE(ABORT, 'Le PDF d''un document émis ne change plus.');
END;
-- Le PDF d'émission n'existe que pour une facture ou un avoir, une seule fois.
CREATE TRIGGER documents_fichiers_emission_ajout BEFORE INSERT ON documents_fichiers
WHEN NEW.origine = 'emission'
 AND ((SELECT type FROM documents_vente WHERE id = NEW.document_id) NOT IN ('facture', 'avoir')
      OR EXISTS (SELECT 1 FROM documents_fichiers WHERE document_id = NEW.document_id AND origine = 'emission'))
BEGIN
    SELECT RAISE(ABORT, 'Seule une facture ou un avoir a un PDF d''émission, produit une seule fois.');
END;
-- Une facture ou un avoir ne s'émet qu'avec son PDF.
CREATE TRIGGER documents_vente_emission_pdf BEFORE UPDATE OF etat ON documents_vente
WHEN OLD.etat = 'brouillon' AND NEW.etat = 'emis'
 AND NOT EXISTS (SELECT 1 FROM documents_fichiers WHERE document_id = NEW.id AND origine = 'emission')
BEGIN
    SELECT RAISE(ABORT, 'Une facture ne s''émet qu''avec son PDF.');
END;

-- Adresses du document en détail (destinataire, lignes, code postal, ville, pays), en JSON,
-- à côté du texte affiché : la facture électronique demande une adresse structurée.
ALTER TABLE documents_vente ADD COLUMN adresse_facturation_detail TEXT;
ALTER TABLE documents_vente ADD COLUMN adresse_chantier_detail TEXT;

-- Options d'impression : conditions générales de vente jointes, RIB sur les factures.
ALTER TABLE parametres_documents ADD COLUMN cgv_devis INTEGER NOT NULL DEFAULT 1 CHECK (cgv_devis IN (0, 1));
ALTER TABLE parametres_documents ADD COLUMN cgv_commande INTEGER NOT NULL DEFAULT 0 CHECK (cgv_commande IN (0, 1));
ALTER TABLE parametres_documents ADD COLUMN cgv_facture INTEGER NOT NULL DEFAULT 0 CHECK (cgv_facture IN (0, 1));
ALTER TABLE parametres_documents ADD COLUMN rib_sur_factures INTEGER NOT NULL DEFAULT 1 CHECK (rib_sur_factures IN (0, 1));
