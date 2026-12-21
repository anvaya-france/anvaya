-- 0052 : horodatage du journal scellé chez des tiers (conformité anti-fraude, étape F7 ;
-- docs/conformite.md « Horodatage chez un tiers »).
--
-- Option de chaque société (préférence `conformite.horodatage`, active par défaut) : l'empreinte
-- de la tête du journal (32 octets, aucune donnée de vente ni de client) est envoyée à une
-- autorité d'horodatage RFC 3161 (FreeTSA, ou une autre choisie) et aux calendriers
-- OpenTimestamps (blockchain Bitcoin). Le jeton reçu est gardé ici et scellé au journal
-- (enregistrement `horodatage`). Une ligne ne se supprime jamais ; un jeton confirmé ne change
-- plus ; une preuve OpenTimestamps provisoire ne se remplace que par sa version confirmée.

CREATE TABLE horodatages (
    id              INTEGER PRIMARY KEY,
    -- Enregistrement du journal scellé dont l'empreinte est horodatée.
    numero          INTEGER NOT NULL,
    empreinte       TEXT    NOT NULL CHECK (length(empreinte) = 64),
    service         TEXT    NOT NULL CHECK (service IN ('rfc3161', 'opentimestamps')),
    -- Autorité RFC 3161, ou calendriers OpenTimestamps séparés par une espace.
    url             TEXT    NOT NULL,
    etat            TEXT    NOT NULL DEFAULT 'en_attente'
                    CHECK (etat IN ('en_attente', 'provisoire', 'confirme', 'echec')),
    demande_le      TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    obtenu_le       TEXT,
    -- Date attestée par le tiers : genTime du jeton RFC 3161, ou heure du bloc Bitcoin.
    date_attestee   TEXT,
    -- JSON : autorité et empreinte de son certificat, calendriers, hauteur et hash du bloc.
    detail          TEXT,
    -- TimeStampResp (DER) ou fichier de preuve OpenTimestamps (.ots).
    jeton           BLOB,
    tentatives      INTEGER NOT NULL DEFAULT 0,
    derniere_erreur TEXT,
    UNIQUE (numero, service, url)
);

CREATE INDEX horodatages_etat ON horodatages (etat);

CREATE TRIGGER horodatages_conserves BEFORE DELETE ON horodatages
BEGIN
    SELECT RAISE(ABORT, 'Un horodatage ne se supprime pas.');
END;

CREATE TRIGGER horodatages_figes BEFORE UPDATE ON horodatages
BEGIN
    SELECT RAISE(ABORT, 'Un horodatage confirmé ne change plus.')
     WHERE OLD.etat = 'confirme';
    SELECT RAISE(ABORT, 'L''objet d''un horodatage ne change pas.')
     WHERE NEW.numero <> OLD.numero OR NEW.empreinte <> OLD.empreinte
        OR NEW.service <> OLD.service OR NEW.url <> OLD.url;
    SELECT RAISE(ABORT, 'Un jeton d''horodatage ne se remplace que par sa version confirmée.')
     WHERE OLD.jeton IS NOT NULL AND NEW.jeton IS NOT OLD.jeton
       AND NOT (OLD.etat = 'provisoire' AND NEW.etat = 'confirme');
END;
