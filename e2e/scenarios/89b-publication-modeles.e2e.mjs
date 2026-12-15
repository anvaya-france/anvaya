// Étape U2 : brouillon, cas de test et publication du modèle « Fenêtre bois » (FEN-BOIS). Un cas
// de test enregistré depuis « Essayer » ; publication (version 1) ; un prix changé dans le
// brouillon ne touche pas l'essai côté vente (version publiée) ; le cas en écart bloque la
// publication ; nouveau prix accepté, version 2 ; retour à la version 1 (republiée en 3) ; le
// réglage est remis comme avant, et le cas de test reprend le prix de la version 3 (sinon il
// bloquerait les publications des scénarios suivants). Après 84, 87 et 89 (qui comptent sur l'effet immédiat d'un
// enregistrement), avant 90.
import { pause } from "../cdp.mjs";

const espaces = (t) => (t ?? "").replace(/[\s  ]+/g, " ").trim();
const prix = (page) => page.texte('[data-configurateur="prix-unitaire"]').then(espaces);

async function onglet(page, id) {
  await page.cliquer(`[data-onglet-fiche="${id}"]`);
  await pause(300);
}

async function ouvrirModele(page, code) {
  await page.aller("/configurateur");
  await page.attendre(`document.querySelector('tr[data-modele="${code}"] a')`, { delai: 8000 });
  await page.js(`document.querySelector('tr[data-modele="${code}"] a').click()`);
  await page.attendre(`document.querySelector('#modele-code')?.value === ${JSON.stringify(code)}`, { delai: 8000 });
}

async function notification(page, morceau, verifier, libelle) {
  await page.attendre(`(document.querySelector('app-notifications')?.textContent ?? '').includes(${JSON.stringify(morceau)})`, { delai: 8000 }).then(
    () => verifier(libelle, true),
    async () => verifier(libelle, false, espaces(await page.texte("app-notifications")) + " | " + (await page.textes(".champ-erreur, [data-erreur]")).join(" | ")),
  );
}

/** Prix affiché une fois le calcul fini et stable. */
async function prixStable(page) {
  await page.attendre(`document.querySelector('[data-configurateur="prix-unitaire"]') && !document.querySelector('[data-configurateur="calcul"]')`, { delai: 8000 });
  await pause(500);
  return prix(page);
}

/** Prix de la fenêtre par défaut dans l'essai côté vente (version publiée en vigueur). */
async function prixPublie(page) {
  await page.aller("/configurateur");
  await page.attendre(`document.querySelector('[data-essayer="FEN-BOIS-SM"]')`, { delai: 8000 });
  await page.cliquer('[data-essayer="FEN-BOIS-SM"]');
  return prixStable(page);
}

async function publier(page, verifier, libelle) {
  await page.cliquer('[data-versions="publier"]');
  await page.attendre(`document.querySelector('[data-test-publication], [data-versions="sans-tests"]')`, { delai: 8000 });
  await page.cliquer('[data-action="publier-modele"]');
  await notification(page, "publiée", verifier, libelle);
}

export default async function (page, { verifier, capture }) {
  // 1. Jamais publié : les devis suivent ce qui est enregistré.
  await page.aller("/configurateur");
  await page.attendre(`document.querySelector('[data-publication="FEN-BOIS-SM"]')`, { delai: 8000 });
  verifier("liste : jamais publié", espaces(await page.texte('[data-publication="FEN-BOIS-SM"]')) === "Jamais publié");
  await ouvrirModele(page, "FEN-BOIS");
  await page.attendre(`document.querySelector('[data-modele="publication"]')`, { delai: 8000 }).then(
    async () => verifier("bandeau : jamais publié", espaces(await page.texte('[data-modele="publication"]')).startsWith("Jamais publié")),
    () => verifier("bandeau : jamais publié", false),
  );

  // 2. Essayer (le brouillon) : la fenêtre par défaut devient un cas de test.
  await onglet(page, "essayer");
  verifier("essai : pastille « Brouillon »", await page.js(`!!document.querySelector('[data-modele="essai-brouillon"]')`));
  const p1 = await prixStable(page);
  verifier("essai : un prix", /€$/.test(p1), p1);
  await page.saisir("#cas-nom", "Fenêtre par défaut");
  await page.attendre(`!document.querySelector('[data-action="enregistrer-cas-test"]').disabled`, { delai: 5000 });
  await page.cliquer('[data-action="enregistrer-cas-test"]');
  await notification(page, "Cas de test « Fenêtre par défaut » enregistré", verifier, "cas de test enregistré");

  // 3. Tests : le cas donne son prix attendu.
  await onglet(page, "tests");
  await page.attendre(`document.querySelector('[data-cas="Fenêtre par défaut"]')`, { delai: 8000 });
  verifier("cas listé avec son prix attendu", espaces(await page.texte('[data-cas="Fenêtre par défaut"] [data-cas-attendu]')) === p1, await page.texte('[data-cas="Fenêtre par défaut"]'));
  await page.cliquer('[data-tests="lancer"]');
  await page.attendre(`document.querySelector('[data-cas="Fenêtre par défaut"] [data-cas-statut="ok"]')`, { delai: 8000 }).then(
    () => verifier("cas rejoué : prix attendu", true),
    async () => verifier("cas rejoué : prix attendu", false, espaces(await page.texte('[data-modele="tests"]'))),
  );

  // 4. Versions : publier la version 1.
  await onglet(page, "versions");
  await page.attendre(`document.querySelector('[data-versions="publier"]')`, { delai: 8000 });
  await publier(page, verifier, "version 1 publiée");
  await page.attendre(`document.querySelector('[data-version="1"][data-etat-version="en_vigueur"]')`, { delai: 8000 }).then(
    () => verifier("version 1 en vigueur", true),
    async () => verifier("version 1 en vigueur", false, espaces(await page.texte('[data-modele="versions"]'))),
  );
  await capture("versions");
  await page.attendre(`(document.querySelector('[data-modele="publication"]')?.textContent ?? '').includes('Version 1 en vigueur')`, { delai: 8000 }).then(
    () => verifier("bandeau : version 1 en vigueur", true),
    async () => verifier("bandeau : version 1 en vigueur", false, await page.texte('[data-modele="publication"]')),
  );

  // 5. Le brouillon change : deux vantaux à 150 € pour cet article.
  await onglet(page, "articles");
  await page.attendre(`document.querySelector('#reglage-mode-composition-2v')`, { delai: 8000 });
  await page.choisir("#reglage-mode-composition-2v", "Prix fixe pour cet article");
  await page.attendre(`document.querySelector('#reglage-prix-composition-2v')`);
  await page.saisir("#reglage-prix-composition-2v", "150");
  await pause(200);
  await page.cliquer('[data-reglages="enregistrer"]');
  await notification(page, "enregistrés", verifier, "réglage enregistré dans le brouillon");
  await onglet(page, "versions");
  await page.attendre(`(document.querySelector('[data-modele="publication"]')?.textContent ?? '').includes('Modifications non publiées')`, { delai: 8000 }).then(
    () => verifier("bandeau : modifications non publiées", true),
    async () => verifier("bandeau : modifications non publiées", false, await page.texte('[data-modele="publication"]')),
  );

  // 6. Le cas de test, rouvert dans « Essayer », donne le nouveau prix ; il est en écart et
  //    bloque la publication.
  await onglet(page, "tests");
  await page.attendre(`document.querySelector('[data-cas="Fenêtre par défaut"] [data-tests="ouvrir"]')`, { delai: 8000 });
  await page.cliquer('[data-cas="Fenêtre par défaut"] [data-tests="ouvrir"]');
  await page.attendre(`document.querySelector('[data-modele="essai-brouillon"]')`, { delai: 8000 });
  const p2 = await prixStable(page);
  verifier("brouillon : un autre prix", p2 !== p1 && /€$/.test(p2), `${p1} → ${p2}`);
  await onglet(page, "tests");
  await page.attendre(`document.querySelector('[data-tests="lancer"]')`, { delai: 8000 });
  await page.cliquer('[data-tests="lancer"]');
  await page.attendre(`document.querySelector('[data-cas="Fenêtre par défaut"] [data-cas-statut="ecart"]')`, { delai: 8000 }).then(
    () => verifier("cas en écart", true),
    async () => verifier("cas en écart", false, espaces(await page.texte('[data-modele="tests"]'))),
  );
  await onglet(page, "versions");
  await page.attendre(`document.querySelector('[data-versions="publier"]')`, { delai: 8000 });
  await page.cliquer('[data-versions="publier"]');
  await page.attendre(`document.querySelector('[data-versions="bloquee"]')`, { delai: 8000 }).then(
    () => verifier("publication bloquée par le cas en écart", true),
    async () => verifier("publication bloquée par le cas en écart", false, espaces(await page.texte('[data-versions="formulaire"]'))),
  );
  verifier("bouton « Publier » désactivé", await page.js(`document.querySelector('[data-action="publier-modele"]').disabled`));
  await page.cliquer('[data-versions="annuler-formulaire"]');

  // 7. Côté vente, la version 1 s'applique toujours.
  verifier("essai côté vente : prix de la version 1", (await prixPublie(page)) === p1);

  // 8. Le nouveau prix est accepté ; la version 2 est publiée et s'applique côté vente.
  await ouvrirModele(page, "FEN-BOIS");
  await onglet(page, "tests");
  await page.attendre(`document.querySelector('[data-tests="lancer"]')`, { delai: 8000 });
  await page.cliquer('[data-tests="lancer"]');
  await page.attendre(`document.querySelector('[data-action="accepter-prix-cas"]')`, { delai: 8000 });
  await page.cliquer('[data-action="accepter-prix-cas"]');
  await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`);
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await page.attendre(`document.querySelector('[data-cas="Fenêtre par défaut"] [data-cas-statut="ok"]')`, { delai: 8000 }).then(
    async () => verifier("nouveau prix accepté", espaces(await page.texte('[data-cas="Fenêtre par défaut"] [data-cas-attendu]')) === p2),
    async () => verifier("nouveau prix accepté", false, espaces(await page.texte('[data-modele="tests"]'))),
  );
  await onglet(page, "versions");
  await page.attendre(`document.querySelector('[data-versions="publier"]')`, { delai: 8000 });
  await publier(page, verifier, "version 2 publiée");
  verifier("essai côté vente : prix de la version 2", (await prixPublie(page)) === p2);

  // 9. Retour arrière : la version 1 republiée (version 3) ; le prix d'origine revient.
  await ouvrirModele(page, "FEN-BOIS");
  await onglet(page, "versions");
  await page.attendre(`document.querySelector('[data-version="1"] [data-versions="republier"]')`, { delai: 8000 });
  await page.cliquer('[data-version="1"] [data-versions="republier"]');
  await page.attendre(`document.querySelector('[data-action="republier-version"]')`);
  await page.cliquer('[data-action="republier-version"]');
  await notification(page, "Version 3 publiée", verifier, "version 1 republiée en version 3");
  await page.attendre(`document.querySelector('[data-version="3"][data-etat-version="en_vigueur"]')`, { delai: 8000 }).then(
    () => verifier("version 3 en vigueur", true),
    async () => verifier("version 3 en vigueur", false, espaces(await page.texte('[data-modele="versions"]'))),
  );
  verifier("essai côté vente : prix d'origine", (await prixPublie(page)) === p1);
  await page.aller("/configurateur");
  await page.attendre(`document.querySelector('[data-publication="FEN-BOIS-SM"]')`, { delai: 8000 });
  verifier("liste : version 3", espaces(await page.texte('[data-publication="FEN-BOIS-SM"]')) === "Version 3");

  // 10. Le réglage remis comme avant : le brouillon redevient identique à la version 3.
  await ouvrirModele(page, "FEN-BOIS");
  await onglet(page, "articles");
  await page.attendre(`document.querySelector('#reglage-mode-composition-2v')`, { delai: 8000 });
  await page.choisir("#reglage-mode-composition-2v", "prix de la réponse");
  await pause(200);
  await page.cliquer('[data-reglages="enregistrer"]');
  await notification(page, "enregistrés", verifier, "réglage remis comme avant");
  await onglet(page, "versions");
  await page.attendre(`(document.querySelector('[data-modele="publication"]')?.textContent ?? '').includes('Version 3 en vigueur')`, { delai: 8000 }).then(
    () => verifier("bandeau : brouillon identique à la version 3", true),
    async () => verifier("bandeau : brouillon identique à la version 3", false, await page.texte('[data-modele="publication"]')),
  );

  // 11. Le cas de test reprend le prix du brouillon (celui de la version 3).
  await onglet(page, "tests");
  await page.attendre(`document.querySelector('[data-tests="lancer"]')`, { delai: 8000 });
  await page.cliquer('[data-tests="lancer"]');
  await page.attendre(`document.querySelector('[data-action="accepter-prix-cas"]')`, { delai: 8000 });
  await page.cliquer('[data-action="accepter-prix-cas"]');
  await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`);
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await page.attendre(`document.querySelector('[data-cas="Fenêtre par défaut"] [data-cas-statut="ok"]')`, { delai: 8000 }).then(
    async () => verifier("cas de test au prix de la version 3", espaces(await page.texte('[data-cas="Fenêtre par défaut"] [data-cas-attendu]')) === p1),
    () => verifier("cas de test au prix de la version 3", false),
  );
}
