# Catalogue calculation rules

These rules give the cost, sale price and margin of every catalogue item, including ouvrages (composite items made of materials and labour, priced per unit).

There are two implementations:
- **Rust (reference):** [`src-tauri/src/catalogue/calcul.rs`](../src-tauri/src/catalogue/calcul.rs), used by [`evaluation.rs`](../src-tauri/src/catalogue/evaluation.rs) for every list, detail page and price proposal.
- **TypeScript (display):** [`src/app/core/catalogue/calcul-catalogue.ts`](../src/app/core/catalogue/calcul-catalogue.ts). It shows the composition totals live while the user types.

Both run the cases from [`fixtures/catalogue/cas.json`](../fixtures/catalogue/cas.json), through `cargo test` and `npm test`. Any change to the rules goes in this order:
1. update this page;
2. add a case to the fixtures;
3. update both implementations.

## Structure (Catalogue v2, migration 0012)

Since schema v12 the catalogue follows the merged schema `openbd_fusion.dbml` (roadmap: `plan.md`, « Catalogue v2 », steps C1–C7). Step C1 only changed the structure; prices and screens behave as before.

- **Catalogues.**
  - There is exactly one own catalogue, « Mes articles » (code `MES_ARTICLES`). Every family and item created in the app belongs to it.
  - Supplier catalogues (imported, read-only) since step C5a: see « Supplier catalogues » below.
- **Codes are unique per catalogue**, ignoring case.
  - The same code may exist in a supplier catalogue.
  - Every lookup by code goes through the catalogue (`catalogue::catalogue_propre`).
- **Family codes.**
  - Families existing before the update got `FAM` + their id (e.g. `FAM12`). They can be edited in Bibliothèque › Référentiel › Familles d'articles.
  - A new family left without a code gets one built from its name: uppercase, no accents, `_` between words, 20 characters at most, then `_2`, `_3`… if taken. Example: « Main d'œuvre » → `MAIN_D_OEUVRE`.
- **Status** replaces the archive flag: `brouillon`, `actif` or `archive`.
  - Only an active item is offered on document lines and in compositions.
  - Drafts are not offered in the screens yet.
- **Type and price mode.**
  - `type` is `compose` for an item with components (every ouvrage), otherwise `simple`.
  - The « sum of components » mode is stored as `prix_compose = somme_composants` with an empty `mode_prix`. Fixed and coefficient modes are stored in `mode_prix`, with `prix_compose = propre`.
  - The screens still see the three modes (`catalogue::mode_prix_sql`, `ModePrix::colonnes`).
  - A composed item has no purchase price: its cost is the sum of its components.
- **New tables, empty until their step:**

| Step | Tables |
|---|---|
| C3 pricing | `baremes`, `articles_baremes`, `grilles_prix`, `grilles_prix_lignes`, `grilles_prix_conditions` (in use since C3a: migration 0013 added the `remise` columns), `regles` (price rules, in use since C3b: event `calcul_prix`, see [prix.md](prix.md)) |
| C4 item data | `proprietes`, `proprietes_valeurs`, `familles_proprietes`, `articles_proprietes`, `articles_references`, `articles_medias`, `medias`, `articles_eco_contributions`, `articles_associations` (in use since C4a; migration 0014 added `eco_contributions` and rebuilt the empty `articles_eco_contributions` and `medias`); document line column `ligne_rattachee_id` (C4b) |
| C5 supplier catalogues | supplier rows in `catalogues`, `remises_fournisseurs`, `familles_articles.famille_liee_id` |
| C6–C7 configurator | `modeles_configuration`, `modeles_etapes`, `modeles_etapes_questions`, `modeles_sous_produits`, `questions`, `questions_reponses`, `articles_questions`, `articles_questions_reponses`, `variables`, `articles_variables`, `questions_reponses_variables`, `regles` (configuration and quote validation); document line column `configuration` |

- **Units in the new tables** are those of the table below: unit prices in ten-thousandths of a euro (barème prices, grid prices, eco-contribution), `prix_pour` and quantities in thousandths, supplier discounts in hundredths of a percent.
- **Expressions** (grid formulas and conditions, rules, component quantities) are written in everyday units, e.g. 2.5 for a quantity, 12.50 for a price in euros, 10 for 10 %, dimensions as entered.
- **Update check.** `db::tests::mise_a_jour_d_une_base_de_la_phase_5` loads a v11 database frozen from the code before the update (`fixtures/catalogue/base-v11.sql`). After migrating, it compares every cost, price, price proposal and the quote with what the old code gave (`fixtures/catalogue/attendu-v11.json`).

## Units: integers only

| Value | Unit | Example |
|---|---|---|
| Unit cost and price excl. VAT | ten-thousandths of a euro (4 decimals) | €12.3456 → `123456` |
| Quantity in a composition | thousandths | 0.45 h → `450` |
| Coefficient | thousandths | ×1.35 → `1350` |
| Waste, discount, margin rate | hundredths of a percent | 8 % → `800` |

Rounding is always to the nearest unit, halves away from zero (same function as the document calculations).

## Rules

1. **Simple item.** Its cost is its purchase price.
   - When the item has a **main supplier**, the purchase price is that supplier's net price: list price × (1 − supplier discount).
   - Otherwise it is typed in.
2. **Sale price, by mode:**
   - **fixed:** the price typed in;
   - **coefficient:** cost × coefficient, rounded;
   - **sum of components:** ouvrages only, see below.
   - A fixed price left empty is « Prix sur demande »: price 0, flagged (`surDemande`), and an ouvrage priced as the sum of its components is « sur demande » as soon as one component is.
3. **Ouvrage.** Each composition row gives two amounts. Each amount is rounded on its own row:
   - row cost = component cost × quantity × (1 + waste);
   - row price = component sale price × quantity × (1 + waste).

   **Waste applies to both**, because the customer pays for the material actually used, offcuts included.
   - **Cost (déboursé sec)** = sum of the row costs.
   - **Sale price**, by mode:
     - **sum of components:** sum of the row prices;
     - **coefficient:** cost × coefficient;
     - **fixed:** the price typed in.
4. **Nesting.** An ouvrage can contain other ouvrages. Their cost and price are computed first, at any depth.
   - **Levels:** a simple item is level 0; an ouvrage is one more than its deepest component.
   - **Limit:** above 8 levels, the save is refused.
   - **Cycles:** an ouvrage that would contain itself, directly or through another ouvrage, is refused.
5. **Never stored.** Effective costs and prices are computed whenever the catalogue is read. An ouvrage therefore always follows the prices of its components.
6. **Margin** = sale price − cost, with two rates:
   - **margin rate** (on cost) = margin ÷ cost, empty when the cost is 0;
   - **markup rate** (on the sale price) = margin ÷ sale price, empty when the price is 0.

## Accounts

The sales and purchase accounts of an item are, in this order:
1. the account set on the item;
2. the account of its family, or of the nearest parent family that has one;
3. the default account for its nature (Préférences › Comptes par défaut).

| Nature | Sales account (default key) | Purchase account (default key) |
|---|---|---|
| fourniture (material) | `vente_marchandises` (707) | `achats_matieres` (601) |
| produit (manufactured product) | `vente_produits` (701) | - |
| main_oeuvre (labour) | `travaux` (704) | - |
| prestation (service) | `vente_services` (706) | - |
| sous_traitance (subcontracting) | `travaux` (704) | `sous_traitance` (604) |
| ouvrage | `travaux` (704) | - |

Since step C3a a family's price mode, coefficient and VAT rate are also inherited by the items that leave theirs empty (rules in [prix.md](prix.md)).

## Item data (step C4a, migration 0014)

Code: [`proprietes.rs`](../src-tauri/src/catalogue/proprietes.rs), [`eco.rs`](../src-tauri/src/catalogue/eco.rs), [`medias.rs`](../src-tauri/src/catalogue/medias.rs), item lists in [`repo.rs`](../src-tauri/src/catalogue/repo.rs). Tests in [`catalogue/tests.rs`](../src-tauri/src/catalogue/tests.rs) (module `donnees`) and the e2e scenario `54-donnees-articles`.

### Properties (Bibliothèque › Référentiel › Propriétés des articles)

- **Definition:** name, code (built from the name when empty: « Classe d'emploi » → `classe_d_emploi`), group, type (`texte`, `nombre`, `booleen`, `date`, `liste`), unit, minimum and maximum (numbers), expected format (a regular expression matched against the whole text), default value, « filtrable », « obligatoire dès qu'une famille l'attend ».
- **Codes** follow the formula rules (lowercase, digits, `_`) and cannot be a reserved word or an item attribute (`code`, `designation`, `famille`, `familles`, `nature`): `article.<code>` must read the property.
- **List values** are written by id: renaming a value keeps the items that have it. A value used by an item cannot be removed.
- **Refused while in use:** changing the type while items have a value or a formula uses it; changing the code or deleting the property while a formula uses `article.<code>` (or `<question>.<code>`); deleting a property that items have. Family expectations go with a deleted property.
- **Families** list their expected properties (Bibliothèque › Référentiel › Familles d'articles › « Propriétés attendues »). A sub-family inherits them; the nearest family comes first.
- **Mandatory** on an item only where a family of its chain expects the property, and either that family requires it or the property is « obligatoire dès qu'une famille l'attend ». A property that is not expected is never mandatory, so labour and composite items are never blocked.
- **Default values** fill the expected properties of a new item only.
- **Storage and reading:**

| Type | Stored in | Read back / in formulas |
|---|---|---|
| texte, date | `valeur_texte` (date: ISO) | text |
| nombre | `valeur_nombre` (REAL) | shortest decimal (`unites::mesure`): 18.5 |
| booleen | `valeur_nombre` 0/1 | yes/no |
| liste | `propriete_valeur_id` | the value's code (`chene`) |

- **Bibliothèque:** one filter per filterable list or yes/no property, and one hidden column per filterable property.

### References

- The main barcode stays on the item. Extra references: manufacturer, old code, secondary EAN, other; unique per item, ignoring case.
- The Bibliothèque search and the article search on document lines also find the barcode and the references (from 3 characters; an exact match comes first).

### Media

- **Stored in the database** (user decision): backups contain them and a moved file breaks nothing. 10 MB per file; one file shared by several items is stored once (SHA-256 in the catalogue).
- Images (PNG, JPEG, WebP, GIF) and PDF are recognised by their content, other files by their extension. An SVG is never shown in the application (it may contain script).
- **Links:** web addresses (http, https) only; opened in the browser, never downloaded.
- **Roles:** the first image becomes the main image, later images go to the gallery, documents become « fiche technique ». Main image, thumbnail and colour chart must be embedded images; one main image per item, and a new one moves the old one to the gallery. A removed main image is replaced by the first gallery image.
- **Display:** the `media` URI scheme serves the stored bytes to `<img>` (asynchronously, outside the interface thread). The main image replaces the initials in the item header and appears as a thumbnail in the Bibliothèque.
- A file is deleted from the database when nothing uses it any more. Adding, changing and removing media are recorded in the item history (« Médias »).
- « Dupliquer » copies properties, eco-contribution and linked items, not references or media.

### Linked items

- Types: cross-sale, upgrade, associated, accessory, spare part, substitute, mandatory; a quantity per unit of the item (default 1).
- Refused: the item itself, an archived item (unless already linked), the same item twice with the same type.
- The item page lists linked items and the items that point to it (« Lié depuis »).
- **On quotes and orders (step C4b):** a « Obligatoire » link adds the linked item as an attached line (quantity = item quantity × link quantity, kept in step); the other types are suggested in the editor. Sample: the larch decking board MEL-TER-27 requires its joist LAM-MEL-45 × 0,4. Rules in [prix.md](prix.md).

### Eco-contribution

- **Shared scale** (user decision, an extension of the DBML): Bibliothèque › Référentiel › Barème éco-contribution lists, per filière (ameublement, PMCB, DEEE, autre), the eco-organisation code, a label and an amount HT per unit. Changing an amount changes every item that uses the line. A line in use cannot be deleted, only deactivated; a deactivated line is no longer offered but stays on the items that have it.
- **On an item**, one row per filière: a scale line (of that filière), an own amount, or a formula in euros (`nombre` usage, e.g. `article.poids * 0.12`). A formula that gives no value counts as 0.
- **Outside the price and the margin:** purchase prices are understood without eco-contribution; the item page and the price simulator show it as « + éco-contribution ».
- **Composite items** in « somme des composants » mode take the sum of their components' eco-contribution × quantity × waste, and cannot have their own rows; other composite items use their own rows.
- **On documents (step C4b):** a sub-line « dont éco-contribution » under the item line, on paid and free units, never discounted, same VAT as the item line. Legal notes and rules in [prix.md](prix.md).

## Starter catalogue files

`src-tauri/donnees/catalogue-*.json` (Menuiserie, and the building trades of step G3) share one format, read by `catalogue/exemple.rs` (`installer_donnees`); which file a starter installs is in `catalogue/depart.rs`. Choosing and adding starters: [activite.md](activite.md).

- **Languages:** each file has an English and a Spanish version, `<nom>.en-GB.json` and `<nom>.es-ES.json`, and so do the three `configurateur-*.json` samples. The file installed is the one in the interface language (French for the pseudo-language), through `FichierTraduit` (`catalogue/exemple.rs`, macro `fichier_traduit!`); `installer_en` / `installer_exemple_en` take the language as a parameter. Only what users and their customers read is translated (designations, descriptions, family names, labels, help, messages, quote text templates, model names); codes, units, formulas, numbers, prices, VAT rates and supplier references stay as in French, and products keep their French standards (NF…). A translated list value carries its French code: `{ "code": "chene", "libelle": "Oak" }`. The test `variantes_de_meme_structure` fails if a variant drops an item, changes a code, a number, a formula, a `{…}` placeholder or a family link, or is left untranslated.
- **Keys:** `proprietes` (code, nom, type, unité, bornes, valeurs), `ecoContributions` (filière, code, libellé, montant), `familles` (code, `chemin` « Racine/Sous-famille » with the parent listed first, coefficient, TVA, properties), `articles` (code, désignation, nature, famille, unité, TVA, `prixAchat`, `coefficient` or `prixVente`, perte, `composants` already listed above, barèmes, propriétés, références, eco, associations), `regles` (price rules).
- **Numbers as French text** (« 12,5 »), in the item units (euros, %, quantities); units and VAT rates by their code / rate, which must exist.
- **Everything goes through the usual save functions,** so an invalid file is refused like a typed entry and fails the tests (`catalogue::depart::tests`).
- **Several files side by side:** each one uses its own code prefix and one root family; a file is refused when one of its family or article codes (or a root family name) already exists; properties and eco lines with the same code are reused.

## Supplier catalogues (step C5a, migration 0016)

Menu: Bibliothèque › **Catalogues fournisseurs** (`/catalogues-fournisseurs`). Code: `src-tauri/src/catalogue/catalogues.rs`, `tarif_fournisseur.rs`, `articles_fournisseurs.rs`, `import/`.

- **A catalogue belongs to a supplier** (several catalogues per supplier are allowed). It is read-only: its families and items come from importing the supplier's price file. Only its name, code and « actif » flag are edited, plus, for the whole catalogue or any of its families, a **supplier discount** and a **linked family** of « Mes articles ».
- **Kept apart from « Mes articles ».** Supplier items never appear in the own item list, the own family list or the price lists. The own catalogue's evaluation loads only its own items plus the supplier items it actually needs (components of ouvrages, lines being priced), so a catalogue of tens of thousands of items does not slow anything down; supplier items are searched on the server (`chercher_articles_fournisseur` page by page, `chercher_articles_lignes` for line entry; accent-insensitive on code, designation, brand, EAN).
- **Read-only, enforced by the server:** an own-form read, modification, archiving, restoring, media, use as a linked item, or a client discount on a supplier item or family is refused (« Cet article appartient au catalogue fournisseur « X » : il est en lecture seule et se met à jour par l'import. »). An own family that is a link target cannot be deleted.
- **Deleting a catalogue** removes its families and items, unless a document line or an ouvrage uses one of its items (then deactivate it).
- **Browsing:** the catalogue page (tabs Articles, Familles et remises, Imports, Informations), the read-only item page with the price explanation, the ouvrages using the item (« Utilisé dans ») and the « prix proposé sur un devis » simulator, and the Bibliothèque's catalogue selector (shown once a supplier catalogue exists). The supplier page lists its catalogues.

### Using supplier items (step C5b)

Supplier items are used directly, never copied into « Mes articles ».

- **Search while typing** (Code cell of a document line, component picker of an ouvrage): own items show first, instantly. From 3 characters, after a 250 ms pause, the server adds the items of **active** catalogues (active items only), grouped under the catalogue's name with their price: exact code first, then code prefix, then by catalogue and code, 8 at most. ↑ ↓ Entrée go through the whole list in display order. Only the answer to the latest request, for this line and this text, is shown.
- **Document lines.** A chosen supplier item is priced like any item (`preparer_lignes_vente`): sale price, cost, VAT, client discount and price rules as described in [prix.md](prix.md#supplier-items-steps-c5a-and-c5b). The price is **frozen on the line**: a later import changes new lines only. A line keeps reading its item after the item is archived or its catalogue deactivated. A supplier line without a public price (« sur demande ») left at 0 € raises the document's « Ligne n : prix sur demande » warning.
- **Ouvrage components.** An ouvrage can hold supplier items. Its cost and price follow every import, as they follow any component (the ouvrage page links each supplier component to its catalogue page, with the catalogue's name as a badge). A new component must be active and come from an active catalogue (« Le catalogue « X » est désactivé. »); a component already in the ouvrage stays accepted when it is archived or its catalogue deactivated, and is still priced from its last imported price.
- **Linked items** (associations) and client discounts still target « Mes articles » only; a client discount reaches supplier items through their linked family.
- **Accounts at issue:** a supplier line takes the client's accounting-category account first, then its linked family's sales account (or the family's parents'), else the « fourniture » default.
- **Deactivating a catalogue** removes its items from the search; documents and ouvrages that use them are untouched.

### Import of a price file

1. **File.** `.xlsx`, `.xls` or `.csv` (200 MB at most), recognised by its first bytes (an « .xls » that is really a CSV is read as CSV). CSV: encoding (BOM, else valid UTF-8, else Windows-1252; UTF-16 for Excel « Texte Unicode ») and separator (`;` `,` tab `|`, the most consistent over 50 lines) are detected and can be changed. The header row is the one containing `REFCIALE` (FAB-DIS), else the row with the most text cells among the first 20; it can be changed.
2. **Mapping.** Each field is mapped to a column by its header name (reordered columns still match); the mapping, the reading settings and the units / VAT rates chosen are remembered per catalogue after a successful import. Required: reference, designation, public price. A FAB-DIS workbook (sheet `01_COMMERCE` = 2.3, `B01_COMMERCE` = 3.0) is pre-mapped: REFCIALE, LIBELLE80 › LIBELLE40 › LIBELLE30, LIBELLE240, TARIF, QT, UB, GTIN13, TVA, FAM1–3 and FAM1L–3L, MARQUE, DATETARIF › DATEAPPLI, STA. Other files are pre-mapped from common French headers (Réf., Libellé, Prix public HT, Unité, Famille, Sous-famille, EAN, TVA…).
3. **Values.** Numbers à la française (`1 299,50 €`, non-breaking spaces, `1.299,50`); with both separators the last is the decimal one. Price for QT units → public unit price `TARIF × 1000 / QT` (4 decimals; « prix arrondis » counted). Codes and EAN stay text (leading zeros kept; an Excel number becomes an integer, an EAN is padded to 13 digits); scientific notation (`3,16514E+12`) is an error for a reference, a warning for an EAN. Dates: ISO, JJ/MM/AAAA, JJ/MM/AA, AAAAMMJJ, Excel serial. VAT: 20 / 20,0 / 0,2. Units: remembered choice → UN/ECE code → synonyms (EA/PCE/U → u, MTR/M/ML → ml, M2 → m², M3 → m³, KG, L, H, PK/BX → boîte, PAI → paire, SET → lot, J, FFT) → our code or label; an unknown unit or VAT rate blocks the import until it is chosen (« sans TVA » allowed). Families: path codes `FAM1`, `FAM1/FAM2`, `FAM1/FAM2/FAM3`, named after their label; a name already taken under the same parent becomes « libellé (code) ». STA: F → « Fin de vie » badge; S → archived (not created if new). A row whose price or unit price would not fit (a huge price, or for a tiny QT) is refused on its row; a 28-digit number is refused, never a crash. At most 1 000 columns are read from a workbook (cells beyond are ignored).
4. **Preview.** Counts (lignes lues, créés, modifiés, inchangés, réactivés, archivés, familles créées, lignes en erreur, sans prix, arrêtés, prix arrondis, valeurs ignorées), every error with its line number (a line in error is never silently dropped; its item is not archived), examples with old and new price, a warning when more than half of the active items would be archived, and (step C5b) the list of the ouvrages, not archived, whose components would be archived (missing from the file, or state « S »); the import's summary repeats that list.
5. **Import.** A copy of the database is made first (`avant-import-…`, the last 3 kept, listed as « Avant import » in Sauvegarde), then one transaction writes the families, the items (`nature` fourniture, `prix_vente` = public unit price, no own price settings) and `articles_importes` (brand, manufacturer reference, file price and price quantity, date, state, search text, fingerprint). Only rows whose fingerprint changed are written. Items missing from the file are archived - unless « Fichier partiel » is ticked - and archived items present again are reactivated. The history (`catalogues_imports`) and one audit entry record each import. The file is parsed outside the database lock; the preview's signature (file path, size, date and settings) must still match at import (« Le fichier a changé depuis l'aperçu : relancez l'aperçu. »).

## Price operations (step U6, migration 0040)

Bibliothèque › « Opérations sur les prix » (`/operations-prix`). Code: Rust `catalogue/operations_prix.rs` (tests `catalogue::tests_operations_prix`), migration `0040_operations_prix.sql` (schema v40), `sauvegarde::sauvegarde_avant_prix`, `societes::ouvrir_base`; front `pages/bibliotheque/operations-prix.component.ts`, `core/catalogue/operations-prix.{model,service,logique}.ts`.

Raises prices by a percentage per family or category. anvaya has one general **price operation**: a selection, the prices it aims at, a calculation, a preview, an effect date and an undo.

- **Selection** (each criterion given narrows it; at least one): a family and its sub-families; article codes (typed or pasted); a configuration model (its articles, and its answers' surcharges); a **formula condition** on the article (`'BOIS' IN article.familles AND article.essence = 'chene'`), checked when typed. Only « Mes articles », never archived ones nor supplier catalogue items.
- **Prices aimed at:**
  - **Sale price** of fixed-price articles;
  - **Purchase price**, and the main supplier's price (`articles_fournisseurs`, `principal`);
  - **Coefficient** of articles priced by their own coefficient;
  - **Sale barèmes and price tables**: a barème's fixed price, and each table line with a price (tiers by quantity, the configurator's size table);
  - **Price lists** at a net price;
  - **Answer surcharges** of the chosen model (its sub-products included) and those set for its articles.
- **Left out, with their reason** (listed in the preview): an ouvrage priced as the sum of its components; a sale price computed by coefficient; « sur demande »; a configurable product's base price (its table carries it); an inherited coefficient (change it on the family); an amount added to a coefficient; a percentage discount (barème, table line, price list), which follows its base; a formula line, which follows what it reads; a barème shared with articles outside the selection.
- **Calculation:** « + x % », « + x € » (negative: a decrease), or a **formula of the new price** in euros that reads `prix` (the old price **per unit**, even for a barème per 100; or the coefficient), `cout` (the article's unit purchase price) and the article (`round(prix * 1.04, 1) - 0.10`). Rounding: none, to the cent, to 0.10 €, to the euro, or « finir en ,90 » (the next price ending in .90: 10.10 → 10.90). A price of 0 stays 0 whatever the rounding (an « inclus » surcharge never becomes 0.90 €). A barème priced « pour » N units (the hundred…) is computed and rounded on its unit price, then brought back to its N units. A coefficient is kept to the thousandth, without price rounding. Never below 0.
- **Preview** (nothing written): the number of prices per kind, each « old → new » with its gap (the first 200), the prices left identical, those left out and why, the **open quotes and orders** (quotes in progress or pending, orders in progress) holding articles whose sale price changes, with the gap their total would have if re-priced (their lines keep their prices), and the configuration models touched.
- **Applying** (effect date today):
  - a copy of the database first (`avant-prix-…`, the last 3 kept, listed in Paramètres › Sauvegarde as « Avant opération sur les prix »);
  - the prices are computed again on today's values, then each one is written in one transaction **only if it still holds its old value**; each change is kept (`operations_prix_lignes`: kind, row, old, new) and traced per article in the audit trail;
  - with « publier », the touched models' test cases take their new prices and the models are published (step U2) at the effect date; otherwise only their draft changes. A publication refused is reported, the prices stay written.
- **Scheduled** (effect date later): nothing is written; at the first opening of the company on or after that date (`societes::ouvrir_base`), the operation is computed on that day's prices and applied as above. « Appliquer maintenant » applies it at once.
- **Undo:** a scheduled operation is deleted. An applied one puts back each price that still holds its new value; the others (changed since) are kept and listed. A row recreated since (saving the article rewrites its supplier prices, price-list prices and table lines) is found by its natural key (`operations_prix_lignes.cle`, migration 0041): supplier; list, quantity and period; table, priority and conditions. A barème recreated by saving its question or article (answers' surcharges are rewritten at each save) is found by what carries it: the answer (question and answer codes), the answer set for an article, or the article and barème name; its table too (second audit). The rounding of an operation applies to the price as written, for its « prix pour » quantity (12 € le cent + 10 % rounded to the euro gives 13 € le cent, no longer 0 €) (fourth audit). An operation applied early (« Appliquer maintenant ») and then cancelled cancels the version it scheduled; when another version was published since the operation, cancelling restores the prices but does not republish the old version (it says to publish the draft). Its backup copy is named after the operation and marks it cancelled inside: restoring the copy never re-applies it (third audit). Models published by the operation get their test cases' previous expected prices back, and the version in force before is republished (or, never published before, the restored draft is published).
- **Entries:** « Changer les prix… » in the Bibliothèque header (the open family as selection), « Changer les prix de ce modèle… » in a model's « Versions » tab (`?modele=`), `?articles=1,2` for a list of articles.
- **Safety (audit, 2026-12-15):**
  - an answer whose question is also placed in a model outside the selection is left out (« question partagée avec « X » »); a barème also used by a price rule, or shared between answers and articles, is left out;
  - « publier » only publishes a model whose draft is clean before the operation (identical to the version in force, test cases at their expected price); otherwise the summary says why. The new expected prices are written in one transaction before publishing, and put back if the publication is refused;
  - the operation is claimed inside the write transaction (`etat` from « programmée » to « appliquée »): two windows can never apply it twice;
  - a scheduled operation that fails when the company opens keeps its reason (`bilan.echec`), shown in red in the history and at the top of the page;
  - the open-quote estimate also counts articles sold by coefficient (new cost × coefficient); barèmes and price lists are not estimated, and the page says so.
- **Clippy** never clicks « Appliquer », « Programmer », « Appliquer maintenant » nor « Annuler » here (`data-action` `creer-operation-prix`, `appliquer-operation-prix`, `annuler-operation-prix`).
- Both tables go with the catalogue when a company is copied (scheduled operations included).
