-- 0028 : documents d'achat (phase 7, docs/achats.md) - demandes de prix, commandes fournisseurs,
-- puis bons de réception (7B), factures et avoirs fournisseurs (7C).
--
-- Une seule paire de tables pour les cinq types, comme les ventes : transformer un document en
-- un autre (demande de prix → commande → réception → facture) copie ses lignes, en gardant la
-- ligne d'origine (ligne_source_id) et la ligne suivie (ligne_pilote_id : la ligne de commande
-- dont on calcule le reste à recevoir ou à facturer). Une commande passée pour un devis ou une
-- commande client garde ce document (document_vente_id) et, ligne à ligne, la ligne commandée
-- (ligne_vente_id).

CREATE TABLE documents_achat (
    id                     INTEGER PRIMARY KEY,
    type                   TEXT    NOT NULL
                           CHECK (type IN ('demande_prix', 'commande_fournisseur', 'bon_reception', 'facture_fournisseur', 'avoir_fournisseur')),
    -- Attribué à la création (demande de prix, commande, réception) ou à l'enregistrement (facture, avoir).
    numero                 TEXT,
    date                   TEXT    NOT NULL,
    etat                   TEXT    NOT NULL,
    fournisseur_id         INTEGER NOT NULL REFERENCES fournisseurs (id),

    -- Fournisseur tel qu'il était à la création du document.
    fournisseur_code       TEXT    NOT NULL,
    fournisseur_nom        TEXT    NOT NULL,
    fournisseur_siret      TEXT,
    fournisseur_tva        TEXT,
    fournisseur_adresse    TEXT,             -- texte multi-lignes
    fournisseur_pays       TEXT,
    notre_numero_client    TEXT,             -- notre numéro de client chez le fournisseur
    contact_id             INTEGER,          -- simple repère, pas une clé étrangère
    contact                TEXT,

    -- En-tête
    objet                  TEXT,
    reference_fournisseur  TEXT,             -- n° du devis ou du document du fournisseur
    date_livraison         TEXT,             -- souhaitée (demande de prix, commande)
    lieu_livraison         TEXT    NOT NULL DEFAULT 'entreprise' CHECK (lieu_livraison IN ('entreprise', 'chantier', 'autre')),
    adresse_livraison      TEXT,
    categorie_comptable_id INTEGER REFERENCES categories_comptables (id),
    condition_paiement_id  INTEGER REFERENCES conditions_paiement (id),
    condition_paiement     TEXT,             -- libellé figé
    document_vente_id      INTEGER REFERENCES documents_vente (id) ON DELETE SET NULL,   -- devis ou commande client d'origine
    motif                  TEXT,             -- refus, clôture ou annulation

    -- Textes
    introduction           TEXT,
    notes                  TEXT,             -- imprimées en pied
    notes_internes         TEXT,

    -- Totaux, en centimes (recalculés à chaque enregistrement par commun::calcul).
    total_ht               INTEGER NOT NULL DEFAULT 0,
    total_tva              INTEGER NOT NULL DEFAULT 0,
    total_ttc              INTEGER NOT NULL DEFAULT 0,

    envoye_le              TEXT,
    cree_le                TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    modifie_le             TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),

    CHECK (
        (type = 'demande_prix' AND etat IN ('brouillon', 'envoyee', 'acceptee', 'refusee'))
        OR (type = 'commande_fournisseur' AND etat IN ('brouillon', 'envoyee', 'cloturee', 'annulee'))
        OR (type = 'bon_reception' AND etat IN ('brouillon', 'valide'))
        OR (type IN ('facture_fournisseur', 'avoir_fournisseur') AND etat IN ('brouillon', 'enregistree'))
    ),
    CHECK (numero IS NOT NULL OR (type IN ('facture_fournisseur', 'avoir_fournisseur') AND etat = 'brouillon'))
);
CREATE UNIQUE INDEX documents_achat_numero ON documents_achat (type, numero) WHERE numero IS NOT NULL;
CREATE INDEX documents_achat_fournisseur ON documents_achat (fournisseur_id);
CREATE INDEX documents_achat_type_date ON documents_achat (type, date);
CREATE INDEX documents_achat_vente ON documents_achat (document_vente_id) WHERE document_vente_id IS NOT NULL;

CREATE TABLE documents_achat_lignes (
    id              INTEGER PRIMARY KEY,
    document_id     INTEGER NOT NULL REFERENCES documents_achat (id) ON DELETE CASCADE,
    ordre           INTEGER NOT NULL,
    type            TEXT    NOT NULL CHECK (type IN ('article', 'libre', 'titre', 'sous_total', 'texte')),
    article_id      INTEGER REFERENCES articles (id),
    code            TEXT,                -- référence du fournisseur
    designation     TEXT    NOT NULL DEFAULT '',
    description     TEXT,
    unite           TEXT,
    nature          TEXT,                -- nature de l'article
    quantite        INTEGER NOT NULL DEFAULT 0,     -- millièmes
    prix_unitaire   INTEGER NOT NULL DEFAULT 0,     -- 1/10 000 € HT, prix d'achat brut
    remise          INTEGER NOT NULL DEFAULT 0 CHECK (remise BETWEEN 0 AND 10000),
    taux_tva_id     INTEGER REFERENCES taux_tva (id),
    taux_tva        INTEGER NOT NULL DEFAULT 0 CHECK (taux_tva BETWEEN 0 AND 10000),
    montant         INTEGER,                        -- HT imposé, centimes (saisie rapide d'une facture)
    total_ht        INTEGER,                        -- centimes ; vide pour un titre ou un texte
    compte_achat    TEXT    REFERENCES comptes (numero),
    ligne_source_id INTEGER REFERENCES documents_achat_lignes (id),
    ligne_pilote_id INTEGER REFERENCES documents_achat_lignes (id),
    ligne_vente_id  INTEGER REFERENCES documents_vente_lignes (id) ON DELETE SET NULL,
    CHECK (type <> 'article' OR article_id IS NOT NULL)
);
CREATE INDEX documents_achat_lignes_document ON documents_achat_lignes (document_id, ordre);
CREATE INDEX documents_achat_lignes_pilote ON documents_achat_lignes (ligne_pilote_id) WHERE ligne_pilote_id IS NOT NULL;
CREATE INDEX documents_achat_lignes_vente ON documents_achat_lignes (ligne_vente_id) WHERE ligne_vente_id IS NOT NULL;
CREATE INDEX documents_achat_lignes_article ON documents_achat_lignes (article_id) WHERE article_id IS NOT NULL;

-- Récapitulatif de TVA (TVA déductible) de chaque document.
CREATE TABLE documents_achat_tva (
    document_id INTEGER NOT NULL REFERENCES documents_achat (id) ON DELETE CASCADE,
    ordre       INTEGER NOT NULL,
    taux_tva_id INTEGER REFERENCES taux_tva (id),
    taux_tva    INTEGER NOT NULL,
    base_ht     INTEGER NOT NULL,
    tva         INTEGER NOT NULL,
    PRIMARY KEY (document_id, ordre)
);

-- Fichiers d'un document d'achat : PDF envoyé au fournisseur, facture du fournisseur jointe (7C),
-- original et rendu lisible d'une facture reçue par la plateforme (7E). Ils ne changent plus.
CREATE TABLE documents_achat_fichiers (
    id          INTEGER PRIMARY KEY,
    document_id INTEGER NOT NULL REFERENCES documents_achat (id),
    version     INTEGER NOT NULL CHECK (version >= 1),
    origine     TEXT    NOT NULL CHECK (origine IN ('envoi', 'piece_fournisseur', 'original_pdp', 'lisible_pdp')),
    nom_fichier TEXT    NOT NULL,
    mime        TEXT    NOT NULL,
    sha256      TEXT    NOT NULL CHECK (length(sha256) = 64),
    taille      INTEGER NOT NULL,
    contenu     BLOB    NOT NULL,
    cree_le     TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    UNIQUE (document_id, version)
);

CREATE TRIGGER documents_achat_fichiers_maj BEFORE UPDATE ON documents_achat_fichiers
BEGIN
    SELECT RAISE(ABORT, 'Un fichier de document d''achat ne se modifie pas.');
END;

CREATE TRIGGER documents_achat_fichiers_suppr BEFORE DELETE ON documents_achat_fichiers
BEGIN
    SELECT RAISE(ABORT, 'Un fichier de document d''achat ne se supprime pas.');
END;

-- Un document qui a des fichiers (envoyé au fournisseur…) ne se supprime pas.
CREATE TRIGGER documents_achat_avec_fichiers_suppr BEFORE DELETE ON documents_achat
WHEN EXISTS (SELECT 1 FROM documents_achat_fichiers f WHERE f.document_id = OLD.id)
BEGIN
    SELECT RAISE(ABORT, 'Ce document a été envoyé au fournisseur : il ne se supprime pas.');
END;

INSERT INTO sequences (cle, format, remise_a_zero) VALUES ('avoir_fournisseur', 'AF{AAAA}-{N:5}', 'annuelle');

-- Modèles d'email : les demandes de prix et les commandes fournisseurs s'envoient aussi.
CREATE TABLE modeles_email_nouveau (
    id            INTEGER PRIMARY KEY,
    nom           TEXT    NOT NULL,
    type_document TEXT    CHECK (type_document IS NULL
                                 OR type_document IN ('devis', 'commande_client', 'bon_livraison', 'facture', 'avoir',
                                                      'demande_prix', 'commande_fournisseur')),
    objet         TEXT    NOT NULL,
    corps         TEXT    NOT NULL,
    par_defaut    INTEGER NOT NULL DEFAULT 0 CHECK (par_defaut IN (0, 1)),
    actif         INTEGER NOT NULL DEFAULT 1 CHECK (actif IN (0, 1)),
    ordre         INTEGER NOT NULL DEFAULT 0
);
INSERT INTO modeles_email_nouveau (id, nom, type_document, objet, corps, par_defaut, actif, ordre)
SELECT id, nom, type_document, objet, corps, par_defaut, actif, ordre FROM modeles_email;
DROP TABLE modeles_email;
ALTER TABLE modeles_email_nouveau RENAME TO modeles_email;
CREATE UNIQUE INDEX modeles_email_un_defaut ON modeles_email (coalesce(type_document, '')) WHERE par_defaut = 1;

INSERT INTO modeles_email (nom, type_document, objet, corps, par_defaut, ordre) VALUES
    ('Demande de prix', 'demande_prix', 'Demande de prix {numero} – {entreprise}',
     '{formule}

Pourriez-vous nous indiquer vos meilleurs prix et délais pour les articles de la demande {numero} ci-jointe ?

{signature}', 1, (SELECT coalesce(max(ordre), 0) + 1 FROM modeles_email)),
    ('Commande fournisseur', 'commande_fournisseur', 'Commande {numero} – {entreprise}',
     '{formule}

Veuillez trouver ci-jointe notre commande {numero} du {date}, d''un montant de {total_ht} HT. Merci de nous confirmer sa bonne réception et la date de livraison.

{signature}', 1, (SELECT coalesce(max(ordre), 0) + 2 FROM modeles_email));
