# Document calculation rules

These rules apply to every commercial document: quotes, orders, delivery notes, invoices and credit notes.

There are two implementations:
- **Rust (reference):** [`src-tauri/src/commun/calcul.rs`](../src-tauri/src/commun/calcul.rs). It computes the amounts stored on save.
- **TypeScript (display):** [`src/app/core/calcul/calcul.ts`](../src/app/core/calcul/calcul.ts). It shows totals live while the user types.

Both run the same cases from [`fixtures/calcul/cas.json`](../fixtures/calcul/cas.json) and [`fixtures/calcul/situations.json`](../fixtures/calcul/situations.json), through `cargo test` and `npm test`. Any change to the rules goes in this order:
1. update this page;
2. add a case to the fixtures;
3. update both implementations.

## Units: integers only

Floating-point numbers are never used for money. Every value is an integer in a fixed unit:

| Value | Unit | Example |
|---|---|---|
| Quantity | thousandths (3 decimals) | 2.5 → `2500` |
| Unit price excl. VAT | ten-thousandths of a euro (4 decimals) | €12.3456 → `123456` |
| Percentage (discount, VAT rate) | hundredths of a percent | 5.5 % → `550` |
| Amount | cents | €27.78 → `2778` |

User input is converted with `vers_unites` / `versUnites`:
- `,` and `.` are both accepted as the decimal separator, and spaces are ignored;
- input with too many decimals is rejected.

## Rules

1. **Line total excl. VAT** = quantity × unit price × (100 % − line discount), rounded to the cent.
   - Rounding is to the nearest cent; an exact half-cent is rounded **away from zero**: 0.125 → 0.13, and −0.125 → −0.13.
   - Negative quantities are allowed, for deductions and returns.
2. **Line types:**
   - `article` and `libre` carry an amount.
   - `titre` and `texte` carry none.
   - `sous_total` shows the sum of the lines since the last title or subtotal.
3. **Base per VAT rate** = sum of the excl.-VAT totals of the lines at that rate. Lines are grouped by **rate id and percentage** (see rule 7).
4. **Overall discount**, split across the VAT rates:
   - **Percentage:** each base gets its own discount, rounded to the cent.
   - **Amount:** split pro rata to the bases. The remaining cents go to the largest remainders, so the total discount stays exact. It may not exceed the document's total excl. VAT.
5. **VAT per rate** = (base − discount) × rate, rounded to the cent. VAT is calculated **per rate** on the total, not line by line.
6. **Totals:**
   - excl. VAT = sum of the discounted bases;
   - VAT = sum of the VAT amounts per rate;
   - incl. VAT = excl. VAT + VAT.

7. **VAT grouping and order:**
   - Each line carries the id of its VAT rate as well as the percentage. Two rates with the same percentage stay separate, so "Autoliquidation" and "Exonérée" (both 0 %) each get their own row and their own mention.
   - Under VAT franchise (art. 293 B), lines carry no rate id and a 0 % rate: one "TVA non applicable" row.
   - The summary lists rates from highest to lowest; at equal percentage, by rate id (lines without an id first).
8. **Imposed amounts and deductions:**
   - A line may carry an **imposed amount excl. VAT** (progress invoice, deposit invoice). It replaces quantity × price × (100 % − discount); the line discount is then ignored.
   - A **deduction** line (`deduction`) takes back a deposit invoice on the final invoice. It carries an imposed amount **and** an imposed VAT, both negative, copied from the deposit invoice for that rate.
   - Deductions are never discounted and never counted in subtotals. Per rate: net excl. VAT = base − discount + deduction; VAT = (base − discount) × rate, rounded, + deducted VAT.
   - Copying the deposit's own VAT (rather than recalculating it) guarantees the client pays exactly the quote's total incl. VAT, with no one-cent drift.
9. **Holdback (retenue de garantie) and net to pay:**
   - Holdback = (incl.-VAT total of the works, before deductions) × holdback %, rounded to the cent (half away from zero). Legally at most 5 %; the engine only checks 0–100 %.
   - Net to pay = incl.-VAT total − holdback.
10. **Progress invoices (situations), cumulative:**
    - For each contract line: amount this period = round(contract amount × cumulative %) − amount already invoiced.
    - At 100 % the cumulative total equals the contract amount exactly, whatever the earlier roundings (example in the fixtures: €1,085 at 33.33 %, 66.67 % then 100 % gives 361.63 + 361.74 + 361.63).
    - Amounts split pro rata (fixed-amount discount, fixed deposit) use `repartir_au_prorata`: truncated shares, then the remaining cents to the largest remainders, ties to the first.

11. **Deposit invoices (factures d'acompte):**
    - **Percentage:** one line per VAT rate of the contract; excl.-VAT amount = net excl.-VAT amount of that rate × %, rounded.
    - **Fixed amount incl. VAT:** the amount is split pro rata of each rate's incl.-VAT total (`repartir_au_prorata`). For each share, the excl.-VAT amount is worked back so that excl. VAT + rounded VAT gives exactly that share; if no amount does (rare), the closest is kept and a one-cent gap remains.
    - Deposit lines carry no holdback. The final invoice deducts each deposit's excl.-VAT and VAT amounts as they were invoiced (rule 8). Shared cases: [`fixtures/calcul/acomptes.json`](../fixtures/calcul/acomptes.json).

12. **Lines outside the discount (eco-contribution, step C4b):**
    - A line flagged `hors_remise` (`horsRemise` in TypeScript) ignores its line discount and is left out of the overall discount: each rate's discount is computed on its **discountable base** (the base without those lines). A percentage applies to that base; an amount is split pro rata of the discountable bases and may not exceed their total (« La remise ne peut pas dépasser le total HT du document hors éco-contribution. »).
    - The line still counts in the base, the VAT and the totals of its rate. `total_hors_remise_ht` gives the sum of those lines.
    - Documents show « dont éco-contribution x € HT (y € TTC) »: the excl.-VAT total of the eco-contribution lines, and the same plus the VAT of each rate on it, rounded per rate.

13. **Contract amount discount on invoices (step C4b-2):** an invoice made from a quote or an order whose overall discount is an amount carries a share of it, pro rata of its **discountable** gross excl. VAT (eco-contribution left out) over the contract's discountable gross (`total_brut_ht − eco_contribution_ht`), rounded half away from zero and capped to [0, the invoice's discountable gross]. The invoice that finishes the contract carries what is left. An invoice finishes the contract when nothing priced is left to invoice: eco-contribution lines and 0 € lines (free units) never keep a contract unfinished, so deposits are deducted on the invoice that bills the last priced line.

14. **Eco-contribution on a partial credit note (step C4b-2):** the eco line of a credit note follows what is credited on its anchor line A (A comes from invoice line S_A, the eco line from invoice line S_E):
    - S_E has an imposed amount (progress invoice): 1 × `round(S_E total × total(A) / S_A total)` (0 if S_A total is 0);
    - otherwise: units = A's quantity when A keeps the invoiced unit price and discount (a return) or S_A is a 0 € line, else `round(S_A quantity × total(A) / S_A total)` (a line already partly credited, or a lower price, counts in unit equivalents); quantity = units + free units credited under A, at S_E's unit price;
    - capped: if that exceeds what is left to credit on S_E, the line becomes 1 × what is left.
    - A commercial gesture keeps the eco-contribution by deleting the eco line from the credit note (only possible there). 0 € lines (free units) are capped in quantity (invoiced − already credited). Shared cases: [`fixtures/calcul/eco-avoirs.json`](../fixtures/calcul/eco-avoirs.json).

The TypeScript version never raises an error: it shows totals for whatever is typed. The Rust version validates (discount 0–100 %, discount amount not above the total, deductions negative and complete) before anything is saved.
