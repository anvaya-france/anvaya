-- 0021 : étape C7b du catalogue v2 (règles de validation des devis : aucune colonne, la table
-- regles les accepte depuis 0012).
--
-- 1. Dessin des produits configurés sous leur ligne, sur les devis et les commandes : réglage
--    de Préférences › Documents (oui par défaut).
ALTER TABLE parametres_documents ADD COLUMN dessin_configures INTEGER NOT NULL DEFAULT 1 CHECK (dessin_configures IN (0, 1));

-- 2. Fichiers joints aux réponses « Fichier » d'un produit configuré (plan, photo…). La réponse
--    les désigne ({"fichier": id, "nom": …}) dans la copie de configuration de ses lignes ;
--    un fichier qu'aucune ligne ne désigne est retiré au démarrage, deux jours après son ajout.
--    Un même contenu n'est gardé qu'une fois. À part des médias du catalogue : un article ne
--    peut jamais emporter le fichier d'un devis.
CREATE TABLE fichiers_configuration (
    id         INTEGER PRIMARY KEY,
    sha256     TEXT    NOT NULL UNIQUE CHECK (length(sha256) = 64),
    nom        TEXT    NOT NULL CHECK (trim(nom) <> ''),
    type_mime  TEXT    NOT NULL,
    taille     INTEGER NOT NULL CHECK (taille BETWEEN 0 AND 10485760),
    cree_le    TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    contenu    BLOB    NOT NULL
);
