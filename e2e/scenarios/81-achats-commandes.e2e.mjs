// Achats (étape 7A) : demande de prix saisie, envoyée puis « Accepter et commander » ; devis
// accepté → « Commander aux fournisseurs… » (fournisseur principal, quantité arrondie au
// conditionnement, livraison sur le chantier) ; fiche de la commande, aperçu PDF, email au
// contact du fournisseur (PDF archivé, commande envoyée). Réceptions (étape 7B) : réception
// partielle, éléments à recevoir, reliquat reçu en trop (confirmé), commande reçue, commandé et
// reçu sur le devis. Le scénario crée ses données : un fournisseur, un article qu'il vend par
// boîtes de 5 et un client avec un chantier.
// Un serveur SMTP minimal tourne dans le scénario (127.0.0.1, port libre).
import { createServer } from "node:net";
import { pause } from "../cdp.mjs";

const annee = String(new Date().getFullYear());
const cellule = (ligne, col) => `[data-ligne="${ligne}"][data-col="${col}"]`;
const espaces = (t) => (t ?? "").replace(/[\s  ]+/g, " ").trim();
const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);
// Date du jour locale, comme celle de l'application (`toISOString` donne la date UTC : la veille
// entre minuit et 1 h du matin, heure de Paris).
const iso = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

/** Serveur SMTP de test : garde les messages reçus. */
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
            courant = { de: ligne.match(/<(.*?)>/)?.[1], a: [] };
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

/** Données du scénario : fournisseur avec contact, article vendu par boîtes de 5, client avec chantier. */
async function donnees(page) {
  const taux = (await invoquer(page, "lister_taux_tva")).ok ?? [];
  const t20 = taux.find((t) => t.taux === 2000 && t.actif !== false)?.id;
  const unites = (await invoquer(page, "lister_unites")).ok ?? [];
  const boite = unites[0]?.id ?? null;
  const fournisseur = (
    await invoquer(page, "creer_fournisseur", {
      fournisseur: {
        raisonSociale: "Quincaillerie des Achats",
        email: "commandes@quincaillerie-achats.test",
        notreNumeroClient: "CL-4521",
        adresse: { id: null, type: "facturation", libelle: null, destinataire: null, ligne1: "2 rue du Commerce", ligne2: null, codePostal: "25000", ville: "Besançon", pays: null, parDefaut: true },
        contacts: [{ id: null, civilite: null, nom: "Vernier", prenom: "Paul", fonction: "Commercial", service: null, email: "paul.vernier@quincaillerie-achats.test", telephone: null, mobile: null, principal: true }],
      },
    })
  ).ok;
  const article = (
    await invoquer(page, "creer_article", {
      article: {
        code: "VIS-ACH-81",
        designation: "Vis inox 5 × 50 (boîte de 200)",
        nature: "fourniture",
        uniteId: boite,
        tauxTvaId: t20,
        prixAchat: 120_000,
        modePrix: "fixe",
        prixVente: 210_000,
        fournisseurs: [{ fournisseurId: fournisseur?.id, reference: "QA-VIS550", prixAchat: 120_000, remise: 0, conditionnement: 5_000, delaiJours: 3, datePrix: null, principal: true }],
      },
    })
  ).ok;
  const adresse = (type, ligne1) => ({ id: null, type, libelle: null, destinataire: null, ligne1, ligne2: null, codePostal: "25000", ville: "Besançon", pays: null, parDefaut: true });
  const client = (
    await invoquer(page, "creer_client", {
      client: { type: "particulier", nom: "Achard", prenom: "Lise", adresse: adresse("facturation", "9 rue des Granges"), autresAdresses: [adresse("livraison", "4 chemin des Vignes")] },
    })
  ).ok;
  return { t20, fournisseur, article, client };
}

/** Devis de 12 boîtes de vis, finalisé puis accepté. */
async function devisAccepte(page, { t20, article, client }) {
  const saisie = (await invoquer(page, "preparer_document_vente", { typeDocument: "devis", clientId: client.id, depuis: null })).ok;
  saisie.objet = "Terrasse Achard";
  saisie.lignes = [
    {
      id: null, type: "article", articleId: article.id, code: article.code, designation: article.designation, description: null, unite: null,
      nature: "fourniture", quantite: 12_000, prixUnitaire: 210_000, remise: 0, tauxTvaId: t20, coutUnitaire: null, avancement: null,
    },
  ];
  const devis = (await invoquer(page, "creer_document_vente", { saisie })).ok;
  if (!devis) return null;
  await invoquer(page, "changer_etat_document_vente", { id: devis.id, action: "finaliser", details: null });
  return (await invoquer(page, "changer_etat_document_vente", { id: devis.id, action: "accepter", details: { date: iso() } })).ok;
}

async function ouvrirAchat(page, chemin) {
  await page.aller(chemin);
  await page.attendre(`document.querySelector('[data-achat="lignes"]')`, { delai: 8000 });
}

const etatAchat = (page) => page.js(`document.querySelector('[data-etat-achat]')?.dataset.etatAchat`);
const viderNotifications = (page) => page.js(`document.querySelectorAll('app-notifications button[aria-label="Fermer"]').forEach((b) => b.click())`);

export default async function (page, { verifier, capture }) {
  const d = await donnees(page);
  verifier("données du scénario : fournisseur, article, client", !!d.fournisseur?.id && !!d.article?.id && !!d.client?.id && !!d.t20, JSON.stringify({ f: !!d.fournisseur, a: !!d.article, c: !!d.client }));

  // 1. Demande de prix saisie à la main, envoyée par téléphone, acceptée : la commande suit
  await page.aller("/demandes-prix/nouveau");
  await page.attendre(`document.querySelector('[data-achat="fournisseur"] option[value]:not([disabled])')`, { delai: 8000 });
  await page.choisir('[data-achat="fournisseur"]', "Quincaillerie des Achats");
  await pause(300);
  await page.saisir("#objet", "Quincaillerie terrasse");
  await page.cliquerTexte('[data-grille="ajouter"] button', "Ligne");
  await page.attendre(`document.querySelector(${JSON.stringify(cellule(0, "designation"))})`);
  await page.saisir(cellule(0, "designation"), "Équerres galvanisées 90 mm");
  await page.saisir(cellule(0, "unite"), "u");
  await page.saisir(cellule(0, "quantite"), "40");
  await pause(200);
  await page.cliquer('[data-achat="enregistrer"]');
  await page.attendre(`/^\\/demandes-prix\\/\\d+$/.test(location.pathname) && document.querySelector('[data-achat="lignes"]')`, { delai: 8000 }).then(
    () => verifier("demande de prix enregistrée", true),
    async (e) => verifier("demande de prix enregistrée", false, (await page.textes("[role=alert], .champ-erreur")).join(" | ") || e.message),
  );
  const numeroDp = espaces(await page.texte('[data-achat="numero"]'));
  verifier("demande de prix numérotée dès sa création", numeroDp.startsWith(`DP${annee}`), numeroDp);
  verifier("demande de prix en brouillon", (await etatAchat(page)) === "brouillon");
  verifier("notre numéro client chez le fournisseur", (await page.texte("main")).includes("CL-4521"));
  await page.cliquer('[data-action="marquer_envoyee"]');
  await page.attendre(`document.querySelector('[data-etat-achat="envoyee"]')`, { delai: 8000 }).then(
    () => verifier("« Marquer comme envoyée »", true),
    (e) => verifier("« Marquer comme envoyée »", false, e.message),
  );
  await capture("demande-prix");
  await page.cliquer('[data-action="accepter_commander"]');
  await page.attendre(`/^\\/commandes-fournisseurs\\/\\d+$/.test(location.pathname) && document.querySelector('[data-achat="lignes"]')`, { delai: 8000 }).then(
    () => verifier("« Accepter et commander » ouvre la commande", true),
    (e) => verifier("« Accepter et commander » ouvre la commande", false, e.message),
  );
  verifier("commande issue de la demande, en brouillon", (await etatAchat(page)) === "brouillon" && (await page.texte('[data-achat="liens"]'))?.includes(numeroDp), await page.texte('[data-achat="liens"]'));
  verifier("ligne reprise de la demande", (await page.texte('[data-achat="lignes"]'))?.includes("Équerres galvanisées 90 mm"));
  const commandeDp = await page.js("Number(location.pathname.split('/')[2])");
  const supprimee = await invoquer(page, "supprimer_document_achat", { id: commandeDp });
  verifier("une commande brouillon se supprime", !!supprimee.ok || supprimee.ok === null, JSON.stringify(supprimee.erreur));

  // 2. Devis accepté → « Commander aux fournisseurs… »
  const devis = await devisAccepte(page, d);
  verifier("devis accepté", devis?.etat === "accepte", JSON.stringify(devis?.etat));
  await page.aller(`/devis/${devis?.id}`);
  await page.attendre(`document.querySelector('[data-action="commander_fournisseurs"]')`, { delai: 8000 }).then(
    () => verifier("« Commander aux fournisseurs… » sur le devis accepté", true),
    (e) => verifier("« Commander aux fournisseurs… » sur le devis accepté", false, e.message),
  );
  await page.cliquer('[data-action="commander_fournisseurs"]');
  await page.attendre(`document.querySelector('[data-ligne-commande="VIS-ACH-81"]')`, { delai: 8000 }).then(
    () => verifier("les vis proposées à la commande", true),
    async (e) => verifier("les vis proposées à la commande", false, (await page.texte("[data-commander]")) ?? e.message),
  );
  const quantite = await page.js(`document.querySelector('[data-ligne-commande="VIS-ACH-81"] input[aria-label^="Quantité"]')?.value`);
  verifier("12 boîtes vendues → 15 commandées (conditionnement de 5)", quantite === "15", quantite);
  const fournisseurChoisi = await page.js(`(() => { const s = document.querySelector('[data-ligne-commande="VIS-ACH-81"] [data-commander="fournisseur"]'); return s.options[s.selectedIndex]?.textContent; })()`);
  verifier("fournisseur principal proposé avec son prix", espaces(fournisseurChoisi).startsWith("Quincaillerie des Achats - 12,00 €"), fournisseurChoisi);
  verifier("livraison sur le chantier proposée", await page.js(`!!document.querySelector('[data-commander="chantier"]')`));
  await page.cliquer('[data-commander="chantier"]');
  await capture("commander-fournisseurs");
  await page.cliquer('[data-commander="creer"]');
  await page.attendre(`!document.querySelector('[data-commander]') && document.querySelector('[data-document="commandes-fournisseurs"]')`, { delai: 8000 }).then(
    () => verifier("commande créée, listée sur le devis", true),
    async (e) => verifier("commande créée, listée sur le devis", false, (await page.texte("[data-commander]")) ?? e.message),
  );
  const carte = espaces(await page.texte('[data-document="commandes-fournisseurs"]'));
  verifier("carte : numéro, fournisseur et état", carte.includes(`CF${annee}`) && carte.includes("Quincaillerie des Achats") && carte.includes("Brouillon"), carte);
  await viderNotifications(page);

  // Tout est commandé : la boîte le dit
  await page.cliquer('[data-action="commander_fournisseurs"]');
  await page.attendre(`document.querySelector('[data-commander="avertissement"]')`, { delai: 8000 }).then(
    () => verifier("rien à commander une deuxième fois", true),
    (e) => verifier("rien à commander une deuxième fois", false, e.message),
  );
  verifier("pas de nouvelle commande possible", await page.js(`document.querySelector('[data-commander="creer"]').disabled`));
  await page.cliquerTexte("[data-commander] footer button", "Fermer");
  await pause(200);

  // 3. La commande : chantier, prix du fournisseur, lien vers le devis, aperçu, email
  await page.js(`document.querySelector('[data-document="commandes-fournisseurs"] a').click()`);
  await page.attendre(`/^\\/commandes-fournisseurs\\/\\d+$/.test(location.pathname) && document.querySelector('[data-achat="lignes"]')`, { delai: 8000 });
  const commande = await page.js("Number(location.pathname.split('/')[2])");
  verifier("livraison au chantier du client", (await page.texte('[data-achat="livraison"]'))?.includes("4 chemin des Vignes"), await page.texte('[data-achat="livraison"]'));
  const lignes = espaces(await page.texte('[data-achat="lignes"]'));
  verifier("référence et prix du fournisseur : 15 × 12,00 € = 180,00 €", lignes.includes("QA-VIS550") && lignes.includes("12,00") && lignes.includes("180,00"), lignes);
  verifier("commande liée au devis", espaces(await page.texte('[data-achat="origine-vente"]')) === devis?.numero, await page.texte('[data-achat="origine-vente"]'));
  await page.cliquer('[data-action="apercu"]');
  await page.attendre(`document.querySelector('[data-apercu="cadre"]')`, { delai: 15000 }).then(
    () => verifier("aperçu PDF de la commande", true),
    async (e) => verifier("aperçu PDF de la commande", false, (await page.texte("app-apercu-pdf")) ?? e.message),
  );
  await page.cliquer('[data-apercu="fermer"]');
  await pause(300);

  const smtp = await puits();
  const parametresEmail = (await invoquer(page, "lire_parametres_email")).ok;
  // Joué seul, le scénario part d'une base sans réglage d'email (celui du scénario 70 sinon).
  const test = parametresEmail.serveur
    ? { ...parametresEmail, port: smtp.port }
    : { ...parametresEmail, modeEnvoi: "smtp", serveur: "127.0.0.1", port: smtp.port, securite: "aucune", expediteurEmail: "atelier@exemple.test" };
  const reglage = await invoquer(page, "enregistrer_parametres_email", { parametresSaisis: test, motDePasse: null });
  verifier("envoi d'emails vers le serveur de test", !!reglage.ok, JSON.stringify(reglage.erreur));
  try {
    await page.cliquer('[data-action="envoyer_email"]');
    await page.attendre(`document.querySelector('[data-envoi="objet"]')?.value`, { delai: 8000 });
    const a = await page.js(`document.querySelector('[data-envoi="a"]').value`);
    verifier("destinataire : le contact du fournisseur", a === "paul.vernier@quincaillerie-achats.test", a);
    const objet = await page.js(`document.querySelector('[data-envoi="objet"]').value`);
    verifier("objet : « Commande CF… »", objet.startsWith(`Commande CF${annee}`), objet);
    await capture("email-commande");
    await page.cliquer('[data-envoi="envoyer"]');
    await page.attendre(`!document.querySelector('dialog[open] [data-envoi]')`, { delai: 15000 });
    for (let i = 0; i < 100 && !smtp.messages.length; i++) await pause(100);
    const m = smtp.messages[0];
    verifier("email reçu par le contact, avec le PDF", !!m && m.a.includes("paul.vernier@quincaillerie-achats.test") && m.contenu.includes("application/pdf"), JSON.stringify(m?.a));
    await page.attendre(`document.querySelector('[data-etat-achat="envoyee"]') && document.querySelector('[data-achat="envois"] [data-fichier]')`, { delai: 8000 }).then(
      () => verifier("commande envoyée, PDF archivé", true),
      async (e) => verifier("commande envoyée, PDF archivé", false, (await page.texte('[data-achat="envois"]')) ?? e.message),
    );
    const lue = (await invoquer(page, "lire_document_achat", { id: commande })).ok;
    verifier("une commande envoyée ne se modifie plus", !!lue && !lue.actions.includes("modifier") && lue.actions.includes("cloturer"), JSON.stringify(lue?.actions));
  } finally {
    await invoquer(page, "enregistrer_parametres_email", { parametresSaisis: parametresEmail, motDePasse: null });
    await smtp.arreter();
  }

  // 4. Réception partielle : 10 boîtes sur 15 arrivent avec le bon de livraison BL-5521
  await ouvrirAchat(page, `/commandes-fournisseurs/${commande}`);
  await page.cliquer('[data-action="receptionner"]');
  await page.attendre(`/^\\/receptions\\/\\d+\\/modifier$/.test(location.pathname) && document.querySelector(${JSON.stringify(cellule(0, "quantite"))})?.value`, { delai: 8000 }).then(
    () => verifier("« Réceptionner » prépare la réception", true),
    (e) => verifier("« Réceptionner » prépare la réception", false, e.message),
  );
  verifier("tout le reste proposé : 15 boîtes", (await page.js(`document.querySelector(${JSON.stringify(cellule(0, "quantite"))}).value`)) === "15");
  verifier("sous la ligne : commandé, déjà reçu, reste", espaces(await page.texte('[data-ligne-suivi="0"]')) === "Cdé 15 · déjà reçu 0 · reste 15", await page.texte('[data-ligne-suivi="0"]'));
  verifier("le fournisseur de la commande ne change pas", await page.js(`document.querySelector('[data-achat="fournisseur"]').disabled`));
  await page.saisir("#referenceFournisseur", "BL-5521");
  await page.saisir(cellule(0, "quantite"), "10");
  await pause(200);
  await page.cliquer('[data-achat="enregistrer"]');
  await page.attendre(`/^\\/receptions\\/\\d+$/.test(location.pathname) && document.querySelector('[data-action="valider"]')`, { delai: 8000 }).then(
    () => verifier("réception enregistrée en brouillon", true),
    async (e) => verifier("réception enregistrée en brouillon", false, (await page.textes("[role=alert]")).join(" | ") || e.message),
  );
  const numeroBr = espaces(await page.texte('[data-achat="numero"]'));
  verifier("réception numérotée BR…", numeroBr.startsWith(`BR${annee}`), numeroBr);
  await capture("reception");
  await page.cliquer('[data-action="valider"]');
  await page.attendre(`document.querySelector('[data-etat-achat="valide"]')`, { delai: 8000 }).then(
    () => verifier("réception validée", true),
    (e) => verifier("réception validée", false, e.message),
  );
  verifier("bon de livraison du fournisseur sur la réception", (await page.texte('[data-achat="livraison"]'))?.includes("BL-5521"), await page.texte('[data-achat="livraison"]'));
  await ouvrirAchat(page, `/commandes-fournisseurs/${commande}`);
  verifier("commande partiellement reçue", await page.js(`!!document.querySelector('[data-reception="partielle"]')`));
  verifier("reste 5 boîtes sur la ligne", espaces(await page.texte('[data-achat="lignes"] [data-reste]')) === "5", await page.texte('[data-achat="lignes"] [data-reste]'));

  await page.aller("/elements-a-recevoir");
  await page.attendre(`document.querySelector('app-liste tbody')?.textContent.includes('QA-VIS550')`, { delai: 8000 }).then(
    () => verifier("éléments à recevoir : le reliquat des vis", true),
    (e) => verifier("éléments à recevoir : le reliquat des vis", false, e.message),
  );
  const aRecevoir = (await invoquer(page, "elements_a_recevoir")).ok ?? [];
  const reliquat = aRecevoir.find((e) => e.commandeId === commande);
  verifier("reliquat : 5 boîtes, 60,00 € HT", reliquat?.reste === 5_000 && reliquat?.montantHtRestant === 6_000, JSON.stringify(reliquat));

  // 5. Le reliquat arrive avec 2 boîtes en trop : la validation le fait confirmer
  await ouvrirAchat(page, `/commandes-fournisseurs/${commande}`);
  await page.cliquer('[data-action="receptionner"]');
  await page.attendre(`/^\\/receptions\\/\\d+\\/modifier$/.test(location.pathname) && document.querySelector(${JSON.stringify(cellule(0, "quantite"))})?.value === '5'`, { delai: 8000 });
  await page.saisir(cellule(0, "quantite"), "7");
  await pause(200);
  await page.cliquer('[data-achat="enregistrer"]');
  await page.attendre(`/^\\/receptions\\/\\d+$/.test(location.pathname) && document.querySelector('[data-action="valider"]')`, { delai: 8000 });
  await page.cliquer('[data-action="valider"]');
  await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`, { delai: 8000 }).then(
    () => verifier("recevoir plus que commandé se confirme", true),
    (e) => verifier("recevoir plus que commandé se confirme", false, e.message),
  );
  verifier("la confirmation dit ce qui dépasse", (await page.texte("dialog[open]"))?.includes("17 reçus pour 15 commandés"), await page.texte("dialog[open]"));
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await page.attendre(`document.querySelector('[data-etat-achat="valide"]')`, { delai: 8000 });
  await ouvrirAchat(page, `/commandes-fournisseurs/${commande}`);
  verifier("commande reçue, plus rien à réceptionner", await page.js(`!!document.querySelector('[data-reception="complete"]') && !document.querySelector('[data-action="receptionner"]')`));
  verifier("deux réceptions liées à la commande", (await page.js(`document.querySelectorAll('[data-achat="liens"] [data-lien-achat="bon_reception"]').length`)) === 2);
  await capture("commande-recue");

  // Sur le devis : commandé et reçu chez le fournisseur, commande reçue.
  await page.aller(`/devis/${devis?.id}`);
  await page.attendre(`document.querySelector('[data-ligne="achats"]')`, { delai: 8000 }).then(
    () => verifier("le devis montre les achats de sa ligne", true),
    (e) => verifier("le devis montre les achats de sa ligne", false, e.message),
  );
  const achats = espaces(await page.texte('[data-ligne="achats"]'));
  verifier("commandé 15, reçu 17", achats.includes("commandé 15") && achats.includes("reçu 17"), achats);
  verifier("carte : commande reçue", espaces(await page.texte('[data-document="commandes-fournisseurs"]')).includes("Reçue"), await page.texte('[data-document="commandes-fournisseurs"]'));

  await page.aller("/receptions");
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length >= 2 && document.querySelector('app-liste tbody')?.textContent.includes('BL-5521')`, { delai: 8000 }).then(
    () => verifier("liste des réceptions avec la commande et le bon de livraison", true),
    (e) => verifier("liste des réceptions avec la commande et le bon de livraison", false, e.message),
  );

  // 6. Liste des commandes fournisseurs
  await page.aller("/commandes-fournisseurs");
  await page.attendre(`document.querySelector('app-liste tbody')?.textContent.includes('Quincaillerie des Achats')`, { delai: 8000 }).then(
    () => verifier("liste des commandes fournisseurs", true),
    (e) => verifier("liste des commandes fournisseurs", false, e.message),
  );
  await capture("liste-commandes");
}
