// Attestation individuelle de l'éditeur (modèle de l'administration BOI-LETTRE-000242), toujours
// en français : référence, titre, note de validité, volet 1 (éditeur), volet 2 (entreprise
// utilisatrice), chacun avec ses paragraphes, ses listes, sa signature et sa remarque pénale.
#import "commun.typ": *

// Élément de liste : début en gras, suite, sous-liste éventuelle.
#let element(e) = {
  strong(e.gras)
  e.suite
  if e.sous.len() > 0 {
    list(marker: [–], spacing: 1mm, ..e.sous)
  }
}

#let bloc(b) = {
  if b.type == "texte" {
    par(b.texte)
  } else if b.type == "intitule" {
    par(strong(b.texte))
  } else if b.type == "liste" {
    // Un point de la liste ne se coupe pas entre deux pages.
    list(spacing: 2mm, ..b.elements.map(e => block(breakable: false, element(e))))
  } else if b.type == "signature" {
    v(2mm)
    grid(
      columns: (1fr, 1fr),
      column-gutter: 10mm,
      b.lieu,
      align(right, block(height: 26mm, b.libelle)),
    )
  } else if b.type == "remarque" {
    block(above: 3mm, below: 4mm, stroke: (top: 0.5pt + filet), inset: (top: 2mm), width: 100%,
      text(size: 8pt, style: "italic", fill: gris, b.texte))
  }
}

#let attestation(d) = page-document(d, {
  let s = style(d)
  set text(size: 9.5pt)
  set par(justify: true, spacing: 0.9em)
  text(size: 8pt, weight: "semibold", fill: s.accent, upper(d.reference))
  v(1mm)
  block(below: 1mm, text(size: 14pt, weight: "bold", d.titre))
  text(size: 9pt, fill: gris, d.sousTitre)
  line(length: 100%, stroke: 1pt + s.accent)
  for p in d.preambule {
    par(text(size: 9pt, p))
  }
  for volet in d.volets {
    block(above: 5mm, below: 3mm, breakable: false,
      text(size: 11pt, weight: "bold", fill: s.accent, volet.titre))
    for b in volet.blocs {
      bloc(b)
    }
  }
})
