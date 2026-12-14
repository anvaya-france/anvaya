# Envoi des documents par email (phase 5C)

Les devis, accusés de réception de commande, bons de livraison, factures et avoirs s'envoient
depuis leur fiche (« Envoyer par email »), avec leur PDF, par le serveur SMTP de la messagerie de
l'entreprise. OpenConcerto ouvrait le logiciel de messagerie du poste ; anvaya envoie
lui-même et garde la trace de chaque envoi.

Code : `src-tauri/src/email/` (bibliothèque `lettre` ≥ 0.11.26, TLS de Windows).

## Réglages (Préférences › Email)

- Serveur, port, chiffrement : **SSL/TLS (465)** ou **STARTTLS (587)** ; « aucun » seulement
  pour un serveur de ce poste (localhost). Préréglages : Gmail, Outlook / Microsoft 365, OVH,
  Orange, Free, Infomaniak, Ionos.
- Identifiant et **mot de passe : rangé dans le gestionnaire d'identifiants de Windows**
  (« Informations d'identification Windows », entrée `smtp:<identifiant>@<serveur>#…`), jamais
  dans la base ni dans les sauvegardes. Il suit le serveur et l'identifiant s'ils changent.
- Expéditeur (nom affiché, adresse), adresse de réponse, copie cachée à soi-même, signature.
- « Envoyer un email de test » : un message à l'adresse d'expédition.
- Gmail demande un **mot de passe d'application** ; Microsoft 365 a désactivé par défaut
  l'identification SMTP par mot de passe fin 2026 (l'administrateur peut la rétablir ; la
  connexion Microsoft viendra plus tard).

## Modèles (Paramètres › Modèles d'email)

Un modèle par type de document est livré et proposé par défaut. Variables, remplacées à l'envoi :

`{type_document} {numero} {date} {objet} {reference_client} {total_ht} {total_ttc}
{net_a_payer} {echeance} {validite} {client} {code_client} {contact} {formule} {entreprise}
{telephone} {email} {site_web} {commercial} {signature}`

- `{formule}` : « Bonjour Madame Roux, » (contact du document ou client particulier avec sa
  civilité), sinon « Madame, Monsieur, ».
- `{signature}` : la signature des réglages, qui peut elle-même utiliser les variables.
- Une variable inconnue ou une accolade non fermée est refusée à l'enregistrement.

## Envoi

- **Destinataire proposé** : l'email du contact du document, sinon du contact principal, sinon
  du client ; les autres contacts du client sont proposés en un clic.
- **Pièce jointe** : l'**original figé** d'une facture ou d'un avoir émis (Factur-X), sinon le
  PDF du document tel qu'il est ; nom de fichier sans accents.
- Envoi hors du verrou de la base (délai de 30 s au plus).
- Chaque envoi, réussi ou non, est inscrit au **journal** (onglet « Fichiers » › « Envois par
  email ») ; un envoi réussi figure aussi dans l'historique (« Envoyé par email ») et la version
  envoyée d'un document non figé est archivée.
- Peuvent s'envoyer : devis en attente ou accepté (un devis en cours se finalise d'abord),
  commande en cours ou clôturée, bon de livraison validé, facture émise (non annulée), avoir émis.
- Erreurs en français : identification refusée, adresse refusée, message trop volumineux,
  serveur injoignable, connexion refusée, chiffrement ou port incohérents.

## Documents d'achat (phase 7A)

Demandes de prix et commandes fournisseurs s'envoient par la même boîte (`app-envoi-email` avec
une `source`). Modèles livrés « Demande de prix » et « Commande fournisseur », variables en plus :
`{fournisseur}`, `{notre_numero_client}`, `{livraison}`. Destinataire proposé : le contact du
document, sinon les contacts et l'email du fournisseur. L'envoi est inscrit au journal avec
`document_type` = `demande_prix` ou `commande_fournisseur` ; le journal d'un document de vente
ne montre que les types de vente (`envoi::lister_types`). Voir [achats.md](achats.md).

## Vérifier

- `cargo test email` : modèles, réglages et coffre (en mémoire), envoi réel vers un petit
  serveur SMTP de test (destinataires, copie cachée, PDF joint identique à l'original), journal.
- `npm run e2e` (scénario `70-email`) : réglages, email de test, modèle, envoi d'une facture et
  d'un devis, échec quand le serveur est arrêté. Les essais utilisent un coffre en mémoire : le
  gestionnaire d'identifiants de Windows n'est jamais touché.

## Relances et pièces jointes multiples (phase 6C)

Un email peut porter plusieurs PDF : `envoi::construire_canal` (SMTP et Microsoft Graph) prend
une liste de pièces jointes. Au-delà de 3 Mo, Graph crée un brouillon puis une session de
téléversement par pièce. Une relance par email joint la lettre et, si son niveau le prévoit,
les factures (leur original figé) ; l'envoi est inscrit au journal `envois_email` avec
`document_type = 'relance'` (absent du journal d'un document de vente). Voir
[relances.md](relances.md).

## Relevé de compte (phase 6D)

« Envoyer par email » sur le relevé d'un client ouvre la même boîte d'envoi (`app-envoi-email`
avec une `source` fournie par l'écran). Destinataire proposé : le contact principal, sinon
l'email du client. Objet et texte : Préférences › Relances. Le relevé (ou la situation) est joint
en PDF. L'envoi est inscrit au journal avec `document_type = 'releve'` et l'identifiant du
client ; envoyé, le PDF est archivé et rattaché au client. Voir
[reglements.md](reglements.md#statements-and-reports-as-at-a-date-6d).

