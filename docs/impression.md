# Impression des documents (phase 5A)

Les devis, commandes, bons de livraison, factures et avoirs sont rendus en **PDF/A-3b** par
[Typst](https://typst.app), compilé dans l'application (aucun programme externe).

## Chaîne de rendu

1. `impression::donnees::construire` prépare les **données d'impression** à partir du document
   (`DocumentDetail`), de l'émetteur et des réglages des documents. Tout est mis en forme en
   français côté Rust : montants (`1 302,00 €`, espace fine pour les milliers, insécable avant
   le symbole), prix unitaires (2 à 4 décimales), quantités, dates, pourcentages.
2. Ces données sont passées au modèle Typst comme fichier virtuel `/donnees.json`, avec le logo
   (`/logo.png`, `/logo.jpg` ou `/logo.webp`).
3. `impression::rendu::rendre` compile `modeles/document.typ` (mise en page commune dans
   `modeles/commun.typ`) et produit le PDF.

Les modèles ne calculent rien et n'interprètent jamais les textes saisis comme du Typst.

### Reproductibilité

Polices embarquées (Inter, licence SIL OFL, `src-tauri/polices/`), pas d'horloge dans le
monde Typst, identifiant (`anvaya/<type>/<id>`) et date fixés (`emis_le` d'un document émis,
sinon `modifie_le`). Les mêmes données donnent les mêmes octets : les versions archivées sont
dédoublonnées par empreinte SHA-256.

## Mise en page

- A4, marges de 15 mm. En-tête : logo et émetteur à gauche, type et numéro à droite.
- **Adresse du destinataire** dans la fenêtre d'une enveloppe à fenêtre à droite : 110 mm du
  bord gauche, 45 mm du haut de la feuille (bloc de 85 × 35 mm).
- Tableau des lignes dont l'en-tête se répète sur chaque page ; bloc des totaux jamais coupé.
- Pied de page : raison sociale, forme et capital, SIRET, RCS/RM, APE, TVA ; « Page X / Y ».
- Filigrane « PROJET » (devis en cours) ou « BROUILLON » (facture, avoir, bon de livraison en
  préparation).
- Conditions générales de vente sur une dernière page, selon Préférences › Documents
  (devis par défaut ; commandes et factures au choix).
- Coordonnées bancaires de la banque par défaut sur les factures (désactivable).

| Document | Particularités |
|---|---|
| Devis | Mentions d'en-tête, cadre « Bon pour accord », attestation de TVA réduite |
| Commande | « Accusé de réception de commande », livraison prévue, conditions de paiement |
| Bon de livraison | Pas de prix : commandé, livré, reste ; cadre « Reçu par le client » |
| Facture | Acompte, situation (marché, avancement, cumul, déjà facturé, montant), solde (acomptes déduits, retenue de garantie, net à payer), RIB. A progress invoice is titled « Situation de travaux n° » for building trades, « Facture d'avancement n° » otherwise ([activite.md](activite.md)) |
| Avoir | Référence de la facture d'origine, « Total TTC de l'avoir » |

`modeles/lettre.typ` est la mise en page des lettres (reçus de paiement et relances de la phase 6,
courriers de la phase 14) ; un tableau simple (`tableau-simple` de `commun.typ`) peut suivre le
corps, puis une conclusion.

**Pièces qui ne sont pas des documents de vente (phase 6B)** : `impression/pieces.rs`, table
`fichiers_pieces` (jamais modifiée ni supprimée, dédoublonnée par empreinte), aperçu, enregistrement
et ouverture par `apercu_piece`, `enregistrer_pdf_piece`, `ouvrir_pdf_piece`.

| Pièce | Modèle | Archivage | Dossier |
|---|---|---|---|
| Bordereau de remise de chèques | `modeles/bordereau.typ` (en-tête commun, banque dans la fenêtre, tableau des chèques, cadre de signature) | À la validation ; servi tel quel ensuite. Brouillon : filigrane « BROUILLON », non archivé | `Remises de chèques\<année>\` |
| Reçu de paiement | `modeles/lettre.typ` avec le tableau des factures réglées | À chaque enregistrement ou ouverture (version distincte) | `Reçus de paiement\<année>\` |
| Lettre de relance | `modeles/lettre.typ` (mention « Lettre recommandée avec accusé de réception » au niveau 3, notre référence, tableau des factures, pénalités, total réclamé) | À la relance ; servie telle quelle ensuite | `Relances\<année>\` |
| Relevé de compte envoyé | `modeles/lettre.typ` (relevé : solde de départ, mouvements, solde de fin ; situation : échéances dues et crédits) | À l'envoi par email, rattaché au client (le dernier est servi) ; un simple aperçu n'est pas archivé | `Relevés de compte\<année>\` |

Plusieurs lettres de relance s'impriment ensemble avec `modeles/lettres.typ` (une lettre par page,
sans numérotation des pages : `sansPagination` du pied de page commun).

**États (phase 6D)** : `modeles/etat.typ` est le modèle générique des états (émetteur, titre, date,
tableau, notes), repris par les tableaux de bord de la phase 13. La balance âgée et la liste des
débiteurs l'utilisent en paysage (`paysage` de `page-document`). Ils ont une ligne de total en bas
du tableau (`pied` de `tableau-simple`). Les cellules des tableaux simples ne sont pas justifiées
(une lettre justifie ses paragraphes). Ces états, le relevé et la situation de compte sont des
aperçus : « Enregistrer le PDF… » écrit le PDF affiché (`enregistrer_apercu`), sans archive.

**Produit configuré (étape C7a)** : la désignation est le texte de la ligne (« Fenêtre bois Chêne Deux vantaux, 1200 × 1450 mm »), la description en petits caractères donne les réponses ; la pose et les autres articles ajoutés par la configuration sont des sous-lignes « ↳ ».

**Dessin des menuiseries (étape C7b)** : sur les devis et les commandes, le dessin vu de l'intérieur s'imprime sous la description d'une ligne configurée (plus grand côté 45 mm), si Préférences › Documents « Imprimer le dessin des produits configurés » est coché (par défaut).
- Le SVG est fait en Rust (`configurateur/dessin_svg.rs`) depuis le dessin de la copie de configuration, et passé à Typst comme fichier virtuel `/dessins/<ligne>.svg` (`impression/mod.rs`, `LigneImprimee.dessin`, `commun.typ` `designation`).
- Si le rendu échoue avec les dessins, le PDF est refait sans eux (avertissement « Les dessins des produits configurés n'ont pas pu être imprimés. »), puis sans le logo : un dessin ne bloque jamais une finalisation ni une émission.
- Version des modèles : `2026.12-2`.

## Archivage (table `documents_fichiers`, migration 0009)

| Origine | Quand |
|---|---|
| `emission` | Émission d'une facture ou d'un avoir, **dans la transaction d'émission** |
| `reconstitution` | Première demande du PDF d'un document émis avant l'impression |
| `finalisation` | Finalisation d'un devis |
| `envoi` | Envoi par email (phase 5C) |
| `export` | « Enregistrer le PDF… » |

- Une facture ou un avoir **ne s'émet qu'avec son PDF** (déclencheur) ; si le rendu échoue,
  l'émission est annulée et aucun numéro n'est consommé.
- Le PDF d'un document émis ne change plus : il est servi tel quel (aperçu, enregistrement,
  copie), même si l'entreprise change ensuite de nom, de logo ou de banque.
- Aucun fichier ne se modifie ; ceux d'un document émis ne se suppriment pas.
- L'émetteur figé (`documents_vente.emetteur`) contient aussi la banque imprimée.

## Dossier des documents

Les PDF émis (factures, avoirs) et finalisés (devis) sont copiés dans
`Documents\anvaya\<Type>\<année>\<Type> <numéro> - <client>.pdf` (le dossier `Documents\Carpentrius` d'avant le
renommage y est déplacé au premier lancement)
(réglable dans Préférences › Documents, copie automatique désactivable). Un fichier différent
du même nom est d'abord rangé dans `<année>\Historique\… (vN).pdf`. La base reste l'archive :
les sauvegardes la contiennent, pas le dossier.

## Aperçu et impression

« Aperçu PDF » ouvre le PDF dans la visionneuse intégrée (WebView2), servi par le protocole
`apercu` (`http://apercu.localhost/<jeton>`) ; l'impression se fait par le bouton de la
visionneuse. « Ouvrir dans le lecteur PDF » écrit le PDF dans le dossier des documents et
l'ouvre avec l'application PDF de Windows.

## Vérifier

- `cargo test impression` : rendu de chaque type, texte et position de l'adresse, PDF/A-3b,
  reproductibilité, archivage et déclencheurs, situation réimprimée à l'identique.
- `ANVAYA_ECHANTILLONS_DIR=<dossier> cargo test echantillons -- --ignored` écrit un PDF
  de chaque type, à relire (ou valider avec veraPDF).
