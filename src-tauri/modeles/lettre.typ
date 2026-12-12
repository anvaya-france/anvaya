// Lettre (relances de la phase 6, courriers de la phase 14) : émetteur, destinataire dans la
// fenêtre de l'enveloppe, lieu et date, objet, corps, signature.
#import "commun.typ": *

#let lettre(d) = page-document(d, {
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
  v(4mm)
  if d.objet != none [*Objet : #d.objet*]
  v(4mm)
  set par(justify: true, spacing: 1.1em)
  for p in d.corps { par(p) }
  v(8mm)
  align(right, multi(d.signature))
})
