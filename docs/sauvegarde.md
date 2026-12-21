# Sauvegardes (Paramètres › Sauvegarde)

Code : `src-tauri/src/sauvegarde/` ; écran : `src/app/pages/sauvegarde/`.

## Sauvegardes locales

- **Manuelle** : « Enregistrer une sauvegarde… », vers un fichier choisi (clé USB, NAS).
- **Automatiques** (`auto-AAAA-MM-JJ-HHMMSS.sqlite`, dossier des sauvegardes de la société) : à la
  fermeture si des données ont changé, au démarrage si la dernière a plus de 7 jours, et sur
  « Sauvegarder maintenant » ; les N dernières sont gardées (10 par défaut).
- **Copies de sécurité** avant une restauration, une mise à jour, un import, une validation
  comptable, une opération sur les prix.
- Une sauvegarde est une copie cohérente (`VACUUM INTO`). Aucun secret (mots de passe, jetons) n'y
  est : ils restent dans le coffre Windows.
- **Restauration** : toujours tracée (conformité anti-fraude, [conformite.md](conformite.md)
  « Restauration ») : même société exigée, motif si des ventes ou des règlements seraient écartés.

## Sauvegardes hors site

Deux façons, cumulables, de garder une copie hors de l'ordinateur :

| | Google Drive | Serveurs FTPS et SFTP |
|---|---|---|
| Où | le Drive de l'utilisateur, dossier `anvaya - Sauvegardes[ - <société>]` | le serveur de l'utilisateur ou de son expert-comptable |
| Sauvegardes | chiffrées si le chiffrement est activé | **toujours chiffrées** |
| Archives fiscales | non (seules les sauvegardes de la base y partent) | envoyées telles quelles (signées), si la case est cochée |
| Restauration | oui | oui |

**Phrase secrète des sauvegardes hors site** (« Chiffrement avant envoi », bloc Google Drive) :
une seule phrase, dans le coffre Windows, sert à Google Drive et aux serveurs. Format ouvert
[`age`](https://age-encryption.org) (`.sqlite.age`, ChaCha20-Poly1305, phrase dérivée par scrypt) :
le fichier se déchiffre même sans anvaya (`age -d`). Sans elle, un serveur ne peut recevoir que les
archives fiscales.

## Serveurs FTPS et SFTP (destinations hors site)

Code : `src-tauri/src/sauvegarde/destinations/` (`mod.rs` : enregistrement, envoi, rotation ;
`ftps.rs` ; `sftp.rs` ; `transport.rs` : l'interface commune et un faux serveur pour les tests).

**Enregistrement.** Préférence de la société `sauvegarde.destinations` (dans ses sauvegardes, non
reprise par la copie d'une société) : nom, protocole, serveur, port, mode FTPS, identifiant,
dossier distant, ce qui part (sauvegardes, archives fiscales), nombre de sauvegardes gardées,
fichier de clé privée (SFTP), empreinte du serveur, dernier envoi, dernière erreur, fichiers en
attente. Le mot de passe et la phrase de la clé privée vont dans le coffre Windows
(`destination#<id>#<base>`), jamais dans la base. La clé privée elle-même reste dans son fichier
(le coffre de Windows limite la taille d'un secret ; une clé RSA 4096 la dépasse).

**Protocoles.**
- **SFTP** (SSH), crates `russh` et `russh-sftp` : mot de passe ou clé privée OpenSSH (avec sa
  phrase). Le serveur est reconnu par l'empreinte de sa clé d'hôte (`SHA256:…`, comme
  `ssh-keygen -lf`).
- **FTPS** (FTP sur TLS), crate `suppaftp` avec rustls : explicite (`AUTH TLS`, port 21) ou
  implicite (port 990, `PBSZ 0` et `PROT P` envoyés par anvaya), mode passif, canal de données
  chiffré. Un certificat reconnu par une autorité (racines Mozilla) est accepté ; un certificat
  auto-signé (NAS) seulement s'il porte l'empreinte épinglée (`AA:BB:…`, comme
  `openssl x509 -fingerprint -sha256`).
- FTP non chiffré : refusé.

**Empreinte du serveur.** « Tester la connexion » se connecte, crée le dossier, écrit puis efface
un fichier témoin, et montre l'empreinte du serveur ; à la première connexion, l'utilisateur la
vérifie auprès de son comptable ou de son hébergeur et la confirme. Rien ne part vers un serveur
dont l'empreinte n'a pas été confirmée (sauf certificat FTPS reconnu par une autorité). Une autre
empreinte ensuite bloque l'envoi avec un message ; changer de serveur (hôte, port, protocole)
oublie l'empreinte.

**Disposition sur le serveur.**
- `<dossier>/<société>/sauvegardes/auto-….sqlite.age` : rotation, les N plus récentes gardées ;
- `<dossier>/<société>/archives-fiscales/archive-fiscale-….zip` : jamais supprimées ;
- `<société>` : le nom de la société en ASCII (`Atelier du Chêne` → `atelier-du-chene`) ; un
  changement de nom ouvre un nouveau dossier.
- Chaque fichier est envoyé sous un nom `….part`, puis renommé : un envoi coupé ne laisse pas de
  fichier qui ait l'air complet.

**Quand ça part.**
- Après chaque sauvegarde automatique (fermeture : délai court de 8 s par serveur, comme Google
  Drive ; « Sauvegarder maintenant ») et après chaque archive fiscale : le fichier est mis en
  attente, puis envoyé hors du verrou de la base.
- « Envoyer maintenant » sur la carte d'un serveur : une sauvegarde du moment, puis tout ce qui
  attend pour lui.
- Au démarrage (8 s après) : ce qui n'a pas pu partir.
- Une panne laisse le fichier en attente (20 au plus par serveur) ; un fichier local supprimé
  entre-temps (rotation locale) n'attend plus. La dernière erreur s'affiche sur la carte.
- Une archive fiscale déposée est tracée au journal d'audit (`archive_fiscale`, serveur et date).
  Conformité : déposer l'archive chez un tiers (le comptable) lui donne une date que
  l'utilisateur ne maîtrise pas ; c'est un renfort, plus faible qu'un horodatage
  ([conformite.md](conformite.md) « Horodatage chez un tiers »).

**Restauration.** « Restaurer depuis… » liste les sauvegardes du serveur ; une sauvegarde est
téléchargée, déchiffrée (phrase du coffre, sinon demandée), puis restaurée comme une autre
(restauration tracée, motif si des pièces seraient écartées). Un ordinateur remplacé se remet ainsi
en route depuis le serveur, avec la phrase secrète.

**Limites.**
- FTPS demande que les ports passifs du serveur soient ouverts (pare-feu) ; en cas de doute,
  préférer SFTP.
- La date d'un fichier FTPS vient de la commande `MDTM` (si le serveur la donne), affichée en heure
  locale.
- Le nom de la société sur le serveur suit son nom actuel.

## Tests

- `cargo test --lib sauvegarde::destinations` (faux serveur en mémoire) : saisie contrôlée (dossier
  absolu, au moins une case, phrase exigée pour les sauvegardes, clé réservée à SFTP, ports par
  défaut), secrets au coffre et jamais en base, mot de passe gardé quand on ne le retape pas,
  empreinte oubliée en changeant de serveur ; envoi chiffré (lisible avec la phrase, pas avec une
  autre), rotation, archive en clair jamais supprimée, aucun fichier `.part` laissé, trace
  d'audit ; panne puis reprise ; empreinte différente refusée ; premier test qui montre
  l'empreinte, aucun envoi avant confirmation ; restauration (téléchargement, déchiffrement) ;
  nom ASCII du dossier de la société.
- Vrais serveurs (hors suite) : `cargo test --lib destinations::tests::reel -- --ignored --nocapture`.
  - `reel_serveur_public_rebex` : serveur public de test `test.rebex.net` (lecture seule) en SFTP,
    FTPS explicite et FTPS implicite : connexion, empreinte, authentification, liste, téléchargement,
    refus d'une autre empreinte, acceptation de la bonne. Passé le 21/12/2026 (après correction du
    canal de données en FTPS implicite).
  - `reel_serveur_en_ecriture` : un serveur à soi, en écriture
    (`ANVAYA_TEST_DESTINATION=sftp://user:mdp@hote:22/dossier`, ou `ftps://`, `ftpsi://`) : test,
    envois chiffrés, rotation, téléchargement et déchiffrement. Passé le 21/12/2026 en **FTPS
    explicite** contre FileZilla Server 1.x en local (certificat auto-signé : empreinte découverte
    puis épinglée ; dossier `<dossier>/essai-anvaya/sauvegardes/` créé, une seule sauvegarde `.age`
    gardée après rotation, relue et déchiffrée). Reste à lancer en **SFTP** (FileZilla Server ne le
    fait pas : OpenSSH pour Windows, fonctionnalité facultative) et en FTPS implicite.
- Front : `dialogue-destination.spec.ts` (case des sauvegardes grisée sans phrase, empreinte à
  confirmer avant d'enregistrer).
- e2e `90-sauvegarde` : ajout d'un serveur SFTP fictif sans test (aucun réseau), carte « empreinte à
  confirmer », retrait.
