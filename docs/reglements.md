# Customer payments (règlements clients)

This page explains how anvaya tracks what clients owe and what they pay (phase 6):
- step 6A: due dates, receipts and their matching, the payment status of invoices;
- step 6B: cheques and deposit slips, rejected payments, refunds, payment receipts;
- step 6D: client statement, account situation, aged balance and debtors, as at any date.

Reminders (6C, [relances.md](relances.md)) build on the same tables.

Code: [`src-tauri/src/reglements/`](../src-tauri/src/reglements/) (Rust) and [`src/app/core/reglements/`](../src/app/core/reglements/) (TypeScript). Tables: migrations [`0024_reglements.sql`](../src-tauri/migrations/0024_reglements.sql), [`0025_remises.sql`](../src-tauri/migrations/0025_remises.sql) and [`0047_encaissements_inalterables.sql`](../src-tauri/migrations/0047_encaissements_inalterables.sql) (recorded payments can no longer change, see « Correcting a payment »).

## Nothing is written on an issued invoice

An issued invoice or credit note cannot change (triggers of migration 0007). So "paid" is never stored on it:

| Table | Holds |
|---|---|
| `echeances_clients` | What is owed: one row per amount and due date |
| `reglements_clients` | What was received (receipts) |
| `affectations` | Which credit settles which debit, for how much, on which date |
| `affectations_tva` | The VAT split of what a receipt settles on an invoice |
| `remises_cheques` | Deposit slips: cheques handed to the bank together (6B) |
| `fichiers_pieces` | Archived PDFs that are not sales documents: deposit slips, payment receipts (6B), reminders and statements later |

Everything else (paid, left to pay, late, client balance) is computed from these tables, through two views: `echeances_restes` (amount left on each due date) and `credits_clients` (credit still free on each receipt and credit note).

## Due dates

When an invoice is issued, in the same transaction, anvaya creates:
- a `net` row: the invoice's **net to pay** (`net_a_payer`) at its due date (`date_echeance`, from the payment terms, see [echeances.md](echeances.md));
- a `retenue` row: the **holdback** (`retenue_garantie`) at its release date (`date_echeance_retenue`, one year after the invoice by default).

Each row keeps the payment method planned by the payment terms (`moyen_prevu`), for direct debit later (phase 15). An invoice whose total is fully covered by deducted deposits has no row: it is paid.

Due rows cannot be changed or deleted (triggers). Migration 0024 created them for every invoice issued before it.

## Matching (`affectations`)

One row links a **credit** to a **debit** for an amount:

| Credit | Debit |
|---|---|
| a receipt (`reglement`) | a due date (`echeance`) |
| an issued credit note (`avoir`) | a refund (`remboursement`, step 6B) |
| a write-off (`ecart`, underpaid) | a write-off (`ecart`, overpaid) |

- Never a write-off on both sides.
- A write-off created while entering a receipt keeps that receipt (`reglement_id`) and goes away with it.
- Left to pay on a due date = its amount − its matchings.
- Free credit of a receipt or credit note = its amount − its matchings. It stays with the client.
- Triggers refuse matching more than a due date, a receipt, a credit note or a refund holds, and matching two different clients.
- `annulee_le` (step 6B) cancels a matching from a date (rejected cheque) without deleting it; `annulation_enregistree_le` says when the cancellation was recorded.
- A matching cancelled **at its own date or before** was never in force: it is a corrected allocation (a new allocation, a payment cancelled for error). It counts at no date, in no report, has no accounting entry and no VAT.
- A matching is never deleted (trigger, migration 0047), nor its VAT split (`affectations_tva`).

**Date of a matching:** the later of the two documents' dates. A deposit received before its invoice is matched at the invoice date.

## Receipts

- Number: sequence `reglement_client` (`RG{AAAA}-{N:5}`, Préférences › Numérotation). A number is never reused: a cancelled receipt keeps its number.
- Date: not in the future, not in a closed fiscal year (`parametres::exercices::verifier_ouvert`, shared with invoice issue).
- Method: from `moyens_paiement`, active.
- Bank: the receiving bank for transfers, cards and direct debits. None for cash (cash box, account 53) and none for a cheque until its deposit slip is validated, which sets it.
- Cheque fields: number (`reference`), drawer, issuing bank, "deposit after" date.
- **Cash above €1,000** is shown as a warning (art. L112-6 and D112-3 of the Code monétaire et financier), never refused.

**Matching on entry.** The form lists the client's open due dates, oldest first. « Répartir automatiquement » fills them in order, each up to its amount left (`repartirSurEcheances`). What is not matched stays as the client's credit.

## Correcting a payment (anti-fraud compliance)

A software that records payments from private customers must keep them unalterable (art. 286-I-3° bis of the CGI, BOI-TVA-DECLA-30-10-30 § 80 to § 120): a recorded payment is never changed nor deleted; a mistake is corrected by an operation in the other direction, with its reason, and the original stays readable. Since migration 0047 this holds for every receipt and refund, whatever the customer.

**What was received never changes**: client, date, method, amount, number, references (cheque number, drawer, issuing bank), the receiving bank (a cheque's bank is set once, by its deposit slip), and the receipt it replaces. Triggers refuse any other change, and any delete, even in SQL.

**What can still change**, with « Enregistrer la répartition » (`repartir_reglement`), while the receipt is not rejected or cancelled and its year is open (also for a deposited cheque):
- its **allocation** to invoices (matchings, write-offs, overpayment): an unchanged part keeps its matching (and so its e-reporting and lettering); a removed part is cancelled at its own date (never in force), the new part is added;
- its remark, the quote or order it is a deposit for, the « deposit after » date of a cheque not yet deposited.

**« Corriger… »** (`corriger_reglement`): the receipt is cancelled (error, with the reason) and replaced, in the same transaction, by a new receipt with a new number that cites it (`remplace_id`, at most one replacement). Both stay in the list; each page links to the other. A correction that changes nothing is refused.

**« Annuler… »** (`annuler_reglement`): for a receipt entered by mistake or twice. It needs a reason (500 characters at most). The receipt gets `nature_rejet = 'erreur'`, `date_rejet` = its own date (so it never counted), `motif_rejet` and `rejet_enregistre_le` (when); its matchings are cancelled at their own date; it leaves a draft deposit slip. It counts nowhere: not on statements, situations, aged balance, debtors, reminders, VAT on receipts; its accounting entry disappears (contra-entry if it was validated); an e-reporting already sent gets a negative payment dated the day of the correction.

Refused: correcting or cancelling a **deposited cheque** (it was handed to the bank: reject it if unpaid; its allocation can still change); a receipt whose credit was partly **refunded** (cancel the refund first); a receipt dated in a closed year.

**Rejection** stays for an unpaid receipt (below), now with a reason.

A quote or order that received a deposit (even cancelled since) can no longer be deleted: the receipt keeps its link.

Every create, allocation change, correction, cancellation and rejection goes to the audit log (`entite = 'reglement'`, `details.action` = `repartir`, `corriger`, `annuler`, `rejeter`, with the reason), shown in the page's history.

## Write-offs (écarts de règlement)

A small difference can close a due date without a credit note, up to the threshold in Préférences › Règlements (« Écart de règlement toléré », default €1.00, table `parametres_reglements`).

| Case | Matching | Account (phase 10) |
|---|---|---|
| Client paid a little less | credit `ecart` → the due date, for the gap; matched + gap must equal what was left | 658 |
| Client paid a little more | the receipt → debit `ecart`, for the excess; the receipt is then fully used | 758 |

The total of the write-offs of one receipt cannot exceed the threshold. Above it, the difference stays owed (or as credit): issue a credit note to drop it.

## Credit notes

When a credit note is issued, its **total incl. VAT** is matched to the open due dates of the invoice it comes from: the net row first, then the holdback. What is left (the invoice was already paid) stays as the client's credit.

« Imputer sur des factures… » on an issued credit note replaces its matchings with any open due dates of the same client (`imputer_avoir`), within the credit still available.

## Deposits received before an invoice

A receipt can be linked to a quote or an order (`document_lie_id`, button « Acompte reçu… »). It stays unmatched until there is an invoice:
- the quote or order shows « Acomptes reçus » and offers « Créer la facture d'acompte » for the amount not yet invoiced: since 2023, a deposit makes VAT due for goods too (art. 269-2 of the CGI), so the deposit invoice is required;
- when any invoice of that contract is issued (the order, or the quote it comes from), its free deposits are matched to it automatically, oldest first.

## Cheques and deposit slips (6B)

A cheque receipt waits to be deposited (account 5112, « chèques à encaisser »). « À remettre après le » (`deposer_apres_le`, OpenConcerto `DATE_MIN_DEPOT`) holds back a post-dated cheque: it cannot go on a slip dated before.

A deposit slip (`remises_cheques`):
1. **Draft:** a bank, a date and cheques (« Chèques à encaisser », or « Remettre en banque » from « Chèques des clients »). It can be changed or deleted; deleting frees its cheques. A cheque is on one slip at most; a rejected cheque goes on none. No number yet, so a deleted draft leaves no gap.
2. **Validated:** number from the sequence `remise_cheques` (`RC{AAAA}-{N:4}`); date not in the future, not before any of its cheques, not in a closed year; each cheque gets the slip's bank; the PDF is rendered (`modeles/bordereau.typ`) and archived in `fichiers_pieces`, then always served as is, and copied to `Documents\anvaya\Remises de chèques\<année>\`. Triggers forbid any change to the slip or its cheques afterwards.

The printed slip: the company, the bank in the envelope window, the account credited (holder, IBAN, BIC), the cheques (received on, client or drawer, issuing bank, number, amount), their number and total, a signature box. A draft prints with a « BROUILLON » watermark.

## Rejected payments (6B)

« Rejeter (impayé) » records a rejection date (not before the receipt, not in the future, open year) and a reason (required). The receipt gets `nature_rejet = 'impaye'`. Its matchings (and write-offs) get `annulee_le` = that date: they are kept, but no longer count, so the invoices it settled are due again. It works after the deposit too (the bank returns the cheque). A rejection is final (trigger); the receipt then changes no more and has no payment receipt. A cheque still on a draft slip leaves it.

## Refunds (6B)

A client's free credit (an issued credit note not used, a receipt not fully matched) can be refunded by cheque, transfer or cash (« Chèques d'avoir à décaisser », or « Rembourser… » on the credit note or in the client's « Compte » tab):
- the refund is a `reglements_clients` row with `sens = 'remboursement'`, numbered from `remboursement_client` (`RB{AAAA}-{N:4}`);
- it is matched to the credits it uses (credit = the receipt or credit note, debit = the refund); the amount must equal the credits chosen, each within its free credit;
- a refund made by mistake is cancelled (« Annuler… » in the row menu, reason required, open year, `annuler_remboursement`): it stays in the list as « Annulé », counts nowhere, its matchings are cancelled at their own date and the credit is free again. It is never deleted.

« Chèques d'avoir » lists the refunds made.

## Payment receipt (6B)

« Reçu de paiement » on a receipt prints a letter (`modeles/lettre.typ`, with a table): what the client paid, when and how, the invoices it settled, the credit left on the account. An issued invoice never changes, so it is never stamped « acquittée »: the receipt does that job. Saving or opening it archives the version in `fichiers_pieces`.

## VAT on receipts

Each matching of a receipt to a due date stores its split by VAT rate (`affectations_tva`):

1. split the amount pro rata of each rate's incl.-VAT total on the invoice (`documents_vente_tva`: net excl. VAT + VAT, deductions included), with `repartir_au_prorata` (no cent lost, largest remainders);
2. split each rate's share into excl. VAT and VAT, pro rata of that rate's net and VAT.

A rate whose incl.-VAT total is negative (a deposit deducted at another rate) gets nothing. Shared cases: [`fixtures/reglements/ventilation.json`](../fixtures/reglements/ventilation.json) (Rust test `ventilation_partagee`).

This feeds the VAT due on receipts for services (CA3, phase 11) and the « Encaissée » status with the amount per rate sent to the e-invoicing platform (phase 12).

## Follow-up of a due date (6C)

A due date can be marked **in dispute** (no reminder), get a **new due date agreed** with the client (`date_report`: lateness, reminders and penalties count from it; the invoice's own due date never changes), and a **comment**. See [relances.md](relances.md).

## Payment status of an invoice

Computed from its due dates (never stored), for issued invoices that are not cancelled:

| State | When |
|---|---|
| `non_payee` | Nothing settled |
| `partielle` | Partly settled |
| `payee` | Nothing left |
| `retenue` | « Payée, retenue à libérer » : only the holdback is left and it is not yet due |

**Late** (« En retard », shown before the state): a due date with something left is past (the agreed date if there is one). Days late are counted from the oldest such due date. A cancelled invoice shows « Annulée » and has no payment status.

## Client balance (encours)

Balance = amount left on the client's due dates (holdbacks included) − free credit (unmatched receipts, unused credit notes). It is shown on the client page (« Solde dû », tab « Compte ») and used for the credit-limit warning on draft invoices (balance + the draft's total incl. VAT above `encours_max`).

## Statements and reports, as at a date (6D)

Each report is computed for a date D, past or future (`reglements/etats.rs`), from data that never changes:
- invoices and credit notes dated D or earlier;
- receipts dated D or earlier, except those rejected on or before D;
- matchings dated D or earlier, except those cancelled on or before D (rejection).

So the statement balance at D always equals the account balance at D (test `releve_et_situation_concordent`). An agreed new due date (`date_report`) counts whatever day it was agreed on: no date is kept for the agreement.

| Report | Content |
|---|---|
| Statement (« Relevé de compte ») | The balance on the day before the period, then each movement with the balance after it, then the balance at the end. Invoice: debit of its due dates (net and holdback). Credit note: credit of its total incl. VAT. Receipt: credit. Rejected payment: debit on the rejection date. Refund: debit. Write-off: credit when it settles a due date, debit when an overpayment is written off, reversed if its receipt is rejected. |
| Situation (« Situation de compte ») | Due dates with something left at D (with days late), then free credits as negative amounts. Totals: « Échu », « À échoir », credits, balance. |
| Aged balance (« Balance âgée ») | Per client, the amount left by days past the due date: not due (due on or after D), 1–30, 31–60, 61–90, over 90 days. Then free credits, and balance = due − credits. Holdbacks included. |
| Debtors (« Débiteurs ») | Clients who owe something at D, most overdue first, then largest balance. Shows: owed, overdue, number of invoices, oldest due date, most days late, average payment time, last receipt, last reminder (level and date), credit limit, phone, dispute and « no reminders » flags. |

Average payment time: over the 12 months before D, the days from the invoice date to each receipt's matching date, weighted by amount (credit notes and write-offs left out).

**PDFs** (`reglements/releves.rs`):
- The statement and the situation are letters (`lettre.typ`), dated today, with the client code as reference. If the client owes something, the IBAN of the default bank is added.
- The aged balance and the debtors list use the generic report template `etat.typ` (landscape, with a total row).
- They are previews: « Enregistrer le PDF… » saves them (command `enregistrer_apercu`), and nothing is archived.

**Statement email.**
- Subject and text come from Préférences › Relances (`objet_releve`, `corps_releve`). Variables: formule, client, entreprise, solde, date, signature.
- The PDF is attached and the send is logged in `envois_email` with `document_type = 'releve'` and `document_id` = the client.
- Once sent, the PDF is archived in `fichiers_pieces` (type `releve`, attached to the client), copied to `Documents\anvaya\Relevés de compte\<année>\`, and traced in the client's history (`envoyer_releve`).

## Accounting (phase 10)

No entry is generated in phase 6. The data above is enough to generate them later:

| Event | Debit | Credit |
|---|---|---|
| Receipt by transfer, card or direct debit | 512 (the receipt's bank) | 411 + client code |
| Receipt by cash | 53 | 411 + client code |
| Receipt by cheque | 5112 | 411 + client code |
| Deposit slip | 512 (the slip's bank) | 5112 |
| Write-off, underpaid | 658 | 411 |
| Write-off, overpaid | 411 | 758 |
| Refund | 411 + client code | 512 (53 for cash) |
| Rejected payment | 411 + client code | 512 (5112 for a cheque not yet deposited) |
| Receipt or refund cancelled for error | no entry (a validated entry gets its contra-entry) | |

## Screens

Menu group « Trésorerie » ([menu.md](menu.md)):

- Trésorerie › « Factures non payées » (`/factures-non-payees`): one row per open due date; tick the rows of one client, then « Encaisser la sélection ».
- Trésorerie › « Encaissements » (`/encaissements`, state column « Enregistré / Rejeté / Annulé », quick filters « En vigueur » by default, « Rejetés », « Annulés », « Tous »); « Enregistrer un règlement » (`/encaissements/nouveau`, also « + Nouveau › Règlement reçu »; `?client=&facture=`, `?client=&echeances=`, `?client=&document=` for a deposit).
- Issued invoice: payment badge, « Déjà réglé / Reste à payer » under the totals, « Enregistrer un règlement », tab « Règlements ».
- Issued credit note: tab « Règlements » (credit, matchings, « Imputer sur des factures… »).
- Client: « Solde dû » card, tab « Compte » (with « Rembourser… » on each credit).
- Trésorerie › « Chèques reçus » (`/cheques`), « Remises de chèques » (`/remises-cheques`; a new slip `/remises-cheques/nouvelle` from « Remettre en banque », the list's « Nouvelle remise » or « + Nouveau › Remise de chèques »), « Remboursements » (`/remboursements`, with « À rembourser » `/remboursements/a-faire`), « Banques ».
- Receipt: « Reçu de paiement », « Corriger… », « Rejeter (impayé)… », « Annuler… » (reason asked in the confirmation), « Enregistrer la répartition »; banners for a cheque on a slip, a rejected or cancelled receipt (with its reason and its replacement), a receipt that corrects another.
- Invoice list: columns Paiement, Réglé, Reste à payer, Retard; quick filters « Non payées », « En retard », « Payées ».
- Trésorerie › « Relevé de compte » (`/releve-client`, `?client=&mode=situation&du=&au=`): client, « Relevé de compte » or « Situation de compte », period, « Aperçu et impression », « Envoyer par email ». Also the « Relevé » button of the client tab « Compte ».
- Trésorerie › « Débiteurs » (`/debiteurs`): date, row actions statement, « Enregistrer un règlement », « Relancer ».
- Comptabilité › États › « Balance âgée » (`/balance-agee`): date, totals per age band; a row opens the client's situation at the same date.

## Checks

- `cargo test reglements` and `cargo test db::` (migration of a database issued before phase 6); `repartir_sans_toucher_a_ce_qui_a_ete_recu`, `corriger_un_reglement_l_annule_et_le_remplace` (triggers, statements, audit), `pdp::tests::paiement_declare_puis_annule_regularise_le_jour_de_la_correction`.
- `npm test` (`reglements.logique.spec.ts`).
- e2e scenarios `76-reglements` (6A and 6B) and `79-releves-balance` (6D).
