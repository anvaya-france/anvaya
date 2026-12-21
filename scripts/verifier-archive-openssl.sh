#!/usr/bin/env bash
# Vérification d'une archive fiscale anvaya sans anvaya, en suivant sa notice (NOTICE.txt) : toute
# la cryptographie par OpenSSL 3 (SHA-256, Ed25519) ; Python 3 lit seulement le JSON et écrit le
# texte canonique d'un enregistrement. Outils : bash, unzip, xxd, openssl, python.
# Usage : bash scripts/verifier-archive-openssl.sh archive-fiscale-….zip
# Voir aussi scripts/verifier-archive.mjs (Node.js, sans dépendance), qui fait les mêmes contrôles.
set -u
ZIP="$1"
T=$(mktemp -d)
unzip -q "$ZIP" -d "$T/a" || { echo "ÉCHEC : archive illisible"; exit 1; }
cd "$T"
erreurs=0
ok() { echo "  OK      $1"; }
ko() { echo "  ÉCHEC   $1"; erreurs=$((erreurs + 1)); }
cle_pem() { # clé publique Ed25519 brute (hex) -> PEM, préfixe SubjectPublicKeyInfo de la notice
  printf '302a300506032b6570032100%s' "$1" | xxd -r -p > "$2.der"
  openssl pkey -pubin -inform DER -in "$2.der" -out "$2.pem" 2>/dev/null
}
champ() { python -I -c "import json,sys; d=json.load(open(sys.argv[1],encoding='utf-8')); print(eval(sys.argv[2]))" "$@" | tr -d '\r'; }

echo "1. Signature du manifeste"
CLE=$(champ a/manifeste.json "d['cle']")
cle_pem "$CLE" cle
printf '%s' "$(openssl dgst -sha256 -r a/manifeste.json | cut -c1-64)" > empreinte-manifeste.txt
xxd -r -p a/manifeste.sig > manifeste.bin
if openssl pkeyutl -verify -pubin -inkey cle.pem -rawin -in empreinte-manifeste.txt -sigfile manifeste.bin >/dev/null 2>&1; then
  ok "manifeste.json signé par la clé $CLE"
else
  ko "signature du manifeste"
fi

echo "2. Empreintes des fichiers listés dans le manifeste"
champ a/manifeste.json "'\n'.join(f['nom']+' '+f['sha256'] for f in d['fichiers'])" | while read -r nom attendu; do
  calcule=$(openssl dgst -sha256 -r "a/$nom" | cut -c1-64)
  if [ "$calcule" = "$attendu" ]; then echo "  OK      $nom"; else echo "  ÉCHEC   $nom ($calcule ≠ $attendu)"; echo x >> fichiers-ko; fi
done
[ -f fichiers-ko ] && erreurs=$((erreurs + $(wc -l < fichiers-ko)))

echo "3. Journal scellé : empreinte, signature et chaînage de chaque enregistrement"
PRECEDENTE=$(champ a/manifeste.json "d['journal']['premier']['precedente']")
n=0
while IFS= read -r ligne; do
  n=$((n + 1))
  printf '%s' "$ligne" > enr.json
  # Texte canonique de la notice : sans « empreinte » ni « signature », clés triées, sans espace.
  python -I -c "import json,sys; d=json.load(open('enr.json',encoding='utf-8')); [d.pop(k) for k in ('empreinte','signature')]; open('canon.txt','w',encoding='utf-8',newline='').write(json.dumps(d,sort_keys=True,separators=(',',':'),ensure_ascii=False))"
  NUM=$(champ enr.json "d['numero']"); EMP=$(champ enr.json "d['empreinte']"); SIG=$(champ enr.json "d['signature']")
  CLE_E=$(champ enr.json "d['cle']"); PREC=$(champ enr.json "d['precedente']")
  calcule=$(openssl dgst -sha256 -r canon.txt | cut -c1-64)
  # Un enregistrement faux n'entraîne pas les suivants : leur chaînage se lit sur l'empreinte notée.
  [ "$calcule" = "$EMP" ] || { ko "enregistrement $NUM : empreinte recalculée différente"; PRECEDENTE="$EMP"; continue; }
  cle_pem "$CLE_E" cle-e
  printf '%s' "$EMP" > emp.txt
  printf '%s' "$SIG" | xxd -r -p > sig.bin
  openssl pkeyutl -verify -pubin -inkey cle-e.pem -rawin -in emp.txt -sigfile sig.bin >/dev/null 2>&1 || { ko "enregistrement $NUM : signature invalide"; PRECEDENTE="$EMP"; continue; }
  [ "$PREC" = "$PRECEDENTE" ] || { ko "enregistrement $NUM : chaînage rompu"; PRECEDENTE="$EMP"; continue; }
  ok "enregistrement $NUM ($(champ enr.json "d['type']")) : empreinte, signature, chaînage"
  PRECEDENTE="$EMP"
done < a/journal.jsonl

echo
if [ "$erreurs" -eq 0 ]; then echo "ARCHIVE INTACTE ($n enregistrements)"; else echo "ARCHIVE ALTÉRÉE : $erreurs anomalie(s)"; fi
rm -rf "$T"
