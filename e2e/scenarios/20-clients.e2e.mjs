// Création des 5 types de client, erreurs de saisie, catégorie d'autoliquidation et doublon de SIRET ;
// champs d'identité selon le pays d'établissement (docs/tiers.md), sans enregistrer : les
// scénarios suivants comptent les clients.
import { pause } from "../cdp.mjs";

/** Ordre des cartes « Type de client » dans le formulaire. */
const TYPES = ["particulier", "entreprise", "collectivite", "association", "copropriete"];

async function ouvrirFormulaire(page) {
  await page.aller("/clients/nouveau");
  await page.attendre(`document.querySelector('#nom, #raisonSociale')`);
}

async function choisirType(page, type) {
  await page.js(`document.querySelectorAll('input[type=radio][formcontrolname=type]')[${TYPES.indexOf(type)}].click()`);
  await pause(200);
}

async function enregistrer(page) {
  await page.cliquerTexte("button[type=submit]", "Enregistrer");
  await pause(1200);
  return {
    chemin: await page.js("location.pathname"),
    erreurs: await page.textes(".champ-erreur, [role=alert]"),
  };
}

export default async function (page, { verifier, capture }) {
  // Particulier : nom obligatoire, puis création
  await ouvrirFormulaire(page);
  let r = await enregistrer(page);
  if (!r.erreurs.includes("Ce champ est obligatoire.")) {
    // Premier formulaire après le démarrage : le clic a pu précéder la fin du rendu ; on attend
    // le message, puis on réessaie une fois.
    await page.attendre(`[...document.querySelectorAll('.champ-erreur')].some(e => e.textContent.includes('Ce champ est obligatoire.'))`, { delai: 3000 }).catch(() => {});
    r = { chemin: await page.js("location.pathname"), erreurs: await page.textes(".champ-erreur, [role=alert]") };
    if (!r.erreurs.includes("Ce champ est obligatoire.")) r = await enregistrer(page);
  }
  verifier("nom obligatoire signalé", r.chemin === "/clients/nouveau" && r.erreurs.includes("Ce champ est obligatoire."), r.erreurs.join(" | ") || r.chemin);
  await page.saisir("#civilite", "M. et Mme");
  await page.saisir("#nom", "Dupont");
  await page.saisir("#email", "Famille.Dupont@Exemple.fr");
  await page.saisir("#mobile", "06 12 45 78 90");
  await page.saisir("#codePostal", "690 07");
  await page.saisir("#ville", "Lyon");
  r = await enregistrer(page);
  verifier("particulier créé", r.chemin === "/clients", r.erreurs.join(" | "));

  // Entreprise : TVA déduite du SIRET, deux contacts, autoliquidation
  await ouvrirFormulaire(page);
  await choisirType(page, "entreprise");
  await page.saisir("#raisonSociale", "Hôtel du Lac");
  await page.saisir("#formeJuridique", "SAS");
  await page.saisir("#siret", "732 829 320 00074");
  await pause(200);
  verifier("TVA proposée depuis le SIRET", (await page.texte("#tvaIntracom ~ .champ-aide button")) === "utiliser FR44732829320");
  await page.cliquer("#tvaIntracom ~ .champ-aide button");
  await page.saisir("#ct-prenom-0", "Luc");
  await page.saisir("#ct-nom-0", "Martin");
  await page.cliquerTexte("button", "Ajouter un contact");
  await pause(200);
  await page.saisir("#ct-prenom-1", "Nathalie");
  await page.saisir("#ct-nom-1", "Roux");
  await page.js(`document.querySelectorAll('input[name=contactPrincipal]')[1].click()`);
  await page.choisir("#categorieComptableId", "Sous-traitance BTP");
  await pause(200);
  const tva = await page.js(`(() => { const s = document.querySelector('#tauxTvaId'); return { desactive: s.disabled, texte: s.selectedOptions[0]?.textContent.trim() }; })()`);
  verifier("sous-traitance → TVA autoliquidée imposée", tva.desactive && tva.texte.startsWith("Autoliquidation"), JSON.stringify(tva));
  r = await enregistrer(page);
  verifier("entreprise créée", r.chemin === "/clients", r.erreurs.join(" | "));

  // Collectivité : SIRET invalide puis corrigé
  await ouvrirFormulaire(page);
  await choisirType(page, "collectivite");
  await page.saisir("#raisonSociale", "Mairie de Saint-Genis-Laval");
  await page.saisir("#siret", "73282932000075");
  r = await enregistrer(page);
  verifier("SIRET invalide signalé", r.erreurs.some((e) => e.includes("clé de contrôle")), r.erreurs.join(" | "));
  await page.saisir("#siret", "44306184100047");
  await page.saisir("#ct-nom-0", "Service technique");
  r = await enregistrer(page);
  verifier("collectivité créée", r.chemin === "/clients", r.erreurs.join(" | "));

  // Association : RNA invalide puis corrigé
  await ouvrirFormulaire(page);
  await choisirType(page, "association");
  await page.saisir("#raisonSociale", "Club de voile du Lac");
  await page.saisir("#rna", "751234567");
  r = await enregistrer(page);
  verifier("RNA invalide signalé", r.erreurs.some((e) => e.includes("RNA")), r.erreurs.join(" | "));
  await page.saisir("#rna", "w751234567");
  r = await enregistrer(page);
  verifier("association créée", r.chemin === "/clients", r.erreurs.join(" | "));

  // Copropriété
  await ouvrirFormulaire(page);
  await choisirType(page, "copropriete");
  await page.saisir("#raisonSociale", "Résidence Les Tilleuls");
  await page.saisir("#syndic", "Cabinet Durand Immobilier");
  await page.saisir("#ct-nom-0", "Leroy");
  r = await enregistrer(page);
  verifier("copropriété créée", r.chemin === "/clients", r.erreurs.join(" | "));

  // Doublon de SIRET refusé par la base, erreur placée sous le champ
  await ouvrirFormulaire(page);
  await choisirType(page, "entreprise");
  await page.saisir("#raisonSociale", "Autre société");
  await page.saisir("#siret", "73282932000074");
  r = await enregistrer(page);
  verifier(
    "SIRET en double refusé",
    r.chemin === "/clients/nouveau" && r.erreurs.some((e) => e.includes("« Hôtel du Lac »")),
    r.erreurs.join(" | "),
  );
  await capture("doublon");

  // Entreprise roumaine : pays choisi par recherche, CUI à la place du SIRET, forme en texte libre.
  await ouvrirFormulaire(page);
  await choisirType(page, "entreprise");
  verifier("pays d'établissement : la France par défaut", (await page.js(`document.querySelector('#pays').value`)) === "France");
  await page.saisir("#pays", "roum");
  await pause(200);
  const roumaine = await page.js(`(() => {
    const id = document.querySelector('#identifiantEntreprise');
    return {
      pays: document.querySelector('#pays').value,
      siret: !!document.querySelector('#siret'),
      identifiant: !!id,
      aide: id?.closest('app-champ')?.querySelector('.champ-aide')?.textContent.trim() ?? null,
      forme: document.querySelector('#formeJuridique')?.tagName,
      adresse: document.querySelector('[data-pays-adresse]')?.textContent.trim(),
    };
  })()`);
  verifier(
    "Roumanie : CUI à la place du SIRET, forme en texte libre",
    roumaine.pays === "Roumanie" && !roumaine.siret && roumaine.identifiant && roumaine.aide?.includes("CUI") && roumaine.forme === "INPUT" && roumaine.adresse === "Roumanie",
    JSON.stringify(roumaine),
  );
  await page.saisir("#raisonSociale", "Exemple Tehnic SRL");
  await page.saisir("#formeJuridique", "SRL");
  await page.saisir("#identifiantEntreprise", "J40/1234/2020");
  await page.saisir("#tvaIntracom", "BE0123456749");
  await pause(200);
  verifier("TVA d'un autre pays signalée", (await page.texte("#tvaIntracom ~ .champ-aide"))?.includes("(BE)"));
  await capture("client-roumain");
  // Retour en France : le SIRET revient, la forme se choisit dans la liste.
  await page.saisir("#pays", "France");
  await pause(200);
  verifier(
    "France : SIRET et liste des formes",
    await page.js(`!!document.querySelector('#siret') && !document.querySelector('#identifiantEntreprise') && document.querySelector('#formeJuridique').tagName === 'SELECT'`),
  );
}
