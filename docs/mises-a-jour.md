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
  vérification, nouveautés (corps du `latest.json`), « Installer la vX » avec barre de
  progression.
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
2. `npm run version:construire -- --notes nouveautes.md` : charge la clé, lance `tauri build`,
   écrit `src-tauri/target/release/bundle/latest.json` (plateformes `windows-x86_64`,
   `-nsis`, `-msi`, URL `…/releases/download/vX/<fichier>`) et liste les fichiers à joindre.
3. Créer la release GitHub `vX` (marquée « Latest ») avec l'installeur `.exe`, le `.msi`, leurs
   `.sig` et `latest.json`. L'URL lue par anvaya est
   `…/releases/latest/download/latest.json` : la release « Latest » fait foi.
4. Mettre à jour les liens de téléchargement du site (`anvaya-website/`).

La v0.2.0 ne contient pas le module de mise à jour : ses utilisateurs installent la version
suivante à la main une fois, les suivantes arrivent ensuite d'elles-mêmes.
