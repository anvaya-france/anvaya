# Facture électronique : la réforme dans anvaya (phase 12)

La réforme de la facturation électronique, telle qu'anvaya l'applique : quelles factures passent
par la plateforme agréée, lesquelles relèvent de l'e-reporting, et ce que le Factur-X doit porter
pour être accepté. Le format lui-même (correspondance EN 16931, catégories de TVA, choix
français) est décrit dans [facturx.md](facturx.md).

Plateforme : **Super PDP** seulement (décision du 2026-12-14), dans `src-tauri/src/pdp/`.

## Dates

| Date | Ce qui change |
|---|---|
| 1er janvier 2020 | Factures au secteur public : électroniques pour toutes les entreprises (Chorus Pro) |
| 1er septembre 2026 | Réception obligatoire pour toutes les entreprises. Nouvelles mentions sur les factures : SIREN du client, catégorie de l'opération, option pour la TVA sur les débits, adresse de livraison si elle diffère |
| **1er septembre 2027** | Les petites entreprises **émettent** leurs factures aux entreprises françaises par une plateforme agréée et transmettent leur **e-reporting** (`pdp::circuit::OBLIGATION_EMISSION`) |

Depuis l'étape 7E, les factures que les fournisseurs adressent à l'entreprise arrivent dans
**Achats › Documents › Factures reçues** (voir « Réception des factures des fournisseurs »).

## Circuit d'une facture ou d'un avoir

Le circuit se **calcule** à partir des données du client figées sur le document (type, numéro de
TVA, pays de l'adresse de facturation, sinon pays d'établissement du client figé (`client_pays`,
[tiers.md](tiers.md)), catégorie de TVA de la catégorie comptable). Il n'est pas
enregistré, car une facture émise est verrouillée. Une fiche client modifiée après l'émission ne
change donc pas le circuit d'une facture émise.

Code : `pdp/circuit.rs`, fonction `circuit()`. Le champ `circuit` de `DocumentDetail` est rempli
pour les factures et les avoirs.

| Circuit | Client | Ce que la loi demande |
|---|---|---|
| `b2b` | Entreprise établie en France ; association ou copropriété **avec** numéro de TVA | Facture électronique par la plateforme |
| `b2g` | Collectivité, organisme public | Facture électronique par la plateforme |
| `b2c` | Particulier (même à l'étranger) ; association ou copropriété **sans** numéro de TVA | E-reporting de la vente (et du paiement des services) |
| `international` | Entreprise hors de France : pays de facturation étranger, ou catégorie comptable « Union européenne » (K) ou « Export » (G) | E-reporting de la facture (et du paiement des services) |

La fiche de la facture affiche le circuit à côté de l'état :
- « Facture électronique » pour `b2b` et `b2g` ;
- « Facture électronique à transmettre » en ambre, tant qu'une facture émise n'a pas été transmise ;
- « E-reporting » pour `b2c` et `international`.

Une bulle d'aide explique ce que la loi demande.

### État auprès de la plateforme

Pour une facture ou un avoir émis du circuit `b2b` ou `b2g`, `DocumentDetail.plateforme` donne
l'état de sa transmission la plus récente qui a abouti (`circuit::etat_plateforme`, d'après
`transmissions_pdp`). Un envoi qui a échoué sur le poste ne compte pas comme une transmission.

| État | Événements |
|---|---|
| `non_transmise` | Aucune transmission, ou seulement des échecs d'envoi |
| `en_cours` | Déposée, en cours d'acheminement, sans réponse définitive |
| `acceptee` | fr:203 mise à disposition, fr:204 à fr:206, fr:209, fr:211, `api:accepted` |
| `refusee` | fr:210 refusée par le client |
| `rejetee` | fr:213 ou fr:501, ou un rejet technique |
| `encaissee` | fr:212 |
| `avoir_interne` | Avoir d'annulation, jamais transmis, d'une facture refusée ou rejetée (voir « Refus et rejet ») |

Les listes Factures et Avoirs portent aussi le circuit et l'état (`DocumentResume`), calculés en une
requête pour toute la liste (`circuit::etats_plateforme`).

## Règles françaises dans le Factur-X

Elles s'ajoutent aux règles EN 16931 (voir [facturx.md](facturx.md)) et ont été vérifiées par le
validateur de Super PDP (règles BR-FR du flux 2).

- **SIREN du client** (BT-47, schéma 0002) : obligatoire à l'émission d'une facture ou d'un avoir
  `b2b`/`b2g`. Sans SIRET valide, l'émission est refusée, et le brouillon l'annonce dans ses
  avertissements. Il sert aussi d'adresse électronique de l'acheteur, `0225:SIREN` (BT-49 ;
  BR-FR-12, BR-FR-22). Pour les autres circuits, le SIRET reste conseillé ; un client établi hors
  de France n'en a pas : son numéro d'identification du pays tient lieu de BT-47, sans schéma
  ([tiers.md](tiers.md)).
- **Adresse électronique du vendeur** (BT-34) : `0225:SIREN` de l'entreprise (BR-FR-13, BR-FR-21).
- **Catégorie de l'opération** (BT-23) : B (biens), S (services) ou M (mixte), suivie de 1, ou de 4 pour la
  facture définitive qui déduit des acomptes. Les codes possibles sont listés par BR-FR-08.
- **Option pour la TVA sur les débits** : BT-8 vaut 3, « date de la facture » (dans le XML CII,
  `DueDateTypeCode` 5), quand l'entreprise a choisi l'option (Préférences › Société) et que la
  facture porte sur des services, seuls ou mêlés à des biens. La TVA sur les biens est due à la
  livraison, d'où rien pour une facture de biens. La mention imprimée « Option pour le paiement
  de la taxe d'après les débits » est inchangée.
- **Adresse de livraison** (BG-15) : l'adresse du chantier, quand elle diffère de l'adresse de
  facturation. La comparaison ignore la casse et les espaces ; le pays est comparé par son code.
  Pour une livraison intracommunautaire, une adresse de livraison est toujours donnée (règle
  BR-IC-12).
- **Notes obligatoires** pour `b2b`/`b2g`, avoirs compris (BR-FR-05), chacune une seule fois
  (BR-FR-06) :
  - PMD, pénalités de retard ;
  - PMT, indemnité forfaitaire de 40 € ;
  - AAB, escompte ou son absence.

  Les textes sont ceux des mentions imprimées ; à défaut, ceux de Préférences › Documents ; à
  défaut encore, un texte par défaut (« Pas d'escompte pour paiement anticipé. »). Sur l'avoir,
  ces notes ne s'impriment pas : elles ne figurent que dans le XML.
- **Franchise en base** : la mention cite l'article 293 B du CGI. La citation du CIBS sera
  ajoutée quand la rédaction officielle sera connue ; l'article du CGI reste accepté jusqu'en
  juin 2028.

Les factures `b2c` et `international` ne passent pas par la plateforme. Le validateur y signale
BR-FR-05 (pas de note PMT pour un particulier) et BR-FR-12 (pas de SIREN). C'est attendu : ces
règles ne visent que les factures du flux 2.

## Transmettre et suivre (étape 12B)

L'envoi reste manuel (décision du 2026-12-14) : anvaya rappelle ce qui est à transmettre et suit
les statuts, sans rien envoyer de lui-même.

### Rappels

- **Fiche** d'une facture ou d'un avoir émis `b2b`/`b2g`, un bandeau :
  - bleu avant l'obligation : « À partir du 1er septembre 2027… peut déjà l'être » ;
  - ambre quand la transmission est obligatoire : document daté du 1er septembre 2027 ou après,
    et toujours pour un organisme public (électronique depuis 2020) ;
  - rose après un refus ou un rejet, avec le motif donné par la plateforme ;
  - gris pour un avoir interne.

  Le bandeau propose « Envoyer via PDP… », ou l'avoir d'annulation et la facture corrigée.
- **Émission** : une notification rappelle la transmission, avec « Envoyer via PDP ».
- **Email** : pour une entreprise ou un organisme public, la boîte d'envoi précise que l'email
  n'est qu'une copie de la facture électronique (une information avant l'obligation).
- **Listes Factures et Avoirs** : colonne « Plateforme » (« À transmettre », « En cours »,
  « Rejetée », « Refusée par le client », « Acceptée », « Encaissée », « Avoir interne »,
  « E-reporting ») et filtre « À transmettre ».

### Page « Factures à transmettre »

Ventes › Suivi › Factures à transmettre (`/factures-a-transmettre`, `pdp::suivi::a_transmettre`).
Elle liste les factures et avoirs émis `b2b`/`b2g` qui ne sont pas encore acceptés : à
transmettre, en cours, rejetés, refusés. Une facture refusée ou rejetée déjà annulée par son avoir
interne en sort.

- Colonnes : numéro, date, client (entreprise ou organisme public), total TTC, état, jours depuis
  la date, dernier statut ou motif. Filtres : « À transmettre », « En cours », « Rejetées »,
  « Refusées par le client ».
- **Transmettre la sélection** : seuls les documents « À transmettre » partent, un après l'autre,
  par la même commande que la boîte « Envoyer via PDP » (`envoyer_document_pdp`, réseau hors du
  verrou de la base). Une barre de progression avance, et un échec n'arrête pas les suivants. Le
  résultat de chaque envoi s'affiche (transmis, ou le message de la plateforme).

### Actualiser les statuts

`actualiser_statuts_pdp` lit `GET /v1.beta/invoice_events` sans `invoice_id` : les événements de
toutes les factures du compte en un appel.
- Il reprend après le dernier événement lu (`starting_after_id`). Ce curseur est gardé dans les
  préférences (`pdp.curseur_evenements`), avec le Client ID et l'environnement : un autre compte
  repart du début.
- Il lit par pages de 1 000 tant que `has_after`, 50 pages au plus.
- Chaque événement rejoint la transmission de sa facture dans le même environnement (bac à sable
  ou production). Un événement déjà connu est ignoré.
- Les changements d'état sont notifiés : chaque refus ou rejet (trois au plus), le reste en un
  message.

L'actualisation se lance par le bouton de la page, et d'elle-même à l'ouverture des listes Factures
et Avoirs, de cette page, ou d'une fiche « en cours » : au plus toutes les deux minutes, et
seulement si Super PDP est configuré. Rien ne tourne en tâche de fond.

### Refus et rejet

Les spécifications externes de la DGFiP (v3.2 du 30/04/2026, § 3.6.4, sous le tableau 8 des
statuts) disent : « Dans les cas des statuts « Refusée » ou « Rejetée », le fournisseur doit
procéder à une annulation comptable (avoir interne). Cette opération ne doit pas générer de flux de
données réglementaires (F1) au PPF. »

Dans anvaya :
1. Le bandeau rose propose « Annuler par un avoir… », qui ouvre l'avoir d'annulation. Le
   formulaire précise qu'il s'agira d'un avoir interne.
2. Cet avoir d'annulation, jamais transmis, d'une facture refusée ou rejetée a l'état
   `avoir_interne`. Il n'a pas l'action « Envoyer via PDP » et n'entre pas dans le suivi. La
   facture annulée en sort.
3. La facture corrigée s'établit depuis le document d'origine (devis, commande), ou en nouvelle
   facture, avec un nouveau numéro : une facture émise ne change jamais.

Un rejet `api:invalid` de Super PDP (le document n'a jamais quitté la plateforme) est traité de
la même façon : le Factur-X figé ne peut pas être renvoyé tel quel.

### Secteur public

L'API de Super PDP ne dit pas si elle achemine les factures `b2g` vers Chorus Pro. Les factures
aux organismes publics ont les mêmes rappels que celles aux entreprises. L'acheminement est à
vérifier en bac à sable (étape 12D).

## E-reporting et statut « Encaissée » (étape 12C)

Comptabilité › États › E-reporting (`/e-reporting`, `pdp/ereporting.rs`). Ce qui est à déclarer
se calcule depuis les factures émises et les encaissements ; rien ne s'écrit avant la
transmission (décision : revoir, puis transmettre par lots).

### Ce qui se déclare

| Élément | Quand | Montants | Super PDP |
|---|---|---|---|
| Statut « Encaissée » (fr:212) | Encaissement d'une facture `b2b`/`b2g` déjà transmise | Montant encaissé TTC par taux (code MEN, règle G7.45) | `POST /v1.beta/invoice_events` |
| Vente à un particulier | Facture ou avoir `b2c` : une transaction par catégorie | Base HT et TVA par taux ; un avoir en négatif | `POST /v1.beta/b2c_transactions` |
| Paiement d'un particulier | Encaissement d'une facture `b2c` | TTC par taux | `POST /v1.beta/b2c_payments` |
| Facture internationale | Facture ou avoir `international` | Données du Factur-X (voir plus bas) | `POST /v1.beta/b2bint_invoices` |
| Paiement international | Encaissement d'une facture `international` | TTC par taux | `POST /v1.beta/b2bint_payments` |
| Achat à l'étranger (7E) | Facture ou avoir fournisseur enregistré d'un fournisseur établi hors de France, pas reçu par la plateforme | Base HT et TVA par taux (`direction` « in ») | `POST /v1.beta/b2bint_invoices` |
| Paiement d'un achat à l'étranger (7E) | Paiement fournisseur affecté à une telle facture | TTC par taux, `role_code` BY | `POST /v1.beta/b2bint_payments` |

Seuls partent des montants et les identifiants d'entreprise ; jamais le nom ni l'adresse d'un
particulier. Super PDP accepterait aussi la facture d'un particulier entière (il en tirerait
l'e-reporting lui-même) : anvaya ne l'envoie pas, pour ne pas confier de données personnelles
inutiles à la plateforme.

### Règles

- **Paiements** : pour des services seulement, hors autoliquidation (catégorie AE) et hors option
  pour la TVA sur les débits (spécifications DGFiP v3.2, note 119).
  - La part des services de chaque taux vient des lignes du document de référence : la facture,
    la facture d'origine d'un avoir, le contrat d'une facture d'acompte
    (`emission::parts_services`).
  - Comptent comme biens : les articles fourniture ou produit, les lignes libres d'une unité qui
    se livre (ni temps, ni forfait) et l'éco-contribution. C'est la même règle que la catégorie de
    l'opération.
- **Date d'un paiement** : celle de l'encaissement. Un chèque compte à sa remise en banque validée
  (note 125) ; d'ici là, il est « En attente ». Un avoir imputé ou un écart n'est pas un
  encaissement.
- **Statut « Encaissée »** : il attend que la facture soit transmise dans le même environnement, et
  ne part pas pour une facture refusée ou rejetée.
- **Catégories des ventes à un particulier** (règle G1.68) :
  - TLB1 biens et TPS1 services, répartis par taux comme les paiements ;
  - TNT1 quand la catégorie de TVA est G, K ou O (pas de TVA française) ;
  - TMA1 (régime de la marge) n'est pas géré par anvaya ;
  - en franchise, TLB1 et TPS1 à 0 %.
- **Option pour la TVA sur les débits** : les transactions TPS1 portent `tax_due_date_type_code` 3
  (date de la facture) ; aucun paiement ne se déclare.
- **Facture internationale** : tirée du modèle EN 16931 du Factur-X (`facturx::modele`) :
  - numéro, type (380, 381, 386), dates et notes ;
  - processus (BT-23), avec le profil `urn.cpro.gouv.fr:1p0:ereporting` (règle S1.12) ;
  - vendeur (pays, SIREN 0002, TVA) et acheteur (pays, TVA) ;
  - totaux, ventilation de TVA avec ses motifs d'exonération, factures d'origine, date de
    livraison ;
  - exigibilité (UNTDID 2005) : 3 avec l'option sur les débits, 35 pour des biens, 432 pour des
    services.
- **Achats à l'étranger** (7E, l'entreprise déclare en tant qu'acheteur, `pdp/ereporting.rs`) :
  - fournisseur établi hors de France : pays de son adresse, catégorie comptable « Union
    européenne » ou « Export hors UE » (K, G), ou numéro de TVA étranger ;
  - une facture reçue par la plateforme n'est pas déclarée (la plateforme a déjà ses données) ;
  - données : numéro du fournisseur, date, type (380 ou 381), vendeur (pays, TVA), acheteur
    (SIREN 0002, TVA), totaux et TVA par taux avec la catégorie du fournisseur ou du taux ;
    processus B1 (biens), S1 (services) ou M1 ; jamais le nom du fournisseur ;
  - biens : lignes fourniture ou produit, et comptes 60 sauf 604 (prestations) ; le reste est
    service ;
  - paiements : la part des services sur les taux de catégorie S seulement (rien pour
    l'autoliquidation ni une opération exonérée), hors option sur les débits ; le montant payé se
    répartit sur les taux au prorata du TTC ;
  - une fois déclarée, la facture d'achat ne se rouvre plus et un paiement déclaré ne se
    supprime plus.
- **Paiement rejeté après sa déclaration** (chèque impayé, virement rappelé) :
  - un paiement de particulier ou international se régularise par le même paiement en négatif
    (clé `…:annulation`) ;
  - un statut « Encaissée » ne se retire pas : l'élément « À régulariser » le signale et ne part
    pas.

### Périodes et dates limites

D'après le tableau 13 des spécifications DGFiP (v3.2) ; la date limite est celle du dépôt à la
plateforme.

| Régime | Ventes et factures | Paiements |
|---|---|---|
| Réel normal mensuel | Par décade : le 20 (1er au 10), le dernier jour du mois (11 au 20), le 10 du mois suivant (21 à la fin) | Au mois, le 10 du mois suivant |
| Réel normal trimestriel | Au mois, le 10 du mois suivant | Au mois, le 10 du mois suivant |
| Réel simplifié | Au mois, le dernier jour du mois suivant | Au mois, le dernier jour du mois suivant |
| Franchise en base | Au bimestre civil (janvier-février…), le dernier jour du mois suivant | Idem |

Le régime se choisit en haut de la page. Il est gardé dans `societe.regime_declaration` (migration
0027) ; la franchise se lit dans `regime_tva` (Préférences › Société). Il est aussi transmis à
Super PDP (`PATCH /v1.beta/companies`, `vat_regime` et `has_vat_on_debits`) : la plateforme
regroupe les données et les envoie à l'administration selon ce calendrier. Depuis sa version 1.37,
elle accepte une donnée après la fin de sa période ; elle part alors avec la suivante.

### Transmettre

- La page montre un mois à la fois, en cinq onglets : « Encaissements (212) », « Ventes aux
  particuliers », « Paiements de particuliers », « International » et « Achats à l'étranger »
  (7E). En tête : ce qui reste à
  transmettre, la prochaine date limite, ce qui est en retard et ce qui est transmis.
- « Transmettre la sélection » envoie chaque élément par un appel, hors du verrou de la base.
- Chaque tentative s'écrit dans `declarations_pdp` avec les données envoyées (une ligne ne change
  ni ne se supprime une fois transmise). Une seule transmission réussie par élément et par
  environnement ; un élément transmis ne repart jamais, un élément refusé peut repartir.
- Un clic sur une ligne montre les données envoyées, ou qui le seront. « Aperçu de la
  plateforme » affiche ce que Super PDP enverra pour la période (`GET
  /v1.beta/ereportings/preview`, XML) ; depuis l'onglet « Achats à l'étranger », du côté de
  l'acheteur (`role_code=BY`).
- La fiche d'une facture (onglet Règlements) liste ses déclarations et leur état.

### Points ouverts

- Paiements en franchise en base : le tableau 13 prévoit des périodes de paiement pour la
  franchise. anvaya déclare les paiements de services à 0 % ; à confirmer.
- Règle G1.47 (annexe 7) : une entreprise en franchise sans numéro de TVA « pourra utiliser » la
  catégorie Z plutôt que E. L'échantillon `22-franchise-entreprise` (catégorie E, SIREN en
  référence fiscale, à une entreprise) est accepté sans réserve par le validateur de Super PDP et
  par Mustang (2026-12-14) : anvaya garde E.

## Réglages, réception et aide (étape 12D)

- **Préférences › Facture électronique**, section « La réforme pour votre entreprise » :
  - les dates (réception depuis le 1er septembre 2026, émission et e-reporting au 1er septembre
    2027) et le nombre de jours restants ;
  - le régime de TVA, comme sur la page E-reporting (`lire_regime_pdp`,
    `enregistrer_regime_pdp`), transmis à Super PDP avec l'option sur les débits ;
  - l'adresse de réception `0225:SIREN` : « Vérifier mon adresse de réception » interroge
    l'annuaire avec le SIREN de l'entreprise (`verifier_reception_pdp`, `GET
    /v1.beta/french_directory/entries`) et dit si elle est inscrite et active. Les factures reçues
    arrivent dans Achats › Factures reçues depuis l'étape 7E (lien), et restent sur le portail
    Super PDP.
- **Clippy** :
  - guides hors ligne « Facture électronique : configurer Super PDP », « Suivre les factures
    transmises » (`/factures-a-transmettre`) et « E-reporting : déclarer ventes et
    encaissements » (`/e-reporting`) ;
  - suggestions propres à ces deux pages ;
  - le contexte envoyé à Gemini compte les factures à transmettre ou à corriger et les éléments
    d'e-reporting à transmettre, avec la prochaine date limite et le régime choisi ou non : des
    nombres et une date, jamais un numéro, un nom ni un montant.
- **Fausse plateforme pour les tests de bout en bout** (`e2e/superpdp-factice.mjs`) : `run.mjs` la
  démarre et passe son adresse par `ANVAYA_SUPERPDP_API_URL`, lue par les versions de
  développement seulement. Rien ne part vers la vraie plateforme pendant les tests. Elle garde les
  factures déposées et leurs événements ; un scénario ajoute un statut (acceptée, refusée…). Depuis
  l'étape 7E, elle sert aussi des factures reçues (`ajouterFactureRecue` : données, fichier CII ou
  Factur-X, rendu PDF) et garde les statuts que l'acheteur y répond.

## Réception des factures des fournisseurs (étape 7E)

Achats › Documents › « Factures reçues » (`/factures-recues`), `pdp/reception.rs`, migration
0031. Les règles des factures d'achat elles-mêmes sont dans [achats.md](achats.md).

### Lecture

- `GET /v1.beta/invoices?direction=in&order=asc`, données dépliées (`expand[]` : `en_invoice`,
  vendeur, acheteur, lignes, TVA, paiement, notes, `events`), page après page, après la dernière
  facture lue : un curseur propre, `pdp.curseur_factures_recues`, par compte et environnement.
- Pour chaque nouvelle facture : le fichier d'origine (`format=original` : CII, UBL ou Factur-X)
  et, s'il n'est pas déjà un PDF, son rendu lisible (`format=factur-x`, facultatif : la facture est
  gardée sans lui). Les téléchargements se font hors du verrou de la base.
- Gardés tels quels, sans modification ni suppression possible (déclencheurs) :
  `factures_recues_pdp` (données lues, `en_invoice` en JSON, événements) et
  `factures_recues_fichiers` (original et rendu, avec leur empreinte). Montants en centimes, comme
  la facture les donne.
- Quand : « Actualiser » sur la page ; à l'ouverture des factures reçues, des factures
  fournisseurs et des factures à payer (au plus toutes les deux minutes, seulement si Super PDP
  est configuré) ; et quand « Actualiser les statuts » rencontre une facture inconnue.
- **Correctif du curseur partagé (12B)** : les événements du compte d'une facture qui n'est pas
  dans `transmissions_pdp` se perdaient, le curseur passant au-delà. Ils vont désormais aux
  factures reçues ; une facture inconnue déclenche une lecture des factures reçues, qui relit
  tout son historique.

### Fournisseur et commande

- Reconnu à l'arrivée, puis à chaque lecture de la liste : un fournisseur déjà rattaché à ce
  SIREN par une facture reçue, sinon celui dont le SIRET (ou le numéro de TVA français) porte ce
  SIREN, sinon celui qui a ce numéro de TVA (étranger). Les fournisseurs archivés sont ignorés.
- Inconnu : « Créer le fournisseur » ouvre sa fiche préremplie (`fournisseur_propose_pdp` : nom,
  SIRET s'il est donné et valide, TVA, adresse, contact, IBAN et BIC valides). Une fois créé, la
  facture (et les autres de ce SIREN) s'y rattache.
- La commande citée (BT-13) est retrouvée parmi nos commandes fournisseurs de ce fournisseur par
  son numéro.

### Enregistrer la facture d'achat

« Enregistrer la facture d'achat » crée une facture fournisseur en brouillon (un avoir pour le
type 381 et ses variantes), à vérifier puis enregistrer comme toute facture (7C) :
- numéro et date du fournisseur, reçue le, échéance de la facture ;
- lignes : référence, désignation, quantité, prix net (base de prix comprise), TVA ; rapprochées
  des lignes de la commande citée par la référence du fournisseur, sinon par la désignation (ligne
  suivie, article) ; une ligne dont quantité × prix ne donne pas le montant garde son montant ;
  remises et frais de pied de facture en lignes de montant ;
- si les totaux ne concordent pas, ou sans lignes : saisie rapide d'après le récapitulatif de TVA
  (une base HT par taux) ;
- liée à la commande citée et à ses réceptions validées pas encore facturées ; un avoir, à la
  facture d'origine (BG-3) si elle est enregistrée ;
- le fichier d'origine et le rendu copiés (`original_pdp`, `lisible_pdp`) : la fiche de la
  facture d'achat les affiche ; supprimer le brouillon retire les copies, la facture reçue redevient
  à traiter ;
- un taux de TVA inconnu d'anvaya arrête l'opération avec un message.

### Répondre

Rien ne part tout seul : chaque réponse part sur son bouton (`POST /v1.beta/invoice_events`), puis
l'événement rendu par la plateforme rejoint l'historique.

| Réponse | Statut | Quand | Contenu |
|---|---|---|---|
| Approuver | fr:205 | Pas refusée, pas déjà approuvée | Commentaire facultatif |
| Mettre en litige… | fr:207 | Pas refusée | Motif de la liste et commentaire obligatoires |
| Refuser… | fr:210 | Ni approuvée ni enregistrée en facture d'achat | Motif de la liste et commentaire obligatoires (G7.08, G7.25), aucune pièce jointe (G7.49) ; confirmation, définitif |
| Paiement transmis | fr:211 | Facture d'achat enregistrée entièrement payée (7D) | Montant payé TTC par taux (code MEN) |

- Motifs : ceux de l'annexe 7 qui servent entre entreprises (montant, calcul, taux de TVA, prix,
  remise, quantité, article, livraison incomplète, qualité, références, contrat, justificatif,
  mode de paiement, coordonnées bancaires, adresse, SIRET, destinataire, émetteur, transaction
  inconnue, doublon, non conforme, autre).
- État : refusée si fr:210, paiement transmis si fr:211 ou fr:212, sinon la dernière réponse
  (fr:205 et 206 approuvée, fr:207 et 208 en litige), sinon enregistrée, sinon à traiter. Les
  réponses données sur le portail comptent aussi.
- On ne répond qu'aux factures de l'environnement où l'on travaille (bac à sable ou production).
- Une facture d'achat reprise d'une facture reçue à laquelle on a répondu ne se rouvre plus.
- Clippy compte les factures reçues à traiter (un nombre).

## Vérifier

- `cargo test facturx_regles_francaises` vérifie :
  - l'adresse du chantier, l'option sur les débits et les trois notes, une fois chacune, sur une
    facture et sur son avoir à une entreprise ;
  - qu'une facture de biens n'a pas d'option sur les débits ;
  - qu'un particulier n'a ni état auprès de la plateforme ni indemnité de 40 €.
- `cargo test facturx_refus` vérifie le refus d'une facture à une entreprise sans SIRET et
  l'avertissement sur le brouillon.
- `cargo test circuit` couvre le tableau des circuits et les états d'après les événements.
- `cargo test pdp::tests` (étape 12B, fausse plateforme locale) :
  - suivi : non transmise, en cours, acceptée, particulier exclu ;
  - un rejet reçu une seule fois, même relu, et ignoré dans un autre environnement ;
  - l'avoir interne, sans « Envoyer via PDP », et les listes ;
  - le curseur, propre au compte et à l'environnement ;
  - les événements de toutes les factures sur deux pages, puis rien de neuf ;
  - un envoi par lots avec un échec.
- Tests TypeScript : `rappelPlateforme`, `badgeCircuit`, `transmissionObligatoire`,
  `messageChangement`.
- `cargo test pdp::tests` (étape 12C) :
  - les périodes de chaque régime, fins d'année et de bimestre comprises ;
  - les ventes d'un particulier (biens et services sur deux taux, données envoyées vérifiées), son
    paiement (part des services), l'avoir en négatif, l'option sur les débits ;
  - un chèque déclaré à sa remise, transmis une seule fois (environnement compris), puis
    régularisé après son rejet ;
  - le statut « Encaissée » qui attend la facture, ses données, les biens et l'autoliquidation
    exclus, le rejet à régulariser ;
  - la facture internationale (sans valeur nulle) ;
  - le régime transmis à la plateforme.
- Tests TypeScript : `resumeEreporting`, `texteMontants`.
- `cargo test pdp::tests` (étape 7E) :
  - trois factures lues avec leurs fichiers (CII et rendu, Factur-X seul), le curseur, la
    relecture sans rien de neuf ; les requêtes (données dépliées, jeton) ;
  - fournisseur reconnu par SIRET ou TVA, puis créé d'après sa fiche proposée et rattaché ;
    factures reçues inaltérables ;
  - saisie rapide d'après la TVA, brouillon supprimé puis facture avec lignes rapprochées de la
    commande, fichiers copiés, liens, enregistrée ;
  - refus (motif et commentaire exigés, corps envoyé, définitif), approbation (facture d'achat
    qui ne se rouvre plus), « Paiement transmis » une fois payée (MEN) ;
  - événements du compte versés aux factures reçues, facture inconnue signalée ;
  - états d'après les événements ;
  - achats à l'étranger : fournisseur allemand de services et de l'UE (K), fournisseur français
    exclu, données envoyées, paiement des services seulement, transmission gardée avec le
    document d'achat, paiement déclaré qui ne se supprime plus, option sur les débits.
- `cargo test clippy::` : les compteurs de la facture électronique dans le contexte de Clippy, et
  leur phrase dans les consignes envoyées à Gemini. Tests TypeScript : les guides hors ligne de la
  phase 12.
- Scénario de bout en bout `93-facture-electronique`, contre la fausse plateforme :
  - réglages : connexion au bac à sable, régime transmis, adresse de réception ;
  - deux factures à une entreprise transmises par lots, puis acceptée pour l'une et refusée avec
    motif pour l'autre ;
  - la refusée annulée par un avoir interne ;
  - statut « Encaissée » de la facture payée par virement, vente et paiement d'un particulier
    avec les montants reçus par la plateforme et sans son nom ;
  - les déclarations dans l'onglet Règlements.
- Scénario de bout en bout `94-factures-recues` (étape 7E), contre la fausse plateforme :
  - « Actualiser » : deux factures, fournisseur reconnu ou à créer, fichiers téléchargés ;
  - fiche (lignes, rendu PDF, commande citée), facture d'achat préparée, enregistrée, approuvée ;
  - fournisseur créé depuis sa fiche préremplie, refus avec motif et commentaire ;
  - une facture inconnue dans les événements du compte lue par « Actualiser les statuts » ;
  - un achat à un fournisseur allemand transmis depuis l'onglet « Achats à l'étranger ».
- À faire à la main avec un compte bac à sable Super PDP (pas de compte dans les tests) :
  - une facture transmise et suivie jusqu'à « Déposée » ;
  - « Actualiser les statuts » ;
  - une vente et un paiement de particulier déclarés, l'aperçu de la plateforme ;
  - l'adresse de réception ;
  - l'acheminement d'une facture `b2g` ;
  - (7E) une facture envoyée par une autre entreprise du bac à sable, lue dans « Factures
    reçues », enregistrée, puis approuvée ou refusée.
- `npm run verifier:facturx:pdp` (réseau) :
  - produit les échantillons, dont `18-entreprise-chantier`, `19-avoir-entreprise`,
    `20-collectivite` et `21-tva-debits` ;
  - les envoie au validateur public de Super PDP (`POST /v1.beta/validation_reports`, sans compte) ;
  - lit `circuits.json`, écrit par le test Rust, et ne retient les règles BR-FR que pour `b2b`
    et `b2g`.

  Le 2026-12-14 : 17/17 acceptés, dont les 10 factures `b2b`/`b2g` sans aucune règle BR-FR en
  échec. Avant l'étape 12A, 3 sur 13 seulement l'étaient. Depuis l'étape 12C, 18/18 avec
  `22-franchise-entreprise`.
- `npm run verifier:facturx` (Mustang) : 17/17 valides.

## Sources

- Tableau des données de facture de la DGFiP (dates d'application des mentions, BT-8 pour
  l'option sur les débits, BT-23, BT-47, BG-15).
- Règles du flux 2 de la FNFE, schematron « BR-FR-Flux2-Schematron-CII » v1.4.0.04 (BR-FR-05,
  06, 08, 10 à 13, 21 à 23).
- API Super PDP v1.42.0.beta (`https://api.superpdp.tech/openapi/superpdp.json`).

## Suite

La phase 12 est faite (voir `plan.md`), et la réception des factures des fournisseurs avec l'étape
7E.
