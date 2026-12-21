// Conformité anti-fraude (article 286, I-3° bis du CGI, docs/conformite.md), de bout en bout :
// - l'opérateur de ce poste, noté dans la barre du haut et dans chaque enregistrement scellé ;
// - une facture émise et son règlement entrent dans le journal ; un règlement ne se supprime pas,
//   il s'annule avec un motif, et l'annulation est scellée ;
// - « Vérifier maintenant » : journal intact ; totaux de la période ;
// - archive fiscale générée puis vérifiée ; attestation de l'éditeur imprimée ;
// - restauration d'une sauvegarde plus ancienne : motif exigé, pièces écartées listées, journal
//   toujours intact (avec l'avertissement de la restauration), numéro de facture jamais réattribué.
// Il restaure une sauvegarde : il passe en dernier (après 99zz-societes).
import { existsSync } from "node:fs";
import { join } from "node:path";

import { pause } from "../cdp.mjs";

const invoquer = (page, commande, args = {}) =>
  page.js(`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(commande)}, ${JSON.stringify(args)}).then((ok) => ({ ok }), (erreur) => ({ erreur }))`);

const OPERATEUR = "Marie Contrôle";

async function factureEmise(page, clientId, tauxId, designation) {
  const saisie = (await invoquer(page, "preparer_document_vente", { typeDocument: "facture", clientId, depuis: null })).ok;
  saisie.lignes = [
    {
      id: null, type: "libre", articleId: null, code: null, designation, description: null, unite: "h", nature: null,
      quantite: 1_000, prixUnitaire: 120_000, remise: 0, tauxTvaId: tauxId, coutUnitaire: null, avancement: null,
    },
  ];
  const brouillon = await invoquer(page, "creer_document_vente", { saisie });
  if (!brouillon.ok) throw new Error(`facture non créée : ${JSON.stringify(brouillon.erreur)}`);
  const emise = await invoquer(page, "emettre_document_vente", { id: brouillon.ok.id, date: null });
  if (!emise.ok) throw new Error(`facture non émise : ${JSON.stringify(emise.erreur)}`);
  return emise.ok;
}

/** Règlement par virement de tout ce qui reste dû sur la facture. */
async function payer(page, facture) {
  const ouvertes = (await invoquer(page, "lister_echeances_ouvertes", { clientId: null, saufReglement: null })).ok ?? [];
  const e = ouvertes.find((x) => x.documentId === facture.id && x.nature === "net");
  if (!e) throw new Error(`aucune échéance ouverte pour ${facture.numero}`);
  const saisie = {
    clientId: facture.clientId, date: facture.date, moyen: "virement", montant: e.reste, banqueId: null, reference: `VIR-${facture.numero}`, tireur: null,
    banqueEmettrice: null, deposerApresLe: null, documentLieId: null, remarque: null,
    affectations: [{ echeanceId: e.id, montant: e.reste }], ecarts: [], ecartExcedent: 0,
  };
  const r = await invoquer(page, "creer_reglement", { saisie });
  if (!r.ok) throw new Error(`règlement non enregistré : ${JSON.stringify(r.erreur)}`);
  return r.ok;
}

const journal = async (page) => (await invoquer(page, "lister_journal_scelle")).ok ?? [];

/** Lance « Vérifier maintenant » et attend le résultat affiché. */
async function verifierMaintenant(page) {
  await page.attendre(`!document.querySelector('[data-action="verifier-conformite"]')?.disabled`, { delai: 15000 });
  await page.cliquer('[data-action="verifier-conformite"]');
  await pause(300);
  await page.attendre(`!document.querySelector('[data-action="verifier-conformite"]')?.disabled`, { delai: 30000 });
  return {
    intact: (await page.texte('[data-conformite="etat"] h2'))?.includes("Journal intact") ?? false,
    erreurs: await page.js(`[...document.querySelectorAll('[data-conformite="anomalies"] [data-anomalie]')].filter((a) => a.className.includes('rose')).map((a) => a.dataset.anomalie)`),
    avertissements: await page.js(`[...document.querySelectorAll('[data-conformite="anomalies"] [data-anomalie]')].map((a) => a.dataset.anomalie)`),
  };
}

export default async function (page, { verifier, capture, dossierDonnees }) {
  await page.aller("/conformite");
  await page.attendre(`document.querySelector('[data-conformite="etat"]')`, { delai: 15000 });
  // Attestation signée intégrée (version officielle) ou note de la copie qui n'en a pas.
  const noteAttestation = await page.texte('[data-conformite="attestation"]');
  verifier(
    "note sur l'attestation de l'éditeur",
    (await page.js(`!!document.querySelector('[data-conformite="empreinte-attestation"]')`)) ? noteAttestation?.includes("attestation signée") : noteAttestation?.includes("n'intègre pas l'attestation signée"),
  );
  verifier("journal déjà tenu par les scénarios précédents", Number(await page.texte('[data-conformite="enregistrements"]')) > 0);

  // --- Opérateur de ce poste ----------------------------------------------------------------
  await page.saisir('[data-conformite="poste"] input[name="operateur"]', OPERATEUR);
  await page.cliquer('[data-action="enregistrer-operateur"]');
  await page.attendre(`document.querySelector('[data-operateur]')?.textContent.includes(${JSON.stringify(OPERATEUR)})`, { delai: 8000 }).then(
    () => verifier("opérateur affiché dans la barre du haut", true),
    (e) => verifier("opérateur affiché dans la barre du haut", false, e.message),
  );
  verifier("version de développement signalée", (await page.texte('[data-conformite="build"]'))?.length > 0);

  // --- Une vente et son encaissement, scellés avec l'opérateur ------------------------------
  const taux = (await invoquer(page, "lister_taux_tva")).ok ?? [];
  const t20 = taux.find((t) => t.taux === 2000)?.id;
  const adresse = { id: null, type: "principale", libelle: null, destinataire: null, ligne1: "3 rue de la Loi", ligne2: null, codePostal: "44000", ville: "Nantes", pays: "FR", parDefaut: false };
  const client = (await invoquer(page, "creer_client", { client: { type: "particulier", nom: "Conforme", prenom: "Claire", adresse } })).ok;
  verifier("client du scénario créé", !!client?.id && !!t20, JSON.stringify(client));
  const avantVente = (await journal(page))[0]?.numero ?? 0;
  const f1 = await factureEmise(page, client.id, t20, "Contrôle de conformité 1");
  const r1 = await payer(page, f1);
  const nouveaux = (await journal(page)).filter((l) => l.numero > avantVente);
  const types = nouveaux.map((l) => l.type);
  verifier("facture et encaissement scellés", types.includes("facture") && types.includes("encaissement"), types.join(", "));
  verifier(
    "chaque enregistrement porte l'opérateur, le compte et l'ordinateur",
    nouveaux.length > 0 && nouveaux.every((l) => l.operateur === OPERATEUR && l.compte && l.poste),
    JSON.stringify(nouveaux.map((l) => [l.type, l.operateur, l.compte, l.poste])),
  );
  verifier("chaîne : chaque enregistrement a son empreinte", nouveaux.every((l) => /^[0-9a-f]{64}$/.test(l.empreinte)));

  // --- Un règlement ne se supprime pas : il s'annule avec un motif, et c'est scellé ----------
  verifier("suppression d'un règlement refusée", !!(await invoquer(page, "supprimer_reglement", { id: r1.id })).erreur);
  verifier("annulation sans motif refusée", !!(await invoquer(page, "annuler_reglement", { id: r1.id, motif: null })).erreur);
  const avantAnnulation = (await journal(page))[0]?.numero ?? 0;
  const annule = await invoquer(page, "annuler_reglement", { id: r1.id, motif: "Virement saisi deux fois" });
  verifier("annulation avec motif", annule.ok?.annule === true, JSON.stringify(annule.erreur ?? ""));
  const apresAnnulation = (await journal(page)).filter((l) => l.numero > avantAnnulation);
  verifier("annulation scellée", apresAnnulation.some((l) => l.type === "annulation"), apresAnnulation.map((l) => l.type).join(", "));
  await payer(page, f1);

  // --- Vérification complète, totaux de la période ------------------------------------------
  await page.aller("/conformite");
  await page.attendre(`document.querySelector('[data-conformite="etat"]')`, { delai: 15000 });
  const v1 = await verifierMaintenant(page);
  verifier("vérification complète : journal intact", v1.intact && v1.erreurs.length === 0, JSON.stringify(v1));
  await page.cliquer('[data-action="calculer-totaux"]');
  await page.attendre(`document.querySelector('[data-total="ventes-ttc"]')`, { delai: 8000 }).then(
    () => verifier("totaux de la période calculés", true),
    (e) => verifier("totaux de la période calculés", false, e.message),
  );
  verifier("ventes TTC du mois non nulles", !/^0[,.]00/.test((await page.texte('[data-total="ventes-ttc"]')) ?? "0"), await page.texte('[data-total="ventes-ttc"]'));
  await capture("journal-verifie");

  // --- Archive fiscale : générée, listée, vérifiée -------------------------------------------
  const archivesAvant = ((await invoquer(page, "lister_archives_fiscales")).ok ?? []).length;
  await page.cliquer('[data-action="generer-archive"]');
  await page.attendre(`!document.querySelector('[data-action="generer-archive"]')?.disabled`, { delai: 30000 });
  const archives = (await invoquer(page, "lister_archives_fiscales")).ok ?? [];
  // La plus récente : le plus grand identifiant.
  const archive = archives.length > archivesAvant ? archives.reduce((a, b) => (b.id > a.id ? b : a)) : null;
  verifier("archive fiscale générée", !!archive && existsSync(archive.chemin), JSON.stringify(archive));
  if (archive) {
    verifier("archive scellée : empreinte SHA-256", /^[0-9a-f]{64}$/.test(archive.sha256));
    await page.js(`window.__e2eDialogues = { ...(window.__e2eDialogues ?? {}), ouvrir: () => ${JSON.stringify(archive.chemin)} }`);
    await page.cliquer('[data-action="verifier-archive"]');
    await page.attendre(`document.querySelector('[data-conformite="rapport-archive"]')`, { delai: 15000 }).then(
      async () => verifier("archive vérifiée : intacte", (await page.texte('[data-conformite="rapport-archive"]'))?.includes("Archive intacte"), await page.texte('[data-conformite="rapport-archive"]')),
      (e) => verifier("archive vérifiée : intacte", false, e.message),
    );
  }

  // --- Attestation de l'éditeur ---------------------------------------------------------------
  const attestation = await invoquer(page, "apercu_attestation");
  verifier("attestation imprimée", !!attestation.ok?.jeton, JSON.stringify(attestation.erreur ?? ""));
  // Attestation signée intégrée : « Attestation signée » et « Volet 2 à signer » ; sinon « Attestation ».
  const signee = await page.js(`!!document.querySelector('[data-action="apercu-attestation-signee"]')`);
  for (const bouton of signee ? ["apercu-attestation-signee", "apercu-volet2"] : ["apercu-attestation"]) {
    await page.cliquer(`[data-action="${bouton}"]`);
    await page.attendre(`document.querySelector('[data-apercu="nom"]')?.textContent.includes('Attestation')`, { delai: 10000 }).then(
      () => verifier(`aperçu de l'attestation (${bouton})`, true),
      (e) => verifier(`aperçu de l'attestation (${bouton})`, false, e.message),
    );
    await capture(bouton);
    await page.cliquer('[data-apercu="fermer"]');
  }

  // --- Restauration d'une sauvegarde plus ancienne -------------------------------------------
  await page.aller("/sauvegarde");
  await page.attendre(`document.querySelector('[data-sauvegarde="enregistrer"]')`, { delai: 10000 });
  const fichier = join(dossierDonnees, "conformite-avant-vente.sqlite");
  await page.js(`window.__e2eDialogues = { enregistrer: () => ${JSON.stringify(fichier)}, ouvrir: () => ${JSON.stringify(fichier)} }`);
  await page.cliquer('[data-sauvegarde="enregistrer"]');
  await pause(1000);
  verifier("sauvegarde faite avant la vente", existsSync(fichier));
  const avantRestauration = (await journal(page))[0]?.numero ?? 0;
  const ecartee = await factureEmise(page, client.id, t20, "Vente écartée par la restauration");
  verifier("vente faite après la sauvegarde", !!ecartee.numero);

  await page.cliquer('[data-sauvegarde="restaurer"]');
  await page.attendre(`document.querySelector('dialog[open] [data-confirmation="motif"]')`, { delai: 8000 }).then(
    () => verifier("restauration qui écarte une vente : motif demandé", true),
    (e) => verifier("restauration qui écarte une vente : motif demandé", false, e.message),
  );
  verifier("la pièce écartée est citée", (await page.texte("dialog[open]"))?.includes(ecartee.numero), await page.texte("dialog[open]"));
  verifier("sans motif, pas de restauration", await page.js(`document.querySelector('dialog[open] [data-confirmation="confirmer"]').disabled`));
  await page.saisir('dialog[open] [data-confirmation="motif"]', "Contrôle e2e : retour à la sauvegarde de la veille");
  await page.cliquer('dialog[open] [data-confirmation="confirmer"]');
  await pause(2500); // rechargement de l'application
  await page.attendre(`document.querySelector('app-notifications')?.textContent.includes('Sauvegarde restaurée')`, { delai: 15000 }).then(
    () => verifier("sauvegarde restaurée", true),
    (e) => verifier("sauvegarde restaurée", false, e.message),
  );
  const factures = (await invoquer(page, "lister_documents_vente", { typeDocument: "facture" })).ok ?? [];
  verifier("la vente écartée n'est plus dans les factures", !factures.some((f) => f.numero === ecartee.numero));
  // La base restaurée reprend le journal d'avant la vente écartée, puis scelle la restauration.
  const apresRestauration = (await journal(page)).filter((l) => l.numero > avantRestauration);
  verifier("la restauration est scellée", apresRestauration.some((l) => l.type === "restauration"), apresRestauration.map((l) => l.type).join(", "));

  await page.aller("/conformite");
  await page.attendre(`document.querySelector('[data-conformite="etat"]')`, { delai: 15000 });
  await page.attendre(`document.querySelector('[data-conformite="ecartees"] [data-ecartee=${JSON.stringify(ecartee.numero)}]')`, { delai: 8000 }).then(
    () => verifier("pièce écartée gardée et listée", true),
    (e) => verifier("pièce écartée gardée et listée", false, e.message),
  );
  const v2 = await verifierMaintenant(page);
  verifier("après la restauration : journal intact", v2.intact && v2.erreurs.length === 0, JSON.stringify(v2));
  verifier("la restauration est signalée par un avertissement", v2.avertissements.includes("restauration"), JSON.stringify(v2.avertissements));
  await capture("apres-restauration");

  // Le numéro de la vente écartée n'est jamais réattribué.
  const suivante = await factureEmise(page, client.id, t20, "Vente après la restauration");
  verifier("numéro de la vente écartée non réattribué", suivante.numero !== ecartee.numero && suivante.numero > ecartee.numero, `${ecartee.numero} → ${suivante.numero}`);
  const v3 = await verifierMaintenant(page);
  verifier("journal toujours intact après une nouvelle vente", v3.intact && v3.erreurs.length === 0, JSON.stringify(v3));
}
