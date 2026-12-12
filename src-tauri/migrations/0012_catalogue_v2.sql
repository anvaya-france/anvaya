-- 0012 : catalogue v2 (étape C1) — structure du schéma fusionné openbd_fusion.dbml.
--
-- Catalogues (le catalogue propre « Mes articles » et, plus tard, des catalogues
-- fournisseurs), articles avec statut, type (simple / composé), pas de quantité et délai,
-- composants conditionnels, propriétés, références, médias, éco-contribution,
-- associations, barèmes et grilles de prix, remises fournisseurs, règles, variables et
-- configurateur. Les tables nouvelles sont vides : chaque étape (C2 à C7) les utilise.
--
-- Unités (celles d'anvaya) : prix unitaires en 1/10 000 € HT ; quantités et
-- coefficients en millièmes ; pourcentages (remise, perte) en centièmes de % (10000 =
-- 100 %). Les expressions (formules, conditions) s'écrivent en unités courantes :
-- quantité 2,5 ; prix 12,50 (€) ; 10 pour 10 % ; dimensions telles que saisies (mm).
--
-- Reconstructions (familles, articles, composants) selon la procédure de SQLite :
-- nouvelle table, copie, suppression, renommage ; les ids sont conservés, donc les clés
-- des autres tables (lignes de documents, prix particuliers, remises…) restent valides.
-- Aucun prix ne change : la conversion des prix particuliers sans liste de prix en
-- barèmes viendra avec le moteur de barèmes (étape C3).

-- ---------------------------------------------------------------------------
-- Catalogues : un seul catalogue propre ; un catalogue fournisseur est rattaché à un
-- fournisseur (importé, en lecture seule — étape C5).
-- ---------------------------------------------------------------------------
CREATE TABLE catalogues (
    id             INTEGER PRIMARY KEY,
    code           TEXT    NOT NULL COLLATE NOCASE UNIQUE CHECK (length(trim(code)) > 0),
    nom            TEXT    NOT NULL CHECK (length(trim(nom)) > 0),
    type           TEXT    NOT NULL CHECK (type IN ('propre', 'fournisseur')),
    fournisseur_id INTEGER REFERENCES fournisseurs (id),
    actif          INTEGER NOT NULL DEFAULT 1 CHECK (actif IN (0, 1)),
    cree_le        TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    modifie_le     TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    CHECK ((type = 'fournisseur') = (fournisseur_id IS NOT NULL))
);
CREATE UNIQUE INDEX catalogues_un_seul_propre ON catalogues (type) WHERE type = 'propre';
CREATE INDEX catalogues_fournisseur ON catalogues (fournisseur_id);

INSERT INTO catalogues (code, nom, type) VALUES ('MES_ARTICLES', 'Mes articles', 'propre');

-- Médias d'un catalogue (images, fiches techniques…) : contenu embarqué ou chemin.
CREATE TABLE medias (
    id               INTEGER PRIMARY KEY,
    catalogue_id     INTEGER NOT NULL REFERENCES catalogues (id),
    code             TEXT    NOT NULL COLLATE NOCASE CHECK (length(trim(code)) > 0),
    type             TEXT    NOT NULL
                     CHECK (type IN ('image', 'video', 'document', 'audio', 'modele_3d', 'cao', 'archive', 'autre')),
    nom_fichier      TEXT    NOT NULL,
    type_mime        TEXT    NOT NULL,
    chemin           TEXT,             -- URL ou chemin du fichier
    texte_alternatif TEXT,
    contenu          BLOB,             -- dernière colonne, comme dans documents_fichiers
    CHECK (chemin IS NOT NULL OR contenu IS NOT NULL)
);
CREATE UNIQUE INDEX medias_code ON medias (catalogue_id, code);

-- Modèle de configuration d'un produit (étapes, questions, sous-produits — étape C6).
-- texte_devis : désignation de ligne avec des {expressions} ; vide = texte par défaut.
CREATE TABLE modeles_configuration (
    id           INTEGER PRIMARY KEY,
    catalogue_id INTEGER NOT NULL REFERENCES catalogues (id),
    code         TEXT    NOT NULL COLLATE NOCASE CHECK (length(trim(code)) > 0),
    nom          TEXT    NOT NULL CHECK (length(trim(nom)) > 0),
    texte_devis  TEXT,
    actif        INTEGER NOT NULL DEFAULT 1 CHECK (actif IN (0, 1))
);
CREATE UNIQUE INDEX modeles_configuration_code ON modeles_configuration (catalogue_id, code);

-- ---------------------------------------------------------------------------
-- Familles d'articles (reconstruction) : un catalogue, un code, le mode de prix, la
-- famille liée (famille d'un catalogue fournisseur rattachée à une famille du catalogue
-- propre, dont elle reprend comptes, TVA, mode et coefficient — étape C5) et une image.
-- ---------------------------------------------------------------------------
CREATE TABLE familles_articles_nouveau (
    id              INTEGER PRIMARY KEY,
    catalogue_id    INTEGER NOT NULL REFERENCES catalogues (id),
    parent_id       INTEGER REFERENCES familles_articles (id),
    code            TEXT    NOT NULL COLLATE NOCASE CHECK (length(trim(code)) > 0),
    nom             TEXT    NOT NULL CHECK (length(trim(nom)) > 0),
    compte_vente    TEXT    REFERENCES comptes (numero),
    compte_achat    TEXT    REFERENCES comptes (numero),
    taux_tva_id     INTEGER REFERENCES taux_tva (id),
    mode_prix       TEXT    CHECK (mode_prix IS NULL OR mode_prix IN ('fixe', 'coefficient')),
    coefficient     INTEGER CHECK (coefficient IS NULL OR coefficient > 0),
    famille_liee_id INTEGER REFERENCES familles_articles (id),
    image_id        INTEGER REFERENCES medias (id),
    actif           INTEGER NOT NULL DEFAULT 1 CHECK (actif IN (0, 1)),
    ordre           INTEGER NOT NULL DEFAULT 0,
    CHECK (parent_id IS NULL OR parent_id <> id),
    CHECK (famille_liee_id IS NULL OR famille_liee_id <> id)
);
INSERT INTO familles_articles_nouveau
       (id, catalogue_id, parent_id, code, nom, compte_vente, compte_achat, taux_tva_id, mode_prix, coefficient,
        famille_liee_id, image_id, actif, ordre)
SELECT id, (SELECT id FROM catalogues WHERE type = 'propre'), parent_id, 'FAM' || id, nom, compte_vente, compte_achat,
       taux_tva_id, NULL, coefficient, NULL, NULL, actif, ordre
  FROM familles_articles;
DROP TABLE familles_articles;
ALTER TABLE familles_articles_nouveau RENAME TO familles_articles;
-- Un nom par niveau et par catalogue (les familles racines ont parent_id vide).
CREATE UNIQUE INDEX familles_articles_nom ON familles_articles (catalogue_id, coalesce(parent_id, 0), nom COLLATE NOCASE);
CREATE UNIQUE INDEX familles_articles_code ON familles_articles (catalogue_id, code);
CREATE INDEX familles_articles_parent ON familles_articles (parent_id);
CREATE INDEX familles_articles_liee ON familles_articles (famille_liee_id) WHERE famille_liee_id IS NOT NULL;

-- ---------------------------------------------------------------------------
-- Articles (reconstruction). Le code est unique par catalogue. type dit si l'article a
-- des composants ; modele_configuration_id s'il est configurable : les deux sont
-- indépendants. Un article composé n'a pas de prix d'achat : son coût est la somme de
-- ses composants. taux_tva_id et mode_prix vides = ceux de la famille (étape C3).
-- ---------------------------------------------------------------------------
CREATE TABLE articles_nouveau (
    id                      INTEGER PRIMARY KEY,
    catalogue_id            INTEGER NOT NULL REFERENCES catalogues (id),
    code                    TEXT    NOT NULL COLLATE NOCASE CHECK (length(trim(code)) > 0),
    designation             TEXT    NOT NULL CHECK (length(trim(designation)) > 0),
    description_courte      TEXT,
    description             TEXT,
    nature                  TEXT    NOT NULL
                            CHECK (nature IN ('fourniture', 'produit', 'main_oeuvre', 'prestation', 'sous_traitance', 'ouvrage')),
    type                    TEXT    NOT NULL DEFAULT 'simple' CHECK (type IN ('simple', 'compose')),
    famille_id              INTEGER REFERENCES familles_articles (id),
    unite_id                INTEGER NOT NULL REFERENCES unites (id),
    pas_quantite            INTEGER NOT NULL DEFAULT 1000 CHECK (pas_quantite > 0),   -- millièmes
    taux_tva_id             INTEGER REFERENCES taux_tva (id),
    prix_achat              INTEGER CHECK (prix_achat IS NULL OR prix_achat >= 0),
    mode_prix               TEXT    CHECK (mode_prix IS NULL OR mode_prix IN ('fixe', 'coefficient')),
    coefficient             INTEGER CHECK (coefficient IS NULL OR coefficient > 0),
    prix_vente              INTEGER CHECK (prix_vente IS NULL OR prix_vente >= 0),       -- prix de base
    prix_compose            TEXT    NOT NULL DEFAULT 'propre' CHECK (prix_compose IN ('propre', 'somme_composants')),
    compte_vente            TEXT    REFERENCES comptes (numero),
    compte_achat            TEXT    REFERENCES comptes (numero),
    code_barre              TEXT,                                                       -- EAN principal
    longueur                INTEGER CHECK (longueur IS NULL OR longueur > 0),           -- mm
    largeur                 INTEGER CHECK (largeur IS NULL OR largeur > 0),
    epaisseur               INTEGER CHECK (epaisseur IS NULL OR epaisseur > 0),
    perte_defaut            INTEGER NOT NULL DEFAULT 0 CHECK (perte_defaut BETWEEN 0 AND 10000),
    delai_jours             INTEGER CHECK (delai_jours IS NULL OR delai_jours >= 0),    -- jours ouvrés
    modele_configuration_id INTEGER REFERENCES modeles_configuration (id),
    statut                  TEXT    NOT NULL DEFAULT 'actif' CHECK (statut IN ('brouillon', 'actif', 'archive')),
    notes                   TEXT,
    cree_le                 TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    modifie_le              TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    CHECK (prix_compose = 'propre' OR type = 'compose'),
    CHECK (nature <> 'ouvrage' OR type = 'compose'),
    CHECK (type = 'simple' OR prix_achat IS NULL)
);
-- Un ouvrage « somme des composants » garde ce mode dans prix_compose ; les autres
-- gardent leur mode (fixe ou coefficient), prix_compose = propre.
INSERT INTO articles_nouveau
       (id, catalogue_id, code, designation, description_courte, description, nature, type, famille_id, unite_id,
        pas_quantite, taux_tva_id, prix_achat, mode_prix, coefficient, prix_vente, prix_compose, compte_vente,
        compte_achat, code_barre, longueur, largeur, epaisseur, perte_defaut, delai_jours, modele_configuration_id,
        statut, notes, cree_le, modifie_le)
SELECT id, (SELECT id FROM catalogues WHERE type = 'propre'), code, designation, NULL, description, nature,
       CASE WHEN nature = 'ouvrage' THEN 'compose' ELSE 'simple' END,
       famille_id, unite_id, 1000, taux_tva_id, prix_achat,
       CASE WHEN mode_prix = 'composants' THEN NULL ELSE mode_prix END,
       coefficient, prix_vente,
       CASE WHEN mode_prix = 'composants' THEN 'somme_composants' ELSE 'propre' END,
       compte_vente, compte_achat, code_barre, longueur, largeur, epaisseur, perte_defaut, NULL, NULL,
       CASE WHEN archive = 1 THEN 'archive' ELSE 'actif' END,
       notes, cree_le, modifie_le
  FROM articles;
DROP TABLE articles;
ALTER TABLE articles_nouveau RENAME TO articles;
CREATE UNIQUE INDEX articles_code ON articles (catalogue_id, code);
CREATE INDEX articles_catalogue_statut ON articles (catalogue_id, statut);
CREATE INDEX articles_famille ON articles (famille_id);
CREATE INDEX articles_compte_vente ON articles (compte_vente);
CREATE INDEX articles_compte_achat ON articles (compte_achat);
CREATE INDEX articles_code_barre ON articles (code_barre) WHERE code_barre IS NOT NULL;
CREATE INDEX articles_modele ON articles (modele_configuration_id) WHERE modele_configuration_id IS NOT NULL;

-- ---------------------------------------------------------------------------
-- Composants d'un article composé (reconstruction), pour une unité du parent. Un même
-- composant peut figurer plusieurs fois avec des conditions différentes (inclure_si).
-- expression_quantite remplace quantite ; facultatif = le client peut le retirer ;
-- imprimer_devis = sous-ligne affichée dans le devis.
-- ---------------------------------------------------------------------------
CREATE TABLE articles_composants_nouveau (
    id                  INTEGER PRIMARY KEY,
    ouvrage_id          INTEGER NOT NULL REFERENCES articles (id) ON DELETE CASCADE,
    article_id          INTEGER NOT NULL REFERENCES articles (id),
    quantite            INTEGER NOT NULL CHECK (quantite > 0),                      -- millièmes
    expression_quantite TEXT,
    inclure_si          TEXT,
    perte               INTEGER NOT NULL DEFAULT 0 CHECK (perte BETWEEN 0 AND 10000),
    facultatif          INTEGER NOT NULL DEFAULT 0 CHECK (facultatif IN (0, 1)),
    imprimer_devis      INTEGER NOT NULL DEFAULT 0 CHECK (imprimer_devis IN (0, 1)),
    ordre               INTEGER NOT NULL DEFAULT 0,
    CHECK (article_id <> ouvrage_id)
);
INSERT INTO articles_composants_nouveau (id, ouvrage_id, article_id, quantite, perte, ordre)
SELECT id, ouvrage_id, article_id, quantite, perte, ordre FROM articles_composants;
DROP TABLE articles_composants;
ALTER TABLE articles_composants_nouveau RENAME TO articles_composants;
CREATE INDEX articles_composants_ouvrage ON articles_composants (ouvrage_id, ordre);
CREATE INDEX articles_composants_article ON articles_composants (article_id);

-- ---------------------------------------------------------------------------
-- Barèmes et grilles de prix (étape C3) : prix catalogue HT, indépendant du client.
-- Un barème s'applique à la date du document ; la plus grande priorité l'emporte. Son
-- prix vaut pour prix_pour unités (millièmes : 100000 = « le cent ») et ne descend pas
-- sous prix_min. Une grille donne le prix selon des conditions (dimensions, quantité,
-- propriétés…) : la ligne de plus grande priorité dont toutes les conditions sont vraies.
-- ---------------------------------------------------------------------------
CREATE TABLE grilles_prix (
    id           INTEGER PRIMARY KEY,
    catalogue_id INTEGER NOT NULL REFERENCES catalogues (id),
    code         TEXT    NOT NULL COLLATE NOCASE CHECK (length(trim(code)) > 0),
    nom          TEXT    NOT NULL CHECK (length(trim(nom)) > 0)
);
CREATE UNIQUE INDEX grilles_prix_code ON grilles_prix (catalogue_id, code);

-- prix_base en 1/10 000 € HT ; formule en unités courantes (ex. prix_base * largeur * hauteur / 1000000).
CREATE TABLE grilles_prix_lignes (
    id        INTEGER PRIMARY KEY,
    grille_id INTEGER NOT NULL REFERENCES grilles_prix (id) ON DELETE CASCADE,
    prix_base INTEGER CHECK (prix_base IS NULL OR prix_base >= 0),
    formule   TEXT,
    priorite  INTEGER NOT NULL DEFAULT 0,
    CHECK (prix_base IS NOT NULL OR formule IS NOT NULL)
);
CREATE INDEX grilles_prix_lignes_grille ON grilles_prix_lignes (grille_id, priorite);

-- operande : référence du langage d'expression (largeur, article.gamme, quantite…) ;
-- valeur en unités courantes (pour « dans » : tableau JSON, ex. ["ob", "fixe"]). Bornes incluses.
CREATE TABLE grilles_prix_conditions (
    id         INTEGER PRIMARY KEY,
    ligne_id   INTEGER NOT NULL REFERENCES grilles_prix_lignes (id) ON DELETE CASCADE,
    operande   TEXT    NOT NULL CHECK (length(trim(operande)) > 0),
    operateur  TEXT    NOT NULL DEFAULT 'egal'
               CHECK (operateur IN ('egal', 'different', 'sup', 'sup_egal', 'inf', 'inf_egal', 'entre', 'dans')),
    valeur     TEXT    NOT NULL,
    valeur_max TEXT,
    CHECK (operateur <> 'entre' OR valeur_max IS NOT NULL)
);
CREATE INDEX grilles_prix_conditions_ligne ON grilles_prix_conditions (ligne_id, operande);

CREATE TABLE baremes (
    id           INTEGER PRIMARY KEY,
    catalogue_id INTEGER NOT NULL REFERENCES catalogues (id),
    code         TEXT    NOT NULL COLLATE NOCASE CHECK (length(trim(code)) > 0),
    nom          TEXT    NOT NULL CHECK (length(trim(nom)) > 0),
    sorte        TEXT    NOT NULL DEFAULT 'vente' CHECK (sorte IN ('vente', 'achat')),
    type         TEXT    NOT NULL DEFAULT 'public' CHECK (type IN ('public', 'promotion', 'autre')),
    prix_base    INTEGER CHECK (prix_base IS NULL OR prix_base >= 0),         -- 1/10 000 € HT
    prix_pour    INTEGER NOT NULL DEFAULT 1000 CHECK (prix_pour > 0),          -- millièmes
    prix_min     INTEGER CHECK (prix_min IS NULL OR prix_min >= 0),           -- 1/10 000 € HT
    grille_id    INTEGER REFERENCES grilles_prix (id),
    debut        TEXT,                                                        -- AAAA-MM-JJ, inclus
    fin          TEXT,
    priorite     INTEGER NOT NULL DEFAULT 0,
    CHECK (prix_base IS NOT NULL OR grille_id IS NOT NULL),
    CHECK (debut IS NULL OR fin IS NULL OR fin >= debut)
);
CREATE UNIQUE INDEX baremes_code ON baremes (catalogue_id, code);
CREATE INDEX baremes_sorte ON baremes (catalogue_id, sorte, type);
CREATE INDEX baremes_grille ON baremes (grille_id) WHERE grille_id IS NOT NULL;

-- Un même barème peut servir à plusieurs articles.
CREATE TABLE articles_baremes (
    article_id INTEGER NOT NULL REFERENCES articles (id) ON DELETE CASCADE,
    bareme_id  INTEGER NOT NULL REFERENCES baremes (id) ON DELETE CASCADE,
    PRIMARY KEY (article_id, bareme_id)
);
CREATE INDEX articles_baremes_bareme ON articles_baremes (bareme_id);

-- ---------------------------------------------------------------------------
-- Propriétés, références, éco-contribution, associations, médias d'articles (étape C4).
-- ---------------------------------------------------------------------------
-- Caractéristique d'un article (essence, finition, poids…) ; le code se lit dans les
-- expressions (article.essence) : minuscules, chiffres et _. Mesures en real.
CREATE TABLE proprietes (
    id               INTEGER PRIMARY KEY,
    catalogue_id     INTEGER NOT NULL REFERENCES catalogues (id),
    code             TEXT    NOT NULL CHECK (code GLOB '[a-z_]*' AND code NOT GLOB '*[^a-z0-9_]*'),
    nom              TEXT    NOT NULL CHECK (length(trim(nom)) > 0),
    groupe           TEXT,
    type_donnee      TEXT    NOT NULL CHECK (type_donnee IN ('texte', 'nombre', 'booleen', 'date', 'liste')),
    unite_id         INTEGER REFERENCES unites (id),
    obligatoire      INTEGER NOT NULL DEFAULT 0 CHECK (obligatoire IN (0, 1)),
    filtrable        INTEGER NOT NULL DEFAULT 0 CHECK (filtrable IN (0, 1)),
    valeur_min       REAL,
    valeur_max       REAL,
    regex_validation TEXT,
    valeur_defaut    TEXT,
    ordre            INTEGER NOT NULL DEFAULT 0,
    CHECK (valeur_min IS NULL OR valeur_max IS NULL OR valeur_max >= valeur_min)
);
CREATE UNIQUE INDEX proprietes_code ON proprietes (catalogue_id, code);

-- Valeurs autorisées d'une propriété de type liste.
CREATE TABLE proprietes_valeurs (
    id           INTEGER PRIMARY KEY,
    propriete_id INTEGER NOT NULL REFERENCES proprietes (id) ON DELETE CASCADE,
    code         TEXT    NOT NULL CHECK (length(trim(code)) > 0),
    libelle      TEXT    NOT NULL CHECK (length(trim(libelle)) > 0),
    ordre        INTEGER NOT NULL DEFAULT 0
);
CREATE UNIQUE INDEX proprietes_valeurs_code ON proprietes_valeurs (propriete_id, code);
CREATE UNIQUE INDEX proprietes_valeurs_propriete ON proprietes_valeurs (propriete_id, id);

-- Propriétés attendues pour les articles d'une famille et de ses sous-familles.
CREATE TABLE familles_proprietes (
    famille_id   INTEGER NOT NULL REFERENCES familles_articles (id) ON DELETE CASCADE,
    propriete_id INTEGER NOT NULL REFERENCES proprietes (id) ON DELETE CASCADE,
    obligatoire  INTEGER NOT NULL DEFAULT 0 CHECK (obligatoire IN (0, 1)),
    ordre        INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (famille_id, propriete_id)
);
CREATE INDEX familles_proprietes_propriete ON familles_proprietes (propriete_id);

-- Valeur d'une propriété pour un article : texte et date dans valeur_texte, nombre et
-- booléen dans valeur_nombre, liste dans propriete_valeur_id (une valeur de la même propriété).
CREATE TABLE articles_proprietes (
    article_id          INTEGER NOT NULL REFERENCES articles (id) ON DELETE CASCADE,
    propriete_id        INTEGER NOT NULL REFERENCES proprietes (id) ON DELETE CASCADE,
    valeur_texte        TEXT,
    valeur_nombre       REAL,
    propriete_valeur_id INTEGER,
    PRIMARY KEY (article_id, propriete_id),
    FOREIGN KEY (propriete_id, propriete_valeur_id) REFERENCES proprietes_valeurs (propriete_id, id),
    CHECK ((valeur_texte IS NOT NULL) + (valeur_nombre IS NOT NULL) + (propriete_valeur_id IS NOT NULL) <= 1)
);
CREATE INDEX articles_proprietes_nombre ON articles_proprietes (propriete_id, valeur_nombre);
CREATE INDEX articles_proprietes_valeur ON articles_proprietes (propriete_id, propriete_valeur_id);

-- Références en plus du code-barres (EAN principal) et de la référence chez un fournisseur.
CREATE TABLE articles_references (
    article_id INTEGER NOT NULL REFERENCES articles (id) ON DELETE CASCADE,
    type       TEXT    NOT NULL CHECK (type IN ('fabricant', 'ancien_code', 'ean_secondaire', 'autre')),
    reference  TEXT    NOT NULL COLLATE NOCASE CHECK (length(trim(reference)) > 0),
    PRIMARY KEY (article_id, type, reference)
);
CREATE INDEX articles_references_recherche ON articles_references (type, reference);

-- Éco-contribution par filière (deee, rep_batiment, mobilier…) : montant en 1/10 000 € HT
-- par unité de vente, ou expression (en euros). Sous-ligne du devis, sans remise (étape C4).
CREATE TABLE articles_eco_contributions (
    article_id         INTEGER NOT NULL REFERENCES articles (id) ON DELETE CASCADE,
    filiere            TEXT    NOT NULL CHECK (length(trim(filiere)) > 0),
    montant            INTEGER CHECK (montant IS NULL OR montant >= 0),
    expression_montant TEXT,
    PRIMARY KEY (article_id, filiere),
    CHECK (montant IS NOT NULL OR expression_montant IS NOT NULL)
);

-- Articles liés (vente croisée, accessoire…) ; quantité en millièmes.
CREATE TABLE articles_associations (
    article_source_id INTEGER NOT NULL REFERENCES articles (id) ON DELETE CASCADE,
    article_cible_id  INTEGER NOT NULL REFERENCES articles (id) ON DELETE CASCADE,
    type              TEXT    NOT NULL
                      CHECK (type IN ('vente_croisee', 'montee_en_gamme', 'associe', 'accessoire', 'piece_detachee',
                                      'substitut', 'obligatoire')),
    quantite          INTEGER CHECK (quantite IS NULL OR quantite > 0),
    ordre             INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (article_source_id, article_cible_id, type),
    CHECK (article_source_id <> article_cible_id)
);
CREATE INDEX articles_associations_cible ON articles_associations (article_cible_id, type);

CREATE TABLE articles_medias (
    article_id INTEGER NOT NULL REFERENCES articles (id) ON DELETE CASCADE,
    media_id   INTEGER NOT NULL REFERENCES medias (id) ON DELETE CASCADE,
    role       TEXT    NOT NULL DEFAULT 'galerie'
               CHECK (role IN ('principal', 'galerie', 'fiche_technique', 'notice', 'guide_pose', 'certificat',
                               'marketing', 'vignette', 'nuancier')),
    ordre      INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (article_id, media_id)
);
CREATE INDEX articles_medias_media ON articles_medias (media_id);
CREATE UNIQUE INDEX articles_medias_un_seul_principal ON articles_medias (article_id) WHERE role = 'principal';

-- ---------------------------------------------------------------------------
-- Remises fournisseurs (étape C5) : remise sur le prix public d'un catalogue fournisseur,
-- pour tout le catalogue ou une famille (la plus proche l'emporte). Centièmes de %.
-- ---------------------------------------------------------------------------
CREATE TABLE remises_fournisseurs (
    id           INTEGER PRIMARY KEY,
    catalogue_id INTEGER NOT NULL REFERENCES catalogues (id) ON DELETE CASCADE,
    famille_id   INTEGER REFERENCES familles_articles (id) ON DELETE CASCADE,
    remise       INTEGER NOT NULL CHECK (remise BETWEEN 0 AND 10000)
);
CREATE UNIQUE INDEX remises_fournisseurs_unique ON remises_fournisseurs (catalogue_id, coalesce(famille_id, 0));
CREATE INDEX remises_fournisseurs_famille ON remises_fournisseurs (famille_id) WHERE famille_id IS NOT NULL;

-- ---------------------------------------------------------------------------
-- Règles (étapes C3, C6, C7) : une condition et une action, par ordre de priorité
-- décroissante puis id. Événements : configuration (fixer_reponse, visibilite,
-- ajouter_article, retirer_article, bloquer, avertir), calcul_prix (fixer_prix,
-- remise_pourcent, remise_montant, quantite_offerte), validation_devis (bloquer, avertir).
-- Expressions en unités courantes (remise_pourcent : 10 = 10 % ; montants en euros).
-- ---------------------------------------------------------------------------
CREATE TABLE regles (
    id                      INTEGER PRIMARY KEY,
    catalogue_id            INTEGER NOT NULL REFERENCES catalogues (id),
    nom                     TEXT    NOT NULL COLLATE NOCASE CHECK (length(trim(nom)) > 0),
    evenement               TEXT    NOT NULL CHECK (evenement IN ('configuration', 'calcul_prix', 'validation_devis')),
    priorite                INTEGER NOT NULL DEFAULT 0,
    actif                   INTEGER NOT NULL DEFAULT 1 CHECK (actif IN (0, 1)),
    condition               TEXT,             -- vide = toujours vraie
    action                  TEXT    NOT NULL,
    cible                   TEXT,             -- code de question ou d'article selon l'action
    expression              TEXT,
    message                 TEXT,             -- bloquer, avertir
    bareme_id               INTEGER REFERENCES baremes (id),
    modele_configuration_id INTEGER REFERENCES modeles_configuration (id) ON DELETE CASCADE,
    CHECK ((action IN ('fixer_reponse', 'visibilite', 'ajouter_article', 'retirer_article') AND evenement = 'configuration')
        OR (action IN ('fixer_prix', 'remise_pourcent', 'remise_montant', 'quantite_offerte') AND evenement = 'calcul_prix')
        OR (action IN ('bloquer', 'avertir') AND evenement IN ('configuration', 'validation_devis'))),
    CHECK (action NOT IN ('bloquer', 'avertir') OR message IS NOT NULL),
    CHECK (action NOT IN ('fixer_reponse', 'visibilite', 'ajouter_article', 'retirer_article') OR cible IS NOT NULL),
    CHECK (action <> 'fixer_prix' OR expression IS NOT NULL OR bareme_id IS NOT NULL)
);
CREATE UNIQUE INDEX regles_nom ON regles (catalogue_id, nom);
CREATE INDEX regles_evenement ON regles (catalogue_id, evenement, priorite);
CREATE INDEX regles_modele ON regles (modele_configuration_id) WHERE modele_configuration_id IS NOT NULL;
CREATE INDEX regles_bareme ON regles (bareme_id) WHERE bareme_id IS NOT NULL;

-- Variables (étape C6) : valeur d'une réponse, puis générale, puis de l'article, puis
-- expression ou valeur par défaut. Code : minuscules, chiffres et _.
CREATE TABLE variables (
    id            INTEGER PRIMARY KEY,
    catalogue_id  INTEGER NOT NULL REFERENCES catalogues (id),
    code          TEXT    NOT NULL CHECK (code GLOB '[a-z_]*' AND code NOT GLOB '*[^a-z0-9_]*'),
    type          TEXT    NOT NULL CHECK (type IN ('nombre', 'texte', 'booleen', 'date')),
    valeur_defaut TEXT,
    expression    TEXT,
    unite_id      INTEGER REFERENCES unites (id),
    description   TEXT
);
CREATE UNIQUE INDEX variables_code ON variables (catalogue_id, code);

CREATE TABLE articles_variables (
    article_id  INTEGER NOT NULL REFERENCES articles (id) ON DELETE CASCADE,
    variable_id INTEGER NOT NULL REFERENCES variables (id) ON DELETE CASCADE,
    valeur      TEXT    NOT NULL,
    PRIMARY KEY (article_id, variable_id)
);
CREATE INDEX articles_variables_variable ON articles_variables (variable_id);

-- ---------------------------------------------------------------------------
-- Configurateur (étape C6) : étapes d'un modèle, questions du catalogue placées dans les
-- étapes, réponses, sous-produits, réglages par article.
-- ---------------------------------------------------------------------------
CREATE TABLE modeles_etapes (
    id          INTEGER PRIMARY KEY,
    modele_id   INTEGER NOT NULL REFERENCES modeles_configuration (id) ON DELETE CASCADE,
    code        TEXT    NOT NULL COLLATE NOCASE CHECK (length(trim(code)) > 0),
    libelle     TEXT    NOT NULL CHECK (length(trim(libelle)) > 0),
    description TEXT,
    ordre       INTEGER NOT NULL,
    facultative INTEGER NOT NULL DEFAULT 0 CHECK (facultative IN (0, 1))
);
CREATE UNIQUE INDEX modeles_etapes_code ON modeles_etapes (modele_id, code);
CREATE INDEX modeles_etapes_ordre ON modeles_etapes (modele_id, ordre);
CREATE UNIQUE INDEX modeles_etapes_modele ON modeles_etapes (modele_id, id);

-- Dictionnaire des questions du catalogue (une même question sert dans plusieurs modèles).
-- Bornes et pas en unités courantes. Code : minuscules, chiffres et _.
CREATE TABLE questions (
    id             INTEGER PRIMARY KEY,
    catalogue_id   INTEGER NOT NULL REFERENCES catalogues (id),
    code           TEXT    NOT NULL CHECK (code GLOB '[a-z_]*' AND code NOT GLOB '*[^a-z0-9_]*'),
    type           TEXT    NOT NULL
                   CHECK (type IN ('choix_unique', 'choix_multiple', 'texte', 'nombre', 'booleen', 'date', 'couleur', 'fichier')),
    libelle        TEXT    NOT NULL CHECK (length(trim(libelle)) > 0),
    aide           TEXT,
    exemple        TEXT,
    obligatoire    INTEGER NOT NULL DEFAULT 0 CHECK (obligatoire IN (0, 1)),
    obligatoire_si TEXT,
    visible_si     TEXT,
    validation     TEXT,
    choix_min      INTEGER CHECK (choix_min IS NULL OR choix_min >= 0),
    choix_max      INTEGER,
    unite_id       INTEGER REFERENCES unites (id),
    valeur_min     REAL,
    valeur_max     REAL,
    pas            REAL    CHECK (pas IS NULL OR pas > 0),
    valeur_defaut  TEXT,
    imprimer_devis INTEGER NOT NULL DEFAULT 1 CHECK (imprimer_devis IN (0, 1)),
    libelle_devis  TEXT,
    CHECK (choix_min IS NULL OR choix_max IS NULL OR choix_max >= choix_min),
    CHECK (valeur_min IS NULL OR valeur_max IS NULL OR valeur_max >= valeur_min)
);
CREATE UNIQUE INDEX questions_code ON questions (catalogue_id, code);

-- Une question apparaît au plus une fois par modèle (modele_id recopié de l'étape).
CREATE TABLE modeles_etapes_questions (
    modele_id   INTEGER NOT NULL,
    etape_id    INTEGER NOT NULL,
    question_id INTEGER NOT NULL REFERENCES questions (id) ON DELETE CASCADE,
    ordre       INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (etape_id, question_id),
    FOREIGN KEY (modele_id, etape_id) REFERENCES modeles_etapes (modele_id, id) ON DELETE CASCADE
);
CREATE UNIQUE INDEX modeles_etapes_questions_unique ON modeles_etapes_questions (modele_id, question_id);
CREATE INDEX modeles_etapes_questions_etape ON modeles_etapes_questions (modele_id, etape_id);
CREATE INDEX modeles_etapes_questions_ordre ON modeles_etapes_questions (etape_id, ordre);
CREATE INDEX modeles_etapes_questions_question ON modeles_etapes_questions (question_id);

-- Sous-produits d'un modèle (ex. 1 à 4 vantaux), chacun configuré avec son modèle.
-- Les cycles entre modèles sont bloqués par l'application.
CREATE TABLE modeles_sous_produits (
    id                INTEGER PRIMARY KEY,
    modele_id         INTEGER NOT NULL REFERENCES modeles_configuration (id) ON DELETE CASCADE,
    code              TEXT    NOT NULL CHECK (code GLOB '[a-z_]*' AND code NOT GLOB '*[^a-z0-9_]*'),
    libelle           TEXT    NOT NULL CHECK (length(trim(libelle)) > 0),
    modele_enfant_id  INTEGER NOT NULL REFERENCES modeles_configuration (id),
    article_id        INTEGER REFERENCES articles (id),
    nombre_min        INTEGER NOT NULL DEFAULT 1,
    nombre_max        INTEGER DEFAULT 1,              -- vide = sans limite
    expression_nombre TEXT,
    ordre             INTEGER NOT NULL DEFAULT 0,
    CHECK (modele_id <> modele_enfant_id),
    CHECK (nombre_min >= 0 AND (nombre_max IS NULL OR nombre_max >= nombre_min))
);
CREATE UNIQUE INDEX modeles_sous_produits_code ON modeles_sous_produits (modele_id, code);
CREATE INDEX modeles_sous_produits_ordre ON modeles_sous_produits (modele_id, ordre);
CREATE INDEX modeles_sous_produits_enfant ON modeles_sous_produits (modele_enfant_id);
CREATE INDEX modeles_sous_produits_article ON modeles_sous_produits (article_id) WHERE article_id IS NOT NULL;

-- Réponses d'une question à choix : article choisi, barème de la plus-value, visuel.
CREATE TABLE questions_reponses (
    id                         INTEGER PRIMARY KEY,
    question_id                INTEGER NOT NULL REFERENCES questions (id) ON DELETE CASCADE,
    code                       TEXT    NOT NULL CHECK (length(trim(code)) > 0),
    libelle                    TEXT    NOT NULL CHECK (length(trim(libelle)) > 0),
    description                TEXT,
    par_defaut                 INTEGER NOT NULL DEFAULT 0 CHECK (par_defaut IN (0, 1)),
    disponible_si              TEXT,
    ordre                      INTEGER NOT NULL DEFAULT 0,
    article_id                 INTEGER REFERENCES articles (id),
    bareme_id                  INTEGER REFERENCES baremes (id),
    media_id                   INTEGER REFERENCES medias (id),
    delai_supplementaire_jours INTEGER NOT NULL DEFAULT 0 CHECK (delai_supplementaire_jours >= 0)
);
CREATE UNIQUE INDEX questions_reponses_code ON questions_reponses (question_id, code);
CREATE UNIQUE INDEX questions_reponses_question ON questions_reponses (question_id, id);
CREATE INDEX questions_reponses_ordre ON questions_reponses (question_id, ordre);
CREATE INDEX questions_reponses_article ON questions_reponses (article_id) WHERE article_id IS NOT NULL;
CREATE INDEX questions_reponses_bareme ON questions_reponses (bareme_id) WHERE bareme_id IS NOT NULL;
CREATE INDEX questions_reponses_media ON questions_reponses (media_id) WHERE media_id IS NOT NULL;

-- Réglages d'une question pour un article (bornes, valeur par défaut, liste blanche).
CREATE TABLE articles_questions (
    article_id      INTEGER NOT NULL REFERENCES articles (id) ON DELETE CASCADE,
    question_id     INTEGER NOT NULL REFERENCES questions (id) ON DELETE CASCADE,
    filtre_reponses TEXT    NOT NULL DEFAULT 'toutes' CHECK (filtre_reponses IN ('toutes', 'liste')),
    valeur_min      REAL,
    valeur_max      REAL,
    valeur_defaut   TEXT,
    PRIMARY KEY (article_id, question_id),
    CHECK (valeur_min IS NULL OR valeur_max IS NULL OR valeur_max >= valeur_min)
);
CREATE INDEX articles_questions_question ON articles_questions (question_id);

-- Réglages d'une réponse pour un article : barème propre, réponse de série.
CREATE TABLE articles_questions_reponses (
    article_id  INTEGER NOT NULL REFERENCES articles (id) ON DELETE CASCADE,
    question_id INTEGER NOT NULL,
    reponse_id  INTEGER NOT NULL,
    bareme_id   INTEGER REFERENCES baremes (id),
    de_serie    INTEGER NOT NULL DEFAULT 0 CHECK (de_serie IN (0, 1)),
    PRIMARY KEY (article_id, reponse_id),
    FOREIGN KEY (question_id, reponse_id) REFERENCES questions_reponses (question_id, id) ON DELETE CASCADE
);
CREATE INDEX articles_questions_reponses_article ON articles_questions_reponses (article_id, question_id);
CREATE INDEX articles_questions_reponses_reponse ON articles_questions_reponses (question_id, reponse_id);
CREATE INDEX articles_questions_reponses_bareme ON articles_questions_reponses (bareme_id) WHERE bareme_id IS NOT NULL;

-- Valeur que prend une variable quand une réponse est choisie (pour tous les articles,
-- ou pour un article : article_id).
CREATE TABLE questions_reponses_variables (
    id          INTEGER PRIMARY KEY,
    reponse_id  INTEGER NOT NULL REFERENCES questions_reponses (id) ON DELETE CASCADE,
    article_id  INTEGER REFERENCES articles (id) ON DELETE CASCADE,
    variable_id INTEGER NOT NULL REFERENCES variables (id) ON DELETE CASCADE,
    valeur      TEXT    NOT NULL
);
CREATE UNIQUE INDEX questions_reponses_variables_unique
    ON questions_reponses_variables (reponse_id, variable_id, coalesce(article_id, 0));
CREATE INDEX questions_reponses_variables_variable ON questions_reponses_variables (variable_id);
CREATE INDEX questions_reponses_variables_article ON questions_reponses_variables (article_id) WHERE article_id IS NOT NULL;

-- ---------------------------------------------------------------------------
-- Lignes de documents : copie de la configuration (étape C7) et sous-lignes rattachées
-- (éco-contribution, quantité offerte — étape C4). Colonnes ajoutées : les verrous des
-- documents émis ne changent pas.
-- ---------------------------------------------------------------------------
ALTER TABLE documents_vente_lignes ADD COLUMN configuration TEXT;
ALTER TABLE documents_vente_lignes ADD COLUMN ligne_rattachee_id INTEGER REFERENCES documents_vente_lignes (id) ON DELETE CASCADE;
CREATE INDEX documents_vente_lignes_rattachee ON documents_vente_lignes (ligne_rattachee_id) WHERE ligne_rattachee_id IS NOT NULL;
