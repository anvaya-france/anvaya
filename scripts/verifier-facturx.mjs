// Vérification des factures électroniques produites par anvaya, avec le validateur
// officiel Mustang (PDF/A-3, schéma et règles Factur-X / EN 16931).
//
//   npm run verifier:facturx
//
// Java est nécessaire. Mustang-CLI est téléchargé une fois dans `outils/` (ignoré par git) ;
// les échantillons (un PDF par cas : facture, acompte, situation, solde, avoir, autoliquidation,
// livraison intracommunautaire, export, remise globale, franchise) sont écrits dans
// `outils/echantillons` par un test Rust.
import { execFileSync, spawnSync } from "node:child_process";
import { createWriteStream, existsSync, mkdirSync, readdirSync, rmSync } from "node:fs";
import { dirname, join } from "node:path";
import { Readable } from "node:stream";
import { pipeline } from "node:stream/promises";
import { fileURLToPath } from "node:url";

const racine = join(dirname(fileURLToPath(import.meta.url)), "..");
const outils = join(racine, "outils");
const VERSION = "2.27.0";
const jar = join(outils, `Mustang-CLI-${VERSION}.jar`);
const echantillons = join(outils, "echantillons");

mkdirSync(outils, { recursive: true });
if (!existsSync(jar)) {
  const url = `https://github.com/ZUGFeRD/mustangproject/releases/download/core-${VERSION}/Mustang-CLI-${VERSION}.jar`;
  console.log(`Téléchargement de Mustang-CLI ${VERSION}…`);
  const reponse = await fetch(url);
  if (!reponse.ok) throw new Error(`Téléchargement impossible (${reponse.status}) : ${url}`);
  await pipeline(Readable.fromWeb(reponse.body), createWriteStream(jar));
}

console.log("Production des échantillons (cargo test echantillons)…");
rmSync(echantillons, { recursive: true, force: true });
execFileSync("cargo", ["test", "--quiet", "echantillons", "--", "--ignored"], {
  cwd: join(racine, "src-tauri"),
  env: { ...process.env, ANVAYA_ECHANTILLONS_DIR: echantillons },
  stdio: "inherit",
});

// Devis, commandes et bons de livraison ne sont pas des factures électroniques.
const fichiers = readdirSync(echantillons)
  .filter((f) => f.endsWith(".pdf") && !/devis|commande|livraison/.test(f))
  .sort((a, b) => parseInt(a) - parseInt(b));
let invalides = 0;
for (const f of fichiers) {
  const r = spawnSync("java", ["-Xmx1G", "-Dfile.encoding=UTF-8", "-jar", jar, "--no-notices", "--action", "validate", "--source", join(echantillons, f)], {
    encoding: "utf8",
  });
  const statut = [...(r.stdout ?? "").matchAll(/<summary status="(\w+)"\/>/g)].map((m) => m[1]).pop() ?? "inconnu";
  const ok = r.status === 0 && statut === "valid";
  if (!ok) invalides++;
  console.log(`${ok ? "✔" : "✘"} ${f} : ${statut}`);
  if (!ok) {
    for (const m of (r.stdout ?? "").matchAll(/<error[^>]*>([^<]*)/g)) console.log(`    ${m[1].trim()}`);
  }
}
console.log(`\n${fichiers.length - invalides}/${fichiers.length} factures électroniques valides.`);
process.exit(invalides ? 1 : 0);
