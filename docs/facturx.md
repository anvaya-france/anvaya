# Facture électronique Factur-X (phase 5B)

Chaque facture et chaque avoir émis est un **Factur-X, profil EN 16931** : le PDF/A-3b imprimé
(voir `docs/impression.md`) contient le fichier `factur-x.xml` (syntaxe UN/CEFACT CII, relation
« Alternative ») et les métadonnées XMP `fx` qui le déclarent. Le XML est produit **à
l'émission**, dans la même transaction que le numéro : si une règle EN 16931 n'est pas
respectée, l'émission est refusée avec un message en français et aucun numéro n'est consommé.
Les brouillons affichent les mêmes points en avertissement.

Bibliothèque : `en16931` + `en16931-formats` 0.13.0 (MIT/Apache), version épinglée.
Code : `src-tauri/src/impression/facturx.rs`.

## Correspondance des données

| EN 16931 | anvaya |
|---|---|
| BT-1 / BT-2 | Numéro, date d'émission |
| BT-3 | 380 facture (standard, situation, solde) ; **386** facture d'acompte ; **381** avoir |
| BT-9 / BT-20 | Échéance ; conditions de paiement (+ retenue de garantie) |
| BT-10 / BT-13 | Code service du client public ; référence du client |
| BT-23 | B/S/M selon la catégorie de l'opération ; **x4** pour la facture qui déduit des acomptes, x1 sinon |
| BG-3 | Facture d'origine d'un avoir ; factures d'acompte déduites |
| Vendeur (BG-4) | Raison sociale, nom commercial, SIREN (schéma 0002), TVA, adresse électronique SIREN (0225), contact |
| Acheteur (BG-7) | Nom, SIREN tiré du SIRET (0002), obligatoire pour une entreprise ou un organisme public ; hors de France, le numéro d'identification du pays sans schéma (BT-47-1 facultatif, [tiers.md](tiers.md)) ; TVA, adresse électronique (SIREN 0225, sinon email), adresse détaillée (pays en code ISO) |
| BT-8 | Option pour la TVA sur les débits : 3 « date de la facture » (CII 5), services ou mixte seulement |
| BT-72 | Date de livraison, sinon date du document |
| BG-15 | Adresse du chantier quand elle diffère de l'adresse de facturation ; toujours pour une livraison intracommunautaire |
| Lignes (BG-25) | Articles et lignes libres : quantité, unité UN/ECE, prix net, remise de ligne (BG-27) ; montant imposé (acompte, situation) : 1 × montant ; **acompte déduit : quantité −1** au prix de l'acompte |
| BG-20 | Remise globale : une remise de document par groupe de TVA ; pour un pourcentage, la base (BT-93) est celle du taux **sans l'éco-contribution**, jamais remisée |
| BT-127 | Sous-lignes (étape C4b) : « Éco-contribution de la ligne N », « Unités offertes de la ligne N », « Article obligatoire de la ligne N », « Article ajouté par la configuration de la ligne N » (étape C7a) (N = BT-126 de la ligne), jointe à la note d'avancement par « - » |
| BT-153 / BT-154 | Nom : première ligne de la désignation (le texte d'un produit configuré) ; description : la description de la ligne (les réponses d'un produit configuré) |
| BG-23 | Récapitulatif de TVA du document, regroupé par (catégorie, taux, motif) |
| BG-22 | Totaux du document ; BT-113 = 0 ; BT-115 = TTC |
| BG-16 | Moyen de la condition de paiement : virement 58 + IBAN/BIC de la banque figée à l'émission (1 sans IBAN), chèque 20, carte 48, espèces 10, prélèvement 59 + ICS |
| BG-1 | Mentions du document ; PMD pénalités, PMT indemnité de 40 € (clients professionnels), AAB escompte, chacune une fois ; les trois toujours pour une entreprise ou un organisme public, avoirs compris |

### Catégories de TVA

- Le **taux** porte sa catégorie (Préférences › TVA) : S pour un taux positif ; l'autoliquidation
  en **AE** (VATEX-FR-AE), l'exonération en **E**.
- La **catégorie comptable** du client la précise quand elle impose son taux : Union européenne
  **K** (VATEX-EU-IC), Export hors UE **G** (VATEX-EU-G), Sous-traitance BTP **AE**.
- **Franchise en base** : toutes les lignes en **E**, VATEX-FR-FRANCHISE, « TVA non applicable,
  art. 293 B du CGI » ; sans numéro de TVA, le SIREN sert de référence fiscale (BT-32).

### Unités

Chaque unité de vente porte son code UN/ECE (recommandation 20 : C62 unité, HUR heure, MTK m²,
LM mètre linéaire, LS forfait…), dans Bibliothèque › Référentiel › Unités de vente. Une ligne sans unité connue
est en C62.

## Choix français

- **Acomptes** : facture d'acompte en 386 ; la facture finale les déduit en lignes négatives
  (quantité −1), avec leurs références en BG-3 - forme préférée par la DGFiP.
- **Situations de travaux** : factures ordinaires (380) ; les codes 875–877 sont refusés en
  France.
- **Retenue de garantie** : pas de champ dédié dans EN 16931 ; elle figure en note et dans les
  conditions de paiement, les montants restent inchangés (BT-115 = TTC).
- **Avoir** : 381 avec la facture d'origine ; montants positifs.
- **Éco-contribution** : ligne de facture à part (même catégorie et taux que sa ligne), notée
  « Éco-contribution de la ligne N » ; elle ne compte pas dans la catégorie de l'opération
  (BT-23 reste B pour des marchandises). La plateforme choisie en phase 12 pourra demander une
  autre forme (charge de ligne).

## Règles françaises (phase 12)

Le circuit de chaque facture (plateforme ou e-reporting), les nouvelles mentions et les règles
BR-FR du flux 2 sont décrits dans [facture-electronique.md](facture-electronique.md). Les factures
aux entreprises et aux organismes publics passent toutes les règles françaises du validateur de
Super PDP depuis l'étape 12A.

## Vérifier

- `cargo test facturx` : modèle valide pour chaque cas (standard, acompte, situation, solde,
  avoir, autoliquidation, intracommunautaire, export, franchise, remise globale) et relecture du
  XML incorporé.
- `npm run verifier:facturx` (Java nécessaire) : télécharge Mustang-CLI dans `outils/` et valide
  chaque échantillon (PDF/A-3, schéma et règles Factur-X EN 16931), dont `14-eco-remise`
  (éco-contribution, unité offerte, remise de 10 %) et `15-avoir-eco` (avoir d'un retour).
- `npm run verifier:facturx:pdp` (réseau, sans compte) : les mêmes échantillons, plus ceux de
  l'étape 12A, envoyés au validateur de Super PDP, avec les règles françaises BR-FR pour les
  factures aux entreprises et aux organismes publics.
