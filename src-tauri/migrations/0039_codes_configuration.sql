-- Étape U5 : codes de configuration, lisibles dans les deux sens (CH12001450OB ↔ réponses).
-- Règles : docs/configurateur.md « Configuration codes (step U5) ».

-- Code d'une réponse dans un code de configuration (code fabricant, référence…) ; le code
-- technique reste celui des formules. Unique dans sa question, sans tenir compte de la casse.
ALTER TABLE questions_reponses ADD COLUMN code_externe TEXT
    CHECK (code_externe IS NULL OR (length(code_externe) BETWEEN 1 AND 30 AND code_externe = trim(code_externe)));
CREATE UNIQUE INDEX questions_reponses_code_externe ON questions_reponses (question_id, code_externe COLLATE NOCASE)
    WHERE code_externe IS NOT NULL;

-- Gabarit du code d'un modèle : texte fixe et champs {essence}, {largeur:4},
-- {vantaux[2].ouverture}, {pose:P/-}, {article} ; vide : pas de code.
ALTER TABLE modeles_configuration ADD COLUMN gabarit_code TEXT
    CHECK (gabarit_code IS NULL OR length(gabarit_code) BETWEEN 1 AND 200);
-- Le code s'imprime sous la ligne des devis et des commandes.
ALTER TABLE modeles_configuration ADD COLUMN imprimer_code INTEGER NOT NULL DEFAULT 0 CHECK (imprimer_code IN (0, 1));
