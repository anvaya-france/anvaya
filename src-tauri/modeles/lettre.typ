// Lettre (reçus et relances de la phase 6, courriers de la phase 14) : émetteur, destinataire
// dans la fenêtre de l'enveloppe, lieu et date, objet, corps, tableau éventuel, suite, signature.
#import "commun.typ": *

// Contenu d'une lettre, sans la page (plusieurs lettres s'impriment ensemble : lettres.typ) ;
// `s` : le style de la page (la charte d'impression), sinon celui de la lettre.
#let corps-lettre(d, s: none) = {
  let st = if s == none { style(d) } else { s }
  block(width: 100%, height: 74mm, {
    place(top + left, block(width: 90mm, bloc-emetteur(d, st)))
    bloc-adresse(d, st)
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
  if d.objet != none { text(weight: "bold", libelle(st, "objet") + " " + d.objet) }
  v(4mm)
  set par(justify: true, spacing: 1.1em)
  for p in d.corps { par(p) }
  // Tableau éventuel (factures réglées, factures à payer), puis la suite de la lettre.
  if d.at("tableau", default: none) != none {
    v(2mm)
    tableau-simple(d.tableau, s: st)
    v(2mm)
  }
  for p in d.at("conclusion", default: ()) { par(p) }
  v(8mm)
  align(right, multi(d.signature))
}

#let lettre(d) = page-document(d, corps-lettre(d))
