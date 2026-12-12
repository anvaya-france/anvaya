-- 0013 : barèmes (étape C3a). Les prix « pour tous les clients » (prix particuliers sans
-- liste de prix : prix par quantité, promotions) deviennent des barèmes du catalogue ;
-- prix_particuliers ne garde que les listes de prix des clients.
--
-- Extension du schéma fusionné (décision de l'utilisateur) : un barème ou une ligne de
-- grille peut être un pourcentage de remise sur le prix de base de l'article (`remise`,
-- centièmes de %), qui suit l'article quand son prix change. Entre plusieurs barèmes de
-- vente qui s'appliquent, le prix le plus bas l'emporte (docs/prix.md).

-- ---------------------------------------------------------------------------
-- Barèmes et lignes de grille recréés avec `remise` (tables encore vides : rien ne les
-- alimentait avant cette migration). Exactement une source de prix chacun.
-- ---------------------------------------------------------------------------
DROP TABLE grilles_prix_conditions;
DROP TABLE grilles_prix_lignes;
DROP TABLE baremes;

CREATE TABLE baremes (
    id           INTEGER PRIMARY KEY,
    catalogue_id INTEGER NOT NULL REFERENCES catalogues (id),
    code         TEXT    NOT NULL COLLATE NOCASE CHECK (length(trim(code)) > 0),
    nom          TEXT    NOT NULL CHECK (length(trim(nom)) > 0),
    sorte        TEXT    NOT NULL DEFAULT 'vente' CHECK (sorte IN ('vente', 'achat')),
    type         TEXT    NOT NULL DEFAULT 'public' CHECK (type IN ('public', 'promotion', 'autre')),
    prix_base    INTEGER CHECK (prix_base IS NULL OR prix_base >= 0),         -- 1/10 000 € HT pour prix_pour
    remise       INTEGER CHECK (remise IS NULL OR remise BETWEEN 0 AND 10000), -- % du prix de base de l'article
    prix_pour    INTEGER NOT NULL DEFAULT 1000 CHECK (prix_pour > 0),          -- millièmes
    prix_min     INTEGER CHECK (prix_min IS NULL OR prix_min >= 0),           -- 1/10 000 € HT, prix unitaire
    grille_id    INTEGER REFERENCES grilles_prix (id),
    debut        TEXT,                                                        -- AAAA-MM-JJ, inclus
    fin          TEXT,
    priorite     INTEGER NOT NULL DEFAULT 0,
    CHECK ((prix_base IS NOT NULL) + (remise IS NOT NULL) + (grille_id IS NOT NULL) = 1),
    CHECK (debut IS NULL OR fin IS NULL OR fin >= debut)
);
CREATE UNIQUE INDEX baremes_code ON baremes (catalogue_id, code);
CREATE INDEX baremes_sorte ON baremes (catalogue_id, sorte, type);
CREATE INDEX baremes_grille ON baremes (grille_id) WHERE grille_id IS NOT NULL;

-- Ligne de grille : un prix (pour prix_pour du barème), un % du prix de base de l'article,
-- ou une formule en unités courantes (ex. prix_base * largeur * hauteur / 1000000).
CREATE TABLE grilles_prix_lignes (
    id        INTEGER PRIMARY KEY,
    grille_id INTEGER NOT NULL REFERENCES grilles_prix (id) ON DELETE CASCADE,
    prix_base INTEGER CHECK (prix_base IS NULL OR prix_base >= 0),
    remise    INTEGER CHECK (remise IS NULL OR remise BETWEEN 0 AND 10000),
    formule   TEXT,
    priorite  INTEGER NOT NULL DEFAULT 0,
    -- un % seul, ou un prix et/ou une formule (la formule peut lire prix_base)
    CHECK ((remise IS NOT NULL AND prix_base IS NULL AND formule IS NULL)
        OR (remise IS NULL AND (prix_base IS NOT NULL OR formule IS NOT NULL)))
);
CREATE INDEX grilles_prix_lignes_grille ON grilles_prix_lignes (grille_id, priorite);

-- operande : référence du langage d'expression (quantite, client.tarif, largeur…) ;
-- valeur en unités courantes (pour « dans » : tableau JSON, ex. ["ob", "fixe"]). Bornes incluses.
CREATE TABLE grilles_prix_conditions (
    id         INTEGER PRIMARY KEY,
    ligne_id   INTEGER NOT NULL REFERENCES grilles_prix_lignes (id) ON DELETE CASCADE,
    operande   TEXT    NOT NULL CHECK (length(trim(operande)) > 0),
    operateur  TEXT    NOT NULL DEFAULT 'egal'
               CHECK (operateur IN ('egal', 'different', 'sup', 'sup_egal', 'inf', 'inf_egal', 'entre', 'dans')),
    valeur     TEXT    NOT NULL,
    valeur_max TEXT,
    CHECK (operateur <> 'entre' OR valeur_max IS NOT NULL)
);
CREATE INDEX grilles_prix_conditions_ligne ON grilles_prix_conditions (ligne_id, operande);

-- ---------------------------------------------------------------------------
-- Prix particuliers sans liste de prix → un barème chacun, dans le même ordre (les
-- égalités se départagent comme avant), avec le même libellé qu'à l'écran.
--   - daté → promotion, sinon public ;
--   - non daté, ou avec une quantité minimale → une grille d'une ligne « quantite >= N » ;
--   - prix → prix_base, remise → remise (sur la ligne de grille s'il y en a une).
-- ---------------------------------------------------------------------------
CREATE TEMP TABLE pp_sans_tarif AS
SELECT p.id, p.article_id, p.quantite_min, p.prix, p.remise, p.debut, p.fin,
       coalesce(p.libelle,
                CASE WHEN p.debut IS NOT NULL OR p.fin IS NOT NULL THEN 'Promotion'
                     ELSE 'Prix à partir de ' || (p.quantite_min / 1000)
                          || CASE WHEN p.quantite_min % 1000 = 0 THEN ''
                                  ELSE ',' || rtrim(printf('%03d', p.quantite_min % 1000), '0') END
                END) AS nom,
       (p.debut IS NULL AND p.fin IS NULL) OR p.quantite_min > 0 AS avec_grille,
       rtrim(rtrim(printf('%d.%03d', p.quantite_min / 1000, p.quantite_min % 1000), '0'), '.') AS seuil,
       row_number() OVER (ORDER BY p.article_id, p.ordre, p.id) AS rang
  FROM prix_particuliers p
 WHERE p.tarif_id IS NULL;

INSERT INTO grilles_prix (catalogue_id, code, nom)
SELECT (SELECT id FROM catalogues WHERE type = 'propre'), 'PP' || id, nom FROM pp_sans_tarif WHERE avec_grille ORDER BY rang;

INSERT INTO grilles_prix_lignes (grille_id, prix_base, remise, priorite)
SELECT g.id, s.prix, s.remise, 0
  FROM pp_sans_tarif s JOIN grilles_prix g ON g.code = 'PP' || s.id
 WHERE s.avec_grille ORDER BY s.rang;

INSERT INTO grilles_prix_conditions (ligne_id, operande, operateur, valeur)
SELECT l.id, 'quantite', 'sup_egal', s.seuil
  FROM pp_sans_tarif s
  JOIN grilles_prix g ON g.code = 'PP' || s.id
  JOIN grilles_prix_lignes l ON l.grille_id = g.id
 WHERE s.avec_grille ORDER BY s.rang;

INSERT INTO baremes (catalogue_id, code, nom, sorte, type, prix_base, remise, grille_id, debut, fin, priorite)
SELECT (SELECT id FROM catalogues WHERE type = 'propre'), 'PP' || s.id, s.nom, 'vente',
       CASE WHEN s.debut IS NOT NULL OR s.fin IS NOT NULL THEN 'promotion' ELSE 'public' END,
       CASE WHEN s.avec_grille THEN NULL ELSE s.prix END,
       CASE WHEN s.avec_grille THEN NULL ELSE s.remise END,
       g.id, s.debut, s.fin, 0
  FROM pp_sans_tarif s LEFT JOIN grilles_prix g ON g.code = 'PP' || s.id
 ORDER BY s.rang;

INSERT INTO articles_baremes (article_id, bareme_id)
SELECT s.article_id, b.id FROM pp_sans_tarif s JOIN baremes b ON b.code = 'PP' || s.id ORDER BY s.rang;

DROP TABLE pp_sans_tarif;

-- ---------------------------------------------------------------------------
-- Familles : le coefficient et le taux de TVA sont désormais hérités par les articles qui
-- ne les fixent pas. Une famille qui avait un coefficient propose le mode « coefficient »
-- (les articles existants gardent leurs propres valeurs : aucun prix ne change).
-- ---------------------------------------------------------------------------
UPDATE familles_articles SET mode_prix = 'coefficient' WHERE coefficient IS NOT NULL AND mode_prix IS NULL;

-- ---------------------------------------------------------------------------
-- Prix particuliers : listes de prix des clients seulement (tarif obligatoire).
-- ---------------------------------------------------------------------------
CREATE TABLE prix_particuliers_nouveau (
    id           INTEGER PRIMARY KEY,
    article_id   INTEGER NOT NULL REFERENCES articles (id) ON DELETE CASCADE,
    tarif_id     INTEGER NOT NULL REFERENCES tarifs (id),
    quantite_min INTEGER NOT NULL DEFAULT 0 CHECK (quantite_min >= 0),
    prix         INTEGER CHECK (prix IS NULL OR prix >= 0),
    remise       INTEGER CHECK (remise IS NULL OR remise BETWEEN 1 AND 10000),
    debut        TEXT,   -- AAAA-MM-JJ
    fin          TEXT,
    libelle      TEXT,
    ordre        INTEGER NOT NULL DEFAULT 0,
    CHECK ((prix IS NULL) <> (remise IS NULL)),
    CHECK (fin IS NULL OR debut IS NULL OR fin >= debut)
);
INSERT INTO prix_particuliers_nouveau (id, article_id, tarif_id, quantite_min, prix, remise, debut, fin, libelle, ordre)
SELECT id, article_id, tarif_id, quantite_min, prix, remise, debut, fin, libelle, ordre
  FROM prix_particuliers WHERE tarif_id IS NOT NULL;
DROP TABLE prix_particuliers;
ALTER TABLE prix_particuliers_nouveau RENAME TO prix_particuliers;
CREATE UNIQUE INDEX prix_particuliers_unique
    ON prix_particuliers (article_id, tarif_id, quantite_min, coalesce(debut, ''), coalesce(fin, ''));
CREATE INDEX prix_particuliers_tarif ON prix_particuliers (tarif_id);
