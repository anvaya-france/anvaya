# Relecture de l'attestation de l'éditeur (21/12/2026)

Relecture du texte de l'attestation d'anvaya ([attestation-modele.md](attestation-modele.md),
imprimé par `conformite::impression`) face aux textes officiels en vigueur, lus en entier :

- **BOI-TVA-DECLA-30-10-30**, version du 25/03/2026 (la doctrine ; « § » ci-dessous) :
  https://bofip.impots.gouv.fr/bofip/10691-PGP.html/identifiant%3DBOI-TVA-DECLA-30-10-30-20260325
- **BOI-LETTRE-000242**, version du 25/03/2026 (le modèle d'attestation) :
  https://bofip.impots.gouv.fr/bofip/10692-PGP.html/identifiant%3DBOI-LETTRE-000242-20260325

Méthode : chaque phrase de l'attestation a été confrontée à la doctrine, puis au code et aux
tests d'anvaya (une affirmation inexacte ferait une fausse attestation, § 400).

**Limite.** Cette relecture a été faite par l'assistant de développement, pas par un avocat ni un
expert-comptable. Elle s'appuie sur la doctrine publiée ; elle ne lie pas l'administration et
ne remplace pas un avis professionnel. La signature engage l'éditeur seul.

## Conclusion

Le fondement juridique de l'attestation est solide : les trois points qui semblaient fragiles
sont prévus par la doctrine elle-même (partie 1). Le texte relu ne devait pas être signé en
l'état : une exigence de la doctrine dépendait d'une interprétation (clôture journalière), et cinq
formulations affirmaient plus que ce que le logiciel fait (partie 2).

**Suites données le 21/12/2026** (décision de l'éditeur) : toutes les corrections de la partie 2
sont faites.

| Point | Fait |
|---|---|
| 2.1 Clôture journalière | Clôture automatique de chaque jour d'activité (`periodes::cloturer`), avec le cumul de l'exercice et les totaux perpétuels dans chaque clôture |
| Trouvé en corrigeant | La clôture annuelle dépendait d'un exercice créé à la main : à défaut d'exercice, l'année civile est clôturée |
| 2.2 Formulations | Les cinq sont corrigées dans `conformite::impression` et dans attestation-modele.md |
| 2.3 Sociétés d'essai | Passées dans le périmètre couvert (« Société d'essai (fonction "école") ») |
| 2.4 Volet 2 | En blanc dans le document à signer ; le volet 2 prérempli s'imprime à part |
| 2.5 Détails | SIREN dans le volet 2 prérempli, « GACHE Andrei », factures en brouillon hors périmètre, tests à rejouer avant de signer (procédure) |

Le texte de l'attestation est donc celui d'[attestation-modele.md](attestation-modele.md). Les
risques de la partie 3 restent à connaître.

## 1. Ce qui est solide

| Point | Texte | Conclusion |
|---|---|---|
| L'attestation de l'éditeur est de nouveau admise | § 270 : rétablie à compter du 21/02/2026 (loi n° 2026-103, art. 125) ; « un seul de ces deux documents (certificat ou attestation individuelle) suffit » | Acquis |
| Un éditeur **personne physique** peut attester | § 310 : « toute personne physique ou morale qui peut valablement […] fournir l'attestation individuelle » ; § 370 : établie « par l'éditeur […] ou par son représentant légal lorsqu'il s'agit d'une société » | Acquis : l'écart avec le modèle (« représentant légal de la société ») est prévu par la doctrine. « Signature de l'éditeur du logiciel » est exact |
| Qui est l'éditeur | § 300 : « la personne qui détient le code source […] et qui a la maîtrise de la modification des paramètres » | Andrei GACHE, pour les builds officiels |
| Une attestation **signée une fois**, téléchargée, puis complétée par chaque utilisateur | § 370 (tolérance : document « pré-rempli, sous forme papier ou dématérialisée, par l'éditeur », signature comprise, complété par l'assujetti) ; § 390 : « par téléchargement en ligne d'une attestation à compléter par l'assujetti pour y mentionner notamment son identité complète » | Acquis : c'est le montage d'anvaya (PDF signé intégré, volet 2 par l'utilisateur) |
| Remise au téléchargement | § 290 | Fait : intégrée à l'application |
| Pas de numéro de licence | § 375 : « le numéro de licence quand il en existe un » | La clause peut être retirée |
| Validité pour les versions 1.x.y | § 380 : racine de la version majeure, subdivisions, engagement de l'éditeur | Les deux conditions sont dans le texte (racine « 1 », « 1.x.y », engagement) |
| Logiciel libre | § 300 : l'attestation engage l'éditeur « sous réserve que les dispositifs techniques […] ne sont pas modifiés par un tiers » ; § 315 : celui qui les modifie « invalide […] l'attestation » et devient soumis à l'obligation | L'attestation couvre les builds officiels et exclut les versions modifiées : conforme |
| anvaya est dans le champ | § 30 : un paiement qui génère une écriture « en mode brouillard », modifiable avant validation, reste une fonctionnalité de caisse ; § 40 | Oui (les écritures d'anvaya sont provisoires jusqu'à leur validation) |
| Seule la fonction de caisse est à sécuriser | § 40, § 55 | « les fonctionnalités de caisse de ce logiciel […] satisfont » est le bon choix |
| Mentions exigées | § 375 : conditions, nom et références, version, date d'acquisition par l'assujetti | Toutes présentes (la date d'acquisition : volet 2) |

## 2. À corriger avant de signer

### 2.1 Clôture journalière (§ 170) : le point de fond

§ 170 : les logiciels ou systèmes de caisse, « ou, s'agissant des logiciels multi-fonctions, la
seule fonctionnalité de caisse, doivent prévoir obligatoirement une clôture journalière et une
clôture mensuelle et annuelle […]. Ces trois échéances sont cumulatives et impératives. »
Remarque du même paragraphe : « Il est admis que les logiciels de facturation qui disposent d'une
fonctionnalité de caisse ne prévoient pas les clôtures […], sous réserve qu'en cas de contrôle ils
puissent fournir […] le total du chiffre d'affaires enregistré pour une période déterminée. »

anvaya fait des clôtures mensuelles et par exercice, et fournit les totaux de toute période, mais
**pas de clôture journalière**. Il est donc conforme **si** l'administration le tient pour un
« logiciel de facturation » (§ 40 : tout encaissement y porte sur une facture), et **non
conforme** si elle le tient pour un « logiciel multi-fonctions » ou « de gestion » (il a aussi les
achats et la comptabilité, et l'attestation le décrit comme « logiciel de gestion commerciale et
de facturation »). L'argument « logiciel de facturation » est sérieux, mais ce n'est pas à
l'éditeur de parier dessus sous peine pénale.

**Recommandation** : ajouter une clôture journalière automatique (même mécanisme que les clôtures
mensuelles : un enregistrement scellé par jour d'activité, avec les totaux du jour et les totaux
perpétuels). L'attestation ne dépend alors plus de la qualification du logiciel. À défaut : décrire
anvaya, dans l'attestation, par les termes du § 40 (« logiciel de facturation doté d'une
fonctionnalité de caisse ») et assumer le risque.

Ce point corrige une erreur du plan d'origine, qui présentait les clôtures journalières comme
une exigence propre à la certification NF525 : elles sont dans la doctrine, avec une tolérance
pour les logiciels de facturation.

### 2.2 Formulations qui affirment trop

| Texte actuel | Ce que fait le logiciel | Correction |
|---|---|---|
| « Le numéro, continu et sans trou » | Le prochain numéro peut être avancé par un réglage (scellé), et une restauration laisse le numéro d'une pièce écartée inutilisé : des trous sont possibles, toujours tracés | « Le numéro est attribué à l'émission, dans l'ordre ; il ne se choisit pas et n'est jamais réutilisé » |
| « Une pièce émise […] ne peut plus être modifiée ni supprimée » | Vrai par les fonctions du logiciel ; un outil externe peut le faire, et c'est détecté | « le logiciel n'offre aucune fonction pour la modifier ou la supprimer » |
| « Un règlement enregistré ne se modifie ni ne se supprime » | Ce qui a été reçu est figé (numéro, date, client, moyen, montant, référence, tireur, banque émettrice) ; la remarque, l'acompte rattaché et la remise en banque d'un chèque restent modifiables | Nommer ce qui est figé |
| « Sauvegardes et restaurations. Toute restauration est inscrite au journal avec son motif » | Les sauvegardes ne sont pas inscrites au journal scellé ; toute restauration faite dans le logiciel l'est, le motif n'étant exigé que si elle écarte des pièces | « Restauration d'une sauvegarde. Toute restauration faite dans le logiciel est inscrite au journal, avec son motif lorsqu'elle écarte des pièces » |
| « Archives fiscales périodiques signées, en format lisible » | Générées à la demande (rappel si un exercice clos n'en a pas) ; formats ouverts (§ 230) ; notice en français jointe | « générées à la demande pour la période choisie, rappelées à chaque exercice clos ; formats ouverts ; notice en français jointe » |

### 2.3 Les sociétés d'essai sont du mauvais côté

L'attestation les range parmi les fonctionnalités **non couvertes**. Or § 50 : « Lorsque la
transaction n'est que simulée au moyen d'un module de type "école" ou "test", les données sont
également concernées », et § 150 exige que cette fonction soit sécurisée (identification très
claire, mention « factice » en trame de fond, opérateur). anvaya le fait (enregistrements scellés
avec la marque d'essai, filigrane « FACTICE », opérateur). **À déplacer dans le périmètre couvert**,
en décrivant ces trois garanties.

### 2.4 Le volet 2 du document à signer doit être vierge

Le document complet imprimé par anvaya préremplit le volet 2 avec la société ouverte chez
l'éditeur. Le PDF que l'éditeur signe sert à tous les utilisateurs : son volet 2 doit rester en
blanc. Le plus sûr juridiquement est alors un **document unique** (§ 390 : « une attestation à
compléter par l'assujetti ») : l'utilisateur imprime l'attestation signée et complète son volet 2 ;
le volet 2 prérempli à part reste une commodité, à joindre.

### 2.5 Détails

- Volet 2 prérempli : ajouter le SIREN de l'entreprise (§ 390 : « son identité complète »).
- Ordre du modèle : « NOM Prénom » (« GACHE Andrei »).
- Périmètre non couvert, premier point : y ajouter les factures en brouillon (modifiables tant
  qu'elles ne sont pas émises).
- Procédure : rejouer les tests (suite Rust, e2e) sur la version candidate **avant** de signer.

## 3. Risques qui restent, à connaître

- **Logiciel libre (§ 315, exemple 4).** L'exemple 4 vise un logiciel fourni par une communauté et
  modifié par l'entreprise, qui devient alors l'éditeur. anvaya est distribué en installeurs
  officiels par un éditeur unique (situation de l'exemple 1), et l'attestation exclut les versions
  modifiées. Une lecture plus sévère reste possible ; les empreintes publiées des installeurs (et,
  en option, un certificat de signature de code) sont la réponse.
- **§ 375.** L'éditeur ne peut pas s'attester lui-même pour sa propre activité, sauf activité
  d'édition de logiciels « réelle et corroborée ». Si Andrei GACHE utilise un jour anvaya pour
  encaisser ses propres clients particuliers, son attestation ne le couvrira pas : il lui faudra un
  certificat. (Sans objet en franchise en base de TVA : § 25.)
- **Limite technique** (docs/conformite.md « Essais de fraude ») : la fin du journal retirée avec
  ses pièces n'est révélée que hors de la base. § 100 admet que « l'accès à une donnée par un homme
  de l'art [ne peut] jamais être empêché » et demande une preuve (empreinte, chaînage) : acquis,
  avec le témoin, l'horodatage et les archives en complément.
- **Restauration d'une sauvegarde plus ancienne** : les totaux perpétuels reviennent à ceux de la
  sauvegarde ; c'est scellé, et les pièces écartées sont gardées. § 220 distingue la sauvegarde
  (reprise après panne) de l'archivage : la restauration tracée est défendable.

## 4. Le logiciel face aux quatre conditions

Relu avec la doctrine en main ; détail et tests : [conformite.md](conformite.md)
« Correspondance avec la doctrine ».

| § | Exigence | anvaya |
|---|---|---|
| 50 | Données ligne par ligne : numéro, date et heure, total TTC, détail des lignes, mode de règlement, traces des corrections (pas de numéro de caisse pour un logiciel de facturation) | Contenu scellé de chaque pièce ; le poste est noté |
| 60 | Accès de l'administration à toutes les données | Page Conformité, export du journal, archives |
| 90 | Corrections par « plus » et « moins », elles-mêmes inaltérables | Avoir, annulation, rejet, nouvelle répartition : tous scellés |
| 100 | Aucune fonction de modification ; preuve de non-contournement ; preuve d'intégrité | Déclencheurs, vérification, chaîne SHA-256 et signature Ed25519 |
| 130, 140 | Tout enregistrement mémorisé ; procédé fiable (chaînage, signature) | Journal scellé, opérateur |
| 150 | Fonction « école » identifiée | Société d'essai (voir 2.3) |
| 155, 180 | Conservation de toutes les données, six ans | Aucune purge |
| 170 | Clôtures et totaux | Mensuelles et par exercice ; **journalière absente (voir 2.1)** ; totaux perpétuels continus d'une version à l'autre |
| 220 à 250 | Archive au plus annuelle, intègre, format ouvert, notice en français, génération tracée | Archive signée, vérifiée hors d'anvaya avec OpenSSL |

## 5. Après la signature

- Toute modification des fonctions de conformité fait une version majeure et une nouvelle
  attestation (§ 340, § 380) ; le test `perimetre_de_la_conformite_reconnu` le rappelle.
- Publier les empreintes des installeurs avec chaque version (l'attestation s'y engage).
- Garder l'original signé : l'administration peut vérifier son authenticité auprès de l'éditeur
  (§ 410).
