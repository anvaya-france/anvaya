// Impression : PDF copiés dans le dossier des documents à l'émission et à la finalisation,
// aperçu (visionneuse PDF intégrée, protocole « apercu »), enregistrement du PDF, versions
// archivées (onglet « Fichiers »), dossier des documents choisi dans les préférences.
import { createHash } from "node:crypto";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { pause } from "../cdp.mjs";

const annee = String(new Date().getFullYear());
const fa = (n) => `FA${annee}-${String(n).padStart(4, "0")}`;
const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);
const empreinte = (chemin) => createHash("sha256").update(readFileSync(chemin)).digest("hex");
const contenu = (dossier) => (existsSync(dossier) ? readdirSync(dossier).join(" | ") : "(absent)");

async function ouvrir(page, chemin) {
  await page.aller(chemin);
  await page.attendre(`document.querySelector('[data-document="numero"]')`, { delai: 8000 });
}

async function fichiers(page) {
  await page.cliquer('[data-onglet-fiche="fichiers"]');
  await page.attendre(`document.querySelector('[data-fichiers]')`);
  await pause(600);
  return page.textes("[data-fichiers] [data-fichier]");
}

export default async function (page, { verifier, capture, dossierDonnees }) {
  const factures = (await invoquer(page, "lister_documents_vente", { typeDocument: "facture" })).ok;
  const f1 = factures.find((f) => f.numero === fa(1));

  // 1. Copies automatiques : factures et avoirs émis, devis finalisés (dossier de la base de test)
  const documents = join(dossierDonnees, "Documents");
  const dossierFactures = join(documents, "Factures", annee);
  const pdfF1 = join(dossierFactures, `Facture ${fa(1)} - Club de voile du Lac.pdf`);
  verifier("facture émise copiée dans Factures/<année>", existsSync(pdfF1), contenu(dossierFactures));
  verifier("cinq factures émises copiées", existsSync(dossierFactures) && readdirSync(dossierFactures).filter((f) => f.endsWith(".pdf")).length === 5, contenu(dossierFactures));
  verifier("avoirs copiés", existsSync(join(documents, "Avoirs", annee)) && readdirSync(join(documents, "Avoirs", annee)).length === 2, contenu(join(documents, "Avoirs", annee)));
  verifier("devis finalisés copiés", existsSync(join(documents, "Devis", annee)) && readdirSync(join(documents, "Devis", annee)).length >= 2, contenu(join(documents, "Devis", annee)));
  verifier("PDF valide", existsSync(pdfF1) && readFileSync(pdfF1).subarray(0, 5).toString() === "%PDF-");

  // 2. Aperçu de la facture émise : l'original figé, servi par le protocole « apercu »
  await ouvrir(page, `/factures/${f1.id}`);
  await page.cliquer('[data-action="apercu"]');
  await page.attendre(`document.querySelector('dialog[open] [data-apercu="cadre"]')`, { delai: 10000 }).then(
    () => verifier("aperçu ouvert", true),
    (e) => verifier("aperçu ouvert", false, e.message),
  );
  const src = await page.js(`document.querySelector('[data-apercu="cadre"]')?.src ?? ''`);
  verifier("servi par http://apercu.localhost/", src.startsWith("http://apercu.localhost/"), src);
  // La visionneuse PDF de WebView2 charge le cadre : un sous-cadre « application/pdf » sur apercu.localhost.
  const cadrePdf = async () => {
    const arbre = (await page.cdp("Page.getFrameTree")).result?.frameTree;
    const cadres = [];
    const parcourir = (n) => {
      if (!n) return;
      cadres.push(n.frame);
      (n.childFrames ?? []).forEach(parcourir);
    };
    parcourir(arbre);
    if (cadres.some((c) => c.url.startsWith("http://apercu.localhost/"))) return true;
    // Cadre d'une autre origine : isolé dans son propre processus (cible « iframe »).
    const cibles = (await page.cdp("Target.getTargets")).result?.targetInfos ?? [];
    return cibles.some((t) => t.url.startsWith("http://apercu.localhost/"));
  };
  let trouve = null;
  for (let i = 0; i < 50 && !trouve; i++) {
    trouve = await cadrePdf();
    if (!trouve) await pause(100);
  }
  verifier("la visionneuse affiche le PDF", !!trouve);
  verifier("« Original figé »", !!(await page.js(`document.querySelector('[data-apercu="fige"]')`)));
  verifier("nom du fichier", (await page.texte('[data-apercu="nom"]')) === `Facture ${fa(1)} - Club de voile du Lac.pdf`, await page.texte('[data-apercu="nom"]'));
  await pause(2000);
  await capture("apercu");

  // 3. Enregistrer le PDF : identique à l'original copié à l'émission
  const cible = join(dossierDonnees, "facture-enregistree.pdf");
  await page.js(`window.__e2eDialogues = { enregistrer: () => ${JSON.stringify(cible)} }`);
  await page.cliquer('[data-apercu="enregistrer"]');
  await page.attendre(`document.querySelector('app-notifications')?.textContent.includes('PDF enregistré')`, { delai: 8000 }).then(
    () => verifier("PDF enregistré", true),
    (e) => verifier("PDF enregistré", false, e.message),
  );
  verifier("même fichier que l'original", existsSync(cible) && existsSync(pdfF1) && empreinte(cible) === empreinte(pdfF1));
  // Facture électronique : le XML Factur-X (EN 16931) est joint au PDF/A-3.
  const octets = existsSync(cible) ? readFileSync(cible).toString("latin1") : "";
  verifier(
    "Factur-X : factur-x.xml joint, profil EN 16931",
    ["factur-x.xml", "/AFRelationship", "fx:ConformanceLevel", "EN 16931"].every((m) => octets.includes(m)),
  );
  await page.cliquer('[data-apercu="fermer"]');
  await pause(300);
  let versions = await fichiers(page);
  verifier(
    "une seule version : l'émission, Factur-X",
    versions.length === 1 && versions[0].includes("Émission") && versions[0].includes("Factur-X") && versions[0].startsWith("v1"),
    versions.join(" | "),
  );
  await capture("fichiers");
  await page.cliquer('[data-onglet-fiche="historique"]');
  await page.attendre(`document.querySelector('[data-historique]')?.textContent.includes('PDF enregistré')`).then(
    () => verifier("historique : « PDF enregistré »", true),
    async (e) => verifier("historique : « PDF enregistré »", false, (await page.texte("[data-historique]")) ?? e.message),
  );

  // 4. Devis D…-0001 : version de finalisation, puis un enregistrement (deux fois : une version)
  const devis = (await invoquer(page, "lister_documents_vente", { typeDocument: "devis" })).ok;
  const d1 = devis.find((d) => d.numero === `D${annee}-0001`);
  await ouvrir(page, `/devis/${d1.id}`);
  for (const n of [1, 2]) {
    const chemin = join(dossierDonnees, `devis-${n}.pdf`);
    await page.js(`window.__e2eDialogues = { enregistrer: () => ${JSON.stringify(chemin)} }`);
    await page.cliquer('[data-action="apercu"]');
    await page.attendre(`document.querySelector('dialog[open] [data-apercu="cadre"]')`, { delai: 10000 });
    await page.cliquer('[data-apercu="enregistrer"]');
    await page.attendre(`!document.querySelector('[data-apercu="enregistrer"]')?.disabled`);
    await pause(800);
    await page.cliquer('[data-apercu="fermer"]');
    await pause(300);
  }
  verifier("devis enregistré deux fois, à l'identique", empreinte(join(dossierDonnees, "devis-1.pdf")) === empreinte(join(dossierDonnees, "devis-2.pdf")));
  // Le devis accepté s'imprime comme à sa finalisation : même empreinte, une seule version.
  versions = await fichiers(page);
  verifier("une seule version (finalisation), sans doublon", versions.length === 1 && versions[0].includes("Finalisation"), versions.join(" | "));

  // 5. Préférences › Documents : autre dossier ; la facture émise ensuite y est copiée
  const autre = join(dossierDonnees, "PDF clients");
  await page.aller("/parametres/documents");
  await page.attendre(`document.querySelector('[data-impression="choisir"]')`, { delai: 8000 });
  verifier("dossier par défaut affiché", (await page.js(`document.querySelector('#dossierImpression').value`)).includes("(par défaut)"));
  await page.js(`window.__e2eDialogues = { ouvrir: () => ${JSON.stringify(autre)} }`);
  await page.cliquer('[data-impression="choisir"]');
  await pause(200);
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await page.attendre(`document.querySelector('app-notifications')?.textContent.includes('Réglages des documents enregistrés')`).then(
    () => verifier("dossier des documents enregistré", true),
    (e) => verifier("dossier des documents enregistré", false, e.message),
  );
  await capture("reglages");
  const brouillon = (await invoquer(page, "lister_documents_vente", { typeDocument: "facture" })).ok.find((f) => f.etat === "brouillon" && f.nature === "acompte");
  await ouvrir(page, `/factures/${brouillon.id}`);
  await page.cliquer('[data-action="emettre"]');
  await page.attendre(`document.querySelector('[data-transition="emettre"]')`);
  await page.cliquerTexte('[data-transition="emettre"] button[type=submit]', "Émettre");
  await page.attendre(`document.querySelector('app-badge-etat [data-etat="emis"]')`, { delai: 8000 });
  const numero = await page.texte('[data-document="numero"]');
  const copie = join(autre, "Factures", annee, `Facture ${numero} - M. et Mme Dupont.pdf`);
  verifier("facture copiée dans le dossier choisi", existsSync(copie), contenu(join(autre, "Factures", annee)));

  // 6. Codes de la facture électronique dans les réglages : unités, taux de TVA, catégories comptables
  await page.aller("/structure/unites");
  await page.attendre(`[...document.querySelectorAll('app-liste tbody tr')].some(tr => tr.textContent.includes('HUR'))`, { delai: 8000 }).then(
    () => verifier("unités : code UN/ECE (h → HUR)", true),
    (e) => verifier("unités : code UN/ECE (h → HUR)", false, e.message),
  );
  await page.aller("/parametres/tva");
  await page.attendre(`[...document.querySelectorAll('app-liste tbody tr')].some(tr => tr.textContent.includes('AE — Autoliquidation'))`, { delai: 8000 }).then(
    () => verifier("taux de TVA : catégorie AE de l'autoliquidation", true),
    (e) => verifier("taux de TVA : catégorie AE de l'autoliquidation", false, e.message),
  );
  await page.aller("/structure/categories-comptables");
  await page.attendre(`[...document.querySelectorAll('app-liste tbody tr')].some(tr => tr.textContent.includes('K — Livraison intracommunautaire'))`, { delai: 8000 }).then(
    () => verifier("catégories : livraison intracommunautaire (K)", true),
    (e) => verifier("catégories : livraison intracommunautaire (K)", false, e.message),
  );
  await capture("categories-facturx");
}
