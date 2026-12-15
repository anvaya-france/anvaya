-- Étape U3 : valeurs standard des questions nombre et règle « ajuster le prix ».
-- Règles : docs/configurateur.md « Valeurs standard et majorations (étape U3) ».

-- Valeurs standard d'une question nombre (liste JSON de nombres) ; « valeurs exactes » : une
-- valeur hors de la liste est refusée.
ALTER TABLE questions ADD COLUMN valeurs_standard TEXT CHECK (valeurs_standard IS NULL OR json_valid(valeurs_standard));
ALTER TABLE questions ADD COLUMN valeurs_exactes INTEGER NOT NULL DEFAULT 0 CHECK (valeurs_exactes IN (0, 1));

-- Les mêmes pour un article (vides : celles de la question).
ALTER TABLE articles_questions ADD COLUMN valeurs_standard TEXT CHECK (valeurs_standard IS NULL OR json_valid(valeurs_standard));
ALTER TABLE articles_questions ADD COLUMN valeurs_exactes INTEGER CHECK (valeurs_exactes IS NULL OR valeurs_exactes IN (0, 1));

-- Nouvelle action de configuration « ajuster_prix » (une formule en euros, signée) : la liste
-- des actions est une contrainte de la table, qui est donc reconstruite à l'identique.
CREATE TABLE regles_u3 (
    id                      INTEGER PRIMARY KEY,
    catalogue_id            INTEGER NOT NULL REFERENCES catalogues (id),
    nom                     TEXT    NOT NULL COLLATE NOCASE CHECK (length(trim(nom)) > 0),
    evenement               TEXT    NOT NULL CHECK (evenement IN ('configuration', 'calcul_prix', 'validation_devis')),
    priorite                INTEGER NOT NULL DEFAULT 0,
    actif                   INTEGER NOT NULL DEFAULT 1 CHECK (actif IN (0, 1)),
    condition               TEXT,             -- vide = toujours vraie
    action                  TEXT    NOT NULL,
    cible                   TEXT,             -- code de question ou d'article selon l'action
    expression              TEXT,
    message                 TEXT,             -- bloquer, avertir ; libellé d'un ajustement de prix
    bareme_id               INTEGER REFERENCES baremes (id),
    modele_configuration_id INTEGER REFERENCES modeles_configuration (id) ON DELETE CASCADE,
    CHECK ((action IN ('fixer_reponse', 'visibilite', 'ajouter_article', 'retirer_article', 'ajuster_prix') AND evenement = 'configuration')
        OR (action IN ('fixer_prix', 'remise_pourcent', 'remise_montant', 'quantite_offerte') AND evenement = 'calcul_prix')
        OR (action IN ('bloquer', 'avertir') AND evenement IN ('configuration', 'validation_devis'))),
    CHECK (action NOT IN ('bloquer', 'avertir') OR message IS NOT NULL),
    CHECK (action NOT IN ('fixer_reponse', 'visibilite', 'ajouter_article', 'retirer_article') OR cible IS NOT NULL),
    CHECK (action <> 'fixer_prix' OR expression IS NOT NULL OR bareme_id IS NOT NULL),
    CHECK (action <> 'ajuster_prix' OR expression IS NOT NULL)
);
INSERT INTO regles_u3 (id, catalogue_id, nom, evenement, priorite, actif, condition, action, cible, expression, message, bareme_id, modele_configuration_id)
     SELECT id, catalogue_id, nom, evenement, priorite, actif, condition, action, cible, expression, message, bareme_id, modele_configuration_id
       FROM regles;
DROP TABLE regles;
ALTER TABLE regles_u3 RENAME TO regles;
CREATE UNIQUE INDEX regles_nom ON regles (catalogue_id, nom);
CREATE INDEX regles_evenement ON regles (catalogue_id, evenement, priorite);
CREATE INDEX regles_modele ON regles (modele_configuration_id) WHERE modele_configuration_id IS NOT NULL;
CREATE INDEX regles_bareme ON regles (bareme_id) WHERE bareme_id IS NOT NULL;
