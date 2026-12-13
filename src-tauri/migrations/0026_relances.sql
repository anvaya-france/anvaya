-- 0026 : relances des factures impayées (phase 6C).
--
-- Trois niveaux (rappel, relance, mise en demeure) proposés d'après le retard ; chaque relance
-- envoyée est figée (texte, montants, factures) et ne se modifie ni ne se supprime. Pénalités
-- de retard et indemnité forfaitaire (art. L441-10 et D441-5 du Code de commerce) calculées pour
-- les clients professionnels. Règles : docs/relances.md.

CREATE TABLE parametres_relances (
    id                   INTEGER PRIMARY KEY CHECK (id = 1),
    -- Taux annuel des pénalités de retard, en centièmes de pourcent (8,25 % : 3 × le taux
    -- d'intérêt légal des professionnels au 2e semestre 2026), à mettre à jour chaque semestre.
    taux_penalites       INTEGER NOT NULL DEFAULT 825 CHECK (taux_penalites BETWEEN 0 AND 10000),
    -- Indemnité forfaitaire de 40 € par facture (clients professionnels).
    indemnite            INTEGER NOT NULL DEFAULT 1 CHECK (indemnite IN (0, 1)),
    -- Délai laissé au client dans la relance (date limite = date de la relance + ce délai).
    delai_paiement_jours INTEGER NOT NULL DEFAULT 8 CHECK (delai_paiement_jours BETWEEN 0 AND 90),
    -- Pas de relance en dessous de ce reste dû (centimes).
    montant_minimum      INTEGER NOT NULL DEFAULT 0 CHECK (montant_minimum >= 0),
    -- Écart minimal entre deux relances d'un même client.
    intervalle_min_jours INTEGER NOT NULL DEFAULT 10 CHECK (intervalle_min_jours BETWEEN 0 AND 365),
    -- Email du relevé de compte (étape 6D).
    objet_releve         TEXT    NOT NULL DEFAULT 'Relevé de compte : {entreprise}',
    corps_releve         TEXT    NOT NULL DEFAULT '{formule}

Veuillez trouver ci-joint le relevé de votre compte.

{signature}'
);
INSERT INTO parametres_relances (id, indemnite) SELECT 1, indemnite_recouvrement FROM parametres_documents WHERE id = 1;
INSERT INTO parametres_relances (id) SELECT 1 WHERE NOT EXISTS (SELECT 1 FROM parametres_relances);

CREATE TABLE niveaux_relance (
    niveau           INTEGER PRIMARY KEY CHECK (niveau BETWEEN 1 AND 3),
    libelle          TEXT    NOT NULL CHECK (length(trim(libelle)) > 0),
    -- Jours de retard (après l'échéance) à partir desquels ce niveau est proposé.
    delai_jours      INTEGER NOT NULL CHECK (delai_jours BETWEEN 0 AND 365),
    canal            TEXT    NOT NULL CHECK (canal IN ('email', 'lettre')),
    objet_lettre     TEXT    NOT NULL,
    corps_lettre     TEXT    NOT NULL,
    objet_email      TEXT    NOT NULL,
    corps_email      TEXT    NOT NULL,
    -- Joindre les PDF des factures à l'email.
    joindre_factures INTEGER NOT NULL DEFAULT 1 CHECK (joindre_factures IN (0, 1)),
    -- Pénalités et indemnité réclamées (clients professionnels).
    penalites        INTEGER NOT NULL DEFAULT 0 CHECK (penalites IN (0, 1)),
    -- « Lettre recommandée avec accusé de réception » imprimé sur la lettre.
    recommande       INTEGER NOT NULL DEFAULT 0 CHECK (recommande IN (0, 1))
);

INSERT INTO niveaux_relance (niveau, libelle, delai_jours, canal, objet_lettre, corps_lettre, objet_email, corps_email,
                             joindre_factures, penalites, recommande) VALUES
(1, 'Rappel de paiement', 7, 'email', 'Rappel de paiement',
'{formule}

Sauf erreur ou omission de notre part, nous n''avons pas encore reçu le règlement des factures suivantes, arrivées à échéance :

{tableau}

Il s''agit sans doute d''un simple oubli. Nous vous remercions de bien vouloir régler la somme de {montant_du} avant le {date_limite}. Si votre paiement nous est parvenu entre-temps, merci de ne pas tenir compte de ce courrier.

Nous restons à votre disposition pour toute question et vous prions d''agréer nos salutations distinguées.',
'Rappel de paiement : {entreprise}',
'{formule}

Sauf erreur de notre part, les factures suivantes sont arrivées à échéance et restent à régler :

{liste_factures}

Total restant dû : {montant_du}.

Il s''agit sans doute d''un simple oubli : pourriez-vous procéder au règlement avant le {date_limite} ? Si votre paiement est déjà parti, merci de ne pas tenir compte de ce message.

{signature}',
1, 0, 0),
(2, 'Relance', 21, 'email', 'Relance : factures impayées',
'{formule}

Malgré notre précédent rappel, les factures suivantes restent impayées à ce jour :

{tableau}

{paragraphe_penalites}

Nous vous demandons de régler la somme de {total_reclame} au plus tard le {date_limite}. À défaut, nous serons contraints de vous adresser une mise en demeure.

Veuillez agréer nos salutations distinguées.',
'Relance : factures impayées, {entreprise}',
'{formule}

Malgré notre précédent rappel, les factures suivantes restent impayées :

{liste_factures}

Restant dû : {montant_du}.
{paragraphe_penalites}

Merci de régler la somme de {total_reclame} au plus tard le {date_limite}.

{signature}',
1, 1, 0),
(3, 'Mise en demeure', 35, 'lettre', 'Mise en demeure de payer',
'{formule}

Malgré nos relances, les factures suivantes demeurent impayées :

{tableau}

{paragraphe_penalites}

Par la présente, nous vous mettons en demeure de nous régler la somme de {total_reclame} au plus tard le {date_limite}.

À défaut de paiement à cette date, nous engagerons sans autre avis une procédure de recouvrement (injonction de payer), dont les frais resteront à votre charge.

Veuillez agréer nos salutations distinguées.',
'Mise en demeure de payer : {entreprise}',
'{formule}

Vous trouverez ci-joint notre mise en demeure de payer la somme de {total_reclame} au plus tard le {date_limite}, pour les factures suivantes :

{liste_factures}

{signature}',
1, 1, 1);

-- Suivi d'une échéance : litige (pas de relance), nouvelle date convenue avec le client (le
-- retard et les pénalités partent d'elle ; la date de la facture ne change pas), commentaire.
ALTER TABLE echeances_clients ADD COLUMN litige INTEGER NOT NULL DEFAULT 0 CHECK (litige IN (0, 1));
ALTER TABLE echeances_clients ADD COLUMN motif_litige TEXT;
ALTER TABLE echeances_clients ADD COLUMN date_report TEXT;
ALTER TABLE echeances_clients ADD COLUMN motif_report TEXT;
ALTER TABLE echeances_clients ADD COLUMN remarque TEXT;

-- Client à ne pas relancer (accord de paiement, contentieux confié à un tiers…).
ALTER TABLE clients ADD COLUMN relances_suspendues INTEGER NOT NULL DEFAULT 0 CHECK (relances_suspendues IN (0, 1));
ALTER TABLE clients ADD COLUMN motif_suspension TEXT;

-- Relances faites (lettre, email ou appel), figées.
CREATE TABLE relances (
    id             INTEGER PRIMARY KEY,
    numero         TEXT    NOT NULL UNIQUE,
    client_id      INTEGER NOT NULL REFERENCES clients (id),
    niveau         INTEGER NOT NULL CHECK (niveau BETWEEN 1 AND 3),
    date           TEXT    NOT NULL,
    canal          TEXT    NOT NULL CHECK (canal IN ('lettre', 'email', 'telephone')),
    -- Adresses email, ou adresse postale de la lettre.
    destinataire   TEXT,
    objet          TEXT    NOT NULL,
    corps          TEXT    NOT NULL,
    -- Appel : ce qui a été convenu.
    note           TEXT,
    total_du       INTEGER NOT NULL,
    penalites      INTEGER NOT NULL DEFAULT 0,
    indemnites     INTEGER NOT NULL DEFAULT 0,
    taux_penalites INTEGER NOT NULL DEFAULT 0,
    date_limite    TEXT,
    -- Données de la lettre (JSON pour modeles/lettre.typ), pour réimprimer plusieurs lettres ensemble.
    donnees        TEXT,
    -- Email : à envoyer, envoyé, échec (une relance par email peut être renvoyée).
    statut_envoi   TEXT    CHECK (statut_envoi IN ('a_envoyer', 'envoye', 'echec')),
    erreur_envoi   TEXT,
    envoi_email_id INTEGER,
    cree_le        TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    CHECK ((canal = 'email') = (statut_envoi IS NOT NULL))
);
CREATE INDEX relances_client ON relances (client_id, date);

CREATE TRIGGER relances_figees BEFORE UPDATE OF numero, client_id, niveau, date, canal, destinataire, objet, corps, note,
                                               total_du, penalites, indemnites, taux_penalites, date_limite, donnees ON relances
BEGIN
    SELECT RAISE(ABORT, 'Une relance faite ne se modifie pas.');
END;

CREATE TRIGGER relances_conservees BEFORE DELETE ON relances
BEGIN
    SELECT RAISE(ABORT, 'Une relance faite ne se supprime pas.');
END;

-- Échéances relancées, avec ce qui restait dû à la date de la relance.
CREATE TABLE relances_lignes (
    relance_id   INTEGER NOT NULL REFERENCES relances (id),
    echeance_id  INTEGER NOT NULL REFERENCES echeances_clients (id),
    reste        INTEGER NOT NULL,
    jours_retard INTEGER NOT NULL,
    penalites    INTEGER NOT NULL DEFAULT 0,
    indemnite    INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (relance_id, echeance_id)
);
CREATE INDEX relances_lignes_echeance ON relances_lignes (echeance_id);

CREATE TRIGGER relances_lignes_figees BEFORE UPDATE ON relances_lignes
BEGIN
    SELECT RAISE(ABORT, 'Une relance faite ne se modifie pas.');
END;

CREATE TRIGGER relances_lignes_conservees BEFORE DELETE ON relances_lignes
BEGIN
    SELECT RAISE(ABORT, 'Une relance faite ne se supprime pas.');
END;
