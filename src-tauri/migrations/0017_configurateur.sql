-- Configurateur (étape C6) : dessin du produit configuré, à côté des questions.
-- « menuiserie » : cadre, vantaux, imposte, allège, symboles d'ouverture, croisillons et
-- couleurs, lus dans des variables aux noms réservés (docs/configurateur.md) ; « aucun » :
-- les vignettes des réponses et le récapitulatif seulement. Extension du schéma fusionné.
ALTER TABLE modeles_configuration ADD COLUMN dessin TEXT NOT NULL DEFAULT 'aucun' CHECK (dessin IN ('aucun', 'menuiserie'));

-- Unité des dimensions saisies au configurateur (largeur, hauteur…), si elle manque.
INSERT OR IGNORE INTO unites (code, libelle, grandeur, ordre, code_cefact) VALUES ('mm', 'millimètre', 'longueur', 20, 'MMT');
