/** Flèches haut et bas, Début et Fin dans un menu déroulant : le focus passe d'un choix à l'autre. */
export function deplacerFocusMenu(event: KeyboardEvent, elements: HTMLElement[]): void {
  const n = elements.length;
  const actuel = elements.indexOf(document.activeElement as HTMLElement);
  const cibles: Record<string, number> = { ArrowDown: (actuel + 1) % n, ArrowUp: (actuel - 1 + n) % n, Home: 0, End: n - 1 };
  const cible = cibles[event.key];
  if (!n || cible === undefined) return;
  event.preventDefault();
  elements[cible].focus();
}
