-- Textes standard traduits (i18n, phase 6) : les textes que les migrations écrivent en français
-- (modèles d'e-mail, lettres de relance, mentions, taux de TVA, conditions de paiement…) reçoivent
-- leur traduction anglaise et espagnole à l'ouverture de la base, tant que leur français n'a pas
-- changé (src-tauri/src/commun/textes_standard.rs).
--
-- `francais_standard` distingue une traduction posée automatiquement d'une traduction saisie :
-- c'est le texte français standard qu'elle traduit. NULL : traduction saisie par l'utilisateur,
-- jamais remplacée ni retirée par anvaya. Une traduction automatique dont le français a changé
-- ne sert plus (le document reprend le français) et se retire à l'ouverture suivante.
ALTER TABLE textes_traduits ADD COLUMN francais_standard TEXT;
