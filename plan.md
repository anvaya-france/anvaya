# anvaya: roadmap for rebuilding OpenConcerto's screens and features in Tauri

## Context
The goal is for anvaya to offer everything OpenConcerto offers, in the Tauri 2 + Angular 22 + SQLite app. OpenConcerto is the French open-source ERP from ILM Informatique, written in Java Swing. Its source is in `OpenConcerto/` (git-ignored) and in `C:\Users\GACHE\Documents\Projects\openconcerto\trunk`, which also has the modules. This plan lists the **main steps (phases)**. The user will then go into each step in detail, one at a time. It is not an implementation plan for every screen.

**Decisions already made:**
- **GPL v3:** anvaya becomes GPL v3, so OpenConcerto's logic and templates can be reused or translated. This brings obligations (see Principles).
- **One computer:** local SQLite, no server and no sync. Users and rights stay local to the machine.
- **Start fresh:** no import of the OpenConcerto H2 database. A generic CSV import comes later.
- **Payroll and POS:** last, and optional.

**What anvaya has today:**
- The French shell with five menus.
- The Rust-owned SQLite layer (`src-tauri/src/db.rs`, migrations, `AppError`).
- **Clients** stored in the database: 5 types, contacts, SIRET/VAT/RNA validation.
- Devis, Tableau and Bibliothèque still show mock data (`src/app/core/mock-data.service.ts`).
- The pattern to copy for each new entity: `src-tauri/src/clients/{model,validation,repo,commands}.rs` + `src/app/core/clients/` + a dedicated form page.

**OpenConcerto scope** (research summary):
- 10 menus with about 150 screens: Fichier, Saisie, Gestion, Comptabilité, Déclaration, Statistiques, Paiement, Paye, Structure, Aide.
- 236 tables, 33 document-to-document transfer rules, 26 automatic accounting-entry generators.
- 51 print templates (ODS/ODT plus XML field mappings), 9 Cerfa PDF forms.
- 22 optional modules.
- Menu source: `OpenConcerto/src/org/openconcerto/erp/config/DefaultMenuConfiguration.java`. French labels: `translation_fr.xml`. Column catalogue: `mappingCompta_fr.xml`.

## Principles for every phase
- **Architecture:** each new entity copies the clients pattern.
  - Rust module: `model` / `validation` / `repo` / `commands`, with one SQL migration per phase.
  - Angular: a mirror service and validators.
  - French identifiers. Lists and forms are dedicated pages.
- **Data conventions.** Where OpenConcerto does it differently, we do better:
  - Money in integer cents; unit prices with 4 decimals.
  - Real, nullable foreign keys. OpenConcerto points to an "undefined" row instead.
  - One generic document-link table plus a back-link on each line. This replaces OpenConcerto's per-document `TR_*` link tables.
  - A transactional, gap-free numbering sequence table.
  - Billing address and payment terms copied onto each document.
  - Soft delete, except for legal documents.
- **Fix OpenConcerto's legal gaps rather than copy them:**
  - Invoice numbering must be continuous. An issued invoice cannot be deleted; it is corrected by a credit note.
  - The FEC export must follow the official DGFiP layout.
  - Factur-X output must be true PDF/A-3, with credit notes included.
  - Passwords hashed with Argon2.
  - An audit trail.
  - Validated accounting entries cannot be changed.
- **GPL v3 obligations:**
  - Add a `LICENSE` file and set the license in `package.json` and `Cargo.toml`.
  - Credit "OpenConcerto, ILM Informatique" in the About screen and the README.
  - Keep OpenConcerto's copyright notices in any file translated or derived from its code or templates.
- **Each phase ends with:** Rust tests, a frontend build, an end-to-end test in the real window (see the WebView2 memory note), and an update of the roadmap checklist.

## Main steps

| # | Phase | OpenConcerto coverage | Size |
|---|---|---|---|
| 0 | Technical foundation | Shared list/form framework, backup | L |
| 1 | Company and settings | Structure + Préférences | M |
| 2 | Clients, suppliers, contacts | Client/supplier records, contacts, salespeople | M |
| 3 | Catalogue (Bibliothèque) | Items, families, price lists, bills of materials | L |
| 4 | Sales: document engine and sales chain | Devis → Commande → BL → Facture → Avoir | XL |
| 5 | Printing, PDF and email | 51 templates, PDF, sending | L |
| C | Catalogue v2: complex articles and configurable products (steps C1–C7) | Merged schema `openbd_fusion.dbml` | XL |
| 6 | Customer payments and reminders | Paiement > Clients | L |
| - | **Milestone A: daily sales run fully in anvaya** | | |
| 7 | Purchasing and suppliers | Saisie/Gestion > Fournisseurs, Paiement > Fournisseurs | L |
| 8 | Stock | Articles > stocks, movements, inventory | M |
| 9 | Jobs, sites and time (affaires, chantiers) | Modules Project, Operation, Time Tracking | L |
| 10 | General accounting | Comptabilité menu, entry generation, FEC | XL |
| 11 | Year-end closing and tax returns | Déclaration menu, VAT CA3, 2033, closing | L |
| - | **Milestone B: complete gestion commerciale + accounting** | | |
| 12 | Electronic invoicing (**deadline 1 Sept 2027**) | Factur-X, accredited platform | L |
| 13 | Statistics, history screens and dashboard | Statistiques menu, historiques | M |
| 14 | Platform features | Users/rights, attachments, tasks, CSV import/export, multi-company | M |
| 15 | Additional modules | Lead, Subscription, Expense, Support, Label, currencies, analytics, SEPA | L |
| 16 | *Optional* - Payroll | Paye menu, DSN | XL |
| 17 | *Optional* - POS / till | Vente comptoir, Caisse | L |

### 0. Technical foundation
- GPL setup (see Principles).
- Reusable **list screen**:
  - multi-criteria search and date-range filter
  - sorting, show/hide columns (saved), totals
  - export to CSV/XLSX
  - row actions
- Reusable **form page**, and a **line-item grid** for documents (title and subtotal rows, keyboard entry).
- Shared Rust helpers: numbering sequences, document links, audit fields, soft delete.
- **Backup and restore** using SQLite's backup API, with an offer to back up when the app closes.
- Move the E2E driver into the repo (`e2e/`).
- New sidebar menu tree mapped to OpenConcerto's menus (replaced on 2026-12-13 by anvaya's own menu by domain: see [docs/menu.md](docs/menu.md)).
- Reference: `OpenConcerto/src/org/openconcerto/sql/view/list/IListe.java`.

### 1. Company and settings
- Company record: legal details, logo, IBAN, SEPA creditor ID (ICS).
- Fiscal year (exercice).
- Numbering format for each document type.
- VAT rates and their accounts.
- Payment methods and terms (days, end of month, holdback), banks, countries, currency.
- French chart of accounts (PCG) seed data.
- Default accounts (OpenConcerto's `PREFS_COMPTE`).
- Business-document preferences: quote validity, deposits, fiscal stamp.
- Replaces the mock Paramètres page.
- References: `erp/preferences`, `SocieteCommonSQLElement`, `NumerotationAutoSQLElement`.

### 2. Clients, suppliers, contacts
- Extend clients:
  - edit and archive
  - detail page with tabs
  - multiple addresses (head office, billing, delivery)
  - payment terms, credit limit and blocked flag
  - accounting account 411 created automatically
  - accounting category and price list
  - email templates
- Suppliers, with the same pattern: 401 account, pickup address.
- Supplier contacts, administrative contacts, salespeople.
- **Done (2026-12-10).** Accounts are auxiliary: shared 411 / 401 account + the client or supplier code (CLI…, FRS…).
  Moved to later phases: email templates → 5, salesperson targets → 13, administrative contacts → 16.
  Blocked flag, alert and credit limit are stored now and enforced on documents in phase 4.

### 3. Catalogue (Bibliothèque)
- Items:
  - family tree, units
  - purchase price, sale price, margin, VAT
  - service vs product, barcode, accounts, main supplier
- **Bill of materials / composite items (ouvrages):** materials + labour, which carpentry quotes need.
- Price lists: quantity prices, client prices, promotional prices; supplier items.
- Later or optional: variants, translations, eco-contribution.
- Replaces the mock Bibliothèque.
- **Done (2026-12-10).** Ouvrages priced by default as the sum of their components (or cost × coefficient, or fixed), nested ouvrages, waste %.
  All pricing features: price-list prices, quantity breaks, dated promotions, client discounts (item or family), supplier prices (main supplier gives the cost).
  Price proposal for documents: the best price wins, discounts never add up (`docs/prix.md`). A new database gets a starter carpentry catalogue.
  Still to do later: metric pricing on lines (price per m² × L × l), variants, translations, eco-contribution, supplier price history, bulk price updates.

### 4. Sales: document engine and sales chain
- Shared engine:
  - header + lines
  - totals calculator (discounts, VAT per rate, shipping and fees)
  - statuses
  - **transfer** from one document to the next, with partial delivery/invoicing and backorders
  - locking once a document is issued
- **Devis:** Tous / En attente / En cours / Accepté / Refusé, with validity date and deposit.
- **Commande client:** statuses and a billing schedule.
- **Bon de livraison:** with backorders.
- **Facture:**
  - deposit, **progress (situation)** and balance invoices
  - holdback (retenue de garantie)
  - forecast invoices
- **Avoir** (credit note).
- Replaces the mock Devis.
- References: `erp/core/sales/*`, `erp/injector/*`, `TransfertBaseSQLComponent`.
- Delivered in three reviewed steps: **4A** shared engine + Devis, **4B** orders + delivery notes, **4C** invoices + credit notes.
- **4A done (2026-12-10).**
  - One pair of tables for all five types (`documents_vente`, `documents_vente_lignes`) plus a VAT summary (`documents_vente_tva`), migration 0007. SQL triggers make an issued invoice or credit note unchangeable.
  - Engine: VAT grouped by rate id (two 0 % rates stay separate), imposed amounts and deposit deductions, holdback and net to pay, cumulative progress amounts (`docs/calculs.md` rules 7–10).
  - Line VAT: category-imposed rate > client's rate > item's rate > company default. Prices: best catalogue price for the client.
  - Quotes: numbered at creation; En cours → (finalise) En attente → Accepté / Refusé, « Expiré » shown after the validity date; reopen, duplicate, delete while nothing was made from it. Legal mentions computed live, frozen at finalisation (reduced-VAT certification wording, insurance, mediator, waste, deposit, off-premises).
  - Blocked clients cannot get a new document; a client's own deactivated price list, salesperson or payment term stays accepted.
  - Menu: Saisie › Devis and Gestion › Liste des devis. The dashboard keeps its mock data until phase 13.
  - Deferred to 4C as planned: issuing, invoice mentions, `compte_vente_ligne`. Not done: live mention preview in the editor (the editor shows the warnings; the full mentions appear on the saved quote).
- **4B done (2026-12-11).**
  - Orders (commandes clients) from an accepted or waiting quote (accepted on the way; one active order per quote) or entered directly. States: En cours, Clôturée (remaining quantities dropped), Annulée (only with no delivery note); delivery progress computed (Non livrée / Livraison partielle / Livrée / Sans livraison).
  - Delivery notes (bons de livraison): created from an order as a draft with what remains to deliver, or without an order. Brouillon → Validé, dévalider while the order is in progress. Over-delivery refused; a draft reserves its quantities; deleting it frees them.
  - Only goods are tracked (user decision): items of nature supply / product / ouvrage, and free lines unless their unit is an hour, a day or a flat rate. Labour, services and subcontracting never go on a delivery note.
  - Backorders are computed, never stored: Gestion › Articles › « Liste des éléments en attente de livraison » (`customer.order.waiting`). OpenConcerto's « Liste des reliquats de BL » is about missing kit components and stays hidden until stock (phase 8).
  - Order lines already delivered keep their item and unit, can't go below what's delivered and can't be deleted; a linked document can't change client.
- **4C done (2026-12-11). Phase 4 is complete.**
  - Migration 0008 (schema v8): `contrat_id` on documents (the quote or order being invoiced), fixed-amount deposits, one full cancellation per invoice, unique situation numbers per contract, billing schedule table `echeances_facturation`.
  - Invoices are drafts without a number until issued. Issuing (`ventes/emission.rs`, one transaction) checks the date (not in the future, not before the last issued document, not in a closed fiscal year), the company identity, the client's billing address and blocked flag, then takes the gapless number (`F{AAAA}-{N:5}`, `AV{AAAA}-{N:4}`), sets due dates, type of operation and the sales account of each line (`compte_vente_ligne`; 4191 for deposits and deductions), and freezes mentions and issuer. The triggers then lock it.
  - Invoicing (`ventes/facturation.rs`): validated delivery notes of one client together; a quote or an order by quantities, deposit (% or fixed TTC amount, one line per VAT rate), progress (cumulative % per line) or balance. A contract is invoiced either by quantities or by progress, never both. Draft invoices reserve, like draft delivery notes. Deposits are deducted in full (exact HT and VAT per rate) on the invoice that completes the contract. Holdback comes from the quote or order.
  - Credit notes always come from an issued invoice: full cancellation (invoice shown « Annulée », its quantities and delivery notes invoiceable again) or partial per line, capped by what is left to credit.
  - Billing schedule tab on quotes and orders, forecast invoices (drafts linked to a schedule row), Gestion › Échéancier de commandes clients and Liste des factures prévisionnelles.
  - Invoice mentions: deposit / situation references, delivery date, type of operation, client SIREN, VAT-on-debits option, deposits deducted, holdback (law 71-584, release date), due date, penalties, €40 fee for business clients, reduced-VAT certification (from the signed quote, or the official invoice wording).
  - Not done: payment status (phase 6, in a separate table because issued documents are locked), the outstanding balance only counts invoices minus credit notes until payments exist.

### 5. Printing, PDF and email
- **Engine: Typst built into the app** (user decision, 2026-12-11). Every document is a PDF/A-3b; issued invoices and credit notes are rendered once at issue and archived in the database.
- Rebuild the sales templates using OpenConcerto's layouts from `Configuration/Template/Default`:
  - Devis, CommandeClient, BonLivraison, VenteFacture, VenteFactureSituation, Avoir
  - plus a reusable letter layout for phases 6 and 14.
- Preview, print (through the PDF viewer), output folder per document type, document version history.
- Email **through SMTP** with a password (stored in Windows Credential Manager): OpenConcerto only opens the local mail client. No OAuth for now.
- Email templates per document type, with placeholders (moved from phase 2; OpenConcerto `MODELE_EMAIL`).
- **Factur-X EN 16931** as true PDF/A-3 on every issued invoice and credit note.
- Delivered in three reviewed steps: **5A** rendering, preview, storage; **5B** Factur-X; **5C** email.
- Moved out (user decision): reminder letters Relance 1–3 → phase 6; free letters (Courrier) → phase 14; silent printing to a chosen printer with a number of copies → later.
- **5A done (2026-12-11).**
  - Typst 0.15.1 built in (`src-tauri/src/impression/`, templates `src-tauri/modeles/`, Inter fonts `src-tauri/polices/`). PDF/A-3b, same bytes for the same data. Rules in `docs/impression.md`.
  - Layouts for quotes (PROJET watermark until finalised, « Bon pour accord » box, CGV page), order acknowledgements, delivery notes (no prices), invoices (deposit, progress with cumulative columns, balance with deposits deducted, holdback, net to pay, RIB) and credit notes. Address block placed for right-window envelopes.
  - Migration 0009: archive table `documents_fichiers` (one copy per distinct version). An invoice or credit note cannot be issued without its PDF, rendered inside the issue transaction; it never changes afterwards. Quotes store a version at finalisation; « Enregistrer le PDF » stores one too. The issuer frozen on the document now includes the printed bank.
  - Copies in `Documents\anvaya\<Type>\<année>\` (an existing `Documents\anvaya` keeps being used) (folder and automatic copy in Préférences › Documents, with CGV per type and RIB on invoices).
  - Preview in the built-in WebView2 PDF viewer (protocol `apercu`), which prints; « Ouvrir dans le lecteur PDF »; « Fichiers » tab with the archived versions.
  - Fixed: an older progress invoice reprinted after later ones showed wrong « déjà facturé » columns (now read from its own frozen lines).
- **5B done (2026-12-11).**
  - Every issued invoice and credit note is a Factur-X EN 16931 PDF/A-3 (`factur-x.xml`, relation Alternative, `fx` XMP), built at issue with `en16931` / `en16931-formats` 0.13.0 (`src-tauri/src/impression/facturx.rs`). A rule failure refuses the issue in French without consuming a number; drafts show the same points as warnings. Mapping and French choices in `docs/facturx.md`.
  - Migration 0010: UN/ECE unit codes on units, e-invoicing VAT category and VATEX exemption code on VAT rates and accounting categories (autoliquidation AE / VATEX-FR-AE, intra-EU K, export G). Country names mapped to ISO codes (`commun/pays.rs`). The company VAT number is now required to issue (except VAT franchise).
  - French choices: deposit invoice 386; deposits deducted as negative lines with BG-3 references; progress invoices 380; holdback as a note (amounts unchanged); franchise E + VATEX-FR-FRANCHISE.
  - `npm run verifier:facturx` validates every sample case with the official Mustang validator (all valid).
- **5C done (2026-12-11).** Phase 5 is complete.
  - Sending through SMTP with `lettre` 0.11.26 (`src-tauri/src/email/`): SSL (465), STARTTLS (587), or no encryption for a server on this computer only. French error messages (login refused, connection refused, port/encryption mismatch, address refused). Guide in `docs/email.md`.
  - The password is kept in Windows Credential Manager (`keyring-core` + `windows-native-keyring-store`), never in the database; tests and e2e runs use an in-memory store.
  - Migration 0011: email settings, templates per document type (5 delivered, placeholders checked at save), send log `envois_email` (never modified or deleted).
  - « Envoyer par email » on quotes awaiting answer or accepted, orders, validated delivery notes, issued invoices (not cancelled) and credit notes. Recipient proposed from the document contact, then the main contact, then the client; the attached PDF is the frozen original for issued invoices and credit notes. Every attempt is logged (« Fichiers » tab); successful sends also go to the history.
  - Préférences › Email (presets for common providers, test email) and Structure › Modèles d'email.
  - Fixed on the way: after a refused save, a server error stayed on its field even once the cause was corrected in another field, so « Enregistrer » did nothing. Every form now clears server errors before saving again (`effacerErreursServeur`).

### C. Catalogue v2: complex articles and configurable products (inserted before phase 6)
- **Goal (user request, 2026-12-11):** replace the catalogue structure with the merged schema `openbd_fusion.dbml` (user's files in `Downloads\hpv5.tradecore-tableur_exp\`) so anvaya handles every kind of article, including complex and configurable products.
- **Decisions:**
  - unit prices in the new tables in 1/10 000 € (totals in centimes);
  - coefficients in thousandths;
  - formulas written in everyday units (2,5 u; 12,50 €; 10 for 10 %; dimensions as entered), converted at the edges;
  - order: foundation → expressions → pricing → article data → supplier catalogues → configurator;
  - the starter catalogue gains properties, a dimension grid, an eco-contribution and a configurable window.
- **Adaptations of the DBML:**
  - anvaya constraints kept (NOCASE codes, range CHECKs, nature list);
  - `mode_prix = 'composants'` → `type = compose` + `prix_compose = somme_composants`;
  - the cost of a composed article stays the sum of its components;
  - eco-contribution and free quantities are sub-lines through a new `ligne_rattachee_id` (not `ligne_pilote_id`, which is the contract line);
  - client conditions keep « best price wins »;
  - `prix_particuliers` rows without a price list become barèmes in C3.
- **Steps** (each with its own detailed plan, reviewed):
  - **C1** Foundation (migration 0012): rebuild families, articles, components; create the catalogue tables empty; own catalogue « Mes articles »; `statut`, `type`, `prix_compose`, `pas_quantite`; line columns `configuration` and `ligne_rattachee_id`. No behaviour change.
  - **C2** Expression language (`src-tauri/src/expression/`): parser, checking against the catalogue dictionary, evaluation with exact decimals and NULL rules; `champ-expression` field; `docs/expressions.md`.
  - **C3** Pricing v2: inherited settings (article → family → parents → linked family), barèmes and grids, « Prix sur demande », cost order, price rules; migration 0013 for `prix_particuliers`.
  - **C4** Article data: properties, references, media, associations, eco-contribution; attached sub-lines through the whole sales chain, calculation engine, printing and Factur-X. Delivered in two reviewed steps (user decision, 2026-12-11): **C4a** article data; **C4b** sub-lines on documents (eco-contribution never discounted, free units as a 0 € line « dont N offert(s) » from the rule action `quantite_offerte`, mandatory/suggested linked items).
  - **C5** Supplier catalogues: CSV import and re-import, linked families, supplier discounts, cross-catalogue search on quote lines.
  - **C6** Configurator engine and administration: questions, answers, variables, models, steps, sub-products, rules; « Essayer »; sample window.
  - **C7** Configured products in quotes: wizard on the line, configuration JSON, sub-lines, quote validation rules, transfers, printing. Delivered in two reviewed steps (user decision, 2026-12-12): **C7a** configured lines through the sales chain; **C7b** quote-validation rules, the drawing on the PDF, « Fichier » answers.
- **C1 done (2026-12-11).** Schema v12 (migration `0012_catalogue_v2.sql`).
  - Families, items and components rebuilt into their final shape (ids kept); `catalogues` with the own catalogue « Mes articles »; the 28 other catalogue tables created empty with their constraints; document lines gained `configuration` and `ligne_rattachee_id` (ADD COLUMN, locks untouched).
  - Existing data: archived items → `statut = 'archive'`; ouvrages → `type = 'compose'`; « sum of components » → `prix_compose = 'somme_composants'`; family codes `FAM` + id (editable). `prix_particuliers` unchanged (C3).
  - No behaviour change, checked against a v11 database and results frozen from the code before the update (34 evaluations, 816 price proposals, a quote): identical. Rules and table map in `docs/catalogue.md`.
  - Visible changes: a Code column and field in Structure › Familles d'articles (built from the name when left empty).
- **C2 done (2026-12-11).** Expression language in `src-tauri/src/expression/` (no migration; schema stays v12).
  - Parser with French errors and the faulty part; checks at save against the catalogue (`Dictionnaire::du_catalogue`): unknown code with « Vouliez-vous dire … ? », unknown answer code, types, result expected by the field (`Usage`); exact decimal evaluation with the DBML NULL rules, completed in `docs/expressions.md`.
  - User decisions: everyday units (conversions in `expression::unites`, prices rounded to 1/10 000 €); decimals with a point (`1,5` refused with a hint, even inside a function).
  - Commands `verifier_expression` and `essayer_expression`; reusable form field `app-champ-expression` (checks while typing); new page Aide › Formules de calcul (guide, carpentry examples, live try with test values).
  - 149 shared cases in `fixtures/expressions/cas.json`.
- **C3a done (2026-12-11).** Schema v13 (migration `0013_baremes.sql`).
  - User decisions: between applicable sale barèmes the **lowest** price wins; barèmes and grid lines may be a **percentage** of the base price (`remise` columns, extension of the DBML); C3 split into C3a / C3b.
  - Engine `catalogue/tarification.rs` (fixed price for `prix_pour` units, %, quantity grids evaluated with the C2 language, minimum price, dates; purchase barèmes give the cost by priority) and inheritance `catalogue/heritage.rs` (mode, coefficient, VAT from the family chain). `proposer` rebuilt on top: start (price list or base), client discount, best barème, lowest net wins; « Prix sur demande » when there is no price (lists, item page, simulator, quote line warning).
  - Migration: price rows « pour tous les clients » became barèmes (same order and labels, percentages kept); `prix_particuliers` now holds price lists only; families with a coefficient got the mode « coefficient ». The phase-5 update test still gives the same 816 proposals.
  - Screens: item form (inherited mode and VAT, optional price, « Prix pour tous les clients » and « Barèmes d'achat » editors, « Listes de prix »), item page (barèmes, cost source, inherited values), family form (« Mode de prix »), Tarifs et promotions (barèmes). Sample data: « Tablette chêne massif sur mesure » (quantity breaks, minimum price), a launch promotion on the lasure, a purchase barème on the MDF, VAT 20 % on top-level families. Rules in `docs/prix.md`.
- **C3b done (2026-12-11).** No migration (schema stays v13).
  - User decision (rules): `fixer_prix` replaces the base price for the sale (% barèmes, price lists and the client discount then apply to it); discount rules are one more candidate, the lowest wins, never stacked with other discounts; several discount rules combine (% multiplied, then amounts, never below 0).
  - Language: `article.famille`, `article.familles` (list of the family chain) and `article.nature`; in a grid condition « égal » on a list means « contains ».
  - Engine `catalogue/regles.rs` (event `calcul_prix`; a rule that cannot be computed is skipped). `proposer` keeps its output; new command `detailler_prix` gives every candidate and the rules applied. Phase-5 update test unchanged.
  - Screens: Structure › Règles de prix (list, form with checked condition and value, examples, activate/deactivate, history); « Grille à conditions » in the barème editor (conditions on any reference, price / % / formula, priority) with checks at save; the item page lists grid lines in plain words; the simulator shows « Pourquoi ce prix ? »; Aide › Formules lists the new references.
  - Sample data: rule « Vis inox : −10 % dès 10 boîtes ».
  - Not yet: test values in the simulator for dimensions and answers (C6/C7), `fixer_prix` pointing at a barème in the screen, `quantite_offerte` (C4).
- **C4a done (2026-12-11).** Schema v14 (migration `0014_donnees_articles.sql`: shared eco scale `eco_contributions`; the empty `articles_eco_contributions` and `medias` rebuilt).
  - User decisions: shared eco-contribution scale (extension of the DBML); media stored in the database (10 MB per file, deduplicated, web links allowed); free units in C4b as a 0 € line.
  - Properties: Structure › Propriétés des articles (types texte / nombre / oui-non / date / liste, unit, bounds, format, default, filterable, « obligatoire dès qu'une famille l'attend »; list values written by id; code, type and deletion refused while in use or read by a formula; reserved codes refused); family « Propriétés attendues » inherited by sub-families; article form « Caractéristiques » (expected first, mandatory only where a family expects them); `article.<code>` now gives the real value in grids and rules; Bibliothèque filters and hidden columns for filterable properties.
  - References (barcode + manufacturer / old code / secondary EAN), searched in the Bibliothèque and on document lines; linked items (« Articles liés » and « Lié depuis »); media tab (images served by the asynchronous `media` URI scheme, main image in the header and the list, documents, links, roles, history).
  - Eco-contribution: Structure › Barème éco-contribution (route for `product.ecotax`); per filière on an article (scale line, amount or formula); outside price and margin; « somme des composants » sums the components (× quantity × waste); shown on the article page and in the simulator. Sample data: 3 properties, 3 scale lines (indicative), values on 11 wood items, references, 2 linked items, eco on TAB-CHE-SM only.
  - Checks: 166 Rust tests, 121 frontend tests, e2e 515/515 (new scenario `54-donnees-articles`). The phase-5 update test is unchanged.
- **C4b-1 done (2026-12-11).** Schema v15 (migration `0015_sous_lignes.sql`: column `rattachement` with `ligne_rattachee_id`; lock triggers untouched).
  - User decisions: eco-contribution always a separate sub-line (paid + free units, never discounted, parent's VAT, « dont éco-contribution x € HT (y € TTC) » in totals); mandatory linked item attached and following the quantity; other linked items suggested in the editor; free units as a 0 € line recomputed when the quantity changes; C4b split in two (C4b-1 quotes and orders, C4b-2 rest of the chain).
  - Rule action `quantite_offerte` (fixes a latent bug: such a rule made every price proposal fail); engine flag `hors_remise` (Rust + TS + shared cases, `docs/calculs.md` rule 12); preparation returns sub-lines, suggestions and warnings; saving by position (`rattacheeA`), server-side alignment, structure checks, cascade with « check everything, then delete »; quote → order keeps the groups.
  - Editor: indented read-only sub-lines, group moves/deletes, live eco sync, recompute of free units and mandatory quantities, suggestions panel, declined offers; read view and prints (« ↳ », « Remise (hors éco-contribution) »). Sample: MEL-TER-27 requires LAM-MEL-45 × 0,4.
  - Until C4b-2: a document with sub-lines cannot become a delivery note or an invoice (clear message).
  - Checks: 173 Rust tests, 128 frontend tests, e2e 540/540 (new scenario `72-sous-lignes`); phase-5 update test unchanged.
- **C4b-2 done (2026-12-11).** No migration (schema stays v15).
  - User decisions: free units are goods you enter (proposed with what remains, capped; leftovers go out detached as « <article> - N offert(s) » at 0 €); the éco-contribution always follows the delivered/invoiced articles + free units; partial credit notes: eco follows quantities (returns), pro rata for progress invoices, deleted from the credit note for a commercial gesture; eco posted to its line's sales account.
  - Shared builder `rattachement::reprendre` (+ `concatener`) used by every transfer (delivery note, invoice by quantities, from delivery notes, progress/balance, billing schedule, both credit notes); detached sub-lines; eco on delivery notes in data only (hidden on the printed note, out of delivery tracking).
  - Invoicing: eco lines "derived" (never left to invoice alone); 0 € lines don't keep a contract unfinished (deposits deducted on the last priced invoice); contract amount discount pro rata of the discountable base (docs/calculs.md rule 13); deductions removed with positions kept; credit-note eco `eco_creditee` (Rust + TS + shared fixtures `fixtures/calcul/eco-avoirs.json`, rule 14); 0 € lines capped in quantity on credit notes.
  - Issue: eco ignored in the operation category, posted to its parent's account. Factur-X: BT-93 without eco, BT-127 notes on sub-lines; Mustang samples 14-eco-remise and 15-avoir-eco valid (12/12).
  - Screens: sub-line quantities editable on delivery notes, invoices, credit notes (eco computed; deletable only on credit notes); protected groups; mandatory items follow their line pro rata of a reference pair (fixes the C4b-1 rounding drift); sub-lines prepared on delivery notes and free invoices; progress table shows sub-lines (eco % follows) and the contract % discount.
  - Checks: 179 Rust tests, 139 frontend tests, e2e 568/568 (new scenario `74-sous-lignes-chaine`; 72 ends on « Créer le bon de livraison »; 20-clients first check made robust); phase-5 update test unchanged.
- **C5a done (2026-12-12).** Schema v16 (migration `0016_catalogues_fournisseurs.sql`: `catalogues.reglages_import` and `famille_liee_id`, tables `catalogues_imports` and `articles_importes`, index `articles_unite`).
  - User decisions: Excel/CSV import with mapping remembered per catalogue and FAB-DIS columns pre-mapped (no FAB-DIS eco/PATCH/CNR); supplier items sell at the public price, a linked own family gives coefficient, VAT and accounts; cost = public price × (1 − supplier discount, nearest family else catalogue); supplier items used directly (C5b); items missing from a re-import archived (« Fichier partiel » option); C5 split in C5a / C5b.
  - Rust: `catalogue/tarif_fournisseur.rs` (pricing with explanation), `catalogues.rs` (CRUD, discounts and links per family/catalogue, deletion guard), `articles_fournisseurs.rs` (server-paged search, read-only item page), `import/` (file reading: signature-based format, encoding and separator detection, xlsx streamed with calamine 0.40; French values; FAB-DIS and alias mapping; preview with line-numbered errors; one-transaction import after an `avant-import-` backup; history, remembered settings, audit). Own-catalogue loads filtered (`Catalogue::charger_au`, `Familles::charger`); supplier items/families read-only everywhere; temporary C5a refusals in quote preparation and the price simulator.
  - Front: Gestion › Articles › « Catalogues fournisseurs », catalogue page (Articles / Familles et remises / Imports / Informations), import wizard, read-only item page, Bibliothèque catalogue selector, supplier page card, « Avant import » backups; family tree linear and generic.
  - Checks: 199 Rust tests (incl. a 20 000-item catalogue isolated from « Mes articles »), 143 frontend tests, e2e 599/599 (new scenario `56-catalogue-fournisseur`), Factur-X samples unaffected; phase-5 update test unchanged.
- **C5b done (2026-12-12).** No migration (schema stays v16). C5 is complete.
  - User decisions: one grouped list in the Code cell (quote lines and ouvrage composition): own items first, instantly; from 3 characters the active supplier catalogues' items below, grouped per catalogue with their price; client discounts and price rules reach supplier items through their linked family. Plan choices: VAT linked family → file → line rule; accounts category → linked family → fourniture default; price frozen on document lines while ouvrages follow imports; linked items stay own-only; a deactivated catalogue only leaves the search.
  - Rust: supplier items in the catalogue evaluation (`Catalogue.fournisseurs`, `ajouter_fournisseurs`, rule context with supplier + linked family codes, `taux_tva_article`); quote preparation, simulator, client discounts (`remise_pour` climbs the linked family), issue accounts and the « prix sur demande » warning accept them (C5a guards removed); search `chercher_articles_lignes` (active catalogues and items, exact code first); supplier components in ouvrages (active item and catalogue for a new component); supplier item page « Utilisé dans »; import preview and summary list the ouvrages whose components get archived.
  - Front: shared `recherche-articles.ts` (merge and group, debounced latest-only server search) in the line grid and the component picker; known supplier items in `CatalogueService` for live composition totals; supplier badge and link on the ouvrage page; « Utilisé dans » and the price simulator on the supplier item page; ouvrage warning in the import wizard.
  - Checks: 200 Rust tests (3 new: ouvrage with a supplier component through re-imports, quote line with linked-family VAT / client discount / rule / sur demande / accounts, cross-catalogue search), 147 frontend tests, e2e 634/634 (new scenario `78-articles-fournisseurs-devis`, after 75); phase-5 update test unchanged.
- **C6a done (2026-12-12).** Schema v17 (migration `0017_configurateur.sql`: `modeles_configuration.dessin` aucun | menuiserie, unit `mm`).
  - User decisions: « something like windows24 » → live to-scale drawing + answer tiles with their surcharge; C6 split C6a (engine + wizard + sample) / C6b (administration screens); the artisan configures, with a « Mode client » switch (hides cost, margin, bill of materials); the sample window is priced by a width × height grid plus option barèmes.
  - Rust `configurateur/`:
    - one command `evaluer_configuration` returns the whole screen state: steps and question states, errors, blocks, warnings, notices, price and client proposal, delay, line text and description, bill of materials, drawing data, JSON copy for C7;
    - evaluation: defaults and series answers, `fixer_reponse` / `visibilite` / `disponible_si` passes until stable (contradicting rules reported), variables in their order of precedence, sub-products with `parent.` and `slot[n]`, validation, `bloquer` / `avertir`;
    - price: base in the context of the answers (grids on the dimensions, components with formula quantities, `inclure_si`, removable components), answer barèmes against the series answer, sub-products, `ajouter_article`; cost, margin, eco, delay;
    - client proposal through `detailler_configure` (configured price as base);
    - `{expressions}` line templates, drawing data from reserved `dessin_*` variables.
  - Sample « Fenêtre bois sur mesure » (`donnees/configurateur-exemple.json`): installed in a new database and on demand.
  - Front:
    - `app-configurateur` wizard (step pills, tiles with photo / opening pictogram / sash count / colour swatch, number fields with bounds, locked answers, sash tabs, « Récapitulatif » with print);
    - `app-dessin-menuiserie` (frame, sashes, transom, symbols, glazing bars, handle, dimension lines, inside / outside view, clickable sashes);
    - Gestion › Articles › « Produits configurables » and `/bibliotheque/:id/configurer`;
    - Bibliothèque badge « Configurable » and « Sur mesure ».
  - Until C7: a configurable article is refused on quote lines; « Tarifs et promotions » leaves out its barèmes.
  - Checks: 205 Rust tests, 155 frontend tests, e2e 679/679 (new scenario `80-configurateur`; scenario 50 now counts 38 starter articles); phase-5 update test unchanged.
- **C6b-1 done (2026-12-12).** No migration (schema stays v17).
  - User decisions: C6b in two reviewed steps (C6b-1 dictionary, variables, model editor and checks; C6b-2 per-article settings, width × height price matrix, duplicate / export / import); per-article settings in the model editor; models shareable.
  - Rust `configurateur/`:
    - `questions.rs`: dictionary saved by id; answers with a fixed or formula price (standalone barème), image (media library, orphans removed), drawing fields written to the reserved `dessin_*` variables (created on first use), other variables.
    - `variables.rs`: reserved drawing variables with a fixed type.
    - `modeles.rs`: steps and slots in one ordered list, step questions, rules ordered by priority, line text, drawing checklist, activate / delete.
    - `usages.rs`: one list of formula columns, checked against the schema by a test.
    - `controles.rs`: formulas and templates checked against the model's dictionary, lowercase codes.
  - Guards: questions, answers, variables and models in use are never renamed or deleted silently (message with an example). `SaisieArticle.modele_configuration_id` links an article to an active model. The properties guard now also scans the configurator's formulas.
  - Front:
    - Structure › « Questions du configurateur » (list + form with answer cards: price, image, « Dessin » block, other variables, live tile preview; « Utilisée dans »);
    - Structure › « Variables du configurateur »;
    - model editor `/configurateur/modeles/:id` (tabs Étapes with drag and drop, Règles, Texte et dessin, Essayer);
    - « Nouveau modèle » and the models list on « Produits configurables »;
    - « Modèle de configuration » in the article form.
  - Checks: 210 Rust tests (5 new for the administration, incl. the sample rebuilt through the editor at the same 870 €), 159 frontend tests, e2e 701/701 (new scenario `82-configurateur-modeles`); phase-5 update test unchanged.
- **C6b-2 done (2026-12-12).** No migration (schema stays v17). C6 is complete.
  - User decisions: export = the model and its articles (questions with images, variables, child models, rules; each article using the model with its price table, cost formula and settings; referenced articles created on import when missing); import conflicts refused with the list of differences, nothing imported.
  - Rust `configurateur/`:
    - `reglages.rs`: per-article settings over the whole model tree (bounds, default, limited list, series answers, own fixed or formula prices as standalone barèmes, variable values), errors by path;
    - `grille.rs`: width × height table with « up to » limits stored as one sale barème (`largeur ≤ L`, `> previous L`, same for `hauteur`), empty cell = sur demande, cost formula as a purchase barème; reads the old `entre` grids; any other sale grid is reported, never overwritten;
    - `partage.rs`: `FichierModele` (`anvaya-configurateur` v1), export (model tree, questions, images in base64, variables named or computed for the drawing, referenced articles and families, products), all-or-nothing import (reuse by code, conflicts listed, rule names « (2) », formulas checked), duplicate (« _COPIE », « (copie) »);
    - the sample `donnees/configurateur-exemple.json` converted to this format and installed through the import (same data and prices; series answers are its article settings).
  - Front:
    - model editor tabs « Articles » (settings by step) and « Prix » (table with editable limits, add / remove bands, paste from a spreadsheet, cost formula), one article picker for Articles / Prix / Essayer, leave guard and confirmation when switching article;
    - « Importer un modèle… », « Dupliquer » and « Exporter… » on Produits configurables;
    - `core/configurateur/{grille,reglages}.logique.ts`.
  - Checks: 214 Rust tests (4 new: settings, table, export / import / conflicts, duplicate), 168 frontend tests, e2e 723/723 (new scenario `84-configurateur-articles`); phase-5 update test unchanged.
- **G1 done (2026-12-12): configurator for any product.** Schema v18 (migration `0018_produits_generiques.sql`: `questions.reponses_si`, `questions.famille_id`, `questions_reponses.prix_article`, `questions_reponses.quantite`, unit `cm`).
  - User decisions: the whole app becomes trade-neutral, configurator first (G1), app next (G2), then C7; no picture for non-joinery products (tiles and recap; the joinery drawing stays); catalogue answers as a synced copy with « Mettre à jour depuis la famille »; samples « PC assemblé » and « Vélo sur mesure » on demand; for G2: a new display name decided later, building-trade mentions by company activity, starter catalogue chosen in the assistant.
  - Rust: answers priced at their article's catalogue price, quantity formulas (price, cost, eco, bill of materials, « × 2 »), « Réponses proposées si » with `reponse.<propriété>` (overlay context, typed only there; `reponse` reserved), archived articles' answers not offered, tile image from the article, family sync at question save, shared format 2 (properties, family parents, new answer fields; format 1 still read), samples `configurateur-pc.json` and `configurateur-velo.json` with `lister_exemples_configurateur` / `installer_exemple_configurateur(exemple)`.
  - Front: question form (family, filter, « Prix de l'article », quantity, « Vignette » vs collapsed « Dessin de menuiserie »), wizard (quantity on tiles, search above 12 answers), « Ajouter un exemple » menu, neutral wording in the model editor, the « Prix » tab and Aide › Formules.
  - Checks: 218 Rust tests (4 new: PC, bike, family sync and checks with 200 answers, format 2), 171 frontend tests, e2e 740/740 (new scenario `86-configurateur-produits`); phase-5 update test unchanged.
- **G2 done (2026-12-12): trade-neutral app.** Schema v19 (migration `0019_activite.sql`: `societe.activite`, existing databases « travaux »). G is complete.
  - User decisions: new display name decided later, gathered in one place (internal ids unchanged); building-trade mentions by company activity; starter catalogue chosen in the setup assistant.
  - Rust: `application.rs` (`NOM`, `SLOGAN`, guard test against `tauri.conf.json`, `index.html`, `application.ts`); `Societe.activite` + `travaux()`, `EtatConfiguration.activite`; mentions by activity (works dates, site address « Lieu de livraison / d'intervention », waste, décennale wording, reduced-VAT certification on quotes and invoices, missing insurance), progress invoice title « Facture d'avancement » outside works (print, email, Factur-X); new quotes get waste text and retention only for works; `catalogue/depart.rs` (`installer_catalogue_depart`: menuiserie, informatique, cycles); a new database starts empty.
  - Front: « Activité » in the company form (assistant step 1 and Paramètres › Société), `core/parametres/activite.ts` vocabulary (editor section and address, document page, address types, insurer label, Préférences › Documents), assistant step 4 « Catalogue de départ », Bibliothèque starters, name and tagline from `core/application.ts`, neutral texts (À propos, suppliers, APE, accounts, media role, properties, Mon Tableau sample data, README).
  - Checks: 221 Rust tests (3 new: mentions outside works, starters, name guard; plus company activity checks and existing database stays « travaux »), 174 frontend tests, e2e 754/754 (new scenario `88-activite`, scenario 05 with the starter step); phase-5 update test unchanged.
  - Docs: new `docs/activite.md`.
- **Renamed « anvaya » (2026-12-12).** User decisions: all lowercase; also the installer and Start-menu name (`productName`); PDFs go to `Documents\anvaya` on new installs, an existing `Documents\Carpentrius` keeps being used. Identifiers unchanged (`com.carpentrius.app`, `carpentrius.db`, keyring service, storage keys, crate and binary, `CARPENTRIUS_DATA_DIR`). Guard test extended to `productName`.
- **Identifiers renamed too (2026-12-12).** User decision: no « carpentrius » left. `com.anvaya.app`, `anvaya.db`, keyring service « anvaya », storage keys `anvaya.`, crate `anvaya` / `anvaya_lib`, npm and Angular project `anvaya`, `ANVAYA_DATA_DIR`, `ANVAYA_ECHANTILLONS_DIR`, configurator format `anvaya-configurateur`, PDF identifier `anvaya/<type>/<id>`.
  - Migration on first launch (`ancien_nom.rs`): `%APPDATA%\com.carpentrius.app` moved to `com.anvaya.app` (merged without overwriting if it exists), WAL checkpointed then `carpentrius.db` renamed `anvaya.db`; `Documents\Carpentrius` renamed `Documents\anvaya`. Old `carpentrius-configurateur` files still import. Not migrated (user choice): the saved SMTP password, typed again once.
  - Checks: 5 new Rust tests (`ancien_nom`: takeover with data only in the WAL, merge, already migrated, nothing to do, documents folder) and 1 for the old configurator format; guard test asserts `com.anvaya.app`.
- **C7a done (2026-12-12): configured products on document lines.** Schema v20 (migration `0020_lignes_configurees.sql`: sub-line role `ajout_configuration`, triggers checking `configuration` is JSON and only on item lines; 0015's role triggers replaced, no table rebuild).
  - User decisions: articles added by configuration rules (fitting hours…) are **separate sub-lines** priced like any article (own discount and sales account), outside the product price; quote-validation rules will read line and document figures; the joinery drawing will be printed; C7 split into C7a / C7b, « Fichier » questions in C7b.
  - Rust `configurateur/`: `Chiffrage.ajouts` (merged per article, quantities per product) and `eco` per filière (signed through sub-products, filières below 0 left out); `PrixConfiguration.{eco, ajouts}`; self-contained copy v1 (`saisie` as typed, ids, date, sub-products at every depth, added articles, eco, bill of materials, drawing); `client.tarif` now set in configuration rules.
  - Rust `ventes/`: `DemandeLigne.configuration` → `Preparation::configuree` (evaluated again, refused if incomplete; text, description, client proposal, configured cost, VAT; sub-lines eco, free units with the copy, added articles, mandatory links, suggestions); `configuration` on `SaisieLigne` / `Ligne`, read, written and copied by `copie_ligne` / `SaisieLigne::depuis` (every transfer, duplicate, re-save); checks at save (copy shape and size; a new line of a configurable article needs its copy; old lines untouched); `Rattachement::AjoutConfiguration` behaves like a mandatory item (structure, transfers, detachment, accounts) under a configured line; Factur-X note « Article ajouté par la configuration de la ligne N ».
  - Front: `app-configuration-ligne` (dialog: wizard with the document's client, price list, date and quantity; « Appliquer à la ligne » once complete; « Annuler » empties a new line), `app-recapitulatif-configuration` (read-only from the copy, drawing included); grid « Configurable » badge, « Configurer » / « Voir la configuration » actions, « Configuré » tag; editor apply / reopen on the summary / quantity changes send the answers; added lines follow the quantity like mandatory ones (`suitSaLigne`); read view « Voir la configuration »; wizard inputs `tarifId`, `etapeInitiale`, added articles shown apart.
  - Fixed on the way: a PDF with a delivery place different from the billing address (orders) failed to render (`d.libelle_lieu` instead of the camelCase `libelleLieu` in `document.typ`).
  - Checks: 232 Rust tests (5 new: configured-line preparation, save and checks, sales chain; delivery place and configured line printed with Factur-X; plus sub-line structure and copy assertions), 175 frontend tests, e2e 777/777 (new scenario `87-devis-configures`; 90 checks schema v20), Factur-X samples 13/13 (new `16-ligne-configuree`); phase-5 update test unchanged.
  - Docs: `configurateur.md` « On a document line (step C7a) », `prix.md`, `facturx.md`, `impression.md`.
- **C7b done (2026-12-12): quote-validation rules, joinery drawing on the PDF, « Fichier » answers.** Schema v21 (migration `0021_c7b.sql`: `parametres_documents.dessin_configures`, table `fichiers_configuration`). C7, and the catalogue v2 (C1–C7), is complete.
  - User decisions: margin references named like the app (`taux_marque` = margin ÷ selling price, `taux_marge` = margin ÷ cost); the drawing on quotes and orders with an on/off setting; file answers kept with the line, opened from the app, never emailed (the PDF prints their name).
  - Validation rules: `catalogue/regles.rs` (`RegleValidation`, event `validation_devis`, actions bloquer / avertir, message with `{formules}` checked at save, history `regle_validation`); references `ligne.prix_unitaire|remise|total_ht|taux_marque|taux_marge` and `document.total_ht|remise|taux_marque|taux_marge` (dictionary flag `validation`, reserved words `ligne` and `document`, `verifier_expression(validation)`); `ventes/controles.rs` evaluates per line (anything other than `document.`/`client.`, eco sub-lines skipped, « Ligne N : ») or per quote, with the configured answers of the copy; blocks refuse « Finaliser » and saving a finalised quote, `DocumentDetail.blocages` and warnings in `lire`. Front: Structure › « Règles de prix et de devis » with tabs Prix / Validation des devis (`regles-validation.component.ts`, examples), red « Bloquant » box, finalisation stopped on a block and confirmation listing the points of attention, Aide › Formules.
  - Drawing: `configurateur/dessin_svg.rs` ports the screen geometry (same constants and order of operations) and writes a print SVG (no classes, Inter, grey dimensions, 2 decimals, sanitised); shared cases `fixtures/dessin/cas.json` (6 cases, Rust + TS); printed under configured lines of quotes and orders (`LigneImprimee.dessin`, virtual `/dessins/<ligne>.svg`, longest side 45 mm), fallback without drawings then without the logo; `VERSION_MODELES` 2026.12-2. Fixed on the way: « poignée : aucune » drew a handle anyway (TS).
  - Files: `configurateur/fichiers.rs` (upload through `lire_fichier`, 10 MB, dedup by sha256 with refresh, open / save, startup cleanup of files no line references after 2 days); answers `{"fichier", "nom"}` parsed by `etat.rs` (name for formulas and the description), unknown files an error under the question, copy field `fichiers`; no default value for a Fichier question. Front: « Joindre un fichier… » / « Ouvrir » / « Retirer » in the wizard, « Fichiers joints » in « Voir la configuration ».
  - Checks: 239 Rust tests (7 new: rules saved and checked, quote checked line by line and as a whole with finalise / save refusals; shared drawing cases, print SVG; drawing on the PDF; file upload and cleanup; file answer through the chain), 182 frontend tests (6 shared drawing cases, file answers), e2e 801/801 (new scenario `89-regles-dessin-fichiers`; 90 checks schema v21; menu label), Factur-X 13/13 (new quote sample `17-devis-configure` with the drawing); phase-5 update test unchanged.
  - Docs: `prix.md` « Quote validation rules », `expressions.md`, `configurateur.md` (drawing on the PDF, « Fichier » answers), `impression.md`.
  - Note: run the frontend tests from PowerShell; under Git Bash, vitest can fail with « failed to find the runner » for every file.
- **G3 done (2026-12-12): building trades.** Schema v22 (migration `0022_metiers.sql`: `societe.metier`, `societe.autres_metiers`, table `societe_qualifications`; existing databases have no trade).
  - User decisions: a main trade plus other trades; new starter catalogues for the main trades, articles only (Électricité, Plomberie, Chauffage, Maçonnerie, Plâtrerie-peinture, next to Menuiserie); the trade suggests the APE code and the starters; qualifications printed on quotes and invoices; trade wording (intervention address, waste text).
  - Rust: `parametres/metiers.rs` (16 trades: APE, starter, intervention, waste text; `lister_metiers`); `Societe.{metier, autres_metiers, qualifications}` (cleared outside works, main not repeated, known codes, name required, ISO date); `EtatConfiguration.{metier, intervention}`; the assistant copies the trade's waste text into an empty Préférences › Documents text; mention `qualifications` in the footer of quotes and invoices (not credit notes), expired ones left out with a warning (`mentions::Contexte.date`); `exemple::installer_donnees` (any starter file, refused on code conflicts, properties / eco lines reused by code) and five new `Depart` with their data files.
  - Front: « Métier principal » / « Autres métiers » with the suggested APE code, qualifications list editor, assistant step 4 as checkboxes preselected from the trades and installed in turn, « Texte type de mon métier » in Préférences › Documents, Bibliothèque « Catalogue de départ » menu and empty state with every starter, `vocabulaire(activite, intervention)` with `lieu`.
  - Checks: 244 Rust tests (5 new: trades list, trades and qualifications saved and checked, qualifications mention, assistant trade and waste text, building starters alone / twice / together in both orders), 186 frontend tests (starter preselection, intervention wording), e2e 818/818 (scenario 05 with trades and the starter checkboxes, 88 with trade, qualification, waste text and a starter from the Bibliothèque, 90 checks schema v22).
  - Docs: `activite.md` « Building trades » and « Qualifications », starter catalogues; `catalogue.md` « Starter catalogue files ».
- **Final checks:** the five cases of the user's merge plan (simple article sold by kg, configured window, supplier boiler + fitting, professional client with linked-family discount and eco sub-line, existing quote unchanged after migration).

### 6. Customer payments and reminders
- Due dates generated from the payment terms.
- Receipts: partial or covering several invoices; deposits.
- Cheques to cash and cheque deposit slips; refund cheques.
- Unpaid invoices.
- Reminders at 3 levels, by letter or email (Relance 1–3 letter templates moved here from phase 5; they use the phase 5 letter layout).
- Client statement, aged balance, debtors list.
- **Detailed (2026-12-13).** User decisions:
  - SEPA direct debit moves to phase 15;
  - late-payment penalties (interest day by day at the rate set in Préférences, plus €40 per invoice) are computed on level 2–3 reminders to business clients, claimed in the letter, not invoiced; private clients get none;
  - a « Relances à faire » list proposes the reminders from a delay per level; the user checks them, then prints and sends in one batch; nothing is sent automatically;
  - the PDP « Encaissée » status (212) is sent in phase 12; phase 6 stores the VAT per rate of every receipt for it and for the CA3.
- **Data rules** (`docs/reglements.md`):
  - nothing is stored on the locked invoices;
  - due dates `echeances_clients`: one row for the net to pay, one for the holdback, created inside the issue transaction; existing invoices filled in by the migration;
  - one matching table `affectations` links credits (receipt, credit note, write-off) to debits (due date, refund, write-off), with a VAT split per rate (`affectations_tva`);
  - payment status derived (non payée / partielle / payée / en retard);
  - a credit note is matched to its invoice at issue, any excess becomes client credit;
  - a deposit received before an invoice stays unmatched and leads to a deposit invoice, then is matched automatically;
  - small differences written off (658/758) under a threshold;
  - « as at a date » rules for statements and the aged balance;
  - a receipt is locked once deposited, rejected or in a closed year;
  - accounting mapping documented for phase 10, no entries generated.
- **Steps** (each reviewed):
  - **6A** (migration 0024): due dates, receipts (partial, several invoices, unmatched), matching, payment status on invoices and lists, « Factures clients non payées », « Liste des encaissements », client balance and « Compte » tab, real `encours_client`, deposit received on a quote or order.
  - **6B** (migration 0025): cheques to cash (deposit-after date), deposit slips with the printed bordereau, rejected payments (the invoice reopens), refunds of client credit (« Chèques d'avoir »), payment receipt PDF, generic archive `fichiers_pieces` for PDFs that are not sales documents.
  - **6C** (migration 0026): Préférences › Relances (rate, delays, texts per level), « Relances à faire », letters (`lettre.typ` with an invoice table and a penalties box) and emails with several attachments, phone reminders, dispute and agreed new due date, reminder history; email sending no longer tied to sales documents.
  - **6D** (no migration): client statement (« Relevé » and « Situation de compte »), aged balance with a « Non échu » column, debtors list, generic report template `etat.typ`.
- e2e scenarios `76-reglements`, `77-relances` (own SMTP server), `79-releves-balance`; Clippy route map, guides and mutation list updated at each step.
- Fixed from OpenConcerto rather than copied: remaining amount overwritten with no history, overpayment as a « facture de complément », no write-off, deposits on 411 without a deposit invoice, holdback hard-coded at +365 days, reminder level chosen by hand and an inverted email filter, no penalties or €40 fee, aged balance without the amounts not yet due.
- Out of scope: SEPA (15), accounting entries and bank reconciliation (10), the 212 status (12), instalment plans, invoicing the penalties, bills of exchange (LCR).
- **6A done (2026-12-13).** Schema v24 (migration `0024_reglements.sql`).
  - Tables `echeances_clients` (net to pay and holdback, created inside the issue transaction, never changed or deleted), `reglements_clients` (sequence `reglement_client` `RG{AAAA}-{N:5}`), `affectations` (credit receipt / credit note / write-off → debit due date / refund / write-off, triggers against over-matching and mixed clients), `affectations_tva`, `parametres_reglements` (tolerated write-off, default €1.00); views `echeances_restes` and `credits_clients`. The migration fills in due dates and credit-note matchings for invoices issued before (plain SQL, so restored backups get them too).
  - Rust `src-tauri/src/reglements/` (`echeances`, `statut`, `repo`, `commands`): due dates and credit-note matching at issue (net first, then holdback, excess as client credit); deposits received on a quote or order matched automatically when an invoice of that contract is issued; receipts with checks (date, closed year through the shared `parametres::exercices::verifier_ouvert`, method, bank, cheque fields, linked quote/order), matching with write-offs under the threshold, change and delete with audit; credit-note re-matching (`imputer_avoir`); VAT split per rate (shared cases `fixtures/reglements/ventilation.json`); payment status per invoice; client balance replaces `encours_client` (credit-limit warning now deducts payments). Actions `encaisser` (issued invoice with something left) and `encaisser_acompte` (quote awaiting or accepted, order in progress).
  - Front: `core/reglements/` (model, service, `reglements.logique.ts`); pages Paiement › « Factures clients non payées » (`/factures-non-payees`, selection of one client's rows → « Encaisser la sélection ») and « Liste des encaissements » (`/encaissements`, form `/encaissements/nouveau` and `/:id`: automatic matching oldest first, write-off checkboxes, overpayment write-off, cash warning, deposit link); invoice page (payment badge, due and release dates, « Déjà réglé / Reste à payer », « Enregistrer un règlement », tab « Règlements »); credit note tab « Règlements » with « Imputer sur des factures… »; quote/order « Acompte reçu… », « Acomptes reçus » card and « Créer la facture d'acompte » prefilled; invoice list columns Paiement / Réglé / Reste à payer / Retard and filters « Non payées », « En retard », « Payées »; client « Solde dû » card and tab « Compte »; Préférences › Règlements « Écarts de règlement »; `app-liste` gains a `selectionChange` output. Clippy: route map, two anonymous counters (receipts, overdue due dates), suggestions, offline guide « Enregistrer un règlement ».
  - Moved to 6C (no unused columns now): the client « ne pas relancer » flag and the dispute flag on due dates. Not done: a TypeScript mirror of the VAT split (computed by the server only, never shown live).
  - Fixed on the way (the previous commit's typographic sweep): `impression/tests.rs` no longer compiled (`'’'` became `'''`; the font-coverage characters are now written as escapes), three Angular templates had an apostrophe closing a quoted string (`editeur-associations`, `editeur-eco`, `editeur-baremes`); the invoice actions test still expected the list from before the PDP button.
  - Checks: 272 Rust tests (9 new in `reglements::tests`, 3 unit tests, migration test `mise_a_jour_reprend_les_echeances_et_les_avoirs`), 223 frontend tests (new `reglements.logique.spec.ts`, menu, Clippy suggestions), e2e new scenario `76-reglements` (10-menu with the Paiement group, 90 checks schema v24). Docs: new `docs/reglements.md`.
- **6B done (2026-12-13).** Schema v25 (migration `0025_remises.sql`).
  - Deposit slips `remises_cheques`: draft (changed or deleted, which frees its cheques), then validated (number from `remise_cheques` `RC{AAAA}-{N:4}` at validation, so a deleted draft leaves no gap; date not in the future, not before its cheques, open year; the cheques get the slip's bank; PDF rendered with the new `modeles/bordereau.typ` and archived). Triggers: a validated slip and its cheques never change; only cheques received and not rejected go on a slip, on one slip at most; a deferred cheque waits for its date.
  - A deposited cheque keeps its details: only its matching to invoices can change (same form, details locked). Rejection (« Rejeter (impayé)… », date and reason, final, allowed after the deposit): its matchings and write-offs are cancelled at that date, so the invoices are due again.
  - Refunds (`sens = 'remboursement'`, sequence `remboursement_client` `RB{AAAA}-{N:4}`) of a credit note or an unmatched receipt, by cheque, transfer or cash, matched to the credits used; deleting one frees the credit; a receipt whose credit was refunded cannot be deleted or rejected first.
  - Payment receipt (« Reçu de paiement », `lettre.typ` with the new optional table and conclusion): the invoices settled, the credit left. Generic archive `fichiers_pieces` and commands `apercu_piece` / `enregistrer_pdf_piece` / `ouvrir_pdf_piece` (`impression/pieces.rs`); `app-apercu-pdf` takes a `piece`; copies in `Documents\anvaya\Remises de chèques\` and `Reçus de paiement\`.
  - Screens: Paiement › « Chèques des clients » (`/cheques`, state of each cheque, selection → « Remettre en banque »), « Chèques à encaisser » (`/remises-cheques/nouvelle`), « Liste des dépôts de chèques » (`/remises-cheques`, slip page with PDF, validate, delete), « Chèques d'avoir » (`/remboursements`), « Chèques d'avoir à décaisser » (`/remboursements/a-faire`, « Rembourser… »); « Rembourser… » on a credit note and on each credit of the client « Compte » tab; receipt banners (on a slip, deposited, rejected, refunded). Préférences › Numérotation shows the new sequences (and `reglement_client` from 6A, which had no label). Clippy: route map, mutation actions, suggestions, offline guide « Remettre des chèques en banque ».
  - Checks: 276 Rust tests (4 new: slip lifecycle and triggers, rejection after deposit, refunds of a credit note and an overpayment, payment receipt), 225 frontend tests, Factur-X samples 13/13 valid, e2e `76-reglements` continued (cheque on a slip, PDF, validation, rejection, payment receipt, refund; 10-menu with 5 more entries, 90 checks schema v25): 869/870 on the full run. Docs: `docs/reglements.md`, `docs/impression.md`.
  - Fixed after 6C: e2e `05-assistant` « logo ajouté » failed because the test took the first image of the assistant, which since the redesign is the anvaya logo in the header. The logo preview now has `data-assistant="apercu-logo"` and the test targets it (21/21).
- **6C done (2026-12-13).** Schema v26 (migration `0026_relances.sql`).
  - Settings `parametres_relances` (penalty rate 8.25 % a year, €40 fee on or off, time given 8 days, minimum amount, 10 days between two reminders of a client, statement email for 6D) and the three levels `niveaux_relance` (Rappel de paiement 7 days email; Relance 21 days email with penalties; Mise en demeure 35 days registered letter with penalties), each with a letter and an email whose variables are checked at save; default French texts written from scratch.
  - Proposals (`relances/propositions.rs`): per client, its overdue due dates (agreed date if any) out of dispute; next level per due date; due when the days late reach that level's delay and the last reminder is old enough; one proposal at the highest level covering all its overdue due dates; suspended clients and collection (all at level 3) left out; on demand for a client at any level.
  - Penalties (`relances/penalites.rs`, shared cases `fixtures/relances/penalites.json`): interest day by day on the amount left, which drops at each payment date; €40 per invoice; business clients only, levels that ask for them.
  - Reminders `relances` + `relances_lignes`, frozen by triggers (only an email's send status changes): number from the existing sequence `relance`, texts, amounts, letter data. Letter (`lettre.typ` gains the registered-letter line, our reference, the invoice table with left / penalties / fee / total claimed) archived in `fichiers_pieces` and copied to `Documents\anvaya\Relances\`; several letters print together (`modeles/lettres.typ`, footer without page numbers). Email sent after saving, outside the lock, with the letter and the invoices' frozen PDFs; logged in `envois_email` (`document_type = 'relance'`, kept out of the sales documents' log); a failed email can be sent again. Phone call: a note, counted as a level.
  - Email: `envoi::construire_canal` shared by sales documents and reminders, several attachments for SMTP and Microsoft Graph (one upload session per file above 3 MB); `formule_client`; template checks take another variable list (`verifier_avec`, `resoudre_avec`).
  - Due-date follow-up (`echeances_clients.litige`, `date_report`, `remarque`): dispute stops reminders; an agreed date moves lateness, the « En retard » badge and penalties (the invoice never changes). Client « Ne pas relancer » (`clients.relances_suspendues`).
  - Screens: Paiement › « Relances à faire » (`/relances/a-faire`, new menu entry without an OpenConcerto equivalent: level and channel per client, phone note, letter preview, « Faire les relances », results, « Imprimer les lettres », resend) and « Liste des relances » (`/relances`); Préférences › Relances; invoice tab « Règlements » with « Suivi… » and the reminders of the invoice; client tab « Compte » with « Relancer », « Ne pas relancer ce client » and its reminders; unpaid invoices list with the last reminder, disputes and agreed dates; `app-apercu-pdf` takes a `chargeur` for a PDF prepared by the caller. Clippy: route map, mutation actions, suggestions, offline guide « Relancer les clients en retard ».
  - For e2e only: a debug-only test clock (`definir_date_du_jour_de_test`, refused without `ANVAYA_DATA_DIR` and in release builds), because every invoice of a test run is issued the same day.
  - Not done: a TypeScript mirror of the penalties (computed by the server only).
  - Checks: 281 Rust tests (5 new: proposals with delays, interval, dispute, agreed date, suspension, levels and collection; individual client and settings checks; letters and printing together; email with the letter and two invoices through a local SMTP server; penalties fixtures), 225 frontend tests, e2e new scenario `77-relances` (own SMTP server): 893/894 on the full run (only 05 « logo ajouté »). Docs: new `docs/relances.md`, `docs/reglements.md`, `docs/impression.md`, `docs/email.md`.
- **6D done (2026-12-13).** No migration (schema stays v26).
  - « As at a date » calculations (`reglements/etats.rs`): invoices and credit notes dated on or before D, receipts not rejected by D, matchings dated on or before D and not cancelled by D. Hence the statement balance at any date equals the account balance at that date (tested day by day across a receipt, a credit note, a free receipt, a rejection and a write-off).
  - Client statement (`/releve-client`): « Relevé de compte » (balance the day before, invoices, credit notes, receipts, rejections, refunds, write-offs and their reversal, balance after each line) or « Situation de compte » (due dates left with days late, free credits; overdue, not yet due, credits, balance). Preview, print, save, and email with the text of Préférences › Relances. The email is logged as `releve` and the sent PDF is archived per client (`TypePiece::Releve`) and copied to `Relevés de compte\<année>\`.
  - Aged balance (`/balance-agee`, Comptabilité › Balance âgée): not due, 1–30, 31–60, 61–90, over 90 days, credits, balance; any date, past or future; a row opens the client's situation at that date.
  - Debtors (`/debiteurs`): most overdue first; owed, overdue, oldest due date, most days late, average payment time over 12 months (weighted by amount), last receipt, last reminder, credit limit, phone, dispute and « no reminders » flags; row actions statement, encaisser, relancer; filters.
  - PDFs (`reglements/releves.rs`): statement and situation as letters (`lettre.typ`); new generic report template `modeles/etat.typ` (landscape via `paysage` in `page-document`, total row via `pied` in `tableau-simple`) for the aged balance and the debtors list. Table cells are no longer justified inside letters. New command `enregistrer_apercu` saves a prepared preview (`app-apercu-pdf` input `enregistrable`). `app-envoi-email` takes a `source` (statement) besides a sales document.
  - Menu: the Comptabilité group appears with « Balance âgée »; Paiement › Clients gains « Relevé client » and « Liste des débiteurs »; the client tab « Compte » gains « Relevé ». Clippy: route map, suggestions, offline guide « Relevé de compte, débiteurs et balance âgée », « Envoyer par email » of the statement marked as a safe opening.
  - Not done: a TypeScript mirror of the age bands (computed by the server only; the front only has date helpers). An agreed new due date counts whatever day it was agreed on (no date is kept for the agreement).
  - Checks: 286 Rust tests (5 new: statement and situation agree at every date, age-band boundaries 30/31, 60/61, 90/91, debtors order and figures at two dates, the four PDFs, statement email through a local SMTP server), 230 frontend tests, e2e new scenario `79-releves-balance` (own SMTP server): 928/928 on the full run. Docs: `docs/reglements.md`, `docs/impression.md`, `docs/email.md`, `docs/relances.md`.
- **Menu restructured (2026-12-13).** The OpenConcerto menu tree (Saisie, Gestion, Comptabilité, Paiement, Structure, Fichier, Aide) is replaced by anvaya's own menu by domain ([docs/menu.md](docs/menu.md)). Routes are unchanged; no migration.
  - User decisions: a « + Nouveau » button at the top of the sidebar (Devis, Commande, Bon de livraison, Facture, Avoir, Règlement reçu, Remise de chèques, Client, Fournisseur, Article) replaces the « Saisie » group; the payments group is « Trésorerie »; reference screens live in their domain (Bibliothèque › Référentiel and Configurateur, Comptabilité › Paramétrage, Trésorerie › Banques, Paramètres); suppliers are under « Achats » now.
  - Groups: Ventes, Clients, Trésorerie, Achats, Bibliothèque, Stock, Chantiers, Comptabilité, Statistiques, then Paramètres and Aide. Labels name the thing (« Factures », not « Liste des factures »); ids `<group>.<screen>`. « Chèques à encaisser » and « Chèques d'avoir à décaisser » left the menu: they were buttons of other screens.
  - **Rule for phases 7–15:** their screens are already declared in the right group without a route (hidden). A phase fills in the routes; it does not add groups.
  - Texts that named menu paths updated: pages, Rust messages, Clippy (offline guides, route map with the full menu), docs, code comments.
  - Checks: menu unit tests rewritten, e2e `10-menu` (groups, « + Nouveau » with keyboard and closing, memory, unsaved guard) and `60`/`62`/`64`/`66` create through « + Nouveau ».

### 7. Purchasing and suppliers
- Purchase requests and price requests.
- Supplier orders, including ones created from a quote or customer order.
- Goods receipts with backorders.
- Supplier invoices and simple purchase entries; supplier credit notes.
- Supplier due dates and payments: cheques, bills of exchange, transfers. **Add SEPA transfer files (pain.001)**, which OpenConcerto lacks.

### 8. Stock
- Actual and expected stock per item.
- Automatic movements from delivery notes, goods receipts and invoices; manual movements; transfers.
- Inventory and valued stock reports.
- Minimum-stock alerts; items awaiting delivery or receipt.
- Optional: several warehouses, lots and serial numbers.

### 9. Jobs, sites and time (core for carpentry)
- **Affaires** (jobs) linked to quotes, orders, delivery notes, invoices and purchases, with cost and margin per job. From Module Project.
- **Interventions**: site calendar per person, Gantt view. From Module Operation.
- **Time per job.** From Module Time Tracking.
- Sources: `trunk/Modules/Module Project`, `Module Operation`, `Module Time Tracking`.

### 10. General accounting
- Chart of accounts and journals.
- **Automatic entries** for sales, purchases, payments and cheque deposits.
- Manual entry, with a fast entry grid and a journal entry screen.
- Account enquiry, general ledger, trial balance, journals.
- Automatic lettering (matching).
- Bank reconciliation, plus bank statement import: **OFX / CAMT.053 / CFONB**.
- Validating entries makes them unchangeable.
- Exports: **FEC compliant with the official layout**, plus EBP, Sage, Quadratus and Cegid formats. FEC import.
- References: `erp/generationEcritures`, `erp/panel/compta`.

### 11. Year-end closing and tax returns
- Closing assistant and opening entries (à-nouveaux).
- VAT return CA3 preparation.
- Simplified tax return forms 2033 A–E (optional).
- Statement of charges; income statement and balance sheet.
- Update the Cerfa forms to current versions.

### 12. Electronic invoicing (reform)
- Receiving became mandatory on 1 Sept 2026. **Small businesses must issue electronically from 1 Sept 2027.**
- Connect to an accredited platform (plateforme agréée).
- Issue invoices as Factur-X / UBL / CII (Factur-X EN 16931 files are already produced at issue since phase 5B; this phase sends them through the platform).
- Receive supplier invoices straight into purchasing.
- Invoice lifecycle statuses, e-reporting, SIREN directory lookup.
- Must be finished before Sept 2027, whatever order the other phases take.

### 13. Statistics, history screens and dashboard
- The OpenConcerto charts and reports:
  - revenue and cumulative revenue
  - margin, quote conversion
  - best-selling and most profitable items, revenue per family and per salesperson
  - sales journal and reporting sheets
- Client, supplier and item history screens.
- Monthly revenue and margin targets per salesperson (moved from phase 2; OpenConcerto `OBJECTIF_COMMERCIAL`).
- Replaces the mock dashboard.

### 14. Platform features
- Users and rights: show or hide menus, hide purchase prices and margins, lock prices.
- Attachments (GED) on every record: site photos, plans.
- Shared task list.
- Generic CSV import of clients and items.
- Multi-company: one SQLite file per company.
- Templates for letters (free letters to clients, OpenConcerto Courrier, moved here from phase 5); email templates exist since phase 5C.
- Silent printing to a chosen printer with a number of copies (moved from phase 5).

### 15. Additional modules
- Leads (prospects), subscriptions, expense claims, support tickets.
- Label printing.
- Currencies and exchange rates, analytical accounting.
- SEPA direct debit (moved from phase 6, user decision 2026-12-13): mandates with RUM and signature date, pain.008.001.08, FRST/RCUR, pre-notification, rejects. Phase 6 due dates already keep the planned payment method.
- Bulk edits.
- Each module is accepted or dropped when this step is detailed.

### 16–17. Optional: payroll and POS
- **Payroll:** 78 tables, DSN. Includes the company's administrative contacts for declarations (moved from phase 2). The rules change every year, so support has to be ongoing. Start only after milestone B, and decide then.
- **POS / till:** requires an **NF525 certificate** from an accredited body. OpenConcerto has only a hash chain, which is not enough.

## What happens right after approval
1. Write the roadmap into the repo as `docs/feuille-de-route-openconcerto.md`. It will contain:
   - the phases above;
   - a **complete checklist of OpenConcerto's screens** (about 150 menu items + the 22 modules), each assigned to a phase, with a status column;
   - pointers to the OpenConcerto source files for each phase.
2. The user then picks the first step to detail (Phase 0 is recommended). That gets its own plan.

## Verification
- `docs/feuille-de-route-openconcerto.md` exists.
- Every item from `DefaultMenuConfiguration.java` appears exactly once in its checklist with a phase number, or is marked as out of scope with a reason.
- Payroll and POS are marked optional.
- The 1 Sept 2027 e-invoicing deadline is shown.
