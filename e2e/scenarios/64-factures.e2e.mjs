// Factures : bons de livraison facturés ensemble, émission (numéro sans trou, document figé,
// mentions), adresse de facturation obligatoire, facture libre et date antérieure refusée ;
// devis des Tilleuls avec retenue de garantie : acompte, situation, solde ; échéancier et
// factures prévisionnelles.
import { pause } from "../cdp.mjs";

const cellule = (ligne, col) => `[data-ligne="${ligne}"][data-col="${col}"]`;
const annee = String(new Date().getFullYear());
// Format des factures choisi dans 40-parametres : FA{AAAA}-{N:4}.
const fa = (n) => `FA${annee}-${String(n).padStart(4, "0")}`;
const sansEspaces = (t) => (t ?? "").replace(/\s/g, "").replace(/\u2212/g, "-");
const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);

const iso = (decalage) => {
  const d = new Date();
  d.setDate(d.getDate() + decalage);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
};

async function confirmer(page) {
  await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`);
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await pause(700);
}

async function taper(page, selecteur, texte) {
  await page.js(`(() => { const el = document.querySelector(${JSON.stringify(selecteur)}); el.focus();
    el.value = ${JSON.stringify(texte)}; el.dispatchEvent(new Event('input', { bubbles: true })); })()`);
}

async function choisirClient(page, nom) {
  await page.attendre(`document.querySelector('[data-choix-client]')`, { delai: 8000 });
  await taper(page, "[data-choix-client]", nom);
  const option = `[data-option-client="${nom}"]`;
  await page.attendre(`document.querySelector(${JSON.stringify(option)})`);
  await page.js(`document.querySelector(${JSON.stringify(option)}).dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }))`);
  await page.attendre(`document.querySelector('#adresseFacturationId')`);
  await pause(300);
}

/** Ligne libre de la grille : désignation, unité, quantité, prix, taux de TVA. */
async function ligneLibre(page, i, designation, unite, quantite, prix, tva) {
  await page.cliquerTexte('[data-grille="ajouter"] button', "Ligne");
  await page.attendre(`document.querySelector(${JSON.stringify(cellule(i, "designation"))})`);
  await page.saisir(cellule(i, "designation"), designation);
  await page.saisir(cellule(i, "unite"), unite);
  await page.saisir(cellule(i, "quantite"), quantite);
  await page.saisir(cellule(i, "prixUnitaire"), prix);
  if (tva) await page.choisir(cellule(i, "tauxTva"), tva);
  await pause(200);
}

async function enregistrer(page) {
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await pause(1300);
  return { chemin: await page.js("location.pathname"), erreurs: await page.textes(".champ-erreur, [role=alert]") };
}

const numero = (page) => page.texte('[data-document="numero"]');
const idDe = (chemin) => Number(chemin.split("/")[2]);
const total = async (page, cle) => sansEspaces(await page.texte(`[data-total="${cle}"]`));

async function ouvrir(page, chemin) {
  await page.aller(chemin);
  await page.attendre(`document.querySelector('[data-document="numero"]')`, { delai: 8000 });
}

/** Notifications affichées, vidées avant une action pour ne lire que sa réponse. */
const viderNotifications = (page) => page.js(`document.querySelectorAll('app-notifications button[aria-label="Fermer"]').forEach((b) => b.click())`);

/** Émet le document ouvert ; renvoie le texte des notifications si l'émission est refusée. */
async function emettre(page, date) {
  await viderNotifications(page);
  await page.attendre(`document.querySelector('[data-action="emettre"]')`, { delai: 8000 });
  await page.cliquer('[data-action="emettre"]');
  await page.attendre(`document.querySelector('[data-transition="emettre"]')`);
  if (date) await page.saisir('[data-transition="emettre"] input[name="dateEmission"]', date);
  await page.cliquerTexte('[data-transition="emettre"] button[type=submit]', "Émettre");
  await page.attendre(`document.querySelector('app-badge-etat [data-etat="emis"]') || document.querySelector('app-notifications [data-type="erreur"]')`, { delai: 8000 });
  return (await page.js(`!!document.querySelector('app-badge-etat [data-etat="emis"]')`)) ? null : await page.texte("app-notifications");
}

async function ouvrirClient(page, nom) {
  await page.aller("/clients");
  await page.attendre(`[...document.querySelectorAll('app-liste tbody a[data-client-lien]')].some(a => a.textContent.trim() === ${JSON.stringify(nom)})`, { delai: 8000 });
  await page.js(`[...document.querySelectorAll('app-liste tbody a[data-client-lien]')].find(a => a.textContent.trim() === ${JSON.stringify(nom)}).click()`);
  await page.attendre(`document.querySelector('[data-fiche="nom"]')?.textContent.trim() === ${JSON.stringify(nom)}`);
}

async function ajouterAdresse(page, nom, ligne1, cp, ville) {
  await ouvrirClient(page, nom);
  await page.cliquer('[data-fiche="modifier"]');
  await page.attendre(`document.querySelector('#raisonSociale')?.value === ${JSON.stringify(nom)}`);
  await page.saisir("#adresseLigne1", ligne1);
  await page.saisir("#codePostal", cp);
  await page.saisir("#ville", ville);
  return enregistrer(page);
}

export default async function (page, { verifier, capture }) {
  // 1. Saisie › Facture : les deux bons validés de C…-0002 sur une seule facture
  await page.aller("/tableau");
  if (!(await page.js(`document.querySelector('[data-groupe="menu.create"]').getAttribute('aria-expanded') === 'true'`))) {
    await page.cliquer('[data-groupe="menu.create"]');
    await pause(200);
  }
  await page.cliquer('a[data-menu="customer.invoice.create"]');
  await page.attendre(`location.pathname === '/factures/nouveau' && document.querySelector('[data-facture="bons"]')`, { delai: 8000 });
  await page.attendre(`document.querySelector('[data-bon="BL${annee}-0001"]')`, { delai: 8000 });
  verifier(
    "bons à facturer : BL-0001, BL-0003, BL-0004",
    (await page.js(`['0001', '0003', '0004'].every(n => !!document.querySelector('[data-bon="BL${annee}-' + n + '"]'))`)),
  );
  verifier("C…-0002 aussi proposée (la pose reste à facturer)", !!(await page.js(`document.querySelector('[data-contrat="C${annee}-0002"]')`)));
  await page.cliquer(`[data-bon="BL${annee}-0001"] input[type=checkbox]`);
  await pause(150);
  verifier("un autre client n'est plus sélectionnable", await page.js(`document.querySelector('[data-bon="BL${annee}-0004"] input').disabled`));
  await page.cliquer(`[data-bon="BL${annee}-0003"] input[type=checkbox]`);
  await pause(150);
  await capture("a-facturer");
  await page.cliquer('[data-action="facturer-bons"]');
  await page.attendre(`/^\\/factures\\/\\d+$/.test(location.pathname) && document.querySelector('[data-document="numero"]')`, { delai: 8000 }).then(
    () => verifier("facture des deux bons créée", true),
    (e) => verifier("facture des deux bons créée", false, e.message),
  );
  const f1 = idDe(await page.js("location.pathname"));
  verifier("brouillon sans numéro", (await numero(page)) === "Brouillon", await numero(page));
  const liens = await page.texte('[data-document="liens"]');
  verifier("issue des deux bons", liens?.includes(`BL${annee}-0001`) && liens?.includes(`BL${annee}-0003`), liens);
  const bons = await invoquer(page, "lister_documents_vente", { typeDocument: "bon_livraison" });
  const htBons = bons.ok.filter((b) => [`BL${annee}-0001`, `BL${annee}-0003`].includes(b.numero)).reduce((s, b) => s + b.totalHt, 0);
  const lue = await invoquer(page, "lire_document_vente", { id: f1 });
  verifier("total HT = somme des bons", lue.ok?.totaux.totalHt === htBons, `${lue.ok?.totaux.totalHt} / ${htBons}`);
  verifier("pas de pose (non livrée)", !lue.ok?.lignes.some((l) => l.code === "MO-POSE"));

  // 2. Le Club de voile n'a pas d'adresse : émission refusée, puis adresse ajoutée, F…-00001
  let refus = await emettre(page);
  verifier("émission refusée sans adresse de facturation", refus?.includes("adresse de facturation"), refus);
  let r = await ajouterAdresse(page, "Club de voile du Lac", "Port de plaisance", "74200", "Thonon-les-Bains");
  verifier("adresse du club enregistrée", /^\/clients\/\d+$/.test(r.chemin), r.erreurs.join(" | "));
  await ouvrir(page, `/factures/${f1}`);
  refus = await emettre(page);
  verifier("facture émise", refus === null, refus);
  verifier(`numéro ${fa(1)}`, (await numero(page)) === `${fa(1)}`, await numero(page));
  verifier("plus de « Modifier » ni « Supprimer »", !(await page.js(`!!document.querySelector('[data-action="modifier"], [data-action="supprimer"]')`)));
  verifier("« Créer un avoir » proposé", await page.js(`!!document.querySelector('[data-action="creer_avoir"]')`));
  verifier("adresse figée sur la facture", (await page.texte('[data-document="adresse-facturation"]'))?.includes("Thonon-les-Bains"));
  await page.cliquer('[data-onglet-fiche="mentions"]');
  await page.attendre(`document.querySelector('[data-document="mentions"]')`);
  const mentions = await page.texte('[data-document="mentions"]');
  verifier("mentions : paiement, pénalités, 40 €", ["Paiement à réception", "pénalités", "40 €"].every((t) => mentions.includes(t)), mentions);
  verifier("mentions figées", mentions.includes("Mentions figées"));
  await capture("facture-emise");
  // Seulement si l'émission a réussi : sinon l'appel supprimerait le brouillon.
  const suppression = (await numero(page)) === `${fa(1)}` ? await invoquer(page, "supprimer_document_vente", { id: f1 }) : { ok: "non émise" };
  verifier("une facture émise ne se supprime pas", !!suppression.erreur, JSON.stringify(suppression));
  const reemission = await invoquer(page, "emettre_document_vente", { id: f1, date: null });
  verifier("une facture émise ne se réémet pas", !!reemission.erreur, JSON.stringify(reemission));
  await page.aller("/factures/nouveau");
  await page.attendre(`document.querySelector('[data-facture="bons"]')`, { delai: 8000 });
  await pause(500);
  verifier("bons facturés retirés du choix", !(await page.js(`!!document.querySelector('[data-bon="BL${annee}-0001"], [data-bon="BL${annee}-0003"]')`)));

  // 3. Facture libre pour Dupont : date antérieure refusée, puis F…-00002
  await page.cliquer('[data-facture="libre"]');
  await page.attendre(`location.pathname === '/factures/nouveau/libre'`, { delai: 8000 });
  await choisirClient(page, "M. et Mme Dupont");
  await ligneLibre(page, 0, "Réglage des portes et des tiroirs", "h", "2", "55");
  r = await enregistrer(page);
  verifier("facture libre enregistrée", /^\/factures\/\d+$/.test(r.chemin), r.erreurs.join(" | "));
  const f2 = idDe(r.chemin);
  refus = await emettre(page, iso(-1));
  verifier("date antérieure à la dernière facture refusée", refus?.includes("chronologique"), refus);
  refus = await emettre(page, iso(0));
  verifier(`facture libre : ${fa(2)}`, refus === null && (await numero(page)) === `${fa(2)}`, refus ?? (await numero(page)));
  await page.cliquer('[data-onglet-fiche="mentions"]');
  await page.attendre(`document.querySelector('[data-document="mentions"]')`);
  verifier("TVA à 10 % : attestation sur la facture", (await page.texte('[data-document="mentions"]')).includes("le client certifie"));

  // 4. Devis des Tilleuls (1 085,00 HT, TVA 20 %, retenue 5 %) : acompte, situation, solde
  await page.aller("/devis/nouveau");
  await choisirClient(page, "Résidence Les Tilleuls");
  await page.saisir("#objet", "Hall d'entrée");
  await page.saisir("#retenue", "5");
  await ligneLibre(page, 0, "Agencement du hall", "forfait", "1", "800", "TVA 20 %");
  await ligneLibre(page, 1, "Pose", "forfait", "1", "285", "TVA 20 %");
  r = await enregistrer(page);
  verifier("devis des Tilleuls enregistré", /^\/devis\/\d+$/.test(r.chemin), r.erreurs.join(" | "));
  const devis = idDe(r.chemin);
  verifier("devis : 1 302,00 TTC", (await total(page, "ttc")) === "1302,00€", await total(page, "ttc"));
  await page.cliquer('[data-action="finaliser"]');
  await confirmer(page);
  await page.cliquer('[data-action="accepter"]');
  await page.attendre(`document.querySelector('[data-transition="accepter"]')`);
  await page.cliquerTexte('[data-transition="accepter"] button[type=submit]', "Confirmer");
  await page.attendre(`document.querySelector('app-badge-etat [data-etat="accepte"]')`, { delai: 8000 });

  // Acompte de 30 %
  await page.cliquer('[data-action="facturer_acompte"]');
  await page.attendre(`document.querySelector('[data-transition="acompte"]')`);
  await page.saisir('[data-transition="acompte"] input[name="acompteValeur"]', "30");
  await page.cliquerTexte('[data-transition="acompte"] button[type=submit]', "Créer");
  await page.attendre(`/^\\/factures\\/\\d+$/.test(location.pathname) && document.querySelector('[data-document="nature"]')`, { delai: 8000 });
  const acompte = idDe(await page.js("location.pathname"));
  verifier("facture d'acompte", (await page.texte('[data-document="nature"]')) === "Acompte", await page.texte('[data-document="nature"]'));
  verifier("acompte : 390,60 TTC, sans retenue", (await total(page, "ttc")) === "390,60€" && !(await page.js(`!!document.querySelector('[data-total="retenue"]')`)), await total(page, "ttc"));
  refus = await emettre(page);
  verifier("Tilleuls sans adresse : émission refusée", refus?.includes("adresse de facturation"), refus);
  r = await ajouterAdresse(page, "Résidence Les Tilleuls", "8 allée des Tilleuls", "69130", "Écully");
  verifier("adresse des Tilleuls enregistrée", /^\/clients\/\d+$/.test(r.chemin), r.erreurs.join(" | "));
  await ouvrir(page, `/factures/${acompte}`);
  refus = await emettre(page);
  verifier(`acompte émis : ${fa(3)}`, refus === null && (await numero(page)) === `${fa(3)}`, refus ?? (await numero(page)));

  // Situation n° 1 à 50 %
  await ouvrir(page, `/devis/${devis}`);
  verifier("devis facturé : plus de commande", !(await page.js(`!!document.querySelector('[data-action="creer_commande"]')`)));
  await page.cliquer('[data-action="facturer_situation"]');
  await page.attendre(`document.querySelector('[data-transition="situation"]')`);
  await page.saisir('[data-transition="situation"] input[name="avancementGlobal"]', "50");
  await page.cliquerTexte('[data-transition="situation"] button[type=submit]', "Créer");
  await page.attendre(`/^\\/factures\\/\\d+\\/modifier$/.test(location.pathname) && document.querySelectorAll('[data-col="avancement"]').length === 2`, { delai: 8000 }).then(
    () => verifier("tableau de situation", true),
    (e) => verifier("tableau de situation", false, e.message),
  );
  const situation = idDe(await page.js("location.pathname"));
  const avancements = await page.js(`[...document.querySelectorAll('[data-col="avancement"]')].map(i => i.value)`);
  verifier("avancement proposé : 50 % sur chaque ligne", JSON.stringify(avancements) === JSON.stringify(["50", "50"]), avancements.join(", "));
  await capture("situation");
  r = await enregistrer(page);
  verifier("situation enregistrée", r.chemin === `/factures/${situation}`, r.erreurs.join(" | "));
  verifier("Situation n° 1", (await page.texte('[data-document="nature"]')) === "Situation n° 1", await page.texte('[data-document="nature"]'));
  const s = { ttc: await total(page, "ttc"), retenue: await total(page, "retenue"), net: await total(page, "net") };
  verifier("situation : 651,00 TTC, retenue 32,55, net 618,45", s.ttc === "651,00€" && s.retenue === "-32,55€" && s.net === "618,45€", JSON.stringify(s));
  verifier("acompte encore à déduire signalé", (await page.texte('[data-document="avertissements"]'))?.includes("Acomptes à déduire"));
  refus = await emettre(page);
  verifier(`situation émise : ${fa(4)}`, refus === null && (await numero(page)) === `${fa(4)}`, refus ?? (await numero(page)));

  // Solde : le reste, acompte déduit
  await ouvrir(page, `/devis/${devis}`);
  verifier("mode avancement : plus de facture en quantités", !(await page.js(`!!document.querySelector('[data-action="facturer"]')`)));
  await page.cliquer('[data-action="facturer_solde"]');
  await confirmer(page);
  await page.attendre(`/^\\/factures\\/\\d+$/.test(location.pathname) && document.querySelector('[data-document="nature"]')?.textContent.trim() === 'Solde'`, { delai: 8000 }).then(
    () => verifier("facture de solde créée", true),
    (e) => verifier("facture de solde créée", false, e.message),
  );
  const solde = { deductions: await total(page, "deductions"), ttc: await total(page, "ttc"), retenue: await total(page, "retenue"), net: await total(page, "net") };
  verifier(
    "solde : acompte -325,50 HT, 260,40 TTC, retenue 32,55, net 227,85",
    solde.deductions === "-325,50€" && solde.ttc === "260,40€" && solde.retenue === "-32,55€" && solde.net === "227,85€",
    JSON.stringify(solde),
  );
  await capture("solde");
  refus = await emettre(page);
  verifier(`solde émis : ${fa(5)}`, refus === null && (await numero(page)) === `${fa(5)}`, refus ?? (await numero(page)));
  await page.cliquer('[data-onglet-fiche="mentions"]');
  await page.attendre(`document.querySelector('[data-document="mentions"]')`);
  const mentionsSolde = await page.texte('[data-document="mentions"]');
  verifier("mentions : acompte déduit et retenue de garantie", mentionsSolde.includes(`${fa(3)}`) && mentionsSolde.includes("Retenue de garantie de 5 %"), mentionsSolde);
  await ouvrir(page, `/devis/${devis}`);
  verifier("devis entièrement facturé : plus d'action « Facturer »", !(await page.js(`!!document.querySelector('[data-action^="facturer"]')`)));
  const factures = (await invoquer(page, "lister_documents_vente", { typeDocument: "facture" })).ok;
  const tilleuls = factures.filter((f) => f.clientNom === "Résidence Les Tilleuls");
  verifier("acompte + situation + solde = TTC du devis", tilleuls.reduce((t, f) => t + f.totalTtc, 0) === 130_200, tilleuls.map((f) => f.totalTtc).join(" + "));

  // 5. Échéancier de C…-0001 : trois factures prévisionnelles
  const commandes = (await invoquer(page, "lister_documents_vente", { typeDocument: "commande_client" })).ok;
  const c1 = commandes.find((c) => c.numero === `C${annee}-0001`);
  await ouvrir(page, `/commandes/${c1.id}`);
  await page.cliquer('[data-onglet-fiche="echeancier"]');
  await page.attendre(`document.querySelector('[data-echeancier="ajouter"]')`, { delai: 8000 });
  for (let i = 0; i < 3; i++) {
    await page.cliquer('[data-echeancier="ajouter"]');
    await pause(150);
  }
  const ligneEch = (i, champ) => `[data-echeance="${i}"] [aria-label="${champ}"]`;
  await page.saisir(ligneEch(0, "Libellé"), "Acompte à la commande");
  await page.saisir(ligneEch(0, "Valeur"), "30");
  await page.saisir(ligneEch(1, "Libellé"), "Fin de fabrication");
  await page.saisir(ligneEch(1, "Valeur"), "50");
  await page.saisir(ligneEch(1, "Date prévue"), iso(15));
  await page.saisir(ligneEch(2, "Libellé"), "Solde à la pose");
  await page.choisir(ligneEch(2, "Nature"), "Solde");
  await page.saisir(ligneEch(2, "Date prévue"), iso(30));
  await pause(200);
  await page.cliquer('[data-echeancier="generer"]');
  await page.attendre(`[...document.querySelectorAll('[data-echeance] a')].filter(a => a.textContent.includes('Prévisionnelle')).length === 3`, { delai: 10000 }).then(
    () => verifier("trois factures prévisionnelles générées", true),
    async (e) => verifier("trois factures prévisionnelles générées", false, (await page.texte("app-notifications")) ?? e.message),
  );
  await capture("echeancier");
  await page.aller("/factures-previsionnelles");
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length === 3`, { delai: 8000 }).then(
    () => verifier("liste des factures prévisionnelles : 3", true),
    async (e) => verifier("liste des factures prévisionnelles : 3", false, (await page.textes("app-liste tbody tr")).join(" | ") || e.message),
  );
  await page.aller("/echeancier-commandes");
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length === 3`, { delai: 8000 }).then(
    () => verifier("échéancier de facturation : 3 échéances", true),
    async (e) => verifier("échéancier de facturation : 3 échéances", false, (await page.textes("app-liste tbody tr")).join(" | ") || e.message),
  );

  // 6. Liste des factures : 5 émises, 3 brouillons
  await page.aller("/factures");
  await page.attendre(`document.querySelectorAll('app-liste tbody tr').length === 8`, { delai: 8000 }).then(
    () => verifier("8 factures listées", true),
    async (e) => verifier("8 factures listées", false, String(await page.js(`document.querySelectorAll('app-liste tbody tr').length`))),
  );
  verifier("onglet « Émises » : 5", (await page.texte('[data-onglet="emis"]'))?.endsWith("5"), await page.texte('[data-onglet="emis"]'));
  await capture("liste-factures");
}
