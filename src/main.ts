import { chargerLangue } from "./app/core/i18n/chargement";

// La langue et ses traductions d'abord, l'application ensuite : les `$localize` évalués au
// chargement des modules (menu, titres des routes…) sont alors traduits. Ce fichier n'importe
// jamais l'application de façon statique (docs/i18n.md).
chargerLangue()
  .then(() => import("./demarrage"))
  .then(({ demarrer }) => demarrer())
  .catch((err) => console.error(err));
