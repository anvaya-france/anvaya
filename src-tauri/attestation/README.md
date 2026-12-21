# Attestation signée de l'éditeur

Ce dossier reçoit l'attestation de l'éditeur **signée** (modèle BOI-LETTRE-000242,
docs/attestation-modele.md), sous le nom `attestation-signee-v<version majeure>.pdf`
(`attestation-signee-v1.pdf` pour les versions 1.x).

- `build.rs` l'intègre à l'application quand le fichier de la version majeure compilée existe.
  Aide › Conformité montre alors « Attestation signée » (ce PDF) et « Volet 2 à signer » (le
  volet 2 prérempli pour la société ouverte) ; sans lui, « Attestation » imprime le document
  complet à faire signer par l'éditeur.
- Le fichier est le PDF imprimé par anvaya (bouton « Attestation »), daté et signé par l'éditeur,
  à la main puis scanné, ou par signature électronique. Son volet 2 reste en blanc : chaque
  utilisateur le complète et le signe (ou joint le volet 2 prérempli qu'anvaya imprime). Après sa signature, plus rien ne doit
  changer dans le périmètre de la conformité avant le build officiel (docs/conformite.md).
- Une nouvelle version majeure demande une nouvelle attestation : `attestation-signee-v2.pdf`.
