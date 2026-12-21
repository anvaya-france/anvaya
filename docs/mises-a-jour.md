# Mises à jour de l'application

anvaya se met à jour par le plugin officiel Tauri updater : la nouvelle version est annoncée par
un `latest.json` joint à la dernière release GitHub, l'installeur est téléchargé, **sa signature
est vérifiée** avec la clé publique de `src-tauri/tauri.conf.json` (`plugins.updater.pubkey`),
installé (NSIS en mode `passive` : une fenêtre de progression, sans questions), puis anvaya
redémarre.

## Dans l'application

- **Au démarrage** (une fois par session, 5 s après l'ouverture, sans bloquer) :
  `MiseAJourService.demarrer()` depuis le shell. Erreur (pas de réseau, aucune release avec
  `latest.json`) : notée, jamais affichée. Version trouvée : notification « anvaya X est
  disponible » (« Voir ») et une ligne dans la cloche « À traiter » (`docs/menu.md`).
- **Aide › Informations › Mises à jour** : état, « Rechercher les mises à jour », dernière
  vérification, nouveautés (notes du `latest.json`, dans la langue de l'interface, sinon en
  français : `notesDansLangue`), « Installer la vX » avec barre de progression.
- **Installer** demande confirmation (et prévient si une saisie n'est pas enregistrée). Sous
  Windows l'installeur ferme anvaya et le relance ; ailleurs `relaunch()`.
- **Données** : au premier démarrage de la nouvelle version, la base est copiée avant ses
  migrations (`Sauvegardes\avant-mise-a-jour-…`, `sauvegarde::sauvegarde_avant_migration`).
- **Désactivé en développement** (`tauri dev`, tests de bout en bout) : installer remplacerait
  l'anvaya installé.
- Seule donnée envoyée : la requête du `latest.json` à GitHub (aucune donnée de l'entreprise).
- Code : `src/app/core/mise-a-jour/mise-a-jour.service.ts`, `pages/a-propos/`, plugins
  `tauri-plugin-updater` et `tauri-plugin-process` (`lib.rs`, permissions `updater:default`,
  `process:allow-restart`).

## Clé de signature

- Privée : `~/.tauri/anvaya-updater.key`, mot de passe dans `~/.tauri/anvaya-updater.password`.
  **Hors du dépôt, à sauvegarder** (gestionnaire de mots de passe, coffre) : sans elle, plus
  aucune installation existante ne peut être mise à jour ; une nouvelle clé oblige chacun à
  réinstaller à la main.
- Publique : `plugins.updater.pubkey` (copie de `anvaya-updater.key.pub`).
- Elle signe chaque version : `tauri build` échoue sans elle (`createUpdaterArtifacts`).

## Publier une version

1. Monter la version (`package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`).
2. `npm run version:construire -- --notes nouveautes.md` : lit les notes, charge la clé,
   contrôle les traductions (ci-dessous), lance `tauri build`, écrit `src-tauri/target/release/bundle/latest.json` (plateformes `windows-x86_64`,
   `-nsis`, `-msi`, URL `…/releases/download/vX/<fichier>`) et liste les fichiers à joindre.
3. Créer la release GitHub `vX` (marquée « Latest ») avec l'installeur `.exe`, le `.msi`, leurs
   `.sig` et `latest.json`. L'URL lue par anvaya est
   `…/releases/latest/download/latest.json` : la release « Latest » fait foi.
4. Mettre à jour les liens de téléchargement du site (`anvaya-website/`).

**Garde des traductions.** Avant le build, le script lance
`node scripts/i18n.mjs verifier --complet --extraire` : messages extraits du code à l'instant,
puis contrôle en-GB et es-ES. Une seule traduction manquante ou une erreur (placeholders, ICU,
terme interdit du glossaire) refuse la construction, avec la marche à suivre : `i18n:extraire`,
`i18n:fusionner`, traduire les lots, `i18n:integrer`, puis
`npm run i18n:verifier -- --complet --details` jusqu'à 0 erreur et 0 manquante
([docs/i18n.md](i18n.md)). La garde n'écrit rien dans le dépôt : les sources extraites
(`src/locale/messages.json`, `src-tauri/i18n/source.json`) sont remises telles qu'elles étaient ;
si elles n'étaient pas à jour, une note le signale. `--sans-build` ne construit rien et ne
contrôle donc pas.

La v0.2.0 ne contient pas le module de mise à jour : ses utilisateurs installent la version
suivante à la main une fois, les suivantes arrivent ensuite d'elles-mêmes.

## Build officiel (conformité anti-fraude)

`version:construire` compile avec `ANVAYA_BUILD_OFFICIEL=1` et `ANVAYA_COMMIT` (le commit
construit) : l'application se dit « Version officielle » et chaque enregistrement scellé note le
build. Le script écrit aussi `anvaya_<version>_SHA256SUMS.txt` (empreintes des installeurs), à
joindre à la release. Une version qui touche le périmètre de la conformité est une version
majeure : voir [conformite.md](conformite.md) « Build officiel et versions ».

## Notes de version

Le fichier passé à `--notes` est en français ; des sections anglaise et espagnole, facultatives,
s'ouvrent chacune par un marqueur `[en-GB]` ou `[es-ES]` seul sur sa ligne (`[fr]` est permis
pour le français). Un fichier sans marqueur est entièrement en français. Le français est
obligatoire ; une langue en double ou un marqueur inconnu arrêtent le script avant le build.
Format et contrôles : `scripts/notes-version.mjs`.

```text
- Les relances partent dans la langue du client.

[en-GB]
- Reminders are sent in the client's language.

[es-ES]
- Los recordatorios se envían en el idioma del cliente.
```

Dans `latest.json`, `notes` garde le français : c'est le seul champ que lit le plugin Tauri
(chaîne, exposée en `body`), et les versions d'anvaya antérieures aux traductions l'affichent tel
quel. Les autres langues vont dans un champ en plus, `notes_langues` (`{ "en-GB": "…",
"es-ES": "…" }`, absent s'il n'y en a pas), que le plugin ignore et transmet à l'application
dans `rawJson`. anvaya affiche la langue de son interface, sinon le français.
