// Relevés et états (étape 6D) : relevé de compte d'un client (relevé d'une période, puis
// situation), aperçu, envoi par email (serveur SMTP de test) ; balance âgée aujourd'hui et dans
// 45 jours (les factures du jour passent dans la tranche 31 à 60 jours), aperçu, ouverture d'une
// ligne ; liste des débiteurs et ses actions ; bouton « Relevé » de la fiche client.
// Les montants affichés sont comparés à ceux que calcule le serveur.
import { createServer } from "node:net";
import { pause } from "../cdp.mjs";

const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);

/** Montant affiché (« 1 234,56 € », « -100,00 € ») → centimes. */
const centimes = (t) => Math.round(Number(String(t ?? "").replace(/[\s€]/g, "").replace(/−/g, "-").replace(",", ".")) * 100);

const jour = (decalage = 0) => {
  const d = new Date();
  d.setDate(d.getDate() + decalage);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

/** Change une date comme l'utilisateur (l'écran recalcule à l'événement `change`). */
const changerDate = (page, selecteur, valeur) =>
  page.js(`(() => { const el = document.querySelector(${JSON.stringify(selecteur)}); el.value = ${JSON.stringify(valeur)}; el.dispatchEvent(new Event('change', { bubbles: true })); })()`);

const viderNotifications = (page) => page.js(`document.querySelectorAll('app-notifications button[aria-label="Fermer"]').forEach((b) => b.click())`);

/** Serveur SMTP de test minimal : garde les messages reçus. */
function puits() {
  const messages = [];
  const connexions = new Set();
  const serveur = createServer((sock) => {
    connexions.add(sock);
    sock.on("close", () => connexions.delete(sock));
    let tampon = "";
    let donnees = false;
    let courant = null;
    const r = (t) => sock.write(t + "\r\n");
    sock.setEncoding("latin1");
    r("220 puits.test ESMTP");
    sock.on("data", (morceau) => {
      tampon += morceau;
      for (;;) {
        if (donnees) {
          const i = tampon.indexOf("\r\n.\r\n");
          if (i < 0) return;
          courant.contenu = tampon.slice(0, i + 2);
          tampon = tampon.slice(i + 5);
          messages.push(courant);
          donnees = false;
          r("250 2.0.0 OK");
          continue;
        }
        const i = tampon.indexOf("\r\n");
        if (i < 0) return;
        const ligne = tampon.slice(0, i);
        tampon = tampon.slice(i + 2);
        switch (ligne.slice(0, 4).toUpperCase()) {
          case "EHLO":
            r("250-puits.test");
            r("250 8BITMIME");
            break;
          case "MAIL":
            courant = { a: [] };
            r("250 OK");
            break;
          case "RCPT":
            courant.a.push(ligne.match(/<(.*?)>/)?.[1]);
            r("250 OK");
            break;
          case "DATA":
            donnees = true;
            r("354 Envoyez");
            break;
          case "QUIT":
            r("221 Au revoir");
            sock.end();
            return;
          default:
            r("250 OK");
        }
      }
    });
  });
  return new Promise((ok) =>
    serveur.listen(0, "127.0.0.1", () =>
      ok({
        port: serveur.address().port,
        messages,
        arreter: () =>
          new Promise((fin) => {
            for (const c of connexions) c.destroy();
            serveur.close(() => fin());
          }),
      }),
    ),
  );
}

/** Ouvre l'aperçu PDF d'un état, vérifie qu'il s'affiche et s'enregistre, puis le ferme. */
async function apercu(page, verifier, action, nom) {
  await page.cliquer(`[data-action="${action}"]`);
  await page.attendre(`document.querySelector('[data-apercu="cadre"]')`, { delai: 15000 }).then(
    () => verifier(nom, true),
    async (e) => verifier(nom, false, (await page.texte("app-apercu-pdf")) ?? e.message),
  );
  verifier(`${nom} : « Enregistrer le PDF… »`, await page.js(`!!document.querySelector('[data-apercu="enregistrer"]')`));
  await page.cliquer('[data-apercu="fermer"]');
  await pause(300);
}

export default async function (page, { verifier, capture }) {
  const aujourdhui = jour();
  const debiteurs = (await invoquer(page, "lister_debiteurs", { au: aujourdhui })).ok ?? [];
  verifier("des clients doivent de l'argent", debiteurs.length > 0, String(debiteurs.length));
  const client = debiteurs[0];
  if (!client) return;

  // --- Relevé de compte d'un client ---------------------------------------------------------
  await page.aller(`/releve-client?client=${client.clientId}`, { strict: false });
  await page.attendre(`document.querySelector('[data-releve="mouvements"] tr[data-mouvement="facture"]')`, { delai: 10000 }).then(
    () => verifier("relevé de compte : les factures de la période", true),
    async (e) => verifier("relevé de compte : les factures de la période", false, (await page.texte("main")) ?? e.message),
  );
  const situation = (await invoquer(page, "situation_compte", { clientId: client.clientId, au: aujourdhui })).ok;
  const soldeAffiche = centimes(await page.texte('[data-releve="totaux"] [data-total="final"]'));
  verifier("solde du relevé = solde de la situation", soldeAffiche === situation.solde, `${soldeAffiche} / ${situation.solde}`);
  verifier("solde du relevé = solde du débiteur", soldeAffiche === client.solde, `${soldeAffiche} / ${client.solde}`);
  await capture("releve");

  // À la veille : la situation reconstituée de ce jour-là (période des 60 derniers jours).
  await changerDate(page, '[data-champ="du"]', jour(-60));
  await pause(400);
  await changerDate(page, '[data-champ="au"]', jour(-1));
  const veille = (await invoquer(page, "situation_compte", { clientId: client.clientId, au: jour(-1) })).ok;
  await page.attendre(`(() => { const t = document.querySelector('[data-releve="totaux"] [data-total="final"]')?.closest('div')?.textContent ?? ''; return t.includes(${JSON.stringify(jour(-1).split("-").reverse().join("/"))}); })()`, { delai: 8000 }).catch(() => {});
  const soldeVeille = centimes(await page.texte('[data-releve="totaux"] [data-total="final"]'));
  verifier("relevé arrêté à la veille", soldeVeille === veille.solde, `${soldeVeille} / ${veille.solde}`);
  await changerDate(page, '[data-champ="au"]', aujourdhui);
  await pause(600);

  // Situation de compte : les échéances restant dues et les crédits.
  await page.cliquer('[data-mode="situation"]');
  await page.attendre(`document.querySelector('[data-releve="situation"]')`, { delai: 8000 });
  const lignes = await page.js(`document.querySelectorAll('[data-releve="situation"] tr[data-element]').length`);
  verifier("situation : une ligne par échéance due et par crédit", lignes === situation.elements.length, `${lignes} / ${situation.elements.length}`);
  verifier("situation : échu", centimes(await page.texte('[data-total="echu"]')) === situation.echu, await page.texte('[data-total="echu"]'));
  await capture("situation");
  await apercu(page, verifier, "apercu-releve", "aperçu de la situation de compte");

  // Envoi par email du relevé (texte de Préférences › Relances).
  const smtp = await puits();
  const parametresEmail = (await invoquer(page, "lire_parametres_email")).ok;
  const reglage = await invoquer(page, "enregistrer_parametres_email", { parametresSaisis: { ...parametresEmail, port: smtp.port }, motDePasse: null });
  verifier("envoi d'emails vers le serveur de test", !!reglage.ok, JSON.stringify(reglage.erreur));
  try {
    await page.cliquer('[data-action="envoyer-releve"]');
    await page.attendre(`document.querySelector('[data-envoi="objet"]')?.value`, { delai: 8000 });
    verifier("objet de l'email du relevé", (await page.js(`document.querySelector('[data-envoi="objet"]').value`)).startsWith("Relevé de compte"));
    verifier("relevé joint", ((await page.texte('[data-envoi="piece-jointe"]')) ?? "").includes("Situation de compte"), await page.texte('[data-envoi="piece-jointe"]'));
    if (!(await page.js(`document.querySelector('[data-envoi="a"]').value`))) {
      await page.saisir('[data-envoi="a"]', "comptable@client.test");
    }
    const destinataire = await page.js(`document.querySelector('[data-envoi="a"]').value`);
    await viderNotifications(page);
    await page.cliquer('[data-envoi="envoyer"]');
    for (let i = 0; i < 100 && !smtp.messages.length; i++) await pause(100);
    const m = smtp.messages[0];
    verifier("relevé reçu par le client", !!m && m.a.includes(destinataire.split(",")[0].trim()), JSON.stringify(m?.a));
    verifier("un PDF joint", (m?.contenu.match(/Content-Type: application\/pdf/g) ?? []).length === 1);
    await page.attendre(`!document.querySelector('[data-envoi]')`, { delai: 8000 }).then(
      () => verifier("boîte d'envoi refermée", true),
      async (e) => verifier("boîte d'envoi refermée", false, (await page.texte("app-notifications")) ?? e.message),
    );
    const archive = await invoquer(page, "apercu_piece", { typePiece: "releve", id: client.clientId });
    verifier("relevé envoyé archivé", !!archive.ok?.fige, JSON.stringify(archive.erreur));
  } finally {
    await invoquer(page, "enregistrer_parametres_email", { parametresSaisis: parametresEmail, motDePasse: null });
    await smtp.arreter();
  }

  // --- Balance âgée -------------------------------------------------------------------------
  await page.aller("/balance-agee");
  await page.attendre(`document.querySelector('[data-balance="totaux"]')`, { delai: 10000 });
  const balance = (await invoquer(page, "balance_agee", { au: aujourdhui })).ok;
  verifier("balance âgée : non échu", centimes(await page.texte('[data-total="non-echu"]')) === balance.total.nonEchu, await page.texte('[data-total="non-echu"]'));
  verifier("balance âgée : solde", centimes(await page.texte('[data-balance="totaux"] [data-total="solde"]')) === balance.total.solde);
  // Dans 45 jours, les factures payables aujourd'hui ont 45 jours de retard.
  const plus45 = jour(45);
  await changerDate(page, '[data-champ="au"]', plus45);
  const future = (await invoquer(page, "balance_agee", { au: plus45 })).ok;
  await page.attendre(`document.querySelector('[data-total="31-60"]') && ${JSON.stringify(future.total.de31a60)} === Math.round(Number(document.querySelector('[data-total="31-60"]').textContent.replace(/[\\s€]/g, '').replace(',', '.')) * 100)`, { delai: 8000 }).then(
    () => verifier("dans 45 jours : tranche 31 à 60 jours", future.total.de31a60 > 0, String(future.total.de31a60)),
    async (e) => verifier("dans 45 jours : tranche 31 à 60 jours", false, (await page.texte('[data-balance="totaux"]')) ?? e.message),
  );
  verifier("même solde, autre ancienneté", future.total.solde === balance.total.solde, `${future.total.solde} / ${balance.total.solde}`);
  await capture("balance-agee");
  await apercu(page, verifier, "apercu-balance", "aperçu de la balance âgée");
  // Une ligne ouvre la situation du client à la même date.
  await page.js(`document.querySelector('app-liste tbody tr').dispatchEvent(new MouseEvent('dblclick', { bubbles: true }))`);
  await page.attendre(`location.pathname === '/releve-client' && document.querySelector('[data-releve="situation"]')`, { delai: 10000 }).then(
    () => verifier("ligne de la balance : situation du client à cette date", true),
    (e) => verifier("ligne de la balance : situation du client à cette date", false, e.message),
  );
  verifier("situation à la date de la balance", (await page.js(`document.querySelector('[data-champ="au"]').value`)) === plus45);

  // --- Débiteurs ------------------------------------------------------------------------------
  await page.aller("/debiteurs");
  await page.attendre(`document.querySelectorAll('app-liste [data-action="releve"]').length === ${debiteurs.length}`, { delai: 10000 }).then(
    () => verifier("débiteurs : un par client qui doit", true),
    async (e) => verifier("débiteurs : un par client qui doit", false, e.message),
  );
  verifier("débiteurs : total dû", centimes(await page.texte('[data-debiteurs="totaux"] [data-total="du"]')) === debiteurs.reduce((s, d) => s + d.du, 0));
  await capture("debiteurs");
  await apercu(page, verifier, "apercu-debiteurs", "aperçu de la liste des débiteurs");
  await page.js(`document.querySelector('app-liste [data-action="encaisser"]').click()`);
  await page.attendre(`location.pathname === '/encaissements/nouveau' && location.search.includes('client=')`, { delai: 8000 }).then(
    () => verifier("débiteur : encaisser", true),
    (e) => verifier("débiteur : encaisser", false, e.message),
  );

  // --- Fiche client, onglet « Compte » : « Relevé » -------------------------------------------
  await page.aller(`/clients/${client.clientId}?onglet=compte`, { strict: false });
  await page.attendre(`document.querySelector('[data-compte="client"] [data-action="releve"]')`, { delai: 8000 });
  await page.cliquer('[data-compte="client"] [data-action="releve"]');
  await page.attendre(`location.pathname === '/releve-client' && document.querySelector('[data-releve="mouvements"]')`, { delai: 10000 }).then(
    () => verifier("fiche client : « Relevé »", true),
    (e) => verifier("fiche client : « Relevé »", false, e.message),
  );
}
