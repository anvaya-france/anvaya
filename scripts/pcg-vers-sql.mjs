// Génère src-tauri/migrations/0003_plan_comptable_donnees.sql à partir de src-tauri/data/pcg-2025.csv.
//   node scripts/pcg-vers-sql.mjs
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const racine = join(dirname(fileURLToPath(import.meta.url)), "..");
const source = join(racine, "src-tauri", "data", "pcg-2025.csv");
const cible = join(racine, "src-tauri", "migrations", "0003_plan_comptable_donnees.sql");

const lignes = readFileSync(source, "utf8")
  .split(/\r?\n/)
  .filter((l) => l.trim() && !l.startsWith("#"));

const comptes = lignes.map((l) => {
  const i = l.indexOf(";");
  const numero = l.slice(0, i).trim();
  const libelle = l.slice(i + 1).trim();
  if (!/^[1-8]\d{1,6}$/.test(numero) || !libelle) throw new Error(`Ligne invalide : ${l}`);
  return { numero, libelle };
});

const numeros = new Set(comptes.map((c) => c.numero));
if (numeros.size !== comptes.length) throw new Error("Numéro de compte en double");

const sql = [
  "-- Fichier généré par scripts/pcg-vers-sql.mjs à partir de src-tauri/data/pcg-2025.csv : ne pas modifier à la main.",
  `-- Plan comptable général, version du 1er janvier 2025 (${comptes.length} comptes).`,
  "",
  "INSERT INTO comptes (numero, libelle, origine) VALUES",
  comptes.map((c) => `    ('${c.numero}', '${c.libelle.replace(/'/g, "''")}', 'pcg')`).join(",\n") + ";",
  "",
].join("\n");

writeFileSync(cible, sql, "utf8");
console.log(`${comptes.length} comptes → ${cible}`);
