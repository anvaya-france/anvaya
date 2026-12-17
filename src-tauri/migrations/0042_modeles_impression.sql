-- Modèles d'impression : la charte graphique de tous les PDF (couleur, texte de pied, labels)
-- et des modèles nommés de mise en page pour les documents de vente et d'achat.
--
-- Un modèle se choisit par défaut pour un type de document, sur un client ou un fournisseur,
-- ou sur un document. Les factures et avoirs émis gardent leur PDF figé : un modèle ne change
-- que les documents imprimés ensuite.

CREATE TABLE modeles_impression (
    id         INTEGER PRIMARY KEY,
    nom        TEXT    NOT NULL COLLATE NOCASE UNIQUE CHECK (length(trim(nom)) > 0),
    -- Réglages de mise en page (JSON) : un réglage absent prend la valeur du modèle « Standard ».
    reglages   TEXT    NOT NULL DEFAULT '{}' CHECK (json_valid(reglages)),
    archive    INTEGER NOT NULL DEFAULT 0 CHECK (archive IN (0, 1)),
    cree_le    TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    modifie_le TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
-- Le modèle 1 reproduit la mise en page d'origine ; il n'est jamais supprimé ni archivé.
INSERT INTO modeles_impression (id, nom) VALUES (1, 'Standard');

CREATE TABLE charte_impression (
    id         INTEGER PRIMARY KEY CHECK (id = 1),
    couleur    TEXT    NOT NULL DEFAULT '#d97706'
               CHECK (length(couleur) = 7 AND couleur GLOB '#[0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f]'),
    -- Ligne libre au-dessus de la ligne légale du pied de page.
    texte_pied TEXT
);
INSERT INTO charte_impression (id) VALUES (1);

-- Logos de labels et de certifications (RGE, Qualibat…), en bas de chaque page.
CREATE TABLE charte_labels (
    id      INTEGER PRIMARY KEY,
    ordre   INTEGER NOT NULL,
    nom     TEXT    NOT NULL,
    contenu BLOB    NOT NULL,
    type    TEXT    NOT NULL CHECK (type IN ('image/png', 'image/jpeg', 'image/webp'))
);

CREATE TABLE modeles_impression_defauts (
    type_document TEXT    PRIMARY KEY CHECK (type_document IN (
                      'devis', 'commande_client', 'bon_livraison', 'facture', 'avoir',
                      'demande_prix', 'commande_fournisseur', 'bon_reception')),
    modele_id     INTEGER NOT NULL REFERENCES modeles_impression (id) ON DELETE CASCADE
);

-- Sur un document : pas de mise à NULL automatique (elle modifierait une facture émise, ce
-- que son déclencheur refuse) ; un modèle utilisé par un document s'archive, il ne se supprime pas.
ALTER TABLE documents_vente ADD COLUMN modele_impression_id INTEGER REFERENCES modeles_impression (id);
ALTER TABLE documents_achat ADD COLUMN modele_impression_id INTEGER REFERENCES modeles_impression (id);
ALTER TABLE clients ADD COLUMN modele_impression_id INTEGER REFERENCES modeles_impression (id) ON DELETE SET NULL;
ALTER TABLE fournisseurs ADD COLUMN modele_impression_id INTEGER REFERENCES modeles_impression (id) ON DELETE SET NULL;
