// Plusieurs lettres (relances de la phase 6C) dans un seul PDF, pour les imprimer ensemble :
// une lettre par page, sans numérotation des pages.
#import "commun.typ": *
#import "lettre.typ": corps-lettre

#let lettres(d) = page-document(d.page, {
  for (i, l) in d.lettres.enumerate() {
    if i > 0 { pagebreak() }
    corps-lettre(l, s: style(d.page))
  }
})
