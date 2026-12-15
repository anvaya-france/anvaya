-- Audit de l'assistant de chiffrage : l'annulation d'une opération sur les prix retrouve une
-- ligne recréée (enregistrement de l'article : prix fournisseur, liste de prix, ligne de
-- tableau) par sa clé naturelle, quand son identifiant a changé.
ALTER TABLE operations_prix_lignes ADD COLUMN cle TEXT CHECK (cle IS NULL OR json_valid(cle));
