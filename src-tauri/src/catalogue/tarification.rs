//! Barèmes et grilles de prix (étape C3a ; règles : docs/prix.md).
//!
//! Un barème donne un prix catalogue HT, indépendant du client : prix fixe (pour
//! `prix_pour` unités), pourcentage de remise sur le prix de base de l'article, ou grille
//! (lignes à conditions). Il s'applique à la date du document, entre `debut` et `fin`.
//! - Vente : parmi les barèmes qui s'appliquent, **le prix le plus bas l'emporte** (décision
//!   de l'utilisateur) ; à égalité, la plus grande priorité, puis le plus petit id.
//! - Achat : le barème de plus grande priorité, puis de plus petit id, donne le coût.
//! - Grille : parmi les lignes dont toutes les conditions sont vraies, la plus grande
//!   priorité, puis le plus petit id. Conditions évaluées avec le langage d'expression.

use std::collections::HashMap;
use std::str::FromStr;

use rusqlite::{Connection, OptionalExtension};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use super::calcul::{prix_net, CENT_POUR_CENT, COEFFICIENT_UN};
use super::prix::OriginePrix;
use crate::tr;
use crate::commun::calcul::diviser_arrondi;
use crate::commun::saisie::texte_sql;
use crate::error::Resultat;
use crate::expression::evaluation::{Contexte, Valeur};
use crate::expression::{unites, Expression};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SorteBareme {
    #[default]
    Vente,
    Achat,
}

impl SorteBareme {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Vente => "vente",
            Self::Achat => "achat",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "vente" => Self::Vente,
            "achat" => Self::Achat,
            _ => return None,
        })
    }
}
texte_sql!(SorteBareme);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypeBareme {
    #[default]
    Public,
    Promotion,
    Autre,
}

impl TypeBareme {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Public => "public",
            Self::Promotion => "promotion",
            Self::Autre => "autre",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "public" => Self::Public,
            "promotion" => Self::Promotion,
            "autre" => Self::Autre,
            _ => return None,
        })
    }
}
texte_sql!(TypeBareme);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Condition {
    pub operande: String,
    pub operateur: String,
    pub valeur: String,
    pub valeur_max: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LigneGrille {
    pub id: i64,
    pub prix_base: Option<i64>,
    pub remise: Option<i64>,
    pub formule: Option<String>,
    pub priorite: i64,
    pub conditions: Vec<Condition>,
}

impl LigneGrille {
    /// Seuil « à partir de » de la ligne (condition quantite >= N), en millièmes.
    pub fn quantite_min(&self) -> Option<i64> {
        self.conditions
            .iter()
            .find(|c| c.operande == "quantite" && c.operateur == "sup_egal")
            .and_then(|c| decimal(&c.valeur))
            .and_then(unites::vers_quantite)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bareme {
    pub id: i64,
    pub nom: String,
    pub sorte: SorteBareme,
    pub type_bareme: TypeBareme,
    pub prix_base: Option<i64>,
    pub remise: Option<i64>,
    pub prix_pour: i64,
    pub prix_min: Option<i64>,
    pub grille: Option<Vec<LigneGrille>>,
    pub debut: Option<String>,
    pub fin: Option<String>,
    pub priorite: i64,
}

impl Bareme {
    fn en_vigueur(&self, date: &str) -> bool {
        self.debut.as_deref().is_none_or(|d| d <= date) && self.fin.as_deref().is_none_or(|f| date <= f)
    }
}

/// Barèmes de chaque article (`article_id` : un seul article ; sinon tous), par id.
pub fn charger(conn: &Connection, article_id: Option<i64>) -> Resultat<HashMap<i64, Vec<Bareme>>> {
    let mut conditions: HashMap<i64, Vec<Condition>> = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT c.ligne_id, c.operande, c.operateur, c.valeur, c.valeur_max
           FROM grilles_prix_conditions c
           JOIN grilles_prix_lignes l ON l.id = c.ligne_id
           JOIN baremes b ON b.grille_id = l.grille_id
           JOIN articles_baremes ab ON ab.bareme_id = b.id
          WHERE ?1 IS NULL OR ab.article_id = ?1
          ORDER BY c.id",
    )?;
    for ligne in stmt.query_map([article_id], |r| {
        Ok((r.get::<_, i64>(0)?, Condition { operande: r.get(1)?, operateur: r.get(2)?, valeur: r.get(3)?, valeur_max: r.get(4)? }))
    })? {
        let (l, c) = ligne?;
        conditions.entry(l).or_default().push(c);
    }
    let mut lignes: HashMap<i64, Vec<LigneGrille>> = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT DISTINCT l.grille_id, l.id, l.prix_base, l.remise, l.formule, l.priorite
           FROM grilles_prix_lignes l
           JOIN baremes b ON b.grille_id = l.grille_id
           JOIN articles_baremes ab ON ab.bareme_id = b.id
          WHERE ?1 IS NULL OR ab.article_id = ?1
          ORDER BY l.grille_id, l.id",
    )?;
    for ligne in stmt.query_map([article_id], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            LigneGrille { id: r.get(1)?, prix_base: r.get(2)?, remise: r.get(3)?, formule: r.get(4)?, priorite: r.get(5)?, conditions: Vec::new() },
        ))
    })? {
        let (g, mut l) = ligne?;
        l.conditions = conditions.remove(&l.id).unwrap_or_default();
        lignes.entry(g).or_default().push(l);
    }
    let mut baremes: HashMap<i64, Vec<Bareme>> = HashMap::new();
    let mut stmt = conn.prepare(
        "SELECT ab.article_id, b.id, b.nom, b.sorte, b.type, b.prix_base, b.remise, b.prix_pour, b.prix_min, b.grille_id,
                b.debut, b.fin, b.priorite
           FROM baremes b JOIN articles_baremes ab ON ab.bareme_id = b.id
          WHERE ?1 IS NULL OR ab.article_id = ?1
          ORDER BY ab.article_id, b.id",
    )?;
    for ligne in stmt.query_map([article_id], |r| {
        let grille: Option<i64> = r.get(9)?;
        Ok((
            r.get::<_, i64>(0)?,
            grille,
            Bareme {
                id: r.get(1)?,
                nom: r.get(2)?,
                sorte: r.get(3)?,
                type_bareme: r.get(4)?,
                prix_base: r.get(5)?,
                remise: r.get(6)?,
                prix_pour: r.get(7)?,
                prix_min: r.get(8)?,
                grille: None,
                debut: r.get(10)?,
                fin: r.get(11)?,
                priorite: r.get(12)?,
            },
        ))
    })? {
        let (article, grille, mut b) = ligne?;
        b.grille = grille.map(|g| lignes.get(&g).cloned().unwrap_or_default());
        baremes.entry(article).or_default().push(b);
    }
    Ok(baremes)
}

/// Barèmes donnés par leur identifiant (plus-values des réponses du configurateur, étape C6).
pub fn charger_ids(conn: &Connection, ids: &[i64]) -> Resultat<HashMap<i64, Bareme>> {
    let mut baremes = HashMap::new();
    for &id in ids {
        if baremes.contains_key(&id) {
            continue;
        }
        let ligne = conn
            .query_row(
                "SELECT nom, sorte, type, prix_base, remise, prix_pour, prix_min, grille_id, debut, fin, priorite FROM baremes WHERE id = ?1",
                [id],
                |r| {
                    Ok((
                        r.get::<_, Option<i64>>(7)?,
                        Bareme {
                            id,
                            nom: r.get(0)?,
                            sorte: r.get(1)?,
                            type_bareme: r.get(2)?,
                            prix_base: r.get(3)?,
                            remise: r.get(4)?,
                            prix_pour: r.get(5)?,
                            prix_min: r.get(6)?,
                            grille: None,
                            debut: r.get(8)?,
                            fin: r.get(9)?,
                            priorite: r.get(10)?,
                        },
                    ))
                },
            )
            .optional()?;
        let Some((grille, mut b)) = ligne else { continue };
        if let Some(g) = grille {
            let mut lignes: Vec<LigneGrille> = conn
                .prepare("SELECT id, prix_base, remise, formule, priorite FROM grilles_prix_lignes WHERE grille_id = ?1 ORDER BY id")?
                .query_map([g], |r| {
                    Ok(LigneGrille { id: r.get(0)?, prix_base: r.get(1)?, remise: r.get(2)?, formule: r.get(3)?, priorite: r.get(4)?, conditions: Vec::new() })
                })?
                .collect::<rusqlite::Result<_>>()?;
            for l in &mut lignes {
                l.conditions = conn
                    .prepare("SELECT operande, operateur, valeur, valeur_max FROM grilles_prix_conditions WHERE ligne_id = ?1 ORDER BY id")?
                    .query_map([l.id], |r| Ok(Condition { operande: r.get(0)?, operateur: r.get(1)?, valeur: r.get(2)?, valeur_max: r.get(3)? }))?
                    .collect::<rusqlite::Result<_>>()?;
            }
            b.grille = Some(lignes);
        }
        baremes.insert(id, b);
    }
    Ok(baremes)
}

/// Ce que lisent les conditions et formules d'une grille.
#[derive(Debug, Clone, Default)]
pub struct ContexteTarif {
    /// AAAA-MM-JJ.
    pub date: String,
    /// Millièmes.
    pub quantite: i64,
    pub client_code: Option<String>,
    /// Nom de la liste de prix du client (client.tarif).
    pub tarif: Option<String>,
    pub article_code: Option<String>,
    pub article_designation: Option<String>,
    /// Code de la famille de l'article (article.famille).
    pub article_famille: Option<String>,
    /// Codes de sa famille et des familles parentes (article.familles).
    pub article_familles: Vec<String>,
    pub article_nature: Option<String>,
    /// Propriétés de l'article, par code (article.<code>).
    pub article_proprietes: HashMap<String, Valeur>,
    /// Produit configuré (étape C6) : réponses, variables et propriétés des articles choisis
    /// (`poignee.couleur`), par référence ; libellés des réponses choisies (`label(question)`).
    pub reponses: HashMap<String, Valeur>,
    pub libelles: HashMap<String, String>,
}

impl Contexte for ContexteTarif {
    fn valeur(&self, cle: &str) -> Valeur {
        let texte = |t: &Option<String>| t.clone().map_or(Valeur::Null, Valeur::Texte);
        match cle {
            "quantite" => Valeur::Nombre(unites::quantite(self.quantite)),
            "client.code" => texte(&self.client_code),
            "client.tarif" => texte(&self.tarif),
            "article.code" => texte(&self.article_code),
            "article.designation" => texte(&self.article_designation),
            "article.famille" => texte(&self.article_famille),
            "article.familles" => Valeur::Liste(self.article_familles.clone()),
            "article.nature" => texte(&self.article_nature),
            k => match k.strip_prefix("article.") {
                Some(code) => self.article_proprietes.get(code).cloned().unwrap_or(Valeur::Null),
                None => self.reponses.get(k).cloned().unwrap_or(Valeur::Null),
            },
        }
    }
    fn libelle(&self, question: &str) -> Option<String> {
        self.libelles.get(question).cloned()
    }
}

/// Le même contexte, avec `prix_base` (en euros) pour une formule de ligne de grille.
struct AvecPrixBase<'a>(&'a ContexteTarif, Option<i64>);

impl Contexte for AvecPrixBase<'_> {
    fn valeur(&self, cle: &str) -> Valeur {
        match (cle, self.1) {
            ("prix_base", Some(p)) => Valeur::Nombre(unites::prix(p)),
            ("prix_base", None) => Valeur::Null,
            _ => self.0.valeur(cle),
        }
    }
    fn libelle(&self, question: &str) -> Option<String> {
        self.0.libelle(question)
    }
}

fn decimal(texte: &str) -> Option<Decimal> {
    Decimal::from_str(&crate::commun::saisie::point_decimal(texte.trim())).ok()
}

/// Valeur d'une condition (texte en unités courantes) comparée à la valeur lue.
fn comparer(gauche: &Valeur, droite: &str) -> Option<std::cmp::Ordering> {
    match gauche {
        Valeur::Nombre(n) => decimal(droite).map(|d| n.cmp(&d)),
        Valeur::Texte(t) => Some(t.to_lowercase().cmp(&droite.trim().to_lowercase())),
        Valeur::Booleen(b) => {
            let d = matches!(droite.trim().to_lowercase().as_str(), "1" | "true" | "vrai" | "oui");
            Some(b.cmp(&d))
        }
        Valeur::Null | Valeur::Liste(_) => None,
    }
}

/// Une condition de ligne de grille est-elle vraie ? Règles du vide du langage : vide
/// « différent » de tout, faux pour les autres opérateurs.
pub fn condition_vraie(c: &Condition, ctx: &dyn Contexte) -> bool {
    use std::cmp::Ordering::*;
    let gauche = Expression::analyser(&c.operande).ok().and_then(|e| e.evaluer(ctx).ok()).unwrap_or(Valeur::Null);
    if gauche == Valeur::Null {
        return c.operateur == "different";
    }
    // Une liste (article.familles, choix multiple) : « égal » = contient, « dans » = en contient une.
    if let Valeur::Liste(elements) = &gauche {
        let contient = |v: &str| elements.iter().any(|e| e.to_lowercase() == v.trim().to_lowercase());
        return match c.operateur.as_str() {
            "egal" => contient(&c.valeur),
            "different" => !contient(&c.valeur),
            "dans" => serde_json::from_str::<Vec<serde_json::Value>>(&c.valeur).is_ok_and(|liste| {
                liste.iter().any(|v| contient(&v.as_str().map(String::from).unwrap_or_else(|| v.to_string())))
            }),
            _ => false,
        };
    }
    match c.operateur.as_str() {
        "egal" => comparer(&gauche, &c.valeur) == Some(Equal),
        "different" => comparer(&gauche, &c.valeur) != Some(Equal),
        "sup" => comparer(&gauche, &c.valeur) == Some(Greater),
        "sup_egal" => matches!(comparer(&gauche, &c.valeur), Some(Greater | Equal)),
        "inf" => comparer(&gauche, &c.valeur) == Some(Less),
        "inf_egal" => matches!(comparer(&gauche, &c.valeur), Some(Less | Equal)),
        "entre" => {
            matches!(comparer(&gauche, &c.valeur), Some(Greater | Equal))
                && c.valeur_max.as_deref().is_some_and(|m| matches!(comparer(&gauche, m), Some(Less | Equal)))
        }
        "dans" => serde_json::from_str::<Vec<serde_json::Value>>(&c.valeur).is_ok_and(|liste| {
            liste.iter().any(|v| {
                let texte = match v {
                    serde_json::Value::String(s) => s.clone(),
                    autre => autre.to_string(),
                };
                comparer(&gauche, &texte) == Some(Equal)
            })
        }),
        _ => false,
    }
}

/// Prix donné par un barème ou une ligne de grille.
enum Source {
    /// Prix pour `prix_pour` unités, 1/10 000 € HT.
    Fixe(i64),
    /// Remise sur le prix de base de l'article, centièmes de %.
    Remise(i64),
}

/// Ligne de grille retenue : toutes ses conditions sont vraies ; la plus grande priorité,
/// puis le plus petit id.
fn ligne_retenue<'a>(lignes: &'a [LigneGrille], ctx: &ContexteTarif) -> Option<&'a LigneGrille> {
    lignes
        .iter()
        .filter(|l| l.conditions.iter().all(|c| condition_vraie(c, ctx)))
        .max_by(|a, b| a.priorite.cmp(&b.priorite).then(b.id.cmp(&a.id)))
}

fn source_de_ligne(l: &LigneGrille, ctx: &ContexteTarif) -> Option<Source> {
    if let Some(r) = l.remise {
        return Some(Source::Remise(r));
    }
    if let Some(f) = &l.formule {
        let e = Expression::analyser(f).ok()?;
        let euros = e.nombre(&AvecPrixBase(ctx, l.prix_base)).ok()?;
        return unites::vers_prix(euros).filter(|p| *p >= 0).map(Source::Fixe);
    }
    l.prix_base.map(Source::Fixe)
}

/// Pourquoi un barème en formule ne donne pas de prix dans ce contexte : la formule de la ligne
/// retenue échoue, donne un prix trop grand ou négatif. `None` : rien d'anormal (pas de ligne
/// retenue, prix fixe, remise).
pub fn erreur_formule(b: &Bareme, ctx: &ContexteTarif) -> Option<String> {
    let l = ligne_retenue(b.grille.as_ref()?, ctx)?;
    if l.remise.is_some() {
        return None;
    }
    let f = l.formule.as_ref()?;
    let e = match Expression::analyser(f) {
        Ok(e) => e,
        Err(x) => return Some(x.message),
    };
    match e.nombre(&AvecPrixBase(ctx, l.prix_base)) {
        Err(x) => Some(x.message),
        Ok(euros) => match unites::vers_prix(euros) {
            None => Some(tr!("le prix est trop grand")),
            Some(p) if p < 0 => Some(tr!("le prix calculé est négatif ({montant} €)", montant = euros.round_dp(2))),
            Some(_) => None,
        },
    }
}

/// Prix proposé par un barème de vente : prix unitaire et remise de la ligne.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrixBareme {
    pub bareme_id: i64,
    pub nom: String,
    pub priorite: i64,
    /// Prix unitaire HT (1/10 000 €) ; avec une remise, le prix de base de l'article.
    pub prix: i64,
    /// Remise de la ligne, centièmes de %.
    pub remise: i64,
    pub origine: OriginePrix,
}

impl PrixBareme {
    /// Valeur exacte du prix net (comparaison sans arrondi).
    pub fn net(&self) -> i128 {
        self.prix as i128 * (CENT_POUR_CENT - self.remise) as i128
    }
}

/// Prix d'un barème de vente, s'il s'applique. `base` : prix de base de l'article (vide :
/// « sur demande », un barème en % ne s'applique pas).
pub fn appliquer(b: &Bareme, base: Option<i64>, ctx: &ContexteTarif) -> Option<PrixBareme> {
    if !b.en_vigueur(&ctx.date) {
        return None;
    }
    let (source, par_quantite) = match &b.grille {
        Some(lignes) => {
            let l = ligne_retenue(lignes, ctx)?;
            (source_de_ligne(l, ctx)?, l.conditions.iter().any(|c| c.operande == "quantite"))
        }
        None => match (b.prix_base, b.remise) {
            (Some(p), _) => (Source::Fixe(p), false),
            (None, Some(r)) => (Source::Remise(r), false),
            _ => return None,
        },
    };
    let (mut prix, mut remise) = match source {
        Source::Fixe(p) => (unitaire(p, b.prix_pour), 0),
        Source::Remise(r) => (base?, r),
    };
    if let Some(minimum) = b.prix_min {
        if prix_net(prix, remise) < minimum {
            prix = minimum;
            remise = 0;
        }
    }
    let origine = match (b.type_bareme, par_quantite) {
        (TypeBareme::Promotion, _) => OriginePrix::Promotion,
        (_, true) => OriginePrix::Quantite,
        _ => OriginePrix::Bareme,
    };
    Some(PrixBareme { bareme_id: b.id, nom: b.nom.clone(), priorite: b.priorite, prix, remise, origine })
}

/// Meilleur barème de vente : le prix net le plus bas ; à égalité, la plus grande
/// priorité, puis le plus petit id.
pub fn meilleur_prix(baremes: &[Bareme], base: Option<i64>, ctx: &ContexteTarif) -> Option<PrixBareme> {
    baremes
        .iter()
        .filter(|b| b.sorte == SorteBareme::Vente)
        .filter_map(|b| appliquer(b, base, ctx))
        .min_by(|a, b| a.net().cmp(&b.net()).then(b.priorite.cmp(&a.priorite)).then(a.bareme_id.cmp(&b.bareme_id)))
}

/// Coût donné par les barèmes d'achat : le barème qui s'applique de plus grande priorité,
/// puis de plus petit id. Un % s'applique au prix d'achat de l'article.
pub fn cout_achat(baremes: &[Bareme], prix_achat: i64, ctx: &ContexteTarif) -> Option<i64> {
    baremes
        .iter()
        .filter(|b| b.sorte == SorteBareme::Achat && b.en_vigueur(&ctx.date))
        .filter_map(|b| {
            let source = match &b.grille {
                Some(lignes) => source_de_ligne(ligne_retenue(lignes, ctx)?, ctx)?,
                None => match (b.prix_base, b.remise) {
                    (Some(p), _) => Source::Fixe(p),
                    (None, Some(r)) => Source::Remise(r),
                    _ => return None,
                },
            };
            let cout = match source {
                Source::Fixe(p) => unitaire(p, b.prix_pour),
                Source::Remise(r) => prix_net(prix_achat, r),
            };
            Some((b.priorite, b.id, cout))
        })
        .max_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)))
        .map(|(_, _, cout)| cout)
}

/// Prix d'un barème donné « pour » N unités, ramené à l'unité ; saturé au lieu de déborder
/// (sixième audit : un prix énorme repassait par les négatifs).
fn unitaire(prix: i64, prix_pour: i64) -> i64 {
    let v = diviser_arrondi(prix as i128 * COEFFICIENT_UN as i128, (prix_pour as i128).max(1));
    v.clamp(i64::MIN as i128, i64::MAX as i128) as i64
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use serde_json::Value;

    use super::*;
    use crate::expression::evaluation::ContexteSimple;

    fn texte(v: &Value) -> Option<String> {
        v.as_str().map(String::from)
    }

    fn condition(c: &Value) -> Condition {
        Condition {
            operande: texte(&c["operande"]).unwrap(),
            operateur: texte(&c["operateur"]).unwrap(),
            valeur: texte(&c["valeur"]).unwrap(),
            valeur_max: texte(&c["valeurMax"]),
        }
    }

    fn bareme(b: &Value) -> Bareme {
        Bareme {
            id: b["id"].as_i64().unwrap(),
            nom: texte(&b["nom"]).unwrap(),
            sorte: b["sorte"].as_str().and_then(SorteBareme::parse).unwrap_or_default(),
            type_bareme: b["type"].as_str().and_then(TypeBareme::parse).unwrap_or_default(),
            prix_base: b["prix"].as_i64(),
            remise: b["remise"].as_i64(),
            prix_pour: b["prixPour"].as_i64().unwrap_or(1000),
            prix_min: b["prixMin"].as_i64(),
            grille: b["grille"].as_array().map(|lignes| {
                lignes
                    .iter()
                    .map(|l| LigneGrille {
                        id: l["id"].as_i64().unwrap(),
                        prix_base: l["prix"].as_i64(),
                        remise: l["remise"].as_i64(),
                        formule: texte(&l["formule"]),
                        priorite: l["priorite"].as_i64().unwrap_or(0),
                        conditions: l["conditions"].as_array().map(|c| c.iter().map(condition).collect()).unwrap_or_default(),
                    })
                    .collect()
            }),
            debut: texte(&b["debut"]),
            fin: texte(&b["fin"]),
            priorite: b["priorite"].as_i64().unwrap_or(0),
        }
    }

    fn contexte(c: &Value) -> ContexteTarif {
        ContexteTarif {
            date: texte(&c["date"]).unwrap(),
            quantite: c["quantite"].as_i64().unwrap(),
            tarif: texte(&c["tarif"]),
            ..Default::default()
        }
    }

    fn cas() -> Value {
        serde_json::from_str(include_str!("../../../fixtures/tarification/cas.json")).unwrap()
    }

    #[test]
    fn baremes_de_vente() {
        for c in cas()["ventes"].as_array().unwrap() {
            let description = c["description"].as_str().unwrap();
            let baremes: Vec<Bareme> = c["baremes"].as_array().unwrap().iter().map(bareme).collect();
            let obtenu = meilleur_prix(&baremes, c["base"].as_i64(), &contexte(&c["contexte"]));
            let attendu = &c["attendu"];
            match obtenu {
                None => assert!(attendu.is_null(), "{description} : aucun prix, attendu {attendu}"),
                Some(p) => {
                    assert!(!attendu.is_null(), "{description} : prix inattendu {p:?}");
                    let origine = serde_json::to_value(p.origine).unwrap();
                    assert_eq!(
                        (p.prix, p.remise, origine, p.bareme_id),
                        (
                            attendu["prix"].as_i64().unwrap(),
                            attendu["remise"].as_i64().unwrap(),
                            attendu["origine"].clone(),
                            attendu["bareme"].as_i64().unwrap()
                        ),
                        "{description}"
                    );
                }
            }
        }
    }

    #[test]
    fn baremes_d_achat() {
        for c in cas()["achats"].as_array().unwrap() {
            let description = c["description"].as_str().unwrap();
            let baremes: Vec<Bareme> = c["baremes"].as_array().unwrap().iter().map(bareme).collect();
            let obtenu = cout_achat(&baremes, c["prixAchat"].as_i64().unwrap(), &contexte(&c["contexte"]));
            assert_eq!(obtenu, c["attendu"].as_i64(), "{description}");
        }
    }

    #[test]
    fn conditions_de_grille() {
        for c in cas()["conditions"].as_array().unwrap() {
            let description = c["description"].as_str().unwrap();
            let valeurs: HashMap<String, Valeur> = c["valeurs"]
                .as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| {
                    let valeur = match v {
                        Value::Bool(b) => Valeur::Booleen(*b),
                        Value::Number(n) => Valeur::Nombre(Decimal::from_str(&n.to_string()).unwrap()),
                        Value::String(s) => Valeur::Texte(s.clone()),
                        Value::Array(a) => Valeur::Liste(a.iter().map(|x| x.as_str().unwrap().to_string()).collect()),
                        _ => Valeur::Null,
                    };
                    (k.clone(), valeur)
                })
                .collect();
            let ctx = ContexteSimple { valeurs, ..Default::default() };
            assert_eq!(condition_vraie(&condition(&c["condition"]), &ctx), c["attendu"].as_bool().unwrap(), "{description}");
        }
    }
}
