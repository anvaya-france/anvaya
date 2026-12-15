// Étape U6 : opérations sur les prix. Sans articles choisis, l'aperçu le dit ; + 5 % au ,90 sur
// la pose (MO-POSE) : aperçu (rien n'est écrit), application après une copie de la base (listée
// dans Sauvegarde), annulation qui rétablit le prix ; une opération programmée à demain, puis
// annulée (supprimée). Le prix de la pose finit comme au départ. Après 89d, avant 90.
import { pause } from "../cdp.mjs";

const espaces = (t) => (t ?? "").replace(/[\s  ]+/g, " ").trim();
const ligne = (nom) => `[data-operation-ligne=${JSON.stringify(nom)}]`;

async function notification(page, morceau, verifier, libelle) {
  await page.attendre(`(document.querySelector('app-notifications')?.textContent ?? '').includes(${JSON.stringify(morceau)})`, { delai: 8000 }).then(
    () => verifier(libelle, true),
    async () => verifier(libelle, false, espaces(await page.texte("app-notifications")) + " | " + (await page.textes(".champ-erreur, [data-erreur]")).join(" | ")),
  );
}

async function confirmer(page) {
  await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`);
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await pause(600);
}

async function apercu(page) {
  await page.cliquer('[data-action="apercu-operation-prix"]');
  await page.attendre(`document.querySelector('[data-operation="apercu"], [data-erreur]')`, { delai: 8000 });
}

/** Prix de vente affiché par l'aperçu pour la pose : [avant, après]. */
const prixPose = (page) =>
  page.js(`(() => { const tr = document.querySelector('[data-apercu-ligne="MO-POSE · prix de vente"]'); return tr ? [...tr.querySelectorAll('td')].slice(1, 3).map(td => td.textContent.replace(/[\\s\\u00a0\\u202f]+/g, ' ').trim()) : null; })()`);

const centimes = (t) => Math.round(Number(String(t).replace(/[^\d,-]/g, "").replace(",", ".")) * 100);

export default async function (page, { verifier, capture }) {
  await page.aller("/operations-prix");
  await page.attendre(`document.querySelector('#op-libelle') && document.querySelector('#op-famille option + option')`, { delai: 8000 });

  // 1. Sans articles : l'aperçu dit quoi choisir.
  await page.saisir("#op-libelle", "Hausse de la pose");
  await page.saisir("#op-valeur", "5");
  await apercu(page);
  verifier("sans articles : la sélection est demandée", espaces(await page.texte('[data-erreur="selection"]')).startsWith("Choisissez les articles"));

  // 2. + 5 % au ,90 sur la pose : aperçu, rien n'est écrit.
  await page.saisir("#op-articles", "MO-POSE");
  await page.choisir("#op-arrondi", "Finir en ,90 (au-dessus)");
  await apercu(page);
  await page.attendre(`document.querySelector('[data-apercu-resume]')`, { delai: 5000 });
  verifier("aperçu : 1 prix de vente", espaces(await page.texte("[data-apercu-resume]")) === "1 prix change : 1 prix de vente", await page.texte("[data-apercu-resume]"));
  const [avant, apres] = (await prixPose(page)) ?? ["", ""];
  const attendu = Math.floor((centimes(avant) * 1.05) / 100) * 100 + 90;
  verifier("aperçu : + 5 %, finir en ,90", centimes(apres) === (attendu < centimes(avant) * 1.05 ? attendu + 100 : attendu), `${avant} → ${apres}`);
  await capture("apercu");

  // 3. Appliquée : copie de la base, le prix écrit, l'opération listée.
  await page.cliquer('[data-action="creer-operation-prix"]');
  await confirmer(page);
  await notification(page, "1 prix changé.", verifier, "opération appliquée");
  await page.attendre(`document.querySelector('${ligne("Hausse de la pose")}[data-etat-operation="appliquee"]')`, { delai: 8000 }).then(
    () => verifier("historique : appliquée", true),
    async () => verifier("historique : appliquée", false, await page.texte('[data-operation="historique"]')),
  );
  await page.attendre(`document.querySelector('[data-detail-operation] [data-ligne-etat="appliquee"]')`, { delai: 5000 }).then(
    async () => verifier("détail : le prix et la copie de la base", espaces(await page.texte("[data-detail-operation]")).includes("Copie de la base faite avant : avant-prix-")),
    () => verifier("détail : le prix et la copie de la base", false),
  );
  // Le nouveau prix est celui de l'article : un nouvel aperçu part de lui.
  await page.saisir("#op-libelle", "Contrôle");
  await apercu(page);
  await page.attendre(`document.querySelector('[data-apercu-resume]')`, { delai: 5000 });
  verifier("le prix de la pose a changé", ((await prixPose(page)) ?? [""])[0] === apres, JSON.stringify(await prixPose(page)));

  // 4. Copie listée dans Paramètres › Sauvegarde.
  await page.aller("/sauvegarde");
  await page.attendre(`(document.querySelector('app-sauvegarde app-liste tbody')?.textContent ?? '').includes('Avant opération sur les prix')`, { delai: 8000 }).then(
    () => verifier("Sauvegarde : copie « Avant opération sur les prix »", true),
    () => verifier("Sauvegarde : copie « Avant opération sur les prix »", false),
  );

  // 5. Annulée : le prix revient.
  await page.aller("/operations-prix");
  await page.attendre(`document.querySelector('${ligne("Hausse de la pose")} [data-action="annuler-operation-prix"]')`, { delai: 8000 });
  await page.cliquer(`${ligne("Hausse de la pose")} [data-action="annuler-operation-prix"]`);
  await confirmer(page);
  await notification(page, "1 prix rétabli.", verifier, "opération annulée : prix rétabli");
  await page.attendre(`document.querySelector('${ligne("Hausse de la pose")}[data-etat-operation="annulee"]')`, { delai: 8000 }).then(
    () => verifier("historique : annulée", true),
    () => verifier("historique : annulée", false),
  );
  await page.saisir("#op-libelle", "Contrôle");
  await page.saisir("#op-articles", "MO-POSE");
  await page.saisir("#op-valeur", "5");
  await apercu(page);
  await page.attendre(`document.querySelector('[data-apercu-resume]')`, { delai: 5000 });
  verifier("le prix d'origine est revenu", ((await prixPose(page)) ?? [""])[0] === avant, JSON.stringify(await prixPose(page)));

  // 6. Programmée à demain, puis annulée : supprimée sans rien changer.
  const demain = await page.js(`(() => { const d = new Date(); d.setDate(d.getDate() + 1); return d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0') + '-' + String(d.getDate()).padStart(2, '0'); })()`);
  await page.saisir("#op-libelle", "Hausse programmée");
  await page.js(`(() => { const el = document.querySelector('#op-date'); el.value = ${JSON.stringify(demain)}; el.dispatchEvent(new Event('change', { bubbles: true })); })()`);
  await apercu(page);
  await page.attendre(`document.querySelector('[data-action="creer-operation-prix"]')`, { delai: 5000 });
  verifier("bouton « Programmer au … »", espaces(await page.texte('[data-action="creer-operation-prix"]')).startsWith("Programmer au"));
  await page.cliquer('[data-action="creer-operation-prix"]');
  await confirmer(page);
  await notification(page, "Opération programmée", verifier, "opération programmée");
  await page.attendre(`document.querySelector('${ligne("Hausse programmée")}[data-etat-operation="programmee"]')`, { delai: 8000 }).then(
    async () => verifier("historique : programmée", espaces(await page.texte(`${ligne("Hausse programmée")} [data-etat-lisible]`)).startsWith("Programmée au")),
    () => verifier("historique : programmée", false),
  );
  await capture("historique");
  await page.cliquer(`${ligne("Hausse programmée")} [data-action="annuler-operation-prix"]`);
  await confirmer(page);
  await notification(page, "Opération programmée supprimée", verifier, "programmée annulée : supprimée");
  await page.attendre(`!document.querySelector('${ligne("Hausse programmée")}')`, { delai: 5000 }).then(
    () => verifier("historique : la programmée a disparu", true),
    () => verifier("historique : la programmée a disparu", false),
  );
}
