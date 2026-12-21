// Vérifie une archive fiscale d'anvaya sans anvaya, d'après sa seule notice (NOTICE.txt) :
// signature du manifeste, empreinte de chaque fichier, empreinte, signature et chaînage de
// chaque enregistrement du journal scellé. Node.js 18 ou plus, sans dépendance.
//
//   node scripts/verifier-archive.mjs <archive.zip> [--en-ligne]
//
// Avec --en-ligne, les preuves OpenTimestamps (horodatages chez un tiers) sont comparées à la
// racine de Merkle de leur bloc Bitcoin (blockstream.info, sinon mempool.space).
//
// Code de sortie : 0 si l'archive est intacte, 1 sinon (les anomalies sont listées).
import { createHash, createPublicKey, verify } from "node:crypto";
import { readFileSync } from "node:fs";
import { inflateRawSync } from "node:zlib";

/** Entrées d'un fichier ZIP : nom → contenu décompressé. */
function lireZip(octets) {
  let fin = -1;
  for (let i = octets.length - 22; i >= 0; i--) {
    if (octets.readUInt32LE(i) === 0x06054b50) {
      fin = i;
      break;
    }
  }
  if (fin < 0) throw new Error("ce fichier n'est pas une archive ZIP");
  const nombre = octets.readUInt16LE(fin + 10);
  let p = octets.readUInt32LE(fin + 16);
  const entrees = new Map();
  for (let n = 0; n < nombre; n++) {
    if (octets.readUInt32LE(p) !== 0x02014b50) throw new Error("répertoire central illisible");
    const methode = octets.readUInt16LE(p + 10);
    const taille = octets.readUInt32LE(p + 20);
    const longueurNom = octets.readUInt16LE(p + 28);
    const longueurExtra = octets.readUInt16LE(p + 30);
    const longueurCommentaire = octets.readUInt16LE(p + 32);
    const local = octets.readUInt32LE(p + 42);
    const nom = octets.toString("utf8", p + 46, p + 46 + longueurNom);
    const debut = local + 30 + octets.readUInt16LE(local + 26) + octets.readUInt16LE(local + 28);
    const donnees = octets.subarray(debut, debut + taille);
    entrees.set(nom, methode === 8 ? inflateRawSync(donnees) : Buffer.from(donnees));
    p += 46 + longueurNom + longueurExtra + longueurCommentaire;
  }
  return entrees;
}

const sha256 = (o) => createHash("sha256").update(o).digest("hex");

/** JSON canonique : clés triées par ordre des octets UTF-8, sans espace. */
function canonique(v) {
  if (Array.isArray(v)) return `[${v.map(canonique).join(",")}]`;
  if (v !== null && typeof v === "object") {
    const cles = Object.keys(v).sort((a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b)));
    return `{${cles.map((k) => `${JSON.stringify(k)}:${canonique(v[k])}`).join(",")}}`;
  }
  return JSON.stringify(v);
}

/** Signature Ed25519 (hexadécimal) du texte `message` par la clé publique brute `cle` (hexadécimal). */
function signatureValide(cle, message, signature) {
  try {
    const spki = Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), Buffer.from(cle, "hex")]);
    const publique = createPublicKey({ key: spki, format: "der", type: "spki" });
    return verify(null, Buffer.from(message, "utf8"), publique, Buffer.from(signature.trim(), "hex"));
  } catch {
    return false;
  }
}

// --- Horodatages chez des tiers (facultatifs) -------------------------------------------------

/** Élément DER : étiquette, contenu, longueur totale. */
function tlv(o, i = 0) {
  const etiquette = o[i];
  let longueur = o[i + 1];
  let entete = 2;
  if (longueur & 0x80) {
    const n = longueur & 0x7f;
    longueur = 0;
    for (let k = 0; k < n; k++) longueur = longueur * 256 + o[i + 2 + k];
    entete += n;
  }
  return { etiquette, contenu: o.subarray(i + entete, i + entete + longueur), fin: i + entete + longueur };
}

function enfants(o) {
  const liste = [];
  for (let i = 0; i < o.length; ) {
    const t = tlv(o, i);
    liste.push(t);
    i = t.fin;
  }
  return liste;
}

/** Réponse RFC 3161 : statut, empreinte horodatée et date (genTime). */
export function lireTsr(o) {
  const [statut, jeton] = enfants(tlv(o).contenu);
  const code = enfants(statut.contenu)[0].contenu[0];
  if (code > 1 || !jeton) throw new Error("demande refusée par l'autorité");
  const signedData = enfants(enfants(jeton.contenu)[1].contenu)[0];
  const encap = enfants(signedData.contenu)[2];
  const econtent = enfants(enfants(encap.contenu)[1].contenu)[0];
  const tst = enfants(tlv(econtent.contenu).contenu);
  const empreinte = enfants(tst[2].contenu)[1].contenu.toString("hex");
  const g = tst[4].contenu.toString("latin1");
  return { empreinte, date: `${g.slice(0, 4)}-${g.slice(4, 6)}-${g.slice(6, 8)}T${g.slice(8, 10)}:${g.slice(10, 12)}:${g.slice(12, 14)}Z` };
}

const MAGIE_OTS = Buffer.from("004f70656e54696d657374616d7073000050726f6f6600bf89e2e884e89294", "hex");

/** Preuve OpenTimestamps : l'empreinte et les attestations Bitcoin (hauteur, racine attendue). */
export function lireOts(o) {
  let i = 0;
  const octet = () => o[i++];
  const octets = (n) => o.subarray((i += n) - n, i);
  const varuint = () => {
    let v = 0;
    for (let d = 1; ; d *= 128) {
      const b = octet();
      v += (b & 0x7f) * d;
      if (!(b & 0x80)) return v;
    }
  };
  const varbytes = () => octets(varuint());
  if (!octets(MAGIE_OTS.length).equals(MAGIE_OTS) || varuint() !== 1 || octet() !== 0x08) throw new Error("preuve OpenTimestamps illisible");
  const empreinte = Buffer.from(octets(32));
  const bitcoin = [];
  const element = (etiquette, msg) => {
    if (etiquette === 0x00) {
      const t = octets(8).toString("hex");
      const charge = varbytes();
      if (t === "0588960d73d71901") {
        let h = 0;
        for (let k = 0, d = 1; k < charge.length; k++, d *= 128) {
          h += (charge[k] & 0x7f) * d;
          if (!(charge[k] & 0x80)) break;
        }
        bitcoin.push({ hauteur: h, racine: Buffer.from(msg) });
      }
      return;
    }
    let suite;
    if (etiquette === 0x08) suite = createHash("sha256").update(msg).digest();
    else if (etiquette === 0xf0) suite = Buffer.concat([msg, varbytes()]);
    else if (etiquette === 0xf1) suite = Buffer.concat([varbytes(), msg]);
    else if (etiquette === 0xf2) suite = Buffer.from(msg).reverse();
    else if (etiquette === 0xf3) suite = Buffer.from(msg.toString("hex"), "latin1");
    else throw new Error(`opération 0x${etiquette.toString(16)} non prise en charge`);
    preuve(suite);
  };
  const preuve = (msg) => {
    let etiquette = octet();
    while (etiquette === 0xff) {
      element(octet(), msg);
      etiquette = octet();
    }
    element(etiquette, msg);
  };
  preuve(empreinte);
  return { empreinte: empreinte.toString("hex"), bitcoin };
}

/** Racine de Merkle d'un bloc Bitcoin, ordre interne (octets inversés par rapport à l'affichage). */
async function racineDuBloc(hauteur) {
  for (const base of ["https://blockstream.info/api", "https://mempool.space/api"]) {
    try {
      const hash = (await (await fetch(`${base}/block-height/${hauteur}`)).text()).trim();
      const bloc = await (await fetch(`${base}/block/${hash}`)).json();
      return Buffer.from(bloc.merkle_root, "hex").reverse();
    } catch {
      // explorateur suivant
    }
  }
  return null;
}

/** Contrôle les jetons de horodatages.json ; en ligne, les blocs Bitcoin aussi. */
export async function verifierHorodatages(zip, empreintes, { enLigne = false } = {}) {
  const anomalies = [];
  const liste = zip.get("horodatages.json") ? JSON.parse(zip.get("horodatages.json").toString("utf8")) : [];
  for (const h of liste) {
    const o = zip.get(h.fichier);
    if (!o) {
      anomalies.push(`${h.fichier} : manquant`);
      continue;
    }
    try {
      const lu = h.service === "rfc3161" ? lireTsr(o) : lireOts(o);
      if (lu.empreinte !== h.empreinte) anomalies.push(`${h.fichier} : le jeton ne porte pas sur l'empreinte annoncée`);
      else if (empreintes.has(h.numero) && empreintes.get(h.numero) !== h.empreinte) anomalies.push(`enregistrement ${h.numero} : ce n'est plus celui que le tiers a horodaté`);
      if (enLigne && lu.bitcoin) {
        for (const b of lu.bitcoin) {
          const racine = await racineDuBloc(b.hauteur);
          if (racine === null) anomalies.push(`${h.fichier} : bloc ${b.hauteur} non vérifié (pas de connexion)`);
          else if (!racine.equals(b.racine)) anomalies.push(`${h.fichier} : ne correspond pas au bloc Bitcoin ${b.hauteur}`);
        }
      }
    } catch (e) {
      anomalies.push(`${h.fichier} : ${e.message}`);
    }
  }
  return { anomalies, jetons: liste.length };
}

export function verifierArchive(chemin) {
  const anomalies = [];
  const zip = lireZip(readFileSync(chemin));
  const manifesteOctets = zip.get("manifeste.json");
  const signature = zip.get("manifeste.sig");
  if (!manifesteOctets || !signature) return { anomalies: ["manifeste.json ou manifeste.sig manquant"], enregistrements: 0 };
  const manifeste = JSON.parse(manifesteOctets.toString("utf8"));
  if (!signatureValide(manifeste.cle, sha256(manifesteOctets), signature.toString("utf8"))) {
    anomalies.push("manifeste.json : signature invalide");
  }
  for (const f of manifeste.fichiers ?? []) {
    const o = zip.get(f.nom);
    if (!o) anomalies.push(`${f.nom} : manquant`);
    else if (sha256(o) !== f.sha256) anomalies.push(`${f.nom} : empreinte différente`);
  }
  const lignes = (zip.get("journal.jsonl")?.toString("utf8") ?? "").split("\n").filter((l) => l.trim());
  let precedente = manifeste.journal?.premier?.precedente ?? null;
  const empreintes = new Map();
  for (const ligne of lignes) {
    const e = JSON.parse(ligne);
    empreintes.set(e.numero, e.empreinte);
    const { empreinte, signature: sig, ...reste } = e;
    if (sha256(Buffer.from(canonique(reste), "utf8")) !== empreinte) anomalies.push(`enregistrement ${e.numero} : empreinte différente`);
    if (!signatureValide(e.cle, empreinte, sig)) anomalies.push(`enregistrement ${e.numero} : signature invalide`);
    if (precedente !== null && e.precedente !== precedente) anomalies.push(`enregistrement ${e.numero} : ne suit pas le précédent`);
    precedente = empreinte;
  }
  return { anomalies, enregistrements: lignes.length, manifeste, zip, empreintes };
}

if (process.argv[1] && import.meta.url.endsWith(process.argv[1].replaceAll("\\", "/").split("/").pop())) {
  const chemin = process.argv[2];
  if (!chemin) {
    console.error("Usage : node verifier-archive.mjs <archive.zip> [--en-ligne]");
    process.exit(2);
  }
  const r = verifierArchive(chemin);
  if (r.manifeste) console.log(`${r.manifeste.societe?.raisonSociale ?? ""} : du ${r.manifeste.du} au ${r.manifeste.au}`);
  console.log(`${r.enregistrements} enregistrement(s) vérifié(s).`);
  if (r.zip) {
    const h = await verifierHorodatages(r.zip, r.empreintes, { enLigne: process.argv.includes("--en-ligne") });
    if (h.jetons) console.log(`${h.jetons} jeton(s) d'horodatage vérifié(s).`);
    r.anomalies.push(...h.anomalies);
  }
  if (r.anomalies.length) {
    for (const a of r.anomalies) console.log(`ANOMALIE : ${a}`);
    process.exit(1);
  }
  console.log("Archive intacte.");
}
