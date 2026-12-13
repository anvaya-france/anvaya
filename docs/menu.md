# Sidebar menu

The sidebar groups screens by business domain. It is anvaya's own structure: it covers OpenConcerto's screens, but not its menu tree (Saisie, Gestion, Structure…), which mixed domains and duplicated the « Nouveau » buttons of the lists.

Code: [`src/app/layout/menu.ts`](../src/app/layout/menu.ts) (`MENU`, `CREATIONS`) and the sidebar component [`src/app/layout/sidebar.component.*`](../src/app/layout/). Unit tests: `menu.spec.ts`; end-to-end: `e2e/scenarios/10-menu.e2e.mjs`.

## Layout

From top to bottom:
1. **« + Nouveau »**: creates from any screen. Devis, Commande, Bon de livraison, Facture, Avoir; Trésorerie: Règlement reçu, Remise de chèques; Fiches: Client, Fournisseur, Article.
2. **Mon Tableau**.
3. The domain groups (below), then **Paramètres** and **Aide** at the bottom.

The filter field (« Filtrer le menu… ») searches group, section and entry labels, ignoring accents and case. It does not search « + Nouveau ».

| Group | Section | Entries (route) |
|---|---|---|
| **Ventes** | | Devis (`/devis`), Commandes (`/commandes`), Bons de livraison (`/bons-livraison`), Factures (`/factures`), Avoirs (`/avoirs`) |
| | Suivi | Éléments à livrer (`/elements-a-livrer`), Échéancier de facturation (`/echeancier-commandes`), Factures prévisionnelles (`/factures-previsionnelles`) |
| **Clients** | | Clients (`/clients`), Contacts (`/contacts`) |
| **Trésorerie** | Clients | Factures non payées (`/factures-non-payees`), Encaissements (`/encaissements`), Relances à faire (`/relances/a-faire`), Relances envoyées (`/relances`), Débiteurs (`/debiteurs`), Relevé de compte (`/releve-client`) |
| | Banque | Chèques reçus (`/cheques`), Remises de chèques (`/remises-cheques`), Remboursements (`/remboursements`), Banques (`/structure/banques`) |
| **Achats** | Fournisseurs | Fournisseurs (`/fournisseurs`), Contacts fournisseurs (`/contacts-fournisseurs`) |
| **Bibliothèque** | | Articles (`/bibliotheque`), Tarifs et promotions (`/tarifs-promotions`), Catalogues fournisseurs (`/catalogues-fournisseurs`) |
| | Configurateur | Produits configurables (`/configurateur`), Questions (`/structure/questions`), Variables (`/structure/variables`) |
| | Référentiel | Familles d'articles, Propriétés des articles, Unités de vente, Listes de tarifs, Règles de prix et de devis, Barème éco-contribution (`/structure/...`) |
| **Comptabilité** | États | Balance âgée (`/balance-agee`) |
| | Paramétrage | Plan comptable, Journaux, Catégories comptables (`/structure/...`) |
| **Paramètres** | | Préférences (`/parametres`), Modèles d'email, Commerciaux (`/structure/...`), Sauvegarde (`/sauvegarde`) |
| **Aide** | | Formules de calcul, Support, Informations |
| **En test** | | Grille de lignes (development builds only) |

Some screens have no menu entry because a button on another screen opens them: a new cheque slip (`/remises-cheques/nouvelle`, from « Remettre en banque », the slips list or « + Nouveau »), the credits to refund (`/remboursements/a-faire`, link « À rembourser » on Remboursements), every « nouveau » form, and every record page. The menu highlights the entry whose route is the longest prefix of the current address, so these pages light up their parent entry.

## Rules

- **Hidden until built.** An entry without a route is not shown, nor is a section or group left empty. The screens of future phases are already declared in their group, with the phase in a comment:
  - Ventes: Abonnements (15);
  - Clients: Prospects (15), Historique (13);
  - Trésorerie: Prélèvements SEPA (15), Rapprochement bancaire (10); section Fournisseurs: Factures fournisseurs à payer, Paiements fournisseurs, Virements SEPA (7);
  - Achats: section Documents: Demandes de prix, Commandes fournisseurs, Réceptions, Factures fournisseurs, Avoirs fournisseurs (7), Éléments à recevoir (8);
  - Stock (8), Chantiers (9), Statistiques (13): whole groups;
  - Comptabilité: Écritures, Grand livre, Balance, Journaux (10); Déclaration de TVA, Bilan et compte de résultat, Clôture (11);
  - Paramètres: Utilisateurs et droits, Modèles de courrier, Sociétés (14), Devises (15);
  - « + Nouveau »: Écriture comptable (10), Commande fournisseur (7), Mouvement de stock (8), Affaire (9).
- **A phase fills routes; it does not add groups.** If a new screen fits nowhere, discuss the structure first.
- **Labels name the thing**, in the plural for lists (« Factures », not « Liste des factures »). The page title can be longer (« Chèques des clients »).
- **Ids** are `<group>.<screen>` (`tresorerie.debiteurs`), creations `nouveau.<thing>`. They are stable: the end-to-end tests click `a[data-menu="…"]` and `[data-groupe="…"]`, the assistant reads the same attributes, and user rights (phase 14) will hide groups by id.
- **Texts that name a menu path** use the labels above with « › » (« Trésorerie › Relances à faire », « + Nouveau › Facture »). Keep them in step when a label changes: pages, Clippy (`src/app/core/clippy/hors-ligne.ts`, `src-tauri/src/clippy/gemini.rs` route map) and the docs.

## Behaviour

- The group of the current page opens by itself; the open groups are remembered (`ui.menu.ouverts`), as is the compact rail (`ui.menu.compact`).
- « + Nouveau » opens a list under the button (`#menu-nouveau`, `role="menu"`). The first choice gets the keyboard focus; arrows, Home and End move, Escape closes and gives the focus back to the button, a click elsewhere or a navigation closes it. In the compact rail, the « + » first expands the sidebar.

## Former menu (OpenConcerto ids, before 2026-12-13)

| Former group › entry | Now |
|---|---|
| Saisie › Devis, Commande client, Bon de livraison, Facture, Facture d'avoir | « + Nouveau » (and the « Nouveau » button of each list) |
| Gestion › Liste des clients / contacts | Clients |
| Gestion › Liste des devis, commandes, bons de livraison, factures, factures prévisionnelles, avoirs; Échéancier; Éléments en attente de livraison | Ventes |
| Gestion › Liste des fournisseurs / contacts fournisseurs | Achats |
| Gestion › Articles › Liste des articles, Tarifs et promotions, Catalogues fournisseurs, Produits configurables | Bibliothèque |
| Paiement › Clients › … | Trésorerie (« Chèques à encaisser » and « Chèques d'avoir à décaisser » are now buttons, see above) |
| Structure › Familles, Propriétés, Unités, Liste des tarifs, Règles de prix, Barème éco-contribution, Questions, Variables | Bibliothèque › Référentiel / Configurateur |
| Structure › Plan comptable, Journaux, Catégories comptables | Comptabilité › Paramétrage |
| Structure › Banques | Trésorerie › Banques |
| Structure › Modèles d'email, Commerciaux; Fichier › Préférences, Sauvegarde | Paramètres |
