-- 0020 : produits configurés sur les lignes de documents (étape C7a du catalogue v2).
--
-- La colonne configuration (0012) garde la copie de la configuration (JSON, version 1) d'une
-- ligne d'article configurable ; elle n'est jamais recalculée.
-- Nouveau rattachement ajout_configuration : article ajouté par une règle de la configuration
-- (pose…), sous-ligne de la ligne configurée, comme un article obligatoire.
-- Pas de reconstruction de table : les déclencheurs de 0015 sont remplacés (prévu par 0015),
-- ceux d'inaltérabilité de 0007 restent inchangés. Les documents existants ne changent pas.

DROP TRIGGER documents_vente_lignes_rattachement_ajout;
DROP TRIGGER documents_vente_lignes_rattachement_maj;

CREATE TRIGGER documents_vente_lignes_rattachement_ajout BEFORE INSERT ON documents_vente_lignes
WHEN NEW.rattachement IS NOT NULL
 AND NEW.rattachement NOT IN ('eco_contribution', 'quantite_offerte', 'obligatoire', 'ajout_configuration')
BEGIN
    SELECT RAISE(ABORT, 'Rattachement de ligne inconnu.');
END;

CREATE TRIGGER documents_vente_lignes_rattachement_maj BEFORE UPDATE OF rattachement ON documents_vente_lignes
WHEN NEW.rattachement IS NOT NULL
 AND NEW.rattachement NOT IN ('eco_contribution', 'quantite_offerte', 'obligatoire', 'ajout_configuration')
BEGIN
    SELECT RAISE(ABORT, 'Rattachement de ligne inconnu.');
END;

-- Copie de configuration : un JSON lisible, seulement sur une ligne d'article.
CREATE TRIGGER documents_vente_lignes_configuration_ajout BEFORE INSERT ON documents_vente_lignes
WHEN NEW.configuration IS NOT NULL AND (NEW.type <> 'article' OR NOT json_valid(NEW.configuration))
BEGIN
    SELECT RAISE(ABORT, 'Configuration de ligne illisible.');
END;

CREATE TRIGGER documents_vente_lignes_configuration_maj BEFORE UPDATE OF configuration, type ON documents_vente_lignes
WHEN NEW.configuration IS NOT NULL AND (NEW.type <> 'article' OR NOT json_valid(NEW.configuration))
BEGIN
    SELECT RAISE(ABORT, 'Configuration de ligne illisible.');
END;
