// Clippy, l'assistant (docs/clippy.md), en mode pas à pas :
// - hors ligne : « Où sont les familles d'articles ? » montre l'entrée du menu, ouvre l'écran,
//   et la démonstration se termine sur cet écran ;
// - « Pourquoi ça bloque ? » sur un formulaire en erreur : les champs sont montrés, et la saisie
//   de l'utilisateur est gardée à la fin ;
// - avec une clé (faux Gemini local, jamais Google) : Clippy navigue puis remplit le formulaire ;
//   « Enregistrer » est seulement montré, aucun client n'est créé ; « Garder la saisie » ;
// - les noms des clients ne partent pas chez Gemini ;
// - Gemini indisponible : un nouvel essai, puis l'aide locale répond.
import { pause } from "../cdp.mjs";
import { enveloppe, oublier, reference, repondre, requetes, texteEnvoye } from "../gemini-factice.mjs";

const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);

/** Réglages de Clippy : pas à pas, avec ou sans clé (le coffre est en mémoire pendant les tests). */
const regler = (page, { cleApi = null, effacerCle = false, vitesse = "manuel" } = {}) =>
  invoquer(page, "enregistrer_parametres_clippy", { saisie: { modele: "gemini-2.5-flash", vitesse, cleApi, effacerCle } });

async function ouvrirClippy(page) {
  await page.attendre(`document.querySelector('[data-clippy="bouton"]')`, { delai: 15000 });
  if (!(await page.js(`!!document.querySelector('[data-clippy="panneau"]')`))) await page.cliquer('[data-clippy="bouton"]');
  await page.attendre(`document.querySelector('[data-clippy="saisie"]')`);
}

async function demander(page, question) {
  await ouvrirClippy(page);
  await page.saisir('[data-clippy="saisie"]', question);
  await page.cliquer('[data-clippy="envoyer"]');
}

const enDemonstration = (page) => page.js(`!!document.querySelector('[data-clippy="simulation"]')`);

/** Fait défiler la démonstration (pas à pas) jusqu'à sa fin. */
async function allerAuBout(page, max = 10) {
  for (let i = 0; i < max && (await enDemonstration(page)); i++) {
    await page.cliquer('[data-clippy="suivant"]');
    await pause(600);
  }
}

async function attendreRequetes(n) {
  for (let i = 0; i < 100 && requetes.length < n; i++) await pause(100);
}

export default async function (page, { verifier, capture }) {
  oublier();
  const sansCle = await regler(page, { effacerCle: true });
  verifier("Clippy sans clé, pas à pas", !!sansCle.ok, JSON.stringify(sansCle.erreur));

  try {
    // --- 1. Hors ligne : où se trouve un écran ------------------------------------------------
    await page.aller("/tableau");
    await demander(page, "Où sont les familles d'articles ?");
    await page.attendre(`document.querySelector('[data-clippy="bulle"]')`, { delai: 8000 }).then(
      () => verifier("hors ligne : démonstration lancée", true),
      (e) => verifier("hors ligne : démonstration lancée", false, e.message),
    );
    // Le projecteur se pose sur l'entrée « Familles d'articles » du menu (après le défilement).
    const surLEntree = `(() => {
      const lien = document.querySelector('aside a[data-menu="bibliotheque.familles"]');
      const halo = document.querySelector('[data-clippy="spotlight"]');
      if (!lien || !halo) return false;
      const l = lien.getBoundingClientRect(), h = halo.getBoundingClientRect();
      const x = l.left + l.width / 2, y = l.top + l.height / 2;
      return x >= h.left && x <= h.right && y >= h.top && y <= h.bottom && l.top >= 0 && l.bottom <= innerHeight;
    })()`;
    await page.attendre(surLEntree, { delai: 5000 }).catch(() => {});
    // Il y reste : le menu peut encore bouger (groupes qui s'ouvrent), le projecteur le suit.
    await pause(1200);
    verifier("l'entrée du menu est montrée (groupe ouvert, projecteur dessus)", await page.js(surLEntree));
    await capture("montrer");
    await allerAuBout(page);
    verifier("la démonstration se termine sur l'écran montré", (await page.js("location.pathname")) === "/structure/familles-articles");
    await ouvrirClippy(page);
    const reponse = await page.texte('[data-clippy="panneau"]');
    verifier("réponse : la place dans le menu", reponse.includes("Bibliothèque › Référentiel › Familles d'articles"), reponse.slice(-300));
    verifier("hors ligne : rien n'est parti", requetes.length === 0, String(requetes.length));

    // --- 2. « Pourquoi ça bloque ? » sans perdre la saisie --------------------------------------
    await page.aller("/clients/nouveau");
    await page.attendre(`document.querySelector('#nom')`, { delai: 8000 });
    await page.saisir("#nom", "Saisie Clippy");
    await page.saisir("#email", "pas-un-email");
    await page.cliquer('[data-formulaire="client"] button[type="submit"]');
    await page.attendre(`document.querySelector('main .champ-erreur')`, { delai: 5000 });
    await ouvrirClippy(page);
    await page.attendre(`document.querySelector('[data-clippy="docteur"] button')`, { delai: 5000 }).then(
      () => verifier("alertes de l'écran repérées", true),
      (e) => verifier("alertes de l'écran repérées", false, e.message),
    );
    await page.cliquer('[data-clippy="docteur"] button');
    await page.attendre(`document.querySelector('[data-clippy="bulle"]')`, { delai: 8000 }).then(
      () => verifier("diagnostic : champs en erreur montrés", true),
      (e) => verifier("diagnostic : champs en erreur montrés", false, e.message),
    );
    await capture("diagnostic");
    await allerAuBout(page);
    verifier("diagnostic : on reste sur le formulaire", (await page.js("location.pathname")) === "/clients/nouveau");
    verifier("diagnostic : la saisie est gardée", (await page.js(`document.querySelector('#nom').value`)) === "Saisie Clippy");

    // --- 3. Avec une clé : naviguer, remplir, « Enregistrer » seulement montré -----------------
    const avecCle = await regler(page, { cleApi: "AIzaFausseCleDeTest1234" });
    verifier("clé enregistrée (coffre de test)", !!avecCle.ok, JSON.stringify(avecCle.erreur));
    const avant = (await invoquer(page, "lister_clients", { inclureArchives: true })).ok?.length;
    oublier();
    repondre(() =>
      enveloppe({
        reponse: "J'ouvre le formulaire d'un nouveau client.",
        plan: {
          titre: "Nouveau client",
          continuerApres: true,
          actions: [{ type: "naviguer", titre: "Nouveau client", explication: "Le formulaire client.", route: "/clients/nouveau" }],
        },
      }),
    );
    repondre((r) =>
      enveloppe({
        reponse: "Je remplis le nom ; à vous d'enregistrer.",
        plan: {
          titre: "Nouveau client",
          continuerApres: false,
          actions: [
            { type: "saisir", titre: "Nom", explication: "Le nom du client.", refId: reference(r, "Nom", "input"), valeur: "Bois et Fils" },
            { type: "cliquer", titre: "Enregistrer", explication: "Enregistrez le client.", refId: reference(r, "Enregistrer le client", "button") },
          ],
        },
      }),
    );
    await page.aller("/tableau");
    await demander(page, "Crée le client Bois et Fils");
    await page.attendre(`document.querySelector('#nom')?.value === 'Bois et Fils'`, { delai: 15000 }).then(
      () => verifier("Clippy navigue puis remplit le formulaire", true),
      async (e) => verifier("Clippy navigue puis remplit le formulaire", false, (await page.texte('[data-clippy="bulle"]')) ?? e.message),
    );
    verifier("deux appels : la question, puis le nouvel écran", requetes.length === 2, String(requetes.length));
    verifier(
      "la carte des écrans part avec la question",
      JSON.stringify(requetes[0]?.corps ?? {}).includes("Bibliothèque › Référentiel › Familles d'articles → /structure/familles-articles"),
    );
    verifier("« Enregistrer le client » marqué comme écriture", /"Enregistrer le client".*ÉCRITURE_BASE/.test(texteEnvoye(requetes[1] ?? {})));
    await page.cliquer('[data-clippy="suivant"]');
    await pause(800);
    verifier("étape « Enregistrer » : montrée seulement", (await page.texte('[data-clippy="bulle"]'))?.includes("Enregistrer"));
    verifier(
      "fin : « Effacer la saisie » et « Revenir à la page de départ » proposés",
      await page.js(`!!document.querySelector('[data-clippy="effacer"]') && !!document.querySelector('[data-clippy="revenir"]')`),
    );
    await capture("garder");
    await page.cliquer('[data-clippy="suivant"]');
    await pause(600);
    verifier(
      "« Garder la saisie » : le formulaire rempli reste affiché",
      !(await enDemonstration(page)) && (await page.js("location.pathname")) === "/clients/nouveau" && (await page.js(`document.querySelector('#nom').value`)) === "Bois et Fils",
    );
    const apres = (await invoquer(page, "lister_clients", { inclureArchives: true })).ok?.length;
    verifier("aucun client enregistré par Clippy", typeof avant === "number" && apres === avant, `${avant} → ${apres}`);

    // --- 4. Les noms des clients ne partent pas -----------------------------------------------
    // Seul, le scénario part d'une base vide : un client à nom reconnaissable.
    const clients = (await invoquer(page, "lister_clients", { inclureArchives: false })).ok ?? [];
    if (!clients.length) await invoquer(page, "creer_client", { client: { type: "copropriete", raisonSociale: "Résidence Les Tilleuls" } });
    oublier();
    repondre(() => enveloppe({ reponse: "Je vois la liste de vos clients.", plan: null }));
    await page.aller("/clients");
    await page.attendre(`document.querySelectorAll('[data-client-lien]').length > 0`, { delai: 8000 });
    const noms = await page.js(`[...document.querySelectorAll('[data-client-lien]')].map((a) => a.textContent.trim())`);
    await demander(page, "Que vois-tu ?");
    await attendreRequetes(1);
    const envoye = JSON.stringify(requetes[0]?.corps ?? {});
    verifier("liste des clients : des fiches, pas de noms", envoye.includes("Fiche client") && !noms.some((n) => envoye.includes(n)), noms.find((n) => envoye.includes(n)));

    // --- 5. Gemini indisponible : un nouvel essai, puis l'aide locale --------------------------
    oublier();
    await page.aller("/tableau");
    await demander(page, "Où sont les débiteurs ?");
    await attendreRequetes(2);
    await page.attendre(`document.querySelector('[data-clippy="bulle"]')`, { delai: 10000 }).catch(() => {});
    await allerAuBout(page);
    await ouvrirClippy(page);
    const secours = await page.texte('[data-clippy="panneau"]');
    verifier("Gemini surchargé : réessayé une fois", requetes.length === 2, String(requetes.length));
    verifier("puis l'aide locale répond", secours.includes("réponse locale de secours") && secours.includes("Trésorerie › Clients › Débiteurs"), secours.slice(-300));
  } finally {
    oublier();
    await regler(page, { effacerCle: true, vitesse: "normale" });
    await page.js(`document.querySelector('[data-clippy="panneau"]') && document.querySelector('[data-clippy="bouton"]').click()`).catch(() => {});
  }
}
