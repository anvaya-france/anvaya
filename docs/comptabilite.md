# Comptabilité générale (phase 10)

anvaya tient la comptabilité de l'entreprise d'après ses pièces : chaque facture, avoir, règlement
ou remise de chèques a son écriture, tenue à jour toute seule tant qu'elle n'est pas validée.
L'étape **10A** pose les écritures et comptabilise les ventes et les règlements clients ; l'étape
**10B** les achats, les paiements fournisseurs et les à-nouveaux du début de la comptabilité ;
l'étape **10C** les écritures saisies et les états (consultation de compte, grand livre, balance,
journaux) ; l'étape **10D** le lettrage, la concordance avec la gestion, la validation et le
verrouillage ; l'étape **10E** les relevés bancaires et le rapprochement ; l'étape **10F** les
exports pour le comptable (FEC, EBP, Sage, Quadratus, Cegid) et les imports d'écritures.

Code : `src-tauri/src/compta/` (`model.rs`, `parametres.rs`, `generation/` un fichier par
famille de pièces, `repo.rs`, `saisie.rs` écritures saisies, `etats.rs` et `impression.rs` états,
`lettrage.rs`, `validation.rs` validation et concordance, `releves/` lecture et import des relevés
(`ofx.rs`, `camt.rs`, `cfonb.rs`, `tableur.rs`), `rapprochement.rs`, `echanges/` exports et imports
(`export.rs`, `import.rs`), `commands.rs`, `tests.rs`) ; écrans `src/app/pages/compta/`, carte des fiches
`src/app/shared/compta/ecritures-source.ts`, barre de période et export des états
`src/app/shared/compta/`, Préférences `src/app/pages/parametres/sections/comptabilite.component.ts`.

## Décisions (2026-12-14)

- **Comptabilité complète dans anvaya** (pas seulement un export pour le comptable). Phase 10
  avant les phases 8 (stock) et 9 (affaires), qui n'y changent rien : les variations de stock
  viendront avec la clôture (phase 11), l'analytique par affaire plus tard.
- **Écritures automatiques déduites tant qu'elles ne sont pas validées** : figées une fois
  validées ; un changement ultérieur de leur pièce donne une contre-passation et une nouvelle
  écriture.
- **TVA sur les encaissements par comptes d'attente** : la TVA des services attend
  l'encaissement en 44574 (TVA collectée en attente) et 44564 pour les achats, puis passe en
  44571 / 44566.
- Exports FEC, EBP, Sage, Quadratus, Cegid ; relevés bancaires OFX, CAMT.053, CFONB 120, CSV
  (étapes 10E et 10F).

## Tables (migrations 0032 à 0036)

| Table | Contenu |
|---|---|
| `ecritures` | Journal, date de l'écriture (EcritureDate), pièce (référence, date), libellé, origine (`auto`, `manuelle`, `import`, `releve`, `ouverture`), source (`vente:12`, `reglement:5`, `remise:3`, `ecart:9`, `tva_enc:2026-11`) et clé de l'écriture dans sa source (`reglement:5:rejet`…), rôle (`normale` ou `contrepassation`), exercice, numéro définitif et date de validation (10D), date d'export (10F) |
| `ecritures_lignes` | Compte, compte auxiliaire (client ou fournisseur : son code), libellé, débit ou crédit en centimes, échéance ; lettrage (code, date, manuel ou automatique, 10D) ; le pointage s'ajoutera (10E) |
| `compta_a_recalculer` | La file des sources à recalculer, remplie par des déclencheurs ; motif `source` (la pièce a changé) ou `parametres` (un réglage a changé) ; `*` : tout |
| `compta_anomalies` | Ce qui empêche une écriture (erreur : elle n'est pas faite) ou la fausse peut-être (avertissement) |
| `parametres_comptabilite` | Début de la comptabilité dans anvaya, date de verrouillage, journaux des écritures automatiques |

Déclencheurs :
- une écriture validée et ses lignes ne changent plus et ne se suppriment pas ; seule sa date
  d'export s'écrit ;
- une écriture se valide équilibrée, avec au moins deux lignes ;
- une écriture est datée dans un exercice ouvert, après la date de verrouillage ;
- les tables des pièces (`documents_vente`, `echeances_clients`, `reglements_clients`,
  `affectations`, `remises_cheques`) notent la source changée ; les réglages qui choisissent
  les comptes (`taux_tva`, `banques`, `moyens_paiement`, `comptes_defaut`,
  `categories_comptables`, compte collectif d'un client, option sur les débits,
  `parametres_comptabilite`, dates des exercices) notent `*` en motif `parametres`.

0032 ajoute les comptes 44574 « TVA collectée en attente d'encaissement » et 44564 « TVA
déductible en attente de paiement », et leurs clés `tva_collectee_attente`,
`tva_deductible_attente` dans les comptes par défaut.

0033 (10B) ajoute :
- `fournisseurs.tva_sur_debits` : le fournisseur a opté pour la TVA sur les débits (case de sa
  fiche ; cochée aussi quand une facture reçue par la plateforme porte le code d'exigibilité
  « 3 », BT-8) ;
- `categories_comptables.taux_autoliquidation` (20 % par défaut) : taux de la TVA autoliquidée
  sur les achats d'un fournisseur de cette catégorie ;
- les clés `effets_a_payer` (403) et `tva_autoliquidee` (44571) des comptes par défaut ;
- les déclencheurs des factures et avoirs fournisseurs, paiements fournisseurs, affectations,
  virements SEPA, d'un fournisseur (compte collectif, option sur les débits : ses écritures
  provisoires seulement) et des à-nouveaux (une affectation datée d'avant le début change ce qui
  restait ouvert à ce jour).

0034 (10D) ajoute :
- `ecritures_lignes.lettrage`, `date_lettrage`, `lettrage_manuel` : modifiables même sur une
  écriture validée (les déclencheurs de gel ne portent pas sur eux) ;
- la date de verrouillage ne recule jamais (déclencheur) ; la changer ne relance plus le calcul
  de toutes les sources (seuls le début et les journaux le font) ;
- `*` dans la file : les écritures déjà là sont lettrées à la première lecture.

0035 (10E) ajoute :
- `releves_bancaires` (banque, format, fichier et son empreinte SHA-256, identifiant et compte lus,
  période, soldes initial et final) et `releves_lignes` (date, date de valeur, montant positif pour
  une entrée d'argent, libellé, référence, identifiant de la banque, clé de doublon unique par
  banque, pointage) ;
- `pointages` (banque, mode `auto`, `manuel` ou `anterieur`) et `ecritures_lignes.pointage_id`
  (modifiable sur une écriture validée) ; supprimer un pointage dépointe ses lignes ;
- `releves_csv` (les colonnes d'un relevé CSV, retenues par banque) et `releves_contreparties`
  (le compte retenu pour un libellé d'opération, par banque ; un compte ainsi retenu est « utilisé »).

0036 (10F) ajoute `echanges_comptables` (export ou import, format, période, fichier, empreinte
d'un fichier importé, écritures et lignes, réglages en JSON, date d'annulation d'un import) et
`ecritures.echange_id` (l'import d'où vient une écriture d'origine `import`).

## Écritures tenues à jour

Rien ne tourne en arrière-plan : avant toute lecture de la comptabilité (page Écritures, fiche,
carte d'une pièce), anvaya traite la file (`repo::actualiser`). Les documents déjà là lors de la
mise à jour sont comptabilisés à la première ouverture.

Pour chaque source notée, une fonction pure calcule l'écriture d'après la pièce, puis :
- **écriture pas encore validée** : refaite sur place ; ses lignes inchangées (compte, tiers,
  montants, échéance) gardent leur identifiant, donc leur lettrage et leur pointage ; supprimée
  si la pièce a disparu ;
- **écriture validée, pièce changée** (motif `source`) : si ses montants par compte et tiers, son
  journal ou sa date de pièce ne correspondent plus, une **contre-passation** de ce qui est
  validé et une **nouvelle écriture** ; les libellés ne comptent pas ;
- **un réglage a changé** (motif `parametres`) : seules les écritures pas encore validées sont
  refaites ; une écriture validée n'est jamais contre-passée pour un réglage ou une règle
  d'anvaya qui change.

« Tout recalculer » (page Écritures) remet tout dans la file en motif `parametres`.

Dates :
- une pièce d'avant le **début de la comptabilité dans anvaya** (Préférences › Comptabilité ; par
  défaut le début de l'exercice en cours) n'est pas comptabilisée : elle reste dans l'ancien
  logiciel ;
- une pièce d'une période verrouillée (10D) ou d'un exercice clôturé s'inscrit au premier jour
  ouvert, en gardant sa date de pièce ;
- une pièce datée après le dernier exercice crée l'exercice suivant (douze mois), annoncé à
  l'écran ;
- un exercice qui a des écritures validées ne change plus de dates ; le début de la comptabilité
  non plus dès qu'une écriture est validée.

Une écriture automatique ne se modifie pas à la main : on corrige sa pièce, ou on passe une
écriture d'OD (10C).

## Schémas d'écritures (10A : ventes et règlements clients)

| Pièce | Journal | Débit | Crédit |
|---|---|---|---|
| Facture émise | VE | 411 du client (net à payer, à son échéance), 4117 (retenue de garantie, à sa date) | Produits sur le compte figé de chaque ligne ; TVA en 44571 (biens) et 44574 (services) |
| Facture d'acompte | VE | 411 | 4191 ; toute la TVA en 44574 (sauf la part des services sous l'option pour les débits) |
| Avoir émis | VE | L'inverse d'une facture | 411 |
| Règlement reçu | Journal de sa banque (sinon BQ) ; CA en espèces | Banque ; 5112 pour un chèque jusqu'à sa remise ; 53 en espèces | 411 ; 4117 pour ce qui solde une retenue |
| Remise de chèques validée | Journal de sa banque | Banque (le total) | 5112, chèque par chèque |
| Règlement rejeté (à sa date) | Comme le règlement | 411 / 4117 | La banque de la remise si le chèque était remis, sinon 5112 ; la banque pour un virement ou un prélèvement |
| Règlement ou remboursement annulé (erreur de saisie, migration 0047) | Aucune écriture : celle du règlement disparaît, ou est contre-passée si elle était validée | | |
| Remboursement au client | Journal de sa banque ; CA en espèces | 411 | Banque (un chèque émis sort de la banque), 53 |
| Écart de règlement abandonné | OD | 658 | 411 (4117 pour une retenue) |
| Trop-perçu gardé | OD | 411 | 758 |
| TVA sur encaissements (fin de mois) | OD | 44574 | 44571 (compte du taux) |

Règles :
- **Comptes de produits** : ceux figés à l'émission sur chaque ligne (`compte_vente`) ; une
  ligne sans compte (ancienne pièce) prend le compte par défaut des travaux, avec un
  avertissement. Les déductions d'acompte passent au débit de leur compte (4191).
- **Remise globale** : celle de chaque taux de TVA est répartie au prorata de ses lignes
  remisables (pas l'éco-contribution, `repartir_au_prorata`) ; l'écriture tombe juste au
  centime avec les totaux du document, sinon une anomalie l'empêche.
- **Compte du client** : son compte collectif (411 par défaut), avec le client en compte
  auxiliaire ; les comptes de produits et de TVA n'ont pas de tiers.
- **Part des services** d'un taux : celle des lignes du document de référence (la facture d'un
  avoir, le contrat d'un acompte), comme l'e-reporting (`emission::parts_services_de`) ; un taux
  absent des lignes prend la part de tout le document. Sous l'option pour les débits, la TVA des
  services est collectée tout de suite.
- **Acompte** : depuis 2023, la TVA d'un acompte est due à l'encaissement, pour des biens aussi.
- **Trésorerie** : un chèque reçu attend sa remise en 5112 ; une traite ou LCR reçue va
  directement en banque (anvaya n'a pas de remise à l'encaissement) ; un règlement sans banque
  prend la banque par défaut ; une banque sans compte prend le compte par défaut « Banque ».
- **Un avoir imputé ou un règlement affecté** ne donne pas d'écriture : ce sera du lettrage
  (10D).
- **Acompte reçu sans facture d'acompte** (règlement rattaché à un devis ou une commande, pas
  encore affecté) : signalé sur la page Écritures, car sa TVA est due à l'encaissement.

## Schémas d'écritures (10B : achats, paiements fournisseurs, à-nouveaux)

| Pièce | Journal | Débit | Crédit |
|---|---|---|---|
| Facture fournisseur enregistrée | HA | Charges ou immobilisations sur le compte figé de chaque ligne ; TVA 44566 (biens), 44562 (immobilisations, classe 2), 44564 (services, en attente) | 401 du fournisseur (à son échéance) |
| Autoliquidation (catégorie ou taux AE, K) | HA (même écriture) | 44566 (ou 44562) | 4452 (Union européenne, K) ou 44571 (sous-traitance en France, AE) ; au taux de la catégorie |
| Avoir fournisseur | HA | 401 | L'inverse d'une facture |
| Paiement fournisseur | Journal de sa banque ; CA en espèces | 401 | Banque ; 53 en espèces |
| Traite acceptée | Journal de la banque | 401 | 403 du fournisseur (à son échéance) |
| Traite à son échéance (une fois arrivée) | Journal de la banque | 403 du fournisseur | Banque |
| Virement SEPA (le lot, à sa date d'exécution) | Journal de sa banque | 401 de chaque fournisseur | Banque, pour le total |
| Remboursement reçu du fournisseur | Journal de sa banque ; CA en espèces | Banque ; 53 | 401 |
| TVA sur décaissements (fin de mois) | OD | 44566 (compte du taux) | 44564 |
| À-nouveau (début de la comptabilité) | AN | 411 / 4117 (ce qui restait dû) ; 890 pour un crédit du client ; 890 pour une facture fournisseur ; 401 pour un avoir fournisseur | 890 ; 411 (avoir, acompte non affecté) ; 401 (ce qui restait à payer) ; 890 |

Règles :
- **Comptes de charges** : ceux figés à l'enregistrement sur chaque ligne (`compte_achat`) ; une
  ligne sans compte prend le compte de charge du fournisseur, sinon le compte par défaut des
  achats de matières, avec un avertissement.
- **Biens ou services** (TVA déductible au paiement) : comme l'e-reporting des achats (7E) :
  fournitures et marchandises, comptes 60 sauf 604 sont des biens ; une ligne de classe 2 est une
  immobilisation (44562) ; le reste est service. La TVA d'un taux se répartit au prorata du HT.
- **Fournisseur sur les débits** : la TVA de ses services se déduit tout de suite (44566).
- **Autoliquidation** : catégorie comptable du fournisseur (figée sur le document) ou taux de la
  ligne de catégorie AE ou K, TVA du document nulle : la TVA due est calculée au taux de la
  catégorie (20 % sans catégorie) sur le HT du taux ; déductible et due dans la même écriture.
- **Paiements d'un virement SEPA** : pas d'écriture à eux, le lot en a une (le relevé de la
  banque n'a qu'une ligne). Un lot préparé puis supprimé emporte ses paiements et son écriture.
- **Traite** : son échéance (`date_debit`) passe en banque une fois arrivée ; l'actualisation
  repère les traites échues sans écriture d'échéance.
- **Facture fournisseur validée** (10D) : elle ne se rouvre plus ; on la corrige par un avoir
  fournisseur. Un paiement supprimé après validation donne une contre-passation.

## À-nouveaux du début de la comptabilité

Les pièces d'avant le début de la comptabilité dans anvaya ne sont pas comptabilisées ; ce qui en
restait ouvert à cette date entre en à-nouveaux (journal AN, origine `ouverture`, datés du début),
une écriture par pièce, pour se lettrer avec ce qui suit :
- facture client : ce qui restait dû sur chaque échéance (411, 4117 pour une retenue), d'après
  les affectations faites avant le début et pas annulées avant ;
- avoir client et règlement pas entièrement affecté (acompte, trop-perçu ; pas rejeté avant le
  début) : le crédit du client ;
- facture fournisseur : ce qui restait à payer ; avoir fournisseur : son crédit.

La contrepartie est le compte de bilan d'ouverture (890), comme pour les autres soldes de reprise
(banque, capital, emprunts…), qui viendront d'un FEC importé ou d'une écriture d'ouverture
(10C, 10F). Avancer ou reculer le début refait ces écritures (tant que rien n'est validé).

## TVA sur les encaissements

- À la facture, la TVA des services attend en 44574.
- Une écriture d'OD par mois, datée de son dernier jour, fait passer en 44571 la TVA des sommes
  encaissées dans le mois (affectations des règlements aux échéances).
- Le calcul suit chaque facture : sur le cumul encaissé (TTC), au prorata de la part en attente
  de chaque taux. Une facture entièrement payée a fait passer exactement sa TVA en attente, au
  centime près.
- Un règlement rejeté remet sa TVA en attente, à la date du rejet ; un avoir remboursé libère la
  sienne en sens inverse.
- Une affectation annulée à sa propre date (règlement annulé pour une erreur de saisie,
  répartition corrigée) n'a jamais été en vigueur : elle ne compte dans aucun mois.
- Un avoir imputé sur une facture ne fait rien passer : sa TVA en attente (au débit de 44574)
  compense celle de la facture qui ne sera pas encaissée.
- Une facture émise avant le début de la comptabilité dans anvaya n'est pas suivie ; un écart de
  règlement abandonné laisse sa petite part de TVA en attente (régularisation avec la
  déclaration de TVA, phase 11).
- **Achats (10B)**, de même : la TVA des services achetés attend le paiement en 44564 ; une
  écriture d'OD par mois (« TVA sur décaissements ») la fait passer en 44566 sur le cumul payé de
  chaque facture ; un avoir fournisseur remboursé la remet en attente.

## Écritures saisies (10C)

Les pièces font leurs écritures elles-mêmes ; on saisit le reste (frais bancaires, emprunts,
salaires, dotations, à-nouveaux d'ouverture). Une écriture saisie a l'origine `manuelle`, ni source
ni clé : l'actualisation ne la touche jamais.

- **Formulaire** (« + Nouveau › Écriture comptable », `/ecritures/nouvelle`) : journal (OD par
  défaut), date, pièce, libellé, puis une ligne par compte : compte, client ou fournisseur (sur un
  compte 41 ou 40), libellé (celui de l'écriture s'il est vide), échéance (comptes 40 et 41),
  débit ou crédit. Le total et l'écart s'affichent en direct ; « Équilibrer » reporte l'écart sur
  la dernière ligne ; Entrée sur la dernière ligne ajoute une ligne avec le montant qui équilibre.
  Un débit efface le crédit de la ligne (et inversement), un montant négatif passe dans l'autre
  colonne.
- **Saisie au kilomètre** (`/ecritures/saisie`, comme OpenConcerto) : un journal et un mois, puis
  des lignes tapées à la suite (jour, pièce, compte, tiers, libellé, débit, crédit). Les lignes
  consécutives de même jour et même pièce forment une écriture ; son équilibre s'affiche sur sa
  dernière ligne. Entrée passe au champ suivant (un débit saisi saute le crédit, le tiers est sauté
  hors des comptes 40 et 41) ; en fin de ligne, dans une pièce déséquilibrée, une ligne nouvelle
  reprend jour, pièce et libellé avec le montant qui équilibre ; dans une pièce équilibrée, elle
  commence la pièce suivante (« KM-009 » → « KM-010 »). ↑ et ↓ changent de ligne. Tout
  s'enregistre en une fois, ou rien : l'erreur nomme la pièce et la ligne fautive est repérée.
- **Règles** (vérifiées par `saisie.rs`, l'écran les signale avant) :
  - journal actif ;
  - date à partir du début de la comptabilité dans anvaya, après la date de verrouillage, hors
    d'un exercice clôturé ; dans un exercice existant ou celui qui suit le dernier (créé alors) ;
  - pièce et libellé ; deux lignes au moins (une ligne laissée vide est ignorée) ;
  - comptes existants et actifs (une écriture automatique, elle, garde un compte désactivé
    depuis) ;
  - un débit ou un crédit par ligne, positif ;
  - client seulement sur un compte 41, fournisseur seulement sur un compte 40 ; obligatoire sur
    un compte collectif (comptes par défaut des clients et des fournisseurs, compte collectif de
    chaque client et fournisseur) ;
  - écriture équilibrée.
- **Compte client ou fournisseur** : une écriture saisie sur 41 ou 40 ne règle aucune facture
  dans anvaya ; l'écran le rappelle et renvoie vers les règlements. Le contrôle de concordance
  (411 et échéances ouvertes) vient avec la validation (10D).
- **Modifier, supprimer** : depuis la fiche (« Modifier », `/ecritures/:id/modifier`, avec
  « Supprimer l'écriture »), tant que l'écriture n'est pas validée. Les lignes inchangées gardent
  leur identifiant (lettrage et pointage à venir). Une écriture automatique se corrige par sa
  pièce, une écriture validée par une nouvelle écriture. Création, modification et suppression
  vont au journal d'audit (entité `ecriture`).

## États (10C)

Comptabilité › États ; chaque état actualise d'abord les écritures automatiques. La période
proposée est l'exercice en cours ; la case « Écritures validées seulement » écarte les
provisoires (affichées en gris sinon). La date d'une écriture est sa date comptable.

- **Report** (solde au début de la période) : les comptes de charges et de produits (classes 6 et
  7) repartent de zéro au début de l'exercice de la date de début ; les autres cumulent depuis la
  première écriture, ou depuis l'exercice qui suit le dernier exercice clôturé, dont les
  à-nouveaux (phase 11) reprendront les soldes. Tant que l'exercice précédent n'est pas clôturé,
  les soldes d'ouverture de la balance ne s'équilibrent donc pas (le résultat n'est pas encore
  affecté).
- **Consultation de compte** (`/consultation-compte`) : un compte général, un client ou un
  fournisseur (tous ses comptes, avec la colonne du compte), ou un tiers sur un compte ; report,
  mouvements avec leur solde progressif (« D » débiteur, « C » créditeur), totaux. Adresse :
  `?compte=&client=&fournisseur=&du=&au=` ; le grand livre, la balance et la fiche d'une écriture
  y mènent.
- **Grand livre** (`/grand-livre`) : comptes généraux d'une plage (« 4 » à « 5 » : les comptes
  qui commencent par 4 ou 5 ; vide : tous), ou les clients, ou les fournisseurs (comptes
  auxiliaires). Chaque compte avec un report ou un mouvement : report, mouvements, total et solde.
- **Balance** (`/balance`, onglets Générale, Clients, Fournisseurs) : par compte (ou client, ou
  fournisseur), soldes d'ouverture, mouvements et soldes de clôture du côté où ils tombent ;
  sous-totaux par classe pour la balance générale. Un double-clic ouvre la consultation du compte.
- **Journaux** (`/journaux-comptables`) : le journal centralisateur, total de chaque journal mois
  par mois (nombre d'écritures, débit, crédit) ; un double-clic montre le détail du journal pour
  ce mois, ligne à ligne.
- **Impression et export** : « Aperçu et impression » rend l'état en PDF (`modeles/etat.typ` en
  paysage : titres de comptes sur fond, sous-totaux en gras grâce aux `styles` du tableau) ;
  « Exporter » écrit un classeur Excel ou un CSV (montants en euros). La balance et le
  centralisateur s'exportent depuis leur liste.

## Lettrage (10D)

Un code (AA, AB… AZ, BA… ZZ, puis AAA) est commun aux lignes d'un même compte et d'un même tiers
qui se soldent (lettrage complet) ou se règlent en partie (lettrage partiel : leur somme n'est
pas nulle ; affiché en minuscules, « ab »). Les codes se suivent par compte et tiers ; un code
abandonné ne resert pas. La date de lettrage est celle de la dernière ligne du groupe (automatique)
ou le jour du lettrage (manuel).

- **Automatique**, refait à chaque actualisation (la file se remplit quand une affectation
  change) : les pièces liées par une affectation encore active forment un groupe :
  - côté clients : règlement, avoir ou écart affecté à une échéance d'une facture ; crédit
    (règlement, avoir) remboursé ; trop-perçu abandonné ; un à-nouveau compte pour sa pièce ;
  - côté fournisseurs : paiement (ou le virement SEPA qui le porte) ou avoir affecté à une
    facture ; avoir remboursé.
  Sur chaque compte de tiers (lignes avec un client ou un fournisseur), les lignes d'un groupe
  sont lettrées si elles se soldent, ou en partie si plusieurs pièces s'y règlent l'une l'autre
  (une facture impayée en deux échéances ne l'est pas). Un chèque rejeté se lettre avec son
  rejet ; une traite, ses deux lignes 403 (acceptation et échéance). Un groupe qui garde ses
  lignes garde son code. Les lignes lettrées à la main ne sont jamais touchées.
- **Manuel** (Comptabilité › Contrôle › Lettrage, `/lettrage?compte=411&client=3`) : un compte
  (n'importe lequel), un client ou fournisseur sur un compte 41 ou 40, les lignes « À lettrer »
  (non lettrées et lettrées en partie) ou « Toutes ». « Lettrer » les lignes cochées (un même
  compte, un même tiers ; les groupes manuels touchés s'y fondent, partiel si la sélection ne se
  solde pas) ; « Délettrer » rend les lignes au lettrage automatique. Une ligne lettrée d'après
  les affectations se corrige par l'affectation de sa pièce : ni lettrée, ni délettrée ici.
- **Par montant et référence** (« Lettrer par montant ») : par tiers, les lignes non lettrées
  qui se soldent toutes ensemble ; sinon, une à une, un débit et un crédit de même montant dont
  l'un cite la pièce de l'autre, ou seuls de ce montant.
- Lettrage et délettrage vont au journal d'audit (entité `lettrage`). La consultation de compte,
  son PDF et la fiche d'une écriture montrent la colonne « Let. ».

## Concordance avec la gestion (10D)

Le compte de chaque client (toutes ses lignes : 411, 4117) est comparé à la balance âgée (factures
non payées moins avoirs et règlements libres) ; celui de chaque fournisseur (ses lignes hors
effets à payer 403) aux factures à payer moins avoirs et paiements libres. Les soldes sont pris à
ce jour, toutes écritures. Un écart vient d'une écriture saisie sur un compte de tiers, d'un
règlement tenu dans l'ancien logiciel, ou d'un paiement fournisseur libre d'avant le début de la
comptabilité (pas d'à-nouveau pour lui). La page de validation montre les écarts ; ils
n'empêchent pas de valider. La page de validation montre aussi, pour chaque banque qui a des
relevés, l'écart de rapprochement à la fin du dernier et les opérations à pointer (10E).

## Validation et verrouillage (10D)

Comptabilité › Contrôle › Validation (`/validation-ecritures`) :
- **Aperçu** pour « Valider jusqu'au » (proposé : la fin du mois dernier ; aujourd'hui au plus
  tard) : écritures à valider par journal, écritures impossibles à faire (bloquantes),
  avertissements, concordance, écritures d'avant le mois dernier pas encore validées.
- **Valider** : actualisation ; refus si une écriture ne peut pas être faite, si une écriture est
  déséquilibrée, si la date est à venir ou avant la date de verrouillage ; **copie de la base**
  (« avant-validation-… » dans le dossier des sauvegardes, les 12 dernières gardées, hors de la
  rotation des sauvegardes automatiques) ; puis, dans une transaction, chaque écriture pas encore validée datée
  jusqu'à ce jour (tous journaux) reçoit un **numéro définitif** sur six chiffres, continu par
  exercice dans l'ordre des dates (puis du journal, puis de la saisie), et sa date de validation.
  Elle ne change plus ; un changement de sa pièce donne une contre-passation et une nouvelle
  écriture au premier jour ouvert.
- **Verrouiller la période** (cochée par défaut) : la date de verrouillage passe à ce jour ;
  plus rien ne s'y date (une pièce en retard s'inscrit au premier jour ouvert, une écriture
  saisie est refusée). Elle ne recule jamais. Sans verrouillage, les numéros continuent à la
  validation suivante.
- Journal d'audit : entité `comptabilite`, action `validation` (jusqu'au, nombre, premiers et
  derniers numéros, verrou avant et après, sauvegarde).
- **Restaurer une sauvegarde** d'avant la dernière validation : la confirmation prévient que les
  écritures validées depuis seront perdues (sauvegarde locale : lue dans le fichier ; Google
  Drive : d'après sa date).
- **Exercices** (Préférences › Exercice) : nombre d'écritures, validées, dernier numéro ;
  « Créer l'exercice suivant » (douze mois) ; un exercice qui a des écritures validées ne change
  plus de dates. La clôture reste la phase 11.

## Relevés bancaires (10E)

Trésorerie › Banque › Rapprochement bancaire (`/rapprochement?banque=2`), « Importer un relevé… »
(code `compta/releves/`). Le format se reconnaît au contenu :
- **OFX** (SGML 1.x sans balises fermantes, ou XML 2.x) : chaque `STMTRS` est un relevé (compte
  `ACCTID`, solde final `LEDGERBAL`, pas de solde initial), chaque `STMTTRN` une opération (date,
  montant, `FITID`, nom et mémo, n° de chèque) ;
- **CAMT.053** (ISO 20022, toutes versions) : chaque `Stmt` (IBAN, soldes d'ouverture OPBD/PRCD et
  de clôture CLBD), chaque `Ntry` comptabilisée (les opérations en attente sont écartées), libellé
  tiré de l'information complémentaire, du nom de la contrepartie et du motif ;
- **CFONB 120** : enregistrements 01 (ancien solde), 04 (opération), 05 (complément ajouté au
  libellé) et 07 (nouveau solde) ; montants à caractère signé ; compte = banque, guichet, numéro ;
- **CSV** : séparateur détecté ; les colonnes (date, libellé, montant signé ou débit et crédit,
  référence) sont proposées d'après les en-têtes, corrigées une fois puis retenues pour la banque ;
  une ligne sans date (soldes, totaux) est ignorée.
Le texte est lu en UTF-8, sinon en Windows-1252. À l'import :
- le compte lu doit être celui de la banque (IBAN, ou numéro de compte contenu dans l'IBAN) ;
  sinon refus, en nommant la banque du fichier s'il en est une autre ; un fichier de plusieurs
  comptes n'en garde que celui-là ;
- le relevé s'équilibre (solde initial + opérations = solde final) quand il donne les deux soldes ;
  un solde initial qui ne suit pas le relevé précédent est signalé (un relevé manque peut-être) ;
- le même fichier est refusé ; une opération déjà importée (même identifiant de la banque, sinon
  même date, montant, libellé et rang parmi les identiques du fichier) est écartée : des relevés
  qui se recouvrent s'importent sans doublon ;
- puis le rapprochement automatique ; l'import va au journal d'audit (entité `releve`).
« Relevés » liste les relevés importés ; en supprimer un retire ses opérations et défait leurs
pointages (les écritures restent).

## Rapprochement bancaire (10E)

Un pointage relie des opérations du relevé et des lignes du compte de la banque (son compte, sinon
le compte par défaut des banques) : même total, de part et d'autre. Un pointage dont une ligne
change (écriture refaite après la correction ou l'annulation d'un règlement, supprimée) est défait à la lecture
suivante.
- **Automatique** (après l'import, et « Pointer automatiquement ») : une opération et une ligne de
  même montant dont l'une cite une référence de l'autre (n° de pièce ; selon l'écriture, n° du
  règlement, du chèque, des factures affectées, du paiement, des factures fournisseur, du
  virement SEPA, de la remise ; 45 jours d'écart au plus) ; sinon les seules de ce montant à
  7 jours près de part et d'autre ; sinon une opération pour deux ou trois lignes (ou l'inverse)
  qui seules font le total à 5 jours près. Les lignes d'avant le premier relevé n'entrent pas.
- **À la main** : cocher des opérations et des lignes, « Pointer » quand les totaux sont égaux ;
  « Dépointer » dans « Pointées ».
- **Avant le premier relevé** : « Pointer les écritures d'avant le premier relevé » (rapprochées
  dans l'ancien logiciel) ; leur solde est comparé au solde initial du premier relevé.
- **Depuis une opération** :
  - « Écriture… » : une écriture (origine `releve`, journal de la banque, pièce = référence de
    l'opération) entre le compte de la banque et le compte choisi (client ou fournisseur sur un
    compte 41 ou 40), aux règles d'une écriture saisie, pointée aussitôt ; le compte est retenu
    pour le motif du libellé (ses mots, sans chiffres ni mois : « FRAIS TENUE DE COMPTE ») et
    proposé ensuite ; « Créer les écritures connues » passe d'un coup celles des opérations dont le
    motif a un compte retenu ;
  - « Encaissement… » (entrée) ou « Paiement fournisseur… » (sortie) : le formulaire s'ouvre
    prérempli (date, banque, référence ; montant pour un encaissement ; client et échéances, ou
    fournisseur et factures, quand le libellé cite un numéro de facture) ; après l'enregistrement,
    retour au rapprochement où l'opération se pointe avec sa ligne (même montant à 10 jours près).
- **État de rapprochement** (au : la fin du dernier relevé) : le solde de la banque (dernier solde
  final connu plus les opérations qui suivent ; inconnu sans solde, CSV), le solde du compte, les
  lignes pas encore passées en banque, les opérations pas encore comptabilisées, le solde rapproché
  et l'écart ; imprimable (`modeles/etat.typ`). Une ligne pointée avec une opération datée après
  le jour choisi compte comme non pointée à ce jour.

## Exports pour le comptable (10F)

Comptabilité › Échanges › Exports et imports (`/exports-comptables`), onglet « Exporter » ; code
`compta/echanges/export.rs`, d'après les formats d'OpenConcerto (`ExportPanel` et ses classes).
- **FEC** (article A47 A-1 du LPF), par exercice : les 18 colonnes dans l'ordre (`JournalCode`,
  `JournalLib`, `EcritureNum`, `EcritureDate`, `CompteNum`, `CompteLib`, `CompAuxNum`, `CompAuxLib`,
  `PieceRef`, `PieceDate`, `EcritureLib`, `Debit`, `Credit`, `EcritureLet`, `DateLet`, `ValidDate`,
  `Montantdevise`, `Idevise`), ligne d'en-tête, tabulation, CRLF, ISO-8859-15 (les lettres du
  français restent ; la ponctuation typographique devient ASCII, le reste « ? »), dates
  `AAAAMMJJ`, virgule décimale sans séparateur de milliers ; le compte auxiliaire est le code du
  client ou du fournisseur ; le lettrage (en minuscules s'il est partiel) et sa date ; la devise
  laissée vide (euros). Fichier `SIRENFECAAAAMMJJ.txt` (fin de l'exercice). Contrôles avant
  d'écrire : chaque écriture équilibrée et d'au moins deux lignes, datée dans l'exercice,
  libellés et pièce renseignés.
  - **définitif** : toutes les écritures de l'exercice validées, numéros continus depuis 000001,
    `ValidDate` partout ; sinon refusé ;
  - **provisoire** : toutes, celles pas encore validées numérotées `P000001…` dans l'ordre des
    dates ; `…_provisoire.txt`, et dit à l'écran : ce n'est pas le FEC à remettre.
  Le FEC ne pose pas de date d'export.
- **Formats du comptable**, écritures **validées** d'une période (un journal ou tous ; celles qui
  ne le sont pas sont comptées et la page renvoie vers la validation) ; comptes des tiers
  collectifs (411, 401) ou auxiliaires (code du client ou du fournisseur, retenu sur le poste) ;
  « Nouvelles écritures seulement » (sans date d'export) ; après l'écriture du fichier, la date
  d'export est posée sur les écritures parties qui n'en avaient pas :
  - **EBP Pivot** : `###EBPPivotV1`, puis n° de ligne, date JJMMAA, journal, compte, vide,
    "libellé", "pièce", montant à point, D ou C, échéance JJMMAA, EUR ; ASCII sans accents, CRLF ;
  - **Sage Ximport** : largeur fixe de 137 caractères (mouvement 5, journal 2, date AAAAMMJJ,
    échéance 8, pièce 12, compte 11, libellé 25, montant 13, sens, pointage 12, analytique 6,
    libellé du compte 34) ; ASCII, CRLF ;
  - **Quadratus** (QuadraCompta, enregistrements « M », 155 caractères) : compte sur 8 (complété de
    zéros), journal, folio 000, date JJMMAA, sens, signe, montant en centimes sur 12, pièce sur 8,
    EUR, journal sur 3, libellé sur 30 ; Windows-1252, CRLF ;
  - **Cegid CCMX** : n° de ligne, date JJMMAA, journal, compte, libellé du compte (34), libellé
    (39), vide, débit, crédit, vide, séparés par des virgules (ôtées des zones) ; Windows-1252, CRLF.
  Écarts avec OpenConcerto : la pièce et l'échéance remplies en Sage, le libellé Quadratus calé à
  gauche, la coupe à 39 caractères en Cegid, les lignes EBP numérotées 1 à n.
- L'historique garde chaque export (format, période, fichier, nombre d'écritures, réglages) ; il
  va aussi au journal d'audit (entité `echange_comptable`).

## Imports d'écritures (10F)

Onglet « Importer » (`compta/echanges/import.rs`) : « Choisir un fichier… », puis l'analyse avant
d'importer.
- **Fichiers** : un FEC (reconnu à ses colonnes `JournalCode` et `EcritureNum` ; tabulation ou
  `|` ; débit et crédit, ou montant et sens), ou un tableau CSV ou Excel aux colonnes Journal, Date,
  Pièce, Compte, Libellé, Débit, Crédit (Tiers et Échéance facultatives ; les lignes qui se suivent
  de même journal, date et pièce forment une écriture). Lu en UTF-8 ou Windows-1252.
- **Analyse** : écritures et période, journaux du fichier avec le journal d'anvaya proposé (le
  même code, sinon d'après le libellé : ventes, achats, banque, caisse, à-nouveaux, sinon OD),
  comptes inconnus (créés avec le libellé du FEC ; sans libellé ou invalides : bloquant),
  clients ou fournisseurs inconnus (leurs lignes s'importent sans tiers), écritures
  déséquilibrées ou d'une seule ligne (bloquant), écritures d'avant le début de la comptabilité,
  fichier déjà importé (bloquant).
- **Écritures** : chacune telle quelle, origine `import`, dans le journal choisi ; datées à partir
  du début de la comptabilité, après le verrouillage, hors exercice clôturé ; le tiers d'une ligne
  sur un compte 41 ou 40 retrouvé par son code.
- **À-nouveaux** (le FEC de l'exercice précédent, pour démarrer anvaya en cours de route) : une
  écriture au début de la comptabilité dans le journal d'ouverture, d'après les soldes du
  fichier : comptes de bilan tels quels ; charges et produits en résultat (120 bénéfice ou 129
  perte) ; comptes clients et fournisseurs (préfixes des comptes collectifs) en 890, car anvaya
  reprend leurs factures ouvertes en à-nouveaux contre 890 : si les deux concordent, 890 se solde.
  Un seul import d'à-nouveaux à la fois.
- Tout ou rien. Un import dont aucune écriture n'est validée s'annule depuis l'historique
  (« Annuler l'import » : ses écritures sont supprimées, l'import marqué annulé) ; le même fichier
  peut alors se réimporter.

## Écrans

| Écran | Route |
|---|---|
| Comptabilité › États › Écritures | `/ecritures` : filtres par journal, provisoires, validées ; anomalies en tête ; « Tout recalculer », « Saisie au kilomètre », « Nouvelle écriture » |
| Fiche d'une écriture | `/ecritures/:id` : lignes (compte, tiers, libellé, échéance, débit, crédit), pièce, exercice, état ; « Modifier » pour une écriture saisie pas encore validée ; chaque compte mène à sa consultation |
| « + Nouveau › Écriture comptable », Comptabilité › Saisie | `/ecritures/nouvelle`, `/ecritures/:id/modifier` (10C) |
| Comptabilité › Saisie › Saisie au kilomètre | `/ecritures/saisie` (10C) |
| Comptabilité › États | Consultation de compte `/consultation-compte`, Grand livre `/grand-livre`, Balance `/balance`, Journaux `/journaux-comptables` (10C) |
| Comptabilité › Contrôle | Lettrage `/lettrage`, Validation `/validation-ecritures` (10D ; rapprochement de chaque banque, 10E) |
| Trésorerie › Banque › Rapprochement bancaire | `/rapprochement` : import, « À pointer », « Pointées », « Relevés », « État de rapprochement » (10E) |
| Encaissement, paiement fournisseur | Préremplis depuis une opération de relevé (`?releve=…`), retour au rapprochement (10E) |
| Comptabilité › Échanges › Exports et imports | `/exports-comptables` : « Exporter », « Importer », « Historique » (10F) |
| Préférences › Exercice | Exercices avec leurs écritures validées et le dernier numéro, « Créer l'exercice suivant » (10D) |
| Carte « Écriture comptable » | Fiche d'une facture ou d'un avoir émis (onglet Règlements), d'un règlement, d'une remise validée ; d'une facture ou d'un avoir fournisseur enregistré, d'un paiement fournisseur (ou de son virement SEPA), d'un virement SEPA (10B) ; avec l'à-nouveau de la pièce s'il y en a un |
| Fiche fournisseur | Case « Ce fournisseur a opté pour la TVA sur les débits » (10B) |
| Catégories comptables | « TVA autoliquidée sur les achats (%) » (10B) |
| Préférences › Comptabilité | `/parametres/comptabilite` : début de la comptabilité, journaux des écritures automatiques, date de verrouillage (lecture seule) |
| Préférences › Comptes par défaut | Comptes de TVA en attente (44574, 44564) |

Clippy masque la fiche d'une écriture (« Écriture comptable ») et la consultation de compte
(« Consultation de compte » : le nom d'un client en titre y est un lien vers sa fiche, donc
masqué) ; il ne clique jamais « Tout recalculer », « Enregistrer » (écriture ou saisie au
kilomètre), « Supprimer l'écriture », « Lettrer », « Délettrer », « Lettrer par montant »,
« Valider… », « Créer l'exercice suivant », l'import, le pointage ou les écritures du
rapprochement bancaire, ni « Exporter… », « Importer » ou « Annuler l'import » ; guides « Écritures comptables », « Saisir une
écriture comptable », « Grand livre, balance et journaux », « Lettrer les comptes », « Valider
les écritures », « Rapprochement bancaire », « Exporter pour le comptable » et suggestions sur
ces pages ; il sait combien
d'écritures d'avant le mois dernier ne sont pas validées, combien d'écritures automatiques ne
peuvent pas être faites et combien d'opérations de relevé restent à pointer.

## Tests

- Rust (`compta::tests`) :
  - facture avec remise globale, retenue, biens et services, TVA en attente ; option pour les
    débits ;
  - chèque reçu, remis puis rejeté après la remise, TVA du mois qui passe puis revient ;
  - facture mixte payée en trois fois sur plusieurs mois : la TVA en attente passe au centime
    près ;
  - avoir d'annulation remboursé par chèque, écarts abandonné et trop-perçu ;
  - acompte puis solde : 4191 revient à zéro ;
  - file traitée une fois, « Tout recalculer » qui garde les lignes, écriture validée figée,
    réglage qui ne contre-passe pas, règlement modifié qui contre-passe ;
  - exercice suivant créé, anomalie d'un compte de TVA manquant, début et journaux contrôlés.
- Rust (`compta::tests`, 10B) :
  - facture fournisseur de biens, services et immobilisation (44566, 44564, 44562), fournisseur
    sur les débits, avoir fournisseur, facture validée qui ne se rouvre plus ;
  - autoliquidation : achat dans l'Union européenne (4452), sous-traitance (44571), taux de la
    catégorie suivi par l'écriture provisoire ;
  - paiement par virement et TVA sur décaissements, traite échue et à venir, virement SEPA de
    deux fournisseurs (une écriture, aucune pour ses paiements), avoir fournisseur remboursé ;
  - à-nouveaux : facture en partie payée, acompte non affecté, facture fournisseur impayée, puis
    règlements après le début qui soldent 411.
- Rust (`compta::tests`, 10C) :
  - écriture saisie : libellé par défaut, refus (déséquilibre, compte inconnu ou désactivé,
    compte collectif sans tiers, client hors d'un compte 41, débit et crédit, une seule ligne,
    journal, pièce, date avant le début, date verrouillée), plusieurs pièces toutes ou aucune avec
    l'erreur qui nomme la pièce, client et échéance sur 411, modification qui garde la ligne
    inchangée, écriture automatique ou validée intouchable, suppression tracée ;
  - états sur deux exercices : report des comptes de bilan, classes 6 et 7 à zéro, balance
    générale avec sous-totaux par classe, balance des clients, grand livre d'une plage avec solde
    progressif, consultation d'un client et d'un compte pour un client, validées seulement,
    centralisateur et détail d'un journal, les cinq PDF, exercice précédent clôturé.
- Rust (`compta::tests`, 10D) :
  - codes qui se suivent (AA, AZ → BA, ZZ → AAA) ;
  - lettrage automatique : facture payée (complet), payée en deux fois (partiel puis complet sous
    le même code), impayée (rien), chèque rejeté (le règlement et son rejet), codes stables après
    « Tout recalculer » et jamais repris, facture fournisseur et virement, traite (403), lettrage
    après validation ;
  - lettrage manuel : par montant (la pénalité et son paiement, pas la facture), délettrer, lettrer
    à la main (partiel), groupe qui s'agrandit, refus (deux clients, ligne lettrée d'après les
    affectations, ligne seule), audit ;
  - concordance : clients et fournisseurs qui concordent (facture en partie payée, acompte libre,
    avoir fournisseur), puis l'écart d'une écriture saisie sur 411 ;
  - validation : aperçu, date à venir refusée, sauvegarde, numéros par exercice dans l'ordre des
    dates, verrou, saisie refusée et pièce du jour au lendemain, verrou qui ne recule pas, rien à
    valider, écriture impossible qui bloque, avertissement de restauration, audit, exercices et
    exercice suivant.
- Rust (10E) :
  - lecture (`releves::…::tests`) : montants écrits de plusieurs façons, comptes comparés, OFX SGML
    et XML, CAMT.053 (soldes, opération en attente écartée, libellé, références), CFONB 120
    (soldes, compléments, montants signés), CSV (débit et crédit, en-têtes reconnus, montant
    signé, date illisible) ; motifs et références (`rapprochement::tests`) ;
  - import (`compta::tests`) : même fichier refusé, relevé qui recouvre (doublons écartés, solde
    initial signalé), relevé déséquilibré, autre compte, CFONB et CSV (colonnes requises puis
    retenues), audit ;
  - rapprochement : deux règlements de même montant départagés par la facture citée, écriture de
    frais (origine `releve`, pointée, compte retenu puis réutilisé), suggestion d'une facture et
    pointage d'une opération après son règlement, pointage manuel (totaux, déjà pointée), état sans
    écart puis dépointé, PDF, pointage défait par la modification d'un règlement ; écritures
    d'avant le premier relevé (avertissement du solde), une opération pour deux lignes.
- Rust (10F) :
  - encodages (ASCII, ISO-8859-15, Windows-1252, séparateurs gardés) ;
  - FEC : provisoire (en-tête, 18 zones, P000001, « é » en ISO-8859-15, compte auxiliaire, nom du
    fichier), définitif refusé puis, tout validé, numéros continus, date de validation, lettrage,
    pas de date d'export ;
  - EBP Pivot (en-tête, 11 zones, ASCII), Sage Ximport (137 caractères, compte auxiliaire),
    Quadratus (155 caractères, compte complété, montant en centimes), Cegid CCMX (10 zones),
    écritures pas validées non exportées, date d'export posée, « nouvelles seulement », historique ;
  - import : FEC aller-retour dans une autre base (mêmes soldes, tiers inconnus), fichier déjà
    importé, annulation puis réimport ; à-nouveaux d'un FEC précédent (compte créé, journal « VT »
    proposé en ventes, bilan, 120, 890, ni 411 ni 706 ; refusés en écritures car avant le
    début) ; tableau CSV déséquilibré, compte inconnu, importé.
- Frontend : `core/compta/compta.model.spec.ts` (tiers d'un compte, tiers tapé, totaux, pièce
  suivante, position d'une erreur, soldes, mois, périodes ; code de lettrage, actions d'une
  sélection, date de validation proposée ; totaux d'un pointage, formulaire prérempli d'une
  opération ; libellés des échanges), menu, Clippy.
- e2e : `95-ecritures-ventes`, `96-ecritures-achats`, `97-saisie-et-etats` (formulaire, saisie au
  kilomètre, états et aperçus), `98-lettrage-validation` (lettrage automatique, manuel, par
  montant ; validation jusqu'à hier, concordance, verrou, exercices), `99-rapprochement` (import
  CAMT par le bouton, pointage automatique, écriture de frais, encaissement prérempli pointé au
  retour, état sans écart, dépointer et pointer, fichier refusé, CSV et ses colonnes),
  `99z-exports-comptables` (import CSV par le bouton, FEC définitif refusé puis provisoire écrit et
  relu, EBP Pivot écrit et relu, « nouvelles seulement », historique, annulation d'un import).
- e2e `95-ecritures-ventes` : facture émise et sa carte, chèque reçu puis remis, liste des
  écritures (règlement, remise, TVA sur encaissements), fiche équilibrée, « Tout recalculer »
  sans changement, Préférences › Comptabilité.
- e2e `96-ecritures-achats` : prestation enregistrée et sa carte (604, 44564, 401), payée par
  virement (401 / banque), TVA sur décaissements, fournisseur sur les débits coché dans sa fiche
  (44566 sans attente), taux d'autoliquidation de la catégorie Union européenne.
