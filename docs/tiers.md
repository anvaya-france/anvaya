# Clients et fournisseurs : pays d'établissement et identité

Code : `src-tauri/src/tiers/identite.rs` (règle commune), `src-tauri/src/commun/pays.rs` (pays),
`src-tauri/src/clients/validation.rs`, `src-tauri/src/fournisseurs/validation.rs` ; écran :
`src/app/shared/ui/choix-pays.ts`, `src/app/core/pays/pays.ts`, `src/app/shared/tiers/identite-pays.ts`,
formulaires client et fournisseur.

## Pays d'établissement

Chaque client et chaque fournisseur a un **pays d'établissement**, obligatoire, en tête de la
section « Identité » de sa fiche. Il s'enregistre par son code ISO 3166-1 alpha-2 (`FR`, `RO`,
`DE`) dans `clients.pays` et `fournisseurs.pays` (migration 0053).

- **Choix** : un champ de recherche à sélection unique (`app-choix-pays`, combobox ARIA), parmi
  233 pays. On tape une partie du nom, dans la langue de l'interface ou en français, ou le code :
  « roum », « Romania », « ro ». Flèches et Entrée, ou un clic ; Échap rend le pays choisi ; un nom
  tapé en entier est retenu en quittant le champ. Ordre : la France, puis les pays proches (Union
  européenne, Islande, Liechtenstein, Norvège, Suisse, Royaume-Uni), puis les autres.
- **Noms** : données Unicode CLDR, jamais traduites à la main. À l'écran, `Intl.DisplayNames` ;
  côté Rust (impression, reconnaissance des noms saisis), `src-tauri/src/commun/pays_noms.rs`, généré
  par `node scripts/generer-pays.mjs`, qui écrit aussi la liste des codes du front
  (`src/app/core/pays/codes.ts`).
- **Hors liste** : les terres inhabitées (AQ, BV, GS, HM, TF, UM) et l'**outre-mer français**
  (Guadeloupe, Martinique, Guyane, La Réunion, Mayotte, Saint-Pierre-et-Miquelon, Saint-Barthélemy,
  Saint-Martin, Wallis-et-Futuna, Nouvelle-Calédonie, Polynésie française) : on choisit « France »
  et le territoire se lit dans la ville. Limite connue : une entreprise de Nouvelle-Calédonie ou de
  Polynésie (RIDET, numéro TAHITI) est alors traitée comme française.
- **Adresses** : l'adresse principale est toujours dans le pays d'établissement (le formulaire le
  rappelle, le serveur l'impose). Les autres adresses (facturation, livraison, enlèvement) ont leur
  propre pays, obligatoire, celui du tiers par défaut. Le pays d'une adresse est imprimé hors de
  France seulement, nommé dans la langue du document.
- **Absent** (appel qui ne l'envoie pas) : le pays de l'adresse principale, sinon la France.

## Champs d'identité selon le pays

| | France | Autre pays |
|---|---|---|
| Forme juridique (entreprise, collectivité) | liste française (SARL, SAS…, types de collectivité) | texte libre (SRL, GmbH, S.L.) |
| Identifiant | SIRET (14 chiffres, clé contrôlée) | **N° d'identification de l'entreprise** (texte libre, 40 caractères : lettres, chiffres, espaces, `/ - . _`) |
| N° RNA (association), immatriculation (copropriété), code service Chorus Pro (collectivité) | oui | non (registres français) |
| N° de TVA | clé contrôlée, rapprochée du SIRET | format contrôlé (2 lettres de pays puis 2 à 13 caractères) |

- Le serveur efface ce qui ne s'applique pas au pays : un SIRET envoyé pour une société roumaine
  n'est pas gardé. Changer le pays d'une fiche enregistrée qui perdrait ainsi des données demande
  confirmation (comme un changement de type de client).
- **Aide de l'identifiant** : pour les pays de l'Union, de l'EEE, la Suisse et le Royaume-Uni, le
  nom local du registre et un exemple (`IDENTIFIANTS_NATIONAUX`) : Roumanie : CUI ; Belgique :
  KBO / BCE ; Allemagne : Handelsregisternummer (HRB) ; Suisse : UID / IDE… Ailleurs, une aide
  générique. Aucune clé de contrôle n'est vérifiée pour ces numéros.
- **N° de TVA d'un autre pays** : pour un tiers de l'Union, un numéro dont le préfixe n'est pas
  celui du pays (la Grèce : `EL`) est signalé sous le champ, sans bloquer.

## Sur les documents

- **Figés à la création ou à la mise à jour d'un document** : `documents_vente.client_pays` et
  `client_identifiant`, `documents_achat.fournisseur_identifiant` (le pays du fournisseur était déjà
  figé dans `fournisseur_pays`, désormais par son code). Les documents émis avant la migration
  gardent ces colonnes vides.
- **Mentions de la facture** (en-tête, dans la langue du document, figées et scellées avec les
  autres mentions) :
  - « SIREN du client : … » pour un client français qui a un SIRET ;
  - « N° d'identification du client : … » pour un client étranger qui en a un ;
  - « N° de TVA du client : … » dès que le client en a un : obligatoire pour une prestation
    autoliquidée ou une livraison intracommunautaire (art. 242 nonies A de l'annexe II du CGI).
- **Avertissements d'une facture en brouillon** :
  - « SIRET du client non renseigné » seulement pour un client français (plus pour un client
    étranger) ;
  - « N° de TVA du client non renseigné » si la catégorie comptable est « Union européenne » (K)
    ou une autoliquidation (AE).
- **SIRET obligatoire à l'émission** : une facture ou un avoir à une entreprise ou un organisme
  public français (circuit `b2b`, `b2g`) n'est pas émis sans le SIREN du client (mention
  obligatoire depuis le 1er septembre 2026, et adresse de la facture sur la plateforme). La fiche
  client, elle, s'enregistre sans SIRET : un prospect reçoit un devis avant qu'on le connaisse.
- **Circuit de la facture électronique** ([facture-electronique.md](facture-electronique.md)) :
  le pays de l'adresse de facturation figée, sinon le pays d'établissement figé. Un client étranger
  sans adresse n'est donc plus classé en France.
- **Factur-X** ([facturx.md](facturx.md)) : pour un acheteur étranger, BT-47 porte le numéro
  d'identification sans schéma (BT-47-1 est facultatif) ; le SIREN (schéma 0002) reste réservé aux
  acheteurs français. L'e-reporting international le reprend (`company_id`).
- **Conformité** ([conformite.md](conformite.md)) : la pièce scellée d'une facture reçoit
  `clientPays` et `clientIdentifiant` quand ils sont renseignés ; une facture scellée avant la
  migration garde exactement son contenu.

## Migration 0053

- Les pays des adresses passent en codes : `anvaya_pays_iso(texte)`, fonction SQL déclarée par
  `db::migrer` (c'est `commun::pays::code_iso` : codes, noms en français, anglais et espagnol,
  synonymes comme « Angleterre » ou « USA »). Un nom non reconnu reste tel quel ; la fiche le
  signale (« Pays non reconnu : « … ». Choisissez-le dans la liste. »).
- `clients.pays` et `fournisseurs.pays` reprennent le pays de l'adresse principale, sinon `FR`.
- Les documents ne sont pas réécrits : `code_iso` lit indifféremment les noms et les codes.

## Tests

- Rust : `commun::pays`, `tiers::identite`, `tiers::adresses`, `clients::validation`
  (`identite_selon_le_pays`), `db::tests::pays_des_tiers_en_codes`, et les tests de mentions,
  Factur-X et circuit d'un client étranger.
- Front : `core/pays/pays.spec.ts`, `shared/ui/choix-pays.spec.ts`, `shared/tiers/historique-audit.spec.ts`
  (champs et pertes selon le pays).
- e2e : `20-clients` (une SRL roumaine), `22-fournisseurs` (un fournisseur allemand).

## Ce qui n'est pas fait

- Contrôle des numéros de TVA par VIES (en ligne).
- Clés de contrôle des identifiants étrangers (CUI, BCE…).
- La fiche de la société reste française : la loi anti-fraude et la facture électronique visent
  une entreprise établie en France.
