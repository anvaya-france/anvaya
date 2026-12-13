# Configurator (Catalogue v2, step C6)

A configurable article (`articles.modele_configuration_id`) is priced through a **model**: steps, questions and answers, sub-products, variables and configuration rules (tables from migration 0012, `dessin` from 0017).

The screen shows a step-by-step wizard:
- answer tiles with their surcharge;
- a to-scale drawing;
- the price, cost and delay, live;
- a summary.

**C6a** delivers the engine, the wizard (Bibliothèque › Configurateur › **Produits configurables**, then « Essayer ») and a sample. **C6b** adds the screens to build your own models. **C7a** puts configured products on document lines (see « On a document line »); **C7b** adds quote-validation rules, the drawing on the PDF and file answers.

**Code:**
- Rust `src-tauri/src/configurateur/`:
  - `modele.rs` loads the model;
  - `etat.rs` evaluates it;
  - `prix.rs` prices it;
  - `texte.rs`, `dessin.rs`;
  - `mod.rs` builds the screen state;
  - `exemple.rs` installs the sample.
- Front:
  - `core/configurateur/` (models, service, `configurateur.logique.ts`, `dessin.ts` geometry);
  - `shared/configurateur/` (`app-configurateur`, `app-dessin-menuiserie`, `app-visuel-reponse`);
  - `pages/configurateur/`.

## The server decides, the screen draws

One command, `evaluer_configuration`, does the whole job. It takes:
- the article;
- the answers typed so far: `saisie` = `{reponses: {code: value}, sousProduits: {slot: [saisie…]}}`;
- quantity, client, price list and date.

It returns everything the screen shows:
- steps and question states;
- errors, blocks, warnings and notices;
- price, client proposal and delay;
- line text and description;
- bill of materials and drawing;
- `complet`;
- the JSON copy (`configuration`) that a document line keeps (C7a).

The wizard re-asks after each change. It waits 150 ms after typing and keeps only the latest answer. It never re-implements a rule.

**Answers.**
- A question absent from `saisie` takes its default.
- `null` leaves it empty.
- A number may be typed the French way (« 1 200,5 »).
- An unreadable value is reported under the field (« Nombre attendu. »).

## Evaluation order (one product, then each sub-product)

1. **Defaults:**
   - the article's setting (`articles_questions.valeur_defaut`), else the question's;
   - else the `par_defaut` answer, else the article's **series** answer (`articles_questions_reponses.de_serie`).

   A default answer must be available.
2. **Passes until nothing changes** (at most 10):
   1. Visibility: `visible_si`, then the first `visibilite` rule that applies. Its expression gives visible true/false; empty means hidden.
   2. Fixed answers: the first `fixer_reponse` rule that applies to a question sets its value. The question is shown locked, « Fixé par « rule » ».
   3. Availability: `disponible_si`. An unavailable answer is greyed in its tile.
   4. Values: the fixed value, else the typed one, else the default.
      - A hidden question is empty.
      - An answer that is no longer possible is replaced by the default, with a notice (« « Deux vantaux » n'est plus possible… »).
   5. Labels of the chosen answers (`label(question)`), and the properties of their articles (`poignee.couleur`).
   6. Variables, first value found:
      1. the chosen answer's value for this article;
      2. the answer's general value;
      3. the article's value (`articles_variables`);
      4. the variable's expression;
      5. its default.

      When several answers set one variable, the first in step and question order wins.

   If the passes never settle, a **block** names the questions: « Les règles de configuration se contredisent (…) ».
3. **Sub-products**, slot by slot:
   - Count = `expression_nombre`, bounded by `nombre_min` / `nombre_max` (50 at most).
   - Each instance is a node with its child model, its own answers (kept when the count changes) and `parent.x`.
   - The parent's passes run again once its children exist (at most 3 rounds), so `count(vantaux, …)` and `slot[n].x` are seen.
4. **Validation**, errors by path (`largeur`, `vantaux[2].ouverture`):
   - « Réponse obligatoire. » (`obligatoire`, `obligatoire_si`);
   - « Au moins / Au plus N unit. », with the article's bounds winning;
   - « Par pas de N unit. » (from the minimum);
   - « Choisissez au moins / au plus N réponse(s). »;
   - hex colour;
   - ISO date;
   - « Valeur non valide. » (`validation` expression false).
5. **Messages.** `bloquer` gives blocks and `avertir` gives warnings, both from rules that apply. Messages may contain `{expressions}`. In a sub-product they are prefixed « Vantail 2 : ».

**Rule scope.**
- Rules of the model apply to every node of that model.
- Catalogue-wide configuration rules (`modele_configuration_id` empty) apply to the product only.

**Formulas that fail.** A condition that cannot be evaluated counts as false. It is listed under « Formules à revoir dans le modèle », hidden in client mode, rather than stopping the configuration.

## Price (catalogue price, per unit, excl. VAT)

1. **Base:** the article in the context of the answers.
   - The best sale barème (a grid on `largeur × hauteur`, …) or the article's own price; the lowest wins.
   - In « somme des composants » mode:
     - each component's `expression_quantite` (in units: `longueur / 1000` metres) and `inclure_si` are evaluated;
     - a `retirer_article` rule removes a **facultatif** component (otherwise a warning).
   - No price and no grid line: **sur demande**.
2. **Answers.** For each chosen visible answer:
   - **Single choice:**
     - The reference is the chosen answer if it is series, else the first series answer.
     - A non-series choice adds its barème and subtracts the reference's.
     - Example: the key handle at 27 € instead of the series 12 € handle is **+ 15 €**.
     - Several answers may be series (both opening sides of a sash); swapping between them costs nothing.
   - **Multiple choice:** chosen non-series answers add their barème; series answers left out subtract theirs.
   - **Which barème:** the one set for the article (`articles_questions_reponses.bareme_id`), else the answer's.
     - It is evaluated in context, so a formula like `95 * largeur * hauteur / 1000000` gives a price per m².
   - **Tiles** show each answer's value minus the reference: « de série », « + 15,00 € », « − 30,00 € », « inclus ».
   - An answer without any price adds no line to the breakdown.
3. **Rules:** `ajouter_article` adds an article **outside the product price** (user decision, 2026-12-12).
   - `cible` = its code; `expression` = quantity in units per product, 1 if empty (fitting hours from the size, …).
   - On a document line it becomes a sub-line `ajout_configuration`, at the client's price for that article, with its own eco-contribution and sales account.
   - The same article from several rules or sub-products is one entry, quantities summed.
   - « Essayer » lists it under « Ajouté en lignes séparées », at its catalogue price, then « Total HT, ajouts compris ».
4. **Sub-products.** Each instance adds its slot article's price, if any, then its own answers' surcharges. Lines are prefixed « Vantail 2 - ».

**Cost** follows the same composition:
- the purchase barème in context (a formula on the dimensions) or purchase price;
- components;
- the articles of chosen answers, minus those of replaced series answers.

**Eco-contribution**, per filière (one sub-line each on a document): the base article's, plus the articles of answers priced « Prix de l'article » (× their quantity), minus those of the series answers they replace, plus sub-products. Amounts are merged by filière and scale code; a filière that would go below 0 is left out.

**Margin** = price − cost.

**Delay** = the article's `delai_jours` + Σ `delai_supplementaire_jours` of the chosen answers + the longest sub-product delay.

**Client proposal** (`propose`, shown when a client is chosen) goes through `catalogue::prix::detailler_configure`.
- The configured price is the base price.
- The article's barèmes are already counted, so they do not compete.
- Fixed price-list prices do not apply to a configured product. Price-list discounts, client discounts and `calcul_prix` rules do; rules can test answers, e.g. `essence = 'meleze'`.

## Texts, bill of materials, JSON copy

- **Line text:**
  - `modeles_configuration.texte_devis` with `{expressions}` (`{label(essence)}`, `{largeur}`); `{{` and `}}` give braces;
  - numbers in French (`1200`, `12 500`, `2,5`); an empty value disappears with its spaces;
  - no template: the article's designation.
- **Description:**
  - one line per visible answered question with `imprimer_devis`: `libelle_devis` or the label, then the value and unit;
  - then one line per sub-product (« Vantail 2 : À soufflet »).
- **Bill of materials** for one unit:
  - the article, or its components with their computed quantities;
  - the articles of the chosen answers, series ones included;
  - the added articles;
  - each sub-product's lines (« Vantail 2 · … »);
  - each line carries its origin.
- **`configuration`** (version 1), self-contained so a document never needs the model again:
  - model (id, code, name, drawing type), article (id, code, designation, unit), evaluation date;
  - `saisie`: the answers as typed (not the defaults or fixed values), to reopen the wizard;
  - answers (code, label, value, text) and sub-products at every depth;
  - options with amounts, removed components, added articles (quantity per product), eco-contribution per filière;
  - unit price, cost, eco-contribution, delay, text, description, bill of materials, drawing data;
  - `fichiers` (step C7b): the files attached to « Fichier » answers (question path, label, file id, name, MIME type, size).

## Display order

- Steps and sub-product slots are ordered together by `ordre`; on a tie the step comes first.
- A slot is one step, with a tab per instance holding the child model's questions.
- A step without any visible question is not shown.
- « Suivant » shows the step's errors instead of moving on, except for an optional step (`facultative`, or a slot with `nombre_min = 0`).
- Errors show once a question has been touched, or once « Suivant » was pressed on its step.
- A final « Récapitulatif » step lists the choices, the price breakdown and the bill of materials, and can be printed (« Imprimer » prints only the summary).

## Drawing (`dessin = 'menuiserie'`)

The drawing reads values with **reserved names**:
- questions `largeur`, `hauteur`;
- slot `vantaux`;
- variables `dessin_*`.

Any model can feed them, usually through the variables that answers set.

| Name | Meaning |
|---|---|
| `largeur`, `hauteur` | Overall size in mm (required; otherwise « Indiquez la largeur et la hauteur… ») |
| slot `vantaux` | One sash per instance, in order; without it, `dessin_vantaux` equal sashes |
| `dessin_ouverture` (per sash) | `fixe`, `francaise_g`, `francaise_d`, `oscillo_g`, `oscillo_d`, `soufflet`, `basculant`, `coulissant_g`, `coulissant_d` (g / d: hinges on the left / right, seen from inside) |
| `dessin_largeur_vantail` | Width of a sash in mm; the rest is shared equally |
| `dessin_remplissage` | `vitrage`, `depoli` or `panneau` (product, or per sash) |
| `dessin_imposte_hauteur`, `dessin_imposte_ouverture`, `dessin_imposte_remplissage` | Transom at the top (height from the top edge) |
| `dessin_allege_hauteur`, `dessin_allege_ouverture`, `dessin_allege_remplissage` | Bottom panel (height from the bottom edge; panel by default) |
| `dessin_croisillons_h`, `dessin_croisillons_v` | Glazing bars per sash (0–10) |
| `dessin_couleur_int`, `dessin_couleur_ext`, `dessin_couleur` | Colours `#RRVVBB`; inside falls back to `dessin_couleur` (the wood tint), outside to inside |
| `dessin_poignee` | `standard`, `cle` (key drawn) or `aucune` (no handle drawn) |

**Symbols** (European convention):
- a side-hung sash shows a triangle pointing to the hinges;
- tilt is a dashed triangle pointing down;
- a fixed glazing has no symbol and no sash frame.

**Views and selection.**
- The outside view is the mirror image (hinges on the other side), in the outside colour.
- Dimension lines: overall width and height, each sash width, transom height.
- Clicking a sash opens its tab.

**On the PDF (step C7b).** Under a configured line of a quote or an order, the inside view is printed (setting « Imprimer le dessin des produits configurés », Préférences › Documents, on by default), its longest side 45 mm.
- The geometry is computed twice, by the screen (`core/configurateur/dessin.ts`) and for print (Rust `configurateur/dessin_svg.rs`, an SVG without classes or interactivity, numbers to 2 decimals so the PDF stays reproducible). The shared cases of `fixtures/dessin/cas.json` keep them identical: change the doc, add a case, then both sides.
- The drawing comes from the line's copy (`dessin`), checked before drawing (sizes 1–10 000 mm, at most 10 sashes and 10 glazing bars, known openings and fills, colours `#rrggbb`); anything else prints no drawing.
- If a drawing makes the render fail, the PDF is rendered without drawings, with a warning: it never blocks a finalisation or an issue.

**Tiles** get a visual automatically:
- the answer's image (`media_id`);
- else the opening symbol (`dessin_ouverture`);
- else N sashes (`dessin_vantaux`);
- else a colour swatch (`dessin_couleur_ext`, `dessin_couleur_int`, `dessin_couleur` or `couleur`).

## Sample « Fenêtre bois sur mesure »

`donnees/configurateur-exemple.json` is a shared-model file (see « Sharing models »). It is installed through the import with the starter catalogue of a new database, or on demand from Produits configurables. What exists is reused by code; refused if the model exists (« déjà installé »).

**Articles:**
- `FEN-BOIS-SM`: produit, family « Menuiseries extérieures », delay 28 days.
  - Price table: widths up to 800 / 1 200 / 1 800 / 2 400 mm × heights up to 900 / 1 400 / 1 800 / 2 250 mm, from 420 € to 1 350 €.
  - Cost formula: `150 + 210 * largeur * hauteur / 1000000`.
  - Settings: the series answers (chêne, 1 sash, no transom, tilt-and-turn left and right, double glazing, natural colours, standard handle and security, no glazing bars).
- Handles `POI-FEN-STD` (12 €) and `POI-FEN-CLE` (27 €).
- `MO-POSE`.

**Model `FEN-BOIS`** (drawing *menuiserie*, text « Fenêtre bois {label(essence)} {label(composition)}, {largeur} × {hauteur} mm »):

| Step | Questions |
|---|---|
| Bois | essence: chêne (series, 90 €), pin (−90 €), mélèze (+50 €), each with its tint |
| Dimensions | largeur 400–2 400 mm, hauteur 400–2 250 mm, step 1 |
| Composition | 1 sash (series), 2 (+120 €, from 700 mm), 3 (+230 €); transom none / fixed +95 € / tilt +180 € and its height (shown with a transom) |
| Ouvertures (slot `vantaux`, model `VANTAIL`) | per sash: tilt-and-turn left/right (series, 30 €), side-hung (−10 €), tilt (+45 €), fixed (−30 €) |
| Vitrage | double 4/16/4 (series), triple +95 €/m², laminated +70 €/m², frosted +40 € |
| Couleurs | inside and outside: natural (series), RAL 9016 / 7016 +65 € and +7 days |
| Quincaillerie | handle (standard series / key +15 €), security (standard / reinforced +85 €), glazing bars |
| Pose (optional) | yes / no |

**Rules:**
- block 3 sashes under 1 200 mm;
- warn above 2,5 m² with fitting;
- reinforced security fixes the key handle;
- fitting adds `MO-POSE` × `ceil(largeur * hauteur / 1000000 * 1.5 + 1)` hours.

Example: 1 200 × 1 450 mm, two sashes = 750 € + 120 € = 870 €. With triple glazing, key handle, RAL 7016 outside and the second sash on tilt: 1 160,30 € and 5 weeks.

## Building a model (step C6b-1)

The screens are:
- Bibliothèque › Configurateur › **Questions** (`/structure/questions`);
- Bibliothèque › Configurateur › **Variables** (`/structure/variables`);
- the model editor (`/configurateur/modeles/:id`, from Bibliothèque › Configurateur › Produits configurables).

Code: Rust `configurateur/{questions,variables,modeles,usages,controles}.rs`; front `core/configurateur/admin.*`, `pages/structure/question*-configurateur`, `pages/configurateur/modele-configurateur`.

### Questions and answers
- **A question belongs to the dictionary and is shared by models** (« Largeur » serves windows, doors and shutters).
- **Its code** is the name formulas use. Left empty, it is built from the label in lowercase (« Type de lames » → `type_de_lames`, a leading `q_` when it would start with a digit or be a reserved word). It is never a variable or sub-product code.
- **What a question holds:**
  - required / required if / visible if / validation (conditions);
  - for a number: unit, minimum, maximum, step;
  - for a multiple choice: minimum and maximum choices;
  - a default value: for a choice, an answer code;
  - whether it is printed on the quote, and its label there.
- **Answers are saved by id**, so editing keeps their identity. Each has:
  - label and code (built from the label when empty);
  - description;
  - « par défaut »;
  - « disponible si »;
  - extra delay;
  - an article (bill of materials);
  - an image (media library, 10 MB, deduplicated; removed when nothing uses it any more);
  - **a price**: none, a fixed amount, or a formula in euros (`95 * largeur * hauteur / 1000000`), stored as a standalone barème;
  - **« Dessin » fields**: opening, number of sashes, colour (inside / outside / both / wood tint), fill, handle, glazing bars, transom opening. They write the reserved `dessin_*` variables, created on first use;
  - **« Autres variables »**: other values.

  The card shows a live preview of the tile.
- **Checks at save:**
  - ≥ 2 answers for a choice and none otherwise; unique answer codes;
  - bounds; one default for a single choice;
  - every condition and price formula is checked against the catalogue (with every sub-product code); the error lands under its field (`reponses.1.disponibleSi`).

### Variables
- **What a variable holds:** code, type, unit, default value, formula (its result must have the declared type), description.
- **The `dessin_*` variables** are reserved: their type is fixed, and they appear with a « Dessin » badge.

### The model editor
- **Header:** name, code (built from the name), active, and the articles the model prices.
- **« Étapes »:**
  - steps and sub-product slots in one list, dragged to order them (their order is the wizard's);
  - questions are added from the dictionary or dragged between steps;
  - « Nouvelle question… » opens the question form and comes back with the question added to the step (save the model first);
  - a slot has a label (its step title), a code (`vantaux` for the drawing), the model of each sub-product, an optional article, a minimum, a maximum and a count formula.
- **« Règles »:**
  - the first rule that applies wins; drag to change the order;
  - the fields follow the action: question to fix or show; article code to add or remove; value or quantity formula; message with `{formulas}`.
- **« Texte et dessin »:** the line text template, the drawing type, and what the joinery drawing finds after saving (dimensions, sashes, openings, colours).
- **« Articles »** and **« Prix »** (once an article uses the saved model): the article's settings and its price table, see below. One « Article » picker serves these two tabs and « Essayer ».
- **« Essayer »:** the wizard for an article linked to the model (save first). It uses what is saved, settings and table included.
- **Checks at save** (one transaction, error under its field, the right tab opened):
  - at least one step; step codes unique;
  - a question once per model;
  - slot codes unique and different from question or variable codes;
  - the child model exists, is not the model itself, and loops are refused (« Sous-produits en boucle »);
  - min ≤ max;
  - count formula, rule conditions and values, messages and line text checked against the model's dictionary;
  - rule names unique in the catalogue;
  - a rule target that is a question of the model or an active article of « Mes articles »;
  - a fixed answer that is one of the question's answers.
- **An article uses a model** through « Modèle de configuration » in its form (an active model).

### Nothing in use disappears silently
- **A question** cannot change its code or type, or be deleted, while a formula reads it. Deleting is also refused while it sits in a model. The message names a formula as an example.
- **An answer compared in a formula** (`imposte <> 'aucune'`, grid conditions) cannot be removed or recoded. An answer with article settings is removed with them, and the save says so.
- **A variable** is guarded the same way (formulas, answer or article values).
- **A model** cannot be deleted while an article uses it or it is another model's sub-product.
- **One list of formula columns** (`configurateur::usages::COLONNES`) serves these guards. A test checks it against the schema.

## Per-article settings (step C6b-2)

Tab « Articles » of the model editor, for the article picked. Code: Rust `configurateur/reglages.rs`; front `pages/configurateur/reglages-article.component.ts`, `core/configurateur/reglages.logique.ts`.

- **Every question of the model tree**, sub-products included (« Vantail › Ouverture »), grouped by step. An empty field keeps the model's value, shown greyed.
- **Number:** minimum, maximum, default. The article's bounds replace the question's (2 000 mm max for this window, even if the question allows 2 400).
- **Choice:**
  - « Seulement les réponses cochées »: a limited list; the other answers are not offered at all;
  - « De série »: included in the base price; the other answers are priced against it;
  - default answer;
  - **own price** per answer: « prix de la réponse » (the answer's own price, shown), a fixed price or a formula for this article. The key handle at 20 € on this window shows « + 8,00 € » against the 12 € series handle.
- **Variables:** a value for this article (a formula can read it).
- **Checks at save** (error under its field, `questions.3.max`, `questions.2.reponses.1.prix`, `variables.0.valeur`):
  - the question belongs to the tree; min ≤ max;
  - a limited list offers at least one answer, including the series ones;
  - the default is valid (for a choice: an offered answer);
  - a fixed price ≥ 0; a formula checked like any price formula.
- **Writes:** the article's rows in `articles_questions`, `articles_questions_reponses` and `articles_variables` are rewritten; own prices are standalone barèmes, the old ones deleted. Audit: article, « configuration ».

## Price by size (step C6b-2)

Tab « Prix » of the model editor. Code: Rust `configurateur/grille.rs`; front `pages/configurateur/grille-article.component.ts`, `core/configurateur/grille.logique.ts`.

- **A width × height table with « up to » limits**, as on windows24: a column covers widths above the previous limit up to its own (≤ 800, ≤ 1 200…); the same for rows. The two questions are number questions of the model (`largeur`, `hauteur` by default).
- **An empty cell has no price:** that size is « sur demande ».
- **Editing:** limits in the header, prices in euros, « Colonne » / « Ligne » to add (the next limit is proposed), a bin to remove. **Paste** a block copied from a spreadsheet (tabs and line breaks, French numbers) into any cell: the table grows as needed.
- **Cost:** a formula in euros (a purchase barème with one formula line); empty removes it.
- **Storage:** the table is one sale barème « Prix selon les dimensions » of the article; each cell is a grid line with `largeur ≤ L` (and `> previous L`) and the same for `hauteur`. Saving replaces the previous table. A sale grid with `entre` conditions on two questions (the old sample) is read as a table too.
- **Another kind of sale grid** (conditions on other answers…) cannot be read as a table: the tab says so and leaves it to the article form.
- **Checks:** two different number questions of the model; limits > 0 and increasing (`largeurs.2`); one cell per width and height; prices ≥ 0; the cost formula.

## Sharing models (step C6b-2)

Bibliothèque › Configurateur › Produits configurables. Code: Rust `configurateur/partage.rs`.

- **« Dupliquer »** (copy icon): code `<CODE>_COPIE` (then `_COPIE_2`…), name « … (copie) », same steps, questions, slots (same child models) and rules (« … (copie) »). No article is linked to the copy.
- **« Exporter… »** (download icon) writes `<CODE>.json`, readable JSON:
  - `format: "anvaya-configurateur"` (files exported before the rename, `"carpentrius-configurateur"`, are still read), `version: 1`, `modele` (the shared model's code);
  - `modeles`: the model and its sub-product models, children first (steps with their question codes, slots, rules);
  - `questions`: those placed in these models, with their answers (price in euros or formula, delay, article code, variables including the drawing ones, image in base64);
  - `variables`: those the answers, settings and formulas name, the drawing variables computed from the model's questions, and those they read;
  - `articles` and `familles`: the simple articles the answers, slots and rules name (code, designation, unit, VAT, prices);
  - `produits`: each article using the model, with its price table (`grille`), cost formula and settings (`reglages`).
- **« Importer un modèle… »** reads such a file; the imported model then opens.
  - **All or nothing** (one transaction). Every formula is checked; the variables' formulas once everything exists.
  - **Reused by code:** questions (same type and same answer codes), variables (same type), articles, families, sub-product models already there.
  - **Created:** the rest. A rule name already used gets « (2) ».
  - **Refused, nothing imported, every difference listed:** the model or a product article already exists; a question with another type or other answers (« essence : réponse « noyer » absente du fichier ; largeur : type texte ici, nombre dans le fichier »); a variable of another type; a missing unit or VAT rate; a reference missing from the file; an unknown format or a newer version.
- **The sample** is a file of this format, installed through the same import.

## Any product (step G1)

The configurator is not tied to joinery: a PC, a bike, a kitchen or a staircase are built the same way. Joinery only adds the drawing (`dessin = 'menuiserie'`). Code: migration `0018_produits_generiques.sql` (schema v18); Rust `configurateur/{modele,etat,prix,questions,partage,exemple}.rs`; front `pages/structure/question-configurateur.component.ts`, `shared/configurateur/configurateur.ts`.

- **Price from the article.** An answer priced « Prix de l'article » (`questions_reponses.prix_article`) costs its article's sale price in the configuration context: its price or its best barème, the lower, as for the base article. Its cost is the article's cost. It follows catalogue changes. An own price for the configured article (« Articles » tab) still overrides it. An article « sur demande » counts 0 € with a warning.
- **Quantity.** `questions_reponses.quantite` is a number formula (`nombre_barrettes`); empty = 1; 0 = not counted. Price, cost, eco-contribution and bill of materials are multiplied. The option line reads « Mémoire : Barrette DDR5 16 Go × 2 »; the tile shows « × 2 ».
- **Compatibility.** `questions.reponses_si` (« Réponses proposées si ») is a condition read for each answer, where `reponse.<propriété>` is the property of that answer's article (`reponse.socket = processeur.socket`, `reponse.puissance >= processeur.consommation + coalesce(carte_graphique.consommation, 0) + 150`). False: the tile is greyed; a chosen answer is retired with a notice (the default answer comes back if it is offered). A formula error is an anomaly and the answer stays offered. An answer's « disponible si » can read `reponse.` too.
- **Answers from a family.** `questions.famille_id`: at each save of the question, every active article of the family and its sub-families without an answer gets one (code = the article code in lowercase, label = its designation, « Prix de l'article »). Answers already there keep their edits; those whose article left the family or is archived are kept and listed in the save message. « Mettre à jour depuis la famille » saves. An answer removed by hand comes back at the next save: to leave an article out, use « Réponses proposées si », the article's settings, or archive it.
- **Archived articles.** An answer whose article is archived is never offered.
- **Tiles.** The answer's image, else its article's main image, else the swatch colour (`dessin_couleur`, « Vignette » block of the answer card). The joinery fields (opening, sashes, fill, handle, glazing bars, transom, colour target) sit in a collapsed « Dessin de menuiserie » block.
- **Long lists.** Above 12 answers, a search box filters the tiles (all words, accents ignored); chosen answers stay.
- **Samples.** « Ajouter un exemple » on Produits configurables installs `donnees/configurateur-pc.json` (« PC assemblé »: socket, memory type, board format, power budget, `nombre_barrettes`, compact case rule) or `donnees/configurateur-velo.json` (« Vélo sur mesure »: usage filters groupsets and wheels, rider height fixes the frame size, colour swatches, carbon + rack blocked). Both are shared-model files (format 2).
- **Format 2** of shared files adds `proprietes` (definitions with list values; values on articles and products), family `parent`, question `famille` and `reponsesSi`, answer `prixArticle` and `quantite`. Format 1 files still import. A property of another type is a conflict, listed like the others.

## On a document line (step C7a)

Code: Rust `ventes/prix.rs` (`Preparation::configuree`), `ventes/rattachement.rs`, `ventes/repo.rs`, migration `0020_lignes_configurees.sql` (schema v20); front `shared/configurateur/{configuration-ligne,recapitulatif-configuration}.ts`, `pages/ventes/editeur-document.component.ts`, `shared/grille-lignes/`.

- **Picking the article.** In the Code cell, a configurable article shows a « Configurable » badge instead of a price. Picking it opens the wizard in a window, with the document's client, price list and date and the line's quantity. « Appliquer à la ligne » is enabled once the configuration is complete (otherwise the first block is shown). « Annuler » leaves an empty line.
- **What the line gets.** The server evaluates the configuration again (`preparer_lignes_vente` with the answers) and refuses an incomplete one:
  - designation = the line text, description = the answers (printed, and BT-153 / BT-154 in Factur-X);
  - unit price and discount = the client proposal; cost = the configured cost; VAT as for any article;
  - the copy (`configuration`), shown by a « Configuré » tag;
  - sub-lines: eco-contribution per filière, free units (a copy of the configuration), the articles added by rules (`ajout_configuration`, see docs/prix.md), mandatory linked items; other linked items are suggested.
- **Reopening.** « Configurer » (gear in the line's actions) reopens the wizard on the summary with the saved answers, evaluated with today's model and prices. Applying replaces the text, price and sub-lines, like picking the article again. If the article no longer has a model, the line keeps its copy and the server says so.
- **Quantity.** Changing it never proposes the price again; the eco-contribution and the added articles follow at once, pro rata, and the server confirms after 400 ms.
- **Never recomputed.** The copy is saved as is and goes through every document of the chain (order, delivery note, invoices, credit notes, duplicates). On a line taken over from another document, or on the read view, « Voir la configuration » shows it read-only: text, answers, prices, added articles, delay, drawing and bill of materials (hidden in « Mode client »).
- **Checks at save.** A new line (or one whose article changed) with a configurable article must carry its copy: « « X » se configure : utilisez « Configurer » sur sa ligne. ». A copy must be version 1, of the line's article, with its answers, at most 256 KB; the database refuses a copy that is not JSON or not on an item line. Lines saved before an article became configurable stay as they are.

The Bibliothèque still shows a configurable article with a « Configurable » badge, the price « Sur mesure » and a « Configurer (essai) » button.

## « Fichier » answers (step C7b)

A question of type « Fichier » lets the seller attach a plan or a photo to a configured line. Code: Rust `configurateur/fichiers.rs`, `etat.rs` (`depuis_json`, `fichiers_joints`), migration `0021_c7b.sql` (table `fichiers_configuration`); front `shared/configurateur/configurateur.ts` (`joindre`), `recapitulatif-configuration.ts`.

- **In the wizard:** « Joindre un fichier… » (any file, 10 MB at most), then its name with « Ouvrir » and « Retirer ».
- **Value:** `{"fichier": id, "nom": "plan.pdf"}` in the `saisie`. Formulas, `obligatoire`, the line text and the description read its name: « Plan de pose : plan.pdf » is printed (PDF, Factur-X BT-154). The file itself is never printed nor sent by email.
- **Storage:** in the database (`fichiers_configuration`, so in the backups), one copy per content, kept apart from the catalogue's media (an article can never take a quote's file away).
- **Checks:** an unknown file (« Fichier joint introuvable : joignez-le à nouveau. ») or an unreadable value is an error under the question; the line is refused while it remains. A « Fichier » question has no default value.
- **The copy** lists the files (`fichiers`); « Voir la configuration » shows them with « Ouvrir » on every document of the chain.
- **Cleanup:** at startup, files that no document line references are removed two days after their upload (a wizard still open, an unsaved quote keep them meanwhile; uploading the same content again makes it new). Files of issued invoices always stay.
