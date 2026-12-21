# Achats : commandes, réceptions, factures et paiements fournisseurs (phase 7)

Les documents d'achat d'anvaya : ce qu'on demande, commande, reçoit et règle aux fournisseurs.
L'étape **7A** couvre les **demandes de prix** et les **commandes fournisseurs**, dont
« Commander aux fournisseurs » depuis un devis ou une commande client ; l'étape **7B** les
**réceptions**, le reste à recevoir et la page « Éléments à recevoir » ; l'étape **7C** les
**factures et avoirs fournisseurs** ; l'étape **7D** les **paiements fournisseurs**, le compte
fournisseur et les **virements SEPA** ; l'étape **7E** les **factures reçues par la plateforme**
(Super PDP), à enregistrer en factures d'achat et auxquelles on répond, et l'e-reporting des
achats à l'étranger.

Code : `src-tauri/src/achats/` (`mod.rs` types et états, `model.rs`, `repo.rs`, `etats.rs`,
`transferts.rs`, `suivi.rs`, `factures.rs`, `paiements.rs`, `sepa.rs`, `impression.rs`, `envoi.rs`,
`commands.rs`, `tests.rs`) ;
écrans `src/app/pages/achats/` (la saisie des factures : `editeur-facture-achat.component.ts` ; les
factures reçues : `factures-recues.component.ts`, `fiche-facture-recue.component.ts`), boîte
« Commander aux fournisseurs » `src/app/shared/achats/`. Les factures reçues et l'e-reporting des
achats : `src-tauri/src/pdp/reception.rs` et `pdp/ereporting.rs`, décrits dans
[facture-electronique.md](facture-electronique.md) « Réception des factures des fournisseurs ».

## Décisions (2026-12-14)

- **Demandes de prix seulement.** Pas de liste interne de « demandes d'achat » : les besoins
  viennent des devis et commandes clients, par « Commander aux fournisseurs ».
- **Une seule table pour tous les documents d'achat**, à l'image des ventes.
- Pas de mouvement de stock (phase 8) ni d'écriture comptable (phase 10) en phase 7.

## Tables (migrations 0028 à 0031)

| Table | Contenu |
|---|---|
| `documents_achat` | Un document par ligne. `type` : `demande_prix`, `commande_fournisseur`, `bon_reception`, `facture_fournisseur`, `avoir_fournisseur`. Instantané du fournisseur (code, raison sociale, SIRET ou, hors de France, numéro d'identification (`fournisseur_identifiant`, 0053, [tiers.md](tiers.md)), TVA, adresse, pays en code ISO, notre n° client), contact, objet, référence du fournisseur, livraison (date souhaitée, lieu, adresse), conditions de paiement, totaux, `document_vente_id`, `motif`, `envoye_le` ; pour une facture ou un avoir (0029) : `numero_fournisseur`, `date_reception`, `date_echeance`, `enregistre_le` |
| `documents_achat_lignes` | Lignes : `article`, `libre`, `titre`, `sous_total`, `texte`. `code` = référence chez le fournisseur ; `montant` pour la saisie rapide (7C) ; `compte_achat` (figé en 7C) ; `ligne_source_id`, `ligne_pilote_id` (suivi des réceptions et factures, 7B/7C), `ligne_vente_id` |
| `documents_achat_tva` | Récapitulatif par taux |
| `echeances_fournisseurs` (0030) | Une par facture fournisseur enregistrée : son TTC à sa date d'échéance, le moyen prévu par ses conditions. Ne se modifie pas ; retirée quand la facture est rouverte, ce que la base refuse si elle est payée |
| `paiements_fournisseurs` (0030) | Paiements (`sens` paiement) et remboursements reçus du fournisseur (`remboursement`) : numéro `PF{AAAA}-{N:5}`, date, moyen, montant, notre banque, référence (n° de chèque…), `date_debit`, `virement_id` |
| `affectations_fournisseurs` (0030) | Ce qui solde quoi : un paiement ou un avoir (crédits) sur une échéance ou un remboursement reçu (débits). Des déclencheurs refusent de dépasser chaque pièce et de mélanger deux fournisseurs ; une affectation ne se modifie pas. Un avoir imputé en payant garde ce paiement et part avec lui |
| `virements_sepa` (0030) | Fichiers pain.001 préparés : numéro `VS{AAAA}-{N:3}`, banque, date d'exécution, format, état (préparé, exporté), nombre, total, le XML et son empreinte. Exporté, il ne change plus, ni ses paiements |
| `documents_achat_fichiers` | PDF envoyés, factures des fournisseurs jointes (PDF ou image), copies du fichier reçu de la plateforme et de son rendu (`original_pdp`, `lisible_pdp`, 7E). Une version ne se modifie ni ne s'efface (déclencheurs) ; un document qui a des fichiers ne se supprime pas. Seule exception (0029, élargie par 0031) : la facture jointe et les copies d'un brouillon de facture jamais enregistré s'en vont avec lui |
| `factures_recues_pdp` (0031) | Factures reçues par la plateforme : identifiant Super PDP et environnement, type, numéro, dates, vendeur (nom, SIREN, TVA, pays), totaux, commande citée, `en_invoice` (JSON), événements ; fournisseur reconnu et facture d'achat qui l'enregistre. Ni modifiée (données reçues) ni supprimée |
| `factures_recues_fichiers` (0031) | Le fichier d'origine (CII, UBL ou Factur-X) et son rendu PDF, tels que reçus |

Unités : celles des ventes (centimes ; prix en 1/10 000 € ; quantités et pourcentages en
millièmes et centièmes). Les totaux sont calculés par `commun/calcul.rs`, comme les ventes.

Numérotation : les demandes de prix (`DP{AAAA}-{N:4}`), commandes (`CF…`) et réceptions (`BR…`)
reçoivent leur numéro **à la création**. Les factures (`FF{AAAA}-{N:5}`) et avoirs fournisseurs
(`AF{AAAA}-{N:5}`, séquence ajoutée par 0028) le reçoivent à leur premier enregistrement ; rouverts
puis réenregistrés, ils le gardent. Les séquences se règlent dans Préférences › Numérotation.

Le lien vers la vente passe par `document_vente_id` et `ligne_vente_id` (`ON DELETE SET NULL`),
pas par `liens_documents` : les écrans de vente ne connaissent que des types de vente, et une
ligne de vente retirée d'un devis ne doit pas bloquer. Les liens entre documents d'achat
(demande → commande, commande → réception…) passent par `liens_documents`.

## États

| Document | États | Actions |
|---|---|---|
| Demande de prix | brouillon → envoyée → acceptée ou refusée | Modifier, Envoyer par email, Marquer comme envoyée, Rouvrir, **Accepter et commander**, Refuser (motif), Dupliquer, Supprimer |
| Commande fournisseur | brouillon → envoyée → clôturée ou annulée | Modifier, Envoyer par email, Marquer comme envoyée, Rouvrir, **Réceptionner**, Clôturer (motif), Annuler (motif), Dupliquer, Supprimer |
| Bon de réception | brouillon → validé | Modifier, **Valider la réception**, Supprimer ; validé : **Facturer**, Rouvrir |
| Facture fournisseur | brouillon → enregistrée | Modifier, **Enregistrer la facture**, Supprimer (jamais enregistrée) ; enregistrée : **Créer un avoir**, Rouvrir |
| Avoir fournisseur | brouillon → enregistré | Modifier, **Enregistrer l'avoir**, Supprimer (jamais enregistré) ; enregistré : Rouvrir |

Règles (`achats/etats.rs`) :
- seul un brouillon se modifie ; « Rouvrir » le remet en brouillon tant qu'il n'a pas de suite ;
- un brouillon se supprime s'il n'a ni fichier archivé ni suite ;
- « Accepter et commander » passe la demande à « acceptée » et crée une commande en brouillon
  avec les mêmes lignes (`ligne_source_id`) et le lien demande → commande ;
- une commande envoyée ne s'annule plus quand elle a une suite (une réception, même en
  brouillon) ;
- « partiellement reçue » et « reçue » ne sont pas des états enregistrés : ils se calculent
  d'après les réceptions validées (voir « Réceptions »), comme les livraisons des ventes ;
- une réception validée se rouvre tant qu'aucune facture n'en est issue ;
- une commande envoyée ou clôturée offre **Facturer** tant qu'une réception validée ou une
  prestation n'est pas facturée ;
- une facture enregistrée se rouvre tant qu'aucun avoir n'en est issu et qu'elle n'est pas payée,
  même en partie ; un avoir, tant qu'il n'est ni imputé ni remboursé (plus tard aussi : aucun
  statut envoyé à la plateforme (7E), aucun export comptable (phase 10)) ; une facture ou un avoir
  qui a reçu son numéro ne se supprime plus.

## Prix et TVA d'une ligne

Un article choisi sur une ligne (`preparer_ligne_achat`) prend, chez le fournisseur du
document :
- sa **référence**, son **prix brut**, sa **remise** et son **conditionnement** dans
  `articles_fournisseurs` ;
- sinon le prix d'achat de la fiche article.

La TVA d'achat est le taux d'achat de la catégorie comptable du fournisseur
(`taux_tva_achat_id`), sinon le taux par défaut. Jamais le taux de vente de l'article : un
article vendu à 10 % peut s'acheter à 20 %.

## Commander aux fournisseurs

Sur un **devis accepté** ou une **commande client en cours**, le bouton « Commander aux
fournisseurs… » ouvre une boîte (`proposer_commandes_fournisseurs`) :
- **Ce qui se commande** : les articles simples de nature fourniture, produit ou
  sous-traitance. La main-d'œuvre et les prestations sont celles de l'entreprise.
- **Les ouvrages** donnent leurs composants : quantité du composant × quantité vendue, perte
  comprise, au millième supérieur ; un ouvrage dans l'ouvrage est développé (5 niveaux au plus).
  Un composant calculé par formule, conditionnel ou facultatif n'est pas deviné : un avertissement
  demande de l'ajouter à la main.
- **Déjà commandé** : les quantités des commandes non annulées faites pour la même ligne de vente
  et le même article sont retirées. La ligne compte avec sa « famille » (`suivi::famille_sql`) :
  la ligne de devis dont une ligne de commande client est issue, et inversement. Ce qui est
  commandé depuis le devis ne se recommande donc pas depuis la commande client tirée de ce devis.
  Quand tout est commandé, la boîte le dit.
- **Le fournisseur proposé** est le fournisseur principal de l'article, avec son prix net. Les
  autres fournisseurs de l'article suivent, puis tous les autres (prix à saisir).
- **La quantité** est arrondie au multiple supérieur du conditionnement du fournisseur choisi :
  21,6 m² vendus, par paquets de 2 m², donnent 22 m².

L'utilisateur coche les lignes, change un fournisseur ou une quantité, choisit la livraison (à
l'entreprise, ou sur le chantier si le document de vente a une adresse de chantier) et la date
souhaitée. « Créer les commandes » (`creer_commandes_fournisseurs`) crée **une commande en
brouillon par fournisseur**, dans l'ordre des lignes, avec l'objet « client – numéro du devis ».
La fiche du devis ou de la commande liste ensuite ses commandes fournisseurs (carte
« Commandes fournisseurs », avec l'avancement des réceptions), et chaque commande renvoie à son
devis. Sous chaque ligne de vente, « Fournisseur : commandé 15 u · reçu 10 u » (pour un ouvrage,
ses composants un par un) ; la commande client tirée d'un devis montre les achats du devis.

## Réceptions (7B)

**Réceptionner.** Sur une commande envoyée qui a un reste à recevoir, « Réceptionner »
(`receptionner_commande`) crée une réception en brouillon et ouvre son formulaire :
- une ligne par ligne de commande qui se reçoit, avec ce qui reste à recevoir hors réceptions
  déjà en brouillon ; chaque ligne garde sa ligne de commande (`ligne_pilote_id`, comme
  `ligne_source_id`) et sa ligne de vente ;
- l'utilisateur saisit la date de réception, le **n° du bon de livraison** du fournisseur
  (`reference_fournisseur`) et les quantités vraiment arrivées ; il retire une ligne si rien
  n'est venu, ou en ajoute une (article livré en plus, sans ligne de commande) ;
- le fournisseur ne change pas ; une ligne reçue de la commande garde son article, et sa
  quantité est positive.

**Valider la réception** (`valider_reception`) : ses quantités comptent comme reçues.
- Recevoir plus que commandé sur une ligne demande une confirmation : la première validation est
  refusée sur le champ `depassement` (« Vis : 17 reçus pour 15 commandés ») ; l'écran demande
  « Valider quand même », puis valide avec `confirmer`. Le dépassement est noté au journal.
- Une réception sans commande se saisit dans Achats › Réceptions › « Nouvelle réception ».

**Ce qui se reçoit** (`suivi::recevable_sql`) : les lignes d'article de nature fourniture,
produit ou ouvrage, et les lignes libres dont l'unité n'est ni une durée ni un forfait. La
sous-traitance, les prestations et les frais de port ne se reçoivent pas ; une commande qui n'a
que cela est « sans réception » et se facture directement (7C).

**Suivi** (`achats/suivi.rs`, rien d'enregistré) : pour chaque ligne de commande, ce qui est
reçu (réceptions validées), ce qui est en préparation (réceptions en brouillon), le reste et le
disponible pour une nouvelle réception ; l'avancement de la commande en découle :

| Avancement | Quand |
|---|---|
| Non reçue | aucune ligne à recevoir n'a été reçue |
| Partiellement reçue | une ligne au moins est entamée, pas toutes complètes |
| Reçue | chaque ligne à recevoir l'est entièrement (ou plus) |
| Rien à recevoir | la commande n'a aucune ligne qui se reçoit |

La fiche de la commande ajoute les colonnes « Reçu » et « Reste », un badge d'avancement et ses
réceptions dans « Documents liés » ; la liste des commandes, une colonne « Réception » et le
filtre « À recevoir ». Sur une réception, chaque ligne rappelle « Cdé 15 · déjà reçu 10 · reste 5 ».

**Clôturer** une commande envoyée abandonne son reste (motif demandé) : elle sort des éléments à
recevoir et ne se réceptionne plus ; son avancement reste affiché.

**Éléments à recevoir** (Achats › Documents, `/elements-a-recevoir`, déplacée de la phase 8) :
les lignes des commandes envoyées qui ne sont pas entièrement reçues, la livraison souhaitée la
plus ancienne d'abord, avec les quantités commandée, reçue, en préparation et restante, et le
montant HT restant. Une ligne est **en retard** quand la livraison souhaitée de sa commande est passée
(filtre « En retard »).

Pas de mouvement de stock à la réception : le stock (phase 8) lira les réceptions validées.

## Factures et avoirs fournisseurs (7C)

**Créer une facture** (`achats/factures.rs`), toujours en brouillon :
- **Facturer la sélection** (Achats › Réceptions, réceptions cochées) ou **Facturer** sur une
  réception : les réceptions validées, pas encore facturées, d'un même fournisseur ; une ligne par
  ligne reçue (quantité reçue, prix de la commande), un titre par réception quand il y en a
  plusieurs ; la facture est reliée aux réceptions et à leurs commandes ;
- **Facturer** sur une commande : ses réceptions validées pas encore facturées, et ses lignes qui
  ne se reçoivent pas (prestations, sous-traitance, port) pour ce qui reste à facturer ;
- **+ Nouveau › Facture fournisseur** : une facture libre.

**Saisir** (`/factures-fournisseurs/:id/modifier`) :
- le **numéro de la facture du fournisseur** (obligatoire pour l'enregistrer), sa date (la date du
  document), la date de réception, l'**échéance** : calculée d'après les conditions du fournisseur
  (sinon celles des fournisseurs, Préférences › Règlements) quand le fournisseur ou la date
  change, modifiable ;
- des **lignes facultatives** (la grille des ventes) et une **saisie rapide** : un libellé, un
  compte (classe 6 ou 2), un taux et un montant HT par ligne, pour une facture sans détail
  (carburant, téléphone, loyer) ; les deux se mélangent ; le total TTC de la facture se calcule
  en direct pour le comparer au papier ;
- **Joindre** la facture du fournisseur : un PDF ou une image (PNG, JPEG, 20 Mo au plus,
  reconnus à leur contenu), affichée à côté de la saisie et sur la fiche ; une nouvelle pièce
  devient une nouvelle version. Choisie avant le premier enregistrement, elle est jointe juste
  après ;
- une facture reprise de réceptions garde leur fournisseur.

**Contrôles face à la commande**, sur chaque ligne qui suit une ligne de commande (des signaux,
pas des refus) : « Facturé 22 en tout pour 20 reçu » (pour une prestation : pour le commandé), et
« Prix de la commande : 18,00 € net » quand le prix diffère. La commande montre ce que chaque
ligne a eu de facturé (colonne « Facturé »).

**Enregistrer la facture** (`enregistrer_facture_achat`) :
- refuse sans numéro du fournisseur, sans ligne chiffrée, ou avec un total nul ou négatif (un
  avoir se saisit comme un avoir) ;
- refuse un **doublon** (règle DGFiP G1.42) : même fournisseur, ou même SIREN, même numéro (sans
  tenir compte des espaces ni de la casse), même année ; le message nomme la facture déjà saisie ;
  un index unique de 0029 le garantit aussi ;
- donne notre numéro (gardé s'il a déjà été enregistré) et l'échéance si elle manque ;
- **fige le compte d'achat** de chaque ligne chiffrée : celui choisi en saisie rapide, sinon celui
  de l'article ou de sa famille, sinon le compte de charge du fournisseur, sinon le compte par
  défaut de la nature (achats de matières 601, de marchandises 607, sous-traitance 604) ;
- verrouille le document (un déclencheur exige numéro, numéro du fournisseur et échéance).

**Prix d'achat** (décision du 2026-12-14) : sur une facture enregistrée, chaque ligne d'article
dont le prix net diffère du prix connu chez ce fournisseur, au-delà de l'écart toléré
(Préférences › Documents › Achats, 0 % par défaut), apparaît dans « Prix d'achat différents » :
ancien et nouveau prix net, tous cochés. « Mettre à jour le prix d'achat » écrit le prix et la
remise de la facture chez ce fournisseur (`articles_fournisseurs`, date du prix = date de la
facture), et le prix d'achat de l'article quand c'est son fournisseur principal, comme la fiche
article (`catalogue::repo::mettre_a_jour_prix_fournisseur`). Un fournisseur qui ne vendait pas
encore l'article y est ajouté. Les devis, commandes et factures de vente déjà faits ne changent
pas. Le journal d'audit de la facture et de l'article le note.

**Avoir fournisseur** : « Créer un avoir » sur une facture enregistrée reprend ses lignes (à
réduire à ce qui est rendu ou remis), avec son propre numéro chez le fournisseur ; enregistré, il
reçoit `AF…`. Un avoir libre se saisit aussi. C'est un crédit chez le fournisseur, imputé sur ses
échéances en 7D. La facture d'un avoir ne se rouvre plus.

Pas d'impression ni d'email pour une facture fournisseur : c'est la pièce du fournisseur qui fait
foi.

## Paiements fournisseurs (7D)

**Échéance.** « Enregistrer la facture » crée son échéance (`achats/paiements.rs`) : son TTC à sa
date d'échéance. Les listes de factures et d'avoirs ont une colonne « Reste à payer » (« Reste à
imputer ») ; la fiche, une carte « Paiements » (ou « Imputations et remboursements ») avec ce qui
la règle.

**Factures fournisseurs à payer** (Trésorerie › Fournisseurs, `/factures-fournisseurs-a-payer`) :
les échéances qui restent dues, la plus ancienne d'abord, en retard une fois la date passée ;
totaux (reste à payer, en retard, dans les 7 jours) ; filtres « En retard » et « Dans les 7
jours » ; une colonne dit si le fournisseur a un IBAN valide.

**Payer** (« Payer la sélection… » sur des factures d'un même fournisseur, « Payer… » sur une
facture ou dans le compte du fournisseur, ou « Nouveau paiement ») :
- les factures du fournisseur, cochées et à régler (le reste dû, modifiable) ;
- ses **avoirs se déduisent d'abord**, cochés d'office quand des factures sont choisies : chaque
  avoir solde les factures dans l'ordre, le paiement règle ce qui reste (`repartirPaiement`) ;
- le moyen : virement, prélèvement ou carte (débités le jour du paiement), **chèque** (attend
  « Débité le »), **traite / LCR** (son échéance, débitée ce jour-là), espèces (sans banque) ;
  notre banque (la banque par défaut sinon), la référence (n° du chèque) ;
- le paiement est **entièrement réparti** sur des factures ; un acompte versé avant la facture
  n'est pas encore géré. Les avoirs seuls, s'ils suffisent, s'imputent sans paiement ;
- une date à venir est refusée (sauf l'échéance d'une traite).

**Chèques émis** : le filtre « Chèques à débiter » des Paiements fournisseurs ; « Débité le… » sur
le paiement saisit la date où le chèque est passé sur notre compte (le rapprochement bancaire de la
phase 10 la lira).

**Supprimer un paiement** : ses affectations partent avec lui (les avoirs déduits avec lui
redeviennent à imputer) ; refusé pour un paiement d'un virement SEPA (supprimer le virement
préparé ; exporté, il reste).

**Remboursement reçu** : sur un avoir enregistré, « Remboursement reçu… » (date, moyen, montant
jusqu'au reste de l'avoir) : le fournisseur nous rend l'argent au lieu de le déduire.

**Compte du fournisseur** (onglet « Compte » de sa fiche) : à une date choisie, ses factures et
remboursements reçus (ce qu'on lui doit), ses avoirs et nos paiements (ce qui le règle), avec le
solde après chaque mouvement ; le reste à payer à cette date (affectations jusqu'à cette date),
dont en retard, et les avoirs encore à imputer.

## Virements SEPA (7D)

« **Virement SEPA…** » sur des factures à payer cochées (un ou plusieurs fournisseurs) : la banque
qui paie (ses IBAN et BIC, Trésorerie › Banques) et la date d'exécution (aujourd'hui au plus tôt).
`achats/sepa.rs` :
- contrôle les IBAN (et BIC s'ils sont donnés) de notre banque et de chaque fournisseur ; un
  fournisseur sans IBAN valide est nommé dans le refus ;
- crée **un paiement par fournisseur** (moyen virement, daté et débité du jour d'exécution) qui
  solde ses factures ;
- construit le fichier **pain.001** avec le crate `sepa` (0.5.0, dépendance directe épinglée) :
  - format **pain.001.001.09** par défaut, **.03** pour une banque réglée ainsi (Trésorerie ›
    Banques, « Format des virements SEPA », colonne `banques.format_sepa`) ;
  - identifiant du message et du lot : le numéro du virement ; une transaction par fournisseur,
    identifiant de bout en bout = numéro du paiement ; libellé = « Facture(s) » et les numéros
    des factures chez le fournisseur (140 caractères au plus) ;
  - donneur d'ordre : la raison sociale de l'entreprise (Préférences › Société, obligatoire) ;
    noms coupés à 70 caractères, caractères hors jeu SEPA transposés selon la table EPC
    (é → e, ü → u) ;
  - **pas d'adresse postale** : le crate n'en écrit pas. Elle est facultative pour un virement dans
    l'espace SEPA européen ; la règle EPC de 2025 n'impose sa forme structurée que si une adresse
    est donnée (le plan prévoyait de l'écrire) ;
- la fiche du virement : « **Enregistrer le fichier…** » (le XML, à déposer sur l'espace de la
  banque), « **Marquer comme exporté** » (le virement et ses paiements ne changent plus, ni ne se
  suppriment), « Supprimer » tant qu'il est préparé (ses paiements partent avec lui : les factures
  redeviennent à payer).

Un virement se prépare depuis des factures à payer seulement : un paiement par virement saisi à la
main a déjà été fait à la banque.

Contrôle : le test Rust `virement_sepa_fichier_pain001` valide les fichiers .09 et .03 avec
`xmllint` et les schémas copiés du crate (`src-tauri/tests/xsd/`) ; l'e2e
`85-paiements-fournisseurs` enregistre le fichier et le relit. À faire à la main : un dépôt sur
l'espace de test d'une banque.

## Factures reçues par la plateforme (7E)

Achats › Documents › « Factures reçues » : les factures que les fournisseurs adressent à
l'entreprise par Super PDP (règles complètes dans [facture-electronique.md](facture-electronique.md)).
- « Enregistrer la facture d'achat » crée la facture (ou l'avoir) fournisseur en brouillon :
  numéro et date du fournisseur, échéance, lignes rapprochées de la commande citée (sinon saisie
  rapide d'après la TVA), liens vers la commande et ses réceptions pas encore facturées, fichier
  reçu joint. Elle s'enregistre ensuite comme toute facture (7C) : doublon, comptes, échéance.
- Le fournisseur inconnu se crée depuis une fiche préremplie ; la facture s'y rattache.
- Approuver, mettre en litige, refuser (motif et commentaire), « Paiement transmis » une fois la
  facture payée (7D) : chaque réponse part sur son bouton.
- Une facture d'achat reprise d'une facture reçue à laquelle on a répondu, ou déclarée en
  e-reporting, ne se rouvre plus ; un paiement fournisseur déclaré ne se supprime plus.
- Comptabilité (phase 10B) : chaque facture et avoir fournisseur enregistré, paiement, traite et
  virement SEPA a son écriture ([comptabilite.md](comptabilite.md)) ; une facture dont
  l'écriture est validée ne se rouvre plus.
- E-reporting des achats à l'étranger : les factures enregistrées d'un fournisseur établi hors de
  France (pas reçues par la plateforme) et leurs paiements de services, sur l'onglet « Achats à
  l'étranger » de Comptabilité › E-reporting.

## Impression

`achats/impression.rs` remplit les données du modèle `document.typ` (modèle « commande ») :
- destinataire : le fournisseur, « À l'attention de » son contact ;
- références : notre n° client, la référence du fournisseur, la date de livraison souhaitée ;
  sur un bon de réception, le n° du bon de livraison du fournisseur et la commande reçue ;
- bloc « Adresse de livraison » ;
- colonnes : référence, désignation, quantité, prix, remise, TVA, total. Une **demande de prix
  et un bon de réception s'impriment sans prix ni totaux**, et leur fiche non plus.

L'aperçu ne fige rien. Seul le PDF envoyé par email est archivé.

## Envoi par email

« Envoyer par email » réutilise la boîte d'envoi des ventes (`app-envoi-email`, avec une
`source`) :
- destinataire : l'email du contact du document, sinon le premier proposé ; les autres contacts
  du fournisseur et l'email du fournisseur sont proposés ;
- modèles livrés « Demande de prix » et « Commande fournisseur » (Paramètres › Modèles d'email),
  avec les variables `{fournisseur}`, `{notre_numero_client}`, `{livraison}` en plus des
  variables communes ;
- l'envoi part hors du verrou de la base. En cas de succès, le PDF est archivé (version
  « envoi » dans `documents_achat_fichiers`), un brouillon passe à « envoyée », et l'envoi est
  noté dans `envois_email` (`document_type` = type d'achat) et dans le journal d'audit.

L'historique des envois d'un document de vente ne montre que les types de vente
(`email::envoi::lister_types`), car un document d'achat peut avoir le même identifiant.

## Écrans et menu

| Écran | Route |
|---|---|
| Achats › Documents › Demandes de prix | `/demandes-prix`, `/demandes-prix/nouveau`, `/demandes-prix/:id`, `/demandes-prix/:id/modifier` |
| Achats › Documents › Commandes fournisseurs | `/commandes-fournisseurs` (mêmes sous-routes) ; aussi « + Nouveau › Commande fournisseur » |
| Achats › Documents › Réceptions | `/receptions` (mêmes sous-routes) ; « Facturer la sélection » |
| Achats › Documents › Factures fournisseurs | `/factures-fournisseurs` (mêmes sous-routes) ; aussi « + Nouveau › Facture fournisseur » |
| Achats › Documents › Avoirs fournisseurs | `/avoirs-fournisseurs` (mêmes sous-routes) |
| Achats › Documents › Factures reçues | `/factures-recues`, `/factures-recues/:id` ; « Créer le fournisseur » ouvre `/fournisseurs/nouveau?factureRecue=…` |
| Trésorerie › Fournisseurs › Factures fournisseurs à payer | `/factures-fournisseurs-a-payer` |
| Trésorerie › Fournisseurs › Paiements fournisseurs | `/paiements-fournisseurs`, `/paiements-fournisseurs/nouveau` (`?factures=…` ou `?fournisseur=…`), `/paiements-fournisseurs/:id` |
| Trésorerie › Fournisseurs › Virements SEPA | `/virements-sepa`, `/virements-sepa/:id` |
| Fiche fournisseur, onglet « Compte » | `/fournisseurs/:id` |
| Achats › Documents › Éléments à recevoir | `/elements-a-recevoir` |

Le formulaire part du fournisseur (`?fournisseur=12` le préremplit) ; la grille de lignes est
celle des ventes, sans les articles des catalogues fournisseurs. Clippy connaît les fiches
(« Demande de prix », « Commande fournisseur », « Bon de réception », « Facture fournisseur »,
« Avoir fournisseur », « Paiement fournisseur », « Virement SEPA », « Facture reçue ») et ne
clique jamais « Accepter et commander », « Marquer comme envoyée », « Rouvrir », « Réceptionner »,
« Valider la réception », « Facturer », « Enregistrer la facture », « Créer un avoir »,
« Joindre », « Mettre à jour le prix d'achat », « Préparer le virement », « Enregistrer le
fichier », « Marquer comme exporté », « Enregistrer la facture d'achat » ni « Envoyer au
fournisseur », qui écrivent tout de suite. Le contexte qu'il envoie compte les factures
fournisseurs en retard et à payer dans les 7 jours, et les factures reçues à traiter (des nombres
seulement).

## Tests

- Rust (`achats::tests`) : demande de prix envoyée puis acceptée en commande ; lignes, totaux,
  états, motifs, duplication et suppression ; prix et TVA du fournisseur ; commande depuis un
  devis (ouvrage développé, perte, conditionnement, déjà commandé, chantier, regroupement par
  fournisseur) ; impression et préparation de l'email d'une commande ; réceptions partielles,
  dépassement confirmé, réception rouverte puis supprimée, clôture, éléments à recevoir et
  retard, réception sans commande, impression d'une réception ; achats suivis depuis le devis et
  la commande client tirée de ce devis ; factures des réceptions et des prestations, contrôle du
  prix, saisie rapide, pièce jointe (PDF, image, rien d'autre), comptes figés, verrouillage,
  doublon, mise à jour du prix d'achat, rouverture, avoir ; facture libre en saisie rapide, son
  échéance et sa suppression avec sa pièce ; paiement partiel de deux factures avec un avoir
  déduit, dépassements refusés, chèque débité, traite, avoir remboursé, compte du fournisseur à
  deux dates, paiement supprimé, facture rouverte et réenregistrée ; virement SEPA de deux
  fournisseurs (contrôles, paiements, XML .09 et .03 validés par leurs schémas, export, suppression).
- Rust (`pdp::tests`, 7E) : factures reçues lues, reconnues, enregistrées et répondues, événements
  du compte versés aux factures reçues, achats à l'étranger en e-reporting (voir
  [facture-electronique.md](facture-electronique.md)).
- Frontend : `core/achats/achats.spec.ts` (lignes, conditionnement, accord des états, texte du
  suivi, répartition d'un paiement), menu, Clippy.
- e2e `81-achats-commandes` : demande de prix saisie, envoyée, acceptée en commande ; devis
  accepté, « Commander aux fournisseurs… » (conditionnement, fournisseur principal, chantier),
  rien à commander une deuxième fois ; fiche de la commande, aperçu PDF, email au contact avec
  le PDF, commande envoyée et verrouillée ; réception partielle avec son bon de livraison,
  éléments à recevoir, reliquat reçu en trop après confirmation, commande reçue, commandé et
  reçu sur le devis, liste des réceptions.
- e2e `83-factures-fournisseurs` : réception cochée puis « Facturer la sélection », numéro du
  fournisseur, prix payé différent, transport en saisie rapide, total en direct, facture jointe
  affichée ; enregistrée (FF…, comptes figés), prix d'achat mis à jour ; doublon refusé ; facture
  de carburant avec sa pièce choisie avant le premier enregistrement ; avoir (AF…) ; listes.
- e2e `85-paiements-fournisseurs` : facture cochée, « Payer la sélection… » par chèque avec
  l'avoir déduit, « Débité le » ; virement SEPA de deux fournisseurs, fichier enregistré et relu,
  exporté ; compte du fournisseur soldé ; remboursement reçu sur un avoir ; liste des paiements.
- e2e `94-factures-recues` : deux factures reçues, l'une enregistrée en facture d'achat puis
  approuvée, l'autre d'un fournisseur créé depuis sa fiche préremplie puis refusée ; une facture
  inconnue lue à l'actualisation des statuts ; un achat allemand déclaré en e-reporting.
