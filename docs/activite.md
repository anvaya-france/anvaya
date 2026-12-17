# Activity, trades, display name and starter catalogues (steps G2, G3)

The app serves any craft or small business: building trades, workshops and shops, services. Four things follow from that:
- the company's **activity** decides the building-trade mentions and the wording;
- a building firm picks its **trades** (step G3), which suggest the APE code, the starter catalogues and the waste text, and its **qualifications** print on quotes and invoices;
- the **display name** lives in one place;
- a new database starts **empty**, and the setup assistant offers starter catalogues.

## Company activity

`societe.activite` (migration `0019_activite.sql`, schema v19): `travaux`, `fabrication_vente` or `services`.
- It is set in the setup assistant (step 1) and in Paramètres › Société (« Activité »).
- **Existing databases are « travaux »**, so nothing changes for them.
- Code:
  - Rust: `Societe::travaux()` (`parametres/societe.rs`), `ventes::mentions::{titre_situation, libelle_lieu}`;
  - front: `core/parametres/activite.ts` (`vocabulaire`), `ParametresService.activite` / `vocabulaire`.

| | Travaux du bâtiment | Fabrication et vente | Prestations de services |
|---|---|---|---|
| Start date, duration | « Date de début des travaux » mention; warning when missing | no field, no mention | same |
| Site address | « Lieu d'exécution des travaux »; warning when missing | « Lieu de livraison », if set | « Lieu d'intervention », if set |
| Waste management | mention; warning when missing; default text on new quotes | no field, no mention | same |
| Insurance mention | « Assurance professionnelle (garantie décennale) » | « Assurance professionnelle » | same |
| Reduced-VAT housing certification (10 %, 5,5 %) | on quotes and invoices | none | none |
| Retention (retenue de garantie) | proposed on new quotes when enabled | not proposed, setting hidden | same |
| Progress invoice title | « Situation de travaux n° » | « Facture d'avancement n° » | same |
| Missing company mentions | insurance (décennale) required | insurance optional | same |
| Editor section / address | « Client et chantier », « Lieu des travaux » (intervention trade: « Client et intervention », « Lieu d'intervention ») | « Client et livraison », « Adresse de livraison » | « Client et intervention », « Adresse d'intervention » |
| Client address type | « Livraison / chantier » (intervention trade: « Chantier / intervention ») | « Livraison » | « Intervention » |

- **Values already saved stay visible.** A start date, waste text or retention already on a document still shows in the editor.
- **What doesn't change:** the document columns (`adresse_chantier_id`, `date_debut_travaux`…) and the frozen mentions of finalized quotes and issued invoices.

## Building trades (step G3)

Migration `0022_metiers.sql` (schema v22): `societe.metier` (NULL = not chosen), `societe.autres_metiers` (JSON array), table `societe_qualifications`. Existing databases have no trade and no qualification.

- **One list,** `parametres/metiers.rs` (`METIERS`), served to the screens by `lister_metiers`; no TypeScript copy.
- **Main trade and other trades** (user decision, 2026-12-12), in the setup assistant (step 1) and Paramètres › Société, under « Activité ». They only exist for « Travaux du bâtiment »: saving another activity clears them. The main trade is not repeated in the others; unknown codes are refused.
- **What a trade brings:**
  - the **APE code**, filled when the field is empty or still holds the previous trade's suggestion (« Suggéré d'après votre métier, modifiable »);
  - the **starter catalogues** checked in the assistant's step 4 (main trade, then the others);
  - a **waste-management text**: the assistant copies the main trade's text into Préférences › Documents when that text is empty; Préférences › Documents offers « Texte type de mon métier ». The texts are drafts to complete with the collection point;
  - **intervention wording** on screen for call-out trades. The printed legal mention stays « Lieu d'exécution des travaux ».

| Code | Trade | Suggested APE | Starter catalogue | Wording |
|---|---|---|---|---|
| `maconnerie` | Maçonnerie, gros œuvre | 43.99C | Maçonnerie | chantier |
| `charpente` | Charpente | 43.91A | - | chantier |
| `couverture` | Couverture, zinguerie | 43.91B | - | chantier |
| `etancheite` | Étanchéité | 43.99A | - | chantier |
| `menuiserie` | Menuiserie, agencement | 43.32A | Menuiserie | chantier |
| `serrurerie` | Serrurerie, métallerie | 43.32B | - | chantier |
| `electricite` | Électricité | 43.21A | Électricité | intervention |
| `plomberie` | Plomberie, sanitaire | 43.22A | Plomberie | intervention |
| `chauffage` | Chauffage, climatisation, ventilation | 43.22B | Chauffage | intervention |
| `platrerie` | Plâtrerie, isolation | 43.31Z | Plâtrerie-peinture | chantier |
| `carrelage` | Carrelage, revêtements de sols | 43.33Z | - | chantier |
| `peinture` | Peinture, vitrerie | 43.34Z | Plâtrerie-peinture | chantier |
| `facade` | Façade, ravalement | 43.99D | - | chantier |
| `terrassement` | Terrassement, VRD | 43.12A | - | chantier |
| `paysagisme` | Paysagisme, aménagements extérieurs | 81.30Z | - | chantier |
| `multi_services` | Tous corps d'état, multi-services | - | - | intervention |

- **Code:**
  - Rust: `parametres/metiers.rs`, `Societe.{metier, autres_metiers}`, `EtatConfiguration.{metier, intervention}`, `assistant::terminer` (waste text);
  - front: `core/catalogue/departs.ts` (`departsProposes`), `vocabulaire(activite, intervention)`, `ParametresService.{metier, metiers, chargerMetiers}`, `sections-societe.ts`.

### Qualifications

- **Any activity,** in Paramètres › Société › « Assurance, médiation et qualifications » and the assistant's step 2: name (suggestions RGE Qualibat, Qualifelec, QualiPAC, QualiSol, QualiPV, Qualibois, Qualigaz, Eco Artisan, Handibat), number, domain, valid until. The name is required; the date is ISO. Kept in their order.
- **Printed** in the footer of quotes and invoices, after the insurance (`ventes/mentions.rs`, code `qualifications`): « Qualifications : RGE Qualibat n° 12345 (isolation, valable jusqu'au 31/12/2027) ; Handibat. » Not on credit notes. Orders have no legal mentions, so none there.
- **Expired at the document date:** left out, with a warning « Qualification « … » échue le … : elle n'est pas imprimée. »
- Frozen with the other mentions when a quote is finalised or an invoice issued.

## Display name

- **The name is « anvaya »,** all lowercase (user decision, 2026-12-12). It is also the installer and Start-menu name (`productName`).
- **Single source:** `src-tauri/src/application.rs` (`NOM`, `SLOGAN`) and `src/app/core/application.ts` (`NOM_APPLICATION`, `SLOGAN`).
  - Used by: sidebar, page titles, À propos, assistant, backup file filter, PDF creator, email test, backup and shared-model messages.
- **Guard test** `application::tests::nom_affiche_au_meme_endroit`: the `tauri.conf.json` window title and `productName`, `src/index.html` and `application.ts` must carry the same name.
- **To rename the display:** change `NOM`, then follow the test.
- **Identifiers** are also « anvaya » (user decision, 2026-12-12) but don't follow `NOM`: changing them would lose data.
  - `com.anvaya.app` (data folder, `tauri.conf.json`, checked by the guard test);
  - `anvaya.db`;
  - `anvaya.` storage keys;
  - the keyring service « anvaya » (saved SMTP password);
  - the configurator file format `anvaya-configurateur`;
  - the crate and binary names (`anvaya`, `anvaya_lib`), `ANVAYA_DATA_DIR`.
- **PDF folder:** `Documents\anvaya` (`lib.rs`, `dossier_documents`).
- **Old name (Carpentrius), taken over on first launch** (`ancien_nom.rs`, the only code that still names it):
  - `%APPDATA%\com.carpentrius.app` is moved to `com.anvaya.app` (merged without overwriting if that folder already exists); the WAL is checkpointed, then `carpentrius.db` becomes `anvaya.db`. If it fails (old window still open), the app stops instead of starting empty.
  - `Documents\Carpentrius` is renamed `Documents\anvaya` if that one doesn't exist yet; if the rename fails, the old folder is used for that launch.
  - Configurator files exported as `carpentrius-configurateur` still import.
  - Not taken over: the saved SMTP password (its key depends on the database path): type it again once in Paramètres › Email. The WebView2 cache `%LOCALAPPDATA%\com.carpentrius.app` and the « Carpentrius » entry in the Windows Credential Manager can be deleted by hand.

## Starter catalogues

- **A new database starts empty.** The setup assistant's step 4, « Catalogues de départ », offers checkboxes:
  - **Menuiserie:** `donnees/catalogue-exemple.json` + the configurable window;
  - **building trades (step G3), articles only:** Électricité, Plomberie-sanitaire, Chauffage-climatisation, Maçonnerie-gros œuvre, Plâtrerie-peinture (`donnees/catalogue-<métier>.json`: one root family, 26–29 articles with a labour rate and 3–4 composed items, DEEE / PMCB eco lines where they apply, indicative prices);
  - **Informatique:** the « PC assemblé » sample (components with properties + configurable PC);
  - **Cycles:** the « Vélo sur mesure » sample.
- **Default choice:** Travaux → the main and other trades' catalogues (no trade chosen: Menuiserie); other activities → none. Nothing checked = empty catalogue. Installed one after another after « Terminer »; if one fails, the company is still saved and the others are installed.
- **« Passer pour l'instant »** installs nothing.
- **Bibliothèque:** the empty state offers every starter, and « Catalogue de départ » in the header adds one next to existing articles. Either way, a confirmation dialog (title, contents, « prix indicatifs ») comes first: nothing is saved until the user confirms.
- **Side by side, any order:** a starter is refused only when one of its family or article codes, or the name of one of its root families, already exists (« Le catalogue « … » est déjà installé, ou ses codes sont déjà pris : … »). Properties, eco-contribution lines and units are reused by code. Code prefixes: `ELEC-`, `PLB-`, `CVC-`, `MAC-`, `PP-`.
- **VAT in the building starters:** supplies at 20 %; labour and composed items at 10 % (renovation of homes over two years old), their description says to switch to 20 % otherwise; 5,5 % only for the heat pump and the insulated lining (energy renovation).
- **Code:** `catalogue/depart.rs` (`Depart`, command `installer_catalogue_depart`), `catalogue/exemple.rs` (`installer_donnees`); front `core/catalogue/departs.ts`.
- **e2e:** `run.mjs` installs Menuiserie when it skips the assistant; scenario 05 picks Menuiserie + Plomberie as trades, then unchecks Plomberie so the later scenarios start from Menuiserie alone; scenario 88 adds Plâtrerie-peinture from the Bibliothèque.
