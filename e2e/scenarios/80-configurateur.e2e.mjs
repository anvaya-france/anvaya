// Configurateur (étape C6) : « Fenêtre bois sur mesure », installée avec le catalogue d'exemple
// de la base neuve. Étapes, vignettes avec plus-values, dimensions et grille de prix, dessin
// (vantaux cliquables, vue extérieure), réponse fixée par une règle, erreurs et blocage,
// délai RAL, mode client, récapitulatif ; badge et bouton dans la Bibliothèque. Étape U1 : valeur
// acceptée proposée sous un nombre refusé, réponse grisée expliquée et rendue possible.
import { pause } from "../cdp.mjs";

const espaces = (t) => (t ?? "").replace(/[\s  ]+/g, " ").trim();
const prix = async (page) => espaces(await page.texte('[data-configurateur="prix-unitaire"]'));

/** Attend que le prix affiché soit `attendu` (le calcul est fait par le serveur). */
async function attendrePrix(page, attendu, verifier, libelle) {
  await page
    .attendre(`(document.querySelector('[data-configurateur="prix-unitaire"]')?.textContent ?? '').replace(/[\\s  ]+/g, ' ').trim() === ${JSON.stringify(attendu)}`, { delai: 5000 })
    .then(
      () => verifier(libelle, true),
      async () => verifier(libelle, false, await prix(page)),
    );
}

async function etape(page, code) {
  await page.cliquer(`[data-etape="${code}"]`);
  await page.attendre(
    code === "recapitulatif" ? `document.querySelector('[data-configurateur="recapitulatif"]')` : `document.querySelector('[data-etape-active="${code}"]')`,
  );
}

const reponse = (page, chemin, code) => page.cliquer(`[data-question="${chemin}"] [data-reponse="${code}"]`);

async function nombre(page, chemin, valeur) {
  await page.saisir(`input[data-question="${chemin}"]`, valeur);
  await pause(400);
}

export default async function (page, { verifier, capture }) {
  // 1. Gestion › Articles › Produits configurables : l'exemple est là ; « Essayer »
  await page.aller("/configurateur");
  await page.attendre(`document.querySelector('[data-produit="FEN-BOIS-SM"]')`, { delai: 8000 }).then(
    () => verifier("fenêtre bois de l'exemple listée", true),
    async () => verifier("fenêtre bois de l'exemple listée", false, await page.texte("main")),
  );
  verifier("exemple déjà installé : pas de bouton d'ajout", !(await page.js(`!!document.querySelector('[data-exemple="fenetre"]')`)));
  await page.cliquer('[data-essayer="FEN-BOIS-SM"]');
  await page.attendre(`document.querySelector('[data-configurateur="prix-unitaire"]') && document.querySelector('[data-etape-active]')`, { delai: 8000 });
  verifier("titre de l'essai", espaces(await page.texte('[data-configurateur="titre"]')) === "Configurer Fenêtre bois sur mesure");
  const etapes = await page.js(`[...document.querySelectorAll('[data-etape]')].map(b => b.dataset.etape).join(',')`);
  verifier("étapes dans l'ordre", etapes === "bois,dimensions,composition,vantaux,vitrage,couleurs,quincaillerie,pose,recapitulatif", etapes);
  // Par défaut : 1 000 × 1 250 mm, deux vantaux → 640 € + 120 €.
  await attendrePrix(page, "760,00 €", verifier, "prix par défaut : 760,00 €");
  verifier("délai : 4 semaines", espaces(await page.texte('[data-configurateur="delai"]')).endsWith("4 semaines"));

  // 2. Bois : vignettes avec la plus-value face au chêne de série
  verifier("chêne de série", espaces(await page.texte('[data-surcout="chene"]')) === "de série");
  verifier("mélèze + 50 €", espaces(await page.texte('[data-surcout="meleze"]')) === "+ 50,00 €", await page.texte('[data-surcout="meleze"]'));
  verifier("pin − 90 €", espaces(await page.texte('[data-surcout="pin"]')) === "− 90,00 €");
  await reponse(page, "essence", "meleze");
  await attendrePrix(page, "810,00 €", verifier, "mélèze : 810,00 €");
  await capture("bois");
  await reponse(page, "essence", "chene");
  await attendrePrix(page, "760,00 €", verifier, "retour au chêne");

  // 3. Dimensions : grille de prix ; une largeur hors bornes est refusée sous le champ
  await page.cliquer('[data-configurateur="suivant"]');
  await page.attendre(`document.querySelector('[data-etape-active="dimensions"]')`);
  await nombre(page, "largeur", "3000");
  await page.attendre(`document.querySelector('[data-erreur="largeur"]')`, { delai: 5000 }).then(
    async () => verifier("largeur 3 000 mm refusée sous le champ", espaces(await page.texte('[data-erreur="largeur"]')) === "Au plus 2400 mm.", await page.texte('[data-erreur="largeur"]')),
    () => verifier("largeur 3 000 mm refusée sous le champ", false, "pas de message"),
  );
  await attendrePrix(page, "Sur demande", verifier, "hors grille : sur demande");
  await page.cliquer('[data-configurateur="suivant"]');
  await pause(300);
  verifier("« Suivant » reste sur l'étape en erreur", await page.js(`!!document.querySelector('[data-etape-active="dimensions"]')`));
  verifier("pastille en erreur", await page.js(`!!document.querySelector('[data-etape="dimensions"] [data-etape-erreur]')`));
  // Valeur acceptée la plus proche, proposée sous le champ ; un clic la donne.
  verifier("valeur proposée : 2400 mm", espaces(await page.texte('[data-propositions="largeur"] [data-proposition]')) === "2400 mm", await page.texte('[data-propositions="largeur"]'));
  await page.cliquer('[data-propositions="largeur"] [data-proposition]');
  await page.attendre(`!document.querySelector('[data-erreur="largeur"]')`, { delai: 5000 }).then(
    () => verifier("2400 mm appliquée : plus d'erreur", true),
    async () => verifier("2400 mm appliquée : plus d'erreur", false, await page.texte('[data-erreur="largeur"]')),
  );
  verifier("le champ montre 2400", (await page.js(`document.querySelector('input[data-question="largeur"]').value`)) === "2400");
  await nombre(page, "largeur", "1200");
  await nombre(page, "hauteur", "1 450");
  await attendrePrix(page, "870,00 €", verifier, "1 200 × 1 450 mm : 750 € + 120 €");
  verifier("deux vantaux dessinés", (await page.js(`document.querySelectorAll('[data-dessin-vantail]').length`)) === 2);

  // 4. Composition : trois vantaux sous 1 200 mm → bloqué ; deux vantaux repris
  await etape(page, "composition");
  await etape(page, "dimensions");
  await nombre(page, "largeur", "1100");
  await etape(page, "composition");
  await reponse(page, "composition", "3v");
  await page.attendre(`document.querySelector('[data-configurateur="blocages"]')`, { delai: 5000 }).then(
    () => verifier("trois vantaux à 1 100 mm : bloqué", true),
    () => verifier("trois vantaux à 1 100 mm : bloqué", false),
  );
  verifier("message du blocage", espaces(await page.texte('[data-configurateur="blocages"]')).includes("Largeur insuffisante pour trois vantaux"));
  await reponse(page, "composition", "2v");
  await etape(page, "dimensions");
  await nombre(page, "largeur", "1200");
  await attendrePrix(page, "870,00 €", verifier, "deux vantaux, 1 200 mm : 870,00 €");
  verifier("blocage levé", !(await page.js(`!!document.querySelector('[data-configurateur="blocages"]')`)));

  // 4b. Réponse grisée expliquée (étape U1) : à 600 mm, deux vantaux ne sont pas possibles ;
  //     « Pourquoi ? » donne la largeur qu'il faut, et le bouton l'applique avec deux vantaux.
  await etape(page, "dimensions");
  await nombre(page, "largeur", "600");
  await etape(page, "composition");
  await page.attendre(`document.querySelector('[data-question="composition"] [data-reponse="2v"][data-indisponible="true"]')`, { delai: 5000 }).then(
    () => verifier("deux vantaux grisés à 600 mm", true),
    () => verifier("deux vantaux grisés à 600 mm", false),
  );
  await reponse(page, "composition", "2v");
  await page.attendre(`document.querySelector('[data-explication="composition"] [data-deblocage="largeur"]')`, { delai: 6000 }).then(
    () => verifier("explication ouverte, avec ce qui le rend possible", true),
    async () => verifier("explication ouverte, avec ce qui le rend possible", false, espaces(await page.texte('[data-explication="composition"]'))),
  );
  verifier(
    "pourquoi : la largeur",
    espaces(await page.texte('[data-explication="composition"] [data-motif]')) === "Largeur : au moins 700 mm (actuellement 600 mm)",
    await page.texte('[data-explication="composition"] [data-motif]'),
  );
  verifier("ce qui le rend possible : 700 mm", espaces(await page.texte('[data-explication="composition"] [data-deblocage="largeur"]')) === "Largeur : 700 mm");
  await capture("pourquoi-grisee");
  await page.cliquer('[data-explication="composition"] [data-deblocage="largeur"]');
  await page.attendre(`document.querySelector('[data-question="composition"] [data-reponse="2v"][aria-checked="true"]')`, { delai: 5000 }).then(
    () => verifier("deux vantaux choisis avec la largeur proposée", true),
    () => verifier("deux vantaux choisis avec la largeur proposée", false),
  );
  verifier("explication refermée", !(await page.js(`!!document.querySelector('[data-explication]')`)));
  await etape(page, "dimensions");
  verifier("largeur passée à 700 mm", (await page.js(`document.querySelector('input[data-question="largeur"]').value`)) === "700");
  await nombre(page, "largeur", "1200");
  await attendrePrix(page, "870,00 €", verifier, "retour à 1 200 mm : 870,00 €");

  // 5. Ouvertures : cliquer sur le vantail 2 du dessin ouvre son onglet ; soufflet + 45 €
  await page.js(`document.querySelector('[data-dessin-vantail="2"]').dispatchEvent(new MouseEvent('click', { bubbles: true }))`);
  await page.attendre(`document.querySelector('[data-etape-active="vantaux"] [data-instance="vantaux[2]"][aria-selected="true"]')`, { delai: 5000 }).then(
    () => verifier("clic sur le vantail 2 : son onglet", true),
    () => verifier("clic sur le vantail 2 : son onglet", false),
  );
  verifier("soufflet + 45 €", espaces(await page.texte('[data-question="vantaux[2].ouverture"] [data-surcout="soufflet"]')) === "+ 45,00 €");
  await reponse(page, "vantaux[2].ouverture", "soufflet");
  await attendrePrix(page, "915,00 €", verifier, "vantail 2 à soufflet : 915,00 €");
  await capture("ouvertures");

  // 6. Vitrage : triple vitrage au m² (95 € × 1,74 m²)
  await etape(page, "vitrage");
  verifier("triple vitrage + 165,30 €", espaces(await page.texte('[data-surcout="tv"]')) === "+ 165,30 €", await page.texte('[data-surcout="tv"]'));
  await reponse(page, "vitrage", "tv");
  await attendrePrix(page, "1 080,30 €", verifier, "triple vitrage : 1 080,30 €");

  // 7. Couleurs : RAL extérieur → une semaine de plus ; vue extérieure en gris anthracite
  await etape(page, "couleurs");
  await reponse(page, "couleur_ext", "ral7016");
  await attendrePrix(page, "1 145,30 €", verifier, "RAL 7016 extérieur : 1 145,30 €");
  verifier("délai : 5 semaines", espaces(await page.texte('[data-configurateur="delai"]')).endsWith("5 semaines"));
  await page.cliquer('[data-vue="exterieur"]');
  await pause(300);
  const couleur = await page.js(`document.querySelector('[data-dessin="menuiserie"]')?.dataset.vue + ' ' + document.querySelector('[data-dessin="menuiserie"] rect')?.getAttribute('fill')`);
  verifier("vue extérieure en gris anthracite", couleur === "exterieur #383e42", couleur);
  await page.cliquer('[data-vue="interieur"]');

  // 8. Quincaillerie : poignée à clé + 15 € exactement ; sécurité renforcée l'impose
  await etape(page, "quincaillerie");
  verifier("poignée à clé + 15 €", espaces(await page.texte('[data-surcout="cle"]')) === "+ 15,00 €");
  await reponse(page, "poignee", "cle");
  await attendrePrix(page, "1 160,30 €", verifier, "poignée à clé : + 15,00 €");
  await reponse(page, "poignee", "standard");
  await attendrePrix(page, "1 145,30 €", verifier, "retour à la poignée standard");
  await reponse(page, "securite", "renforcee");
  await page.attendre(`document.querySelector('[data-fixee="poignee"]')`, { delai: 5000 }).then(
    () => verifier("sécurité renforcée : poignée à clé imposée", true),
    () => verifier("sécurité renforcée : poignée à clé imposée", false),
  );
  await attendrePrix(page, "1 245,30 €", verifier, "sécurité renforcée + poignée à clé : 1 245,30 €");
  await capture("quincaillerie");
  await reponse(page, "securite", "standard");
  await attendrePrix(page, "1 145,30 €", verifier, "sécurité standard : la poignée standard revient");

  // 9. Mode client : coût et marge masqués
  verifier("coût et marge visibles", await page.js(`!!document.querySelector('[data-configurateur="cout"]')`));
  await page.cliquer('[data-configurateur="mode-client"]');
  await pause(300);
  verifier("mode client : coût et marge masqués", !(await page.js(`!!document.querySelector('[data-configurateur="cout"]')`)));
  await capture("mode-client");
  await page.cliquer('[data-configurateur="mode-client"]');

  // 10. Récapitulatif : texte de ligne, choix, nomenclature
  await etape(page, "recapitulatif");
  verifier("texte de la ligne", espaces(await page.texte('[data-configurateur="texte"]')) === "Fenêtre bois Chêne Deux vantaux, 1200 × 1450 mm", await page.texte('[data-configurateur="texte"]'));
  verifier("récapitulatif : vantail 2 à soufflet", espaces(await page.texte('[data-recap="vantaux[2]"]')).includes("À soufflet"));
  verifier("nomenclature : la fenêtre et sa poignée", await page.js(`!!document.querySelector('[data-nomenclature="FEN-BOIS-SM"]') && !!document.querySelector('[data-nomenclature="POI-FEN-STD"]')`));
  await capture("recapitulatif");

  // 11. Bibliothèque : badge « Configurable », « Configurer (essai) » sur la fiche
  await page.aller("/bibliotheque");
  await page.attendre(`[...document.querySelectorAll('app-liste tbody tr')].some(tr => tr.textContent.includes('FEN-BOIS-SM') && tr.querySelector('[data-configurable]'))`, { delai: 8000 }).then(
    () => verifier("Bibliothèque : badge « Configurable »", true),
    () => verifier("Bibliothèque : badge « Configurable »", false),
  );
  await page.js(`[...document.querySelectorAll('a[data-article-lien]')].find(a => a.textContent.trim() === 'Fenêtre bois sur mesure').click()`);
  await page.attendre(`document.querySelector('[data-fiche="configurer"]')`, { delai: 8000 }).then(
    () => verifier("fiche : « Configurer (essai) »", true),
    () => verifier("fiche : « Configurer (essai) »", false),
  );
  verifier("fiche : prix « Sur mesure »", espaces(await page.texte('[data-fiche="prix"]')) === "Sur mesure");
}
