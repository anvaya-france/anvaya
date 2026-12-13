// Lettre (reçus et relances de la phase 6, courriers de la phase 14) : émetteur, destinataire
// dans la fenêtre de l'enveloppe, lieu et date, objet, corps, tableau éventuel, suite, signature.
#import "commun.typ": *

// Contenu d'une lettre, sans la page (plusieurs lettres s'impriment ensemble : lettres.typ).
#let corps-lettre(d) = {
  block(width: 100%, height: 74mm, {
    place(top + left, block(width: 90mm, {
      text(size: 11pt, weight: "bold", d.emetteur.nom)
      linebreak()
      text(size: 7.5pt, fill: gris, multi(d.emetteur.lignes))
    }))
    place(top + left, dx: 95mm, dy: 30mm, block(width: 85mm, height: 35mm, inset: (x: 4mm, y: 3mm), {
      set text(size: 9pt)
      text(weight: "semibold", d.destinataire.nom)
      linebreak()
      multi(d.destinataire.lignes)
    }))
  })
  align(right, d.lieuDate)
  // Lettre recommandée (mise en demeure), notre référence.
  if d.at("mention", default: none) != none {
    v(2mm)
    text(weight: "bold", upper(d.mention))
  }
  if d.at("reference", default: none) != none {
    v(1mm)
    text(size: 8pt, fill: gris, d.reference)
  }
  v(4mm)
  if d.objet != none [*Objet : #d.objet*]
  v(4mm)
  set par(justify: true, spacing: 1.1em)
  for p in d.corps { par(p) }
  // Tableau éventuel (factures réglées, factures à payer), puis la suite de la lettre.
  if d.at("tableau", default: none) != none {
    v(2mm)
    tableau-simple(d.tableau)
    v(2mm)
  }
  for p in d.at("conclusion", default: ()) { par(p) }
  v(8mm)
  align(right, multi(d.signature))
}

#let lettre(d) = page-document(d, corps-lettre(d))
