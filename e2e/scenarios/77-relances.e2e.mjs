// Relances (étape 6C) : Préférences › Relances (délais ramenés à 0 pour le test, taux des
// pénalités) ; « Relances à faire » le lendemain (horloge de test du serveur avancée d'un jour,
// les factures du jour sont alors en retard) ; aperçu d'une lettre ; relance par email (lettre
// et facture jointes, reçues par un serveur SMTP de test), par lettre (mise en demeure d'un
// professionnel : pénalités et 40 €), par téléphone ; impression des lettres ; historique ;
// suivi d'une échéance (litige) ; « Ne pas relancer ce client ».
import { createServer } from "node:net";
import { pause } from "../cdp.mjs";

const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);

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

const viderNotifications = (page) => page.js(`document.querySelectorAll('app-notifications button[aria-label="Fermer"]').forEach((b) => b.click())`);
const demain = () => {
  const d = new Date();
  d.setDate(d.getDate() + 1);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

/** Ligne d'une proposition dans « Relances à faire ». */
const ligne = (nom) => `[data-relances="propositions"] tr[data-proposition=${JSON.stringify(nom)}]`;

export default async function (page, { verifier, capture }) {
  const smtp = await puits();
  const parametresEmail = (await invoquer(page, "lire_parametres_email")).ok;
  const reglage = await invoquer(page, "enregistrer_parametres_email", { parametresSaisis: { ...parametresEmail, port: smtp.port }, motDePasse: null });
  verifier("envoi d'emails vers le serveur de test", !!reglage.ok, JSON.stringify(reglage.erreur));

  try {
    // --- Préférences › Relances ------------------------------------------------------------
    await page.aller("/parametres/relances");
    await page.attendre(`document.querySelector('[data-champ="taux"]')?.value`, { delai: 8000 });
    verifier("taux des pénalités : 8,25 %", (await page.js(`document.querySelector('[data-champ="taux"]').value`)) === "8,25");
    for (const n of [1, 2, 3]) {
      await page.cliquer(`[data-niveau-onglet="${n}"]`);
      await page.attendre(`document.querySelector('[data-champ="delai-${n}"]')`);
      await page.saisir(`[data-champ="delai-${n}"]`, "0");
    }
    await page.saisir('[data-champ="intervalle"]', "0");
    await viderNotifications(page);
    await page.cliquer('[data-action="enregistrer-relances"]');
    await page.attendre(`document.querySelector('app-notifications')?.textContent.includes('Réglages des relances enregistrés')`, { delai: 8000 }).then(
      () => verifier("réglages des relances enregistrés", true),
      async (e) => verifier("réglages des relances enregistrés", false, (await page.texte("app-notifications")) ?? e.message),
    );
    await capture("reglages");

    // --- Le lendemain, les factures du jour sont en retard -------------------------------------
    const horloge = await invoquer(page, "definir_date_du_jour_de_test", { jour: demain() });
    verifier("horloge de test avancée d'un jour", horloge.ok === demain(), JSON.stringify(horloge));
    const propositions = (await invoquer(page, "relances_a_faire")).ok ?? [];
    verifier("relances proposées", propositions.length > 0, String(propositions.length));
    const parEmail = propositions.find((p) => p.email);
    const pro = propositions.find((p) => p.professionnel && p !== parEmail);
    const parTelephone = propositions.find((p) => p !== parEmail && p !== pro);

    await page.aller("/relances/a-faire");
    await page.attendre(`document.querySelectorAll('[data-relances="propositions"] tr[data-proposition]').length === ${propositions.length}`, { delai: 8000 }).then(
      () => verifier("« Relances à faire » : une ligne par client", true),
      (e) => verifier("« Relances à faire » : une ligne par client", false, e.message),
    );
    // Seuls les clients choisis pour le test sont relancés.
    const choisis = [parEmail, pro, parTelephone].filter(Boolean).map((p) => p.clientNom);
    for (const p of propositions.filter((x) => !choisis.includes(x.clientNom))) {
      await page.cliquer(`${ligne(p.clientNom)} input[type=checkbox]`);
    }
    if (parEmail) {
      await page.choisir(`${ligne(parEmail.clientNom)} [data-champ="canal"]`, "Email");
    }
    if (pro) {
      // Mise en demeure d'un professionnel : pénalités et indemnité de 40 € par facture.
      await page.choisir(`${ligne(pro.clientNom)} [data-champ="niveau"]`, "3");
      await page.attendre(`document.querySelector(${JSON.stringify(ligne(pro.clientNom))})?.textContent.includes('de pénalités')`, { delai: 8000 }).then(
        () => verifier("niveau 3 : pénalités et indemnité réclamées", true),
        async (e) => verifier("niveau 3 : pénalités et indemnité réclamées", false, (await page.texte(ligne(pro.clientNom))) ?? e.message),
      );
      await page.choisir(`${ligne(pro.clientNom)} [data-champ="canal"]`, "Lettre");
      await page.cliquer(`${ligne(pro.clientNom)} [data-action="apercu"]`);
      await page.attendre(`document.querySelector('[data-apercu="cadre"]')`, { delai: 15000 }).then(
        () => verifier("aperçu de la mise en demeure", true),
        (e) => verifier("aperçu de la mise en demeure", false, e.message),
      );
      await page.cliquer('[data-apercu="fermer"]');
      await pause(300);
    }
    if (parTelephone) {
      await page.choisir(`${ligne(parTelephone.clientNom)} [data-champ="canal"]`, "Téléphone");
      await page.attendre(`document.querySelector(${JSON.stringify(ligne(parTelephone.clientNom) + ' [data-champ="note"]')})`);
      await page.saisir(`${ligne(parTelephone.clientNom)} [data-champ="note"]`, "Paiement promis pour vendredi");
    }
    await capture("propositions");
    await viderNotifications(page);
    await page.cliquer('[data-action="generer-relances"]');
    await page.attendre(`document.querySelectorAll('[data-relances="resultats"] li[data-resultat]').length === ${choisis.length}`, { delai: 30000 }).then(
      () => verifier("relances faites", true),
      async (e) => verifier("relances faites", false, (await page.texte('[data-relances="resultats"]')) ?? e.message),
    );
    if (parEmail) {
      const statut = await page.js(`document.querySelector('[data-resultat=${JSON.stringify(parEmail.clientNom)}] [data-statut]')?.dataset.statut`);
      verifier("relance par email envoyée", statut === "envoye", await page.texte(`[data-resultat=${JSON.stringify(parEmail.clientNom)}]`));
      for (let i = 0; i < 100 && !smtp.messages.length; i++) await pause(100);
      const m = smtp.messages[0];
      verifier("email reçu par le client", !!m && m.a.includes(parEmail.email), JSON.stringify(m?.a));
      verifier("la lettre et les factures jointes", (m?.contenu.match(/Content-Type: application\/pdf/g) ?? []).length >= 2);
    }
    if (pro) {
      verifier("mise en demeure : lettre à imprimer", (await page.js(`document.querySelector('[data-resultat=${JSON.stringify(pro.clientNom)}] [data-statut]')?.dataset.statut`)) === "lettre");
      await page.cliquer('[data-action="imprimer-lettres"]');
      await page.attendre(`document.querySelector('[data-apercu="cadre"]')`, { delai: 15000 }).then(
        () => verifier("lettres imprimées ensemble", true),
        (e) => verifier("lettres imprimées ensemble", false, e.message),
      );
      await page.cliquer('[data-apercu="fermer"]');
      const relances = (await invoquer(page, "lister_relances", { clientId: pro.clientId, documentId: null })).ok;
      verifier("indemnité de 40 € par facture", relances[0]?.indemnites === 4000 * new Set(pro.echeances.map((e) => e.documentId)).size, JSON.stringify(relances[0]));
    }
    if (parTelephone) {
      verifier("appel noté", (await page.js(`document.querySelector('[data-resultat=${JSON.stringify(parTelephone.clientNom)}] [data-statut]')?.dataset.statut`)) === "telephone");
    }
    await capture("resultats");

    // --- Historique ----------------------------------------------------------------------
    await page.aller("/relances");
    await page.attendre(`document.querySelectorAll('app-liste tbody [data-relance-numero]').length >= ${choisis.length}`, { delai: 8000 }).then(
      () => verifier("historique des relances", true),
      (e) => verifier("historique des relances", false, e.message),
    );

    // --- Suivi d'une échéance : en litige, elle n'est plus relancée -----------------------------
    const cible = pro ?? parEmail;
    if (cible) {
      const facture = cible.echeances[0];
      await page.aller(`/factures/${facture.documentId}?onglet=reglements`, { strict: false });
      await page.attendre(`document.querySelector('[data-action="suivi-${facture.nature}"]')`, { delai: 8000 });
      await page.cliquer(`[data-action="suivi-${facture.nature}"]`);
      await page.attendre(`document.querySelector('[data-formulaire="suivi"]')`);
      await page.cliquer('[data-formulaire="suivi"] input[name="litige"]');
      await page.saisir('[data-formulaire="suivi"] input[name="motifLitige"]', "Porte abîmée à la livraison");
      await page.cliquer('[data-action="enregistrer-suivi"]');
      await page.attendre(`document.querySelector('[data-suivi="litige"]')`, { delai: 8000 }).then(
        () => verifier("échéance en litige", true),
        (e) => verifier("échéance en litige", false, e.message),
      );
      verifier("relance de la facture listée sur sa fiche", await page.js(`!!document.querySelector('[data-reglements="relances"] [data-relance]')`));
      const ensuite = await invoquer(page, "proposition_relance", { clientId: cible.clientId, niveau: null });
      const relancee = (ensuite.ok?.echeances ?? []).some((e) => e.echeanceId === facture.echeanceId);
      verifier("une échéance en litige n'est plus relancée", !relancee, JSON.stringify(ensuite.erreur ?? ensuite.ok?.echeances?.map((e) => e.numero)));

      // « Ne pas relancer ce client » sur sa fiche.
      await page.aller(`/clients/${cible.clientId}?onglet=compte`, { strict: false });
      await page.attendre(`document.querySelector('[data-action="suspendre-relances"]')`, { delai: 8000 });
      verifier("relances du client sur sa fiche", await page.js(`!!document.querySelector('[data-compte="relances"] [data-relance]')`));
      await page.cliquer('[data-action="suspendre-relances"]');
      await pause(600);
      const apres = (await invoquer(page, "relances_a_faire")).ok ?? [];
      verifier("client suspendu : plus proposé", !apres.some((p) => p.clientId === cible.clientId));
      await page.cliquer('[data-action="suspendre-relances"]');
      await pause(400);
    }
  } finally {
    // L'horloge, les délais et le serveur d'envoi reviennent à leur état d'avant.
    await invoquer(page, "definir_date_du_jour_de_test", { jour: null });
    const reglages = (await invoquer(page, "lire_reglages_relances")).ok;
    if (reglages) {
      reglages.parametres.intervalleMinJours = 10;
      [7, 21, 35].forEach((d, i) => (reglages.niveaux[i].delaiJours = d));
      await invoquer(page, "enregistrer_reglages_relances", { reglages });
    }
    await invoquer(page, "enregistrer_parametres_email", { parametresSaisis: parametresEmail, motDePasse: null });
    await smtp.arreter();
  }
}
