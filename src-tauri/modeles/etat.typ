// État imprimé (phase 6D : balance âgée, liste des débiteurs ; tableaux de bord de la phase 13) :
// émetteur, titre et date, tableau avec sa ligne de total, notes. Portrait ou paysage (`paysage`).
#import "commun.typ": *

#let etat(d) = page-document(d, {
  let s = style(d)
  grid(
    columns: (1fr, auto),
    column-gutter: 8mm,
    align: (left + bottom, right + bottom),
    {
      if d.emetteur.logo != none {
        box(height: 12mm, image(d.emetteur.logo, height: 12mm, fit: "contain"))
        v(2mm)
      }
      text(size: 10pt, weight: "bold", d.emetteur.nom)
    },
    {
      text(size: 14pt, weight: "bold", fill: s.accent, d.titre)
      if d.at("sousTitre", default: none) != none {
        linebreak()
        text(size: 9pt, fill: gris, d.sousTitre)
      }
    },
  )
  v(6mm)
  tableau-simple(d.tableau, s: s)
  if d.at("notes", default: ()).len() > 0 {
    v(4mm)
    petits(d.notes)
  }
})
