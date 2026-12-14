# Schémas pain.001 (virements SEPA)

Copies des schémas ISO 20022 `pain.001.001.09.xsd` et `pain.001.001.03.xsd` livrés avec le crate
`sepa` 0.5.0 (`tests/xsd/`, licence MIT ou Apache-2.0, https://github.com/hupe1980/sepa), qui y
explique pourquoi il les épingle (téléchargement ISO 20022 sous inscription, miroirs pas toujours
justes).

Ils servent seulement au test `achats::tests::virement_sepa_fichier_pain001` : le fichier de
virement préparé par anvaya est validé avec `xmllint --schema` quand `xmllint` est installé (le
test le dit quand il saute cette validation). Rien dans `src/` ne les lit.
