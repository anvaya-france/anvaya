-- 0015 : sous-lignes rattachées des documents de vente (étape C4b du catalogue v2).
--
-- La colonne ligne_rattachee_id (0012) dit à quelle ligne une sous-ligne se rattache ;
-- rattachement dit pourquoi :
--   eco_contribution : éco-contribution de la ligne (jamais remisée, même TVA) ;
--   quantite_offerte : unités offertes par une règle de prix (ligne à 0 €) ;
--   obligatoire      : article lié obligatoire (quantité = celle de la ligne × la quantité du lien).
-- Colonne ajoutée : le CHECK des types de ligne et les déclencheurs d'inaltérabilité de 0007
-- restent inchangés. La liste des rattachements est tenue par des déclencheurs, remplaçables
-- sans reconstruire la table (étape C7).
ALTER TABLE documents_vente_lignes ADD COLUMN rattachement TEXT
    CHECK ((rattachement IS NULL) = (ligne_rattachee_id IS NULL));

CREATE TRIGGER documents_vente_lignes_rattachement_ajout BEFORE INSERT ON documents_vente_lignes
WHEN NEW.rattachement IS NOT NULL AND NEW.rattachement NOT IN ('eco_contribution', 'quantite_offerte', 'obligatoire')
BEGIN
    SELECT RAISE(ABORT, 'Rattachement de ligne inconnu.');
END;

CREATE TRIGGER documents_vente_lignes_rattachement_maj BEFORE UPDATE OF rattachement ON documents_vente_lignes
WHEN NEW.rattachement IS NOT NULL AND NEW.rattachement NOT IN ('eco_contribution', 'quantite_offerte', 'obligatoire')
BEGIN
    SELECT RAISE(ABORT, 'Rattachement de ligne inconnu.');
END;

-- Une ligne ne se rattache qu'à une ligne du même document.
CREATE TRIGGER documents_vente_lignes_rattachee_ajout BEFORE INSERT ON documents_vente_lignes
WHEN NEW.ligne_rattachee_id IS NOT NULL AND NOT EXISTS (
    SELECT 1 FROM documents_vente_lignes p WHERE p.id = NEW.ligne_rattachee_id AND p.document_id = NEW.document_id)
BEGIN
    SELECT RAISE(ABORT, 'Une ligne ne se rattache qu''à une ligne du même document.');
END;

CREATE TRIGGER documents_vente_lignes_rattachee_maj BEFORE UPDATE OF ligne_rattachee_id ON documents_vente_lignes
WHEN NEW.ligne_rattachee_id IS NOT NULL AND NOT EXISTS (
    SELECT 1 FROM documents_vente_lignes p WHERE p.id = NEW.ligne_rattachee_id AND p.document_id = NEW.document_id)
BEGIN
    SELECT RAISE(ABORT, 'Une ligne ne se rattache qu''à une ligne du même document.');
END;
