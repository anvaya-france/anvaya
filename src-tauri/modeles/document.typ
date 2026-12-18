// Documents de vente : devis, accusé de réception de commande, bon de livraison, facture
// (standard, acompte, situation, solde), avoir. `d` : données préparées par anvaya.
#import "commun.typ": *

#let document(d) = page-document(d, {
  let s = style(d)
  en-tete(d)
  if d.objet != none {
    text(weight: "semibold", libelle(s, "objet") + " ")
    d.objet
    parbreak()
  }
  petits(d.mentions.entete, taille: 8pt)
  if d.chantier != none {
    text(size: 8pt, fill: gris, d.libelleLieu + libelle(s, "deuxPoints") + d.chantier.join(", "))
    parbreak()
  }
  if d.introduction != none { par(multi(d.introduction)) }
  tableau-lignes(d)
  bloc-totaux(d)
  bloc-reglement(d.reglement, s: s)
  if s.signature { bloc-signature(d.signature) }
  if d.pied != none {
    v(3mm)
    par(multi(d.pied))
  }
  if d.mentions.pied.len() > 0 {
    v(3mm)
    petits(d.mentions.pied)
  }
  page-cgv(d.cgv, s: s)
})
