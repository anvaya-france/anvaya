# Plusieurs sociétés (phase 14)

anvaya tient **une base SQLite par société**. Une seule est ouverte à la fois ; on passe de l'une
à l'autre d'un clic dans la barre du haut. Chaque société a ses clients, ses fournisseurs, ses
documents et leur numérotation, son catalogue, sa comptabilité, ses réglages, ses sauvegardes et
ses connexions (e-mail, Super PDP, Google Drive). L'étape **14A** pose les sociétés (registre,
ouverture, changement, création d'une société vide, ajout depuis une sauvegarde, retrait) ;
l'étape **14B** la création d'une société avec le catalogue et les réglages de la société ouverte.

Code : `src-tauri/src/societes/` (`mod.rs` registre, emplacements, ouverture, création, retrait ;
`copie.rs` copie du catalogue et des réglages ; `commands.rs` ; `tests.rs`), `src-tauri/src/db.rs` (`Db` : la connexion et la société ouverte) ;
écrans `src/app/pages/societes/societes.component.ts`, menu de la barre du haut
`src/app/layout/topbar.component.*`, service `src/app/core/societes/societes.service.ts`.

## Décisions (2026-12-14)

- **Nouvelle société** : vide (l'assistant de démarrage demande son identité et propose un
  catalogue de départ) ou avec le catalogue et les réglages de la société ouverte. Pas de copie
  complète (bac à sable).
- **Catalogues fournisseurs** (décision du 2026-12-14, étape 14B) : copiés avec le catalogue, avec
  la fiche des fournisseurs auxquels ils appartiennent ; un ouvrage peut avoir des composants pris
  dans un catalogue fournisseur, il reste ainsi le même.
- **Partagé** : la clé Gemini de Clippy (c'est celle de la personne). **Propre à chaque
  société** : le mot de passe e-mail et les jetons Microsoft 365, le secret Super PDP, Google Drive.
- **Au démarrage**, la dernière société ouverte.

## Fichiers

- La base d'avant la phase 14, `anvaya.db` à la racine du dossier des données, est la société
  **principale** : ses mots de passe, ses sauvegardes et ses documents gardent leurs chemins.
- Une nouvelle société a son dossier `Societes/<id>/` : sa base `anvaya.db` et ses sauvegardes par
  défaut `Sauvegardes/`. L'identifiant (8 caractères) est tiré au hasard, jamais du nom : renommer
  la société ne change aucun chemin, et le coffre de Windows, qui range les mots de passe par
  chemin de base, ne perd rien.
- **Registre** `societes.json`, dans le dossier des données : les sociétés (chemin de la base,
  nom, SIREN, dossier des documents, dates de création et de dernière ouverture) et la dernière
  ouverte. Il est écrit d'un coup (fichier temporaire puis renommage). Le nom et le SIREN y sont
  une copie, relue à chaque ouverture et à l'enregistrement de la fiche de l'entreprise ; tant que
  l'assistant n'est pas passé, c'est le nom saisi à la création (sans « EI »).
- Registre absent (premier lancement) : la principale seule. Registre illisible : il est mis de
  côté (`societes.json.illisible`) et refait depuis les dossiers `Societes/<id>/`.
- **Documents** (PDF) : `Documents\anvaya` pour la principale ; `Documents\anvaya\<nom>` pour une
  nouvelle société, choisi à sa création (`<nom> - <id>` si le dossier existe déjà). La préférence
  « Dossier des documents » de chaque société reste prioritaire.
- **Sauvegardes** : le dossier par défaut est celui de la société (`Sauvegardes` à côté de sa
  base) ; la préférence « Dossier des sauvegardes » de chaque société reste prioritaire, et la
  rotation ne touche que le dossier de la société.
- **Google Drive** : chaque société a son dossier, `anvaya - Sauvegardes` pour la principale,
  `anvaya - Sauvegardes - <nom>` pour les autres : deux sociétés sur un même compte Google ne se
  mêlent pas et la rotation de l'une ne supprime pas les sauvegardes de l'autre.

## Ouvrir une société

Depuis la barre du haut (le nom de la société, puis l'autre société) ou Paramètres › Sociétés
(« Ouvrir ») :

1. L'écran en cours est quitté pour le tableau de bord : une saisie non enregistrée le demande ;
   si l'on reste, rien ne change.
2. Refusé tant qu'une opération relâchant la base est en cours (envoi d'un e-mail, échange avec
   Super PDP ou Google Drive, import de catalogue) : « Une opération est en cours… : réessayez dans
   un instant. » Ces commandes se déclarent par `db.operation()` ; sans ce garde, leur suite
   s'écrirait dans l'autre base.
3. La base cible est ouverte : copie avant une mise à jour du schéma (dans son dossier de
   sauvegardes), mise à jour, nettoyage des fichiers joints orphelins, sauvegarde de démarrage si
   la dernière a plus de 7 jours (pas pour une société jamais ouverte). Si elle ne s'ouvre pas,
   on reste sur la société ouverte.
4. La société quittée est sauvegardée si elle a changé depuis son ouverture (avec l'envoi sur
   Google Drive s'il est demandé), comme à la fermeture de l'application.
5. Échange de la connexion et de la société ; le registre note la dernière ouverte ; le titre de la
   fenêtre prend le nom de la société dès qu'il y en a plusieurs (« anvaya — <nom> »).
6. L'interface se recharge (la conversation de Clippy et les messages en attente sont effacés) et
   annonce « « <nom> » est ouverte. ». Une société pas encore configurée ouvre l'assistant de
   démarrage.

Au **démarrage**, la dernière société ouverte ; si sa base a disparu, la principale, avec un
message. À la **fermeture**, la sauvegarde de la société ouverte si elle a changé.

## Paramètres › Sociétés (`/societes`)

- Chaque société : nom, SIREN, dernière ouverture, taille, dernière sauvegarde, emplacement de sa
  base ; « Ouverte » ou « Introuvable ».
- **Nouvelle société…** : un nom (100 caractères au plus), « Partir de » : « Une société vide »
  (par défaut) ou « Le catalogue et les réglages de « <société ouverte> » » (voir plus bas),
  « Société d'essai » (décochée : voir [conformite.md](conformite.md) « Société d'essai », choix
  définitif), « Horodater le journal chez un tiers » (cochée, cachée pour une société d'essai :
  voir [conformite.md](conformite.md) « Horodatage chez un tiers » ; la préférence n'est pas
  reprise par la copie du catalogue), « Ouvrir maintenant » (coché). Les serveurs FTPS et SFTP
  ([sauvegarde.md](sauvegarde.md)) sont propres à chaque société et ne sont pas repris non plus. La société est créée à jour, son nom pré-rempli dans sa fiche ;
  ouverte, l'application annonce ce qui a été repris (« 120 articles, 2 produits configurables,
  1 catalogue fournisseur et les réglages repris. »). Aussi depuis le menu de la barre du haut.
- **Ajouter depuis une sauvegarde…** : un fichier `.sqlite` (ou `anvaya.db`) vérifié comme pour une
  restauration, copié (`VACUUM INTO`) dans un nouveau dossier ; son nom est lu dedans. Il est mis à
  jour à sa première ouverture. C'est ainsi qu'on reprend une société venue d'un autre ordinateur.
  L'ajout est scellé dans le journal de la nouvelle base ; si une société de la liste a déjà le même
  SIREN, un avertissement le dit (deux bases pour une même société : n'enregistrer des ventes et
  des règlements que dans l'une des deux ; une copie qui a déjà des ventes scellées ne peut plus
  devenir une société d'essai).
- **Retirer…** : jamais la société ouverte ni la principale. Le retrait est scellé dans sa base, puis son dossier va dans
  `Societes/Retirees/<id>-<date>` : rien n'est supprimé. Pour la remettre : « Ajouter depuis une
  sauvegarde… » avec le `anvaya.db` de ce dossier. Son dossier de documents reste où il est.

Les choix mémorisés par écran qui dépendent de la société (la banque du rapprochement, les comptes
de tiers des exports comptables) sont des préférences de sa base, plus du navigateur.

## Catalogue et réglages repris (14B)

La copie part de la société ouverte, toujours à jour. La nouvelle base est créée et mise à jour,
puis une connexion à elle attache la base de la société ouverte en lecture seule
(`ATTACH 'file:…?mode=ro' AS source`) ; pendant la copie, la société ouverte est sous verrou (rien
ne s'y écrit). Clés étrangères suspendues, une seule transaction : les lignes posées par les
migrations (plan comptable, taux de TVA, unités, journaux…) sont remplacées par celles de la
source, identifiants gardés. Avant la validation, `foreign_key_check` doit être vide ; au moindre
échec, rien n'est gardé et le dossier de la nouvelle société est retiré. Le journal d'audit de la
nouvelle base note sa création (« copie », nom de la société d'origine, nombre d'articles).

**Chaque table du schéma est classée** dans `societes::copie::TABLES`. Une table qui n'y est pas
arrête la copie, et le test `chaque_table_est_classee` échoue : une nouvelle migration doit dire ce
que devient sa table.

| Repris | Pas repris |
|---|---|
| Catalogue : « Mes articles » et les catalogues fournisseurs, familles, propriétés, articles et leurs données (composants, barèmes, éco-contribution, médias, propriétés, questions, références, variables, associations, références d'achat, données importées), médias, unités, barème d'éco-contribution, remises fournisseurs | Historique des imports de catalogues |
| Prix : barèmes, grilles, tarifs et leurs prix, règles de prix et de devis | Remises des clients |
| Configurateur : modèles, étapes, sous-produits, questions, réponses, variables | |
| Fournisseurs des catalogues fournisseurs et des références d'achat des articles : leur fiche et ses adresses | Les autres fournisseurs, les contacts, les clients |
| Réglages : TVA, moyens et conditions de paiement, plan comptable, comptes par défaut, journaux, catégories comptables, réglages des documents, modèles d'email, niveaux et réglages des relances, réglages des règlements | Identité (fiche, qualifications, exercices, banques), commerciaux, réglages e-mail |
| Numérotation : formats et remise à zéro ; compteurs à 1, sauf ceux des articles et des fournisseurs (leurs codes sont repris) qui continuent | Activité : documents de vente et d'achat, fichiers, échéances, règlements, remises, paiements, virements, relances, envois, facture électronique, journal d'audit |
| Comptabilité : les journaux choisis (ventes, achats, banque, caisse, OD, à-nouveaux) ; le début des comptes et l'absence de verrouillage restent ceux de la nouvelle société | Écritures, file de recalcul, anomalies, échanges, relevés et pointages, réglages des relevés par banque |
| Préférences d'affichage (`ui.*`, `liste.*`), copie automatique des PDF, réglages de Clippy, nombre de sauvegardes gardées, comptes de tiers des exports | Dossiers (documents, sauvegardes), Super PDP, Google Drive, Microsoft 365, assistant passé |

L'assistant de démarrage s'ouvre ensuite comme pour une société vide (identité, coordonnées, TVA et
exercice) ; à l'étape « Catalogue », rien n'est coché d'office quand le catalogue a déjà des
articles (`etat_configuration.catalogueVide`).

## Clippy

- Ne clique jamais : ouvrir une autre société (`changer-societe`), « Créer » (`creer-societe`),
  « Retirer… » (`retirer-societe`), « Ajouter depuis une sauvegarde… »
  (`ajouter-societe-sauvegarde`, qui ouvre le choix d'un fichier).
- Guide « Plusieurs sociétés » et suggestions sur `/societes`.
- Le contexte en ligne donne le **nombre** de sociétés, jamais leurs noms.

## Hors du périmètre

- Deux sociétés ouvertes en même temps (deux fenêtres), consolidation entre sociétés, factures
  entre sociétés, copie complète.
- Deux instances de l'application sur un même dossier de données (le registre est écrit d'un coup ;
  la dernière écriture l'emporte).
- Retirer la société principale (sa base est à la racine du dossier des données).

## Tests

- Rust `src-tauri/src/societes/tests.rs` : classement de chaque table ; copie du catalogue et des
  réglages (catalogue fournisseur et son fournisseur repris avec l'ouvrage qui l'utilise, ni
  clients, ni documents, ni banque ; numérotation, journaux, verrouillage, préférences ; liens
  intacts, audit) ; copie refusée sur une table inconnue, sans dossier laissé ; registre au premier lancement et relu ; création,
  ajout depuis une sauvegarde (fichier refusé sans dossier laissé), retrait et remise ; registre
  illisible refait, base de la dernière introuvable ; changement de société (refusé pendant une
  opération, sauvegarde de fermeture seulement si la société a changé, base introuvable) ; copie
  avant mise à jour dans le dossier de la société ; clés du coffre par société et clé Gemini
  partagée (reprise de l'ancienne clé).
- e2e `e2e/scenarios/99zz-societes.e2e.mjs` (joué après `90-sauvegarde`) : nouvelle société avec le
  catalogue et les réglages, ouverte aussitôt, message de ce qui a été repris, articles, catalogues
  fournisseurs, TVA et modèles d'email repris, assistant sans catalogue de départ coché d'office,
  aucun client, numérotation à 1, registre et dossier ; retour par le menu de
  la barre du haut, données intactes ; retrait (dossier mis de côté). La première société ne
  change plus après le retour : la fermeture n'ajoute pas de sauvegarde (vérifié par
  `90-sauvegarde`).
- À vérifier à la main : une deuxième société qui envoie ses e-mails par son propre compte ; les
  sauvegardes Google Drive de deux sociétés sur un même compte, dans deux dossiers.
