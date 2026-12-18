// Plusieurs lettres (relances de la phase 6C) dans un seul PDF, pour les imprimer ensemble :
// une lettre par page, sans numérotation des pages. Chaque lettre garde sa langue et ses textes
// fixes (`langue`, `libelles` de ses données figées ; le français pour une lettre d'avant).
#import "commun.typ": *
#import "lettre.typ": corps-lettre

#let lettres(d) = page-document(d.page, {
  for (i, l) in d.lettres.enumerate() {
    if i > 0 { pagebreak() }
    let s = style(d.page)
    s.insert("libelles", l.at("libelles", default: (:)))
    let langue = l.at("langue", default: (lang: "fr", region: "FR"))
    set text(lang: langue.lang, region: langue.region)
    corps-lettre(l, s: s)
  }
})
