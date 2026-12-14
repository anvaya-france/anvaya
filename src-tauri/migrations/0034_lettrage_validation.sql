-- 0034 : comptabilité générale, étape 10D (docs/comptabilite.md) : lettrage, validation,
-- verrouillage.
--
-- Lettrage : un code (AA, AB…) commun aux lignes d'un même compte et d'un même tiers qui se
-- soldent (lettrage complet) ou se règlent en partie (partiel : leur somme n'est pas nulle).
-- Automatique d'après les affectations des règlements, avoirs et écarts ; manuel sinon. Les
-- colonnes du lettrage restent modifiables sur une écriture validée.

ALTER TABLE ecritures_lignes ADD COLUMN lettrage TEXT;
ALTER TABLE ecritures_lignes ADD COLUMN date_lettrage TEXT;
-- 1 : lettrée par l'utilisateur ; le lettrage automatique n'y touche plus.
ALTER TABLE ecritures_lignes ADD COLUMN lettrage_manuel INTEGER NOT NULL DEFAULT 0 CHECK (lettrage_manuel IN (0, 1));
CREATE INDEX ecritures_lignes_lettrage ON ecritures_lignes (compte, lettrage) WHERE lettrage IS NOT NULL;

-- La date de verrouillage ne recule jamais.
CREATE TRIGGER parametres_comptabilite_verrou BEFORE UPDATE OF date_verrouillage ON parametres_comptabilite
WHEN OLD.date_verrouillage IS NOT NULL AND (NEW.date_verrouillage IS NULL OR NEW.date_verrouillage < OLD.date_verrouillage)
BEGIN
    SELECT RAISE(ABORT, 'La date de verrouillage ne recule jamais.');
END;

-- Verrouiller ne refait pas les écritures (tout ce qui précède est validé) : seuls les autres
-- réglages relancent le calcul.
DROP TRIGGER compta_parametres;
CREATE TRIGGER compta_parametres AFTER UPDATE OF debut, journal_ventes, journal_achats, journal_banque, journal_caisse, journal_od,
    journal_ouverture ON parametres_comptabilite
BEGIN
    INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('*', 'parametres');
END;

-- Les écritures déjà là sont lettrées à la première lecture de la comptabilité.
INSERT OR IGNORE INTO compta_a_recalculer (cle, motif) VALUES ('*', 'parametres');
