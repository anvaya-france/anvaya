-- 0011 : envoi des documents par email (SMTP) - réglages du serveur, modèles de message,
-- journal des envois. Le mot de passe SMTP n'est jamais dans la base : il est rangé dans le
-- gestionnaire d'identifiants de Windows.

CREATE TABLE parametres_email (
    id                INTEGER PRIMARY KEY CHECK (id = 1),
    serveur           TEXT,
    port              INTEGER NOT NULL DEFAULT 587 CHECK (port BETWEEN 1 AND 65535),
    -- ssl : TLS dès la connexion (465) ; starttls : chiffrement négocié (587) ; aucune : serveur local.
    securite          TEXT    NOT NULL DEFAULT 'starttls' CHECK (securite IN ('ssl', 'starttls', 'aucune')),
    utilisateur       TEXT,
    expediteur_email  TEXT,
    expediteur_nom    TEXT,
    repondre_a        TEXT,
    -- Copie cachée de chaque envoi à l'expéditeur (sa boîte garde une trace).
    copie_a_moi       INTEGER NOT NULL DEFAULT 1 CHECK (copie_a_moi IN (0, 1)),
    signature         TEXT    NOT NULL DEFAULT ''
);
INSERT INTO parametres_email (id) VALUES (1);

-- Modèles de message ; type vide : pour tous les documents. Un modèle par défaut par type.
CREATE TABLE modeles_email (
    id            INTEGER PRIMARY KEY,
    nom           TEXT    NOT NULL,
    type_document TEXT    CHECK (type_document IS NULL
                                 OR type_document IN ('devis', 'commande_client', 'bon_livraison', 'facture', 'avoir')),
    objet         TEXT    NOT NULL,
    corps         TEXT    NOT NULL,
    par_defaut    INTEGER NOT NULL DEFAULT 0 CHECK (par_defaut IN (0, 1)),
    actif         INTEGER NOT NULL DEFAULT 1 CHECK (actif IN (0, 1)),
    ordre         INTEGER NOT NULL DEFAULT 0
);
CREATE UNIQUE INDEX modeles_email_un_defaut ON modeles_email (coalesce(type_document, '')) WHERE par_defaut = 1;

INSERT INTO modeles_email (nom, type_document, objet, corps, par_defaut, ordre) VALUES
    ('Envoi du devis', 'devis', 'Devis {numero} – {entreprise}',
     '{formule}

Veuillez trouver ci-joint notre devis {numero} du {date}, d''un montant de {total_ttc} TTC, valable jusqu''au {validite}.

Pour l''accepter, il suffit de nous le retourner signé avec la mention « Bon pour accord ». Nous restons à votre disposition pour toute question.

{signature}', 1, 1),
    ('Accusé de réception de commande', 'commande_client', 'Votre commande {numero} – {entreprise}',
     '{formule}

Nous vous remercions de votre commande. Vous trouverez ci-joint l''accusé de réception {numero} du {date}, d''un montant de {total_ttc} TTC.

{signature}', 1, 2),
    ('Envoi du bon de livraison', 'bon_livraison', 'Bon de livraison {numero} – {entreprise}',
     '{formule}

Veuillez trouver ci-joint le bon de livraison {numero} du {date}.

{signature}', 1, 3),
    ('Envoi de la facture', 'facture', 'Facture {numero} – {entreprise}',
     '{formule}

Veuillez trouver ci-joint notre facture {numero} du {date}, d''un montant de {net_a_payer}, à régler au plus tard le {echeance}.

Nous vous remercions de votre confiance.

{signature}', 1, 4),
    ('Envoi de l''avoir', 'avoir', 'Avoir {numero} – {entreprise}',
     '{formule}

Veuillez trouver ci-joint notre avoir {numero} du {date}, d''un montant de {total_ttc} TTC.

{signature}', 1, 5);

-- Journal des envois : une ligne par envoi (réussi ou non), jamais modifiée ni supprimée.
-- Pas de clé étrangère : supprimer un devis brouillon n'efface pas la trace de ses envois.
CREATE TABLE envois_email (
    id               INTEGER PRIMARY KEY,
    document_id      INTEGER NOT NULL,
    document_type    TEXT    NOT NULL,
    document_numero  TEXT,
    -- {"a": […], "cc": […], "cci": […]}
    destinataires    TEXT    NOT NULL,
    objet            TEXT    NOT NULL,
    corps            TEXT    NOT NULL,
    piece_jointe     TEXT,
    fichier_sha256   TEXT,
    statut           TEXT    NOT NULL CHECK (statut IN ('envoye', 'echec')),
    erreur           TEXT,
    message_id       TEXT,
    envoye_le        TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
CREATE INDEX envois_email_document ON envois_email (document_id);
CREATE TRIGGER envois_email_maj BEFORE UPDATE ON envois_email
BEGIN
    SELECT RAISE(ABORT, 'Le journal des envois ne se modifie pas.');
END;
CREATE TRIGGER envois_email_suppr BEFORE DELETE ON envois_email
BEGIN
    SELECT RAISE(ABORT, 'Le journal des envois ne se modifie pas.');
END;
