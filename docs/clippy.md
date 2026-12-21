# Clippy, the in-app assistant

Clippy answers questions about anvaya and can run a guided demo on the real screens: open a screen, show a menu entry, click something that opens a panel, fill a form, highlight a button. It works in two modes:
- **with a Google Gemini API key** (Préférences › Assistant): Gemini reads the question and a description of the screen, and decides the steps. The key is kept in the Windows credential store, one for all the companies of the data folder (phase 14A: it is the person's key; the key saved per database before is moved there once at startup);
- **without a key** (offline): local answers and guides, computed on the user's computer; nothing leaves it.

Code:
- frontend `src/app/core/clippy/`: `clippy.service.ts` (chat), `observateur.ts` (reads the screen), `simulation.service.ts` (runs demos), `carte.ts` (screen map), `masquer.ts` (privacy), `hors-ligne.ts`, `suggestions.ts`;
- widgets `src/app/shared/clippy/`;
- Rust `src-tauri/src/clippy/`: `gemini.rs` (prompt, call, plan check), `contexte.rs` (counters), `parametres.rs`, `commands.rs`.

## Observe, decide, act

1. **Observe** (`observerEcran`): the open dialog first, then suggestion overlays, the page (`<main>`) and the sidebar. Each interactive element gets a temporary reference `e1`, `e2`… (`data-clippy-ref`), a label, its tag and its **nature** (below). Field contents are never read: only « déjà rempli ».
2. **Decide**: Gemini, or the offline rules, return a plan of steps. The types are `naviguer` (route), `montrer` (show a screen's menu entry), `cliquer`, `saisir`, `choisir`, `surligner`. `continuerApres` asks to observe the next screen and continue (6 rounds at most).
3. **Act** (`ClippySimulationService`): an overlay dims the page, spotlights each target and explains the step. Speed is set in Préférences › Assistant: automatic, fast, or step by step.

The screen map sent to Gemini (« Groupe › Section › Écran → route ») is built from `layout/menu.ts` (`carte.ts`). A screen added to the menu is known to Clippy with nothing else to do.

## What Clippy may do (allow-list)

`natureElement` classifies every element. By default an element is **écriture**: Clippy only highlights it.

| Nature | Elements | Clippy |
|---|---|---|
| navigation | links, menu entries and groups, tabs | may click |
| ouverture | buttons with a popup or disclosure (`aria-haspopup`, `aria-expanded`), known openers (`data-action` « Acompte… », « Envoyer par email »…), labels ending in « … » or starting with Nouveau, Modifier, Aperçu…, and non-submit buttons inside a `<form>` | may click |
| champ | input, select, textarea inside a form or a dialog; search, date and list filters anywhere | may type or choose |
| écriture | everything else: submit buttons, confirm and send buttons, `data-action` that write (Livrer, Avoir partiel, Émettre…; on purchases « Accepter et commander », « Marquer comme envoyée », « Rouvrir », « Réceptionner », « Valider la réception », « Enregistrer la facture », « Créer un avoir », « Joindre », « Mettre à jour le prix d'achat », « Préparer le virement », « Enregistrer le fichier », « Marquer comme exporté », « Enregistrer la facture d'achat », « Envoyer au fournisseur », phases 7A–7E; « Tout recalculer » in accounting, phase 10A; « Enregistrer » an entry or the fast-entry grid and « Supprimer l'écriture », phase 10C; « Lettrer », « Délettrer », « Lettrer par montant », « Valider… », « Créer l'exercice suivant », phase 10D; « Importer un relevé… », « Pointer », « Pointer automatiquement », « Dépointer », « Créer l'écriture », « Créer les écritures connues », deleting a statement, phase 10E; « Exporter… », « Importer », « Annuler l'import », phase 10F; opening another company, « Créer » a company (empty or with the catalogue and settings, 14B), « Retirer… », « Ajouter depuis une sauvegarde… », phase 14A; in the configurator « Publier », « Republier », « Annuler la publication », « Accepter le nouveau prix », « Enregistrer comme cas de test » and deleting a test case, step U2), any unknown button outside a form, fields outside a form (they may save on change) | highlight only |
| repère | grids and sections | highlight only |

The check runs twice. In Rust, `normaliser_plan` turns a click on an écriture element into a highlight and drops steps on unknown references. In the browser, `actionPermise` refuses again and the bubble says why. A crafted text on screen (a client's name) cannot make Clippy save anything.

## What is sent to Google

Only with a key. Préférences › Assistant shows the same list:
- the question as typed, and the last 8 messages;
- the screen structure, masked (`masquer.ts`):
  - a link to a record and the title of a record page become their type (« Fiche client », « Facture »; the account enquiry `/consultation-compte` counts as a record, « Consultation de compte », since phase 10C). The names seen there are then replaced everywhere else on the screen, including button labels read by screen readers (« Actions pour Jean Dupont » → « Actions pour Fiche client »);
  - amounts, emails, phone numbers, IBANs and numbers of 9 digits or more (SIRET, SIREN) become `[montant]`, `[email]`, `[téléphone]`, `[IBAN]`, `[numéro]`;
  - document numbers and dates stay;
- counters (number of clients, quotes…) and whether email, PDP and Drive are set up (`contexte.rs`); since phase 12 also the number of invoices to send to the platform, the number of e-reporting items to send, the next deadline (a date) and whether the VAT regime is chosen; since phase 7D the number of supplier invoices overdue and due within 7 days; since phase 7E the number of received invoices to process; since phase 10D the number of entries older than last month not yet validated and of automatic entries that cannot be made; since phase 10E the number of bank statement operations not yet pointed; since phase 14A the number of companies (never their names);
- never field contents, names or amounts from the base.

With a free key, Google may use the exchanges to improve its services; a key from a project with billing is advised for sensitive data.

## End of a demo

The page stays as it is: nothing is reloaded and the user's own input is never lost.
- « Terminer », « Quitter » or Échap close the overlay on the current page.
- If Clippy typed something:
  - « Garder la saisie » keeps it, and the user saves it themselves;
  - « Effacer la saisie » reloads the page without saving. It is offered only on a page Clippy filled itself, or on a start page that had no input of the user's.
- If Clippy changed page, « Revenir à la page de départ » is offered.
- Leaving a page where the user had started typing goes through the usual « Quitter sans enregistrer ? » guard. If the user stays, the demo stops.
- « Précédent » shows the previous step again without redoing its click or typing.
- If an element's reference changed (screen redrawn, plan replayed with « Rejouer »), the step finds it again by tag and label. If it no longer exists, the bubble says so.

## Offline mode

`repondreHorsLigne`, in this order:
1. **Errors on screen** and a question like « Pourquoi ça bloque ? »: lists the alerts and highlights the fields in error.
2. **« Où se trouve… ? » / « Comment créer… ? »**: `chercherEcran` matches the question against the menu labels. The answer gives the path (« C'est dans **Bibliothèque › Référentiel › Familles d'articles** »), shows the menu entry (`montrer`), then opens the screen. Creations go through « + Nouveau ».
3. **Topic guides** (facture électronique and Super PDP, « Factures à transmettre », e-reporting, email, Drive, acompte, situation, avoir, règlements, relances, relevés, remises, « Commander à un fournisseur », « Réceptionner une commande fournisseur », « Saisir une facture fournisseur », « Traiter les factures reçues », « Payer un fournisseur », « Écritures comptables », « Saisir une écriture comptable », « Grand livre, balance et journaux », « Lettrer les comptes », « Valider les écritures », « Rapprochement bancaire », « Exporter pour le comptable », « Plusieurs sociétés », « Corriger ou annuler un encaissement », « Conformité anti-fraude », which also explains third-party timestamping and how to turn it off; the backup guide also covers FTPS and SFTP servers…), chosen by keywords.
4. Otherwise the closest menu screen, or a short help text.

When Gemini cannot be reached, is too slow (60 s), or is overloaded (429, 5xx, retried once), the Rust error has `champ = "gemini"`. The offline answer is then shown, marked « réponse locale de secours ».

## Models

« Tester la connexion » checks the key and lists the Gemini models it can use (`lister_modeles_clippy`: models with `generateContent`, no image, voice or embedding models). Any `gemini-…` id is accepted, so a new model needs no update.

## Tests

- Rust `src-tauri/src/clippy/tests.rs`: settings and key, prompt content, plan check, retry, error kinds, safety blocks, model list, late counter.
- TypeScript: `observateur.spec.ts` (natures, masking), `masquer.spec.ts`, `carte.spec.ts`, `hors-ligne.spec.ts`, `simulation.service.spec.ts` (end of demo, guard, Précédent, lookup by label, lock, `montrer`), `format-markdown.pipe.spec.ts`.
- e2e `e2e/scenarios/92-clippy.e2e.mjs` talks to a fake Gemini, `e2e/gemini-factice.mjs`, never to Google. `run.mjs` starts it and passes its address in `ANVAYA_CLIPPY_API_URL`, which only debug builds read. In e2e the key vault is in memory.
