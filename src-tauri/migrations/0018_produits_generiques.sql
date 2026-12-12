-- Configurateur pour tout produit (étape G1) : réponses chiffrées au prix de leur article,
-- quantité par réponse, compatibilité par les propriétés des articles, réponses tirées d'une
-- famille du catalogue. Extension du schéma fusionné ; les valeurs par défaut gardent le
-- comportement d'avant. Règles : docs/configurateur.md.

-- « Réponses proposées si » : condition évaluée pour chaque réponse, qui lit les propriétés
-- de l'article de la réponse (reponse.socket = processeur.socket).
ALTER TABLE questions ADD COLUMN reponses_si TEXT;

-- Réponses tirées d'une famille du catalogue (et de ses sous-familles), mises à jour à
-- l'enregistrement de la question.
ALTER TABLE questions ADD COLUMN famille_id INTEGER REFERENCES familles_articles (id);

-- Réponse chiffrée au prix de vente de son article (barèmes et grilles compris).
ALTER TABLE questions_reponses ADD COLUMN prix_article INTEGER NOT NULL DEFAULT 0
    CHECK (prix_article IN (0, 1) AND (prix_article = 0 OR (article_id IS NOT NULL AND bareme_id IS NULL)));

-- Quantité de la réponse (formule) ; vide : 1.
ALTER TABLE questions_reponses ADD COLUMN quantite TEXT;

CREATE INDEX questions_famille ON questions (famille_id) WHERE famille_id IS NOT NULL;

-- Unité des tailles saisies au configurateur (taille du cycliste…), si elle manque.
INSERT OR IGNORE INTO unites (code, libelle, grandeur, ordre, code_cefact) VALUES ('cm', 'centimètre', 'longueur', 21, 'CMT');
