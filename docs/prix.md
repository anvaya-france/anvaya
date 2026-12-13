# Price rules

When an item is put on a document line, anvaya proposes a unit price and a line discount. The proposal stays editable on the line.

**Where the code is:**
- `proposer` in [`src-tauri/src/catalogue/prix.rs`](../src-tauri/src/catalogue/prix.rs);
- barèmes in [`tarification.rs`](../src-tauri/src/catalogue/tarification.rs);
- price rules in [`regles.rs`](../src-tauri/src/catalogue/regles.rs);
- inherited settings in [`heritage.rs`](../src-tauri/src/catalogue/heritage.rs);
- base price and cost in [`evaluation.rs`](../src-tauri/src/catalogue/evaluation.rs) (rules in [catalogue.md](catalogue.md)).

**Tests:**
- shared barème and rule cases in [`fixtures/tarification/cas.json`](../fixtures/tarification/cas.json);
- integration tests in [`src-tauri/src/catalogue/tests.rs`](../src-tauri/src/catalogue/tests.rs).

The **Prix** tab of an item lists its barèmes and price-list prices, and has a simulator. The simulator calls `detailler_prix`, which returns the proposal plus every candidate it compared (« Pourquoi ce prix ? ») and the rules that applied.

Catalogue v2, steps C3a and C3b. User decisions:
- between barèmes, the **lowest** price wins;
- barèmes may be a **percentage** of the base price, an extension of the merged DBML;
- price rules: `fixer_prix` replaces the base price for the sale; discount rules are one more candidate (see below).

## Inherited settings

An item may leave empty its **price mode** (fixed or cost × coefficient), its **coefficient** and its **VAT rate**. Each empty value is taken, in this order, from:
1. its family;
2. each parent family;
3. (own items only; supplier items follow their linked family, see « Supplier items » below).

**Accounts** already inherit the same way.

**When nothing gives a value:**
- mode: fixed;
- VAT: refused on save (« ni l'article ni sa famille n'en indiquent »);
- coefficient in coefficient mode: refused on save.

**Existing data.** Items kept their own values: nothing changed for them. Migration 0013 gave the mode « coefficient » to every family that had a coefficient, so new items in those families follow it.

## Base price and cost

**Base price:**
- fixed price;
- cost × coefficient;
- sum of the components.

**« Prix sur demande »:**
- A fixed-price item with no price is « Prix sur demande ».
- A sum of components with such a component is « sur demande » too.
- Shown as « Sur demande » in lists, on the item page and in the simulator.
- On a quote line, the price is 0, the editor says « prix sur demande, indiquez le prix », and the document's points of attention list « Ligne n : prix sur demande, à indiquer ».
- It never blocks, because 0 € can be intended.

**Cost**, first that applies:
1. the purchase barème in force at the document's date: highest priority, then smallest id;
2. otherwise the purchase price, which follows the main supplier's net price as before;
3. for a composed item, the sum of its components' costs.

## Configured products (steps C6 and C7a)

A configurable article is priced by the configurator ([configurateur.md](configurateur.md#price-catalogue-price-per-unit-excl-vat)):
1. base price of the article **in the context of the answers**: the lowest of its own price and its best sale barème (a `largeur × hauteur` grid), or the sum of its components with formula quantities;
2. plus the barèmes of the non-series answers chosen, minus those of the series answers they replace;
3. plus sub-products.

The articles added by configuration rules (fitting hours…) are **not** in this price (user decision, 2026-12-12): on a document they are sub-lines `ajout_configuration`, priced like any article (see « Sub-lines on documents »).

Its cost follows the same composition (purchase barème evaluated with the dimensions, components, answer articles).

**Client proposal.** The configured price becomes the **base price** of the proposal (`detailler_configure`):
- the article's own barèmes are not candidates again, since they are already in the configured price;
- a fixed price-list price does not apply, because it cannot follow the answers;
- price-list discounts, the client discount (through the article's family) and price rules still apply;
- rules can test answers.

**On a document line (step C7a):** picking a configurable article opens the configurator; the line takes the configured text, answers, client proposal (unit price and discount), cost, and a copy of the configuration that is never recomputed ([configurateur.md](configurateur.md#on-a-document-line-step-c7a)). As for any line, changing the quantity never proposes the price again. « Tarifs et promotions » does not list its barèmes: a width × height grid is part of the configured price, not a price for every client.

## Supplier items (steps C5a and C5b)

Code: `src-tauri/src/catalogue/tarif_fournisseur.rs`. An item of a supplier catalogue carries the file's public unit price and no own price settings; everything is computed at reading time, so a change of discount or link needs no re-import:

- **Supplier discount** `r`: the row of the nearest family going up the supplier's tree, else the whole catalogue's row, else 0. An explicit 0 % stops the inheritance; deleting the row means « inherit ».
- **Cost** = public price × (1 − r).
- **Linked family** `L`: the nearest `famille_liee_id` going up the supplier tree, else the catalogue's own `famille_liee_id`, else none.
- **Sale price:** with `L`, its mode and coefficient (and those of its parents): fixed → the public price; coefficient → cost × coefficient. Without `L`: the public price. Without a public price: « prix sur demande », even in coefficient mode.
- **VAT:** `L`'s rate (or its parents'), else the rate read in the file, else the document's usual rule (client rate, default rate). An imposed rate (franchise, accounting category) still wins, as for any line. **Accounts:** the client's accounting category first, then `L`'s (or its parents'), else the « fourniture » defaults.
- Example: public 1 850,00 €, « Feuillus » −30 % → cost 1 295,00 €; linked to « Bois massif » ×1,35 → 1 748,25 €. With only the catalogue's −10 % and no link: 4,90 € public → cost 4,41 €, sold 4,90 €.

On a document (step C5b) that sale price is the **base price**, and the proposal works as for any item (best price wins, see below):

- **Client discounts** go through the linked family: a discount on « Bois massif » (or its parent) applies to every supplier item linked to it. With the client −10 %: 1 748,25 € − 10 % = 1 573,43 € a unit. Discounts are never set on supplier items or families.
- **Price rules** see `article.code`, `article.designation`, `article.nature` = `fourniture`, and in `article.familles` the supplier family codes (nearest first, e.g. `BOIS/FEUIL`, `BOIS`) followed by the linked family's codes (`BOIS_MASSIF` and its parents); `article.famille` is the nearest supplier family. Item properties are empty.
- **No price lists, barèmes, eco-contribution or linked items** on supplier items: those candidates simply do not exist.
- The **price is frozen on the line** when it is entered: a later import changes new lines only. Ouvrages using the item follow each import.

## Barèmes (prices for every client)

A barème belongs to an item.

| Barème | Gives |
|---|---|
| Fixed price | The price for `prix pour` units (e.g. 100 for a price « au cent ») |
| Percentage | The item's base price minus x % (shown as the base price with a line discount) |
| Grid | Lines with conditions, typed in the language of [expressions.md](expressions.md). The applying line with the highest priority wins (a break's priority is its threshold), then the smallest id. |

- A barème applies between its start and end dates, both included.
- `prix minimum` is a floor on the net unit price.
- A grid whose condition cannot be evaluated does not apply: a missing value counts as « vide », and only `différent` is then true.
- Types: `public`, `promotion` (origin « Promotion »), `autre`. A grid line with a quantity condition gives the origin « Prix par quantité ».

**Grid lines** (article form, Calcul « Grille à conditions »):
- **conditions**, all required: a reference (`quantite`, `client.tarif`, `article.familles`…), an operator (égal, différent, >, ≥, <, ≤, entre, dans la liste) and a value. « entre » takes a second value; « dans la liste » is typed `a; b` and stored as a JSON array. No condition: the line always applies.
- **result**, exactly one: a price (for `prix pour` units), a % off the item's base price, or a formula in euros (`formule_grille`) that may read the line's own price as `prix_base` (e.g. `prix_base * 0.8` with prix_base 180).
- **priority**.

Checked at save, with the faulty part in French:
- each reference must exist in the catalogue (`operande` usage);
- a numeric reference needs numeric values;
- a list reference (`article.familles`) only takes égal, différent or dans la liste: « égal » means the list contains the value;
- the formula is checked as a `formule_grille`.

A grid with only « quantite ≥ N » lines is still shown and edited as quantity breaks. The item page lists each grid line with its conditions in plain words.

**Sale barèmes:** among those that apply, **the lowest net price wins**. Ties go to the higher priority, then the smallest id.

**Purchase barèmes:** the highest priority wins. They give the cost and never the sale price.

## Price rules (Bibliothèque › Référentiel › Règles de prix et de devis, tab « Prix »)

Rules of the own catalogue, event `calcul_prix`, not tied to a configuration model (model rules come with C6). Fields:
- a **name**, unique in the catalogue;
- a **priority** (highest examined first, then the smallest id) and an **active** flag;
- a **condition** (empty: always), in the `condition` usage. It can read `quantite`, `client.code`, `client.tarif`, `article.code`, `article.designation`, `article.famille`, `article.familles` and `article.nature`;
- an **action** and its **value**, in everyday units (`nombre` usage), constant or computed (`if(quantite >= 100, 15, 10)`):

| Action | Value | Effect |
|---|---|---|
| `fixer_prix` | price in € | Replaces the item's **base price** for this sale. The first applying rule wins. An item « sur demande » can get a price this way |
| `remise_pourcent` | 0 to 100 | One more **candidate**: every applying % rule is multiplied in (10 % then 5 % → 14,5 %) |
| `remise_montant` | € | Subtracted after the percentages, never below 0 |
| `quantite_offerte` | units (e.g. `floor(quantite / 10)`) | Free units (step C4b): the first applying rule that gives more than 0, rounded to the thousandth. Not a price candidate: on quotes and orders it adds an attached line « dont N offert(s) » at 0 € under the paid line |

- A constant value out of range (a percentage above 100, a negative amount) is refused at save.
- At sale time, a rule whose value cannot be computed (a value left empty, out of range) is skipped, never an error on the document.
- `fixer_prix` can also point at a barème (`bareme_id`); the engine supports it, the screen offers only the value for now.
- Lists, the item page and the Bibliothèque keep showing the item's own base price: rules depend on the sale.
- Changes are recorded in the history (`regle_prix`).

**Sample (new database):** « Vis inox : −10 % dès 10 boîtes », on VIS-INOX-550.

## Quote validation rules (step C7b, tab « Validation des devis »)

Rules of the own catalogue, event `validation_devis` (same table `regles`, no migration), examined before a quote is finalised. Code: Rust `catalogue/regles.rs` (`RegleValidation`, `lister_validation`, `enregistrer_validation`, `supprimer_validation`), `ventes/controles.rs` (`controler`); front `pages/structure/regles-validation.component.ts`.

- **Fields:** name (unique among all rules), priority (order of the messages), active, a **condition** (empty: always) and an **action**:
  - `bloquer` - the quote cannot be finalised;
  - `avertir` - a point of attention.
- **Message** (required): text with `{formulas}` (`Remise de {ligne.remise} % : à faire valider.`), each part checked at save. A message that cannot be rendered shows the rule's name.
- **What a condition reads** (docs/expressions.md): `ligne.prix_unitaire` (€ HT before discount), `ligne.remise` (%), `ligne.total_ht` (€), `ligne.taux_marque` (margin ÷ net selling price, %), `ligne.taux_marge` (margin ÷ cost, %); `document.total_ht` (€), `document.remise` (global discount, % - an amount counts as its share of the gross total), `document.taux_marque`, `document.taux_marge` (lines with a cost, like the totals' margin); `quantite`, `client.code`, `client.tarif`, `article.…` and the answers of a configured product (`essence = 'meleze' AND largeur > 2000`, `label(essence)`). Rates are empty without a cost or at price 0. `ligne.…` and `document.…` are refused in any other formula.
- **Line by line or for the quote:** a rule whose condition or message reads anything other than `document.…` and `client.…` is examined on every priced line (article or free), except eco-contribution sub-lines; its message starts with « Ligne N : ». Otherwise it is examined once.
- **When:**
  - on an editable quote, blocks are shown in a red « Bloquant » box and warnings among the « Points d'attention » (`DocumentDetail.blocages`, `avertissements`);
  - « Finaliser » is refused while a block remains (`repo::changer_etat`, field `regles`); the confirmation also lists the points of attention;
  - a finalised quote (`en_attente`) cannot be saved with a block.
- A condition that cannot be evaluated is false, like price rules. Changes are recorded in the history (`regle_validation`).

## Proposal: the best price wins, discounts never add up

0. **Rules.** The first applying `fixer_prix` rule sets the base price. The start candidate is then labelled « Règle « nom » », and % barèmes, price-list discounts and the client discount apply to that new base.
1. **Starting price.**
   - If the client's price list (or the document's) has rows that apply, take the row with the highest minimum quantity reached. On equal quantities, take the lower net price.
   - Otherwise, take the base price.
   - A price-list *discount* needs a base price; *fixed* price-list prices still apply to a « sur demande » item.
2. **Candidates:**
   - the starting price;
   - the **client discount** on the starting price, *instead of* any discount it had. Search order: item, then family, then parent families;
   - the **best sale barème**;
   - the **discount rules**, as one candidate labelled with the rule names (a single % rule shows as the base price with its discount; otherwise as a net price).
3. **Choice.**
   - The lowest net price wins: price × (1 − discount), compared exactly.
   - On a tie, the earlier candidate wins.
   - No candidate at all: « Prix sur demande ».
4. **Result:**
   - unit price, line discount, net unit price;
   - base price;
   - **origin**: `base`, `tarif`, `quantite`, `promotion`, `remise_client`, `bareme` or `regle`;
   - a **label** for the line (« Tarif Collectivités », the barème's name, « Remise client sur … »);
   - `surDemande`.

## Price lists (`prix_particuliers`)

Rows of a client price list: a net price or a discount off the base price, from a minimum quantity, between optional dates.

**Price lists required.** Since migration 0013 every row names a price list. The former rows « pour tous les clients » became barèmes:
- one per row, in the same order, with the same label;
- dated rows became `promotion`;
- a minimum quantity, or no dates, became a one-line grid « quantite >= N »;
- percentages stayed percentages.

**Check.** The update test (`db::tests::mise_a_jour_d_une_base_de_la_phase_5`) compares, after migration, all 816 price proposals with those given by the code before Catalogue v2. They are identical.

**Deactivated price lists:**
- they still apply to the clients that already have them;
- new rows cannot be added to them;
- a price list holding item prices cannot be deleted, only deactivated.

## Eco-contribution (step C4a)

- The eco-contribution of an item (rules in [catalogue.md](catalogue.md)) is **outside the price and the margin**: `proposer` and the price lists never include it.
- `detailler_prix` returns it (`ecoContribution`, 1/10 000 € HT per unit); the simulator shows « + éco-contribution x € HT par unité, sur une ligne à part (sans remise) ».
- **On documents (step C4b):** a sub-line attached to the item line; quantity = the item line's paid **and free** units (the eco-contribution is due on every unit put on the market); never discounted (neither line nor document discount); same VAT rate as the item line. See « Sub-lines on documents » below.
- **Legal notes** (to recheck before C4b):
  - It is part of the VAT base, at the rate of the product or of the operation (e.g. 10 % in renovation).
  - Where the pass-through is mandatory it cannot be discounted (« ne peut faire l'objet d'aucune réfaction »).
  - Showing it separately is mandatory for electrical equipment (DEEE, art. L541-10-20 of the Code de l'environnement). For furniture the obligation ended on 1 January 2026: the Conseil constitutionnel struck out the article that extended it (decision 2026-903 DC, 21 May 2026); check Légifrance for any later text. For building products (PMCB) the producer passes it on to its buyers without discount; resellers are not obliged to show it.

## Sub-lines on documents (step C4b)

Code: [`ventes/rattachement.rs`](../src-tauri/src/ventes/rattachement.rs), preparation in [`ventes/prix.rs`](../src-tauri/src/ventes/prix.rs); migration `0015_sous_lignes.sql` (column `rattachement`, with `ligne_rattachee_id` from 0012).

When an item is put on a quote or an order, its line may get attached **sub-lines**:

| Role | Line | Quantity | Price | Discount | VAT |
|---|---|---|---|---|---|
| `eco_contribution` | free line « dont éco-contribution <filière> », code = scale code | parent's paid + free units | eco amount per unit, fixed at preparation | never | parent's |
| `quantite_offerte` | same item, « dont N offert(s) » | rule result | 0 € (cost = the item's: the gift lowers the margin) | none | as proposed |
| `obligatoire` | the linked item (link type « Obligatoire ») | parent × link quantity | best price for the client | allowed | its own rule |
| `ajout_configuration` (C7a) | an item added by a rule of the line's configuration (fitting hours…) | parent × quantity per product of the configuration | best price for the client | allowed | its own rule |

- **Added by the configuration (step C7a):** only under a configured item line (one that carries a configuration copy). It behaves like a mandatory item everywhere: it follows the quantity pro rata, has its own eco-contribution, goes through the chain, is detached when its line is not taken over, and is posted to its own sales account (labour stays labour). A service is not delivered, so it is not on delivery notes. Applying the configuration again replaces it (even if it was deleted before). Migration `0020_lignes_configurees.sql` replaced the triggers that list the roles.

- **Depth at most 2:** under an item line, eco-contribution, free units and mandatory items; under a mandatory item, its own eco-contribution only. Mandatory links of a mandatory item are not followed; an archived target is skipped with a warning.
- **Other linked items** (accessory, associated, cross-sale, upgrade, substitute, spare part) are only **suggested** in the editor (« Ajouter » adds an ordinary line, quantity = parent × link quantity).
- **Saving:** a sub-line follows its line (in the same group) and names it by its position in the submitted lines (`rattacheeA`). The server checks the structure, aligns the eco-contribution (quantity, VAT, progress, no discount, cost = price) and the free units (0 €, designation from the quantity), keeps an existing line's attachment, and deletes sub-lines with their line (checking first that none was taken over by another document).
- **Editor:** sub-lines are indented (« ↳ ») and read-only, except the price, discount and VAT of a mandatory item; deleting a free-units or mandatory line declines it for the rest of the editing session (the eco-contribution cannot be deleted alone); moves and deletions act on the whole group. When the item's quantity changes, the eco-contribution follows at once; free units and mandatory quantities are recomputed by the server after 400 ms (only when a « quantité offerte » rule is active or a mandatory item is present). The item's own price is never proposed again.
- **Totals and prints:** « Remise (hors éco-contribution) » and « dont éco-contribution x € HT (y € TTC) »; printed sub-lines are indented and grey.

### Through the sales chain (step C4b-2)

Every transfer (delivery note, invoice by quantities, from delivery notes, progress and balance invoices, billing schedule, credit notes) rebuilds its lines with `rattachement::reprendre`, which keeps the groups:

- **The eco-contribution always follows** what its line carries on the document: delivered or invoiced units + free units of the same group. It is on delivery notes too (in the data and the editor), but not on the printed delivery note and never in delivery tracking (backorders, delivery state, quantity checks). It is never left to invoice on its own.
- **Free units and mandatory items are goods you enter:** a delivery note or an invoice proposes what remains on each line, and you type what actually goes out (capped by what remains). Their quantity is editable on delivery notes, invoices and credit notes; the eco-contribution stays computed.
- **Detached lines:** a free-units or mandatory line whose item line is not on the document (already fully delivered or invoiced) goes out on its own line. Free units become « <item> - N offert(s) » at 0 €, and the eco-contribution of those units moves under them.
- **Progress invoices:** free-units lines (0 €) are left out; the eco-contribution takes its line's progress %.
- **Credit notes:** a cancellation copies the invoice exactly. A partial credit note keeps the groups; its eco-contribution follows what is credited (docs/calculs.md, rule 14): returned units (with returned free units), unit equivalents for a line credited by amount, pro rata for a progress invoice. For a commercial gesture, delete the eco line from the credit note (the only place it can be deleted). Free units are capped in quantity.
- **Issue:** the eco-contribution does not count in the operation category (a goods-only invoice stays « Livraison de biens »), and it is posted to its line's sales account (the client's accounting category keeps priority).
- **Factur-X:** sub-lines are ordinary invoice lines with a note « Éco-contribution / Unités offertes / Article obligatoire / Article ajouté par la configuration de la ligne N »; the base of a percentage discount leaves the eco-contribution out (docs/facturx.md).
- **Editor:** on a delivery note or a free invoice, choosing an item prepares its sub-lines as on a quote; free units and mandatory items follow the quantity only for lines that do not come from an order. A mandatory item follows its line pro rata of reference quantities (no rounding drift).

