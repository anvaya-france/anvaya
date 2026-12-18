-- Textes configurables traduits (étape 4d) : une ligne supprimée (modèle d'e-mail, taux de TVA,
-- condition de paiement, catégorie comptable, niveau de relance) emporte ses traductions.
-- Les paramètres uniques (documents, relances, charte, e-mail) ne se suppriment pas.

CREATE TRIGGER modeles_email_textes_traduits AFTER DELETE ON modeles_email
BEGIN
    DELETE FROM textes_traduits WHERE table_nom = 'modeles_email' AND ligne_id = OLD.id;
END;

CREATE TRIGGER taux_tva_textes_traduits AFTER DELETE ON taux_tva
BEGIN
    DELETE FROM textes_traduits WHERE table_nom = 'taux_tva' AND ligne_id = OLD.id;
END;

CREATE TRIGGER conditions_paiement_textes_traduits AFTER DELETE ON conditions_paiement
BEGIN
    DELETE FROM textes_traduits WHERE table_nom = 'conditions_paiement' AND ligne_id = OLD.id;
END;

CREATE TRIGGER categories_comptables_textes_traduits AFTER DELETE ON categories_comptables
BEGIN
    DELETE FROM textes_traduits WHERE table_nom = 'categories_comptables' AND ligne_id = OLD.id;
END;

CREATE TRIGGER niveaux_relance_textes_traduits AFTER DELETE ON niveaux_relance
BEGIN
    DELETE FROM textes_traduits WHERE table_nom = 'niveaux_relance' AND ligne_id = OLD.niveau;
END;
