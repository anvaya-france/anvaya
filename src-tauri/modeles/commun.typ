// Mise en page commune des documents d'anvaya.
// Les données arrivent déjà mises en forme (montants, dates) : ce fichier ne fait que la mise
// en page. Les textes des données sont insérés comme texte, jamais interprétés comme du Typst.

#let accent = rgb("#d97706")
#let encre = rgb("#18181b")
#let gris = rgb("#71717a")
#let filet = rgb("#e4e4e7")

// Tableau de lignes de texte → lignes séparées par des retours à la ligne.
#let multi(l) = if l == none or l.len() == 0 { none } else { l.join(linebreak()) }

// Paragraphes courts et discrets (mentions).
#let petits(l, taille: 7.5pt) = if l != none and l.len() > 0 {
  set text(size: taille, fill: gris)
  set par(spacing: 0.6em)
  for t in l { par(t) }
}

// Page A4, pied de page légal et numéro de page, rappel du document à partir de la page 2,
// filigrane éventuel (« BROUILLON », « PROJET »).
#let page-document(d, corps) = {
  set document(title: d.rappel, author: d.emetteur.nom)
  set text(font: "Inter", size: 8.5pt, lang: "fr", region: "FR", fill: encre, number-width: "tabular", hyphenate: false)
  set par(leading: 0.55em, spacing: 0.9em)
  set page(
    paper: "a4",
    flipped: d.at("paysage", default: false),
    margin: (top: 15mm, bottom: 22mm, x: 15mm),
    header: context {
      if here().page() > 1 {
        set text(size: 7.5pt, fill: gris)
        grid(columns: (1fr, auto), d.emetteur.nom, d.rappel + " (suite)")
      }
    },
    footer: context {
      set text(size: 6.5pt, fill: gris)
      line(length: 100%, stroke: 0.4pt + filet)
      grid(
        columns: (1fr, auto),
        column-gutter: 8mm,
        d.ligneLegale,
        if d.at("sansPagination", default: false) { "" } else { "Page " + counter(page).display("1 / 1", both: true) },
      )
    },
    background: if d.filigrane != none {
      rotate(-40deg, text(size: 110pt, weight: "bold", fill: luma(236), d.filigrane))
    },
  )
  corps
}

// En-tête : émetteur (et logo) à gauche, titre et numéro à droite, références sous l'émetteur,
// adresse du destinataire placée pour une enveloppe à fenêtre à droite
// (110 mm du bord gauche, 45 mm du haut de la feuille ; marges de 15 mm).
#let en-tete(d) = block(width: 100%, height: 74mm, {
  place(top + left, block(width: 90mm, {
    if d.emetteur.logo != none {
      box(height: 15mm, image(d.emetteur.logo, height: 15mm, fit: "contain"))
      v(2mm)
    }
    text(size: 11pt, weight: "bold", d.emetteur.nom)
    linebreak()
    text(size: 7.5pt, fill: gris, multi(d.emetteur.lignes))
  }))
  place(top + right, block(width: 80mm, align(right, {
    text(size: if d.titre.len() > 24 { 12pt } else { 15pt }, weight: "bold", fill: accent, upper(d.titre))
    linebreak()
    if d.numero != none {
      text(size: 10pt, weight: "semibold", "N° " + d.numero)
    } else {
      text(size: 9pt, fill: gris, d.at("sansNumero", default: "Numéro attribué à l'émission"))
    }
    linebreak()
    text(fill: gris, "Date : " + d.date)
  })))
  place(top + left, dy: 46mm, block(width: 88mm, {
    set text(size: 8pt)
    grid(
      columns: (auto, 1fr),
      column-gutter: 3mm,
      row-gutter: 1.3mm,
      ..d.references.map(r => (text(fill: gris, r.libelle), r.valeur)).flatten(),
    )
  }))
  place(top + left, dx: 95mm, dy: 30mm, block(width: 85mm, height: 35mm, inset: (x: 4mm, y: 3mm), {
    set text(size: 9pt)
    text(weight: "semibold", d.destinataire.nom)
    if d.destinataire.lignes.len() > 0 {
      linebreak()
      multi(d.destinataire.lignes)
    }
    if d.destinataire.attention != none {
      linebreak()
      text(size: 8pt, fill: gris, d.destinataire.attention)
    }
  }))
})

// Valeur d'une colonne pour une ligne (champs directs, colonnes de situation ou de livraison).
#let valeur(l, cle) = {
  if cle in ("marche", "avancement", "cumul", "deja") {
    if l.situation != none { l.situation.at(cle) } else { "" }
  } else if cle in ("commande", "reste") {
    if l.livraison != none { l.livraison.at(cle) } else { "" }
  } else {
    l.at(cle, default: "")
  }
}

// Colonnes du tableau : (titre, largeur, alignement, clé).
#let colonnes(c) = {
  let cols = ()
  if c.code { cols.push(("Code", 22mm, left, "code")) }
  cols.push(("Désignation", 1fr, left, "designation"))
  if c.situation {
    cols += (
      ("Marché HT", 21mm, right, "marche"),
      ("Avanc.", 13mm, right, "avancement"),
      ("Cumul HT", 21mm, right, "cumul"),
      ("Déjà facturé", 21mm, right, "deja"),
      ("TVA", 11mm, right, "tva"),
      ("Montant HT", 22mm, right, "total"),
    )
  } else {
    if c.livraison { cols.push(("Commandé", 17mm, right, "commande")) }
    cols.push((if c.livraison { "Livré" } else { "Qté" }, 13mm, right, "quantite"))
    cols.push(("Unité", 13mm, left, "unite"))
    if c.livraison { cols.push(("Reste", 13mm, right, "reste")) }
    if c.prix { cols.push(("PU HT", 21mm, right, "prix")) }
    if c.remise { cols.push(("Rem.", 11mm, right, "remise")) }
    if c.tva { cols.push(("TVA", 11mm, right, "tva")) }
    if c.prix { cols.push(("Total HT", 23mm, right, "total")) }
  }
  cols
}

#let designation(l) = {
  multi(l.designation)
  if l.description != none {
    linebreak()
    text(size: 7.5pt, fill: gris, multi(l.description))
  }
  // Code de configuration (étape U5), si le modèle le demande.
  if l.at("codeConfiguration", default: none) != none {
    linebreak()
    text(size: 7.5pt, fill: gris, l.codeConfiguration)
  }
  // Variantes d'un produit configuré (étape U4) : proposées, hors du total.
  let variantes = l.at("variantes", default: ())
  if variantes.len() > 0 {
    linebreak()
    text(size: 7.5pt, style: "italic", fill: gris, multi(variantes))
  }
  // Dessin d'un produit configuré (étape C7b), sous la description.
  if l.at("dessin", default: none) != none {
    block(above: 4pt, below: 2pt, image(l.dessin, width: l.dessinLargeur * 1mm))
  }
}

// Tableau des lignes ; l'en-tête se répète sur chaque page.
#let tableau-lignes(d) = {
  let cols = colonnes(d.colonnes)
  let n = cols.len()
  let cellules = ()
  for l in d.lignes {
    if l.type == "titre" {
      cellules.push(table.cell(colspan: n, inset: (top: 7pt, bottom: 4pt, x: 4pt), text(size: 9.5pt, weight: "bold", multi(l.designation))))
    } else if l.type == "texte" {
      cellules.push(table.cell(colspan: n, text(style: "italic", fill: gris, multi(l.designation))))
    } else if l.type == "sous_total" {
      cellules.push(table.cell(colspan: n - 1, align: right, text(weight: "semibold", "Sous-total")))
      cellules.push(text(weight: "semibold", l.total))
    } else {
      // Sous-ligne (éco-contribution, unités offertes, article obligatoire) : en retrait, grisée.
      let rattachee = l.at("rattachee", default: false)
      for c in cols {
        let cle = c.at(3)
        if cle == "designation" {
          if rattachee {
            cellules.push(pad(left: 3mm, text(fill: gris, [↳ ] + designation(l))))
          } else {
            cellules.push(if l.type == "deduction" { emph(designation(l)) } else { designation(l) })
          }
        } else if cle == "code" {
          cellules.push(text(size: 7pt, fill: gris, valeur(l, cle)))
        } else if cle == "total" {
          cellules.push(if rattachee { text(fill: gris, valeur(l, cle)) } else { text(weight: "semibold", valeur(l, cle)) })
        } else {
          cellules.push(if rattachee { text(fill: gris, valeur(l, cle)) } else { valeur(l, cle) })
        }
      }
    }
  }
  table(
    columns: cols.map(c => c.at(1)),
    align: (x, y) => cols.at(x).at(2) + top,
    stroke: (x, y) => if y > 0 { (bottom: 0.4pt + filet) },
    inset: (x: 4pt, y: 4pt),
    table.header(..cols.map(c => table.cell(fill: accent, align: c.at(2), text(size: 7.5pt, weight: "semibold", fill: white, c.at(0))))),
    ..cellules,
  )
}

// Totaux (jamais coupés en fin de page), mentions de la zone « totaux » à gauche.
#let bloc-totaux(d) = if d.totaux.len() > 0 {
  block(breakable: false, width: 100%, above: 4mm, grid(
    columns: (1fr, 80mm),
    column-gutter: 8mm,
    petits(d.mentions.totaux),
    grid(
      columns: (1fr, auto),
      row-gutter: 1.8mm,
      column-gutter: 4mm,
      ..d.totaux.map(t => if t.fort {
        (
          grid.cell(colspan: 2, line(length: 100%, stroke: 0.6pt + encre)),
          text(size: 9.5pt, weight: "bold", t.libelle),
          text(size: 9.5pt, weight: "bold", t.montant),
        )
      } else {
        (text(fill: gris, t.libelle), t.montant)
      }).flatten(),
    ),
  ))
}

#let bloc-signature(s) = if s != none {
  block(breakable: false, width: 100%, above: 5mm, grid(
    columns: (1fr, 85mm),
    column-gutter: 8mm,
    petits(s.textes),
    if s.cadre != none {
      block(width: 100%, height: 30mm, stroke: 0.5pt + filet, inset: 3mm, text(size: 7.5pt, fill: gris, s.cadre))
    },
  ))
}

#let bloc-reglement(r) = if r.len() > 0 {
  block(breakable: false, above: 5mm, stroke: (left: 1.5pt + accent), inset: (left: 3mm, y: 1mm), {
    set text(size: 8pt)
    r.join(linebreak())
  })
}

#let page-cgv(cgv) = if cgv != none {
  pagebreak()
  text(size: 10pt, weight: "bold", fill: accent, "Conditions générales de vente")
  v(3mm)
  set text(size: 6.8pt)
  set par(justify: true)
  columns(2, gutter: 6mm, multi(cgv))
}

// Tableau simple (phase 6 : bordereau de remise, reçu, lettres, relevés, états) : colonnes (titre,
// largeur en mm ou `none` pour le reste, alignement à droite), lignes de textes déjà mis en
// forme, ligne de total éventuelle en bas du tableau (`pied`), totaux sous le tableau.
#let tableau-simple(t) = {
  // Pas de texte justifié dans les cellules (une lettre justifie ses paragraphes).
  set par(justify: false)
  let cols = t.colonnes
  let pied = t.at("pied", default: none)
  // Style de chaque ligne (états comptables) : "titre" (en-tête d'un compte, sur fond), "total"
  // (sous-total en gras), rien sinon.
  let styles = t.at("styles", default: none)
  let style(i) = if styles == none or i >= styles.len() { none } else { styles.at(i) }
  let n = t.lignes.len()
  table(
    columns: cols.map(c => if c.largeur == none { 1fr } else { c.largeur * 1mm }),
    align: (x, y) => (if cols.at(x).droite { right } else { left }) + top,
    stroke: (x, y) => if pied != none and y == n + 1 { (top: 0.8pt + encre) } else if y > 0 { (bottom: 0.4pt + filet) },
    inset: (x: 4pt, y: 4pt),
    table.header(..cols.map(c => table.cell(
      fill: accent,
      align: if c.droite { right } else { left },
      text(size: 7.5pt, weight: "semibold", fill: white, c.titre),
    ))),
    ..t.lignes.enumerate().map(((i, l)) => {
      let s = style(i)
      if s == "titre" {
        l.map(c => table.cell(fill: luma(244), text(weight: "bold", c)))
      } else if s == "total" {
        l.map(c => text(weight: "bold", c))
      } else { l }
    }).flatten(),
    ..(if pied != none { pied.map(c => text(weight: "bold", c)) } else { () }),
  )
  if t.totaux.len() > 0 {
    block(breakable: false, width: 100%, above: 3mm, align(right, box(width: 80mm, grid(
      columns: (1fr, auto),
      row-gutter: 1.8mm,
      column-gutter: 4mm,
      ..t.totaux.map(x => if x.fort {
        (text(size: 9.5pt, weight: "bold", x.libelle), text(size: 9.5pt, weight: "bold", x.montant))
      } else {
        (text(fill: gris, x.libelle), x.montant)
      }).flatten(),
    ))))
  }
}
