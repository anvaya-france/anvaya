-- 0025 : chèques remis en banque, règlements rejetés, remboursements (phase 6B).
--
-- Un chèque reçu attend sa remise en banque (compte 5112). Le bordereau de remise est un
-- brouillon (supprimable) jusqu'à sa validation : il reçoit alors son numéro, ses chèques
-- reçoivent la banque, et plus rien ne change. Règles : docs/reglements.md.

CREATE TABLE remises_cheques (
    id         INTEGER PRIMARY KEY,
    -- Attribué à la validation : un brouillon supprimé ne laisse pas de trou.
    numero     TEXT    UNIQUE,
    date       TEXT    NOT NULL,
    banque_id  INTEGER NOT NULL REFERENCES banques (id),
    etat       TEXT    NOT NULL DEFAULT 'brouillon' CHECK (etat IN ('brouillon', 'validee')),
    remarque   TEXT,
    cree_le    TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    valide_le  TEXT,
    CHECK (etat = 'brouillon' OR (numero IS NOT NULL AND valide_le IS NOT NULL))
);

CREATE TRIGGER remises_cheques_validee_maj BEFORE UPDATE ON remises_cheques WHEN OLD.etat = 'validee'
BEGIN
    SELECT RAISE(ABORT, 'Une remise de chèques validée ne se modifie plus.');
END;

CREATE TRIGGER remises_cheques_validee_suppr BEFORE DELETE ON remises_cheques WHEN OLD.etat = 'validee'
BEGIN
    SELECT RAISE(ABORT, 'Une remise de chèques validée ne se supprime pas.');
END;

-- Bordereau du chèque ; supprimer un brouillon libère ses chèques.
ALTER TABLE reglements_clients ADD COLUMN remise_id INTEGER REFERENCES remises_cheques (id) ON DELETE SET NULL;
CREATE INDEX reglements_clients_remise ON reglements_clients (remise_id) WHERE remise_id IS NOT NULL;

-- Seul un chèque reçu, non rejeté, va sur un bordereau ; jamais sur un bordereau déjà validé.
CREATE TRIGGER reglements_clients_sur_remise BEFORE UPDATE OF remise_id ON reglements_clients
WHEN NEW.remise_id IS NOT NULL AND NEW.remise_id IS NOT OLD.remise_id
BEGIN
    SELECT RAISE(ABORT, 'Seul un chèque reçu, non rejeté, se remet en banque.')
     WHERE NEW.moyen <> 'cheque' OR NEW.sens <> 'encaissement' OR NEW.date_rejet IS NOT NULL;
    SELECT RAISE(ABORT, 'Cette remise de chèques est déjà validée.')
     WHERE EXISTS (SELECT 1 FROM remises_cheques r WHERE r.id = NEW.remise_id AND r.etat = 'validee');
END;

-- Un chèque remis en banque ne change plus (seuls son rejet et sa remarque le peuvent).
CREATE TRIGGER reglements_clients_remis BEFORE UPDATE ON reglements_clients
WHEN EXISTS (SELECT 1 FROM remises_cheques r WHERE r.id = OLD.remise_id AND r.etat = 'validee')
 AND (NEW.montant IS NOT OLD.montant OR NEW.date IS NOT OLD.date OR NEW.moyen IS NOT OLD.moyen
      OR NEW.client_id IS NOT OLD.client_id OR NEW.banque_id IS NOT OLD.banque_id OR NEW.reference IS NOT OLD.reference
      OR NEW.tireur IS NOT OLD.tireur OR NEW.banque_emettrice IS NOT OLD.banque_emettrice
      OR NEW.deposer_apres_le IS NOT OLD.deposer_apres_le OR NEW.remise_id IS NOT OLD.remise_id OR NEW.sens IS NOT OLD.sens)
BEGIN
    SELECT RAISE(ABORT, 'Ce chèque est remis en banque : il ne se modifie plus.');
END;

CREATE TRIGGER reglements_clients_remis_suppr BEFORE DELETE ON reglements_clients
WHEN EXISTS (SELECT 1 FROM remises_cheques r WHERE r.id = OLD.remise_id AND r.etat = 'validee')
BEGIN
    SELECT RAISE(ABORT, 'Ce chèque est remis en banque : il ne se supprime pas.');
END;

-- Un rejet est définitif.
CREATE TRIGGER reglements_clients_rejet BEFORE UPDATE OF date_rejet ON reglements_clients
WHEN OLD.date_rejet IS NOT NULL AND NEW.date_rejet IS NOT OLD.date_rejet
BEGIN
    SELECT RAISE(ABORT, 'Un règlement rejeté le reste.');
END;

-- PDF qui ne sont pas des documents de vente : bordereaux de remise, reçus de paiement, puis
-- lettres de relance (6C) et relevés (6D). Comme `documents_fichiers` : jamais modifiés ni supprimés.
CREATE TABLE fichiers_pieces (
    id          INTEGER PRIMARY KEY,
    objet_type  TEXT    NOT NULL CHECK (objet_type IN ('remise_cheques', 'recu', 'relance', 'releve')),
    objet_id    INTEGER NOT NULL,
    version     INTEGER NOT NULL,
    nom_fichier TEXT    NOT NULL,
    sha256      TEXT    NOT NULL,
    taille      INTEGER NOT NULL,
    contenu     BLOB    NOT NULL,
    modele      TEXT    NOT NULL,
    cree_le     TEXT    NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    UNIQUE (objet_type, objet_id, version)
);
CREATE INDEX fichiers_pieces_objet ON fichiers_pieces (objet_type, objet_id, sha256);

CREATE TRIGGER fichiers_pieces_fixes BEFORE UPDATE ON fichiers_pieces
BEGIN
    SELECT RAISE(ABORT, 'Un fichier archivé ne se modifie pas.');
END;

CREATE TRIGGER fichiers_pieces_conserves BEFORE DELETE ON fichiers_pieces
BEGIN
    SELECT RAISE(ABORT, 'Un fichier archivé ne se supprime pas.');
END;

INSERT INTO sequences (cle, format, remise_a_zero) VALUES
    ('remise_cheques', 'RC{AAAA}-{N:4}', 'annuelle'),
    ('remboursement_client', 'RB{AAAA}-{N:4}', 'annuelle')
ON CONFLICT (cle) DO NOTHING;
