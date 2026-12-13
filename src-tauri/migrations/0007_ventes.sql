-- 0007 : documents de vente - devis, commandes clients, bons de livraison, factures, avoirs.
--
-- Une seule paire de tables pour les cinq types : transformer un document en un autre
-- (devis → commande → bon de livraison → facture) revient à copier ses lignes, en gardant
-- le lien vers la ligne d'origine (ligne_source_id) et vers la ligne suivie (ligne_pilote_id :
-- la ligne de commande ou de devis dont on calcule le reste à livrer ou à facturer).
--
-- Une facture ou un avoir émis ne se modifie plus jamais (art. 242 nonies A, annexe II du CGI) :
-- des déclencheurs refusent toute modification ou suppression de l'en-tête, des lignes et du
-- récapitulatif de TVA. Tout ce qui doit figurer sur le document émis est donc écrit AVANT le
-- passage à l'état « emis », dans la même transaction. Une future reconstruction de ces tables
-- doit recréer ces déclencheurs.

CREATE TABLE documents_vente (
    id                     INTEGER PRIMARY KEY,
    type                   TEXT    NOT NULL
                           CHECK (type IN ('devis', 'commande_client', 'bon_livraison', 'facture', 'avoir')),
    nature                 TEXT    NOT NULL DEFAULT 'standard'
                           CHECK (nature IN ('standard', 'acompte', 'situation', 'solde')),
    -- Attribué à la création (devis, commande, bon de livraison) ou à l'émission (facture, avoir).
    numero                 TEXT,
    date                   TEXT    NOT NULL,
    etat                   TEXT    NOT NULL,
    client_id              INTEGER NOT NULL REFERENCES clients (id),

    -- Client tel qu'il était à la création du document.
    client_code            TEXT    NOT NULL,
    client_nom             TEXT    NOT NULL,
    client_type            TEXT    NOT NULL,
    client_siret           TEXT,
    client_tva             TEXT,
    adresse_facturation_id INTEGER,          -- simple repère, pas une clé étrangère
    adresse_facturation    TEXT,             -- texte multi-lignes
    adresse_chantier_id    INTEGER,
    adresse_chantier       TEXT,             -- lieu des travaux / adresse de livraison
    contact_id             INTEGER,
    contact                TEXT,

    -- En-tête
    objet                  TEXT,
    reference_client       TEXT,             -- n° de commande du client
    commercial_id          INTEGER REFERENCES commerciaux (id),
    tarif_id               INTEGER REFERENCES tarifs (id),
    categorie_comptable_id INTEGER REFERENCES categories_comptables (id),
    taux_tva_defaut_id     INTEGER REFERENCES taux_tva (id),
    condition_paiement_id  INTEGER REFERENCES conditions_paiement (id),
    condition_paiement     TEXT,             -- libellé figé
    date_echeance          TEXT,

    -- Devis
    date_validite          TEXT,
    date_debut_travaux     TEXT,
    duree_travaux          TEXT,
    hors_etablissement     INTEGER NOT NULL DEFAULT 0 CHECK (hors_etablissement IN (0, 1)),
    gestion_dechets        TEXT,
    acompte_pourcent       INTEGER CHECK (acompte_pourcent IS NULL OR acompte_pourcent BETWEEN 0 AND 10000),
    date_acceptation       TEXT,
    motif_refus            TEXT,

    -- Facture
    date_livraison         TEXT,             -- date de la livraison ou de l'exécution des travaux
    categorie_operation    TEXT CHECK (categorie_operation IS NULL OR categorie_operation IN ('biens', 'services', 'mixte')),
    remise_type            TEXT    NOT NULL DEFAULT 'aucune' CHECK (remise_type IN ('aucune', 'pourcentage', 'montant')),
    remise_valeur          INTEGER NOT NULL DEFAULT 0 CHECK (remise_valeur >= 0),
    -- Retenue de garantie : 5 % au plus (loi n° 71-584 du 16 juillet 1971).
    retenue_pourcent       INTEGER NOT NULL DEFAULT 0 CHECK (retenue_pourcent BETWEEN 0 AND 500),
    date_echeance_retenue  TEXT,
    situation_numero       INTEGER CHECK (situation_numero IS NULL OR situation_numero >= 1),

    -- Avoir
    facture_origine_id     INTEGER REFERENCES documents_vente (id),
    nature_avoir           TEXT CHECK (nature_avoir IS NULL OR nature_avoir IN ('annulation', 'partiel')),

    -- Textes
    introduction           TEXT,
    pied                   TEXT,
    notes_internes         TEXT,

    -- Totaux, en centimes (recalculés à chaque enregistrement par commun::calcul).
    total_brut_ht          INTEGER NOT NULL DEFAULT 0,
    remise_ht              INTEGER NOT NULL DEFAULT 0,
    total_deductions_ht    INTEGER NOT NULL DEFAULT 0,
    total_ht               INTEGER NOT NULL DEFAULT 0,
    total_tva              INTEGER NOT NULL DEFAULT 0,
    total_ttc              INTEGER NOT NULL DEFAULT 0,
    retenue_garantie       INTEGER NOT NULL DEFAULT 0,
    net_a_payer            INTEGER NOT NULL DEFAULT 0,
    total_cout             INTEGER NOT NULL DEFAULT 0,

    -- Figés à la finalisation d'un devis ou à l'émission d'une facture (JSON).
    mentions               TEXT,
    emetteur               TEXT,
    emis_le                TEXT,

    cree_le                TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    modifie_le             TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),

    CHECK (
        (type = 'devis' AND etat IN ('en_cours', 'en_attente', 'accepte', 'refuse'))
        OR (type = 'commande_client' AND etat IN ('en_cours', 'cloturee', 'annulee'))
        OR (type = 'bon_livraison' AND etat IN ('brouillon', 'valide'))
        OR (type IN ('facture', 'avoir') AND etat IN ('brouillon', 'emis'))
    ),
    CHECK (numero IS NOT NULL OR (type IN ('facture', 'avoir') AND etat = 'brouillon')),
    CHECK (nature = 'standard' OR type = 'facture'),
    CHECK ((type = 'avoir') = (nature_avoir IS NOT NULL)),
    CHECK (date_validite IS NULL OR date_validite >= date)
);
CREATE UNIQUE INDEX documents_vente_numero ON documents_vente (type, numero) WHERE numero IS NOT NULL;
CREATE INDEX documents_vente_client ON documents_vente (client_id);
CREATE INDEX documents_vente_type_date ON documents_vente (type, date);
CREATE INDEX documents_vente_origine ON documents_vente (facture_origine_id) WHERE facture_origine_id IS NOT NULL;

CREATE TABLE documents_vente_lignes (
    id                 INTEGER PRIMARY KEY,
    document_id        INTEGER NOT NULL REFERENCES documents_vente (id) ON DELETE CASCADE,
    ordre              INTEGER NOT NULL,
    type               TEXT    NOT NULL
                       CHECK (type IN ('article', 'libre', 'titre', 'sous_total', 'texte', 'deduction')),
    article_id         INTEGER REFERENCES articles (id),
    code               TEXT,
    designation        TEXT    NOT NULL DEFAULT '',
    description        TEXT,
    unite              TEXT,
    nature             TEXT,             -- nature de l'article (catégorie de l'opération)
    quantite           INTEGER NOT NULL DEFAULT 0,     -- millièmes
    prix_unitaire      INTEGER NOT NULL DEFAULT 0,     -- 1/10 000 € HT
    remise             INTEGER NOT NULL DEFAULT 0 CHECK (remise BETWEEN 0 AND 10000),
    taux_tva_id        INTEGER REFERENCES taux_tva (id),
    taux_tva           INTEGER NOT NULL DEFAULT 0 CHECK (taux_tva BETWEEN 0 AND 10000),
    cout_unitaire      INTEGER,                        -- 1/10 000 € (marge)
    montant            INTEGER,                        -- HT imposé, centimes (situation, acompte, déduction)
    tva                INTEGER,                        -- TVA imposée, centimes (déduction)
    avancement         INTEGER CHECK (avancement IS NULL OR avancement BETWEEN 0 AND 10000),
    total_ht           INTEGER,                        -- centimes ; vide pour un titre ou un texte
    ligne_source_id    INTEGER REFERENCES documents_vente_lignes (id),
    ligne_pilote_id    INTEGER REFERENCES documents_vente_lignes (id),
    document_deduit_id INTEGER REFERENCES documents_vente (id),
    compte_vente       TEXT    REFERENCES comptes (numero),   -- figé à l'émission
    CHECK (type <> 'article' OR article_id IS NOT NULL),
    CHECK (type <> 'deduction' OR (montant IS NOT NULL AND tva IS NOT NULL AND document_deduit_id IS NOT NULL))
);
CREATE INDEX documents_vente_lignes_document ON documents_vente_lignes (document_id, ordre);
CREATE INDEX documents_vente_lignes_source ON documents_vente_lignes (ligne_source_id) WHERE ligne_source_id IS NOT NULL;
CREATE INDEX documents_vente_lignes_pilote ON documents_vente_lignes (ligne_pilote_id) WHERE ligne_pilote_id IS NOT NULL;
CREATE INDEX documents_vente_lignes_article ON documents_vente_lignes (article_id) WHERE article_id IS NOT NULL;
CREATE INDEX documents_vente_lignes_deduit ON documents_vente_lignes (document_deduit_id) WHERE document_deduit_id IS NOT NULL;

-- Récapitulatif de TVA de chaque document (déductions d'acomptes, comptabilité, déclaration).
CREATE TABLE documents_vente_tva (
    document_id   INTEGER NOT NULL REFERENCES documents_vente (id) ON DELETE CASCADE,
    ordre         INTEGER NOT NULL,
    taux_tva_id   INTEGER REFERENCES taux_tva (id),
    taux_tva      INTEGER NOT NULL,
    libelle       TEXT,
    base_ht       INTEGER NOT NULL,
    remise        INTEGER NOT NULL,
    deduction_ht  INTEGER NOT NULL,
    deduction_tva INTEGER NOT NULL,
    net_ht        INTEGER NOT NULL,
    tva           INTEGER NOT NULL,
    PRIMARY KEY (document_id, ordre)
);

-- Inaltérabilité des factures et avoirs émis.
CREATE TRIGGER documents_vente_emis_maj BEFORE UPDATE ON documents_vente
WHEN OLD.etat = 'emis'
BEGIN
    SELECT RAISE(ABORT, 'Un document émis ne peut pas être modifié : établissez un avoir.');
END;
CREATE TRIGGER documents_vente_emis_suppr BEFORE DELETE ON documents_vente
WHEN OLD.etat = 'emis'
BEGIN
    SELECT RAISE(ABORT, 'Un document émis ne peut pas être modifié : établissez un avoir.');
END;

CREATE TRIGGER documents_vente_lignes_emis_ajout BEFORE INSERT ON documents_vente_lignes
WHEN (SELECT etat FROM documents_vente WHERE id = NEW.document_id) = 'emis'
BEGIN
    SELECT RAISE(ABORT, 'Un document émis ne peut pas être modifié : établissez un avoir.');
END;
CREATE TRIGGER documents_vente_lignes_emis_maj BEFORE UPDATE ON documents_vente_lignes
WHEN (SELECT etat FROM documents_vente WHERE id = OLD.document_id) = 'emis'
  OR (SELECT etat FROM documents_vente WHERE id = NEW.document_id) = 'emis'
BEGIN
    SELECT RAISE(ABORT, 'Un document émis ne peut pas être modifié : établissez un avoir.');
END;
CREATE TRIGGER documents_vente_lignes_emis_suppr BEFORE DELETE ON documents_vente_lignes
WHEN (SELECT etat FROM documents_vente WHERE id = OLD.document_id) = 'emis'
BEGIN
    SELECT RAISE(ABORT, 'Un document émis ne peut pas être modifié : établissez un avoir.');
END;

CREATE TRIGGER documents_vente_tva_emis_ajout BEFORE INSERT ON documents_vente_tva
WHEN (SELECT etat FROM documents_vente WHERE id = NEW.document_id) = 'emis'
BEGIN
    SELECT RAISE(ABORT, 'Un document émis ne peut pas être modifié : établissez un avoir.');
END;
CREATE TRIGGER documents_vente_tva_emis_maj BEFORE UPDATE ON documents_vente_tva
WHEN (SELECT etat FROM documents_vente WHERE id = OLD.document_id) = 'emis'
  OR (SELECT etat FROM documents_vente WHERE id = NEW.document_id) = 'emis'
BEGIN
    SELECT RAISE(ABORT, 'Un document émis ne peut pas être modifié : établissez un avoir.');
END;
CREATE TRIGGER documents_vente_tva_emis_suppr BEFORE DELETE ON documents_vente_tva
WHEN (SELECT etat FROM documents_vente WHERE id = OLD.document_id) = 'emis'
BEGIN
    SELECT RAISE(ABORT, 'Un document émis ne peut pas être modifié : établissez un avoir.');
END;

-- Gestion des déchets de chantier : mention obligatoire des devis de travaux
-- (art. L541-21-2-3 du Code de l'environnement), proposée sur chaque nouveau devis.
ALTER TABLE parametres_documents ADD COLUMN mention_dechets TEXT NOT NULL DEFAULT '';
