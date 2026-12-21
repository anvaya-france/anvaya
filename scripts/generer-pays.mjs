#!/usr/bin/env node
// Génère la liste des pays proposés dans les fiches clients et fournisseurs (docs/tiers.md) :
// - src-tauri/src/commun/pays_noms.rs : code ISO 3166-1 alpha-2 et nom en français, anglais
//   (Royaume-Uni) et espagnol (Espagne), pour l'impression et la reconnaissance des noms saisis ;
// - src/app/core/pays/codes.ts : les codes seuls (l'interface nomme les pays par Intl.DisplayNames).
//
// Les noms viennent des données Unicode CLDR embarquées dans Node : aucune traduction à faire.
// Relancer après une mise à jour de Node qui change ces données : node scripts/generer-pays.mjs

import { writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const racine = join(dirname(fileURLToPath(import.meta.url)), "..");

// ISO 3166-1 alpha-2, plus XK (Kosovo, code utilisé par l'Union européenne).
const ISO = `
AD AE AF AG AI AL AM AO AQ AR AS AT AU AW AX AZ BA BB BD BE BF BG BH BI BJ BL BM BN BO BQ BR BS BT BV BW BY BZ
CA CC CD CF CG CH CI CK CL CM CN CO CR CU CV CW CX CY CZ DE DJ DK DM DO DZ EC EE EG EH ER ES ET FI FJ FK FM FO FR
GA GB GD GE GF GG GH GI GL GM GN GP GQ GR GS GT GU GW GY HK HM HN HR HT HU ID IE IL IM IN IO IQ IR IS IT JE JM JO JP
KE KG KH KI KM KN KP KR KW KY KZ LA LB LC LI LK LR LS LT LU LV LY MA MC MD ME MF MG MH MK ML MM MN MO MP MQ MR MS
MT MU MV MW MX MY MZ NA NC NE NF NG NI NL NO NP NR NU NZ OM PA PE PF PG PH PK PL PM PN PR PS PT PW PY QA RE RO RS
RU RW SA SB SC SD SE SG SH SI SJ SK SL SM SN SO SR SS ST SV SX SY SZ TC TD TF TG TH TJ TK TL TM TN TO TR TT TV TW
TZ UA UG UM US UY UZ VA VC VE VG VI VN VU WF WS XK YE YT ZA ZM ZW`
  .trim()
  .split(/\s+/);

// Territoires sans habitants permanents : jamais l'adresse d'une entreprise.
const INHABITES = new Set(["AQ", "BV", "GS", "HM", "TF", "UM"]);
// Outre-mer français : on choisit « France », le territoire se lit dans la ville (docs/tiers.md).
const OUTRE_MER = new Set(["BL", "GF", "GP", "MF", "MQ", "NC", "PF", "PM", "RE", "WF", "YT"]);

const codes = ISO.filter((c) => !INHABITES.has(c) && !OUTRE_MER.has(c));
const noms = (langue) => {
  const d = new Intl.DisplayNames([langue], { type: "region", fallback: "none" });
  return (code) => {
    const nom = d.of(code);
    if (!nom) throw new Error(`Pas de nom ${langue} pour ${code}`);
    return nom;
  };
};
const [fr, en, es] = [noms("fr"), noms("en-GB"), noms("es-ES")];
const chaine = (t) => JSON.stringify(t);

const rust = [
  "//! Généré par scripts/generer-pays.mjs (données Unicode CLDR) : ne pas modifier à la main.",
  "//! Code ISO 3166-1 alpha-2, nom en français, en anglais (Royaume-Uni) et en espagnol (Espagne).",
  "",
  "pub(super) const NOMS: &[(&str, &str, &str, &str)] = &[",
  ...codes.map((c) => `    (${chaine(c)}, ${chaine(fr(c))}, ${chaine(en(c))}, ${chaine(es(c))}), // i18n-ignorer : noms CLDR`),
  "];",
  "",
].join("\n");

const ts = [
  "// Généré par scripts/generer-pays.mjs : ne pas modifier à la main.",
  "// Codes ISO 3166-1 alpha-2 proposés ; les noms viennent d'Intl.DisplayNames (données CLDR).",
  "",
  "export const CODES_PAYS: readonly string[] = [",
  ...Array.from({ length: Math.ceil(codes.length / 16) }, (_, i) => "  " + codes.slice(i * 16, i * 16 + 16).map(chaine).join(", ") + ","),
  "];",
  "",
].join("\n");

writeFileSync(join(racine, "src-tauri/src/commun/pays_noms.rs"), rust);
writeFileSync(join(racine, "src/app/core/pays/codes.ts"), ts);
console.log(`${codes.length} pays écrits.`);
