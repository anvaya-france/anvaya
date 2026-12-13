-- 0010 : facture électronique (Factur-X EN 16931) - codes normalisés des unités, des taux de
-- TVA et des catégories comptables.

-- Unité de mesure UN/ECE (recommandation 20) de chaque unité de vente.
ALTER TABLE unites ADD COLUMN code_cefact TEXT;
UPDATE unites SET code_cefact = CASE code
    WHEN 'u' THEN 'C62' WHEN 'paire' THEN 'PR' WHEN 'boîte' THEN 'XBX' WHEN 'lot' THEN 'LO'
    WHEN 'ml' THEN 'LM' WHEN 'm²' THEN 'MTK' WHEN 'm³' THEN 'MTQ' WHEN 'kg' THEN 'KGM'
    WHEN 'l' THEN 'LTR' WHEN 'h' THEN 'HUR' WHEN 'j' THEN 'DAY' WHEN 'forfait' THEN 'LS'
END;

-- Catégorie de TVA de la facture électronique (UNTDID 5305) et motif d'exonération (VATEX) :
--   S taux normal ou réduit, Z taux zéro, E exonération, AE autoliquidation,
--   K livraison intracommunautaire, G exportation hors UE, O hors champ.
ALTER TABLE taux_tva ADD COLUMN categorie_tva TEXT NOT NULL DEFAULT 'S'
    CHECK (categorie_tva IN ('S', 'Z', 'E', 'AE', 'K', 'G', 'O'));
ALTER TABLE taux_tva ADD COLUMN code_exoneration TEXT;
UPDATE taux_tva SET categorie_tva = 'AE', code_exoneration = 'VATEX-FR-AE' WHERE mention LIKE '%283-2 nonies%';
UPDATE taux_tva SET categorie_tva = 'E' WHERE taux = 0 AND categorie_tva = 'S';

-- La catégorie comptable précise la catégorie de TVA quand elle impose son taux (vide : celle du taux) :
-- l'Union européenne et l'export partagent le taux « Exonérée ».
ALTER TABLE categories_comptables ADD COLUMN categorie_tva TEXT
    CHECK (categorie_tva IS NULL OR categorie_tva IN ('S', 'Z', 'E', 'AE', 'K', 'G', 'O'));
ALTER TABLE categories_comptables ADD COLUMN code_exoneration TEXT;
UPDATE categories_comptables SET categorie_tva = 'AE', code_exoneration = 'VATEX-FR-AE' WHERE nom LIKE 'Sous-traitance BTP%';
UPDATE categories_comptables SET categorie_tva = 'K', code_exoneration = 'VATEX-EU-IC' WHERE nom = 'Union européenne';
UPDATE categories_comptables SET categorie_tva = 'G', code_exoneration = 'VATEX-EU-G' WHERE nom = 'Export hors UE';
