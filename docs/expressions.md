# Expression language (catalogue formulas and conditions)

Catalogue v2, step C2. The language is specified in the header of the merged schema `openbd_fusion.dbml`; this page records how anvaya implements it.

**Where it is used:**
- grid formulas and grid conditions (C3);
- component quantities and `inclure_si` (C3);
- price rules (C3);
- eco-contribution amounts (C4);
- variables, question conditions and configuration rules (C6–C7);
- quote validation rules (C7b), the only place where `ligne.…` and `document.…` exist;
- « Ajuster le prix » configuration rules (U3), the only place where `montant.…` exists.

**Code:**
- Rust module [`src-tauri/src/expression/`](../src-tauri/src/expression/);
- shared cases in [`fixtures/expressions/cas.json`](../fixtures/expressions/cas.json);
- form field `app-champ-expression`;
- user guide and live try in **Aide › Formules de calcul**.

A formula is **stored as text** and parsed each time it is used. The parsed tree is never stored.

## Pipeline

1. `Expression::analyser(texte)`: syntax.
   - at most 2,000 characters and 50 nesting levels;
   - the tree is at most 200 levels deep (`CHAINE_MAX`, comparisons not counted): a chain `1+1+…` or `a OR b OR …` of more than 200 links is refused, operators spread over several groups or arguments are not (the limit is the depth, not the number of operators);
   - errors carry the faulty part as character positions.
2. `verifier(&expression, usage, &dictionnaire)`: references and types, **at save time**.
   - It returns the result type.
   - `Usage` says what the field expects:
     - `formule_grille` (a number; `prix_base` allowed);
     - `nombre`;
     - `condition`;
     - `valeur` (any type);
     - `operande` (a single reference).
3. `expression.evaluer(&contexte)`, or the helpers:
   - `condition()`: empty counts as false;
   - `nombre()`: empty is an error, « Valeur manquante ».

**Commands:**
- `verifier_expression(texte, usage, modeleId?, ouvert?)`:
  - an empty text is valid (optional field);
  - `ouvert` accepts every well-formed code (used to try formulas).
- `essayer_expression(texte, usage, valeurs)`: evaluates with typed test values:
  - empty → empty;
  - oui/non;
  - a number (comma or point);
  - `a; b` → list;
  - anything else → text;
  - `parent.x` → the parent product.

## Units

Formulas use **everyday units**. `expression::unites` converts at the edges.

| Value | Stored | In a formula |
|---|---|---|
| quantity, coefficient | thousandths (2500, 1350) | 2.5, 1.35 |
| unit price | 1/10 000 € (125000) | 12.5 (€ excl. VAT) |
| percentage | hundredths of % (1000) | 10 (= 10 %) |
| measure (question answer, property) | real | as entered (mm) |

**Back to storage:**
- Results are rounded to the nearest unit, halves away from zero.
- A price is rounded to 1/10 000 €, not to the cent as the DBML note says. Sub-cent unit prices must survive (user decision: 1/10 000 € everywhere).
- A number too large for storage is refused (`None`).

**Arithmetic is exact decimal** (`rust_decimal`):
- `0.1 + 0.2 = 0.3`;
- `/` is decimal division;
- division by zero is an error.

## Syntax

| Element | Written |
|---|---|
| Numbers | `12`, `1.5`. **The decimal separator is a point**, because the comma separates function arguments. `1,5` between digits is refused everywhere with a hint, even inside a function: there `round(x * 1,5)` would silently mean 5 decimals. |
| Text | `'ob'`; a quote is doubled: `'l''atelier'`. Double quotes are refused with a hint. |
| Constants | `true`, `false`, `null` |
| Keywords and function names | Case-insensitive |
| Codes | Lowercase letters, digits and `_`, starting with a letter or `_`. Never a reserved word: `article parent reponse client quantite prix_base ligne document montant if count sum min max label least greatest floor ceil round and or not in is_null coalesce est_standard standard_dessous standard_dessus true false null`. An answer code generated from a label that is a reserved word gets the prefix `r_`. Helper: `expression::refus_code`. Property codes also cannot be `code`, `designation`, `famille`, `familles` or `nature`, which are article attributes (enforced since C4a, `proprietes::refus`). |

**Operators, lowest priority first:**
1. `OR`
2. `AND`
3. `NOT`
4. comparisons and IN:
   - `=`, `<>`, `<`, `<=`, `>`, `>=`;
   - `x IN (a, b)`, `x NOT IN (…)`, `'code' IN multiple_question`.
5. `+`, `-`
6. `*`, `/`
7. unary `-`

**Comparisons cannot be chained:** write `a < b AND b < c`.

**Operator hints:** `==`, `!=`, `&` and `|` are refused with the right operator.

### References

| Written | Meaning |
|---|---|
| `largeur` | Answer to a question, or variable, of the current product |
| `article.code`, `article.designation`, `article.<property>` | The product's article. Since C4a a property gives its stored value: number, yes/no, text, ISO date (as text), or the code of a list value (`article.essence = 'chene'`); a missing value is empty |
| `article.famille`, `article.nature` | Code of the article's family; its nature (fourniture, produit…) |
| `article.familles` | List: the article's family and every parent family. `'QUINCAILLERIE' IN article.familles` covers sub-families; in a grid condition, « égal » means « contains » |
| `question.<property>` | Property of the article chosen by a single-choice answer (`poignee.couleur`) |
| `reponse.<property>` · `reponse.code` · `reponse.designation` | The answer being examined: a property of its article (`reponse.socket = processeur.socket`). Only in a question's « Réponses proposées si » and an answer's « disponible si » (step G1); refused elsewhere |
| `parent.<code>` | Answer of the parent product (from a sub-product) |
| `slot[n].<code>` | Answer of the n-th sub-product, counted from 1 |
| `client.code`, `client.tarif` | Client code and the name of the document's price list |
| `quantite` | Ordered quantity, in units |
| `prix_base` | Grid line price in euros (`formule_grille` only) |
| `ligne.prix_unitaire`, `ligne.remise`, `ligne.total_ht`, `ligne.taux_marque`, `ligne.taux_marge` | A quote line: unit price excl. VAT before discount (€), discount (%), total excl. VAT (€), markup rate (margin ÷ net selling price) and margin rate (margin ÷ cost), in %; rates are empty without a cost. Quote validation rules only (step C7b) |
| `document.total_ht`, `document.remise`, `document.taux_marque`, `document.taux_marge` | The quote: total excl. VAT (€), global discount (%, an amount as its share of the gross total), markup and margin rates (lines with a cost). Quote validation rules only |

| `montant.base`, `montant.total`, `montant.<question>` | In euros excl. VAT, for one unit: the base price, the configured price before this rule (base, answers, sub-products and the « Ajuster le prix » rules before it), the surcharge of a choice question's answers (0 if none). Only in the value and condition of an « Ajuster le prix » rule (step U3) |

`ligne`, `document` and `montant` are reserved words (no question, variable or sub-product can use them as a code).

### Functions

| Function | Result |
|---|---|
| `if(c, a, b)` | `a` if `c` is true, else `b`; both of the same type |
| `coalesce(x, y…)` | First value that is not empty |
| `is_null(x)` | True if `x` is empty |
| `least(a, b…)`, `greatest(a, b…)` | Smallest / largest; empty if one is empty |
| `floor(x)`, `ceil(x)` | Integer below / above |
| `round(x)`, `round(x, n)` | Rounded to `n` decimals (0–10), halves away from zero |
| `label(question)` | Label of the chosen answer(s) |
| `count(slot)`, `count(slot, condition)` | Number of sub-products, or those meeting the condition |
| `count(multiple_question)` | Number of answers chosen |
| `sum`, `min`, `max(slot, expression)` | Over the sub-products; empty values ignored; none → `sum` 0, `min`/`max` empty |
| `est_standard(q)` | True if the number question `q` has one of its standard values (step U3). An empty answer, or a question without standard values, counts as standard |
| `standard_dessous(q)`, `standard_dessus(q)` | The nearest standard value at or below / at or above the answer; empty without one. The argument is a plain number question of the product |

**Hints for unknown functions:**
- French names point to the real one: `arrondi` → `round`, `si` → `if`, `somme` → `sum`…
- So do typos within 2 letters.
- `min(a, b)` on two numbers points to `least`.

## Types and checks at save time

**Types:**
- number;
- text;
- yes/no;
- date (ISO text, compared as text);
- list (the codes of a multiple-choice answer).

**The dictionary** (`Dictionnaire::du_catalogue(conn, catalogue, modele)`) holds:
- the catalogue's questions (type, answer codes);
- its variables;
- its properties;
- the model's sub-products.

| Check | Message (French) |
|---|---|
| Unknown code | « Code inconnu », with « Vouliez-vous dire … ? » within 2 letters; a code typed with capitals gets « Les codes s'écrivent en minuscules ». A code missing **from the product** is only empty at run time; a code unknown **to the catalogue** is refused at save. |
| Unknown answer | A text compared to a single- or multiple-choice question (`=`, `<>`, `IN`) must be one of its answer codes. The message lists them. |
| Multiple choice with `=` | « se teste avec IN » |
| Wrong types | Calculation on text; comparing a number with text; `<` on yes/no; branches of `if` of different types |
| Wrong use of a built-in | `prix_base` outside a grid formula; `article`, `client`, `parent` without a point; a sub-product without `count(…)` or `[n]`; `label` on a non-choice question; `count` / `sum` / `min` / `max` on something that is not a sub-product |
| Result type | Must match the field's `Usage` |

## Empty values (NULL)

**Rules from the DBML:**
- A question with no answer, hidden or no longer available is empty: it is not invoiced and not put in the bill of materials.
- `=` and `<>` accept empty values:
  - empty = empty is true;
  - empty = a value is false;
  - `NULL <> 'A'` is true.
- `<`, `<=`, `>` and `>=` with an empty value are false.
- A calculation with an empty value gives empty.
- An empty condition is false.
- An empty price or quantity is an error for the caller.

**Completed for anvaya:**
- In `AND` / `OR` / `NOT` / `if`, empty counts as false. So `NOT largeur > 1000` is true when `largeur` is empty.
- `x IN (…)` with `x` empty is false.
- `least` / `greatest` / `round` / `floor` / `ceil` of an empty value give empty.

## Text templates (step C6)

Line texts of configured products (`modeles_configuration.texte_devis`) and the messages of `bloquer` / `avertir` rules are **templates**:
- each `{expression}` is replaced by its value;
- `{{` and `}}` write a brace.

**Values are written the French way:**
- numbers with a decimal comma, a narrow space between thousands from 10 000 (`1200`, `12 500`, `2,5`);
- yes/no as « oui » / « non »;
- a list joined with commas.

An empty value disappears, and the spaces around it are collapsed: `« Fenêtre bois {label(essence)} {largeur} × {hauteur} mm »` → « Fenêtre bois Chêne 1200 × 1450 mm ». A part that cannot be evaluated is reported with its formula (« {1 +} : … »). Code: `configurateur::texte::rendre`.

**Configured products** (`docs/configurateur.md`) read the product's answers and variables everywhere:
- in their own formulas;
- in grid conditions and grid formulas (`largeur`, `hauteur`, `essence`…);
- in `calcul_prix` price rules (`essence = 'meleze'`).

Sub-product references (`slot[n].x`, `count(slot)`) are read in the configurator itself, not in price grids.

## Choices

- **Text comparisons ignore case.** Unicode lower case, so `'Chêne' = 'chêne'`.
- **Yes/no answers are booleans.** `pose = 1` and `pose = 0` are accepted (DBML « booleen : 0 / 1 »), and so is 0/1 as a condition.
- **Positions are counted in characters (code points),** in Rust and in TypeScript (`Array.from`).

## Tests

- `fixtures/expressions/cas.json`: about 150 cases.
  - Evaluation: priorities, exact decimals, rounding, conditions, text, every empty-value rule, lists, sub-products, parent, properties, labels.
  - Every error message, with its position.
  - A shared dictionary for the catalogue checks.
  - It is generated with positions computed and read by `src-tauri/src/expression/tests.rs`.
- Rust tests also cover:
  - unit conversions and rounding;
  - a dictionary built from a database;
  - the try command, including `parent.x`;
  - code naming rules.
- Front: `expression.model.spec.ts` (underlined part, French number format).
- e2e `75-formules`: the Aide page.
