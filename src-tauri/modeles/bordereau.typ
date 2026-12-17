// Bordereau de remise de chèques (phase 6B) : émetteur, banque destinataire dans la fenêtre de
// l'enveloppe, compte crédité, chèques remis, nombre et total, cadre de signature.
#import "commun.typ": *

#let bordereau(d) = page-document(d, {
  en-tete(d)
  tableau-simple(d.tableau, s: style(d))
  bloc-signature(d.signature)
})
