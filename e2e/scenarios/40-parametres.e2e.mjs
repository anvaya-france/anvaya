// Préférences et Structure : société, numérotation, TVA, règlements, banques, plan comptable,
// comptes par défaut.
import { pause } from "../cdp.mjs";

/** Même règle que docs/echeances.md : date + jours, puis fin de mois. */
function echeanceFinDeMois(jours) {
  const d = new Date();
  d.setHours(12, 0, 0, 0);
  d.setDate(d.getDate() + jours);
  const fin = new Date(d.getFullYear(), d.getMonth() + 1, 0, 12);
  return new Intl.DateTimeFormat("fr-FR", { weekday: "long", day: "numeric", month: "long", year: "numeric" }).format(fin);
}

async function menuLigne(page, texte, action) {
  await page.js(`[...document.querySelectorAll('app-liste tbody tr')]
    .find(tr => tr.textContent.includes(${JSON.stringify(texte)}))
    .querySelector('button[aria-label^="Actions pour"]').click()`);
  await pause(200);
  return page.js(`(() => { const b = document.querySelector('[data-action="${action}"]'); if (b) b.click(); return !!b; })()`);
}

const erreurs = (page) => page.textes(".champ-erreur");

export default async function (page, { verifier, capture }) {
  // --- Société : liste des mentions manquantes ---------------------------------
  await page.aller("/parametres/societe");
  await page.attendre(`document.querySelector('[data-societe="complete"]')`).then(
    () => verifier("société : mentions complètes", true),
    (e) => verifier("société : mentions complètes", false, e.message),
  );
  await page.saisir("#assurancePolice", "");
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await page.attendre(`document.querySelector('[data-societe="manquantes"]')?.textContent.includes('Assurance professionnelle')`).then(
    () => verifier("mention manquante signalée après enregistrement", true),
    (e) => verifier("mention manquante signalée après enregistrement", false, e.message),
  );
  await page.aller("/parametres/societe");
  verifier("toujours signalée après rechargement", !!(await page.texte('[data-societe="manquantes"]')));
  await page.saisir("#assurancePolice", "DEC-2026-123456");
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await page.attendre(`document.querySelector('[data-societe="complete"]')`).then(
    () => verifier("mentions de nouveau complètes", true),
    (e) => verifier("mentions de nouveau complètes", false, e.message),
  );

  // --- Numérotation : aperçu et compteur qui ne recule pas ------------------------
  await page.aller("/parametres/numerotation");
  await page.attendre(`document.querySelector('[data-sequence="facture"]')`);
  const ligne = '[data-sequence="facture"]';
  await page.saisir(`${ligne} input[aria-label^="Format"]`, "FA{AAAA}-{N:4}");
  await pause(600);
  const annee = new Date().getFullYear();
  verifier("aperçu du numéro", (await page.texte(`${ligne} td:nth-child(5)`)) === `FA${annee}-0001`, await page.texte(`${ligne} td:nth-child(5)`));
  await page.cliquerTexte(`${ligne} button`, "Enregistrer");
  await pause(400);
  await page.saisir(`${ligne} input[aria-label^="Prochain"]`, "0");
  await pause(500);
  await page.cliquerTexte(`${ligne} button`, "Enregistrer");
  await pause(400);
  const erreurNum = await page.texte(`${ligne} [data-sequence-erreur]`);
  verifier("le compteur ne recule pas", !!erreurNum && /inférieur|descendre/.test(erreurNum), erreurNum);

  // --- TVA : nouveau taux par défaut, proposé dans la fiche client ------------------
  await page.aller("/parametres/tva");
  await page.cliquer('[data-tva="nouveau"]');
  await page.saisir("#tva-libelle", "TVA 8,5 % (DOM)");
  await page.saisir("#tva-taux", "8,5");
  await page.cliquerTexte('[data-tva="formulaire"] button', "Enregistrer");
  await page.attendre(`document.querySelector('app-liste tbody')?.textContent.includes('TVA 8,5 % (DOM)')`).then(
    () => verifier("taux créé", true),
    (e) => verifier("taux créé", false, e.message),
  );
  await menuLigne(page, "TVA 8,5 % (DOM)", "defaut");
  await pause(400);
  const ligneDom = await page.js(`[...document.querySelectorAll('app-liste tbody tr')].find(tr => tr.textContent.includes('(DOM)'))?.textContent`);
  verifier("taux par défaut", ligneDom?.includes("Par défaut"), ligneDom);
  await page.aller("/clients/nouveau");
  await page.attendre(`document.querySelector('#tauxTvaId')`);
  const options = await page.js(`[...document.querySelector('#tauxTvaId').options].map(o => o.textContent.trim())`);
  verifier("nouveau taux proposé dans la fiche client", options.some((o) => o.includes("8,5 %")), options.join(", "));
  await page.aller("/parametres/tva");
  await menuLigne(page, "TVA 20 %", "defaut");
  await pause(300);

  // --- Règlements : aperçu de l'échéance, limite légale ------------------------------
  await page.aller("/parametres/reglements");
  await page.cliquer('[data-condition="nouvelle"]');
  await page.saisir("#cond-libelle", "45 jours fin de mois (test)");
  await page.saisir("#cond-jours", "45");
  await page.saisir("#cond-mode", "fin_de_mois");
  await pause(200);
  const apercu = await page.texte('[data-condition="apercu"]');
  verifier("aperçu de l'échéance", apercu.includes(echeanceFinDeMois(45)), `${apercu} / attendu ${echeanceFinDeMois(45)}`);
  await page.saisir("#cond-jours", "50");
  await page.cliquerTexte('[data-condition="formulaire"] button', "Enregistrer");
  await pause(400);
  verifier("50 jours fin de mois refusé", (await erreurs(page)).some((e) => e.includes("45 jours")), (await erreurs(page)).join(" | "));
  await capture("reglements");

  // --- Banques : IBAN invalide, puis sous-compte 5121x créé ----------------------------
  await page.aller("/structure/banques");
  await page.cliquer('[data-banque="nouvelle"]');
  await page.saisir("#banque-nom", "Banque Populaire");
  await page.saisir("#iban", "FR7630006000011234567890188");
  await page.cliquerTexte('[data-banque="formulaire"] button', "Enregistrer");
  await pause(300);
  verifier("IBAN invalide signalé", (await erreurs(page)).some((e) => e.includes("IBAN")));
  await page.saisir("#iban", "DE89 3704 0044 0532 0130 00");
  await page.cliquerTexte('[data-banque="formulaire"] button', "Enregistrer");
  await page.attendre(`document.querySelector('app-liste tbody')?.textContent.includes('Banque Populaire')`).then(
    () => verifier("banque créée", true),
    (e) => verifier("banque créée", false, e.message),
  );
  const ligneBanque = await page.js(`[...document.querySelectorAll('app-liste tbody tr')].find(tr => tr.textContent.includes('Banque Populaire'))?.textContent`);
  verifier("sous-compte 51212 créé", ligneBanque?.includes("51212"), ligneBanque);

  // --- Plan comptable : recherche, création, suppression -------------------------------
  await page.aller("/structure/plan-comptable");
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length > 50`, { delai: 8000 });
  await page.saisir('[data-liste="recherche"]', "4117");
  await pause(300);
  verifier("recherche dans le PCG 2025", (await page.texte("app-liste tbody")).includes("Clients - Retenues de garantie"));
  await page.saisir('[data-liste="recherche"]', "");
  await page.cliquer('[data-compte="nouveau"]');
  await page.saisir("#compte-numero", "6064001");
  await page.saisir("#compte-libelle", "Fournitures de l'atelier");
  await page.cliquerTexte('[data-compte="formulaire"] button', "Créer");
  await pause(500);
  await page.saisir('[data-liste="recherche"]', "6064001");
  await pause(300);
  verifier("compte créé", (await page.texte("app-liste tbody")).includes("Fournitures de l'atelier"));
  await menuLigne(page, "6064001", "supprimer");
  await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`);
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await pause(500);
  verifier("compte supprimé", !(await page.texte("app-liste tbody") ?? "").includes("Fournitures de l'atelier"));
  await page.saisir('[data-liste="recherche"]', "411");
  await pause(300);
  const supprimable = await menuLigne(page, "Clients", "supprimer");
  verifier("un compte du PCG ne se supprime pas", !supprimable);
  await page.js(`document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))`);

  // --- Comptes par défaut : compte inconnu refusé ---------------------------------------
  await page.aller("/parametres/comptes");
  await page.attendre(`document.querySelector('[data-compte="travaux"]')?.value === '704'`);
  await page.saisir('[data-compte="travaux"]', "999");
  await pause(200);
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await pause(300);
  verifier("compte par défaut inconnu refusé", (await erreurs(page)).some((e) => e.includes("999")), (await erreurs(page)).join(" | "));
  // Quitter sans enregistrer
  await page.saisir('[data-compte="travaux"]', "704");
}
