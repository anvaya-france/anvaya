# anvaya

Desktop business-management app for French craftspeople and small businesses (building trades, workshops, shops, services): clients, quotes (devis), invoices, catalogue, configurable products, stock, accounting. Building-trade legal mentions follow the company's activity; the display name lives in `src-tauri/src/application.rs` (see [docs/activite.md](docs/activite.md)).
It is a modern rebuild of the features of [OpenConcerto](https://www.openconcerto.org), as a [Tauri 2](https://tauri.app) + [Angular](https://angular.dev) application with a local SQLite database.

The user interface is available in French, English (en-GB) and Spanish (es-ES), for French-, English- and Spanish-speaking businesses working in France. Documents (quotes, invoices, reminders, statements, emails, PDFs) are issued in each client's or supplier's own language, whatever the interface language. Law and accounting stay French in every language: VAT, the PCG chart of accounts, the FEC export, Factur-X. French is the source language; how translation works is in [docs/i18n.md](docs/i18n.md). The roadmap is in [plan.md](plan.md).

## Architecture

| Layer | Location | Role |
|---|---|---|
| Frontend | `src/` | Angular 22 (standalone components, signals, zoneless), Tailwind CSS 4 |
| Backend | `src-tauri/src/` | Rust: owns the SQLite database (rusqlite, bundled), validation, transactions, Tauri commands |
| Migrations | `src-tauri/migrations/` | Plain SQL files, applied in order and tracked with `PRAGMA user_version` |
| End-to-end tests | `e2e/` | Drive the real app window through the WebView2 DevTools protocol (Windows) |

The sidebar groups screens by domain (Ventes, Clients, Trésorerie, Achats, Bibliothèque, Comptabilité, Paramètres, Aide), with a « + Nouveau » button to create from anywhere ([docs/menu.md](docs/menu.md)).

Each business entity follows the same pattern:
- Rust: `src-tauri/src/<entite>/{model,validation,repo,commands}.rs`
- TypeScript: a mirror model and service in `src/app/core/<entite>/`
- Screens: pages in `src/app/pages/`

The database lives in `%APPDATA%\com.anvaya.app\anvaya.db`. In debug builds, you can point the app to another folder by setting the `ANVAYA_DATA_DIR` environment variable. The tests use this. An install from before the rename (Carpentrius) is taken over on first launch ([docs/activite.md](docs/activite.md)).

## Development

Prerequisites: Node.js 22+, Rust (stable, MSVC toolchain on Windows), and WebView2 (included with Windows 10/11).

```bash
npm install
npm run tauri dev      # run the desktop app (starts the Angular dev server on :1420)
npm start              # frontend only, in a browser (no database access)
```

## Tests

```bash
npm test               # Angular unit tests (Vitest)
cd src-tauri && cargo test   # Rust unit tests (validation, repositories, migrations…)
npm run e2e            # end-to-end scenarios in the real app, with a temporary database
```

## Anti-fraud compliance (France)

French law requires software that records payments from private customers to keep those records unalterable, secured, kept and archived (article 286-I-3° bis of the Code général des impôts). anvaya meets these requirements from version 1.0.0 (roadmap phase F in [plan.md](plan.md)). Since schema v47, a recorded payment can no longer be modified or deleted: it is corrected or cancelled, with a reason ([docs/reglements.md](docs/reglements.md)). Sales and payments are recorded in a sealed log (hash chain, Ed25519 signatures), with signed tax archives and, optionally (on by default), timestamping of the log by independent third parties: FreeTSA (RFC 3161) and OpenTimestamps (Bitcoin). Details in [docs/conformite.md](docs/conformite.md).

**Version 1.0.0 is the first one covered by the publisher's attestation** (signed by the publisher, built into the official build: Help › Compliance). Versions 0.x are not covered. The attestation does not cover a modified build: whoever changes the compliance functions becomes the publisher of their version.

## License

anvaya is free software, released under the **GNU General Public License, version 3 only** (`GPL-3.0-only`). See [LICENSE](LICENSE).

anvaya is inspired by and partly derived from **OpenConcerto**, © ILM Informatique, also licensed under GPL v3. OpenConcerto served as the functional reference: screens, business rules and document templates.

**Rule for derived files:** any file translated or adapted from OpenConcerto's source or templates must:
- keep OpenConcerto's original copyright header;
- add the line `Modifié pour anvaya` below that header.
