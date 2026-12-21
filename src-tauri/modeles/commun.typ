// Mise en page commune des documents d'anvaya.
// Les données arrivent déjà mises en forme (montants, dates) : ce fichier ne fait que la mise
// en page. Les textes des données sont insérés comme texte, jamais interprétés comme du Typst.
//
// Le style (`d.style`) vient de la charte et du modèle d'impression choisi
// (`src/impression/modeles.rs`) ; sans style, ce sont les valeurs du modèle « Standard ».

#let encre = rgb("#18181b")
#let gris = rgb("#71717a")
#let filet = rgb("#e4e4e7")

// Style d'impression d'un document, chaque valeur absente remplacée par celle de « Standard ».
// Textes fixes des gabarits, dans la langue du document : `d.libelles`, préparé par
// src-tauri/src/impression/libelles.rs. Un document préparé sans eux reste en français.
#let libelles-fr = (
  suite: "(suite)", page: "Page", numero: "N°", numeroEmission: "Numéro attribué à l'émission",
  date: "Date :", sousTotal: "Sous-total", cgv: "Conditions générales de vente", objet: "Objet :",
  code: "Code", designation: "Désignation", marche: "Marché HT", avancement: "Avanc.", cumul: "Cumul HT",
  deja: "Déjà facturé", tva: "TVA", montant: "Montant HT", commande: "Commandé", livre: "Livré",
  quantite: "Qté", unite: "Unité", reste: "Reste", prix: "PU HT", remise: "Rem.", total: "Total HT",
  deuxPoints: " : ", emetteur: "Émetteur", client: "Client",
)
#let libelle(s, cle) = s.libelles.at(cle, default: libelles-fr.at(cle))

#let style(d) = {
  let s = d.at("style", default: none)
  if s == none { s = (:) }
  (
    accent: rgb(s.at("accent", default: "#d97706")),
    logoPosition: s.at("logoPosition", default: "dessus"),
    logoHauteur: s.at("logoHauteur", default: 15) * 1mm,
    nomEmetteur: s.at("nomEmetteur", default: true),
    titreAccent: s.at("titreAccent", default: true),
    adresseGauche: s.at("adresseGauche", default: false),
    enteteFace: s.at("enteteFace", default: false),
    enteteTableau: s.at("enteteTableau", default: "plein"),
    zebre: s.at("zebre", default: false),
    quadrillage: s.at("quadrillage", default: "lignes"),
    taille: s.at("taille", default: 8.5) * 1pt,
    marge: s.at("marge", default: 15) * 1mm,
    margeBas: s.at("margeBas", default: 22) * 1mm,
    references: s.at("references", default: true),
    signature: s.at("signature", default: true),
    pagination: s.at("pagination", default: true),
    paiement: s.at("paiement", default: "filet"),
    titres: s.at("titres", default: (:)),
    textePied: s.at("textePied", default: none),
    labels: s.at("labels", default: ()),
    libelles: d.at("libelles", default: (:)),
  )
}

// Titre d'une colonne : celui du modèle, sinon celui d'origine.
#let titre-colonne(s, cle, defaut) = s.titres.at(cle, default: defaut)

// Tableau de lignes de texte → lignes séparées par des retours à la ligne.
#let multi(l) = if l == none or l.len() == 0 { none } else { l.join(linebreak()) }

// Paragraphes courts et discrets (mentions).
#let petits(l, taille: 7.5pt) = if l != none and l.len() > 0 {
  set text(size: taille, fill: gris)
  set par(spacing: 0.6em)
  for t in l { par(t) }
}

// Page A4, pied de page légal et numéro de page, rappel du document à partir de la page 2,
// filigrane éventuel (« BROUILLON », « PROJET », « FACTICE » d'une société d'essai). Au-dessus de
// la ligne légale, toujours imprimée : les labels et le texte libre de la charte. Après elle, sur
// une facture ou un avoir émis : le repère du journal scellé (conformité anti-fraude).
#let page-document(d, corps) = {
  let s = style(d)
  set document(title: d.rappel, author: d.emetteur.nom)
  // Langue du document (césure, guillemets) : `d.langue`, sinon le français.
  let langue = d.at("langue", default: (lang: "fr", region: "FR"))
  set text(font: "Inter", size: s.taille, lang: langue.lang, region: langue.region, fill: encre, number-width: "tabular", hyphenate: false)
  set par(leading: 0.55em, spacing: 0.9em)
  set page(
    paper: "a4",
    flipped: d.at("paysage", default: false),
    margin: (top: s.marge, bottom: s.margeBas, x: s.marge),
    header: context {
      if here().page() > 1 {
        set text(size: 7.5pt, fill: gris)
        grid(columns: (1fr, auto), d.emetteur.nom, d.rappel + " " + libelle(s, "suite"))
      }
    },
    footer: context {
      set text(size: 6.5pt, fill: gris)
      if s.labels.len() > 0 {
        align(center, stack(dir: ltr, spacing: 5mm, ..s.labels.map(l => image(l, height: 10mm, fit: "contain"))))
        v(1mm)
      }
      if s.textePied != none {
        align(center, text(size: 7pt, s.textePied))
        v(0.5mm)
      }
      line(length: 100%, stroke: 0.4pt + filet)
      grid(
        columns: (1fr, auto),
        column-gutter: 8mm,
        if d.at("repere", default: none) == none { d.ligneLegale } else { d.ligneLegale + " · " + d.repere },
        if d.at("sansPagination", default: false) or not s.pagination { "" } else { libelle(s, "page") + " " + counter(page).display("1 / 1", both: true) },
      )
    },
    background: if d.filigrane != none {
      rotate(-40deg, text(size: 110pt, weight: "bold", fill: luma(236), d.filigrane))
    },
  )
  corps
}

// Logo de l'entreprise à la hauteur du modèle.
#let logo(d, s) = box(height: s.logoHauteur, image(d.emetteur.logo, height: s.logoHauteur, fit: "contain"))

// Émetteur : logo (au-dessus ou à côté), nom, coordonnées.
#let bloc-emetteur(d, s, avec-logo: true) = {
  let texte = {
    if s.nomEmetteur {
      text(size: 11pt, weight: "bold", d.emetteur.nom)
      linebreak()
    }
    text(size: 7.5pt, fill: gris, multi(d.emetteur.lignes))
  }
  if avec-logo and d.emetteur.logo != none and s.logoPosition == "cote" {
    grid(columns: (auto, 1fr), column-gutter: 3mm, align: horizon, logo(d, s), texte)
  } else {
    if avec-logo and d.emetteur.logo != none {
      logo(d, s)
      v(2mm)
    }
    texte
  }
}

// Intitulé d'un bloc de l'en-tête face à face (« Émetteur », « Client »).
#let intitule(t) = block(below: 1.2mm, text(size: 7pt, fill: gris, tracking: 0.4pt, upper(t)))

// Retrait du texte dans la fenêtre de l'enveloppe.
#let retrait-fenetre = (x: 4mm, y: 3mm)

// Ce que montre la fenêtre : nom, adresse, « À l'attention de » ; l'intitulé en face à face.
#let contenu-adresse(d, s, avec-intitule: false) = {
  set text(size: 9pt)
  if avec-intitule { intitule(d.destinataire.at("intitule", default: libelle(s, "client"))) }
  text(weight: "semibold", d.destinataire.nom)
  if d.destinataire.lignes.len() > 0 {
    linebreak()
    multi(d.destinataire.lignes)
  }
  if d.destinataire.at("attention", default: none) != none {
    linebreak()
    text(size: 8pt, fill: gris, d.destinataire.attention)
  }
}

// Adresse du destinataire, dans la fenêtre de l'enveloppe : 45 mm du haut de la feuille, à
// 110 mm du bord gauche (fenêtre à droite) ou à 20 mm (fenêtre à gauche), quelles que soient
// les marges.
#let bloc-adresse(d, s) = place(
  top + left,
  dx: (if s.adresseGauche { 20mm } else { 110mm }) - s.marge,
  dy: 45mm - s.marge,
  block(width: 85mm, height: 35mm, inset: retrait-fenetre, contenu-adresse(d, s)),
)

// En-tête : émetteur (et logo) à gauche, titre et numéro à droite, références sous l'émetteur,
// adresse du destinataire dans la fenêtre de l'enveloppe. Fenêtre à gauche : le logo seul en
// haut à gauche, l'émetteur et les références à droite sous le titre. Face à face : le logo et
// le titre en haut, puis l'émetteur à gauche et le destinataire dans la fenêtre à droite, sur
// la même ligne, chacun sous son intitulé ; les références dessous.
#let en-tete(d) = {
  let s = style(d)
  // Un grand logo au-dessus du nom repousse les références.
  let surplus = if d.emetteur.logo != none and s.logoPosition == "dessus" and not s.adresseGauche {
    calc.max(0mm, s.logoHauteur - 15mm)
  } else { 0mm }
  let references = block(width: 88mm, {
    set text(size: 8pt)
    grid(
      columns: (auto, 1fr),
      column-gutter: 3mm,
      row-gutter: 1.3mm,
      ..d.references.map(r => (text(fill: gris, r.libelle), r.valeur)).flatten(),
    )
  })
  let titre = block(width: 80mm, align(right, {
    text(size: if d.titre.len() > 24 { 12pt } else { 15pt }, weight: "bold", fill: if s.titreAccent { s.accent } else { encre }, upper(d.titre))
    linebreak()
    if d.numero != none {
      text(size: 10pt, weight: "semibold", libelle(s, "numero") + " " + d.numero)
    } else {
      text(size: 9pt, fill: gris, d.at("sansNumero", default: libelle(s, "numeroEmission")))
    }
    linebreak()
    text(fill: gris, libelle(s, "date") + " " + d.date)
  }))
  if s.enteteFace {
    // Le destinataire tombe dans la fenêtre : 45 mm du haut de la feuille, 110 mm du bord.
    block(width: 100%, height: 45mm - s.marge, above: 0mm, below: 0mm, {
      if d.emetteur.logo != none { place(top + left, logo(d, s)) }
      place(top + right, titre)
    })
    grid(
      columns: (110mm - s.marge, 85mm),
      block(width: 100mm - s.marge, inset: (top: retrait-fenetre.y), {
        intitule(libelle(s, "emetteur"))
        bloc-emetteur(d, s, avec-logo: false)
      }),
      block(width: 85mm, inset: retrait-fenetre, contenu-adresse(d, s, avec-intitule: true)),
    )
    if s.references {
      v(4mm)
      references
    }
    v(6mm)
  } else { block(width: 100%, height: 74mm + surplus, {
    if s.adresseGauche {
      if d.emetteur.logo != none { place(top + left, logo(d, s)) }
    } else {
      place(top + left, block(width: 90mm, bloc-emetteur(d, s)))
    }
    place(top + right, titre)
    if s.adresseGauche {
      place(top + right, dy: 18mm, block(width: 85mm, align(left, bloc-emetteur(d, s, avec-logo: false))))
      if s.references { place(top + right, dy: 46mm, block(width: 85mm, align(left, references))) }
    } else if s.references {
      place(top + left, dy: 46mm + surplus, references)
    }
    bloc-adresse(d, s)
  }) }
}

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

// Colonnes du tableau : (titre, largeur, alignement, clé). Les colonnes affichées viennent des
// lignes et du modèle d'impression (`c.unite`, `c.pu`), leurs titres du modèle. Les largeurs
// suivent la taille du texte (8,5 pt : celles d'origine).
#let colonnes(c, s) = {
  let k = s.taille / 8.5pt
  let cols = ()
  if c.code { cols.push((titre-colonne(s, "code", libelle(s, "code")), 22mm * k, left, "code")) }
  cols.push((titre-colonne(s, "designation", libelle(s, "designation")), 1fr, left, "designation"))
  if c.situation {
    cols += (
      (libelle(s, "marche"), 21mm * k, right, "marche"),
      (libelle(s, "avancement"), 13mm * k, right, "avancement"),
      (libelle(s, "cumul"), 21mm * k, right, "cumul"),
      (libelle(s, "deja"), 21mm * k, right, "deja"),
      (titre-colonne(s, "tva", libelle(s, "tva")), 11mm * k, right, "tva"),
      (libelle(s, "montant"), 22mm * k, right, "total"),
    )
  } else {
    if c.livraison { cols.push((libelle(s, "commande"), 17mm * k, right, "commande")) }
    cols.push((if c.livraison { libelle(s, "livre") } else { titre-colonne(s, "quantite", libelle(s, "quantite")) }, 13mm * k, right, "quantite"))
    if c.at("unite", default: true) { cols.push((titre-colonne(s, "unite", libelle(s, "unite")), 13mm * k, left, "unite")) }
    if c.livraison { cols.push((libelle(s, "reste"), 13mm * k, right, "reste")) }
    if c.prix and c.at("pu", default: true) { cols.push((titre-colonne(s, "prix", libelle(s, "prix")), 21mm * k, right, "prix")) }
    if c.remise { cols.push((titre-colonne(s, "remise", libelle(s, "remise")), 11mm * k, right, "remise")) }
    if c.tva { cols.push((titre-colonne(s, "tva", libelle(s, "tva")), 11mm * k, right, "tva")) }
    if c.prix { cols.push((titre-colonne(s, "total", libelle(s, "total")), 23mm * k, right, "total")) }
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

// En-tête d'une colonne selon le style du modèle : fond plein (texte blanc), fond clair ou filet.
#let cellule-entete(s, alignement, titre) = {
  if s.enteteTableau == "clair" {
    table.cell(fill: s.accent.lighten(85%), align: alignement, text(size: 7.5pt, weight: "semibold", fill: encre, titre))
  } else if s.enteteTableau == "filet" {
    table.cell(align: alignement, text(size: 7.5pt, weight: "semibold", fill: encre, titre))
  } else {
    table.cell(fill: s.accent, align: alignement, text(size: 7.5pt, weight: "semibold", fill: white, titre))
  }
}

// Traits du tableau : un filet sous chaque ligne, toutes les cellules, ou aucun ; un filet de la
// couleur sous l'en-tête « filet » (des deux côtés de la limite : la ligne suivante ne le cache pas).
#let traits(s) = (x, y) => {
  let base = if s.quadrillage == "complet" {
    (rest: 0.4pt + filet)
  } else if s.quadrillage == "lignes" and y > 0 {
    (bottom: 0.4pt + filet)
  } else { none }
  if s.enteteTableau != "filet" or y > 1 {
    base
  } else {
    let accent = if y == 0 { (bottom: 1pt + s.accent) } else { (top: 1pt + s.accent) }
    if base == none { accent } else { base + accent }
  }
}

// Options du tableau selon le style : une ligne sur deux sur fond gris clair (zébrage).
#let options-tableau(s) = if s.zebre { (fill: (x, y) => if y > 0 and calc.even(y) { luma(246) }) } else { (:) }

// Tableau des lignes ; l'en-tête se répète sur chaque page.
#let tableau-lignes(d) = {
  let s = style(d)
  let cols = colonnes(d.colonnes, s)
  let n = cols.len()
  let cellules = ()
  for l in d.lignes {
    if l.type == "titre" {
      cellules.push(table.cell(colspan: n, inset: (top: 7pt, bottom: 4pt, x: 4pt), text(size: 9.5pt, weight: "bold", multi(l.designation))))
    } else if l.type == "texte" {
      cellules.push(table.cell(colspan: n, text(style: "italic", fill: gris, multi(l.designation))))
    } else if l.type == "sous_total" {
      cellules.push(table.cell(colspan: n - 1, align: right, text(weight: "semibold", libelle(s, "sousTotal"))))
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
    stroke: traits(s),
    inset: (x: 4pt, y: 4pt),
    ..options-tableau(s),
    table.header(..cols.map(c => cellule-entete(s, c.at(2), c.at(0)))),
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

#let bloc-signature(sig) = if sig != none {
  block(breakable: false, width: 100%, above: 5mm, grid(
    columns: (1fr, 85mm),
    column-gutter: 8mm,
    petits(sig.textes),
    if sig.cadre != none {
      block(width: 100%, height: 30mm, stroke: 0.5pt + filet, inset: 3mm, text(size: 7.5pt, fill: gris, sig.cadre))
    },
  ))
}

#let bloc-reglement(r, s: style((:))) = if r.len() > 0 {
  block(breakable: false, above: 5mm, stroke: (left: 1.5pt + s.accent), inset: (left: 3mm, y: 1mm), {
    set text(size: 8pt)
    r.join(linebreak())
  })
}

// QR code de paiement SEPA (SVG préparé par anvaya) et sa légende.
#let qr-paiement(p) = {
  set align(center)
  image(bytes(p.qr), format: "svg", width: 24mm, alt: p.legendeQr)
  v(1mm)
  text(size: 6.5pt, fill: gris, p.legendeQr)
}

// Bloc de paiement des factures, selon le modèle : les lignes de règlement d'origine à filet de
// couleur (`d.reglement`), ou un encadré titré (`d.paiement` : libellés et valeurs, consigne).
// Dans les deux cas, le QR code SEPA à droite et les mentions de paiement dessous, si le modèle
// les demande.
#let bloc-paiement(d, s) = {
  let p = d.at("paiement", default: none)
  let qr = if p != none { p.at("qr", default: none) } else { none }
  let mentions = if p != none { p.at("mentions", default: ()) } else { () }
  if s.paiement == "encadre" and p != none {
    let details = {
      text(size: 11pt, weight: "semibold", fill: s.accent, p.titre)
      v(2.5mm)
      grid(
        columns: (auto, 1fr),
        column-gutter: 5mm,
        row-gutter: 1.8mm,
        ..p.lignes.map(l => (text(weight: "semibold", l.libelle), l.valeur)).flatten(),
      )
      if p.consigne != none {
        v(2.5mm)
        text(size: 7.5pt, fill: gris, p.consigne)
      }
    }
    block(
      breakable: false,
      above: 6mm,
      width: if qr != none { 135mm } else { 105mm },
      fill: luma(245),
      radius: 1.5mm,
      inset: 4mm,
      if qr != none { grid(columns: (1fr, 28mm), column-gutter: 5mm, details, qr-paiement(p)) } else { details },
    )
  } else if qr != none and d.reglement.len() > 0 {
    block(breakable: false, above: 5mm, grid(
      columns: (auto, 28mm),
      column-gutter: 8mm,
      block(stroke: (left: 1.5pt + s.accent), inset: (left: 3mm, y: 1mm), {
        set text(size: 8pt)
        d.reglement.join(linebreak())
      }),
      qr-paiement(p),
    ))
  } else {
    bloc-reglement(d.reglement, s: s)
  }
  if mentions.len() > 0 {
    v(2mm)
    petits(mentions)
  }
}

#let page-cgv(cgv, s: style((:))) = if cgv != none {
  pagebreak()
  text(size: 10pt, weight: "bold", fill: s.accent, libelle(s, "cgv"))
  v(3mm)
  set text(size: 6.8pt)
  set par(justify: true)
  columns(2, gutter: 6mm, multi(cgv))
}

// Tableau simple (phase 6 : bordereau de remise, reçu, lettres, relevés, états) : colonnes (titre,
// largeur en mm ou `none` pour le reste, alignement à droite), lignes de textes déjà mis en
// forme, ligne de total éventuelle en bas du tableau (`pied`), totaux sous le tableau.
#let tableau-simple(t, s: style((:))) = {
  // Pas de texte justifié dans les cellules (une lettre justifie ses paragraphes).
  set par(justify: false)
  let cols = t.colonnes
  let pied = t.at("pied", default: none)
  // Style de chaque ligne (états comptables) : "titre" (en-tête d'un compte, sur fond), "total"
  // (sous-total en gras), rien sinon.
  let styles = t.at("styles", default: none)
  let style-ligne(i) = if styles == none or i >= styles.len() { none } else { styles.at(i) }
  let n = t.lignes.len()
  table(
    columns: cols.map(c => if c.largeur == none { 1fr } else { c.largeur * 1mm }),
    align: (x, y) => (if cols.at(x).droite { right } else { left }) + top,
    stroke: (x, y) => if pied != none and y == n + 1 { (top: 0.8pt + encre) } else if y > 0 { (bottom: 0.4pt + filet) },
    inset: (x: 4pt, y: 4pt),
    table.header(..cols.map(c => table.cell(
      fill: s.accent,
      align: if c.droite { right } else { left },
      text(size: 7.5pt, weight: "semibold", fill: white, c.titre),
    ))),
    ..t.lignes.enumerate().map(((i, l)) => {
      let st = style-ligne(i)
      if st == "titre" {
        l.map(c => table.cell(fill: luma(244), text(weight: "bold", c)))
      } else if st == "total" {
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
