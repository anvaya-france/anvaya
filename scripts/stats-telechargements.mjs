#!/usr/bin/env node
/**
 * Affiche les statistiques exactes de téléchargement des releases GitHub d'anvaya
 * (côté serveur GitHub, 0 cookie, 0 télémétrie) et le delta depuis le dernier relevé.
 *
 * Usage :
 *   npm run stats:telechargements
 *   npm run stats:telechargements -- --json
 *   npm run stats:telechargements -- --no-save
 */

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const REPO = process.env.ANVAYA_GITHUB_REPO || "anvaya-france/anvaya";
const RACINE = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const FICHIER_CACHE = path.join(RACINE, ".git", "anvaya-stats-cache.json");

const args = new Set(process.argv.slice(2));
const modeJson = args.has("--json");
const sansSauvegarde = args.has("--no-save") || modeJson;

const estInstalleur = (nom) => /\.(exe|msi|dmg|appimage|deb|rpm)$/i.test(nom);

function tailleLisible(octets) {
  if (!Number.isFinite(octets) || octets <= 0) return "0 Ko";
  if (octets < 1024 * 1024) return `${Math.max(1, Math.round(octets / 1024))} Ko`;
  return `${(octets / (1024 * 1024)).toFixed(1).replace(".", ",")} Mo`;
}

function lireCache() {
  try {
    return JSON.parse(fs.readFileSync(FICHIER_CACHE, "utf8"));
  } catch {
    return null;
  }
}

function ecrireCache(etat) {
  try {
    fs.mkdirSync(path.dirname(FICHIER_CACHE), { recursive: true });
    fs.writeFileSync(FICHIER_CACHE, JSON.stringify(etat, null, 2) + "\n", "utf8");
  } catch {
    // Ne bloque jamais l'affichage si .git n'est pas accessible en écriture.
  }
}

function fmtDelta(n) {
  if (n > 0) return ` (+${n})`;
  if (n < 0) return ` (${n})`;
  return "";
}

async function recupererReleases() {
  const headers = {
    Accept: "application/vnd.github+json",
    "User-Agent": "anvaya-stats-telechargements",
  };
  if (process.env.GITHUB_TOKEN) {
    headers.Authorization = `Bearer ${process.env.GITHUB_TOKEN}`;
  }
  const rep = await fetch(`https://api.github.com/repos/${REPO}/releases?per_page=100`, { headers });
  if (!rep.ok) {
    throw new Error(`API GitHub HTTP ${rep.status} (${rep.statusText})`);
  }
  return rep.json();
}

async function main() {
  const releases = await recupererReleases();
  const precedent = lireCache();
  const parFichierAvant = precedent?.parFichier || {};

  let totalInstalleurs = 0;
  let totalTousFichiers = 0;
  const parFichierActuel = {};

  const resumeReleases = releases.map((r) => {
    const assets = (r.assets || []).map((a) => {
      const cle = `${r.tag_name}/${a.name}`;
      const dl = Number(a.download_count || 0);
      const avant = typeof parFichierAvant[cle] === "number" ? parFichierAvant[cle] : null;
      const delta = avant === null ? null : dl - avant;
      parFichierActuel[cle] = dl;
      totalTousFichiers += dl;
      const inst = estInstalleur(a.name);
      if (inst) totalInstalleurs += dl;
      return {
        nom: a.name,
        taille: Number(a.size || 0),
        installeur: inst,
        telechargements: dl,
        delta,
      };
    });

    const installeursRelease = assets
      .filter((a) => a.installeur)
      .reduce((acc, a) => acc + a.telechargements, 0);

    return {
      version: r.tag_name,
      date: r.published_at || r.created_at || null,
      brouillon: Boolean(r.draft),
      installeurs: installeursRelease,
      assets,
    };
  });

  const deltaInstalleurs =
    typeof precedent?.totalInstalleurs === "number" ? totalInstalleurs - precedent.totalInstalleurs : null;
  const deltaTous =
    typeof precedent?.totalTousFichiers === "number" ? totalTousFichiers - precedent.totalTousFichiers : null;

  const maintenantIso = new Date().toISOString();
  const sortie = {
    depot: REPO,
    releveLe: maintenantIso,
    dernierReleveLe: precedent?.releveLe || null,
    totalInstalleurs,
    deltaInstalleurs,
    totalTousFichiers,
    deltaTous,
    releases: resumeReleases,
  };

  if (!sansSauvegarde) {
    ecrireCache({
      releveLe: maintenantIso,
      totalInstalleurs,
      totalTousFichiers,
      parFichier: parFichierActuel,
    });
  }

  if (modeJson) {
    console.log(JSON.stringify(sortie, null, 2));
    return;
  }

  console.log(`\nTéléchargements anvaya (${REPO})`);
  console.log("=".repeat(56));

  if (resumeReleases.length === 0) {
    console.log("Aucune release publiée pour le moment.");
    return;
  }

  for (const r of resumeReleases) {
    const dateStr = r.date ? new Date(r.date).toLocaleDateString("fr-FR") : "-";
    console.log(`\n${r.version}  (publiée le ${dateStr}) - ${r.installeurs} installeur(s)`);
    for (const a of r.assets) {
      const tag = a.installeur ? "[installeur]" : "[annexe]    ";
      const dStr = a.delta !== null ? fmtDelta(a.delta) : "";
      console.log(
        `  ${tag} ${a.nom.padEnd(32)} ${tailleLisible(a.taille).padStart(9)}  ->  ${String(a.telechargements).padStart(4)}${dStr}`,
      );
    }
  }

  console.log("\n" + "-".repeat(56));
  const dInstTxt = deltaInstalleurs !== null ? fmtDelta(deltaInstalleurs) : " (premier relevé)";
  const dTousTxt = deltaTous !== null ? fmtDelta(deltaTous) : "";
  console.log(`Total installeurs (.exe + .msi) : ${totalInstalleurs}${dInstTxt}`);
  console.log(`Total tous fichiers confondus   : ${totalTousFichiers}${dTousTxt}`);
  if (precedent?.releveLe) {
    console.log(`Comparé au relevé du            : ${new Date(precedent.releveLe).toLocaleString("fr-FR")}`);
  }
  console.log("");
}

main().catch((err) => {
  console.error(`Erreur lors de la lecture des téléchargements : ${err.message}`);
  process.exit(1);
});
