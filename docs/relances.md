# Reminders (relances)

This page explains how anvaya reminds clients of overdue invoices (phase 6C). It builds on the due dates and payments of [reglements.md](reglements.md).

Code: [`src-tauri/src/relances/`](../src-tauri/src/relances/) (Rust) and [`src/app/core/relances/`](../src/app/core/relances/) (TypeScript). Tables: migration [`0026_relances.sql`](../src-tauri/migrations/0026_relances.sql).

## Three levels

Préférences › Relances sets three levels:

| Level | Default name | Proposed after | Channel | Penalties and €40 fee | Registered letter |
|---|---|---|---|---|---|
| 1 | Rappel de paiement | 7 days late | Email | No | No |
| 2 | Relance | 21 days late | Email | Yes | No |
| 3 | Mise en demeure | 35 days late | Letter | Yes | Yes |

Each level has a letter (subject and text) and an email (subject and text). The texts are checked at save: only known variables (`relances::parametres::VARIABLES`). A level's delay cannot be shorter than the previous one's.

General settings:
- **penalty rate** (default 8.25 % a year: 3 × the legal interest rate for professional creditors, second half of 2026; to be updated each half-year);
- **€40 fee** per invoice on or off;
- **time given** to the client (the deadline is the reminder date + this, default 8 days);
- **minimum** amount owed to be reminded (default 0);
- **interval** between two reminders of the same client (default 10 days);
- the email of the client statement (step 6D, [reglements.md](reglements.md#statements-and-reports-as-at-a-date-6d)).

## Which reminders are proposed

« Relances à faire » (`propositions::a_faire`), for the current day:
1. For each client, its **overdue** due dates: something left to pay and the due date passed. The due date is the date agreed with the client if there is one (`date_report`), otherwise the invoice's.
2. Left out: due dates **in dispute** (`litige`), clients whose reminders are **suspended**.
3. For each due date, the **next level** is the highest level of the reminders that already included it, + 1. It is due when the days late reach that level's delay. A due date already at level 3 has no next level.
4. The client is proposed if at least one due date is due, its **last reminder** is at least the interval old, and what it owes reaches the minimum. The proposal is at the **highest** due level and covers **all** its overdue due dates (not in dispute).
5. A client whose due dates were all at level 3 is no longer proposed (it is in the hands of collection).

« Relancer » on a client page (`propositions::pour_client`) builds the proposal on demand, even when no delay is reached. The level can be changed in the list; amounts and texts follow it.

The channel proposed is the level's. Email needs an address (main contact, then first contact, then the client's email); without one, the letter is proposed with a warning. A phone call can also be chosen, with a note.

## Penalties and fee

Only for **business clients** (not `particulier`), only at levels that ask for them (levels 2 and 3 by default):
- **Penalties** (art. L441-10 of the Code de commerce), per due date (`penalites::interets`): Σ over each period of (amount left × days) × annual rate / (10 000 × 365), from the day after the due date to the reminder date. The amount left drops on the date of each payment or credit-note matching (cancelled matchings do not count: a rejected cheque was never a payment). Rounded to the nearest cent, half up. Shared cases: [`fixtures/relances/penalites.json`](../fixtures/relances/penalites.json).
- **Fixed fee** of €40 per invoice (art. D441-5), if enabled.

Total claimed = amount left + penalties + fees. They are claimed in the letter, not invoiced.

## Variables

| Variable | Value |
|---|---|
| `{formule}` | « Monsieur, », « Madame, » (individual with a civility), else « Madame, Monsieur, » in a letter; « Bonjour Madame Roux, » in an email |
| `{client}`, `{code_client}`, `{entreprise}` | Names and code |
| `{tableau}` | Letter: the table of overdue invoices, at this place (on its own paragraph). Email: the list of invoices |
| `{liste_factures}` | One line per invoice: number, date, due date, amount left |
| `{nombre_factures}`, `{montant_du}`, `{plus_ancienne_echeance}`, `{jours_retard}` | Counts and amounts |
| `{penalites}`, `{taux_penalites}`, `{indemnite}`, `{total_reclame}` | Penalties and total |
| `{paragraphe_penalites}` | A sentence about the penalties and the fee, with the legal references; empty when there are none (the paragraph then disappears) |
| `{date_limite}` | Deadline |
| `{iban}`, `{telephone}`, `{email}`, `{signature}` | Company details, email signature |

## Making the reminders

« Faire les relances » (`generer_relances`), one reminder per client, each on its own (one refused does not stop the others):
1. **Number** from the sequence `relance` (`R{AAAA}-{N:4}`).
2. Texts, amounts and due dates are **frozen**:
   - `relances`: level, channel, recipient, subject and text, amount owed, penalties, fees, rate, deadline, letter data;
   - `relances_lignes`: each due date reminded, with what was left, days late, penalties and fee.
   - Triggers forbid changing or deleting them; only an email's send status changes.
3. **Letter** (also for an email): rendered with `modeles/lettre.typ`. It has the company and the client in the envelope window, « Lettre recommandée avec accusé de réception » at level 3, our reference, the subject, the text, the table of invoices with the totals (left, penalties, fee, total claimed) and the rest of the text. It is archived in `fichiers_pieces` and copied to `Documents\anvaya\Relances\<année>\`.
4. **Email**: sent after the reminder is saved, outside the database lock. It contains the frozen text, the letter PDF and the invoices' PDFs (the frozen originals) when the level asks for them, and is logged in `envois_email` (`document_type = 'relance'`). A failed email stays « à envoyer » and can be sent again.
5. **Phone call**: the note is the text; no letter. It counts as a level, like the others.

The letters made can be printed together (`imprimer_relances`, `modeles/lettres.typ`: one letter per page, no page numbers).

## Follow-up

- On an invoice, tab « Règlements », « Suivi… » on a due date: **dispute** (no more reminders), **agreed new due date** (lateness and penalties count from it; the invoice never changes), **comment**. Traced in the audit log (`entite = 'echeance'`).
- On a client, tab « Compte »: « Ne pas relancer ce client » with a reason; « Relancer »; its reminders.
- The unpaid invoices list shows the last reminder level, disputes and agreed dates.

## Tests

- `cargo test relances` (proposals, delays, interval, dispute, agreed date, suspension, levels, collection; penalties fixtures; letters and printing together; email with the letter and two invoices through a local SMTP server).
- e2e scenario `77-relances`. Every invoice of the test run is issued the same day, so the scenario moves the server's date forward one day with the debug-only test clock (`definir_date_du_jour_de_test`, only with `ANVAYA_DATA_DIR`) and sets the delays to 0; it puts both back at the end.
