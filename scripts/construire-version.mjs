// Construit une version publiable d'anvaya avec ses mises à jour signées, puis écrit le
// `latest.json` que l'application lit (dernière release GitHub). Règles : docs/mises-a-jour.md.
//
//   npm run version:construire                       construit et signe
//   npm run version:construire -- --notes notes.md   avec les nouveautés (texte affiché dans anvaya)
//   npm run version:construire -- --sans-build       réécrit seulement latest.json
//
// Clé de signature : TAURI_SIGNING_PRIVATE_KEY / _PASSWORD si définies, sinon
// ~/.tauri/anvaya-updater.key et ~/.tauri/anvaya-updater.password. Ne jamais la committer :
// la perdre empêche toute mise à jour des installations existantes.
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const racine = join(dirname(fileURLToPath(import.meta.url)), "..");
const args = process.argv.slice(2);
const option = (nom) => {
  const i = args.indexOf(nom);
  return i >= 0 ? args[i + 1] : null;
};

const config = JSON.parse(readFileSync(join(racine, "src-tauri", "tauri.conf.json"), "utf8"));
const version = config.version;
const depot = "https://github.com/anvaya-france/anvaya";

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

if (!args.includes("--sans-build")) {
  cle();
  console.log(`Construction d'anvaya ${version} (installeurs signés)…`);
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

const notes = option("--notes");
const plateformes = {
  // L'installeur NSIS par défaut ; MSI pour qui a installé le .msi.
  "windows-x86_64": { signature: nsis.signature, url: nsis.url },
  "windows-x86_64-nsis": { signature: nsis.signature, url: nsis.url },
};
if (msi) plateformes["windows-x86_64-msi"] = { signature: msi.signature, url: msi.url };

const manifeste = {
  version,
  notes: notes ? readFileSync(resolve(process.cwd(), notes), "utf8").trim() : `anvaya ${version}`,
  pub_date: new Date().toISOString(),
  platforms: plateformes,
};
const sortie = join(bundle, "latest.json");
writeFileSync(sortie, `${JSON.stringify(manifeste, null, 2)}\n`);

const aJoindre = [nsis.chemin, `${nsis.chemin}.sig`, ...(msi ? [msi.chemin, `${msi.chemin}.sig`] : []), sortie];
console.log(`\nlatest.json écrit : ${sortie}\n`);
console.log(`À joindre à la release GitHub v${version} (marquée « Latest ») :`);
for (const f of aJoindre) console.log(`  ${f}`);
console.log(`\nPar exemple :\n  gh release create v${version} ${aJoindre.map((f) => `"${f}"`).join(" ")} --title "anvaya ${version}"`);
