// Comptabilité, étape 10C (docs/comptabilite.md) : écritures saisies et états.
// - « + Nouveau › Écriture comptable » : équilibre en direct, Entrée ajoute la ligne qui équilibre,
//   compte collectif sans client refusé, enregistrement, modification, suppression ;
// - saisie au kilomètre : deux pièces au clavier, enregistrées ensemble ;
// - consultation de compte, grand livre, balance (générale, clients), journaux et leurs aperçus.
import { pause } from "../cdp.mjs";

const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);
// Date du jour locale, comme celle de l'application (`toISOString` donne la date UTC : la veille
// entre minuit et 1 h du matin, heure de Paris).
const iso = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

/** Saisit dans le champ `col` de la ligne `i` d'une table de saisie. */
const cellule = (page, i, col, valeur) => page.saisir(`tr[data-ligne="${i}"] [data-col="${col}"]`, valeur);

/** Entrée dans le champ `col` de la ligne `i`. */
const entree = (page, i, col) =>
  page.js(`document.querySelector('tr[data-ligne="${i}"] [data-col="${col}"]').dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))`);

/** Valeur d'un champ et événement `change` (champs lus à la validation). */
const changer = (page, selecteur, valeur) =>
  page.js(`(() => { const el = document.querySelector(${JSON.stringify(selecteur)}); el.value = ${JSON.stringify(valeur)}; el.dispatchEvent(new Event('change', { bubbles: true })); })()`);

/** Ouvre l'aperçu PDF d'un état, vérifie qu'il s'affiche, puis le ferme. */
async function apercu(page, verifier, action, nom) {
  await page.cliquer(`[data-action="${action}"]`);
  await page.attendre(`document.querySelector('[data-apercu="cadre"]')`, { delai: 15000 }).then(
    () => verifier(nom, true),
    async (e) => verifier(nom, false, (await page.texte("app-apercu-pdf")) ?? e.message),
  );
  await page.cliquer('[data-apercu="fermer"]');
  await pause(300);
}

export default async function (page, { verifier, capture }) {
  // Joué seul, le scénario part d'une entreprise sans fiche.
  const societe = (await invoquer(page, "lire_societe")).ok;
  if (societe && !(societe.raisonSociale?.trim() && societe.siret && societe.tvaIntracom && societe.adresseLigne1)) {
    await invoquer(page, "enregistrer_societe", {
      societe: {
        ...societe,
        raisonSociale: societe.raisonSociale?.trim() || "Atelier des Comptes",
        adresseLigne1: societe.adresseLigne1 || "1 rue du Bois",
        codePostal: societe.codePostal || "69001",
        ville: societe.ville || "Lyon",
        siret: societe.siret || "73282932000074",
        tvaIntracom: societe.tvaIntracom || "FR44732829320",
      },
    });
  }
  const client = (
    await invoquer(page, "creer_client", {
      client: { type: "particulier", nom: "Saisie", prenom: "Sacha", adresse: { id: null, type: "facturation", libelle: null, destinataire: null, ligne1: "3 rue des Livres", ligne2: null, codePostal: "69003", ville: "Lyon", pays: null, parDefaut: true } },
    })
  ).ok;
  const code = client?.code;
  verifier("client créé", !!code, JSON.stringify(client));

  // --- « + Nouveau › Écriture comptable » ------------------------------------------------------
  await page.cliquer('[data-menu="nouveau"]');
  await page.attendre(`document.querySelector('a[data-menu="nouveau.ecriture"]')`);
  await page.cliquer('a[data-menu="nouveau.ecriture"]');
  await page.attendre(`location.pathname === '/ecritures/nouvelle' && document.querySelector('[data-champ="journal"] option')`, { delai: 8000 }).then(
    () => verifier("« + Nouveau › Écriture comptable » ouvre le formulaire", true),
    (e) => verifier("« + Nouveau › Écriture comptable » ouvre le formulaire", false, e.message),
  );
  verifier("journal OD par défaut", (await page.js(`document.querySelector('[data-champ="journal"]').value`)) === "OD");
  await page.choisir('[data-champ="journal"]', "BQ");
  await page.saisir('[data-champ="pieceRef"]', "REL-E2E-1");
  await page.saisir('[data-champ="libelle"]', "Frais de tenue de compte");
  await cellule(page, 0, "compte", "627");
  await cellule(page, 0, "debit", "12,5");
  await cellule(page, 1, "compte", "512");
  await cellule(page, 1, "credit", "10");
  await pause(200);
  verifier("écart affiché", (await page.texte('[data-total="ecart"]')).includes("Écart"), await page.texte('[data-total="ecart"]'));
  verifier("débit mis en forme en quittant le champ", (await page.js(`document.querySelector('tr[data-ligne="0"] [data-col="debit"]').value`)) === "12,50");
  // Entrée sur la dernière ligne : une ligne de plus, avec le montant qui équilibre.
  await entree(page, 1, "credit");
  await pause(300);
  verifier("Entrée ajoute la ligne qui équilibre", (await page.js(`document.querySelector('tr[data-ligne="2"] [data-col="credit"]')?.value`)) === "2,50");
  await page.cliquer('tr[data-ligne="2"] [data-action="supprimer-ligne"]');
  await page.cliquer('[data-action="equilibrer"]');
  await pause(200);
  verifier("« Équilibrer » reporte l'écart sur la dernière ligne", (await page.texte('[data-total="ecart"]')).includes("Équilibrée"), await page.texte('[data-total="ecart"]'));
  await capture("ecriture-formulaire");
  await page.cliquer('[data-action="enregistrer-ecriture"]');
  await page.attendre(`/^\\/ecritures\\/\\d+$/.test(location.pathname) && document.querySelector('[data-ecriture="lignes"]')`, { delai: 8000 }).then(
    () => verifier("écriture enregistrée, sa fiche s'ouvre", true),
    async (e) => verifier("écriture enregistrée, sa fiche s'ouvre", false, (await page.texte('[data-ecriture="erreur"]')) ?? e.message),
  );
  const id = Number(await page.js(`location.pathname.split('/')[2]`));
  const lue = (await invoquer(page, "lire_ecriture", { id })).ok;
  verifier(
    "journal BQ, 627 au débit, 512 au crédit, manuelle",
    lue?.journal === "BQ" && lue?.origine === "manuelle" && lue?.lignes.map((l) => `${l.compte}:${l.debit}:${l.credit}`).join(",") === "627:1250:0,512:0:1250",
    JSON.stringify(lue?.lignes),
  );

  // Modifier : le libellé change.
  await page.cliquer('[data-action="modifier-ecriture"]');
  await page.attendre(`location.pathname === '/ecritures/${id}/modifier' && document.querySelector('tr[data-ligne="1"] [data-col="compte"]')?.value === '512'`, { delai: 8000 });
  await page.saisir('[data-champ="libelle"]', "Frais bancaires de novembre");
  await page.cliquer('[data-action="enregistrer-ecriture"]');
  await page.attendre(`location.pathname === '/ecritures/${id}' && document.querySelector('h1')?.textContent.includes('Frais bancaires de novembre')`, { delai: 8000 }).then(
    () => verifier("écriture modifiée", true),
    (e) => verifier("écriture modifiée", false, e.message),
  );

  // --- Compte collectif : le client est obligatoire ---------------------------------------------
  await page.aller("/ecritures/nouvelle");
  await page.attendre(`document.querySelector('[data-champ="journal"] option')`, { delai: 8000 });
  await page.saisir('[data-champ="pieceRef"]', "OD-E2E-1");
  await page.saisir('[data-champ="libelle"]', "Pénalités de retard facturées");
  await cellule(page, 0, "compte", "411");
  await cellule(page, 0, "debit", "40");
  await cellule(page, 1, "compte", "7631");
  await cellule(page, 1, "credit", "40");
  await pause(200);
  verifier("avertissement sur un compte client", await page.js(`!!document.querySelector('[data-ecriture="avertissement-tiers"]')`));
  await page.cliquer('[data-action="enregistrer-ecriture"]');
  await page.attendre(`document.querySelector('[data-ecriture="erreur"]')?.textContent.includes('collectif')`, { delai: 8000 }).then(
    () => verifier("411 sans client refusé", true),
    async (e) => verifier("411 sans client refusé", false, (await page.texte('[data-ecriture="erreur"]')) ?? e.message),
  );
  verifier("la ligne fautive est repérée", await page.js(`document.querySelector('tr[data-ligne="0"]').classList.contains('bg-rose-50')`));
  await cellule(page, 0, "tiers", code);
  await page.cliquer('[data-action="enregistrer-ecriture"]');
  await page.attendre(`/^\\/ecritures\\/\\d+$/.test(location.pathname)`, { delai: 8000 }).then(
    () => verifier("avec le client : enregistrée", true),
    async (e) => verifier("avec le client : enregistrée", false, (await page.texte('[data-ecriture="erreur"]')) ?? e.message),
  );

  // --- Saisie au kilomètre ----------------------------------------------------------------------
  await page.aller("/ecritures/saisie");
  await page.attendre(`document.querySelector('[data-champ="journal"] option') && document.querySelector('tr[data-ligne="0"]')`, { delai: 8000 });
  const jour = String(Number(iso().slice(8, 10)));
  await changer(page, '[data-champ="mois"]', iso().slice(0, 7));
  await cellule(page, 0, "jour", jour);
  await cellule(page, 0, "piece", "KM-001");
  await cellule(page, 0, "compte", "6226");
  await cellule(page, 0, "libelle", "Honoraires de l'expert");
  await cellule(page, 0, "debit", "300");
  await entree(page, 0, "debit");
  await pause(300);
  verifier(
    "même pièce, montant qui équilibre au crédit",
    (await page.js(`[...document.querySelectorAll('tr[data-ligne="1"] input')].map((i) => i.value).join('|')`)) === `${jour}|KM-001|||Honoraires de l'expert||300,00`,
    await page.js(`[...document.querySelectorAll('tr[data-ligne="1"] input')].map((i) => i.value).join('|')`),
  );
  await cellule(page, 1, "compte", "512");
  await entree(page, 1, "credit");
  await pause(300);
  verifier("pièce équilibrée : la suivante commence", (await page.js(`document.querySelector('tr[data-ligne="2"] [data-col="piece"]')?.value`)) === "KM-002");
  await cellule(page, 2, "compte", "627");
  await cellule(page, 2, "libelle", "Commission");
  await cellule(page, 2, "debit", "5");
  await entree(page, 2, "debit");
  await pause(300);
  await cellule(page, 3, "compte", "512");
  await pause(200);
  verifier("deux écritures équilibrées", (await page.texte('[data-saisie="resume"]')).startsWith("2 écritures") && !(await page.texte('[data-saisie="resume"]')).includes("déséquilibrée"), await page.texte('[data-saisie="resume"]'));
  await capture("saisie-kilometre");
  await page.cliquer('[data-action="enregistrer-saisie"]');
  await page.attendre(`document.querySelectorAll('tr[data-ligne]').length === 1 && document.querySelector('tr[data-ligne="0"] [data-col="piece"]')?.value === 'KM-003'`, { delai: 8000 }).then(
    () => verifier("enregistrées ensemble, la grille repart à KM-003", true),
    async (e) => verifier("enregistrées ensemble, la grille repart à KM-003", false, (await page.texte('[data-saisie="erreur"]')) ?? e.message),
  );

  // --- Consultation de compte -------------------------------------------------------------------
  await page.aller("/consultation-compte");
  await page.attendre(`document.querySelector('[data-champ="compte"]') && document.querySelector('[data-champ="du"]')?.value`, { delai: 8000 });
  await changer(page, '[data-champ="compte"]', "512");
  await page.attendre(`document.querySelector('[data-etat="consultation"] [data-mouvement="KM-001"]')`, { delai: 8000 }).then(
    () => verifier("512 : les mouvements saisis", true),
    (e) => verifier("512 : les mouvements saisis", false, e.message),
  );
  verifier("solde progressif affiché", /\d+,\d{2} [DC]|0,00/.test((await page.texte('[data-total="solde"]')) ?? ""), await page.texte('[data-total="solde"]'));
  await apercu(page, verifier, "apercu-etat", "aperçu de la consultation");
  await page.aller(`/consultation-compte?client=${client.id}`, { strict: false });
  await page.attendre(`document.querySelector('[data-consultation="titre"]')?.textContent.includes(${JSON.stringify(code)})`, { delai: 8000 }).then(
    () => verifier("consultation d'un client par l'adresse", true),
    (e) => verifier("consultation d'un client par l'adresse", false, e.message),
  );
  verifier("le client : la pénalité au débit", await page.js(`!!document.querySelector('[data-mouvement="OD-E2E-1"]')`));
  await capture("consultation");

  // --- Grand livre ------------------------------------------------------------------------------
  await page.aller("/grand-livre");
  await page.attendre(`document.querySelector('[data-etat="grand-livre"]')`, { delai: 8000 });
  await changer(page, '[data-champ="compteDe"]', "62");
  await changer(page, '[data-champ="compteA"]', "62");
  await page.attendre(`document.querySelector('tbody[data-compte-gl="6226"]') && document.querySelector('tbody[data-compte-gl="627"]') && !document.querySelector('tbody[data-compte-gl="512"]')`, { delai: 8000 }).then(
    () => verifier("grand livre de 62 à 62 : 6226 et 627, pas 512", true),
    (e) => verifier("grand livre de 62 à 62 : 6226 et 627, pas 512", false, e.message),
  );
  await apercu(page, verifier, "apercu-etat", "aperçu du grand livre");
  await capture("grand-livre");

  // --- Balance ----------------------------------------------------------------------------------
  await page.aller("/balance");
  await page.attendre(`document.querySelector('app-liste tbody')?.textContent.includes('6226')`, { delai: 8000 }).then(
    () => verifier("balance générale : 6226", true),
    (e) => verifier("balance générale : 6226", false, e.message),
  );
  verifier("sous-totaux par classe", await page.js(`!!document.querySelector('[data-balance="classes"] [data-classe="6"]')`));
  await apercu(page, verifier, "apercu-etat", "aperçu de la balance");
  await page.cliquer('[data-onglet-fiche="clients"]');
  await page.attendre(`document.querySelector('app-page-header h1')?.textContent.includes('Balance des clients') && document.querySelector('app-liste tbody')?.textContent.includes(${JSON.stringify(code)})`, { delai: 8000 }).then(
    () => verifier("balance des clients : le client", true),
    (e) => verifier("balance des clients : le client", false, e.message),
  );
  // Double-clic : les mouvements du client.
  await page.js(`[...document.querySelectorAll('app-liste tbody tr')].find((tr) => tr.textContent.includes(${JSON.stringify(code)}))?.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }))`);
  await page.attendre(`location.pathname === '/consultation-compte' && location.search.includes('client=${client.id}')`, { delai: 8000 }).then(
    () => verifier("double-clic : consultation du client", true),
    (e) => verifier("double-clic : consultation du client", false, e.message),
  );

  // --- Journaux ---------------------------------------------------------------------------------
  await page.aller("/journaux-comptables");
  await page.attendre(`[...document.querySelectorAll('app-liste tbody tr')].some((tr) => tr.textContent.includes('OD'))`, { delai: 8000 }).then(
    () => verifier("centralisateur : le journal OD", true),
    (e) => verifier("centralisateur : le journal OD", false, e.message),
  );
  // La ligne du journal OD pour ce mois (d'autres mois peuvent avoir des écritures OD).
  const mois = new Date().toLocaleDateString("fr-FR", { month: "long", year: "numeric" });
  await page.js(
    `[...document.querySelectorAll('app-liste tbody tr')].find((tr) => [...tr.cells].some((c) => c.textContent.trim() === 'OD') && tr.textContent.includes(${JSON.stringify(mois)}))?.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }))`,
  );
  await page.attendre(`document.querySelector('[data-etat="journal"][data-journal="OD"]')?.textContent.includes('KM-002')`, { delai: 8000 }).then(
    () => verifier("détail du journal OD du mois", true),
    (e) => verifier("détail du journal OD du mois", false, e.message),
  );
  await apercu(page, verifier, "apercu-journal", "aperçu du journal");
  await capture("journaux");

  // --- Supprimer une écriture saisie ------------------------------------------------------------
  await page.aller(`/ecritures/${id}/modifier`);
  await page.attendre(`document.querySelector('[data-action="supprimer-ecriture"]')`, { delai: 8000 });
  await page.cliquer('[data-action="supprimer-ecriture"]');
  await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`);
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await page.attendre(`location.pathname === '/ecritures'`, { delai: 8000 });
  verifier("écriture supprimée", !!(await invoquer(page, "lire_ecriture", { id })).erreur);
}
