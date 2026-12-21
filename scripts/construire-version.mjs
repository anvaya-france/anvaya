// Construit une version publiable d'anvaya avec ses mises à jour signées, puis écrit le
// `latest.json` que l'application lit (dernière release GitHub). Règles : docs/mises-a-jour.md.
//
//   npm run version:construire                       construit et signe
//   npm run version:construire -- --notes notes.md   avec les nouveautés (texte affiché dans anvaya)
//   npm run version:construire -- --sans-build       réécrit seulement latest.json
//
// Notes : français obligatoire, puis facultativement des sections `[en-GB]` et `[es-ES]`, chacune
// ouverte par ce marqueur sur une ligne seule (format : scripts/notes-version.mjs). anvaya les
// affiche dans la langue de son interface, sinon en français.
//
// Traductions : la construction est refusée s'il manque une traduction en-GB ou es-ES, ou si
// `i18n:verifier` trouve une erreur (contrôle fait avant le build, sur des messages extraits du
// code à l'instant ; docs/i18n.md). `--sans-build` ne construit rien et ne contrôle pas.
//
// Clé de signature : TAURI_SIGNING_PRIVATE_KEY / _PASSWORD si définies, sinon
// ~/.tauri/anvaya-updater.key et ~/.tauri/anvaya-updater.password. Ne jamais la committer :
// la perdre empêche toute mise à jour des installations existantes.
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { champsNotes, lireNotes } from "./notes-version.mjs";

const racine = join(dirname(fileURLToPath(import.meta.url)), "..");
const args = process.argv.slice(2);
const option = (nom) => {
  const i = args.indexOf(nom);
  return i >= 0 ? args[i + 1] : null;
};

const config = JSON.parse(readFileSync(join(racine, "src-tauri", "tauri.conf.json"), "utf8"));
const version = config.version;
const depot = "https://github.com/anvaya-france/anvaya";

// Les notes sont lues avant la construction : une erreur de format n'attend pas la fin du build.
const fichierNotes = option("--notes");
let notes;
try {
  notes = fichierNotes ? lireNotes(readFileSync(resolve(process.cwd(), fichierNotes), "utf8")) : { fr: `anvaya ${version}` };
} catch (e) {
  console.error(e.message);
  process.exit(1);
}

function cle() {
  if (process.env.TAURI_SIGNING_PRIVATE_KEY) return;
  const dossier = join(homedir(), ".tauri");
  const fichier = join(dossier, "anvaya-updater.key");
  if (!existsSync(fichier)) {
    console.error(`Clé de signature introuvable (${fichier}) : voir docs/mises-a-jour.md.`);
    process.exit(1);
  }
  process.env.TAURI_SIGNING_PRIVATE_KEY = readFileSync(fichier, "utf8").trim();
  const motDePasse = join(dossier, "anvaya-updater.password");
  process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD = existsSync(motDePasse) ? readFileSync(motDePasse, "utf8").trim() : "";
}

/**
 * Garde des traductions : `i18n.mjs verifier --complet --extraire`. Les messages sont extraits du
 * code à l'instant, pour qu'un texte ajouté sans extraction ne passe pas inaperçu. Les sources
 * suivies par Git et le contexte de travail sont remis tels qu'ils étaient : la garde n'écrit rien
 * dans le dépôt (les catalogues de traduction, eux, ne sont jamais écrits par `verifier`).
 */
function traductions() {
  const extraits = [
    join(racine, "src", "locale", "messages.json"),
    join(racine, "src-tauri", "i18n", "source.json"),
    join(racine, ".i18n", "contexte.xlf"),
    join(racine, ".i18n", "contexte-rust.json"),
  ];
  const avant = extraits.map((f) => (existsSync(f) ? readFileSync(f) : null));
  console.log("Contrôle des traductions (extraction des messages puis i18n:verifier --complet)…");
  const r = spawnSync(process.execPath, [join(racine, "scripts", "i18n.mjs"), "verifier", "--complet", "--extraire"], {
    cwd: racine,
    stdio: "inherit",
  });
  let sourcesEnRetard = false;
  extraits.forEach((f, i) => {
    const maintenant = existsSync(f) ? readFileSync(f) : null;
    if (avant[i] === null) {
      if (maintenant !== null && i < 2) rmSync(f);
    } else if (maintenant === null || !avant[i].equals(maintenant)) {
      if (i < 2) sourcesEnRetard = true;
      writeFileSync(f, avant[i]);
    }
  });
  if (r.status !== 0) {
    console.error(
      `\nVersion refusée : traductions manquantes ou en erreur (détail ci-dessus).\n` +
        `Pour compléter : npm run i18n:extraire, npm run i18n:fusionner, traduire les lots de .i18n/lots/,\n` +
        `npm run i18n:integrer, puis npm run i18n:verifier -- --complet --details jusqu'à 0 erreur et 0 manquante\n` +
        `(docs/i18n.md, « Processus de traduction »). Relancer ensuite la construction.`,
    );
    process.exit(1);
  }
  if (sourcesEnRetard) {
    console.log(
      "Note : src/locale/messages.json ou src-tauri/i18n/source.json n'étaient pas à jour (laissés tels quels) ;\n" +
        "toutes les traductions existent. Penser à npm run i18n:extraire puis i18n:fusionner, et à committer.",
    );
  }
}

if (!args.includes("--sans-build")) {
  cle();
  traductions();
  console.log(`Construction d'anvaya ${version} (installeurs signés)…`);
  // Build officiel (conformité anti-fraude, docs/conformite.md) : marqué à la compilation, avec
  // le commit d'où il vient ; seul un tel build est couvert par l'attestation de l'éditeur.
  process.env.ANVAYA_BUILD_OFFICIEL = "1";
  const commit = spawnSync("git", ["rev-parse", "--short=12", "HEAD"], { cwd: racine, encoding: "utf8" });
  if (commit.status === 0) process.env.ANVAYA_COMMIT = commit.stdout.trim();
  const r = spawnSync("npx", ["tauri", "build"], { cwd: racine, stdio: "inherit", shell: true, env: process.env });
  if (r.status !== 0) process.exit(r.status ?? 1);
}

const bundle = join(racine, "src-tauri", "target", "release", "bundle");
/** L'installeur de cette version dans `sous-dossier` et sa signature. */
function installeur(sousDossier, fin) {
  const dossier = join(bundle, sousDossier);
  const nom = existsSync(dossier) ? readdirSync(dossier).find((f) => f.startsWith(`anvaya_${version}_`) && f.endsWith(fin)) : null;
  if (!nom || !existsSync(join(dossier, `${nom}.sig`))) return null;
  return {
    nom,
    chemin: join(dossier, nom),
    signature: readFileSync(join(dossier, `${nom}.sig`), "utf8").trim(),
    url: `${depot}/releases/download/v${version}/${nom}`,
  };
}

const nsis = installeur("nsis", "-setup.exe");
const msi = installeur("msi", ".msi");
if (!nsis) {
  console.error(`Installeur NSIS signé de la ${version} introuvable dans ${bundle}\\nsis (fichier .sig manquant ?).`);
  process.exit(1);
}

const plateformes = {
  // L'installeur NSIS par défaut ; MSI pour qui a installé le .msi.
  "windows-x86_64": { signature: nsis.signature, url: nsis.url },
  "windows-x86_64-nsis": { signature: nsis.signature, url: nsis.url },
};
if (msi) plateformes["windows-x86_64-msi"] = { signature: msi.signature, url: msi.url };

const manifeste = {
  version,
  ...champsNotes(notes),
  pub_date: new Date().toISOString(),
  platforms: plateformes,
};
const sortie = join(bundle, "latest.json");
writeFileSync(sortie, `${JSON.stringify(manifeste, null, 2)}\n`);

// Empreintes SHA-256 des installeurs officiels, publiées avec la version : un installeur modifié
// ne les a pas (conformité anti-fraude, docs/conformite.md « Build officiel »).
const empreintes = [nsis, msi]
  .filter(Boolean)
  .map((i) => `${createHash("sha256").update(readFileSync(i.chemin)).digest("hex")}  ${i.nom}`)
  .join("\n");
const fichierEmpreintes = join(bundle, `anvaya_${version}_SHA256SUMS.txt`);
writeFileSync(fichierEmpreintes, `${empreintes}\n`);
console.log(`Empreintes SHA-256 des installeurs : ${fichierEmpreintes}`);

const aJoindre = [nsis.chemin, `${nsis.chemin}.sig`, ...(msi ? [msi.chemin, `${msi.chemin}.sig`] : []), sortie, fichierEmpreintes];
console.log(`\nlatest.json écrit : ${sortie}\n`);
console.log(`À joindre à la release GitHub v${version} (marquée « Latest ») :`);
for (const f of aJoindre) console.log(`  ${f}`);
console.log(`\nPar exemple :\n  gh release create v${version} ${aJoindre.map((f) => `"${f}"`).join(" ")} --title "anvaya ${version}"`);
