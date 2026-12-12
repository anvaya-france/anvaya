// Liste générique sur les clients créés par 20-clients : recherche, onglets, tri,
// colonnes mémorisées, archivage avec confirmation, export CSV / Excel.
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

import { pause } from "../cdp.mjs";

const NOMS = `[...document.querySelectorAll('app-liste tbody tr')].map(tr => tr.querySelector('td:nth-child(2) p')?.firstChild?.textContent.trim())`;

async function noms(page) {
  return page.js(NOMS);
}

async function chercher(page, texte) {
  await page.saisir('[data-liste="recherche"]', texte);
  await pause(250);
}

async function menuLigne(page, nom, action) {
  await page.js(`[...document.querySelectorAll('app-liste tbody tr')]
    .find(tr => tr.textContent.includes(${JSON.stringify(nom)}))
    .querySelector('button[aria-label^="Actions pour"]').click()`);
  await page.attendre(`document.querySelector('[data-action="${action}"]')`);
  await page.cliquer(`[data-action="${action}"]`);
}

export default async function (page, { verifier, capture, dossierDonnees }) {
  await page.aller("/clients");
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length === 5`, { delai: 8000 });
  verifier("5 clients listés", (await noms(page)).length === 5);

  // Recherche : ville, et contact (texte supplémentaire non affiché en colonne)
  await chercher(page, "lyon");
  verifier("recherche par ville", JSON.stringify(await noms(page)) === JSON.stringify(["M. et Mme Dupont"]));
  await chercher(page, "roux");
  verifier("recherche par contact", JSON.stringify(await noms(page)) === JSON.stringify(["Hôtel du Lac"]));
  await chercher(page, "");

  // Onglets par type, avec compteurs
  const onglets = await page.textes("app-liste nav button");
  verifier("onglets et compteurs", onglets[0] === "Tous 5" && onglets.includes("Entreprises 1"), onglets.join(" | "));
  await page.cliquer('[data-onglet="entreprise"]');
  await pause(200);
  verifier("onglet Entreprises", JSON.stringify(await noms(page)) === JSON.stringify(["Hôtel du Lac"]));
  await page.cliquer('[data-onglet="tous"]');

  // Tri par nom, croissant puis décroissant
  await page.cliquer('[data-tri="nom"]');
  await pause(200);
  verifier("tri croissant", (await noms(page))[0] === "Club de voile du Lac");
  await page.cliquer('[data-tri="nom"]');
  await pause(200);
  verifier("tri décroissant", (await noms(page))[0] === "Résidence Les Tilleuls");

  // Masquer la colonne Email : choix conservé après rechargement
  await page.cliquer('[data-liste="colonnes"]');
  await page.attendre(`document.querySelector('[data-colonne="email"]')`);
  await page.cliquer('[data-colonne="email"]');
  await pause(300);
  const entetes = () => page.textes("app-liste thead th");
  verifier("colonne Email masquée", !(await entetes()).some((t) => t.startsWith("Email")));
  await page.aller("/clients");
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length === 5`, { delai: 8000 });
  await pause(300);
  verifier("colonnes et tri mémorisés", !(await entetes()).some((t) => t.startsWith("Email")) && (await noms(page))[0] === "Résidence Les Tilleuls");

  // Archiver avec confirmation, afficher les archivés, restaurer
  await menuLigne(page, "Dupont", "archiver");
  await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`);
  await capture("confirmation");
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length === 4`);
  verifier("client archivé masqué", !(await noms(page)).includes("M. et Mme Dupont"));
  verifier("notification d'archivage", (await page.texte("app-notifications")).includes("a été archivé"));
  await page.cliquer('[data-clients="archives"]');
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length === 5`);
  verifier("archivé visible avec son badge", (await page.texte("app-liste tbody")).includes("Archivé"));
  await menuLigne(page, "Dupont", "restaurer");
  await pause(500);
  verifier("client restauré", !(await page.texte("app-liste tbody")).includes("Archivé"));
  await page.cliquer('[data-clients="archives"]');
  await pause(300);

  // Export : le chemin remplace la boîte de dialogue native
  const dossier = join(dossierDonnees, "exports");
  await page.js(`window.__e2eDialogues = { enregistrer: (nom) => ${JSON.stringify(dossier + "\\")} + nom }`);
  await import("node:fs").then((fs) => fs.mkdirSync(dossier, { recursive: true }));
  for (const format of ["csv", "xlsx"]) {
    await page.cliquer('[data-liste="exporter"]');
    await page.attendre(`document.querySelector('[data-export="${format}"]')`);
    await page.cliquer(`[data-export="${format}"]`);
    await pause(800);
  }
  const fichiers = existsSync(dossier) ? readdirSync(dossier) : [];
  const csv = fichiers.find((f) => f.endsWith(".csv"));
  verifier("fichiers CSV et XLSX créés", !!csv && fichiers.some((f) => f.endsWith(".xlsx")), fichiers.join(", "));
  if (csv) {
    const lignes = readFileSync(join(dossier, csv), "utf8").replace(/^﻿/, "").trim().split("\r\n");
    verifier("CSV : colonnes visibles et 5 lignes", lignes[0] === "Nom;Code;Téléphone;Ville;Ajouté le" && lignes.length === 6, lignes[0]);
  }
  await capture("liste");

  // Double-clic sur une ligne : ouverture de la fiche
  await page.js(`[...document.querySelectorAll('app-liste tbody tr')].find(tr => tr.textContent.includes('Résidence Les Tilleuls'))
    .dispatchEvent(new MouseEvent('dblclick', { bubbles: true }))`);
  await page.attendre(`/^\\/clients\\/\\d+$/.test(location.pathname) && document.querySelector('[data-fiche="nom"]')?.textContent.includes('Résidence Les Tilleuls')`).then(
    () => verifier("double-clic : fiche du client", true),
    (e) => verifier("double-clic : fiche du client", false, e.message),
  );
}
