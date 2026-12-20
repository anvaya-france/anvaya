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

Which model content is evaluated (the published version in force at the date, or the draft) is described in « Draft, test cases and publication (step U2) ».

A second command, `debloquer_configuration`, runs only when a greyed answer's explanation is opened. It searches what makes the answer possible, or the nearest accepted value of a refused number (see « Why an answer is greyed »).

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
   3. Availability: `disponible_si`. An unavailable answer is greyed in its tile, with its reasons (see « Why an answer is greyed »).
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

## Why an answer is greyed (step U1)

Code:
- Rust: `configurateur/explication.rs` (reasons), `configurateur/deblocage.rs` (what unblocks, nearest accepted value), `etat.rs` (`valeurs_proches`);
- front: `shared/configurateur/configurateur.ts`, `core/configurateur/configurateur.logique.ts` (`motifsAffiches`, `valeurAvec`, `bornes`).

**Reasons.** Each greyed answer of a visible question carries `indisponibilite.motifs`.
- The condition that removes it is read again, in the engine's order: the question's « Réponses proposées si », then the answer's « disponible si ». It is read term by term, in the answer's context (`reponse.<propriété>`).
- How each term is written:
  - `AND`: only the false parts.
  - `OR`: every part, joined by « ou ».
  - `NOT`: turns a comparison around.
  - A comparison gives « subject : what is expected (what there is) », for example:
    - « Largeur : au moins 700 mm (actuellement 600 mm) »;
    - « Socket : LGA 1700, comme « Processeur » (cette réponse : AM5) »;
    - « Puissance (W) : au moins 595 (cette réponse : 550) ».
  - `IN` lists the expected values: « Usage : Route ou Gravel (actuellement Ville) ». With a multiple-choice question it gives « avec … » or « sans … ».
  - A yes/no reference alone gives « … : oui (…) ».
- Subjects are the question's label (with its unit), the property's name (`reponse.socket`, `processeur.socket`), or the variable's description. Answer codes and list values are written with their labels.
- What cannot be put into words (a calculation on the left, a function) is quoted as written and marked **technique**. Technical reasons are hidden in client mode.
- A condition that cannot be evaluated gives « Condition à revoir dans le modèle : … ».
- When no reason is left to show: « Indisponible avec ces choix. ».
- Property and variable names are read from the database only when some answer is greyed.

**In the wizard.**
- A greyed tile (`data-indisponible`) shows « Pourquoi ? ».
- Clicking it opens a panel under the tiles (`data-explication`): the reasons, then « Ce qui le rend possible ». The answer's description stays on the tile.
- The tiles of a question fixed by a rule open nothing.
- Changing any answer drops the search; the panel closes by itself once the answer is available.

**What unblocks** (command `debloquer_configuration`, called when the panel opens). The configuration is loaded once; variants are then evaluated in memory.
- **Questions tried:**
  - those the failing condition reads, in the same product or through `parent.`;
  - a question fixed by a rule is replaced by the questions that rule reads (bike: the rider's height, not the frame size);
  - a variable is replaced by the questions whose answers set it and those its formula reads. Both replacements go one level deep.
- **Values tried:**
  - every other offered answer;
  - for a multiple choice, adding or removing each answer;
  - for yes/no, the other value;
  - for a number: the constants of the formulas that read it (± the step), its minimum and its maximum, nearest first.
- **A change is kept** when the greyed answer becomes available and its question stays visible. At most 5 answers are kept per question; for a number, the nearest value below and the nearest above.
- **Limit:** 150 evaluations or 400 ms. Past the limit, the panel says « Recherche arrêtée avant la fin ».
- **Applying:** the button gives the change **and** chooses the greyed answer, in one evaluation. For a multiple choice the answer is added to the others.

**Nearest accepted value.**
- **Refused by its bounds or step:** the number gets `propositions` under its error, computed without any evaluation:
  - the minimum;
  - the maximum, brought down onto the step;
  - or the two step values around it (96 by steps of 64 from 0 gives 64 or 128).

  The step counts from the minimum, as the check does. A click gives the value.
- **Refused by its `validation` formula:** « Chercher une valeur acceptée » calls the same command. It searches step by step (by 1 without a step), 25 steps each way, within the bounds.
- The hint next to a number field names the step when it is not 1 (« Entre 64 et 512 Go, par pas de 64 Go »).

## Draft, test cases and publication (step U2)

Code:
- Rust: `configurateur/publication.rs` (snapshots, versions in force, publish, republish, cancel), `configurateur/cas_test.rs`, migration `0037_publication_modeles.sql` (schema v37);
- front: `pages/configurateur/{tests-modele,versions-modele}.component.ts`, `core/configurateur/publication.logique.ts`.

**What is published.** What the model editor saves is the **draft**: the model, the shared questions, the per-article settings and the price table. Publishing freezes, for each article that uses the model (archived articles left out), a snapshot (`modeles_versions_articles.contenu`, format 1) holding:
- the model loaded for that article, with its settings and its sub-product models;
- the answers' barèmes, **by value** (their ids change at every question save);
- the article's own barèmes: the « Prix » tab's price table, the cost formula, any other barème of the article.

What stays live, as everywhere in anvaya:
- the rest of the catalogue: prices of answers priced « Prix de l'article », components, eco-contribution, properties;
- client conditions and price rules;
- the model's « actif » flag.

An answer whose article was archived or deleted after the publication is no longer offered, as when live.

**Which content is used.**
- An evaluation takes the version **in force at its date**: the latest version whose effect date is reached; on the same date, the highest number. That date is the document's date on a line, today otherwise.
- With no version for that (model, article) pair, the draft applies (user decision by default, 2026-12-15): a model stays live until its first publication, and an article linked to the model after a publication stays live until the next one.
- `DemandeConfiguration.brouillon` asks for the draft. The editor's « Essayer » tab and the test cases do.
- `EtatConfiguration.version` names the version used, and the line copy keeps it in `modele.version`; « Voir la configuration » shows « version N ».
- « Configurer » on a line evaluates again with the version in force at the document's date.

**Test cases** (tab « Tests », table `modeles_cas_test`). A test case is a complete configuration of an article and its expected price: the catalogue unit price excl. VAT, at quantity 1.
- **Saving one:** « Enregistrer comme cas de test » in « Essayer ». The draft's price at that moment becomes the expected price. The name is unique per model. An incomplete or « sur demande » configuration is refused.
- **« Lancer les tests »** replays the cases on the draft, at today's date. Each result is « Prix attendu », « Autre prix », « Incomplète » (with the first error or block) or « Ne s'évalue plus ».
- **« Accepter le nouveau prix »** makes the draft's price the expected one.
- **« Ouvrir dans Essayer »** reopens a case's answers in the « Essayer » tab.
- Cases can also be replayed on a published version (`lancer_cas_test` with `versionId`).

**Publishing** (tab « Versions », « Publier… »):
- The form replays the test cases first. **Any case that is not « Prix attendu » blocks the publication**, and the server refuses it too (field `tests`). Without any case, nothing checks prices, and the form says so.
- **Effect date:** today by default, never in the past. A future date gives a **scheduled** version: documents dated before it keep the previous one.
- A model without articles (a sub-product model alone) is not published: it is published inside the models that use it.
- Version numbers are never reused, even after a cancellation (`modeles_configuration.derniere_version`). A published version never changes (triggers).
- The images of a version's tiles (`modeles_versions_medias`) are kept by the orphan media cleanup.
- Each publication, republication and cancellation is in the audit trail (entity `modele_configuration`).

**Rollback.** « Republier… » on an older version creates a new version with the same content, at the date chosen, with the note « Reprise de la version N » by default. The test cases do not block it, since they describe the draft. « Annuler la publication » deletes a scheduled version whose date is not reached yet; a version in force cannot be cancelled.

**On screen.**
- **Banner** under the editor's header:
  - « Jamais publié : les devis utilisent ce que vous enregistrez. »;
  - « Version N en vigueur depuis le … »;
  - « Modifications non publiées : les devis utilisent la version N du … » (the draft's snapshot differs from the version in force, barèmes compared by content);
  - « N article(s) pas encore publié(s) … »;
  - a scheduled version is added at the end.

  The banner is read again at each change of tab.
- **« Versions » tab:** each article with its version in force and its draft state, then the versions (number, effect date, publication date, note, state « En vigueur » / « Programmée » / « Ancienne »).
- **« Produits configurables »:** a « Publication » column (« Version N » or « Jamais publié »).
- **Sales side:** the trial page and the line dialog use the published version.

## Standard values and price adjustments (step U3)

Code:
- Rust: `configurateur/{modele,etat,prix,grille,questions,reglages,partage}.rs`, `expression/{evaluation,types}.rs`, migration `0038_majorations.sql` (schema v38), tests `configurateur::tests_majorations`;
- front: `pages/configurateur/{question-configurateur,reglages-article,grille-article,modele-configurateur}.component.ts`, `core/configurateur/{grille,reglages,admin}.logique.ts`.

Style settings (off-size surcharge per product or option, as a coefficient or an amount; coefficient on the base, a category or the total; minimum price; flat fee; standard, exact or lower sizes) are not copied one by one. They become three general pieces, usable by any product.

**1. Standard values of a number question.**
- **Declared** on the question (« Valeurs standard », e.g. `800; 1200; 1800; 2400`) or for one article in its « Articles » settings, which win; empty on the article = the model's (shown greyed).
- **By default**, when neither declares any, the limits of the article's price table for that question.
- **« Seulement les valeurs standard »** (`valeurs_exactes`, on the question or the article): any other value is refused (« Valeurs standard : 800, 1200, 1800 ou 2400 mm. ») and the two nearest standard values are proposed (U1).
- **Wizard:** the standard values as chips under the field (click = take it), « hors standard » when the value is not one of them.
- **Formulas:** `est_standard(q)`, `standard_dessous(q)`, `standard_dessus(q)` ([docs/expressions.md](expressions.md)).
- Values must lie within the question's minimum and maximum (field `valeursStandard.i`).

**2. Rule action « Ajuster le prix ».** A configuration rule with a condition (optional), a value and a label:
- **The value** is a formula in euros excl. VAT, signed, for one unit. Besides everything a rule reads, it reads `montant.base`, `montant.total` (the price so far) and `montant.<question>` (the surcharge of a choice question's answers).
- **Applied** after the answers and sub-products, in priority order: each rule that gives a non-zero amount adds a line to the price breakdown, labelled with its rendered message, else its name. `montant.total` includes the rules before it.
- Not applied when the price is « sur demande ». A condition or value that does not evaluate adds a warning and nothing else.
- The amount is part of the configured price: line copy, client price, test cases and publication (U2) follow.
- **Examples** (Aide › Formules):
  - off-size 10 %: condition `NOT est_standard(largeur) OR NOT est_standard(hauteur)`, value `montant.base * 0.10`;
  - coefficient on the glazing: `montant.vitrage * 0.12`;
  - minimum price: `greatest(0, 150 - montant.total)`;
  - small-quantity fee: `if(quantite < 3, 40, 0)`.
- **Migration 0038** rebuilds `regles` to add the action, with « valeur requise ».

**3. Reading the price table** (tab « Prix », select « Lecture »):
- **« Cote supérieure »** (default): a size takes the next limit up (≤ 800, ≤ 1 200…);
- **« Cote inférieure »**: the limit at or below (≥ 800, ≥ 1 200…);
- **« Valeurs exactes »**: only the limits have a price, any other size is « sur demande ».

The mode is written in the grid lines' operators (`inf_egal`/`sup`, `sup_egal`/`inf`, `egal`) and read back from them: no column.

**Versions and sharing.** `Question` gains `standards` and `exactes` with serde defaults: versions published before U3 are read unchanged (`publication::FORMAT` stays 1). Model files are format 3 (standard values, reading mode, the new action); formats 1 and 2 are still read.

## Variants of a configuration (step U4)

Code: Rust `configurateur/variantes.rs`, `etat.rs` (`VarianteSaisie`, `avec_reponse`), `impression/donnees.rs` (`variantes_imprimees`), `modeles/commun.typ`, tests `configurateur::tests_variantes` and `impression::tests::variantes_des_produits_configures`; front `shared/configurateur/{configurateur,configuration-ligne,recapitulatif-configuration}.ts`, `core/configurateur/configurateur.logique.ts`. No migration.

Prints one option in brackets, anvaya keeps **whole variants** of a configured line, priced apart and never counted in the total.

- **What a variant is:** a name and the answers that change, by path (`vitrage`, `vantaux[2].ouverture`), of any question type, as many as needed. At most 5 per configuration (`VARIANTES_MAX`). They live in the saisie (`saisie.variantes`), so the line copy carries them and the quote total never changes. Factur-X is not concerned.
- **Evaluation:** each variant is the retained saisie with its answers applied, evaluated in memory on the same preparation (same published version, client, date and quantity). `EtatConfiguration.variantes` (and the copy's `variantes`) gives for each:
  - its name and its readable changes, in wizard order (« Vantail 2 · Ouverture : À soufflet »);
  - its catalogue unit price and gap, its client net price and gap (empty when « sur demande »), its delay and gap;
  - `possible` and a `motif`: a requested answer the engine had to replace, a refused value (« Largeur : Au plus 2400 mm. »), a block, the first error, or « Prix sur demande. ».
- **Wizard:**
  - **« Préparer une variante »** sets the current configuration aside; the answers changed next are the variant's, with its gap shown live and a proposed name (the chosen answer when only one changes). « Garder comme variante » keeps the difference (an answer taken back to its default keeps the evaluated value); « Annuler » brings the configuration back. Meanwhile « Appliquer à la ligne » waits.
  - **Panel « Variantes »:** each variant with its gap (client price when there is a client), changes, delay gap and, if impossible, why; « Retenir », « Renommer », « Retirer ».
  - **« Retenir »** swaps: the variant's answers become the retained configuration, and the values they replace become a variant in its place, named after the replaced answer (or « Configuration précédente »). Retaining it again goes back.
  - **« Comparer »** opens the summary, whose table « Variantes proposées » puts the retained configuration and its variants side by side (price, gap, delay, changes); it is printed with the summary.
- **On the document:** the client's choice is made by « Configurer », « Retenir », « Appliquer à la ligne », on a quote that can still be edited or on an order. The line shows « N variantes » next to « Configuré »; « Voir la configuration » lists them.
- **Printing, quotes and orders only:** under the description, one line per possible variant, « Variante « nom » : changes, + 330,60 € HT (non comprise dans le total) » with the client gap × the line quantity (« − … », « même prix »). Nothing on delivery notes, invoices and credit notes.

## Limits and safeguards (audit, 2026-12-15)

The configurator was audited for flaws (wrong prices without warning, crashes and hangs, lost input, inconsistencies). What was fixed, and the rules that now hold (tests `configurateur::tests_failles`, `catalogue::tests_operations_prix`):

- **Limits:**
  - a number answer must stay below 10¹⁵ in absolute value (« Nombre trop grand ») ; a question's minimum, maximum, step and standard values too, and a step is at least 0.000001 ;
  - the step and proposal arithmetic is checked (`etat::pas_depuis`): a huge number fixed by a rule gives an error, never a crash ;
  - a sub-product rank in a path (template, variant, formula) goes from 1 to 50 (`etat::INSTANCES_MAX`), and a template's rank is checked against the slot's maximum ;
  - a model whose worst case creates more than 2 000 sub-products in total (maximum of each slot, 50 when empty, multiplied along nesting) is refused at save time, for itself and its parents, and at evaluation ;
  - a code read is 200 characters at most.
- **Prices:**
  - a quantity or « Ajuster le prix » amount too large, and an answer price formula that fails (a hidden question read…), give a warning instead of counting 0 in silence ; sums saturate instead of overflowing ;
  - the base price competes only with fixed-price barèmes (the size table…); a percentage barème (promotion, tier in %) applies once, to the configured price, in the client proposal ;
  - the article's own price competes with the table only if it is fixed, or computed on a positive cost (a coefficient family without purchase price no longer gives 0 €) ;
  - an empty cell of the price table is saved as a line without price (formula `null`) : an all-empty column or row keeps its limits, and that size stays « sur demande » ;
  - a negative configured price is counted 0, with an anomaly that gives the negative amount ; variants too ;
  - an answer whose article is an ouvrage costs what its composition costs ; a configured ouvrage priced as the sum of its components gets the eco-contribution of the components it keeps, at their configured quantities ;
  - « sur demande »: variants show no gap, and the line copy carries `surDemande` (« Voir la configuration » shows « Sur demande ») ;
  - a tile's surcharge uses the same reference as the price: the first series answer.
- **Publication and data:**
  - a question cited by a code template cannot be renamed ; removing a question from a child model re-checks the templates of its parents ; publishing re-checks the template ;
  - republishing an old version also takes, for articles absent from it, the content they have today ;
  - a test case whose article uses another model, or is archived, is « Article retiré du modèle »: it does not block publication, and « Accepter » refuses it ;
  - files attached to test cases are kept by the cleanup and copied with a company ;
  - the publication form warns when a version scheduled later will replace the new one ;
  - importing a model checks the variables' default values ; deleting a model removes the images only its versions kept.
- **Screen:** every change of the saisie marks the wizard « en attente » at once; « Appliquer à la ligne », « Garder comme variante », « Retenir », « Renommer », « Retirer » wait for the evaluation (a double click removes one variant, never its neighbour). « Annuler » after « Lire comme code de configuration » gives the line back as it was; a late answer of « Appliquer à la ligne » after « Annuler » is ignored.
- **Accepted risk:** saving a quote does not re-evaluate a configured line's copy (`ventes/repo.rs::copie_lisible`); printing, quote validation rules and supplier orders read it. anvaya's screen always gets this copy from the server (« Appliquer à la ligne »), so only a modified screen could make it inconsistent: defence in depth, not an exploitable flaw for a local app.

### Second audit (2026-12-15)

A second search found 35 more flaws; all are fixed (tests `configurateur::tests_failles2`, `ventes::tests_configures::audit`, `catalogue::tests_operations_prix::annulation_apres_question_reenregistree`, `commun::fichiers::tests`). No migration.

- **Files (security):**
  - **Allow-list for « Ouvrir »** (`commun::fichiers::OUVRABLES`): PDF, images, Office documents without macros (docx, xlsx, pptx, odt…), text and CSV, plans and 3D (dwg, dxf, stl, step, ifc…), audio and video. Any other type (exe, bat, js, docm, lnk, a file without extension…) stays attached but does not open: « … ne s'ouvre pas depuis anvaya (il pourrait lancer un programme) : utilisez « Enregistrer sous… » ». The name and extension used are the stored ones, never the screen's.
  - Attachments of « Fichier » answers get « Enregistrer sous… » next to « Ouvrir » (wizard and « Voir la configuration »). Saving, for attachments and article media, keeps the file's extension.
  - The copy opened is temporary (`%TEMP%/anvaya/Fichiers`, `…/Medias`): marked as coming from the Internet under Windows (Word and Excel open it in protected view), copies older than a day are removed first.
  - A media link opens only if it is a web address (`http://`, `https://`).
  - Stored names lose invisible and direction characters (`plan[U+202E]fdp.exe` showing as `plan.exe.pdf`) and are cut to 120 characters, extension kept.
  - An image announcing more than 16 384 pixels on a side or 64 million pixels is refused (its header is read; a 10 MB file could announce 100 000 × 100 000 pixels for the PDF and the screen).
- **Model import:** a file over 64 MB is refused before reading; an answer image is measured before decoding; a model with more than 2 000 rules is refused; rule names already taken are read once (`NomsPris`), not once per try.
- **Drawing:** an answer with different inside and outside colours keeps both (« L'intérieur, et l'extérieur d'une autre couleur »); saving it no longer drops the outside one.
- **Configured lines on documents:**
  - changing the quantity of a configured line always re-evaluates it (rules and prices may read `quantite`): new copy and cost; the text and the price follow when they were not edited (else a notification gives the configuration's price); articles added by rules appear or go; a configuration refused at the new quantity blocks saving until the line is reconfigured or the quantity changed;
  - a line already sent to a supplier (purchase line of a non-cancelled order or price request) keeps its configuration: « déjà transmise au fournisseur (CF-…) » ; its quantity and price stay free;
  - free units of a configured product carry no copy: they are their line's units; supplier orders read the line's configuration, quote validation rules skip them;
  - a configured ouvrage is ordered from its configured bill of materials (components kept, at their configured quantities, and the articles of its answers; rule-added articles have their own sub-line), no longer from the catalogue composition;
  - the configuration's warnings and anomalies follow the prepared line (shown when applying, and for pasted codes).
- **Renames that broke formulas in silence** are refused:
  - a sub-product slot renamed or removed while a formula outside its model reads it (`vantaux[1].largeur` in a question, a price table…);
  - a question targeted by a rule (« fixer la réponse », « visibilité »);
  - an answer named by a « fixer la réponse » rule or taken by default by an article;
  - an article code added or removed by a rule;
  - a question removed from a model while still read by its rules, text, sub-product counts, its questions and answers, the price tables, compositions and eco-contributions of its articles, or the rules and text of a model that contains it.
- **Checks at save:** an answer's price formula sees only its product's answers and sizes: `count`, `sum`, `min`, `max` of sub-products, `est_standard`, `standard_*` and sub-product fields are refused there (use an « Ajuster le prix » rule); a rule fixing a number or yes/no question must give a number or yes/no; a default value stays within the question's (or the article's) bounds and choice limits; a rule cannot add a configurable article; an archived article added by a rule is skipped with a warning.
- **Engine:**
  - the number of passes follows the model (questions + rules + 2, 10 to 200): a chain of « fixer la réponse » rules no longer reads as a contradiction; a contradiction seen in an earlier round is forgotten when the round settles;
  - `label(vantaux[2].ouverture)` works;
  - an error in a sub-product count formula is shown (it was erased by the next pass);
  - a rule fixing an answer that is not possible blocks the configuration (« Règle « X » : « … » n'est pas possible pour « … » avec ces choix ») instead of leaving the question locked on another answer;
  - answer codes typed in another case (`PIN`) take the model's code, and a greyed answer is never taken by default;
  - a multiple-choice question with a minimum of choices and nothing chosen is incomplete;
  - « what makes this possible »: a proposal must leave the target answer chosen and not locked; a yes/no question without answer tries yes and no;
  - `IN`: an answer code « 2 » equals the number 2; dates are exactly AAAA-MM-JJ; the quote text keeps its line breaks (spaces inside a line are still tightened).
- **Editors and publication:**
  - codes swapped between answers, steps or slots, and names swapped between the rules of a model, save in one go (provisional codes first);
  - « Tests » and « Versions » wait for unsaved changes to be saved, like « Essayer »;
  - the version in force is the model's latest one at the date; an article not in it follows the draft (it no longer falls back to an older version of the model);
  - cancelling a price operation finds a barème or a price table recreated by saving its question or article (by the answer, the article's answer setting, or the article and barème name).
- **Variant gaps** are per unit, at the client's price of the copy: the headings now say « écart par unité ».

### Third audit (2026-12-15)

A third search, in four parts (regressions of the second audit; variants, codes and the wizard's state; configured lines through sales and printing; publication, sharing, company copy and Clippy), confirmed 38 more flaws; all are fixed (tests `configurateur::tests_failles3`, `ventes::tests_configures::audit`, `catalogue::tests_operations_prix`, `configurateur::tests_partage`, `impression::tests`). No migration; model files go to format 4.

- **Variants:**
  - a variant's gap includes what changes outside the product price: the articles its rules add (pose…), at the client's price for their quantity, and the eco-contribution (« Sans pose » no longer prints « même prix »);
  - a variant whose price needs checking (an article « sur demande » counted 0 €, a formula that fails, a negative price brought to 0) is not offered: « Prix à vérifier : … »;
  - a « Fichier » question is never part of a variant (« Joindre » is disabled while preparing one).
- **Configuration codes:**
  - a code is read back right after it is written; if it would read differently (an empty field letting the next one be read in its place), it is not written: `codeAbsent` « Ce code se relirait autrement… » ; a yes/no question without answer writes its « no » text;
  - a pasted code whose configuration comes out different (an answer greyed or fixed by a rule) gets a warning on its line: « la configuration obtenue s'écrit « … » » ; the line's notices (answers removed because no longer possible) follow it too;
  - a pasted line from which a quantity was taken (« 1200×1450 ») is first read whole as a code (`CodeColle.brut`);
  - a pasted list loads the candidate products and their models once, and prepares its lines with one catalogue and one set of rules;
  - « Saisir un code… » in a model's « Essayer » tab reads the draft.
- **Configured lines on documents:**
  - the « already sent to the supplier » lock looks at the whole line family (the quote line it comes from, the lines taken from it): an order placed from the quote also locks the client order's line;
  - an order line already invoiced (even a draft invoice) or delivered keeps its configuration;
  - a configured line « sur demande » left at 0 € gets « Ligne N : prix sur demande, à indiquer » (the copy's `surDemande`, not only the catalogue article's);
  - the description goes through sub-products at every depth; the copy carries `descriptionFabrication` (every answer asked, printed for the client or not, every sub-product), which supplier orders use.
- **Quantity changes (regressions of the second audit):** a line whose article has lost its model, or whose model is deactivated, keeps its copy and its quantity changes (only a configuration refused at that quantity blocks saving); a refusal is forgotten when the line is no longer configured; a price set by the configuration and not touched follows the quantity, « sur demande » included (with a notification); new warnings are shown; an article added by a rule and removed by hand stays removed, but other articles the rules add at the new quantity are added.
- **Printing and e-invoicing:**
  - a character the embedded fonts cannot draw (emoji, ideogram) is replaced by « ? » in the PDF data, with a warning naming it: the PDF, finalisation and invoice issue no longer fail;
  - Factur-X keeps the lines 2+ of a multi-line designation in the item description.
- **Price operations:**
  - cancelling an operation applied early (« Appliquer maintenant ») cancels the version it scheduled; cancelling one after another version was published since no longer republishes the old version (which would drop that publication): it says to publish the draft, which has the old prices back;
  - the backup « Avant opération sur les prix » has a name per operation (`avant-prix-<date>-<id>.sqlite`) and, inside it, the operation is marked cancelled: restoring it does not apply the operation again at the next opening;
  - an answer of a sub-model also used by another model (or a model containing the selection) is set aside as « question partagée avec … »;
  - an amount is at most 1 000 000 €, and computed prices above 10¹² € are set aside (« prix trop grand ») instead of overflowing.
- **Publication and test cases:**
  - the product list's « Publication » column and republishing follow the model-level rule (the model's version in force, else the draft for an article not in it);
  - comparing a draft with its version ignores variables the model does not read (an unrelated variable no longer marks every model « modified »);
  - a test case is replayed at the date its price was accepted (a dated barème that starts or ends later does not make it fail).
- **Editors (regressions of the second audit):**
  - swapping answer codes no longer breaks the 30-character limit of external codes (they go through empty);
  - another model with its own slot of the same code no longer blocks renaming a slot;
  - removing a question reads formulas by scope: this model's formulas by the question's own code, a parent's through `slot[].question` (or the bare code in a parent that does not ask it), a sub-product's through `parent.question`;
  - rule names with accents are compared in Rust (« Équerre… » duplicates and imports);
  - `count(question)` of a multiple-choice question is allowed in an answer price formula;
  - an article's default value (its own or the question's) is checked against its bounds (its own or the question's), and a question's bounds against the defaults of the articles that use them;
  - the engine stops as soon as a state comes back (a contradiction) instead of running up to 200 passes per node.
- **Wizard:** a file being uploaded keeps the wizard « en attente » (« Appliquer » waits), and a file or a code read that finishes after the variant being prepared changed is not applied to the wrong configuration; a number fixed by a rule shows the rule's value, not what was typed.

### Fourth audit (2026-12-15)

A fourth search (regressions of the third audit; the admin screens; units, rounding and dates; extreme or crafted inputs) confirmed 42 more flaws; all are fixed (tests `configurateur::tests_failles4`, `catalogue::tests_operations_prix::bareme_au_cent_arrondi_sur_son_prix`, `impression::tests::caractere_invisible_ignore`, front spec of `lireValeursStandard`). No migration.

- **Decisions (2026-12-15):**
  - a visible yes/no question without an answer is worth « non » everywhere (formulas, codes, printing), as the screen shows it; a required yes/no question is therefore never « unanswered »;
  - sub-products nest on **5 levels at most** under the product (`modele::PROFONDEUR_MAX`): deeper models are refused at save and import, and loading stops there for older bases.
- **Prices:**
  - saving the « Prix » tab rewrites the table's lines inside its barème, which keeps its type, « prix pour », minimum price and dates; the table edited is the one in force today when an article has several; model files (format 4) carry these settings;
  - an eco-contribution formula reads the configuration's answers (`0.9 * largeur * hauteur / 1000000`); a formula that gives nothing is a warning, not a silent 0;
  - eco-contribution amounts are netted **per filière** (a replaced series answer is deducted even when its scale code differs);
  - an answer priced « Prix de l'article » whose article sells by coefficient without a purchase price is not 0 € (its barème or « sur demande »);
  - a percentage promotion with a minimum price stays a candidate for a configured product, at its minimum;
  - the quantity of a rule-added article is kept exact per product and rounded once on the line (⅓ h × 300 = 100 h); answer quantities and the bill of materials still round per product to the thousandth (a difference below a thousandth per unit);
  - « Prix minimum » of a barème is labelled « Prix unitaire minimum » (it is per unit, even for a price per 100).
- **Variants:** only a warning the variant brings (not one the retained configuration has too) makes it « Prix à vérifier »; a variant that does not change the added articles or the eco reuses the retained configuration's amounts instead of pricing them again.
- **Codes:** a code may end on optional fields and spaces (it is trimmed when written, and the reader accepts the end); a question shown or hidden by a « visibilité » rule counts as optional for reading; a pasted line that was refused comes back as pasted; only products whose model has (or published) a template are loaded to read a code, and a product whose model fails to load no longer blocks reading for the others.
- **Sharing (format 4, completed):** « somme des composants » is exported and imported (`prix_compose`); a simple article keeps its price table among its barèmes; the price table of a product carries its barème settings; reused articles whose price or way of selling differ are listed; the import builds its formula dictionary once (no longer once per question).
- **Configured lines:** when a rule no longer adds an article, the article leaves with its own sub-lines (its eco-contribution); supplier orders get the manufacturing description plus the quote's description when the seller edited it.
- **Admin screens:**
  - « L'intérieur, et l'extérieur d'une autre couleur » saves (the outside colour is checked as #RRVVBB);
  - a slot's article typed with a mistake (or a designation) is refused under the field, not dropped;
  - standard values « 800 1200 1800 » or « 800, 1200 » are refused (separate them with « ; »); an article's standard values stay within its bounds;
  - saving the model reloads the « Articles » and « Prix » tabs, and waits for their own unsaved changes to be saved first;
  - a question that is not a number no longer keeps (nor checks) hidden number fields;
  - errors shown by rank are cleared when a step, slot or rule is removed or moved; answer-variable errors land on the right row;
  - a new step whose label gives an existing step's code gets another code; a clash is reported under the label;
  - editors are inert while saving (no typing lost when the server's copy comes back);
  - « Enregistrer comme cas de test » waits for the evaluation; a test case whose article left the model does not open in « Essayer »;
  - closing the window with unsaved changes asks first (pages shown by the router register themselves); the variables screen has the unsaved-changes guard and asks before « Modifier » replaces an edit.
- **Robustness:** chains of binary operators count against a limit (200 per formula, see the fifth audit); the sub-product count saturates instead of wrapping; additions in configured pricing saturate; the APE and SEPA creditor checks refuse non-ASCII text before slicing; a JPEG with padding bytes between segments is measured; invisible format characters pasted from Word (soft hyphen, joiners, direction marks) are dropped from the PDF data instead of printing « ? »; default answers no longer search each answer (questions with tens of thousands of answers); the billing schedule's default date is the local date.

### Fifth audit (2026-12-15)

A fifth search (regressions of the fourth audit; the admin screens; units, rounding and dates; extreme or crafted inputs) confirmed 37 flaws; 36 are fixed with the smallest change, and one is an accepted risk (a product whose model fails to load is skipped when a code is read without an article, so another product may read the code: refusing it blocked every pasted list; the broken product says why when its own article is chosen) (decision of 2026-12-15: no improvement in this round), then reviewed apart (tests `configurateur::tests_failles5`, front specs of `coutTotal`, `nombreSaisi`, `lireListeCodes`, `prixDeLaReponse` and the barème fields). No migration.

- **Security:**
  - a received XML invoice is shown as plain text in a sandbox (no script, no style, no request); article media are served with a sandboxing policy too;
  - a CSV export prefixes with « ' » a text that starts like a spreadsheet formula (`=`, `+`, `-`, `@`, tab): a designation from a supplier tariff or an imported model can no longer run in Excel;
  - restoring a backup keeps this machine's backup folder (the restored base cannot send later backups to a network share).
- **Prices:**
  - a purchase barème in % (supplier discount) is never offered as a client promotion on a configured product;
  - an answer priced « Prix de l'article » whose article sells by coefficient starts from the cost read in the configuration (a purchase barème on the dimensions), like its cost;
  - a **chosen** answer whose article is removed by a `retirer_article` rule loses its price, cost and eco-contribution too (it already left the bill of materials); a replaced series answer keeps its value and is still deducted;
  - a rule-added article with a tiny quantity per product (0,0004 h) is kept: the exact quantity decides, and the line rounds it (2 h on 5 000 units);
  - in « somme des composants », a component's eco-contribution formula reads the configuration (a failure is a warning);
  - a price operation in formula mode reads `prix` and `cout` **per unit**, even for a barème per 100 (the help says so);
  - a supplier row whose unit price would overflow (huge price for a tiny « prix pour ») is refused on its row.
- **Admin screens and data:**
  - removing a question read by an answer's price formula (the answer's grid, or an article's own answer barème) is refused like any other formula;
  - in a limited list, an answer with its own price for the article must be proposed (otherwise it was offered anyway);
  - a « Fichier » question has no default on an article either (the field is not shown, and an older default is dropped at save instead of blocking it);
  - a question drawn from a family accepts its maximum number of choices on its first save;
  - when saving, a slot with maximum 0 counts once in the 2 000 sub-products limit (its model is still loaded); the depth and count walks remember shared sub-models;
  - importing a model refuses compositions that become circular or too deep with the base's articles;
  - barème fields (« Prix pour », minimum, priorities, quantities, values) refuse unreadable numbers under the field instead of saving them as empty or 0; a discount is checked to 2 decimals, as it is stored; what the chosen calculation hides (value, tiers, grid) never blocks;
  - the swatch colour is checked as #RRVVBB under the field; a hidden invalid outside colour is cleared;
  - emptying a formula field no longer crashes saving a question, a variable or a rule;
  - an article typed with a mistake in a slot stays blocking when another element is removed or moved;
  - « Nouvelle variable » asks before replacing an unsaved edit;
  - the « Tests » tab no longer says a case whose article left the model blocks publication; « Accepter le nouveau prix » asks first; the « Versions » tab keeps « Publier » off when the cases could not be replayed; a failing publication state is reported;
  - the family and model lists of « Opérations sur les prix » show the value they were opened with;
  - an answer priced by its article reads « prix de la réponse (celui de son article) » in the article settings.
- **Input:** spaces in a typed number are thousands only (« 1 200 », « 1 200 000 », « - 1 200 », repeated spaces); « 500 600 700 » is refused instead of read 500 600 700 (screen and engine), and so is « 123 456 789 » (three groups starting with three digits look the same: type it without spaces); a yes/no answer keeps its label in printed sub-product lines; a variant stored before « oui/non sans réponse = non » is not made impossible by it; a contradiction message names the variables that keep changing.
- **Review of the fixes:** a separate read of this round's changes found 9 problems, all fixed before the tests: a model that fails to load is skipped again when reading a code (refusing blocked every pasted list); an answer's price reads its purchase barème in the answer article's context; a replaced series answer is still deducted; settings of questions removed in the same save do not block it; spaced signs and repeated spaces read again; comparisons do not count in the formula depth; free units take their line's cost in the editor too; the settings show the « proposée » error under the answer; slots at maximum 0 count once only when saving (not at evaluation, so a published version is never refused).
- **Documents:** the cost of an imposed-amount line (progress invoice) is prorated on its amount, the same way in the editor and the saved document (10 u × 1 000 €, cost 600 €/u, 30 %: 1 800 € of cost); free units take their line's unit cost after a quantity change.
- **Robustness:** the formula limit is the real depth of the tree (200 levels, comparisons not counted), not the number of operators: operators spread over groups or arguments are allowed, a chain `a OR b OR …` still stops at 200 links as before; a 28-digit number in a supplier tariff no longer crashes (a price too large is refused on its row); at most 1 000 columns are read from a workbook (CSV is bounded by its size) (one cell in column XFD made every row 16 384 cells); naming duplicate headers is linear; a pasted code list with many tabs no longer freezes the screen; the FEC file name takes the SIREN's first 9 digits by characters.

### Sixth audit (2026-12-15)

A sixth search (regressions of the fifth audit; a configured product from quote to invoice in everyday use; model administration and lifecycle; crafted inputs and security) found 33 flaws (one reported twice); 31 are fixed with the smallest change and two are accepted risks (tests `configurateur::tests_failles6`, updated `tests_failles5`). A separate review of the fixes found 12 problems, all fixed before the tests. No migration.

- **Decisions (2026-12-15):**
  - the Code cell of a configured line is locked: reconfigure the line, or delete it to change the article;
  - a question or sub-product slot keeps its code while an editable quote or order (or a test case) holds a configuration of its model or of a model containing it: saved configurations store answers by code, and a rename made them fall back to defaults silently;
  - a model's first publication takes effect today: until a version is in force, quotes read the draft, which would already carry the future prices; the next versions can be scheduled (an article linked since does not block it).
- **Security:** a restore keeps this machine's connection settings (backup and PDF folders, Google Drive, Microsoft 365 mail, PDP, and the SMTP server, port, security and user when this machine has one; the sender and signature come from the backup) and re-creates the database triggers and views as this version of anvaya creates them (a modified base could remove the protection of issued invoices or add a trigger rewriting amounts).
- **Prices and documents:**
  - a rule-added article whose quantity per product rounds to 0 appears when the line's quantity grows;
  - a configured price never edited by hand follows the quantity again after the document is reopened (the copy keeps the proposed line price, `prixLigne`);
  - a quantity change on a locked line (sent to the supplier, delivered or invoiced) cannot swap an answer that became impossible: the lock compares the answers actually retained, and a line whose answers were not changed by hand keeps its configuration (and its text) when the model changed since;
  - an order line already invoiced shows « Voir la configuration », not « Configurer »; its quantity is still followed;
  - a printed variant gap applies the document's global percentage discount;
  - the gap shown while preparing a variant counts the rule-added articles and the eco-contribution, like the kept variant's gap (for a client, the added articles at catalogue price, marked « environ »);
  - a supplier order keeps the supplier's reference when the configured product has no configuration code;
  - an answer priced « Prix de l'article » reads its price and its cost in the answer article's context;
  - a chosen answer whose article a `retirer_article` rule removes keeps its price (as its tile says; an « ajuster le prix » rule changes it if needed), but not its cost (subtracted once, even when it is also a component) nor its eco-contribution;
  - a price operation counts the published models whose answers are priced by a changed article, or whose configured ouvrage has it as a component (a model never published follows its prices live and is not frozen); « publier » skips a model that has a scheduled version.
- **Model administration:**
  - « modifié » is measured against the latest version, even scheduled; a variable read only by a composition, eco or answer-article formula counts too;
  - removing the only answer of an article's limited list reopens the list to every answer (with a remark);
  - a multiple-choice article default `a;b` protects its answers from removal or recode;
  - saving the « Prix » tab keeps the cost barème (a false « modifié » came from recreating it);
  - only the product's own number questions can be the axes of its price table; sub-product questions reached through a slot with its own article are set on that article, not in the product's « Articles » tab;
  - « Accepter le nouveau prix » says the price retained is today's, and the notice gives the amount stored;
  - an old default on a « Fichier » question no longer answers it.
- **Limits:** a supplier workbook's row limit counts filled cells only; a slot at maximum 0 creates nothing again (the 2 000 sub-products limit ignores it) but counts among the sub-models loaded (20 000 at most); a model's estimated evaluation work (for each possible sub-product, (questions + rules + 2)²) is capped at 2 000 000; a price table has 100 limits per side at most (each below a billion, 0.001 apart) and prices below ten billion euros; a supplier tariff has 1 000 000 lines at most, a .xls 5 million cells, a .xlsx 1 GB once decompressed; barèmes of a model file pass the article form's checks (prices below ten billion euros, « prix pour » up to a million, dates); a per-unit barème price saturates instead of wrapping; a model export over 64 MB is refused at export (the import refuses it anyway); the formula depth counts only chained operators (`a OR b OR …` allows 200 links as before).
- **Accepted risks:**
  - two windows editing the same model or question: the last save wins (a version stamp would need a migration; single user);
  - a CSV export keeps the visible apostrophe before « +33 6… » or « - Pose comprise »: without it Excel reads them as formulas (#NAME?).
- **Review of the fixes:** a price operation no longer brings a scheduled version forward; restoring on a new machine keeps the sender and signature; a quantity change on a locked line is accepted again; a styled empty cell far down a workbook no longer refuses it; the rename guard covers draft invoices and delivery notes and reads the model from the copy; older model files with settings for slot-article questions import (those settings are ignored); `lus_hors_version` covers sub-models and slot articles.

## Configuration codes (step U5)

Code: Rust `configurateur/code.rs` (template analysis, checks, writing, reading with backtracking, pasted lists), migration `0039_codes_configuration.sql` (schema v39), `achats/transferts.rs`, `impression/donnees.rs`, tests `configurateur::tests_codes` and `impression::tests::code_des_produits_configures`; front `shared/configurateur/configurateur.ts`, `shared/grille-lignes/`, `pages/ventes/editeur-document.component.ts`, `pages/configurateur/modele-configurateur.component.ts`, `pages/structure/question-configurateur.component.ts`.

Has a mask per family and an entry field in its wizard, anvaya has **one readable code for any product, written and read with the same template**, typed on the quote line itself or pasted as a list, and sent to the supplier.

- **External code of an answer** (`questions_reponses.code_externe`, « Code externe » on single-choice answers): what the code writes (a manufacturer code, a reference…). The technical code stays the formulas'. Unique within the question, case ignored; 30 characters at most, no braces.
- **Template of a model** (`modeles_configuration.gabarit_code`, tab « Texte et dessin »): fixed text and fields.
  - `{essence}`: the chosen answer's external code;
  - `{largeur}`: a whole number as is; `{largeur:4}`: on 4 digits, zero-padded;
  - `{pose}`: O or N; `{pose:P/-}`: two texts for yes / no;
  - `{vantaux[2].ouverture}`: a question of a sub-product;
  - `{article}`: the configured article's code;
  - `{{` and `}}` write a brace.
- **Checks when the model is saved**, on the model as written: each field is a question of the model or of the sub-product named, of a type that fits in a code (single choice, number, yes/no) and with a fitting format; every answer of a cited question has an external code; two fields side by side need a first field of fixed length (`{largeur:4}`, codes of the same length, yes/no texts of the same length), otherwise a fixed text between them. Saving a cited question checks again every model citing it: an external code cannot be removed or duplicated while a template uses it. « Imprimer le code » needs a template.
- **Writing** (`EtatConfiguration.code`, the copy's `code`): a question without an answer (hidden, sub-product absent) writes nothing. When the code cannot be written (an answer without external code, a number with decimals or too long for its digits), `code` is empty and `codeAbsent` says why (shown outside client mode).
- **Reading** (`lire_code_configuration`): left to right, case ignored, trying the longest codes first and backtracking (at most 20 000 steps). An optional field (sub-product, hidden or not required question) may be empty. A code that does not read says where, at the furthest point reached: « « X9 » n'est pas un code de « Essence de bois » : CH, PI, ME. », « « Hauteur » (4 chiffres) manque à la fin du code. », « « Z » en trop à la fin du code après « … ». ».
  - With an article, its template; without, every active configurable article's template, and exactly one must read it (otherwise the products that do are listed).
  - The model used is the version in force at the document's date (U2), else the draft: a template is published like the rest of the model.
  - The answers read are then evaluated as usual: an impossible combination shows its reasons (U1).
- **Where codes are used:**
  - **Wizard:** « Code : … » under the delay, live; « Saisir un code… » fills the whole configuration (variants are kept).
  - **Code cell of a quote or order line:** when no article matches the typed text, « Lire « … » comme code de configuration » (or Enter) takes the article read and opens the wizard filled, on its summary.
  - **« Coller des codes de configuration… »** under the lines of a quote or order: one code per line, with its quantity (« 3 × CODE », « CODE;3 », two spreadsheet columns; « 1200x1450 » stays a code). Each code that reads becomes a configured line with its sub-lines, like « Appliquer à la ligne » (`preparer_lignes_codes`, 200 codes at most); the others stay in the field with their reason.
  - **Supplier orders** (« Commander aux fournisseurs »): a configured sales line becomes a purchase line with the configuration's code in the Code column, the configured text and answers, at the configured cost (no supplier discount on top). Before U5 the supplier did not even see the sizes.
  - **Printing:** with « Imprimer le code sous la ligne des devis et des commandes », « Code : … » under the description on quotes and orders (the copy's `codeImprime`), never on delivery notes, invoices or credit notes.
- **Versions and sharing:** `Reponse.code_externe`, `ModeleCharge.gabarit_code` and `imprimer_code` have serde defaults (versions published before U5 have no code until republished). Model files (format 3) carry the external codes, the template and its printing.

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
5. **« Ajuster le prix » rules** (step U3), in priority order, each a named line (see « Standard values and price adjustments »).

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

## Product photo (`dessin = 'aucun'`)

Some manufacturers' catalogues show a photo of the door or the bike: it can replace the drawing.

- **Setting:** in the model editor, « Visuel du produit » is either « Photo de l'article » (`dessin = 'aucun'`, the default) or « Menuiserie : dessin à la mesure » (`'menuiserie'`). No migration.
- **The photo:** the configured article's main photo (Bibliothèque › the article › Médias, role « principal »), an embedded image (a link is not used). It is fixed: it does not change with the answers (decision of 2026-12-15).
- **Where it shows:**
  - in the wizard, in place of the drawing (`EtatConfiguration.photo`, a media id);
  - in « Voir la configuration »: the line's copy keeps the media id (`photo`);
  - on quotes and orders, under the line, 35 mm wide, with the setting « Imprimer le dessin ou la photo des produits configurés » (Paramètres › Documents). PNG, JPEG, GIF and WebP print; a media deleted since, or a file the PDF cannot read, prints without the photo (with the usual warning), never blocks the document.
- **Code:** Rust `configurateur::photo_principale`, `impression::photo_imprimee` (tests `configurateur::tests_photo`, `impression::tests::dessin_des_produits_configures`); front `shared/configurateur/photo-produit.ts`.

## Sample « Fenêtre bois sur mesure »

`donnees/configurateur-exemple.json` is a shared-model file (see « Sharing models »). It is installed through the import with the starter catalogue of a new database, or on demand from Produits configurables. What exists is reused by code; refused if the model exists (« déjà installé »). Like the PC and bike samples, it is installed in the interface language from `configurateur-exemple.en-GB.json` / `.es-ES.json` (same codes, formulas and prices; see « Starter catalogue files » in [catalogue.md](catalogue.md)).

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

- **A width × height table with « up to » limits**, as on windows24: a column covers widths above the previous limit up to its own (≤ 800, ≤ 1 200…); the same for rows. The two questions are number questions of the model (`largeur`, `hauteur` by default). Since U3 the table can also be read at the lower limit or at exact values only (see « Standard values and price adjustments »).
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
  - `format: "anvaya-configurateur"` (files exported before the rename, `"carpentrius-configurateur"`, are still read), `version: 4` (1: C6b-2; 2: G1; 3: U3 standard values, table reading, « Ajuster le prix »; 4: how articles sell, third audit; all are read), `modele` (the shared model's code);
  - `modeles`: the model and its sub-product models, children first (steps with their question codes, slots, rules);
  - `questions`: those placed in these models, with their answers (price in euros or formula, delay, article code, variables including the drawing ones, image in base64);
  - `variables`: those the answers, settings and formulas name, the drawing variables computed from the model's questions, and those they read;
  - `articles` and `familles`: the simple articles the answers, slots and rules name, and the articles of their compositions at any depth (code, designation, unit, VAT, prices);
  - `produits`: each article using the model, with its price table (`grille`), cost formula and settings (`reglages`);
  - **how each article and product sells** (format 4): `modePrix` (empty: its family's), `coefficient` (« 1.35 »), `perte`, `eco` (per filière: an amount in euros, the scale's amount when it used a scale, or a formula), `composants` (article code, quantity « 2.5 », loss, formula, condition, optional, printed) and `baremes` (its other sale barèmes: price for `prixPour`, discount, minimum, period, priority, grid lines with their conditions); families carry their `modePrix` and `coefficient`.
- **« Importer un modèle… »** reads such a file; the imported model then opens.
  - **All or nothing** (one transaction). Every formula is checked; the variables' formulas once everything exists.
  - **Reused by code:** questions (same type and same answer codes), variables (same type), articles, families, sub-product models already there. The import then lists, in a notification, **what differs** between the file and what was reused: an answer's price or formula, external code or quantity, a question's bounds or default; a variable's value or formula; an article's price or way of selling; a sub-product model's steps, slots, rules, text or code template (third audit). The model follows this base.
  - **Created:** the rest. A rule name already used gets « (2) ».
  - **Refused, nothing imported, every difference listed:** the model or a product article already exists; an article of a composition missing from the file and from the base; a question with another type or other answers (« essence : réponse « noyer » absente du fichier ; largeur : type texte ici, nombre dans le fichier »); a variable of another type; a missing unit or VAT rate; a reference missing from the file; an unknown format or a newer version.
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
