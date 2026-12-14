// Envoi par email : réglages (sans chiffrement refusé hors de ce poste), email de test, modèle
// modifié (variable inconnue refusée), facture émise envoyée avec son PDF original (même
// empreinte), copie cachée à l'expéditeur, devis envoyé, échec si le serveur est arrêté.
// Un serveur SMTP minimal tourne dans le scénario (127.0.0.1, port libre).
import { createHash } from "node:crypto";
import { createServer } from "node:net";
import { pause } from "../cdp.mjs";

const annee = String(new Date().getFullYear());
const fa = (n) => `FA${annee}-${String(n).padStart(4, "0")}`;
const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);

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
          courant.contenu = tampon.slice(0, i + 2).replace(/^\.\./gm, ".");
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
          case "NOOP":
          case "RSET":
            r("250 OK");
            break;
          case "QUIT":
            r("221 Au revoir");
            sock.end();
            return;
          default:
            r("502 Inconnu");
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

/**
 * En-tête décodé (RFC 2047, base64 ou quoted-printable). Seuls les blancs entre deux mots
 * encodés disparaissent ; ceux entre un mot encodé et du texte simple restent.
 */
function entete(contenu, nom) {
  const brut = contenu.match(new RegExp(`^${nom}: (.*(?:\\r\\n[ \\t].*)*)`, "mi"))?.[1] ?? "";
  return brut
    .replace(/\r\n[ \t]/g, " ")
    .replace(/(\?=)[ \t]+(?==\?utf-8\?)/gi, "$1")
    .replace(/=\?utf-8\?([bq])\?(.*?)\?=/gi, (_, enc, t) =>
      enc.toLowerCase() === "b"
        ? Buffer.from(t, "base64").toString("utf8")
        : Buffer.from(t.replace(/_/g, " ").replace(/=([0-9A-F]{2})/gi, (_m, h) => String.fromCharCode(parseInt(h, 16))), "latin1").toString("utf8"),
    );
}

/** Pièce jointe PDF d'un message, décodée. */
function pdfJoint(contenu) {
  const debut = contenu.indexOf("Content-Type: application/pdf");
  if (debut < 0) return null;
  const reste = contenu.slice(debut);
  const corps = reste.slice(reste.indexOf("\r\n\r\n") + 4);
  const fin = corps.indexOf("\r\n--");
  return Buffer.from((fin < 0 ? corps : corps.slice(0, fin)).replace(/\s/g, ""), "base64");
}

async function ouvrir(page, chemin) {
  await page.aller(chemin);
  await page.attendre(`document.querySelector('[data-document="numero"]')`, { delai: 8000 });
}

async function envoyerDepuisLaFiche(page) {
  await page.cliquer('[data-action="envoyer_email"]');
  await page.attendre(`document.querySelector('dialog[open] [data-envoi="envoyer"]')`, { delai: 8000 });
  await pause(300);
}

const notifications = (page) => page.texte("app-notifications");
const viderNotifications = (page) => page.js(`document.querySelectorAll('app-notifications button[aria-label="Fermer"]').forEach((b) => b.click())`);

export default async function (page, { verifier, capture }) {
  const smtp = await puits();
  const recu = async (n) => {
    for (let i = 0; i < 100 && smtp.messages.length < n; i++) await pause(100);
    return smtp.messages.length >= n;
  };

  // 1. Préférences › Email : sans chiffrement refusé pour un serveur distant, puis le serveur de test
  await page.aller("/parametres/email");
  await page.attendre(`document.querySelector('#email-serveur')`, { delai: 8000 });
  await page.saisir("#email-serveur", "smtp.exemple.fr");
  await page.choisir("#email-securite", "Aucun");
  await page.saisir("#email-expediteur", "contact@atelierduchene.exemple.fr");
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await pause(800);
  const erreurs = await page.textes(".champ-erreur, [role=alert]");
  verifier("sans chiffrement refusé hors de ce poste", erreurs.some((e) => e.includes("sans chiffrement")), erreurs.join(" | "));
  await page.saisir("#email-serveur", "127.0.0.1");
  await page.saisir("#email-port", String(smtp.port));
  await page.saisir("#email-expediteur-nom", "Atelier du Chêne");
  await page.saisir("#email-signature", "L'équipe de {entreprise}\n{telephone}");
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await page.attendre(`document.querySelector('app-notifications')?.textContent.includes("Réglages d'envoi enregistrés")`).then(
    () => verifier("réglages d'envoi enregistrés", true),
    async (e) => verifier("réglages d'envoi enregistrés", false, (await page.textes(".champ-erreur, [role=alert]")).join(" | ") || e.message),
  );
  await capture("reglages");

  // 2. Email de test, reçu par l'adresse d'expédition
  await page.cliquer('[data-email="tester"]');
  verifier("email de test reçu", await recu(1));
  verifier("test adressé à l'expéditeur", smtp.messages[0]?.a.includes("contact@atelierduchene.exemple.fr"), JSON.stringify(smtp.messages[0]?.a));
  verifier("objet du test", entete(smtp.messages[0]?.contenu ?? "", "Subject") === "anvaya : email de test", entete(smtp.messages[0]?.contenu ?? "", "Subject"));

  // 3. Modèle de facture modifié ; une variable inconnue est refusée
  await page.aller("/structure/modeles-email");
  // Cinq modèles des ventes, deux des achats (demande de prix, commande fournisseur, phase 7).
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length === 7`, { delai: 8000 }).then(
    () => verifier("sept modèles livrés", true),
    (e) => verifier("sept modèles livrés", false, e.message),
  );
  await page.js(`[...document.querySelectorAll('app-liste tbody tr')].find(tr => tr.textContent.includes('Envoi de la facture'))
    .querySelector('button[aria-label^="Actions pour"]').click()`);
  await page.attendre(`document.querySelector('[data-action="modifier"]')`);
  await page.cliquer('[data-action="modifier"]');
  await page.attendre(`document.querySelector('#modele-objet')`);
  await page.saisir("#modele-objet", "Votre facture {numero} {inconnu}");
  await page.cliquerTexte('[data-modele="formulaire"] button[type=submit]', "Enregistrer");
  await pause(800);
  const refus = await page.textes(".champ-erreur, [role=alert], app-notifications");
  verifier("variable inconnue refusée", refus.some((e) => e.includes("{inconnu}")), refus.join(" | "));
  await page.saisir("#modele-objet", "Votre facture {numero} – {entreprise}");
  await page.cliquerTexte('[data-modele="formulaire"] button[type=submit]', "Enregistrer");
  await page.attendre(`!document.querySelector('[data-modele="formulaire"]')`).then(
    () => verifier("modèle enregistré", true),
    (e) => verifier("modèle enregistré", false, e.message),
  );
  await capture("modeles");

  // 4. Facture émise FA…-0002 (Dupont) : destinataire proposé, PDF original joint, copie cachée
  const factures = (await invoquer(page, "lister_documents_vente", { typeDocument: "facture" })).ok;
  const f2 = factures.find((f) => f.numero === fa(2));
  await ouvrir(page, `/factures/${f2.id}`);
  await envoyerDepuisLaFiche(page);
  verifier("destinataire proposé : l'email du client", (await page.js(`document.querySelector('[data-envoi="a"]').value`)) === "famille.dupont@exemple.fr");
  const objet = await page.js(`document.querySelector('[data-envoi="objet"]').value`);
  verifier("objet rempli par le modèle", objet === `Votre facture ${fa(2)} – Atelier du Chêne`, objet);
  const corps = await page.js(`document.querySelector('[data-envoi="corps"]').value`);
  verifier("formule et signature", corps.startsWith("Bonjour Monsieur et Madame Dupont,") && corps.includes("L'équipe de Atelier du Chêne"), corps);
  verifier("pièce jointe : original figé", (await page.texte('[data-envoi="piece-jointe"]')).includes("Original figé"));
  await capture("envoi");
  await viderNotifications(page);
  await page.cliquer('[data-envoi="envoyer"]');
  await page.attendre(`!document.querySelector('dialog[open] [data-envoi]')`, { delai: 15000 }).then(
    () => verifier("facture envoyée", true),
    async (e) => verifier("facture envoyée", false, (await notifications(page)) ?? e.message),
  );
  verifier("message reçu", await recu(2));
  const m = smtp.messages[1] ?? { a: [], contenu: "" };
  verifier("destinataire et copie cachée", m.a.includes("famille.dupont@exemple.fr") && m.a.includes("contact@atelierduchene.exemple.fr"), JSON.stringify(m.a));
  verifier("objet reçu", entete(m.contenu, "Subject") === `Votre facture ${fa(2)} – Atelier du Chêne`, entete(m.contenu, "Subject"));
  const pdf = pdfJoint(m.contenu);
  const archive = (await invoquer(page, "lister_fichiers_document", { id: f2.id })).ok?.[0];
  verifier(
    "PDF joint : l'original archivé (même empreinte)",
    !!pdf && createHash("sha256").update(pdf).digest("hex") === archive?.sha256,
    `${pdf?.length} octets`,
  );
  await page.cliquer('[data-onglet-fiche="fichiers"]');
  await page.attendre(`document.querySelector('[data-envois] [data-envoi-statut="envoye"]')`, { delai: 8000 }).then(
    () => verifier("journal : envoyé", true),
    (e) => verifier("journal : envoyé", false, e.message),
  );
  await page.cliquer('[data-onglet-fiche="historique"]');
  await page.attendre(`document.querySelector('[data-historique]')?.textContent.includes('Envoyé par email')`).then(
    () => verifier("historique : « Envoyé par email »", true),
    async (e) => verifier("historique : « Envoyé par email »", false, (await page.texte("[data-historique]")) ?? e.message),
  );

  // 5. Devis D…-0001 envoyé
  const devis = (await invoquer(page, "lister_documents_vente", { typeDocument: "devis" })).ok.find((d) => d.numero === `D${annee}-0001`);
  await ouvrir(page, `/devis/${devis.id}`);
  await envoyerDepuisLaFiche(page);
  await page.cliquer('[data-envoi="envoyer"]');
  await page.attendre(`!document.querySelector('dialog[open] [data-envoi]')`, { delai: 15000 });
  verifier("devis reçu", (await recu(3)) && entete(smtp.messages[2].contenu, "Subject").startsWith(`Devis D${annee}-0001`), entete(smtp.messages[2]?.contenu ?? "", "Subject"));

  // 6. Serveur arrêté : refus en français, échec au journal
  await smtp.arreter();
  await ouvrir(page, `/factures/${f2.id}`);
  await envoyerDepuisLaFiche(page);
  await viderNotifications(page);
  await page.cliquer('[data-envoi="envoyer"]');
  await page.attendre(`document.querySelector('app-notifications [data-type="erreur"]')`, { delai: 40000 }).then(
    () => verifier("échec signalé", true),
    (e) => verifier("échec signalé", false, e.message),
  );
  const message = (await notifications(page)) ?? "";
  verifier("message en français : connexion refusée", message.includes("Connexion refusée"), message);
  await page.cliquer('[data-envoi="fermer"]');
  await pause(300);
  await page.cliquer('[data-onglet-fiche="fichiers"]');
  await page.attendre(`document.querySelector('[data-envois] [data-envoi-statut="echec"]')`, { delai: 8000 }).then(
    () => verifier("journal : échec", true),
    (e) => verifier("journal : échec", false, e.message),
  );
  await capture("journal");
}
