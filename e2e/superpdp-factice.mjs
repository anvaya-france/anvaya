// Fausse plateforme Super PDP pour les tests de bout en bout de la facture électronique (phase 12).
// `run.mjs` la démarre avant l'application et passe son adresse par ANVAYA_SUPERPDP_API_URL (pris
// en compte en développement seulement) : rien ne part vers la vraie plateforme pendant les tests.
// Elle garde les factures déposées et leurs événements ; un scénario ajoute des statuts (acceptée,
// refusée…) avec `ajouterEvenement` et lit les requêtes reçues dans `requetes`. Elle sert aussi
// des factures reçues des fournisseurs (7E) : `ajouterFactureRecue`, leurs fichiers, et garde les
// statuts que l'acheteur y répond.
import { createServer } from "node:http";

/** SIREN de l'entreprise des tests (assistant de démarrage : SIRET 732 829 320 00074). */
export const SIREN = "732829320";

/** Requêtes reçues, dans l'ordre : { methode, chemin, recherche, corps } (JSON lu, ou taille du fichier). */
export const requetes = [];
const factures = [];
const evenements = [];
/** Factures reçues des fournisseurs : { id, en_invoice, original, typeOriginal, lisible }. */
const facturesRecues = [];
let prochaineFacture = 4100;
let prochaineRecue = 6100;
let prochainEvenement = 1;
let prochaineDeclaration = 900;

const maintenant = () => new Date().toISOString().replace(/\.\d+Z$/, "Z");

/** Ajoute un statut à une facture déposée ; `motif` : raison d'un refus ou d'un rejet. */
export function ajouterEvenement(invoiceId, code, texte = code, motif = null) {
  const e = {
    id: prochainEvenement++,
    invoice_id: invoiceId,
    status_code: code,
    status_text: texte,
    created_at: maintenant(),
    details: motif ? [{ reason: motif, notes: [{ text: motif }] }] : [],
  };
  evenements.push(e);
  return e;
}

/** Un vrai PDF d'une page portant `texte` (ASCII), que la visionneuse de WebView2 affiche. */
function pdfMinimal(texte) {
  const flux = `BT /F1 14 Tf 72 770 Td (${texte.replace(/[()\\]/g, "")}) Tj ET`;
  const objets = [
    "<< /Type /Catalog /Pages 2 0 R >>",
    "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>",
    `<< /Length ${flux.length} >>\nstream\n${flux}\nendstream`,
    "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
  ];
  let pdf = "%PDF-1.4\n";
  const positions = objets.map((o, i) => {
    const position = pdf.length;
    pdf += `${i + 1} 0 obj\n${o}\nendobj\n`;
    return position;
  });
  const xref = pdf.length;
  pdf += `xref\n0 ${objets.length + 1}\n0000000000 65535 f \n${positions.map((p) => `${String(p).padStart(10, "0")} 00000 n \n`).join("")}`;
  return `${pdf}trailer\n<< /Size ${objets.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
}

/** Libellés des statuts que l'acheteur envoie (`POST /v1.beta/invoice_events`). */
const TEXTES_STATUT = { "fr:205": "Approuvée", "fr:206": "Approuvée partiellement", "fr:207": "En litige", "fr:210": "Refusée", "fr:211": "Paiement transmis", "fr:212": "Encaissée" };

/**
 * Une facture qu'un fournisseur adresse à l'entreprise (`en_invoice` : modèle EN 16931 de Super
 * PDP), déposée et mise à disposition ; `original` : son fichier (CII par défaut, ou un PDF
 * Factur-X). Rend son identifiant.
 */
export function ajouterFactureRecue(enInvoice, { original = null, pdf = false } = {}) {
  const id = prochaineRecue++;
  const xml = `<?xml version="1.0" encoding="UTF-8"?>\n<rsm:CrossIndustryInvoice xmlns:rsm="urn:un:unece:uncefact:data:standard:CrossIndustryInvoice:100"><!-- ${enInvoice.number} --></rsm:CrossIndustryInvoice>`;
  facturesRecues.push({
    id,
    en_invoice: enInvoice,
    original: original ?? (pdf ? pdfMinimal(`Facture ${enInvoice.number} (Factur-X)`) : xml),
    typeOriginal: pdf ? "application/pdf" : "application/xml",
    lisible: pdfMinimal(`Facture ${enInvoice.number} - rendu lisible`),
  });
  ajouterEvenement(id, "fr:200", "Déposée");
  ajouterEvenement(id, "fr:203", "Mise à disposition");
  return id;
}

/** Factures déposées, dans l'ordre : { id, externalId } (`anvaya-<document>-<numéro>`). */
export const facturesDeposees = () => [...factures];

/** Requêtes reçues sur ce chemin. */
export const recues = (methode, chemin) => requetes.filter((r) => r.methode === methode && r.chemin === chemin);

function repondre(methode, chemin, params, corps) {
  if (methode === "POST" && chemin === "/oauth2/token") return [200, { access_token: "jeton-factice", token_type: "Bearer", expires_in: 3600 }];
  if (methode === "GET" && chemin === "/v1.beta/companies/me") {
    return [200, { id: 1, env: "sandbox", formal_name: "Atelier du Chêne", trade_name: "Atelier du Chêne", number: SIREN, number_scheme: "siren", country: "FR" }];
  }
  if (methode === "PATCH" && chemin === "/v1.beta/companies") return [200, { id: 1, env: "sandbox", vat_regime: corps?.vat_regime, has_vat_on_debits: corps?.has_vat_on_debits }];
  if (methode === "GET" && chemin === "/v1.beta/french_directory/entries") {
    const numero = params.get("number");
    return [200, { data: [{ identifier: `0225:${numero}`, is_active: true, company: { formal_name: `Entreprise ${numero}`, post_code: "69001", city: "Lyon" } }] }];
  }
  if (methode === "POST" && chemin === "/v1.beta/validation_reports") {
    return [200, { data: [{ is_valid: true, format: "factur-x", conformance_level: "EN16931", duration: 5, subreports: [] }] }];
  }
  if (methode === "POST" && chemin === "/v1.beta/invoices") {
    const id = prochaineFacture++;
    factures.push({ id, externalId: params.get("external_id") });
    const deposee = [ajouterEvenement(id, "api:uploaded", "Uploaded"), ajouterEvenement(id, "fr:200", "Déposée")];
    return [200, { id, external_id: params.get("external_id"), processing_rule: "B2B", events: deposee }];
  }
  if (methode === "GET" && chemin === "/v1.beta/invoice_events") {
    const facture = params.get("invoice_id");
    const apres = Number(params.get("starting_after_id") ?? 0);
    return [200, { data: evenements.filter((e) => e.id > apres && (!facture || e.invoice_id === Number(facture))), has_after: false }];
  }
  if (methode === "GET" && chemin === "/v1.beta/invoices" && params.get("direction") === "in") {
    const apres = Number(params.get("starting_after_id") ?? 0);
    const data = facturesRecues
      .filter((f) => f.id > apres)
      .map((f) => ({ id: f.id, direction: "in", processing_rule: "B2B", en_invoice: f.en_invoice, events: evenements.filter((e) => e.invoice_id === f.id) }));
    return [200, { data, has_after: false }];
  }
  const fichier = /^\/v1\.beta\/invoices\/(\d+)$/.exec(chemin);
  if (methode === "GET" && fichier) {
    const f = facturesRecues.find((x) => x.id === Number(fichier[1]));
    if (!f) return [404, { error: "facture inconnue" }];
    return params.get("format") === "factur-x" ? [200, f.lisible, "application/pdf"] : [200, f.original, f.typeOriginal];
  }
  if (methode === "POST" && chemin === "/v1.beta/invoice_events") {
    const e = ajouterEvenement(corps?.invoice_id, corps?.status_code, TEXTES_STATUT[corps?.status_code] ?? corps?.status_code);
    e.details = corps?.details ?? [];
    return [200, e];
  }
  if (methode === "POST" && /^\/v1\.beta\/(b2c_transactions|b2c_payments|b2bint_invoices|b2bint_payments)$/.test(chemin)) {
    return [200, { data: (corps?.data ?? []).map((d) => ({ ...d, id: prochaineDeclaration++ })) }];
  }
  if (methode === "GET" && chemin === "/v1.beta/ereportings/preview") {
    return [200, `<?xml version="1.0" encoding="UTF-8"?>\n<Report kind="${params.get("kind")}" date="${params.get("date")}"/>`, "application/xml"];
  }
  return [404, { error: `${methode} ${chemin} inconnu de la fausse plateforme` }];
}

let adresse = null;

export function demarrerSuperPdpFactice() {
  if (adresse) return Promise.resolve(adresse);
  const serveur = createServer((req, res) => {
    const morceaux = [];
    req.on("data", (m) => morceaux.push(m));
    req.on("end", () => {
      const brut = Buffer.concat(morceaux);
      const url = new URL(req.url, "http://localhost");
      let corps = null;
      if ((req.headers["content-type"] ?? "").includes("json")) {
        try {
          corps = JSON.parse(brut.toString("utf8"));
        } catch {
          corps = null;
        }
      } else if (brut.length) {
        corps = { taille: brut.length };
      }
      requetes.push({ methode: req.method, chemin: url.pathname, recherche: url.search, corps });
      const [statut, reponse, type = "application/json"] = repondre(req.method, url.pathname, url.searchParams, corps);
      res.writeHead(statut, { "Content-Type": type });
      res.end(typeof reponse === "string" ? reponse : JSON.stringify(reponse));
    });
  });
  serveur.unref();
  return new Promise((ok) =>
    serveur.listen(0, "127.0.0.1", () => {
      adresse = `http://127.0.0.1:${serveur.address().port}`;
      ok(adresse);
    }),
  );
}
