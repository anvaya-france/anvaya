# Conformité anti-fraude (article 286-I-3° bis du CGI)

Cette page décrit comment anvaya tient les données de ses ventes et de ses encaissements pour
satisfaire aux quatre conditions de la loi : **inaltérabilité, sécurisation, conservation,
archivage** (doctrine BOI-TVA-DECLA-30-10-30, version du 25/03/2026). Elle s'adresse à
l'éditeur, aux développeurs et, sur demande, à l'administration fiscale.

**État :** les sept étapes sont faites (phase F de [plan.md](../plan.md)). La version 1.0.0, mise sur
le marché le 22/12/2026, est la première couverte par l'attestation de l'éditeur ; les versions
0.x ne le sont pas.

| Étape | Contenu | État |
|---|---|---|
| F1 | Encaissements inaltérables : annulation, correction, rejet, jamais de suppression | Fait (migration 0047) |
| F2 | Journal scellé : chaîne, signature, opérateur, vérification | Fait (migration 0048) |
| F3 | Témoin hors de la base, restauration tracée | Fait (migration 0049) |
| F4 | Totaux de période, clôtures automatiques, archives fiscales | Fait (migration 0050) |
| F5 | Société d'essai, build officiel, règle de version | Fait (migration 0051) |
| F6 | Documentation complète, attestation, dossier de preuves | Fait : documentation, attestation relue ([attestation-relecture.md](attestation-relecture.md)), scénario e2e `99zzz-conformite` ; l'éditeur signe l'attestation de la version 1.0.0 |
| F7 | Horodatage du journal chez des tiers (option, active par défaut) | Fait (migration 0052) |

## Périmètre

anvaya est un logiciel de facturation doté d'une fonctionnalité de caisse : il enregistre les
règlements reçus des clients (§ 30, § 40). Seule cette fonctionnalité doit être sécurisée.
Sont couverts :
- les factures et avoirs émis ;
- les règlements reçus, leurs répartitions sur les factures, leurs rejets et leurs annulations ;
- les remboursements aux clients et leurs annulations ;
- les réglages qui touchent les montants ou la numérotation : taux de TVA, numérotation des
  factures, avoirs, règlements et remboursements, identité de la société, écart de règlement toléré.

Ne sont pas couverts : les achats et paiements aux fournisseurs, la comptabilité (qui a ses
propres règles de validation, voir [comptabilite.md](comptabilite.md)), les devis, commandes et
bons de livraison.

Les règles s'appliquent à tous les règlements, quel que soit le client (particulier ou
professionnel). Aucun réglage ne les désactive.

## Inaltérabilité (§ 80 à § 120)

- **Factures et avoirs émis** : figés par déclencheurs SQL dès l'émission (migration 0007) ; une
  correction passe par un avoir. Le PDF émis est archivé avec son empreinte SHA-256 (migration 0009).
- **Règlements et remboursements** : ce qui a été reçu (client, date, moyen, montant, numéro,
  références) ne change plus et rien ne se supprime (migration 0047). Une erreur se corrige par
  une annulation avec motif, éventuellement suivie d'un nouveau règlement qui la cite (« Corriger
  un règlement », [reglements.md](reglements.md)). Un impayé est un rejet, daté et motivé.
- **Affectations** (répartition d'un règlement sur les factures) : jamais supprimées ; une
  affectation retirée est annulée, avec la date de la saisie.

L'administration accède aux données d'origine et au détail daté des corrections : chaque
annulation garde son motif et son horodatage (`rejet_enregistre_le`, `annulation_enregistree_le`),
le journal d'audit les décrit, le journal scellé les prouve.

## Sécurisation : le journal scellé (§ 130 à § 140)

Table `journal_scelle` (migration 0048). Chaque opération couverte y ajoute un enregistrement,
**dans la même transaction** : si le scellement échoue, l'opération échoue. Un enregistrement ne
se modifie ni ne se supprime, et ne s'ajoute qu'à la suite du dernier (déclencheurs).

### Format d'un enregistrement

| Champ | Contenu |
|---|---|
| `numero` | 1, 2, 3… sans trou |
| `horodatage` | UTC, `AAAA-MM-JJTHH:MM:SSZ` |
| `type` | voir ci-dessous |
| `entite`, `entite_id` | la pièce : `document_vente` ou `reglement`, et son identifiant |
| `contenu` | JSON canonique de ce qui est scellé |
| `operateur`, `compte`, `poste` | nom de l'opérateur choisi dans anvaya, compte Windows, ordinateur |
| `version`, `build` | version d'anvaya ; `officiel`, `non officiel` ou `developpement` |
| `essai` | 1 pour une société d'essai (étape F5) |
| `total_ventes`, `total_ventes_absolu` | totaux perpétuels des ventes après cet enregistrement : factures − avoirs ; factures + avoirs |
| `total_encaissements`, `total_encaissements_absolu` | totaux perpétuels des encaissements : reçus − remboursés − rejetés − annulés ; somme des valeurs absolues |
| `precedente` | empreinte de l'enregistrement précédent (64 zéros pour le premier) |
| `empreinte` | SHA-256 du message, en hexadécimal |
| `cle_id` | la clé publique qui a signé (`cles_scellement`) |
| `signature` | signature Ed25519 de l'empreinte |

**Message.** L'empreinte est le SHA-256 du JSON canonique (clés triées par ordre des octets,
sans espace, nombres entiers) de l'objet :

```json
{"build":"…","cle":"<clé publique>","compte":"…","contenu":{…},"entite":"…","entiteId":12,"essai":false,
 "horodatage":"…","numero":42,"operateur":"…","poste":"…","precedente":"…","totalEncaissements":0,
 "totalEncaissementsAbsolu":0,"totalVentes":0,"totalVentesAbsolu":0,"type":"…","version":"…"}
```

La signature est la signature Ed25519 des 64 caractères ASCII de l'empreinte. Montants en
centimes. Code : `src-tauri/src/conformite/scellement.rs` (`Enregistrement::message`,
`canonique`).

### Types d'enregistrement

| Type | Quand | Contenu |
|---|---|---|
| `mise_en_service` | premier enregistrement d'une base | nombre de factures, avoirs, règlements, remboursements existants ; suppressions de règlements connues du journal d'audit |
| `reprise_<type>` | à la mise en service, une par pièce existante | le contenu de la pièce, comme ci-dessous |
| `facture`, `avoir` | émission | type, nature, numéro, date, heure d'émission, code client, totaux HT, TVA, TTC, net à payer, retenue, lignes (code, désignation, quantité, prix unitaire, remise, taux de TVA, total HT), récapitulatif par taux, SHA-256 du PDF émis, empreinte de la pièce complète (`piece`, avec le pays et l'identifiant étranger du client quand ils sont figés : `clientPays`, `clientIdentifiant`, [tiers.md](tiers.md)) |
| `encaissement`, `remboursement` | enregistrement | numéro, sens, date, code client, moyen, montant, références (n° de chèque, tireur, banque), règlement corrigé |
| `annulation`, `rejet` | annulation pour erreur, rejet d'un impayé | numéro, sens, montant, nature, date, motif, heure de la saisie |
| `repartition`, `imputation` | nouvelle répartition d'un règlement, imputations d'un avoir | les parts en vigueur (facture, échéance, montant, date) |
| `brouillon_supprime` | suppression d'une facture ou d'un avoir en brouillon (sans numéro) | type, code client, total TTC |
| `reglage` | taux de TVA, numérotation, identité de la société, écart toléré | ce qui a changé |
| `version` | ouverture d'une base par une autre version d'anvaya | ancienne et nouvelle version |
| `cle` | première signature d'une nouvelle clé dans cette base | nouvelle et précédente clé publique, poste |
| `horloge_en_recul` | l'horloge est plus de 5 minutes en arrière du dernier enregistrement | dernier horodatage, heure actuelle |
| `declencheurs_reposes` | à l'ouverture, des protections de la base manquaient ou avaient changé | leur liste |
| `anomalie` | une vérification complète a trouvé une erreur | codes, numéros |
| `horodatage` | un jeton reçu d'un tiers (étape F7) | ligne, numéro et empreinte de l'enregistrement horodaté, service, adresse, état (provisoire ou confirmé), date attestée, SHA-256 du jeton, détail (autorité et empreinte de son certificat, ou calendriers, hauteur et hash du bloc Bitcoin) |

**Données personnelles.** Le journal ne s'efface jamais : il ne contient le client que par son
code. Son nom, ses adresses et les mentions de la facture sont couverts par l'empreinte de la
pièce (`piece` : SHA-256 du JSON canonique de ces champs), sans être recopiés.

### Clé de signature

- Ed25519 (bibliothèque `ring`), **une par poste** (dossier des données), créée au premier
  lancement. La clé privée est rangée dans le gestionnaire d'identifiants de Windows (entrée
  `anvaya / scellement#<empreinte du dossier>`) : jamais dans la base, donc jamais dans les
  sauvegardes. La clé publique est écrite dans chaque base où elle signe (`cles_scellement`).
- Autre ordinateur, ou clé perdue : une nouvelle clé est créée ; sa première signature dans une
  base ajoute un enregistrement `cle`, et la chaîne continue.
- Clé indisponible (coffre inaccessible) : l'émission et l'enregistrement des règlements sont
  refusés avec un message ; la consultation reste possible ; un bandeau le signale.

Écart au plan : la clé est par poste et non par société et par poste ; cela ne change rien à la
preuve (chaque base garde les clés qui l'ont signée).

### Opérateur

anvaya n'a pas encore de comptes utilisateurs (phase 14). Chaque enregistrement scellé note le
nom de l'opérateur (Aide › Conformité, réglage du poste, commun aux sociétés ; par
défaut le compte Windows), le compte Windows et le nom de l'ordinateur. Le journal d'audit note
aussi l'opérateur (`journal_audit.operateur`).

- À la première ouverture, anvaya demande « Qui utilise anvaya sur cet ordinateur ? » ; renoncer
  garde le compte Windows comme nom choisi, et la question n'est plus posée. Pas de question dans
  un build de développement (tests de bout en bout).
- Le nom de l'opérateur est affiché dans la barre du haut ; un clic ouvre Aide › Conformité.

### Repère imprimé sur les factures

Le pied de chaque facture et de chaque avoir émis porte, après la ligne légale, « Journal scellé »
suivi des 12 premiers caractères de l'empreinte du dernier enregistrement du journal avant son
émission (`conformite::impression::repere`). Les enregistrements ajoutés d'office juste avant la
pièce (`cle`, `horloge_en_recul`) ne comptent pas : le repère est le même si le PDF est rendu de
nouveau. Une pièce reprise à la mise en service n'a pas de repère.

C'est le seul témoin qui échappe à l'utilisateur : la facture remise au client garde l'état du
journal à son émission. Si l'historique est réécrit, les repères des factures déjà remises ne se
retrouvent plus dans le journal. Pour contrôler une facture : chercher dans le journal scellé
(Aide › Conformité, ou `journal.jsonl` d'une archive) l'enregistrement dont l'empreinte commence
par le repère ; il précède celui de la facture.

## Vérification

Aide › Conformité (`/conformite`). Code : `src-tauri/src/conformite/verification.rs`.

- **Contrôle rapide** (à l'ouverture de l'application et de la page) : numéros sans trou,
  empreinte précédente, empreinte recalculée, signature avec la clé déclarée, totaux perpétuels
  recalculés, déclencheurs et vues identiques à ceux de la version, horloge.
- **Vérifier maintenant** : en plus, chaque facture, avoir, règlement et remboursement de la base
  est comparé à son dernier contenu scellé (même fonction de calcul qu'au scellement,
  `conformite/contenus.rs`) ; une pièce sans scellement, ou un enregistrement dont la pièce a
  disparu, est signalé. Une erreur trouvée est elle-même scellée (`anomalie`).
- Une anomalie ne bloque pas le travail : un bandeau permanent la signale.
- **Rapport de vérification** (bouton du même nom) : le résultat d'une vérification complète en
  PDF, à remettre lors d'un contrôle.

| Code | Gravité | Sens |
|---|---|---|
| `chaine` | erreur | un numéro manque, ou un enregistrement ne suit pas le précédent |
| `empreinte` | erreur | un enregistrement a été modifié après son scellement |
| `signature` | erreur | la signature ne correspond pas |
| `totaux` | erreur | les totaux perpétuels ne suivent pas les pièces |
| `piece_modifiee` | erreur | une pièce ne correspond plus à son contenu scellé |
| `piece_non_scellee` | erreur (avertissement sans mise en service) | une pièce n'a aucun enregistrement |
| `piece_disparue` | erreur | une pièce scellée n'est plus dans la base, ou a changé d'état |
| `declencheurs` | erreur (avertissement s'ils ont été remis) | des protections de la base manquent ou ont changé |
| `horloge` | avertissement | l'horloge de l'ordinateur est revenue en arrière |
| `horodatage_absent` | avertissement | une demande d'horodatage attend depuis plus de sept jours, l'option étant active |
| `horodatage_altere` | erreur | un jeton ne correspond plus à son scellement, ne porte pas sur l'empreinte demandée, ou l'enregistrement horodaté n'est plus celui du journal (journal réécrit) ; en ligne : la preuve ne correspond pas à son bloc Bitcoin |
| `horodatage_non_verifie` | avertissement | vérification complète hors ligne : les preuves Bitcoin n'ont pas été revérifiées |
| `horodatage_certificat` | avertissement | l'autorité RFC 3161 a changé de certificat |

**Protections de la base.** À chaque ouverture, les déclencheurs et les vues sont comparés à ceux
que créent les migrations de cette version ; s'ils diffèrent, ils sont remis et un
enregistrement `declencheurs_reposes` le scelle.

**Vérifier sans anvaya.** Pour chaque ligne de `journal_scelle` (avec la clé publique de
`cles_scellement`) : reconstruire le message décrit plus haut, calculer son SHA-256, le comparer
à `empreinte`, vérifier la signature Ed25519 de l'empreinte avec la clé publique, et vérifier que
`precedente` est l'empreinte de la ligne précédente. Un script indépendant et les archives
signées : voir « Archives fiscales ».

## Horodatage chez un tiers (option, étape F7)

**Pourquoi.** Toutes les autres preuves sont sur l'ordinateur de l'utilisateur : qui le maîtrise
pourrait réécrire le journal et le re-signer avec la clé du coffre. Un tiers qui a daté
l'empreinte du journal empêche d'antidater une réécriture : l'enregistrement horodaté ne se
retrouverait plus. La loi ne l'exige pas ; c'est un renfort.

**Réglage.** Par société (préférence `conformite.horodatage`, dans ses sauvegardes), **actif par
défaut**. Le choix est proposé à la création : case « Horodater le journal chez un tiers »
(cochée) de « Nouvelle société… » et de l'assistant de démarrage ; il se change dans Aide ›
Conformité. Chaque décision est scellée (`reglage`, `horodatage` : actif, origine, autorité) ;
celle d'une société créée l'est à sa première ouverture. Une société existante à la mise à jour
est activée par défaut et un message, une seule fois, le dit. Une société d'essai n'est jamais
horodatée. Un build de développement (tests de bout en bout compris) n'envoie rien.

**Ce qui part, et à qui.** Seule l'empreinte de la tête du journal (32 octets, aucune donnée de
vente ni de client), après chaque clôture automatique (une demande par ouverture, pour le dernier
enregistrement), après chaque archive fiscale, et sur « Horodater maintenant » :

| Service | Requête | Réponse gardée |
|---|---|---|
| FreeTSA (`https://freetsa.org/tsr`), ou une autre autorité RFC 3161 indiquée | `TimeStampReq` : SHA-256, nonce, demande du certificat | `TimeStampResp` (DER) : date `genTime`, nom de l'autorité, son certificat |
| Calendriers OpenTimestamps (`a.pool` et `b.pool.opentimestamps.org`, `a.pool.eternitywall.com`) | les 32 octets (`POST /digest`) ; puis, 30 minutes au moins après, `GET <calendrier>/timestamp/<message>` | preuve `.ots` provisoire, puis confirmée par un bloc Bitcoin |
| Explorateurs Bitcoin (blockstream.info, sinon mempool.space) | hauteur d'un bloc | racine de Merkle et heure du bloc |

User-Agent `anvaya/<version>` ; les services voient l'adresse IP. L'empreinte envoyée à
OpenTimestamps finit dans la blockchain Bitcoin, publique : elle ne révèle rien.

**Fonctionnement.** Table `horodatages` (migration 0052) : une ligne par demande et par service,
`en_attente`, `provisoire` (preuve OpenTimestamps sans bloc), `confirme` ou `echec` (refus
définitif : autre empreinte, nonce différent, bloc qui ne correspond pas). Une ligne ne se
supprime pas ; un jeton confirmé ne change plus ; une preuve provisoire ne se remplace que par sa
version confirmée (déclencheurs). Le réseau se fait hors du verrou de la base, 15 s par requête ;
une panne laisse la demande en attente (`tentatives`, `derniere_erreur`), reprise au démarrage
suivant. Chaque jeton obtenu est scellé (`horodatage`, avec son SHA-256) : la chaîne le couvre,
puis le prochain horodatage couvre ce scellement. Code : `src-tauri/src/conformite/horodatage/`
(`rfc3161.rs` et `ots.rs` lisent et écrivent les formats sans dépendance).

**Vérification.** Contrôle rapide : demandes en attente depuis plus de sept jours. Vérification
complète : chaque jeton face à son scellement, à l'empreinte demandée, et à l'enregistrement du
journal (un journal réécrit est révélé) ; constance du certificat de l'autorité ; en ligne (si
l'option est active), chaque preuve Bitcoin face à son bloc. La signature CMS du jeton RFC 3161
(chaîne de certificats, révocation) se vérifie avec OpenSSL, pas dans anvaya :
`openssl ts -verify -digest <empreinte> -sha256 -in <jeton>.tsr -CAfile cacert.pem` (certificat
racine de FreeTSA : https://freetsa.org/files/cacert.pem) ; vérifié sur un vrai jeton le
21/12/2026. Une preuve OpenTimestamps se vérifie aussi avec le client officiel (`ots verify`).

**Archives.** Les jetons des enregistrements de la période, et ceux scellés pendant la période
(une preuve confirmée plus tard), entrent dans l'archive : `horodatages.json` et le dossier
`horodatages/` ; la notice explique leur vérification ; `scripts/verifier-archive.mjs` les
contrôle (`--en-ligne` : blocs Bitcoin compris).

**Limites.** Les services sont gratuits, sans engagement de service : s'ils disparaissent, les
jetons déjà obtenus restent vérifiables (OpenTimestamps sans aucun tiers). FreeTSA n'est pas une
autorité qualifiée eIDAS : son jeton est une preuve recevable sans présomption d'exactitude ; une
autorité qualifiée (payante) peut être indiquée dans « Autre autorité RFC 3161 ».

## Témoin hors de la base (étape F3)

La tête du journal (numéro, empreinte) est recopiée hors de la base, dans le gestionnaire
d'identifiants de Windows (`anvaya / temoin#<empreinte du chemin de la base>`) et dans le fichier
`temoin-scellement.json` à côté de la base. Code : `src-tauri/src/conformite/temoin.rs`.

- Le témoin est écrit après chaque commande qui a fait avancer le journal (garde de connexion,
  `db.rs`), donc jamais en avance sur une transaction annulée : il peut retarder (arrêt brutal),
  jamais donner une fausse alerte.
- À l'ouverture d'une base, on lit le plus avancé des deux témoins. Si la base n'a pas
  l'enregistrement de ce numéro, ou en a un autre, elle a été remplacée par une copie plus
  ancienne ou la fin de son journal a été retirée : un enregistrement `regression_detectee` le
  scelle (avertissement à la vérification), puis le témoin reprend la tête de la base.
- Effacer le fichier ne suffit pas : le coffre garde le témoin, et inversement.

## Restauration (étape F3)

Restaurer une sauvegarde plus ancienne écarte les ventes et les règlements enregistrés depuis.
C'est permis (panne, base abîmée, changement d'ordinateur), avec une trace. Code :
`src-tauri/src/conformite/restauration.rs`, `sauvegarde::restaurer_trace`.

1. **Analyse** (avant la confirmation ; pour Google Drive, après le téléchargement) : la
   sauvegarde est-elle de la même société (SIREN) ? Quelles factures, quels avoirs, règlements
   et remboursements de la base actuelle n'y sont pas ?
2. Une sauvegarde d'une **autre société** est refusée : « Ajouter depuis une sauvegarde » (Paramètres
   › Sociétés) en fait une société à part.
3. Si des pièces seraient écartées, la confirmation les cite et **un motif est obligatoire**.
4. La copie de sécurité de la base actuelle est faite (`avant-restauration-…`, jamais effacée
   par la rotation), puis la sauvegarde est restaurée, mise à jour et, si elle n'avait pas de
   journal, mise en service.
5. Les pièces écartées sont recopiées depuis la copie de sécurité dans `pieces_ecartees` (lecture
   seule, déclencheurs) avec leur contenu calculé comme au scellement ; les **compteurs de
   numérotation ne reculent pas** (un numéro écarté n'est jamais réattribué) ; un enregistrement
   `restauration` scelle le motif, le fichier restauré, le nom et l'empreinte SHA-256 de la copie
   de sécurité, la tête du journal d'avant et les numéros écartés ; le témoin reprend la tête.
6. Aide › Conformité liste les pièces écartées ; la vérification signale la restauration (avertissement).

**Ajouter une société depuis une sauvegarde** : la nouvelle base est mise en service et un
enregistrement `base_ajoutee` note le fichier et, si une société de la liste a le même SIREN, son
nom (deux bases pour une même société). **Retirer une société** : un enregistrement `retrait` est
scellé dans sa base avant que son dossier soit mis de côté.

## Conservation : totaux et clôtures (étape F4, § 155 à § 200)

- **Conservation ligne à ligne** : toutes les pièces restent dans la base (rien ne se purge) ;
  le journal scellé et les totaux perpétuels aussi.
- **Totaux d'une période** (Aide › Conformité, `totaux_periode`) : chiffre d'affaires HT, TVA et
  TTC par taux, nombre de factures et d'avoirs, encaissements par moyen de paiement,
  remboursements, rejets, annulations, encaissements nets, et totaux perpétuels à la fin de la
  période ; selon la date des pièces ou selon la date d'enregistrement au journal. C'est ce que
  le § 170 demande à un logiciel de facturation de pouvoir fournir sur demande. « Aperçu et
  impression » en fait un PDF.
- **Clôtures automatiques** (§ 170 : journalière, mensuelle et annuelle ou par exercice,
  « cumulatives et impératives ») : à chaque ouverture d'une base, reçoivent un enregistrement
  `cloture` (une seule fois), calculé sur le journal (date d'enregistrement, donc rien ne peut s'y
  ajouter ensuite) :
  - chaque **jour** écoulé qui a eu une vente, un encaissement ou une correction (`nature: jour`) ;
  - chaque **mois** écoulé depuis le premier enregistrement (`mois`) ;
  - chaque **exercice** terminé (`exercice`) ; à défaut d'exercice (l'exercice suivant se crée à
    la main), chaque année civile écoulée qu'aucun exercice ne recouvre (`annee`).

  Chaque clôture porte les totaux de sa période, le cumul du chiffre d'affaires depuis l'ouverture
  de l'exercice (`cumulExercice`, le « cumul du grand total de la période » du § 170) et les
  totaux perpétuels. Les clôtures de mois et d'exercice déclenchent l'horodatage chez des tiers
  (F7), pas celles de jour. anvaya ne s'appuie donc pas sur la tolérance du § 170 pour les
  logiciels de facturation (relecture du 21/12/2026 : [attestation-relecture.md](attestation-relecture.md)).
- Code : `src-tauri/src/conformite/periodes.rs`.

## Archives fiscales (étape F4, § 220 à § 250)

Aide › Conformité › Archives fiscales : « Générer l'archive » pour une période (au moins chaque
exercice ; à la demande lors d'un contrôle). Code : `src-tauri/src/conformite/archives.rs`.

- Un fichier ZIP non chiffré, en formats ouverts (JSON, CSV en UTF-8, PDF), avec sa notice en
  français (`NOTICE.txt`, source : `conformite/notice_archive.txt`) : le journal scellé de la
  période (`journal.jsonl`), les clés publiques, les ventes et les règlements avec leur contenu
  scellé, le PDF émis de chaque facture et avoir, les totaux, et un manifeste signé
  (`manifeste.json`, `manifeste.sig`) qui donne l'empreinte de chaque fichier.
- Rangé dans `Documents\anvaya\Archives fiscales\` (ou le dossier des documents choisi), copié
  dans le dossier des sauvegardes. Elle n'est pas envoyée sur Google Drive (seules les sauvegardes de la base le sont). Un serveur FTPS ou SFTP qui reçoit les archives (celui de l'expert-comptable, par exemple) la reçoit automatiquement ([sauvegarde.md](sauvegarde.md) « Serveurs FTPS et SFTP ») ; sinon, à déposer soi-même chez un tiers.
- La génération est scellée (`archive` : période, fichier, empreintes) et notée
  (`archives_fiscales`, lecture seule). Une sauvegarde n'est pas une archive (§ 220).
- **Date certaine** : déposer l'archive chez un tiers (Google Drive, l'expert-comptable) lui
  donne une date qu'anvaya ne peut pas changer.
- **Vérifier une archive** : dans anvaya (bouton « Vérifier une archive… », sans la base : un
  autre ordinateur, une société retirée), ou sans anvaya avec `scripts/verifier-archive.mjs`
  (Node.js, sans dépendance), qui suit la notice ; un test les compare sur une archive vraie et
  une archive falsifiée.
- **Rappel** : la cloche « À traiter » signale chaque exercice terminé qui a des ventes ou des
  encaissements et aucune archive qui le couvre entièrement.
- anvaya ne purge rien : pas de fonction de purge. Une purge après six ans serait une version majeure.

## Société d'essai (étape F5, § 150)

Pour se former sans toucher à sa vraie activité : case « Société d'essai » de Paramètres ›
Sociétés › « Nouvelle société… », ou, pour une société existante, Aide › Conformité › « Déclarer
société d'essai… ». Définitif (déclencheur), et refusé si la société a déjà des ventes ou des
règlements scellés (migration 0051). Ses enregistrements scellés portent `essai = 1` ; rien ne part
vers la plateforme de facturation électronique ; un bandeau et le titre de la fenêtre le
rappellent. Tous ses PDF (documents de vente et d'achat, lettres, relances, reçus, bordereaux,
états) portent « FACTICE » en fond de page, dans la langue du document (« PRACTICE »,
« PRUEBA ») ; un brouillon, un projet, un aperçu ou un exemple garde son propre filigrane, qui dit
déjà que la pièce n'est pas valable (`conformite::impression::filigrane_essai`, `marquer_essai`).

L'horloge de test des scénarios de bout en bout (`definir_date_du_jour_de_test`) n'existe que
dans un build de développement : elle n'est ni compilée ni enregistrée dans un build de version.

## Build officiel et versions (étape F5, § 310 à § 380)

- **Build officiel** : `npm run version:construire` (scripts/construire-version.mjs) compile avec
  `ANVAYA_BUILD_OFFICIEL=1` et le commit (`ANVAYA_COMMIT`), et publie les empreintes SHA-256 des
  installeurs (`anvaya_<version>_SHA256SUMS.txt`, à joindre à la release). Chaque enregistrement
  scellé note le build : `officiel`, `non officiel` (toute autre compilation de version) ou
  `developpement`. Un bandeau signale un build non officiel ou de développement ; la page
  Conformité et le résumé technique d'« Informations » l'indiquent. Le code étant libre, cette
  marque est déclarative : ce qui fait foi, c'est l'attestation qui nomme la version, et
  l'empreinte publiée des installeurs.
- **Vérifié le 21/12/2026** sur un vrai build de version non marqué (`npx tauri build --no-bundle`
  avec un autre identifiant d'application, donc son propre dossier de données) : il se déclare
  « non officiel » sans commit, affiche le bandeau « Version non officielle », marque ses
  enregistrements scellés « non officiel », et la page Conformité l'indique. (Un build de version
  ignore `ANVAYA_DATA_DIR` : lancé tel quel, il ouvrirait les vraies sociétés.)
- **Logiciel libre** (§ 315) : celui qui modifie les fonctions de conformité devient l'éditeur de
  sa version ; l'attestation de l'éditeur d'anvaya ne la couvre pas.
- **Versions** : la première version attestée est la 1.0.0, mise sur le marché le 22/12/2026 (décision de l'éditeur du 21/12/2026) ; les 0.x ne sont couvertes par aucune attestation. Le premier chiffre change seulement
  quand le périmètre de la conformité change d'une façon qui touche les quatre conditions
  (version majeure, nouvelle attestation). Le test `perimetre_de_la_conformite_reconnu` calcule
  l'empreinte des fichiers du périmètre (`src-tauri/src/conformite/`, migrations 0047 à 0053) :
  il échoue à chaque changement, jusqu'à ce que l'éditeur ait décidé « majeure » ou « mineure »,
  l'ait noté ici, et reporté l'empreinte dans `conformite::EMPREINTE_PERIMETRE`.

| Version | Changement du périmètre | Nature |
|---|---|---|
| (avant 1.0.0) | Mise en place, étapes F1 à F5 | sans objet : pas encore d'attestation |
| (avant 1.0.0) | Horodatage chez un tiers (F7, migration 0052) | sans objet : pas encore d'attestation |
| (avant 1.0.0) | Pays et identifiant étranger du client dans la pièce scellée (migration 0053, [tiers.md](tiers.md)) | sans objet : pas encore d'attestation |
| (avant 1.0.0) | Clôtures journalières et, à défaut d'exercice, par année civile ; cumul de l'exercice dans chaque clôture (relecture de l'attestation) | sans objet : pas encore d'attestation |
| 1.0.0 | Première version attestée : le périmètre ci-dessus, empreinte `4ee5418c…` | majeure, racine 1 : `attestation-signee-v1.pdf` |

## Attestation (étape F6)

Modèle prêt à compléter : [attestation-modele.md](attestation-modele.md), d'après le modèle
officiel BOI-LETTRE-000242 en vigueur depuis le 25/03/2026, avec ses écarts à faire valider
(éditeur personne physique, pas de numéro de licence). L'éditeur est Andrei GACHE, personne
physique, à Nantes ; il n'utilise pas anvaya pour une activité commerciale (§ 375 hors de cause).
Le texte a été relu le 21/12/2026 ([attestation-relecture.md](attestation-relecture.md)) ; l'éditeur
le signe pour la sortie de la 1.0.0, le 22/12/2026.

- **Une seule source** : le texte est dans `conformite::impression` (`donnees_attestation`,
  listes `COUVERT` et `NON_COUVERT`), imprimé par le gabarit `modeles/attestation.typ`, toujours
  en français, sans logo ni ligne légale de la société. Le document signé sera ce PDF. Le test
  `attestation_conforme_au_modele_documente` vérifie que attestation-modele.md reprend les deux
  listes mot pour mot.
- **Attestation signée intégrée** : `build.rs` intègre `src-tauri/attestation/attestation-signee-v<majeure>.pdf`
  quand il existe (`ATTESTATION_SIGNEE`, son empreinte dans `EtatConformite.attestationSignee`).
  La page Conformité propose alors « Attestation signée » et « Volet 2 à signer » (volet 2 seul,
  prérempli, qui renvoie au volet 1 signé) au lieu d'« Attestation ». Marche à suivre :
  [attestation-modele.md](attestation-modele.md) « À la sortie de la 1.0.0 ».
- **Version 0.x**, ou sans `MISE_SUR_LE_MARCHE` : filigrane « MODÈLE », version 1.0.0 annoncée,
  dates en blanc. Depuis la 1.0.0 : la date de mise sur le marché et celle de la signature de
  l'éditeur (`SIGNEE_LE`) sont imprimées, sans filigrane.

- **Volet 2** (utilisateur) : Aide › Conformité › « Attestation » imprime l'attestation avec le
  volet 2 prérempli (société, SIRET, date de mise en service du journal, version) ; l'utilisateur le signe.
  Dans une version 0.x, le PDF porte le filigrane « MODÈLE ». Il est toujours en français, quelle que
  soit la langue de l'interface : c'est le modèle de l'administration fiscale française.
- **Nouvelle version majeure** : la page Conformité avertit que l'attestation de la version
  précédente ne couvre plus la version installée (changement du premier chiffre, noté au journal
  scellé par l'enregistrement `version`).

## Pour l'utilisateur : ce qui change, quoi montrer lors d'un contrôle

- **Êtes-vous concerné ?** Oui, si vous êtes assujetti à la TVA et enregistrez dans anvaya des
  règlements de clients particuliers. Non si vous êtes en franchise en base, si vous ne vendez
  qu'à des professionnels, ou si tous vos règlements passent par une banque (§ 10, § 25, § 35).
  Les règles d'anvaya s'appliquent de toute façon à tous.
- **Au quotidien** : un règlement mal saisi se corrige (« Corriger… ») ou s'annule
  (« Annuler… »), avec un motif ; il ne se supprime jamais. Indiquez le nom de l'opérateur dans
  Aide › Conformité.
- **Chaque année** : générez l'archive fiscale de l'exercice (Aide › Conformité › Archives
  fiscales) et gardez-la six ans hors de l'ordinateur (clé USB, Google Drive, expert-comptable).
- **Pour vous former** : une société d'essai, jamais votre société réelle.
- **Lors d'un contrôle** : montrez Aide › Conformité (« Vérifier maintenant »), les totaux de la
  période demandée, les archives fiscales, et l'attestation de l'éditeur (à partir de la 1.0.0).

## Correspondance avec la doctrine (BOI-TVA-DECLA-30-10-30)

| § | Exigence | Dans anvaya | Test |
|---|---|---|---|
| 40, 50 | Fonction d'encaissement, données d'origine | Factures, avoirs, règlements, remboursements ; contenu scellé (`contenus.rs`) | `ventes_et_encaissements_scelles_en_chaine` |
| 80, 90 | Correction par opérations de plus et de moins | Avoirs ; annulation, correction, rejet des règlements (migration 0047) | `corriger_un_reglement_l_annule_et_le_remplace`, `repartir_sans_toucher_a_ce_qui_a_ete_recu` |
| 100, 120 | Preuve de non-modification, traçabilité | Journal chaîné et signé, vérification | `piece_ou_journal_modifies_en_sql_sont_reveles`, `pieces_et_enregistrements_retires_sont_reveles` |
| 130, 140 | Sécurisation, opérateur | Scellement dans la transaction, clé du poste, opérateur | `ventes_et_encaissements_scelles_en_chaine`, `une_autre_cle_continue_la_meme_chaine` |
| 150 | Mode école | Société d'essai | `societe_d_essai_marquee_et_definitive` |
| 155, 180 | Conservation ligne à ligne, 6 ans | Aucune purge, journal permanent | (pas de fonction de suppression : déclencheurs testés) |
| 170 | Clôtures journalière, mensuelle et annuelle ; grand total, total perpétuel | Clôtures automatiques par jour d'activité, mois, exercice (ou année civile), avec cumul de l'exercice et totaux perpétuels ; totaux sur demande | `totaux_d_une_periode_et_clotures_automatiques` |
| 220, 230 | Archive périodique, format ouvert, notice en français | Archive fiscale signée | `archive_fiscale_signee_verifiable_sans_la_base` |
| 240, 250 | Traçabilité de l'archivage et des restaurations | `archive`, `restauration`, `pieces_ecartees`, témoin | `restauration_tracee_ecarte_trace_et_garde_la_numerotation`, `temoin_revele_une_base_remplacee_par_une_copie_plus_ancienne` |
| 310 à 380 | Éditeur, logiciel libre, versions | Build officiel, empreinte du périmètre | `perimetre_de_la_conformite_reconnu` |

## Essais de fraude (21/12/2026)

Fraudes faites à la main sur des copies d'une base de démonstration (3 factures émises, 4
règlements, une annulation : 9 enregistrements scellés), avec un outil SQLite indépendant
d'anvaya (`scripts/essais-fraude.py`), puis vérification complète d'anvaya sur chaque copie
(outil `verifier_une_base`, la même que « Vérifier maintenant »). Base fabriquée par l'outil
`fabriquer_base_de_demonstration` ; la marche à suivre est en tête du script.

| Fraude | Révélée par |
|---|---|
| Protections (déclencheurs) retirées, rien d'autre | `declencheurs` |
| Total d'une facture émise baissé | `piece_modifiee` (et `declencheurs`) |
| Prix d'une ligne d'une facture émise baissé | `piece_modifiee` |
| Facture émise supprimée | `piece_disparue` |
| Montant d'un règlement baissé | `piece_modifiee` |
| Règlement supprimé | `piece_disparue` |
| Enregistrement du journal réécrit | `empreinte`, `totaux`, `piece_modifiee` |
| Fin du journal coupée, pièces gardées | `piece_non_scellee` |
| Dernier règlement et son enregistrement retirés | `declencheurs` seulement |
| Total d'une facture baissé, protections remises à l'identique | `piece_modifiee` |
| Dernier règlement et son enregistrement retirés, protections remises | **rien dans la base** |

La dernière fraude est la limite attendue d'un logiciel local (« Limites connues ») : retirer
proprement la fin du journal avec ses pièces laisse une base cohérente. Elle est révélée hors de
la base : par le témoin (coffre de Windows et fichier, à l'ouverture suivante : `regression`,
test `temoin_revele_une_base_remplacee_par_une_copie_plus_ancienne`), par l'horodatage chez des
tiers si l'enregistrement retiré avait été horodaté, par les archives déposées chez un tiers, par
le trou dans la numérotation des règlements (sauf si le fraudeur remet aussi le compteur en arrière).

## Archive vérifiée hors d'anvaya (21/12/2026)

Archive fiscale de la base de démonstration (`ANVAYA_ARCHIVE_DOSSIER=… cargo test --lib
fabriquer_base_de_demonstration -- --ignored`), vérifiée sans anvaya en suivant sa notice :
`bash scripts/verifier-archive-openssl.sh archive.zip`. Toute la cryptographie passe par OpenSSL
3 (SHA-256 et Ed25519, clé publique convertie avec le préfixe donné par la notice) ; Python ne
fait que lire le JSON et écrire le texte canonique d'un enregistrement.

| Archive | Résultat (OpenSSL) | `verifier-archive.mjs` |
|---|---|---|
| Intacte | signature du manifeste, 9 fichiers, 9 enregistrements (empreinte, signature, chaînage) : intacte | intacte |
| Un montant changé dans `ventes.csv` | empreinte de `ventes.csv` différente | anomalie |
| Un montant changé dans `journal.jsonl` | empreinte du fichier, empreinte de l'enregistrement 4 | anomalie |
| `ventes.csv` changé et son empreinte mise à jour dans le manifeste | signature du manifeste invalide | signature invalide |

La notice suffit donc à un contrôleur pour tout vérifier avec des outils standard.

## Limites connues

- Aucun logiciel local ne peut empêcher le propriétaire de l'ordinateur de tout réécrire, clé
  comprise : le journal rend la fraude **détectable**. Le recoupement viendra du témoin hors de la
  base (F3), des archives signées déposées chez un tiers (F4), de l'horodatage chez des tiers
  (F7, si l'option est active), du repère imprimé sur les factures
  remises aux clients, et de la plateforme de facturation électronique.
- Les pièces supprimées avant la mise en service du journal ne peuvent pas être prouvées ;
  l'enregistrement de mise en service compte les suppressions de règlements connues.

## Tests

- `cargo test conformite` : chaîne, signatures, totaux, contenu sans données personnelles,
  opérateur ; remboursements, rejets, brouillons ; réglages scellés ; fraudes révélées (règlement
  modifié en SQL avec ses protections retirées, enregistrement réécrit, empreinte réécrite,
  règlement supprimé, fin du journal coupée) ; mise en service d'une base existante ; changement
  de clé.
- `cargo test reglements` : encaissements inaltérables (étape F1).
- `cargo test conformite::horodatage` (étape F7) : requête RFC 3161, lecture d'un vrai jeton de
  FreeTSA et d'une vraie réponse d'un calendrier OpenTimestamps (fixtures), réglage et décisions
  scellées, société d'essai, demandes, panne puis reprise, preuve provisoire puis confirmée par un
  bloc (réseau simulé), refus d'un bloc qui ne correspond pas, journal réécrit et jeton remplacé
  révélés, demande trop ancienne, archive avec ses jetons et vérificateur Node d'accord. Essai à
  la main sur le vrai réseau : `cargo test --lib reseau_reel -- --ignored --nocapture`.
- e2e `99zzz-conformite` (dernier scénario, il restaure une sauvegarde), dans l'application :
  - opérateur du poste, affiché dans la barre du haut et noté dans chaque enregistrement ;
  - facture émise et encaissement scellés ; règlement impossible à supprimer, annulé avec un
    motif, annulation scellée ;
  - « Vérifier maintenant » : journal intact ; totaux de la période ;
  - archive fiscale générée puis vérifiée ; attestation imprimée ;
  - restauration d'une sauvegarde plus ancienne : motif exigé, vente écartée citée puis listée,
    restauration scellée, journal intact avec l'avertissement « restauration », numéro de la
    vente écartée jamais réattribué.

  Le reste du parcours touche aussi la conformité : `76-reglements` (correction et annulation
  d'un règlement), `99zz-societes` (horodatage coché par défaut, caché pour une société d'essai).
