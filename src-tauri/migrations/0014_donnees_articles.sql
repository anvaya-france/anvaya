-- 0014 : données d'articles (étape C4a du catalogue v2).
--
-- Extension du schéma fusionné (décision de l'utilisateur) : barème d'éco-contribution partagé
-- (Structure › Barème éco-contribution). Un article choisit, par filière, une ligne du barème, ou
-- indique son propre montant ou une formule ; changer le barème change tous les articles qui
-- l'utilisent.
--
-- `articles_eco_contributions` et `medias` sont recréées sans copie : vides, rien ne les
-- alimentait encore (comme les barèmes en 0013). Les clés qui désignent `medias`
-- (articles_medias, familles_articles.image_id, questions_reponses.media_id) gardent le nom.

CREATE TABLE eco_contributions (
    id           INTEGER PRIMARY KEY,
    catalogue_id INTEGER NOT NULL REFERENCES catalogues (id),
    filiere      TEXT    NOT NULL CHECK (filiere GLOB '[a-z]*' AND filiere NOT GLOB '*[^a-z0-9_]*'),
    code         TEXT    NOT NULL COLLATE NOCASE CHECK (length(trim(code)) > 0),   -- code de l'éco-organisme
    libelle      TEXT    NOT NULL CHECK (length(trim(libelle)) > 0),
    montant      INTEGER NOT NULL CHECK (montant >= 0),                            -- 1/10 000 € HT par unité
    actif        INTEGER NOT NULL DEFAULT 1 CHECK (actif IN (0, 1)),
    ordre        INTEGER NOT NULL DEFAULT 0
);
CREATE UNIQUE INDEX eco_contributions_code ON eco_contributions (catalogue_id, filiere, code);
-- Clé (filière, ligne) : un article ne choisit qu'une ligne de la filière qu'il indique.
CREATE UNIQUE INDEX eco_contributions_filiere ON eco_contributions (filiere, id);

DROP TABLE articles_eco_contributions;
CREATE TABLE articles_eco_contributions (
    article_id          INTEGER NOT NULL REFERENCES articles (id) ON DELETE CASCADE,
    filiere             TEXT    NOT NULL CHECK (filiere GLOB '[a-z]*' AND filiere NOT GLOB '*[^a-z0-9_]*'),
    eco_contribution_id INTEGER,
    montant             INTEGER CHECK (montant IS NULL OR montant >= 0),   -- 1/10 000 € HT par unité de vente
    expression_montant  TEXT,                                              -- € par unité (unités courantes)
    PRIMARY KEY (article_id, filiere),
    FOREIGN KEY (filiere, eco_contribution_id) REFERENCES eco_contributions (filiere, id),
    CHECK ((eco_contribution_id IS NOT NULL) + (montant IS NOT NULL) + (expression_montant IS NOT NULL) = 1)
);
CREATE INDEX articles_eco_contributions_bareme ON articles_eco_contributions (eco_contribution_id)
    WHERE eco_contribution_id IS NOT NULL;

DROP TABLE medias;
CREATE TABLE medias (
    id               INTEGER PRIMARY KEY,
    catalogue_id     INTEGER NOT NULL REFERENCES catalogues (id),
    code             TEXT    NOT NULL COLLATE NOCASE CHECK (length(trim(code)) > 0),
    type             TEXT    NOT NULL
                     CHECK (type IN ('image', 'video', 'document', 'audio', 'modele_3d', 'cao', 'archive', 'autre')),
    nom_fichier      TEXT    NOT NULL CHECK (length(trim(nom_fichier)) > 0),
    type_mime        TEXT    NOT NULL,
    chemin           TEXT,                 -- adresse web (http, https) ; vide : contenu embarqué
    texte_alternatif TEXT,
    taille           INTEGER NOT NULL DEFAULT 0 CHECK (taille >= 0),   -- octets
    sha256           TEXT    CHECK (sha256 IS NULL OR length(sha256) = 64),
    cree_le          TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    contenu          BLOB,                 -- dernière colonne, comme dans documents_fichiers
    CHECK ((chemin IS NULL) <> (contenu IS NULL)),
    CHECK ((contenu IS NULL) = (sha256 IS NULL))
);
CREATE UNIQUE INDEX medias_code ON medias (catalogue_id, code);
CREATE UNIQUE INDEX medias_empreinte ON medias (catalogue_id, sha256) WHERE sha256 IS NOT NULL;
