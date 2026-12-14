// Vérification des factures électroniques d'anvaya par le validateur de la plateforme agréée
// Super PDP : schéma et règles Factur-X EN 16931, puis règles françaises du flux 2 (BR-FR,
// FNFE). Complète `npm run verifier:facturx` (Mustang, PDF/A-3 et EN 16931).
//
//   npm run verifier:facturx:pdp            produit les échantillons, puis les valide
//   npm run verifier:facturx:pdp -- --deja  valide les échantillons déjà produits
//
// Le point d'accès de validation est public (aucun compte) ; les échantillons sont des données
// de test fictives écrites dans `outils/echantillons` par un test Rust.
import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const racine = join(dirname(fileURLToPath(import.meta.url)), "..");
const echantillons = join(racine, "outils", "echantillons");
const URL_VALIDATION = process.env.ANVAYA_SUPERPDP_API_URL
  ? `${process.env.ANVAYA_SUPERPDP_API_URL.replace(/\/$/, "")}/v1.beta/validation_reports`
  : "https://api.superpdp.tech/v1.beta/validation_reports";

if (!process.argv.includes("--deja")) {
  console.log("Production des échantillons (cargo test echantillons)…");
  execFileSync("cargo", ["test", "--quiet", "echantillons", "--", "--ignored"], {
    cwd: join(racine, "src-tauri"),
    env: { ...process.env, ANVAYA_ECHANTILLONS_DIR: echantillons },
    stdio: "inherit",
  });
}

// Circuit de chaque facture ou avoir, écrit par le test Rust (pdp/circuit.rs) ; devis, commandes et
// bons de livraison n'y figurent pas : ce ne sont pas des factures électroniques.
const circuits = JSON.parse(readFileSync(join(echantillons, "circuits.json"), "utf8"));
const fichiers = readdirSync(echantillons)
  .filter((f) => f.endsWith(".pdf") && f in circuits)
  .sort((a, b) => parseInt(a) - parseInt(b));

/** Particulier (b2c) ou étranger : pas de flux 2, les règles françaises (BR-FR) ne s'appliquent pas. */
const horsFlux2 = (f) => !["b2b", "b2g"].includes(circuits[f]);

let invalides = 0;
const regles = new Map();
for (const f of fichiers) {
  const corps = new FormData();
  corps.append("file", new Blob([readFileSync(join(echantillons, f))], { type: "application/pdf" }), f);
  const reponse = await fetch(URL_VALIDATION, { method: "POST", body: corps, headers: { Accept: "application/json" } });
  if (!reponse.ok) {
    console.log(`✘ ${f} : HTTP ${reponse.status} ${await reponse.text()}`);
    invalides++;
    continue;
  }
  const rapport = (await reponse.json()).data?.[0];
  const echecs = (rapport?.subreports ?? []).flatMap((s) =>
    (s.failures ?? []).map((e) => ({ validateur: s.validator.split("/").pop(), regle: e.rule ?? "", message: (e.message ?? "").replace(/\s+/g, " ").trim() })),
  );
  // Hors flux 2, seules les règles EN 16931 comptent (les BR-FR visent les factures entre entreprises françaises).
  const bloquants = echecs.filter((e) => !(horsFlux2(f) && /BR-FR/.test(e.validateur)));
  const ok = bloquants.length === 0;
  if (!ok) invalides++;
  console.log(`${ok ? "✔" : "✘"} ${f} [${circuits[f]}] : ${rapport?.format ?? "?"} ${ok ? "" : `(${bloquants.length} règle(s))`}`);
  for (const e of echecs) {
    const note = bloquants.includes(e) ? "" : " [hors flux 2]";
    console.log(`    ${e.regle || e.validateur} : ${e.message}${note}`);
    regles.set(e.regle, (regles.get(e.regle) ?? 0) + 1);
  }
}
if (regles.size) {
  console.log("\nRègles en échec :");
  for (const [r, n] of [...regles].sort((a, b) => b[1] - a[1])) console.log(`  ${r} × ${n}`);
}
console.log(`\n${fichiers.length - invalides}/${fichiers.length} factures électroniques acceptées par le validateur de la plateforme.`);
process.exit(invalides ? 1 : 0);
