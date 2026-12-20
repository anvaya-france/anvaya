// Langues (docs/i18n.md, phase 7) : l'interface passe en anglais par Préférences › Langue ;
// menu, titre d'écran et messages d'erreur (Angular et Rust) en anglais ; « 12.5 » lu comme
// douze et demi ; un client hispanophone (documents en « Español ») reçoit une facture émise
// depuis l'interface anglaise, dont le PDF est en espagnol ; retour au français.
//
// Les sélecteurs ne dépendent pas du texte affiché (`data-*`, `id`) ; les textes attendus sont lus
// dans les catalogues de traduction (src/locale, src-tauri/i18n), pour ne pas casser à chaque
// relecture des traductions. Le scénario laisse toujours l'application en français (finally).
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { pause } from "../cdp.mjs";
import { textePdf } from "../outils/pdf-texte.mjs";

const racine = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);
const cellule = (ligne, col) => `[data-ligne="${ligne}"][data-col="${col}"]`;
const espaces = (t) => (t ?? "").replace(/[\s\u00a0\u202f]+/g, " ").trim();
const lireJson = (chemin) => JSON.parse(readFileSync(join(racine, chemin), "utf8"));

/** Traductions d'un texte français de l'interface (tous ses sens confondus) dans `langue`. */
function traductionsInterface(francais, langue) {
  const source = lireJson("src/locale/messages.json").translations;
  const cible = lireJson(`src/locale/messages.${langue}.json`).translations;
  const ids = Object.entries(source).filter(([, t]) => t === francais).map(([id]) => id);
  return [...new Set(ids.map((id) => cible[id]).filter(Boolean))];
}

/** Traduction d'un message Rust (`tr!`), sans sens ou avec `sens` ; le français à défaut. */
function traductionRust(francais, langue, sens = null) {
  const cible = lireJson(`src-tauri/i18n/${langue}.json`);
  return cible[sens ? `${sens}\u0004${francais}` : francais] ?? francais;
}

const euros = (montant, locale) => espaces(new Intl.NumberFormat(locale, { style: "currency", currency: "EUR" }).format(montant));

/** Attend la fenêtre rechargée dans `langue` (attribut `lang` du document, posé au démarrage). */
async function attendreLangue(page, langue) {
  await page.attendre(
    `document.readyState === 'complete' && document.documentElement.lang === ${JSON.stringify(langue)} && document.querySelector('app-shell main')`,
    { delai: 20000, message: `la fenêtre ne s'est pas rechargée en ${langue}` },
  );
  await pause(500);
}

/** Préférences › Langue : coche la langue ; la fenêtre se recharge dans cette langue. */
async function choisirLangue(page, langue) {
  await page.aller("/parametres/langue");
  // `data-langue` est sur le libellé qui entoure le bouton radio (ou sur le bouton lui-même).
  const choix = `[data-langue="${langue}"] input[type=radio], input[type=radio][data-langue="${langue}"]`;
  await page.attendre(`document.querySelector(${JSON.stringify(choix)})`, { delai: 8000 });
  await page.cliquer(choix);
  await attendreLangue(page, langue);
}

/** Saisie dans un champ sans le quitter (la liste de suggestions reste ouverte). */
async function taper(page, selecteur, texte) {
  await page.js(`(() => { const el = document.querySelector(${JSON.stringify(selecteur)}); el.focus();
    el.value = ${JSON.stringify(texte)}; el.dispatchEvent(new Event('input', { bubbles: true })); })()`);
}

async function choisirClient(page, nom) {
  await page.attendre(`document.querySelector('[data-choix-client]')`, { delai: 8000 });
  await taper(page, "[data-choix-client]", nom);
  const option = `[data-option-client=${JSON.stringify(nom)}]`;
  await page.attendre(`document.querySelector(${JSON.stringify(option)})`);
  await page.js(`document.querySelector(${JSON.stringify(option)}).dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }))`);
  await page.attendre(`document.querySelector('#adresseFacturationId')`);
  await pause(400);
}

/** Clique le bouton d'envoi du formulaire `formulaire` (`data-formulaire`), sans lire son texte. */
async function soumettre(page, formulaire) {
  await page.js(`[...document.querySelectorAll('[data-formulaire="${formulaire}"] button[type=submit]')].pop().click()`);
  await pause(1300);
  return { chemin: await page.js("location.pathname"), erreurs: await page.textes(".champ-erreur, [role=alert]") };
}

/** Remet l'interface en français si elle ne l'est plus (fin du scénario, même après une erreur). */
async function remettreEnFrancais(page, verifier) {
  try {
    // La fenêtre peut être en plein rechargement (changement de langue interrompu).
    await page.attendre(`window.__TAURI_INTERNALS__`, { delai: 15000 });
    const langue = (await invoquer(page, "lire_langue_interface")).ok;
    if (langue !== "fr") {
      await invoquer(page, "changer_langue_interface", { langue: "fr" });
      await page.aller("/tableau", { strict: false });
      await attendreLangue(page, "fr");
    }
  } catch (e) {
    verifier("interface remise en français à la fin du scénario", false, e.message);
  }
}

export default async function (page, ctx) {
  try {
    await derouler(page, ctx);
  } finally {
    await remettreEnFrancais(page, ctx.verifier);
  }
}

async function derouler(page, { verifier, capture, dossierDonnees }) {
  // 1. Préférences › Langue › English : la fenêtre se recharge en anglais.
  await choisirLangue(page, "en-GB");
  verifier("langue enregistrée : en-GB", (await invoquer(page, "lire_langue_interface")).ok === "en-GB");

  const ventes = espaces(await page.texte('[data-groupe="ventes"]'));
  const attenduVentes = traductionsInterface("Ventes", "en-GB");
  verifier(`menu en anglais (« ${attenduVentes.join(" / ")} »)`, attenduVentes.includes(ventes) && ventes !== "Ventes", ventes);

  await page.aller("/devis");
  const titre = espaces(await page.texte("app-page-header h1"));
  const attenduDevis = traductionsInterface("Devis", "en-GB");
  verifier(`titre de la liste des devis en anglais (« ${attenduDevis.join(" / ")} »)`, attenduDevis.includes(titre) && titre !== "Devis", titre);
  await capture("devis-en");

  // Erreur de validation de l'écran (Angular) : formulaire client vide.
  await page.aller("/clients/nouveau");
  await page.attendre(`document.querySelector('#nom')`, { delai: 8000 });
  await pause(300);
  const obligatoire = traductionsInterface("Ce champ est obligatoire.", "en-GB");
  let r = await soumettre(page, "client");
  if (!r.erreurs.some((e) => obligatoire.includes(e))) r = await soumettre(page, "client"); // premier rendu parfois tardif
  verifier(
    `erreur de saisie en anglais (« ${obligatoire.join(" / ")} »)`,
    r.chemin === "/clients/nouveau" && r.erreurs.some((e) => obligatoire.includes(e)) && !r.erreurs.some((e) => e.includes("obligatoire")),
    r.erreurs.join(" | "),
  );
  await capture("erreur-en");

  // Erreur de validation du serveur (Rust) : un particulier sans nom.
  const refus = await invoquer(page, "creer_client", { client: { type: "particulier" } });
  const messageRust = JSON.stringify(refus.erreur ?? "");
  const attenduRust = traductionRust("Le nom est obligatoire.", "en-GB");
  verifier(`erreur du serveur en anglais (« ${attenduRust} »)`, !refus.ok && messageRust.includes(attenduRust) && !messageRust.includes("obligatoire"), messageRust);

  // 3. Client hispanophone, créé depuis l'interface anglaise : documents en « Español ».
  const nomClient = "Fernández";
  await page.saisir("#prenom", "Lucía");
  await page.saisir("#nom", nomClient);
  await page.saisir("#adresseLigne1", "12 rue de la Paix");
  await page.saisir("#codePostal", "75002");
  await page.saisir("#ville", "Paris");
  await page.choisir("#langue", "Español");
  r = await soumettre(page, "client");
  const client = ((await invoquer(page, "lister_clients", { inclureArchives: false })).ok ?? []).find((c) => c.nomAffiche.includes(nomClient));
  verifier("client hispanophone créé", r.chemin !== "/clients/nouveau" && !!client, r.erreurs.join(" | ") || r.chemin);
  if (!client) throw new Error("client hispanophone introuvable");
  const fiche = (await invoquer(page, "lire_client", { id: client.id })).ok;
  verifier("langue des documents du client : es-ES", fiche?.langue === "es-ES", JSON.stringify(fiche?.langue));

  // 2. Facture libre : « 12.5 » × 10 € lu comme douze et demi, formats anglais.
  await page.aller("/factures/nouveau/libre");
  await page.attendre(`document.querySelector('[data-formulaire="document"]')`, { delai: 8000 });
  await choisirClient(page, client.nomAffiche);
  const langueDocument = await page.js(`document.querySelector('[data-editeur="langue"]')?.selectedOptions[0]?.textContent.trim() ?? null`);
  verifier("langue du document proposée d'après le client (Español)", (langueDocument ?? "").startsWith("Español"), String(langueDocument));
  await page.cliquer('[data-grille="ajouter"] button:first-child'); // « Ligne » (ligne libre)
  await page.attendre(`document.querySelector(${JSON.stringify(cellule(0, "designation"))})`);
  await page.saisir(cellule(0, "designation"), "Pose de parquet");
  await page.saisir(cellule(0, "unite"), "m²");
  await page.saisir(cellule(0, "quantite"), "12.5");
  await page.saisir(cellule(0, "prixUnitaire"), "10");
  await pause(500);
  const ht = espaces(await page.texte('[data-total="ht"]'));
  verifier(`« 12.5 » × 10 = ${euros(125, "en-GB")} HT (format anglais)`, ht.includes(euros(125, "en-GB")), ht);
  await capture("saisie-en");
  r = await soumettre(page, "document");
  verifier("facture enregistrée", /^\/factures\/\d+$/.test(r.chemin), r.erreurs.join(" | "));
  const id = Number(r.chemin.split("/")[2]);
  let doc = (await invoquer(page, "lire_document_vente", { id })).ok;
  verifier("quantité enregistrée : 12,5 (12 500 millièmes)", doc?.lignes?.[0]?.quantite === 12_500, JSON.stringify(doc?.lignes?.[0]?.quantite));
  verifier("total HT enregistré : 125,00 €", doc?.totaux?.totalHt === 12_500, JSON.stringify(doc?.totaux));
  verifier("langue du document : es-ES", doc?.langue === "es-ES", JSON.stringify(doc?.langue));

  // Émission depuis l'interface anglaise.
  await page.attendre(`document.querySelector('[data-action="emettre"]')`, { delai: 8000 });
  await page.cliquer('[data-action="emettre"]');
  await page.attendre(`document.querySelector('[data-transition="emettre"] button[type=submit]')`);
  await page.cliquer('[data-transition="emettre"] button[type=submit]');
  await page.attendre(`document.querySelector('app-badge-etat [data-etat="emis"]') || document.querySelector('app-notifications [data-type="erreur"]')`, { delai: 10000 });
  const emise = await page.js(`!!document.querySelector('app-badge-etat [data-etat="emis"]')`);
  verifier("facture émise", emise, emise ? "" : await page.texte("app-notifications"));
  if (!emise) throw new Error("facture non émise");
  const ttcEcran = espaces(await page.texte('[data-document="ttc"]'));
  verifier("TTC affiché au format anglais (€…, point décimal)", /€\d[\d,]*\.\d{2}/.test(ttcEcran), ttcEcran);
  const langueAffichee = espaces(await page.texte('[data-document="langue"]'));
  verifier("fiche : langue du document « Español »", langueAffichee.startsWith("Español"), langueAffichee);
  await capture("facture-emise-en");

  // 4. Le PDF est en espagnol, quelle que soit la langue de l'écran.
  doc = (await invoquer(page, "lire_document_vente", { id })).ok;
  const apercu = (await invoquer(page, "apercu_document_vente", { id })).ok;
  const factura = traductionRust("Facture", "es-ES", "type de document dans un nom de fichier");
  verifier(`nom du PDF en espagnol (« ${factura} ${doc?.numero} … »)`, apercu?.nom?.startsWith(`${factura} ${doc?.numero}`), apercu?.nom);
  const chemin = join(dossierDonnees, "95-langues-factura.pdf");
  const enregistre = await invoquer(page, "enregistrer_pdf_document_vente", { id, chemin });
  verifier("PDF enregistré", !enregistre.erreur, JSON.stringify(enregistre.erreur));
  let texte = "";
  try {
    texte = espaces(textePdf(readFileSync(chemin)));
  } catch (e) {
    verifier("PDF lisible", false, e.message);
  }
  const titrePdf = traductionRust("Facture", "es-ES", "titre d'un document imprimé");
  const baseImponible = traductionRust("Total HT", "es-ES");
  verifier(`PDF : titre « ${titrePdf} »`, texte.toLowerCase().includes(titrePdf.toLowerCase()), texte.slice(0, 300));
  verifier(`PDF : « ${baseImponible} »`, texte.includes(baseImponible), texte.slice(0, 600));
  verifier("PDF : montants au format espagnol (125,00 €)", texte.includes(espaces(euros(125, "es-ES"))), texte.slice(0, 600));
  verifier("PDF : plus de « FACTURE » ni de « Total HT »", !/\bFACTURE\b/.test(texte) && !texte.includes("Total HT"), texte.slice(0, 600));

  // 5. Retour au français par Préférences › Langue (écran en anglais).
  await choisirLangue(page, "fr");
  verifier("langue enregistrée : fr", (await invoquer(page, "lire_langue_interface")).ok === "fr");
  const retour = espaces(await page.texte('[data-groupe="ventes"]'));
  verifier("retour au français : menu « Ventes »", retour === "Ventes", retour);
  await capture("retour-fr");
}
