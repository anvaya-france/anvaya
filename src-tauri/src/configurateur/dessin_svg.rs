//! Dessin d'une menuiserie pour l'impression (étape C7b) : la géométrie de l'écran
//! (src/app/core/configurateur/dessin.ts), portée opération par opération, et un SVG sans
//! interactivité ni classe CSS, lu par Typst sous la ligne du devis ou de la commande.
//! Les cas partagés de fixtures/dessin/cas.json gardent les deux calculs identiques.
//!
//! Le SVG est déterministe (nombres à 2 décimales) : le PDF reste reproductible. Les valeurs
//! viennent de la copie de configuration d'une ligne : elles sont contrôlées avant de dessiner.

use std::fmt::Write as _;

use serde::Serialize;

use super::dessin::{Dessin, Zone, OUVERTURES, REMPLISSAGES};

const DORMANT: f64 = 58.0;
const OUVRANT: f64 = 52.0;
const TRAVERSE: f64 = 64.0;
const PARCLOSE: f64 = 16.0;
const JEU: f64 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vue {
    Interieur,
    /// Imprimé : la vue intérieure seulement ; gardée pour que le calcul reste celui de l'écran
    /// (cas partagés).
    #[cfg_attr(not(test), allow(dead_code))]
    Exterieur,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub l: f64,
    pub h: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Trait {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub pointille: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Poignee {
    pub x: f64,
    pub y: f64,
    pub horizontale: bool,
    pub cle: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ZoneDessinee {
    pub chemin: Option<String>,
    pub rang: usize,
    pub ouverture: String,
    pub remplissage: String,
    pub ouvrant: Option<Rect>,
    pub vitrage: Rect,
    pub symbole: Vec<Trait>,
    pub croisillons: Vec<Trait>,
    pub poignee: Option<Poignee>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Cote {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub texte: String,
    pub tx: f64,
    pub ty: f64,
    pub vertical: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Geometrie {
    pub view_box: String,
    pub dormant: Rect,
    pub jour: Rect,
    pub traverses: Vec<Rect>,
    pub zones: Vec<ZoneDessinee>,
    pub cotes: Vec<Cote>,
    pub couleur: String,
    pub police: f64,
    #[serde(rename = "trait")]
    pub trait_: f64,
}

fn rect(x: f64, y: f64, l: f64, h: f64) -> Rect {
    Rect { x, y, l: l.max(0.0), h: h.max(0.0) }
}

fn interieur(r: Rect, marge: f64) -> Rect {
    rect(r.x + marge, r.y + marge, r.l - 2.0 * marge, r.h - 2.0 * marge)
}

fn trait_(x1: f64, y1: f64, x2: f64, y2: f64) -> Trait {
    Trait { x1, y1, x2, y2, pointille: false }
}

fn cote_paumelles(ouverture: &str) -> Option<char> {
    if ouverture.ends_with("_g") {
        Some('g')
    } else if ouverture.ends_with("_d") {
        Some('d')
    } else {
        None
    }
}

/// Traits du symbole d'une ouverture (vue intérieure), comme `symboleOuverture`.
fn symbole_ouverture(ouverture: &str, r: Rect) -> Vec<Trait> {
    let Rect { x, y, l, h } = r;
    let milieu_x = x + l / 2.0;
    let milieu_y = y + h / 2.0;
    let battant = |cote: char| -> Vec<Trait> {
        if cote == 'g' {
            vec![trait_(x + l, y, x, milieu_y), trait_(x + l, y + h, x, milieu_y)]
        } else {
            vec![trait_(x, y, x + l, milieu_y), trait_(x, y + h, x + l, milieu_y)]
        }
    };
    let soufflet = |pointille: bool| -> Vec<Trait> {
        vec![
            Trait { pointille, ..trait_(x, y, milieu_x, y + h) },
            Trait { pointille, ..trait_(x + l, y, milieu_x, y + h) },
        ]
    };
    let cote = cote_paumelles(ouverture);
    match (ouverture, cote) {
        (o, Some(c)) if o.starts_with("francaise") => battant(c),
        (o, Some(c)) if o.starts_with("oscillo") => [battant(c), soufflet(true)].concat(),
        ("soufflet", _) => soufflet(false),
        ("basculant", _) => vec![Trait { pointille: true, ..trait_(x, milieu_y, x + l, milieu_y) }],
        (o, Some(c)) if o.starts_with("coulissant") => {
            let vers = if c == 'g' { 1.0 } else { -1.0 };
            let debut = milieu_x - (vers * l) / 4.0;
            let fin = milieu_x + (vers * l) / 4.0;
            let pointe = l.min(h) / 10.0;
            vec![
                trait_(debut, milieu_y, fin, milieu_y),
                trait_(fin, milieu_y, fin - vers * pointe, milieu_y - pointe),
                trait_(fin, milieu_y, fin - vers * pointe, milieu_y + pointe),
            ]
        }
        _ => Vec::new(),
    }
}

fn croisillons(r: Rect, horizontaux: u32, verticaux: u32) -> Vec<Trait> {
    let mut traits = Vec::new();
    for i in 1..=horizontaux {
        let y = r.y + (r.h * f64::from(i)) / f64::from(horizontaux + 1);
        traits.push(trait_(r.x, y, r.x + r.l, y));
    }
    for i in 1..=verticaux {
        let x = r.x + (r.l * f64::from(i)) / f64::from(verticaux + 1);
        traits.push(trait_(x, r.y, x, r.y + r.h));
    }
    traits
}

fn poignee(ouverture: &str, ouvrant: Rect, cle: bool) -> Option<Poignee> {
    if ouverture == "fixe" {
        return None;
    }
    if ouverture == "soufflet" || ouverture == "basculant" {
        return Some(Poignee { x: ouvrant.x + ouvrant.l / 2.0, y: ouvrant.y + OUVRANT / 2.0, horizontale: true, cle });
    }
    let x = if cote_paumelles(ouverture) == Some('g') { ouvrant.x + ouvrant.l - OUVRANT / 2.0 } else { ouvrant.x + OUVRANT / 2.0 };
    Some(Poignee { x, y: ouvrant.y + ouvrant.h / 2.0, horizontale: false, cle })
}

#[allow(clippy::too_many_arguments)]
fn zone(cadre: Rect, ouverture: &str, remplissage: &str, h: u32, v: u32, chemin: Option<String>, rang: usize, cle: bool, avec_poignee: bool) -> ZoneDessinee {
    let fixe = ouverture == "fixe";
    let ouvrant = (!fixe).then(|| interieur(cadre, JEU));
    let vitrage = match ouvrant {
        None => interieur(cadre, PARCLOSE),
        Some(o) => interieur(o, OUVRANT),
    };
    ZoneDessinee {
        chemin,
        rang,
        ouverture: ouverture.to_string(),
        remplissage: remplissage.to_string(),
        ouvrant,
        vitrage,
        symbole: symbole_ouverture(ouverture, ouvrant.unwrap_or(vitrage)),
        croisillons: croisillons(vitrage, h, v),
        poignee: ouvrant.filter(|_| avec_poignee).and_then(|o| poignee(ouverture, o, cle)),
    }
}

fn miroir(z: ZoneDessinee, largeur: f64) -> ZoneDessinee {
    let r = |x: Rect| Rect { x: largeur - x.x - x.l, ..x };
    let t = |x: Trait| Trait { x1: largeur - x.x1, x2: largeur - x.x2, ..x };
    ZoneDessinee {
        ouvrant: z.ouvrant.map(r),
        vitrage: r(z.vitrage),
        symbole: z.symbole.into_iter().map(t).collect(),
        croisillons: z.croisillons.into_iter().map(t).collect(),
        poignee: z.poignee.map(|p| Poignee { x: largeur - p.x, ..p }),
        ..z
    }
}

/// `Math.round` de JavaScript (demi vers +∞), puis en texte.
fn arrondi(n: f64) -> String {
    format!("{}", (n + 0.5).floor() as i64)
}

/// Nombre écrit comme JavaScript l'écrit dans un gabarit (`${n}`) : entier sans décimale.
fn nombre_js(n: f64) -> String {
    if n == n.trunc() && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}

/// Géométrie complète du dessin, comme `geometrie` de l'écran.
pub fn geometrie(d: &Dessin, vue: Vue) -> Geometrie {
    let (l_, h_) = (d.largeur, d.hauteur);
    let dormant = rect(0.0, 0.0, l_, h_);
    let jour = interieur(dormant, DORMANT);
    let mut traverses = Vec::new();
    let mut zones = Vec::new();
    let cle = d.poignee == "cle";
    let avec_poignee = d.poignee != "aucune";
    let mut haut = jour.y;
    let mut bas = jour.y + jour.h;
    let mut bande = |z: &Zone, depuis_le_haut: bool, zones: &mut Vec<ZoneDessinee>, traverses: &mut Vec<Rect>| {
        if depuis_le_haut {
            let fin = z.hauteur.min(h_ - 2.0 * DORMANT) - TRAVERSE / 2.0;
            zones.push(zone(rect(jour.x, haut, jour.l, fin - haut), &z.ouverture, &z.remplissage, 0, 0, None, 0, cle, avec_poignee));
            traverses.push(rect(jour.x, fin, jour.l, TRAVERSE));
            haut = fin + TRAVERSE;
        } else {
            let debut = h_ - z.hauteur.min(h_ - 2.0 * DORMANT) + TRAVERSE / 2.0;
            zones.push(zone(rect(jour.x, debut, jour.l, bas - debut), &z.ouverture, &z.remplissage, 0, 0, None, 0, cle, avec_poignee));
            traverses.push(rect(jour.x, debut - TRAVERSE, jour.l, TRAVERSE));
            bas = debut - TRAVERSE;
        }
    };
    if let Some(z) = &d.imposte {
        bande(z, true, &mut zones, &mut traverses);
    }
    if let Some(z) = &d.allege {
        bande(z, false, &mut zones, &mut traverses);
    }
    let somme: f64 = d.vantaux.iter().map(|v| v.largeur).sum();
    let total = if somme == 0.0 { 1.0 } else { somme };
    let mut x = jour.x;
    for (i, v) in d.vantaux.iter().enumerate() {
        let l = (jour.l * v.largeur) / total;
        zones.push(zone(rect(x, haut, l, bas - haut), &v.ouverture, &v.remplissage, v.croisillons_h, v.croisillons_v, v.chemin.clone(), i + 1, cle, avec_poignee));
        x += l;
    }

    let police = 40f64.max(90f64.min(l_.max(h_) / 16.0));
    let ecart = police * 1.6;
    let mut cotes = vec![
        Cote { x1: 0.0, y1: h_ + ecart, x2: l_, y2: h_ + ecart, texte: arrondi(l_), tx: l_ / 2.0, ty: h_ + ecart + police * 1.15, vertical: false },
        Cote { x1: l_ + ecart, y1: 0.0, x2: l_ + ecart, y2: h_, texte: arrondi(h_), tx: l_ + ecart + police * 1.15, ty: h_ / 2.0, vertical: true },
    ];
    if d.vantaux.len() > 1 {
        let mut debut = 0.0;
        for v in &d.vantaux {
            let part = (l_ * v.largeur) / total;
            let xs = if vue == Vue::Interieur { [debut, debut + part] } else { [l_ - debut - part, l_ - debut] };
            cotes.push(Cote {
                x1: xs[0],
                y1: -ecart * 0.6,
                x2: xs[1],
                y2: -ecart * 0.6,
                texte: arrondi(part),
                tx: (xs[0] + xs[1]) / 2.0,
                ty: -ecart * 0.6 - police * 0.45,
                vertical: false,
            });
            debut += part;
        }
    }
    if let Some(z) = &d.imposte {
        cotes.push(Cote {
            x1: -ecart,
            y1: 0.0,
            x2: -ecart,
            y2: z.hauteur,
            texte: arrondi(z.hauteur),
            tx: -ecart - police * 0.55,
            ty: z.hauteur / 2.0,
            vertical: true,
        });
    }
    let marge = ecart + police * 1.6;
    Geometrie {
        view_box: format!("{} {} {} {}", nombre_js(-marge), nombre_js(-marge), nombre_js(l_ + 2.0 * marge), nombre_js(h_ + 2.0 * marge)),
        dormant,
        jour,
        traverses,
        zones: if vue == Vue::Interieur { zones } else { zones.into_iter().map(|z| miroir(z, l_)).collect() },
        cotes,
        couleur: if vue == Vue::Interieur { d.couleur_interieure.clone() } else { d.couleur_exterieure.clone() },
        police,
        trait_: 3f64.max(l_.max(h_) / 400.0),
    }
}

/// Couleur du remplissage d'un vitrage ou d'un panneau, comme `teinteRemplissage`.
fn teinte_remplissage(remplissage: &str, couleur_cadre: &str) -> String {
    match remplissage {
        "panneau" => couleur_cadre.to_string(),
        "depoli" => "#e6ebef".into(),
        _ => "#cfe4ef".into(),
    }
}

fn couleur_valide(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit())
}

/// Le dessin d'une copie de configuration est-il dessinable sans risque ? Tailles, nombres de
/// vantaux et de petits bois, ouvertures et remplissages connus, couleurs #rrggbb.
pub fn dessinable(d: &Dessin) -> bool {
    let taille = |x: f64| x.is_finite() && (1.0..=10_000.0).contains(&x);
    let ouverture = |o: &str| OUVERTURES.contains(&o);
    let remplissage = |r: &str| REMPLISSAGES.contains(&r);
    let zone_ok = |z: &Zone| taille(z.hauteur) && ouverture(&z.ouverture) && remplissage(&z.remplissage);
    taille(d.largeur)
        && taille(d.hauteur)
        && couleur_valide(&d.couleur_interieure)
        && couleur_valide(&d.couleur_exterieure)
        && d.vantaux.len() <= 10
        && d.imposte.as_ref().is_none_or(zone_ok)
        && d.allege.as_ref().is_none_or(zone_ok)
        && d.vantaux.iter().all(|v| {
            v.largeur.is_finite()
                && (0.0..=10_000.0).contains(&v.largeur)
                && ouverture(&v.ouverture)
                && remplissage(&v.remplissage)
                && v.croisillons_h <= 10
                && v.croisillons_v <= 10
        })
}

/// Nombre écrit dans le SVG : 2 décimales au plus, sans zéro inutile.
fn n(x: f64) -> String {
    let s = format!("{:.2}", x);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.to_string() }
}

/// SVG du dessin, vue de l'intérieur, pour l'impression ; `None` si le dessin n'est pas
/// dessinable. Comme le gabarit de l'écran (app-dessin-menuiserie), sans sélection ni clic :
/// cotes en gris (#71717a), police Inter.
pub fn svg(d: &Dessin) -> Option<String> {
    if !dessinable(d) {
        return None;
    }
    let g = geometrie(d, Vue::Interieur);
    let t = g.trait_;
    let mut s = String::new();
    // i18n-ignorer : balisage SVG
    let _ = write!(s, r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{}">"#, g.view_box);
    let rect = |s: &mut String, r: Rect, attributs: &str| {
        let _ = write!(s, r#"<rect x="{}" y="{}" width="{}" height="{}" {attributs}/>"#, n(r.x), n(r.y), n(r.l), n(r.h));
    };
    let ligne = |s: &mut String, x1: f64, y1: f64, x2: f64, y2: f64, attributs: &str| {
        let _ = write!(s, r#"<line x1="{}" y1="{}" x2="{}" y2="{}" {attributs}/>"#, n(x1), n(y1), n(x2), n(y2));
    };
    rect(&mut s, g.dormant, &format!(r##"fill="{}" stroke="#3f3f46" stroke-width="{}""##, g.couleur, n(t)));
    rect(&mut s, g.jour, &format!(r##"fill="#27272a" fill-opacity="0.12" stroke="#3f3f46" stroke-width="{}""##, n(t * 0.6)));
    for tr in &g.traverses {
        rect(&mut s, *tr, &format!(r##"fill="{}" stroke="#3f3f46" stroke-width="{}""##, g.couleur, n(t * 0.6)));
    }
    for z in &g.zones {
        if let Some(o) = z.ouvrant {
            rect(&mut s, o, &format!(r##"fill="{}" stroke="#3f3f46" stroke-width="{}""##, g.couleur, n(t * 0.8)));
        }
        let v = z.vitrage;
        rect(&mut s, v, &format!(r##"fill="{}" stroke="#3f3f46" stroke-width="{}""##, teinte_remplissage(&z.remplissage, &g.couleur), n(t * 0.5)));
        if z.remplissage == "vitrage" {
            ligne(
                &mut s,
                v.x + v.l * 0.15,
                v.y + v.h * 0.35,
                v.x + v.l * 0.35,
                v.y + v.h * 0.15,
                &format!(r##"stroke="#ffffff" stroke-opacity="0.8" stroke-width="{}" stroke-linecap="round""##, n(t * 2.0)),
            );
        } else if z.remplissage == "panneau" && v.l > 60.0 && v.h > 60.0 {
            rect(&mut s, Rect { x: v.x + 30.0, y: v.y + 30.0, l: v.l - 60.0, h: v.h - 60.0 }, &format!(r##"fill="none" stroke="#000000" stroke-opacity="0.25" stroke-width="{}""##, n(t)));
        }
        for c in &z.croisillons {
            let attributs = if z.remplissage == "panneau" {
                format!(r##"stroke="#000000" stroke-opacity="0.3" stroke-width="{}""##, n(t))
            } else {
                format!(r#"stroke="{}" stroke-width="26""#, g.couleur)
            };
            ligne(&mut s, c.x1, c.y1, c.x2, c.y2, &attributs);
        }
        for sy in &z.symbole {
            let pointilles = if sy.pointille { format!(r#" stroke-dasharray="{} {}""#, n(t * 6.0), n(t * 4.0)) } else { String::new() };
            ligne(&mut s, sy.x1, sy.y1, sy.x2, sy.y2, &format!(r##"stroke="#3f3f46" stroke-width="{}"{pointilles}"##, n(t * 0.7)));
        }
        if let Some(p) = z.poignee {
            let (x, y, l, h) = if p.horizontale { (p.x - 60.0, p.y - 9.0, 120.0, 18.0) } else { (p.x - 9.0, p.y - 60.0, 18.0, 120.0) };
            let _ = write!(s, r##"<rect x="{}" y="{}" width="{}" height="{}" rx="6" fill="#52525b"/>"##, n(x), n(y), n(l), n(h));
            if p.cle {
                let (cx, cy) = if p.horizontale { (p.x + 80.0, p.y) } else { (p.x, p.y + 85.0) };
                // i18n-ignorer : balisage SVG
                let _ = write!(s, r##"<circle cx="{}" cy="{}" r="11" fill="#d4a017" stroke="#52525b" stroke-width="3"/>"##, n(cx), n(cy));
            }
        }
    }
    let gris = format!(r##"stroke="#71717a" stroke-width="{}""##, n(t * 0.6));
    for c in &g.cotes {
        let p3 = g.police * 0.3;
        ligne(&mut s, c.x1, c.y1, c.x2, c.y2, &gris);
        let (dy, dx) = if c.vertical { (0.0, p3) } else { (p3, 0.0) };
        ligne(&mut s, c.x1, c.y1 - dy, c.x1 + dx, c.y1 + dy, &gris);
        ligne(&mut s, c.x2, c.y2 - dy, c.x2 + dx, c.y2 + dy, &gris);
        let rotation = if c.vertical { format!(r#" transform="rotate(-90 {} {})""#, n(c.tx), n(c.ty)) } else { String::new() };
        let _ = write!(
            s,
            r##"<text x="{}" y="{}" font-family="Inter" font-size="{}" text-anchor="middle" dominant-baseline="middle" fill="#71717a"{rotation}>{}</text>"##,
            n(c.tx),
            n(c.ty),
            n(g.police),
            c.texte
        );
    }
    s.push_str("</svg>");
    Some(s)
}

/// Taille d'impression du dessin (mm) : `cote_max` pour le plus grand côté du SVG.
pub fn largeur_imprimee(d: &Dessin, cote_max: f64) -> f64 {
    let g = geometrie(d, Vue::Interieur);
    let v: Vec<f64> = g.view_box.split(' ').filter_map(|x| x.parse().ok()).collect();
    match v.as_slice() {
        [_, _, l, h] if *l > 0.0 && *h > 0.0 => (cote_max * (l / h).min(1.0) * 100.0).round() / 100.0,
        _ => cote_max,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    /// Deux JSON égaux, nombres à 1e-6 près.
    fn egaux(a: &Value, b: &Value, chemin: &str) {
        match (a, b) {
            (Value::Number(x), Value::Number(y)) => {
                let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
                assert!((x - y).abs() < 1e-6, "{chemin} : {x} ≠ {y}");
            }
            (Value::Array(x), Value::Array(y)) => {
                assert_eq!(x.len(), y.len(), "{chemin} : longueurs");
                for (i, (u, v)) in x.iter().zip(y).enumerate() {
                    egaux(u, v, &format!("{chemin}[{i}]"));
                }
            }
            (Value::Object(x), Value::Object(y)) => {
                let mut cles: Vec<&String> = x.keys().chain(y.keys()).collect();
                cles.sort();
                cles.dedup();
                for k in cles {
                    egaux(x.get(k).unwrap_or(&Value::Null), y.get(k).unwrap_or(&Value::Null), &format!("{chemin}.{k}"));
                }
            }
            (Value::String(x), Value::String(y)) if chemin.ends_with("viewBox") => {
                let nombres = |s: &str| s.split(' ').map(|n| n.parse::<f64>().unwrap()).collect::<Vec<_>>();
                for (u, v) in nombres(x).iter().zip(nombres(y)) {
                    assert!((u - v).abs() < 1e-6, "{chemin} : {x} ≠ {y}");
                }
            }
            _ => assert_eq!(a, b, "{chemin}"),
        }
    }

    #[test]
    fn cas_partages_avec_l_ecran() {
        let cas: Value = serde_json::from_str(include_str!("../../../fixtures/dessin/cas.json")).unwrap();
        for c in cas.as_array().unwrap() {
            let description = c["description"].as_str().unwrap();
            let d: Dessin = serde_json::from_value(c["dessin"].clone()).unwrap();
            let vue = if c["vue"] == "exterieur" { Vue::Exterieur } else { Vue::Interieur };
            let obtenu = serde_json::to_value(geometrie(&d, vue)).unwrap();
            egaux(&obtenu, &c["attendu"], description);
        }
    }

    #[test]
    fn svg_imprimable_et_controle() {
        let cas: Value = serde_json::from_str(include_str!("../../../fixtures/dessin/cas.json")).unwrap();
        for c in cas.as_array().unwrap() {
            let d: Dessin = serde_json::from_value(c["dessin"].clone()).unwrap();
            let s = svg(&d).expect("dessinable");
            // Lisible par usvg (le moteur SVG de Typst), sans classe ni interactivité, déterministe.
            usvg::Tree::from_str(&s, &usvg::Options::default()).unwrap();
            assert!(!s.contains("class=") && !s.contains("currentColor") && !s.contains("data-"), "{s}");
            assert_eq!(svg(&d).unwrap(), s);
        }
        let d: Dessin = serde_json::from_value(cas[0]["dessin"].clone()).unwrap();
        let s = svg(&d).unwrap();
        assert!(s.contains(">1200</text>") && s.contains(">1450</text>") && s.contains(">600</text>"), "cotes");
        assert!(s.contains(r##"fill="#b5814a""##), "couleur intérieure");
        // Valeurs hors limites (copie modifiée à la main) : pas de dessin.
        for mauvais in [
            Dessin { couleur_interieure: "red".into(), ..d.clone() },
            Dessin { largeur: 0.0, ..d.clone() },
            Dessin { largeur: f64::NAN, ..d.clone() },
            Dessin { vantaux: vec![d.vantaux[0].clone(); 11], ..d.clone() },
        ] {
            assert!(svg(&mauvais).is_none());
        }
        let mut injection = d.clone();
        injection.vantaux[0].ouverture = "\"/><script/>".into();
        assert!(svg(&injection).is_none(), "ouverture inconnue");
        // Taille d'impression : le plus grand côté à 45 mm.
        assert!((largeur_imprimee(&d, 45.0) - 45.0 * 1776.0 / 2026.0).abs() < 0.01);
    }
}
