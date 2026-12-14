// Faux serveur Gemini pour les tests de bout en bout de Clippy. `run.mjs` le démarre avant
// l'application et passe son adresse par ANVAYA_CLIPPY_API_URL (pris en compte en
// développement seulement). Un scénario prévoit les réponses avec `repondre(gestionnaire)` :
// le gestionnaire reçoit la requête (chemin, corps JSON) et renvoie { statut, corps }.
// Sans réponse prévue, le serveur répond 503 (Gemini indisponible).
import { createServer } from "node:http";

const prevues = [];
/** Requêtes reçues, dans l'ordre : { chemin, corps }. */
export const requetes = [];

export function repondre(gestionnaire) {
  prevues.push(gestionnaire);
}

export function oublier() {
  prevues.length = 0;
  requetes.length = 0;
}

/** Enveloppe Gemini dont le texte est la réponse de Clippy (objet { reponse, plan }). */
export function enveloppe(reponseClippy) {
  return { statut: 200, corps: { candidates: [{ content: { parts: [{ text: JSON.stringify(reponseClippy) }] } }] } };
}

/** Texte de la question et de l'écran observé envoyés par anvaya. */
export function texteEnvoye(requete) {
  return requete.corps?.contents?.at(-1)?.parts?.[0]?.text ?? "";
}

/** Référence (`e12`) de l'élément de l'écran observé qui a ce libellé (et cette balise). */
export function reference(requete, libelle, balise) {
  for (const ligne of texteEnvoye(requete).split("\n")) {
    const m = /^- \[(e\d+)\] <(\w[\w-]*)[^>]*> "([^"]*)"/.exec(ligne);
    if (m && m[3] === libelle && (!balise || m[2] === balise)) return m[1];
  }
  return null;
}

let adresse = null;

export function demarrerGeminiFactice() {
  if (adresse) return Promise.resolve(adresse);
  const serveur = createServer((req, res) => {
    let brut = "";
    req.setEncoding("utf8");
    req.on("data", (morceau) => (brut += morceau));
    req.on("end", () => {
      let corps = null;
      try {
        corps = brut ? JSON.parse(brut) : null;
      } catch {
        corps = null;
      }
      const requete = { chemin: req.url, corps };
      requetes.push(requete);
      const gestionnaire = prevues.shift();
      const { statut, corps: reponse } = gestionnaire ? gestionnaire(requete) : { statut: 503, corps: { error: { message: "aucune réponse prévue" } } };
      res.writeHead(statut, { "Content-Type": "application/json" });
      res.end(JSON.stringify(reponse));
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
