// Configurateur pour tout produit (étape G1) : exemple « PC assemblé » (prix des articles du
// catalogue, quantité des barrettes, compatibilité socket et puissance, réponse retirée),
// réponses tirées d'une famille mises à jour avec un nouvel article, exemple « Vélo sur
// mesure » (pastilles de couleur, carbone + porte-bagages bloqué). Réponses grisées expliquées
// (étape U1) : le socket, la puissance, et les processeurs qui rendent la carte mère possible.
import { pause } from "../cdp.mjs";

const espaces = (t) => (t ?? "").replace(/[\s  ]+/g, " ").trim();
const prix = (page) => page.texte('[data-configurateur="prix-unitaire"]').then(espaces);

async function attendrePrix(page, attendu, verifier, libelle) {
  await page
    .attendre(`(document.querySelector('[data-configurateur="prix-unitaire"]')?.textContent ?? '').replace(/[\\s  ]+/g, ' ').trim() === ${JSON.stringify(attendu)}`, { delai: 6000 })
    .then(
      () => verifier(libelle, true),
      async () => verifier(libelle, false, await prix(page)),
    );
}

async function etape(page, code) {
  await page.cliquer(`[data-etape="${code}"]`);
  await page.attendre(`document.querySelector('[data-etape-active="${code}"]')`);
}

async function reponse(page, question, code) {
  await page.cliquer(`[data-question="${question}"] [data-reponse="${code}"]`);
  await pause(400);
}

/** Réponse grisée (indisponible avec ces choix ; une réponse fixée par une règle ne l'est pas). */
const grisee = (page, question, code) => page.js(`document.querySelector('[data-question="${question}"] [data-reponse="${code}"]')?.dataset.indisponible === 'true'`);

/** Ouvre l'explication d'une réponse grisée ; rend ses raisons et ce qui la rend possible. */
async function pourquoi(page, question, code) {
  await page.cliquer(`[data-question="${question}"] [data-reponse="${code}"]`);
  await page.attendre(`document.querySelector('[data-explication="${question}"] [data-deblocage], [data-explication="${question}"] [data-deblocage-aucun]')`, { delai: 6000 }).catch(() => {});
  return page.js(`(() => {
    const panneau = document.querySelector('[data-explication="${question}"]');
    if (!panneau) return null;
    const textes = (s) => [...panneau.querySelectorAll(s)].map(e => e.textContent.replace(/[\\s  ]+/g, ' ').trim());
    return { motifs: textes('[data-motif]'), deblocages: [...panneau.querySelectorAll('[data-deblocage]')].map(b => b.dataset.deblocage), textes: textes('[data-deblocage]') };
  })()`);
}

async function ajouterExemple(page, exemple, produit, verifier) {
  await page.aller("/configurateur");
  await page.attendre(`document.querySelector('[data-configurateur="exemples"] summary')`, { delai: 8000 });
  await page.cliquer('[data-configurateur="exemples"] summary');
  await page.cliquer(`[data-exemple="${exemple}"]`);
  await page.attendre(`document.querySelector('[data-essayer="${produit}"]')`, { delai: 10000 }).then(
    () => verifier(`exemple « ${exemple} » ajouté`, true),
    async () => verifier(`exemple « ${exemple} » ajouté`, false, espaces(await page.texte("main"))),
  );
  await page.cliquer(`[data-essayer="${produit}"]`);
  await page.attendre(`document.querySelector('[data-configurateur="prix-unitaire"]') && document.querySelector('[data-etape-active]')`, { delai: 8000 });
}

export default async function (page, { verifier, capture }) {
  // 1. PC assemblé : prix des composants, compatibilité du socket, 2 barrettes
  await ajouterExemple(page, "pc", "PC-SUR-MESURE", verifier);
  await attendrePrix(page, "831,00 €", verifier, "PC par défaut : 831 € (montage + composants au prix du catalogue)");
  await reponse(page, "processeur", "cpu-i7-14700k");
  await etape(page, "carte_mere");
  verifier("carte mère AM5 grisée avec un processeur LGA 1700", await grisee(page, "carte_mere", "cm-b650m"));
  verifier("carte mère Z790 proposée", !(await grisee(page, "carte_mere", "cm-z790")));
  // Pourquoi ? Le socket ; ce qui la rend possible : un processeur AM5.
  const socket = await pourquoi(page, "carte_mere", "cm-b650m");
  verifier("pourquoi : le socket du processeur", socket?.motifs?.[0] === "Socket : LGA 1700, comme « Processeur » (cette réponse : AM5)", JSON.stringify(socket));
  verifier(
    "ce qui la rend possible : des processeurs AM5",
    !!socket?.deblocages?.length && socket.deblocages.every((c) => c === "processeur") && socket.textes.every((t) => t.includes("AMD")),
    JSON.stringify(socket),
  );
  await capture("compatibilite");
  await page.cliquer('[data-explication="carte_mere"] [data-explication-fermer]');
  verifier("explication refermée", !(await page.js(`!!document.querySelector('[data-explication]')`)));
  await reponse(page, "carte_mere", "cm-z790");
  await etape(page, "memoire");
  verifier("barrettes « × 2 »", espaces(await page.texte('[data-quantite="ram-d5-16"]')) === "× 2", await page.texte('[data-quantite="ram-d5-16"]'));
  await attendrePrix(page, "1 131,00 €", verifier, "i7 + Z790 : 1 131 €");

  // 2. Une grosse carte graphique retire l'alimentation de 550 W
  await etape(page, "alimentation");
  await reponse(page, "alimentation", "alim-550");
  await etape(page, "graphique");
  await reponse(page, "carte_graphique", "gpu-4080s");
  await page.attendre(`(document.querySelector('[data-configurateur="notices"]')?.textContent ?? '').includes('Alimentation')`, { delai: 5000 }).then(
    () => verifier("alimentation 550 W retirée, avec sa notice", true),
    async () => verifier("alimentation 550 W retirée, avec sa notice", false, espaces(await page.texte("app-configurateur"))),
  );
  await etape(page, "alimentation");
  verifier("550 W grisée (125 + 320 + 150 W)", await grisee(page, "alimentation", "alim-550"));
  const puissance = await pourquoi(page, "alimentation", "alim-550");
  verifier("pourquoi : la puissance qu'il faut", puissance?.motifs?.[0] === "Puissance (W) : au moins 595 (cette réponse : 550)", JSON.stringify(puissance));
  await page.cliquer('[data-explication="alimentation"] [data-explication-fermer]');

  // 3. Un nouveau processeur dans la famille : « Mettre à jour depuis la famille » l'ajoute
  await page.aller("/bibliotheque/nouveau");
  await page.attendre(`document.querySelector('#designation') && document.querySelector('#familleId option + option')`, { delai: 8000 });
  await page.saisir("#designation", "Processeur AMD Ryzen 9 9900X");
  await page.choisir("#familleId", "Processeurs");
  await page.choisir("#uniteId", "u - ");
  await page.choisir("#tauxTvaId", "TVA 20 %");
  await page.saisir("#modePrix", "fixe");
  await pause(200);
  await page.saisir("#prixAchat", "420");
  await page.saisir("#prixVente", "519");
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await page.attendre(`/^\\/bibliotheque\\/\\d+$/.test(location.pathname)`, { delai: 8000 });
  await page.aller("/structure/questions");
  await page.attendre(`document.querySelector('[data-question-lien="processeur"]')`, { delai: 8000 });
  await page.cliquer('[data-question-lien="processeur"]');
  await page.attendre(`document.querySelector('#q-code')?.value === 'processeur' && document.querySelector('[data-question="synchroniser"]')`, { delai: 8000 });
  verifier("question tirée de la famille « Processeurs »", espaces(await page.js(`document.querySelector('#q-famille').selectedOptions[0]?.textContent`)).includes("Processeurs"));
  await page.cliquer('[data-question="synchroniser"]');
  await page.attendre(`(document.querySelector('app-notifications')?.textContent ?? '').includes('1 réponse(s) ajoutée(s) depuis la famille')`, { delai: 8000 }).then(
    () => verifier("mise à jour : une réponse ajoutée", true),
    async () => verifier("mise à jour : une réponse ajoutée", false, espaces(await page.texte("app-notifications"))),
  );
  await page.attendre(`document.querySelector('#rep-libelle-4')?.value === 'Processeur AMD Ryzen 9 9900X'`, { delai: 5000 }).then(
    () => verifier("nouvelle réponse au prix de l'article", true),
    async () => verifier("nouvelle réponse au prix de l'article", false, await page.js(`document.querySelector('#rep-libelle-4')?.value`)),
  );
  verifier("prix de l'article affiché", espaces(await page.texte('[data-prix-article="4"]')).includes("519,00"), await page.texte('[data-prix-article="4"]'));
  await capture("famille");

  // 4. Vélo sur mesure : pastilles de couleur, carbone + porte-bagages bloqué
  await ajouterExemple(page, "velo", "VELO-SM", verifier);
  await attendrePrix(page, "1 820,00 €", verifier, "vélo par défaut : 1 820 € (base + Shimano 105 + roues aluminium)");
  await etape(page, "cadre");
  verifier("4 pastilles de couleur", (await page.js(`document.querySelectorAll('[data-question="couleur"] [data-visuel="couleur"]').length`)) === 4);
  await reponse(page, "cadre", "carbone");
  await etape(page, "accessoires");
  await reponse(page, "accessoires", "acc-porte");
  await page.attendre(`(document.querySelector('[data-configurateur="blocages"]')?.textContent ?? '').includes('porte-bagages')`, { delai: 5000 }).then(
    () => verifier("carbone + porte-bagages : bloqué", true),
    async () => verifier("carbone + porte-bagages : bloqué", false, espaces(await page.texte("app-configurateur"))),
  );
  await capture("velo");
}
