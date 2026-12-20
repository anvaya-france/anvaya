// Tests de bout en bout : lance l'application sur une base temporaire et joue les scénarios.
//
//   npm run e2e                 tous les scénarios (e2e/scenarios/*.e2e.mjs, par ordre alphabétique)
//   npm run e2e -- clients      seulement les scénarios dont le nom contient « clients »
//   npm run e2e -- --garder     conserve le dossier de données temporaire
import { mkdtempSync, mkdirSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { connecter } from "./cdp.mjs";
import { demarrerGeminiFactice } from "./gemini-factice.mjs";
import { demarrerSuperPdpFactice } from "./superpdp-factice.mjs";
import { lancerApp } from "./lancer-app.mjs";

const ici = dirname(fileURLToPath(import.meta.url));
const racine = join(ici, "..");
const dossierCaptures = join(ici, "captures");
const args = process.argv.slice(2);
const garder = args.includes("--garder");
const filtres = args.filter((a) => !a.startsWith("--"));

const scenarios = readdirSync(join(ici, "scenarios"))
  .filter((f) => f.endsWith(".e2e.mjs"))
  .filter((f) => filtres.length === 0 || filtres.some((m) => f.includes(m)))
  .sort();

mkdirSync(dossierCaptures, { recursive: true });
const dossierDonnees = mkdtempSync(join(tmpdir(), "anvaya-e2e-"));
console.log(`Données de test : ${dossierDonnees}`);
console.log("Démarrage de l'application…");

// Clippy parle à un faux Gemini local (scénario de l'assistant) : jamais à Google pendant les tests.
// Les scénarios tournent en français : une langue de premier lancement imposée par le shell ne doit pas s'appliquer.
delete process.env.ANVAYA_LANGUE_SYSTEME;
process.env.ANVAYA_CLIPPY_API_URL = await demarrerGeminiFactice();
// La facture électronique parle à une fausse plateforme Super PDP : jamais à la vraie pendant les tests.
process.env.ANVAYA_SUPERPDP_API_URL = await demarrerSuperPdpFactice();

const app = await lancerApp({ racine, dossierDonnees, dossierCaptures });
const page = await connecter({ dossierCaptures });

// Sans le scénario de l'assistant, l'assistant de démarrage est passé d'office.
if (!scenarios.some((f) => f.startsWith("05-assistant"))) {
  await page.attendre(`window.__TAURI_INTERNALS__`, { delai: 15000 });
  await page.js(`window.__TAURI_INTERNALS__.invoke('ignorer_assistant')`);
  // Une base neuve démarre vide (étape G2) : les scénarios partent du catalogue de menuiserie.
  await page.js(`window.__TAURI_INTERNALS__.invoke('installer_catalogue_depart', { depart: 'menuiserie' })`);
}

const resultats = [];
/** Vérifications à faire une fois l'application fermée (export `apresArret` d'un scénario). */
const apresArret = [];
for (const fichier of scenarios) {
  const nom = fichier.replace(".e2e.mjs", "");
  console.log(`\n▶ ${nom}`);
  const ctx = {
    dossierDonnees,
    verifier(libelle, ok, detail = "") {
      resultats.push({ scenario: nom, libelle, ok });
      console.log(`  ${ok ? "✔" : "✘"} ${libelle}${!ok && detail ? ` - ${detail}` : ""}`);
    },
    capture: (suffixe) => page.capture(`${nom}-${suffixe}`),
  };
  try {
    page.erreursConsole.length = 0;
    await page.aller("/tableau", { strict: false });
    const module = await import(pathToFileURL(join(ici, "scenarios", fichier)).href);
    await module.default(page, ctx);
    if (module.apresArret) apresArret.push(() => module.apresArret(ctx));
    ctx.verifier("aucune erreur JavaScript", page.erreursConsole.length === 0, page.erreursConsole.join(" | "));
  } catch (e) {
    ctx.verifier("scénario terminé sans exception", false, e.message);
    await ctx.capture("erreur").catch(() => {});
  }
}

page.fermer();
await app.arreter();
for (const verification of apresArret) {
  try {
    await verification();
  } catch (e) {
    resultats.push({ scenario: "après arrêt", libelle: e.message, ok: false });
    console.log(`  ✘ après arrêt - ${e.message}`);
  }
}
if (!garder) {
  // L'application relâche ses fichiers quelques instants après son arrêt.
  try {
    rmSync(dossierDonnees, { recursive: true, force: true, maxRetries: 20, retryDelay: 500 });
  } catch {
    console.warn(`Impossible de supprimer ${dossierDonnees} (fichiers encore verrouillés).`);
  }
}

const echecs = resultats.filter((r) => !r.ok);
console.log(`\n${resultats.length - echecs.length}/${resultats.length} vérifications réussies.`);
if (echecs.length) {
  console.log("Échecs :");
  for (const e of echecs) console.log(`  - [${e.scenario}] ${e.libelle}`);
}
process.exit(echecs.length ? 1 : 0);
