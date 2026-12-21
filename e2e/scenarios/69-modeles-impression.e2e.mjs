// Modèles d'impression : la page et son aperçu en direct, un modèle par défaut des devis, le
// modèle d'un client, les colonnes imposées des factures, un modèle utilisé archivé et non
// supprimé. Tout est remis en l'état à la fin : les scénarios suivants comparent des PDF.
import { pause } from "../cdp.mjs";

const annee = String(new Date().getFullYear());
const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);
const jeton = (page) => page.js(`document.querySelector('[data-apercu-modele="cadre"]')?.dataset.jeton ?? null`);

/** La visionneuse PDF de WebView2 a chargé un aperçu (sous-cadre sur apercu.localhost). */
async function visionneuseChargee(page) {
  for (let i = 0; i < 50; i++) {
    const arbre = (await page.cdp("Page.getFrameTree")).result?.frameTree;
    const cadres = [];
    const parcourir = (n) => {
      if (!n) return;
      cadres.push(n.frame);
      (n.childFrames ?? []).forEach(parcourir);
    };
    parcourir(arbre);
    const cibles = (await page.cdp("Target.getTargets")).result?.targetInfos ?? [];
    if (cadres.some((c) => c.url.startsWith("http://apercu.localhost/")) || cibles.some((t) => t.url.startsWith("http://apercu.localhost/"))) return true;
    await pause(100);
  }
  return false;
}

async function confirmer(page) {
  await page.attendre(`document.querySelector('dialog[open] [data-confirmation="confirmer"]')`);
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await pause(600);
}

async function enregistrer(page, verifier, libelle) {
  // La notification d'un enregistrement précédent ne doit pas passer pour celle-ci.
  await page.js(`document.querySelectorAll('app-notifications button[aria-label="Fermer"]').forEach((b) => b.click())`);
  await pause(200);
  await page.cliquer('[data-modele="enregistrer"]');
  await page.attendre(`document.querySelector('app-notifications')?.textContent.includes("Modèle d'impression enregistré")`, { delai: 8000 }).then(
    () => verifier(libelle, true),
    async (e) => verifier(libelle, false, (await page.texte('[data-modele="erreur"]')) ?? e.message),
  );
}

export default async function (page, { verifier, capture }) {
  // 1. La page : « Standard » et l'aperçu d'un devis d'exemple.
  await page.aller("/structure/modeles-impression");
  await page.attendre(`document.querySelector('[data-modele-id="1"]')?.textContent.includes('Standard')`, { delai: 10000 }).then(
    () => verifier("la liste des modèles commence par « Standard »", true),
    (e) => verifier("la liste des modèles commence par « Standard »", false, e.message),
  );
  await page.attendre(`document.querySelector('[data-apercu-modele="cadre"]')?.dataset.jeton`, { delai: 10000 }).then(
    () => verifier("aperçu affiché", true),
    async (e) => verifier("aperçu affiché", false, (await page.texte('[data-apercu-modele="erreur"]')) ?? e.message),
  );
  verifier("nom de « Standard » non modifiable", await page.js(`document.querySelector('[data-modele="nom"]').disabled`));
  verifier("colonnes imposées sur les factures signalées", (await page.js(`document.querySelectorAll('[data-impose]').length`)) === 3);

  // 2. Nouveau modèle : nom, couleur propre, sans la colonne Code, modèle par défaut des devis.
  await page.cliquer('[data-modeles="nouveau"]');
  await page.attendre(`document.querySelector('[data-modele="nom"]')?.value === 'Nouveau modèle' && !document.querySelector('[data-modele="nom"]').disabled`, { delai: 8000 });
  const avant = await jeton(page);
  await page.saisir('[data-modele="nom"]', "Devis sans code");
  await page.cliquer('[data-reglage="couleurPropre"]');
  await page.cliquer('[data-colonne="code"]');
  await page.choisir('[data-reglage="enteteTableau"]', "Fond clair");
  await page.cliquer('[data-defaut="devis"]');
  await page.attendre(`(document.querySelector('[data-apercu-modele="cadre"]')?.dataset.jeton ?? '') !== ${JSON.stringify(avant ?? "")}`, { delai: 8000 }).then(
    () => verifier("l'aperçu suit les réglages", true),
    (e) => verifier("l'aperçu suit les réglages", false, e.message),
  );
  verifier("la visionneuse affiche l'aperçu", await visionneuseChargee(page));
  await pause(1500);
  await capture("modele-devis");
  await enregistrer(page, verifier, "modèle enregistré");
  const modeles = (await invoquer(page, "lister_modeles_impression")).ok ?? [];
  const sansCode = modeles.find((m) => m.nom === "Devis sans code");
  verifier("modèle par défaut des devis", JSON.stringify(sansCode?.defauts) === '["devis"]', JSON.stringify(sansCode));
  const lu = (await invoquer(page, "lire_modele_impression", { id: sansCode?.id ?? 0 })).ok;
  verifier("réglages enregistrés", lu?.reglages?.colonnes?.code === false && lu?.reglages?.enteteTableau === "clair" && /^#[0-9a-f]{6}$/.test(lu?.reglages?.couleur ?? ""), JSON.stringify(lu?.reglages));

  // 2b. Bloc paiement des factures : encadré et QR code ; l'aperçu passe sur une facture. Le
  // modèle n'est le modèle par défaut que des devis : les factures des scénarios suivants ne
  // changent pas.
  const avantPaiement = await jeton(page);
  await page.cliquer('[data-onglet="page"]');
  await page.choisir('[data-reglage="paiement"]', "Encadré « Paiement »");
  await page.cliquer('[data-reglage="paiementQr"]');
  verifier("l'aperçu passe sur une facture", (await page.js(`document.querySelector('[data-apercu-modele="type"]').value`)) === "facture");
  await page.attendre(`(document.querySelector('[data-apercu-modele="cadre"]')?.dataset.jeton ?? '') !== ${JSON.stringify(avantPaiement ?? "")}`, { delai: 8000 }).then(
    () => verifier("l'aperçu montre le bloc paiement", true),
    async (e) => verifier("l'aperçu montre le bloc paiement", false, (await page.texte('[data-apercu-modele="erreur"]')) ?? e.message),
  );
  await pause(1500);
  await capture("bloc-paiement");
  await enregistrer(page, verifier, "bloc paiement enregistré");
  const relu = (await invoquer(page, "lire_modele_impression", { id: sansCode?.id ?? 0 })).ok;
  verifier(
    "réglages du bloc paiement enregistrés",
    relu?.reglages?.paiement === "encadre" && relu?.reglages?.paiementQr === true && relu?.reglages?.paiementMentions === false,
    JSON.stringify(relu?.reglages),
  );

  // 2c. En-tête face à face : l'entreprise et le client sur la même ligne. Remis ensuite à
  // droite : les devis des scénarios suivants gardent la mise en page d'origine.
  const avantFace = await jeton(page);
  await page.cliquer('[data-onglet="entete"]');
  await page.choisir('[data-reglage="adresse"]', "entreprise en face");
  await page.attendre(`(document.querySelector('[data-apercu-modele="cadre"]')?.dataset.jeton ?? '') !== ${JSON.stringify(avantFace ?? "")}`, { delai: 8000 }).then(
    () => verifier("l'aperçu montre l'en-tête face à face", true),
    async (e) => verifier("l'aperçu montre l'en-tête face à face", false, (await page.texte('[data-apercu-modele="erreur"]')) ?? e.message),
  );
  await pause(1500);
  await capture("entete-face-a-face");
  await enregistrer(page, verifier, "en-tête face à face enregistré");
  const face = (await invoquer(page, "lire_modele_impression", { id: sansCode?.id ?? 0 })).ok;
  verifier("réglage « face » enregistré", face?.reglages?.adresse === "face", JSON.stringify(face?.reglages?.adresse));
  await page.choisir('[data-reglage="adresse"]', "À droite");
  await enregistrer(page, verifier, "fenêtre à droite rétablie");

  // 3. Un devis l'utilise : « Modèle utilisé : Devis sans code (défaut des devis) ».
  const devis = ((await invoquer(page, "lister_documents_vente", { typeDocument: "devis" })).ok ?? []).find((d) => d.numero === `D${annee}-0001`);
  await page.aller(`/devis/${devis.id}`);
  await page.attendre(`document.querySelector('[data-choix-modele="effectif"]')?.textContent.includes('Devis sans code')`, { delai: 8000 }).then(
    () => verifier("le devis s'imprime avec le modèle par défaut des devis", true),
    async (e) => verifier("le devis s'imprime avec le modèle par défaut des devis", false, (await page.texte('[data-choix-modele="vente"]')) ?? e.message),
  );
  verifier("et le dit", ((await page.texte('[data-choix-modele="effectif"]')) ?? "").includes("défaut des devis"));
  const apercu = await invoquer(page, "apercu_document_vente", { id: devis.id });
  verifier("le PDF du devis se rend", !!apercu.ok?.jeton, JSON.stringify(apercu.erreur));

  // 4. Le client choisit un autre modèle : son devis le suit.
  const client = (await invoquer(page, "creer_modele_impression", { nom: "Modèle client", depuis: null })).ok;
  await page.aller(`/clients/${devis.clientId}`);
  await page.attendre(`document.querySelector('[data-choix-modele="client"] select')?.textContent.includes('Modèle client')`, { delai: 8000 });
  await page.choisir('[data-choix-modele="client"] select', "Modèle client");
  await pause(600);
  await page.aller(`/devis/${devis.id}`);
  await page.attendre(`document.querySelector('[data-choix-modele="effectif"]')?.textContent.includes('Modèle client')`, { delai: 8000 }).then(
    () => verifier("le modèle du client l'emporte sur celui du type", true),
    async (e) => verifier("le modèle du client l'emporte sur celui du type", false, (await page.texte('[data-choix-modele="vente"]')) ?? e.message),
  );

  // 5. Sur le document lui-même : le modèle du document l'emporte.
  await page.choisir('[data-choix-modele="vente"] select', "Devis sans code");
  await page.attendre(`document.querySelector('[data-choix-modele="effectif"]')?.textContent.includes('choisi sur ce document')`, { delai: 8000 }).then(
    () => verifier("le modèle choisi sur le document l'emporte", true),
    async (e) => verifier("le modèle choisi sur le document l'emporte", false, (await page.texte('[data-choix-modele="vente"]')) ?? e.message),
  );

  // 6. Une facture émise garde son PDF : le choix est verrouillé.
  const emise = ((await invoquer(page, "lister_documents_vente", { typeDocument: "facture" })).ok ?? []).find((f) => f.etat === "emis");
  if (emise) {
    await page.aller(`/factures/${emise.id}`);
    await page.attendre(`document.querySelector('[data-choix-modele="vente"] select')`, { delai: 8000 });
    await pause(500);
    verifier("facture émise : modèle verrouillé", await page.js(`document.querySelector('[data-choix-modele="vente"] select').disabled`));
  }

  // 7. Un modèle utilisé ne se supprime pas : il s'archive (d'abord retiré des modèles par défaut).
  await page.aller("/structure/modeles-impression");
  await page.attendre(`document.querySelector('[data-modele-id="${sansCode.id}"]')`, { delai: 8000 });
  await page.cliquer(`[data-modele-id="${sansCode.id}"]`);
  await page.attendre(`document.querySelector('[data-modele="nom"]')?.value === 'Devis sans code'`);
  await page.cliquer('[data-defaut="devis"]');
  await enregistrer(page, verifier, "plus modèle par défaut des devis");
  await page.cliquer('[data-modele="supprimer"]');
  await confirmer(page);
  await page.attendre(`document.querySelector('[data-modele="erreur"]')?.textContent.includes('archivez-le')`, { delai: 8000 }).then(
    () => verifier("suppression d'un modèle utilisé refusée", true),
    async (e) => verifier("suppression d'un modèle utilisé refusée", false, (await page.texte('[data-modele="erreur"]')) ?? e.message),
  );
  await page.cliquer('[data-modele="archiver"]');
  await page.attendre(`document.querySelector('[data-modele-id="${sansCode.id}"]')?.textContent.includes('archivé')`, { delai: 8000 }).then(
    () => verifier("modèle archivé", true),
    (e) => verifier("modèle archivé", false, e.message),
  );

  // Remise en l'état : document et client reviennent au modèle par défaut (« Standard »).
  await invoquer(page, "choisir_modele_impression", { cible: "vente", id: devis.id, modele: null });
  await invoquer(page, "choisir_modele_impression", { cible: "client", id: devis.clientId, modele: null });
  await invoquer(page, "supprimer_modele_impression", { id: client.id });
  const effectif = (await invoquer(page, "lire_choix_modele_impression", { cible: "vente", id: devis.id })).ok?.effectif;
  verifier("remis à « Standard »", effectif?.id === 1, JSON.stringify(effectif));
}
