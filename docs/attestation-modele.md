# Attestation individuelle de l'éditeur : modèle pour anvaya

Ce modèle suit le modèle officiel de l'administration, **BOI-LETTRE-000242 en vigueur depuis le
25/03/2026** (https://bofip.impots.gouv.fr/bofip/10692-PGP.html/identifiant%3DBOI-LETTRE-000242-20260325).
Il est complété pour la **version 1.0.0** (mise sur le marché et signature le 22/12/2026). **Ne
signer que le PDF imprimé depuis le commit de la version candidate.**

**Le document à signer est celui qu'imprime anvaya** (Aide › Conformité › bouton « Attestation »,
`conformite::impression::pdf_attestation`, gabarit `src-tauri/modeles/attestation.typ`),
pas une copie faite à la main. Ce fichier en reproduit le texte. Le test
`attestation_conforme_au_modele_documente` vérifie que les deux listes de fonctionnalités sont ici
mot pour mot.

**Éditeur** (décision du 21/12/2026) : Andrei GACHE, personne physique, à Nantes. Il détient le
code source d'anvaya et en maîtrise les modifications (définition de l'éditeur, § 300). Il
n'utilise pas anvaya pour une activité commerciale : la restriction du § 375 (un assujetti ne
s'atteste pas lui-même pour son propre logiciel) ne le concerne pas. L'attestation engage sa
responsabilité personnelle. Elle est remise à chaque utilisateur au téléchargement (§ 290), avec
son volet 2 à compléter.

Une fausse attestation, ou l'usage d'une fausse attestation, est un délit (article 441-1 du code
pénal : trois ans d'emprisonnement et 45 000 € d'amende).

Le texte a été relu face à la doctrine et au modèle officiels le 21/12/2026 :
[attestation-relecture.md](attestation-relecture.md) (fondements, corrections faites, risques qui
restent). Cette relecture n'est pas un avis d'avocat ni d'expert-comptable.

## Écarts avec le modèle officiel

Le modèle officiel est rédigé pour une société. Adaptations faites, et leur fondement dans la
doctrine (BOI-TVA-DECLA-30-10-30) :

1. **Signataire** : le modèle dit « représentant légal de la société RAISON SOCIALE, éditeur du
   logiciel », et « Signature du représentant légal de l'éditeur ». L'éditeur d'anvaya est une
   personne physique : « GACHE Andrei, personne physique, éditeur du logiciel », et « Signature de
   l'éditeur du logiciel ». Fondement : § 310 (« toute personne physique ou morale ») et § 370
   (l'attestation est établie « par l'éditeur […] ou par son représentant légal lorsqu'il s'agit
   d'une société »).
2. **Licence** : le modèle prévoit « sous le numéro de licence », quand une licence numérotée
   existe. La GPL v3 n'a pas de numéro : la clause est retirée, et la licence figure dans les
   références du logiciel.
3. **Références du logiciel** : le modèle demande les « nom et références caractérisant le
   logiciel ». Ce sont ici le nom, la licence, l'adresse du code source et le build officiel
   (empreintes SHA-256 des installeurs publiées).
4. **Choix tranchés** : « les fonctionnalités de caisse de ce logiciel […] satisfont » (pas « ce
   logiciel […] satisfait »), « logiciel » (pas « système de caisse »). La mention facultative sur
   les versions (note 3 du modèle) est gardée, sans crochets.
5. **Notes de bas de page** (1) et (2) du modèle : ce sont des consignes de remplissage, retirées
   du document rempli.
6. **Adresse** : seulement la ville, Nantes (le modèle ne demande pas d'adresse ; le document est
   publié).

## Note de validité (en tête du document)

Cette attestation n'a de valeur que si son volet 2 est dûment complété et signé par l'entreprise
utilisatrice du logiciel. Les volets 1 et 2 de cette attestation doivent être présentés à
l'administration fiscale en cas de contrôle.

---

## I. Volet 1 : partie à remplir par l'éditeur du logiciel

Je soussigné, **GACHE Andrei**, personne physique, éditeur du logiciel **anvaya**
(logiciel libre de gestion commerciale et de facturation, publié sous licence GNU GPL v3, code
source : https://github.com/anvaya-france/anvaya ; build officiel publié par l'éditeur, empreintes
SHA-256 des installeurs publiées avec chaque version), atteste que les fonctionnalités de caisse de
ce logiciel, mis sur le marché à compter du **22/12/2026**, dans sa version n° **1.0.0**, satisfont aux
conditions d'inaltérabilité, de sécurisation, de conservation et d'archivage des données en vue du
contrôle de l'administration fiscale, prévues au 3° bis du I de l'article 286 du code général des
impôts.

J'atteste que la dernière version majeure de ce logiciel est identifiée avec la racine suivante :
**1** et que les versions mineures développées ultérieurement à cette version majeure sont ou
seront identifiées par les subdivisions suivantes de cette racine : **1.x.y**. Je m'engage à ce que
ces subdivisions ne soient utilisées par Andrei GACHE que pour l'identification des versions
mineures ultérieures, à l'exclusion de toute version majeure. Les versions majeures et mineures du
logiciel s'entendent au sens du III-A § 340 du BOI-TVA-DECLA-30-10-30.

**Le périmètre couvert par cette attestation concerne les fonctionnalités suivantes :**

1. **Émission des factures et des avoirs.** Le numéro est attribué par le logiciel à l'émission, dans l'ordre de la numérotation, et n'est jamais réutilisé. Le logiciel n'offre aucune fonction pour modifier ou supprimer une pièce émise : elle ne se corrige que par un avoir. Le PDF d'émission est conservé avec son empreinte SHA-256.
2. **Règlements reçus des clients et remboursements aux clients,** y compris les acomptes, ainsi que leur répartition sur les factures. Ce qui a été reçu ou rendu (numéro, date, client, moyen de paiement, montant, référence) ne se modifie ni ne se supprime : un règlement ne se corrige que par une annulation ou un rejet, avec un motif.
3. **Réglages qui touchent les montants ou la numérotation :**
   - les taux de TVA ;
   - la numérotation des factures, des avoirs, des règlements et des remboursements ;
   - l'identité de la société ;
   - l'écart de règlement toléré.
4. **Journal scellé.** Chaque opération ci-dessus y est inscrite. Le journal est chaîné par empreintes SHA-256 et signé (Ed25519, avec une clé propre à chaque poste). Chaque enregistrement porte la date et l'heure, le nom de l'opérateur, le compte Windows et l'ordinateur.
5. **Vérification de l'intégrité (Aide › Conformité) :**
   - contrôle de la chaîne, des signatures et du contenu des pièces ;
   - un témoin conservé hors de la base révèle son remplacement par une copie plus ancienne ;
   - un recul de l'horloge du système est détecté.
6. **Restauration d'une sauvegarde.** Toute restauration faite dans le logiciel est inscrite au journal, avec son motif lorsqu'elle écarte des pièces. Les pièces écartées sont conservées, et leurs numéros ne sont jamais réutilisés.
7. **Conservation :**
   - les pièces et le journal sont conservés sans aucune purge ;
   - totaux de toute période, par taux de TVA et par moyen de paiement, et totaux perpétuels ;
   - clôtures automatiques et définitives de chaque jour d'activité, de chaque mois et de chaque exercice (à défaut d'exercice, de chaque année civile).
8. **Archivage.** Archives fiscales signées, générées à la demande pour la période choisie (le logiciel rappelle chaque exercice clos qui n'en a pas), en formats ouverts, avec une notice en français. Elles se vérifient dans le logiciel, ou sans lui avec des outils standard.
9. **Société d'essai (fonction « école »).** Ses opérations sont scellées comme les autres et marquées comme des essais ; ses documents portent le filigrane « FACTICE » ; l'opérateur est noté. Ce choix est définitif.
10. **Horodatage par des tiers (FreeTSA et OpenTimestamps),** lorsque l'utilisateur garde cette option active.

**Les fonctionnalités suivantes ne sont pas couvertes par cette attestation :**

1. **Les devis, commandes clients, bons de livraison et factures en brouillon,** et les outils qui servent à les préparer : catalogue, tarifs, configurateur de produits. Ce sont des documents préparatoires, modifiables tant qu'une facture n'est pas émise : seuls les factures et avoirs émis et les règlements enregistrés, acomptes compris, entrent dans le périmètre.
2. **Les achats :**
   - demandes de prix, commandes fournisseurs et réceptions ;
   - factures et avoirs reçus des fournisseurs ;
   - paiements aux fournisseurs et virements SEPA.
3. **La comptabilité générale,** qui obéit à ses propres règles (verrouillage des périodes validées) :
   - écritures, saisie manuelle, lettrage et validation ;
   - rapprochement bancaire ;
   - états comptables et exports.
4. **La transmission des factures à une plateforme agréée et l'e-reporting,** qui relèvent de la réglementation de la facturation électronique.
5. **Les copies envoyées hors de l'ordinateur** (Google Drive, serveurs FTPS ou SFTP) : leur conservation dépend du service qui les reçoit. Les archives fiscales qui y sont déposées restent vérifiables par leur signature.
6. **L'assistant Clippy.**
7. **Les versions non officielles :**
   - les versions modifiées ou recompilées par un tiers, signalées « version non officielle » dans le logiciel ;
   - les versions de développement ;
   - toute version dont l'installeur ne correspond pas à l'empreinte SHA-256 publiée par l'éditeur.

Fait à **Nantes**, le **22/12/2026**,

Signature de l'éditeur du logiciel :

*Remarque : il est rappelé que l'établissement d'une fausse attestation est un délit pénal passible
de trois ans d'emprisonnement et de 45 000 € d'amende (code pénal [C. pén.], art. 441-1). L'usage
d'une fausse attestation est passible des mêmes peines.*

---

## II. Volet 2 : partie à remplir par l'entreprise qui utilise le logiciel

Dans le document complet, que l'éditeur signe pour tous les utilisateurs, ce volet reste en blanc :
l'utilisateur le complète et le signe. Le bouton « Volet 2 à signer » l'imprime aussi à part,
prérempli avec la raison sociale et le SIREN de la société ouverte et la date de mise en service
de son journal scellé.

Je soussigné, **[NOM Prénom]**, représentant légal de **[RAISON SOCIALE (SIREN)]**, certifie avoir acquis
ou téléchargé le **[DATE]**, auprès d'Andrei GACHE, le logiciel mentionné au volet 1 de cette
attestation.

J'atteste utiliser ce logiciel pour enregistrer les règlements de mes clients particuliers,
conformément à la réglementation fiscale en vigueur, depuis le **[DATE]** (date de mise en service
du journal scellé : Aide › Conformité, premier enregistrement).

Fait à **[VILLE]**, le **[DATE]**,

Signature du représentant légal :

*Remarque : il est rappelé que l'établissement d'une fausse attestation est un délit pénal passible
de trois ans d'emprisonnement et de 45 000 € d'amende (C. pén., art. 441-1). L'usage d'une fausse
attestation est passible des mêmes peines.*

---

## À la sortie de la 1.0.0

L'attestation est signée **avant** le build officiel, et intégrée à la 1.0.0 elle-même : chaque
utilisateur l'a dans Aide › Conformité, sans rien télécharger.

1. Le texte est définitif (relecture du 21/12/2026 : [attestation-relecture.md](attestation-relecture.md)).
2. Passer la version à 1.0.0 et poser la date de mise sur le marché dans
   `conformite::impression::MISE_SUR_LE_MARCHE` : le filigrane « MODÈLE » disparaît. Commit : la
   version candidate. **Rejouer sur ce commit la suite Rust complète et le parcours e2e** : on ne
   signe que ce qui a été vérifié.
3. Depuis ce commit exact, imprimer l'attestation complète (Aide › Conformité › « Attestation ») :
   son volet 2 est en blanc.
4. L'éditeur la date et signe son volet 1 (à la main puis scannée, ou par signature
   électronique). Le volet 2 reste vierge.
5. Déposer le PDF signé dans `src-tauri/attestation/attestation-signee-v1.pdf` et le commiter :
   c'est le seul changement après la signature. **Rien ne doit changer dans le périmètre de la
   conformité entre la signature et le build** (sinon : nouvelle signature).
6. Construire le build officiel (`npm run version:construire`), préparer la release GitHub en
   **brouillon**, vérifier que Aide › Conformité montre « Attestation signée » avec la bonne
   empreinte, puis publier la release ; publier aussi le PDF signé sur le site, avec son empreinte
   SHA-256.
7. Une nouvelle version majeure (racine différente de « 1 ») demande une nouvelle attestation :
   `attestation-signee-v2.pdf`.

**Dans anvaya**, une fois le PDF signé intégré : « Attestation signée » ouvre le PDF de
l'éditeur, que l'utilisateur imprime pour compléter et signer son volet 2 (un seul document, comme
le prévoit le § 390) ; « Volet 2 à signer » imprime le volet 2 seul, prérempli pour la société
ouverte, qui renvoie au volet 1 signé et cite son empreinte, à joindre à l'attestation signée.
Sans PDF signé, « Attestation » imprime le document complet (à faire signer par l'éditeur).
