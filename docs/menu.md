# Sidebar menu

The sidebar groups screens by business domain. It is anvaya's own structure: it covers OpenConcerto's screens, but not its menu tree (Saisie, Gestion, Structure…), which mixed domains and duplicated the « Nouveau » buttons of the lists.

Code: [`src/app/layout/menu.ts`](../src/app/layout/menu.ts) (`MENU`, `CREATIONS`) and the sidebar component [`src/app/layout/sidebar.component.*`](../src/app/layout/). Unit tests: `menu.spec.ts`; end-to-end: `e2e/scenarios/10-menu.e2e.mjs`.

## Layout

From top to bottom:
1. **« + Nouveau »**: creates from any screen. Devis, Commande, Bon de livraison, Facture, Avoir; Trésorerie: Règlement reçu, Remise de chèques; Fiches: Client, Fournisseur, Article, Commande fournisseur, Facture fournisseur.
2. **Mon Tableau**.
3. The domain groups (below), then **Paramètres** and **Aide** at the bottom.

The filter field (« Filtrer le menu… ») searches group, section and entry labels, ignoring accents and case. It does not search « + Nouveau ».

| Group | Section | Entries (route) |
|---|---|---|
| **Ventes** | | Devis (`/devis`), Commandes (`/commandes`), Bons de livraison (`/bons-livraison`), Factures (`/factures`), Avoirs (`/avoirs`) |
| | Suivi | Éléments à livrer (`/elements-a-livrer`), Échéancier de facturation (`/echeancier-commandes`), Factures prévisionnelles (`/factures-previsionnelles`), Factures à transmettre (`/factures-a-transmettre`, phase 12) |
| **Clients** | | Clients (`/clients`), Contacts (`/contacts`) |
| **Trésorerie** | Clients | Factures non payées (`/factures-non-payees`), Encaissements (`/encaissements`), Relances à faire (`/relances/a-faire`), Relances envoyées (`/relances`), Débiteurs (`/debiteurs`), Relevé de compte (`/releve-client`) |
| | Banque | Chèques reçus (`/cheques`), Remises de chèques (`/remises-cheques`), Remboursements (`/remboursements`), Banques (`/structure/banques`), Rapprochement bancaire (`/rapprochement`, phase 10E) |
| | Fournisseurs | Factures fournisseurs à payer (`/factures-fournisseurs-a-payer`), Paiements fournisseurs (`/paiements-fournisseurs`), Virements SEPA (`/virements-sepa`) (phase 7D) |
| **Achats** | Fournisseurs | Fournisseurs (`/fournisseurs`), Contacts fournisseurs (`/contacts-fournisseurs`) |
| | Documents | Demandes de prix (`/demandes-prix`), Commandes fournisseurs (`/commandes-fournisseurs`) (phase 7A), Réceptions (`/receptions`), Éléments à recevoir (`/elements-a-recevoir`) (phase 7B), Factures fournisseurs (`/factures-fournisseurs`), Avoirs fournisseurs (`/avoirs-fournisseurs`) (phase 7C), Factures reçues (`/factures-recues`, phase 7E) ([achats.md](achats.md)) |
| **Bibliothèque** | | Articles (`/bibliotheque`), Tarifs et promotions (`/tarifs-promotions`), Opérations sur les prix (`/operations-prix`), Catalogues fournisseurs (`/catalogues-fournisseurs`) |
| | Configurateur | Produits configurables (`/configurateur`), Questions (`/structure/questions`), Variables (`/structure/variables`) |
| | Référentiel | Familles d'articles, Propriétés des articles, Unités de vente, Listes de tarifs, Règles de prix et de devis, Barème éco-contribution (`/structure/...`) |
| **Comptabilité** | Saisie | Écriture comptable (`/ecritures/nouvelle`), Saisie au kilomètre (`/ecritures/saisie`) (phase 10C, [comptabilite.md](comptabilite.md)) |
| | Contrôle | Lettrage (`/lettrage`), Validation (`/validation-ecritures`) (phase 10D) |
| | Échanges | Exports et imports (`/exports-comptables`, phase 10F) |
| | États | Balance âgée (`/balance-agee`), E-reporting (`/e-reporting`, phase 12), Écritures (`/ecritures`, phase 10A), Consultation de compte (`/consultation-compte`), Grand livre (`/grand-livre`), Balance (`/balance`), Journaux (`/journaux-comptables`) (phase 10C) |
| | Paramétrage | Plan comptable, Journaux, Catégories comptables (`/structure/...`) |
| **Paramètres** | | Préférences (`/parametres`), Modèles d'email, Commerciaux (`/structure/...`), Sauvegarde (`/sauvegarde`, [sauvegarde.md](sauvegarde.md)), Sociétés (`/societes`, phase 14A, [societes.md](societes.md)) |
| **Aide** | | Formules de calcul, Support, Informations, Conformité |
| **En test** | | Grille de lignes (development builds only) |

Some screens have no menu entry because a button on another screen opens them: a new cheque slip (`/remises-cheques/nouvelle`, from « Remettre en banque », the slips list or « + Nouveau »), the credits to refund (`/remboursements/a-faire`, link « À rembourser » on Remboursements), every « nouveau » form, and every record page. The menu highlights the entry whose route is the longest prefix of the current address, so these pages light up their parent entry.

The company block of the top bar opens a menu (phase 14A, [societes.md](societes.md)): the open company (« Fiche de l'entreprise »), the other companies (one click opens one, the app reloads), « Nouvelle société… » and « Gérer les sociétés ». The sidebar footer keeps the company name and its record.

## Rules

- **Hidden until built.** An entry without a route is not shown, nor is a section or group left empty. The screens of future phases are already declared in their group, with the phase in a comment:
  - Ventes: Abonnements (15);
  - Clients: Prospects (15), Historique (13);
  - Trésorerie: Prélèvements SEPA (15);
  - Stock (8), Chantiers (9), Statistiques (13): whole groups;
  - Comptabilité: Déclaration de TVA, Bilan et compte de résultat, Clôture (11);
  - Paramètres: Utilisateurs et droits, Modèles de courrier (14), Devises (15);
  - « + Nouveau »: Mouvement de stock (8), Affaire (9).
- **A phase fills routes; it does not add groups.** If a new screen fits nowhere, discuss the structure first.
- **Labels name the thing**, in the plural for lists (« Factures », not « Liste des factures »). The page title can be longer (« Chèques des clients »).
- **Ids** are `<group>.<screen>` (`tresorerie.debiteurs`), creations `nouveau.<thing>`. They are stable: the end-to-end tests click `a[data-menu="…"]` and `[data-groupe="…"]`, the assistant reads the same attributes, and user rights (phase 14) will hide groups by id.
- **Clippy** reads its screen map from `menu.ts` (`src/app/core/clippy/carte.ts`): a new entry is known to the assistant and found by « Où se trouve… ? » with nothing else to change ([clippy.md](clippy.md)).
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

## « À traiter » (bell in the top bar)

The bell opens a panel listing what is waiting for an action, each line linking to the screen where it is handled. Urgent items first:

| Item | Urgent | Counted from | Opens |
|---|---|---|---|
| N clients à relancer | yes | `relances_a_faire` | `/relances/a-faire` |
| N factures fournisseurs en retard | yes | `echeances_fournisseurs_ouvertes`, `enRetard` | `/factures-fournisseurs-a-payer` |
| N factures refusées par la plateforme | yes | `lister_a_transmettre_pdp`, état `refusee`/`rejetee`, not cancelled | `/factures-a-transmettre` |
| N factures à transmettre | no | same, `non_transmise` and `obligatoire` | `/factures-a-transmettre` |
| N factures reçues à traiter | no | `lister_factures_recues_pdp`, état `a_traiter` | `/factures-recues` |
| N devis expirés sans réponse | no | `lire_tableau_de_bord`, `devisExpires` | `/devis` |
| anvaya X est disponible | no | `MiseAJourService.nouvelle()` (startup check, docs/mises-a-jour.md) | `/a-propos` |
| Mentions légales manquantes | no | `ParametresService.etat().mentionsManquantes` | `/parametres/societe` |

- Only reads the local database: it never syncs with the platform (the PDP screens do that themselves).
- A source that fails (module not configured, error) is skipped; a zero count is not shown. Nothing to do: « Tout est à jour. »
- Dot on the bell: red if an urgent item exists, brand colour otherwise, none when empty.
- Refreshed at startup, after each navigation (at most every 30 s) and every time the panel opens.
- Code: `src/app/core/a-traiter/` (`elementsATraiter`, pure and unit-tested; `ATraiterService`), panel in `src/app/layout/topbar.component.*`.
