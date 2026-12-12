# Due dates (échéances)

This page explains how an invoice's due date is computed from its payment terms (*conditions de paiement*).

There are two implementations:
- **Rust (reference):** [`date_echeance`](../src-tauri/src/parametres/reglements.rs).
- **TypeScript (preview):** [`dateEcheance`](../src/app/core/parametres/echeances.ts), used by the preview in Préférences › Règlements.

Both run the same cases from [`fixtures/echeances/cas.json`](../fixtures/echeances/cas.json).

## Rule

Payment terms have three parts: a number of **days**, an optional **end of month** flag, and an optional **day of the month**. Starting from the invoice date:

1. add the number of days;
2. if "fin de mois" is set, move to the **last day of that month**;
3. otherwise, if a day of the month is set (e.g. "le 10"), move to the **next occurrence of that day**, on or after the date from step 1. If the month is shorter (the 31st in February), use the month's last day.

Examples:

| Terms | Invoice date | Due date |
|---|---|---|
| À réception | 15/01/2026 | 15/01/2026 |
| 30 jours | 15/01/2026 | 14/02/2026 |
| 30 jours fin de mois | 15/01/2026 | 28/02/2026 |
| 45 jours fin de mois | 20/01/2026 | 31/03/2026 |
| 30 jours le 10 | 15/01/2026 | 10/03/2026 |

"X jours fin de mois" is computed as **invoice date + X days, then end of that month**. This is the reading accepted by the DGCCRF. The other reading ("end of month, then + X days") is not used.

## Legal limits between businesses

Art. L441-10 of the French Code de commerce caps payment terms between businesses:
- 60 days from the invoice date, or
- 45 days end of month.

Where anvaya checks these limits:
- in the database (`CHECK` constraints in `conditions_paiement`);
- in Rust validation.

When a day of the month is used, the number of days is limited to 30, so that the total stays around 60 days.

These limits do not apply to sales to private individuals. Their payment terms are set by the contract.
