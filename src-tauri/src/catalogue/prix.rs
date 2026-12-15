//! Proposition de prix de vente pour un client (règles : docs/prix.md) et vue
//! d'ensemble des prix (Bibliothèque › Tarifs et promotions).
//!
//! Le meilleur prix l'emporte : le départ (liste de prix du client, sinon prix de base),
//! la remise client sur ce départ et le meilleur barème du catalogue (promotion, prix par
//! quantité…) donnent chacun un prix net ; le plus bas est proposé. Les remises ne se
//! cumulent jamais. Sans prix de base ni barème : « Prix sur demande ».

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::calcul::{self, CENT_POUR_CENT};
use super::evaluation::Catalogue;
use super::remises;
use super::regles;
use super::tarification::{self, TypeBareme};
use crate::error::{AppError, Resultat};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextePrix {
    pub client_id: Option<i64>,
    /// Liste de prix imposée par le document ; sinon celle du client.
    pub tarif_id: Option<i64>,
    /// AAAA-MM-JJ ; aujourd'hui par défaut.
    pub date: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OriginePrix {
    Base,
    Tarif,
    Quantite,
    Promotion,
    RemiseClient,
    /// Barème qui n'est ni une promotion ni un prix par quantité.
    Bareme,
    /// Règle de prix (fixer_prix, ou règles de remise).
    Regle,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrixPropose {
    /// Prix unitaire HT à reporter sur la ligne (1/10 000 €).
    pub prix_unitaire: i64,
    /// Remise de la ligne, en centièmes de %.
    pub remise: i64,
    /// Prix unitaire net après remise.
    pub prix_net: i64,
    /// Prix de vente de base de l'article.
    pub prix_base: i64,
    pub origine: OriginePrix,
    pub libelle: String,
    /// « Prix sur demande » : ni prix de base ni barème ; le prix est à saisir.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sur_demande: bool,
}

struct LignePrix {
    tarif: Option<String>,
    quantite_min: i64,
    prix: Option<i64>,
    remise: Option<i64>,
    debut: Option<String>,
    fin: Option<String>,
    libelle: Option<String>,
}

impl LignePrix {
    fn applicable(&self, quantite: i64, date: &str) -> bool {
        self.quantite_min <= quantite
            && self.debut.as_deref().is_none_or(|d| d <= date)
            && self.fin.as_deref().is_none_or(|f| date <= f)
    }
}

struct Candidat {
    prix: i64,
    remise: i64,
    origine: OriginePrix,
    libelle: String,
}

impl Candidat {
    /// Valeur exacte du prix net (comparaison sans arrondi).
    fn net(&self) -> i128 {
        self.prix as i128 * (CENT_POUR_CENT - self.remise) as i128
    }
}

/// Un candidat examiné (« Pourquoi ce prix ? »).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CandidatDetail {
    pub libelle: String,
    pub origine: OriginePrix,
    pub prix_unitaire: i64,
    pub remise: i64,
    pub prix_net: i64,
    pub retenu: bool,
}

/// Prix proposé et ce qui y a conduit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DetailPrix {
    pub propose: PrixPropose,
    pub candidats: Vec<CandidatDetail>,
    /// Règles de prix appliquées, dans l'ordre.
    pub regles: Vec<String>,
    /// Éco-contribution HT par unité (1/10 000 €), sur une ligne à part et sans remise.
    #[serde(skip_serializing_if = "est_nul")]
    pub eco_contribution: i64,
    /// Unités offertes (millièmes) par une règle « quantité offerte » : ligne à 0 €.
    #[serde(skip_serializing_if = "est_nul")]
    pub quantite_offerte: i64,
}

fn est_nul(v: &i64) -> bool {
    *v == 0
}

pub fn proposer(conn: &Connection, article_id: i64, contexte: &ContextePrix, quantite: i64) -> Resultat<PrixPropose> {
    Ok(detailler(conn, article_id, contexte, quantite)?.propose)
}

/// Date de la vente : celle du contexte, sinon aujourd'hui.
pub fn date_de(conn: &Connection, contexte: &ContextePrix) -> Resultat<String> {
    Ok(match &contexte.date {
        Some(d) => d.clone(),
        None => conn.query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))?,
    })
}

/// Prix proposé, avec tous les candidats examinés (le moins cher l'emporte).
pub fn detailler(conn: &Connection, article_id: i64, contexte: &ContextePrix, quantite: i64) -> Resultat<DetailPrix> {
    let date = date_de(conn, contexte)?;
    let mut catalogue = Catalogue::charger_au(conn, &date)?;
    catalogue.ajouter_fournisseurs(conn, &[article_id])?;
    let regles_actives = regles::lister(conn, true)?;
    detailler_avec(conn, &catalogue, &regles_actives, article_id, contexte, quantite, &date)
}

/// Comme `detailler`, avec un catalogue (chargé à `date`) et des règles déjà lus : la
/// préparation des lignes d'un document les lit une fois pour toutes ses lignes.
pub fn detailler_avec(
    conn: &Connection,
    catalogue: &Catalogue,
    regles_actives: &[regles::RegleDePrix],
    article_id: i64,
    contexte: &ContextePrix,
    quantite: i64,
    date: &str,
) -> Resultat<DetailPrix> {
    detailler_interne(conn, catalogue, regles_actives, article_id, contexte, quantite, date, None)
}

/// Prix d'un produit configuré (étape C6), calculé par le configurateur : il remplace le
/// prix de base de l'article ; les règles et les grilles lisent ses réponses.
#[derive(Debug, Clone, Default)]
pub struct BaseConfiguree {
    /// Prix catalogue HT unitaire (1/10 000 €) ; vide : « sur demande ».
    pub prix: Option<i64>,
    pub eco_contribution: i64,
    pub reponses: std::collections::HashMap<String, crate::expression::Valeur>,
    pub libelles: std::collections::HashMap<String, String>,
}

/// Prix proposé pour un produit configuré : le prix configuré est le prix de base ; les
/// barèmes de l'article (déjà comptés dans ce prix) et les prix fixes des listes de prix ne
/// jouent pas ; la remise client, les remises des listes de prix et les règles, oui.
#[allow(clippy::too_many_arguments)]
pub fn detailler_configure(
    conn: &Connection,
    catalogue: &Catalogue,
    regles_actives: &[regles::RegleDePrix],
    article_id: i64,
    contexte: &ContextePrix,
    quantite: i64,
    date: &str,
    base: &BaseConfiguree,
) -> Resultat<DetailPrix> {
    detailler_interne(conn, catalogue, regles_actives, article_id, contexte, quantite, date, Some(base))
}

#[allow(clippy::too_many_arguments)]
fn detailler_interne(
    conn: &Connection,
    catalogue: &Catalogue,
    regles_actives: &[regles::RegleDePrix],
    article_id: i64,
    contexte: &ContextePrix,
    quantite: i64,
    date: &str,
    configure: Option<&BaseConfiguree>,
) -> Resultat<DetailPrix> {
    let existe: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM articles WHERE id = ?1)", [article_id], |r| r.get(0))?;
    if !existe {
        return Err(AppError::validation("articleId", "Cet article n'existe pas."));
    }
    let date = date.to_string();
    let mut evaluation = catalogue.evaluer(article_id)?;
    if let Some(c) = configure {
        evaluation.sur_demande = c.prix.is_none();
        evaluation.prix_vente = c.prix.unwrap_or(0);
        evaluation.eco_contribution = c.eco_contribution;
    }
    // Prix de base ; vide : « Prix sur demande » (une règle, un barème ou une liste de prix peut en donner un).
    let base_article = (!evaluation.sur_demande).then_some(evaluation.prix_vente);
    let tarif = match (contexte.tarif_id, contexte.client_id) {
        (Some(t), _) => Some(t),
        (None, Some(c)) => conn.query_row("SELECT tarif_id FROM clients WHERE id = ?1", [c], |r| r.get(0)).optional()?.flatten(),
        _ => None,
    };
    let mut ctx = catalogue.contexte(article_id, quantite);
    if let Some(c) = configure {
        ctx.reponses = c.reponses.clone();
        ctx.libelles = c.libelles.clone();
    }
    ctx.client_code = match contexte.client_id {
        Some(c) => conn.query_row("SELECT code FROM clients WHERE id = ?1", [c], |r| r.get(0)).optional()?,
        None => None,
    };
    ctx.tarif = match tarif {
        Some(t) => conn.query_row("SELECT nom FROM tarifs WHERE id = ?1", [t], |r| r.get(0)).optional()?,
        None => None,
    };

    // Règles de prix : fixer_prix fixe le prix de base de la vente ; les remises donnent un
    // candidat ; « quantité offerte » donne des unités offertes (une ligne à 0 €).
    let effet = if regles_actives.is_empty() {
        regles::EffetRegles::default()
    } else {
        let tous = tarification::charger(conn, None)?;
        let prix_bareme = |id: i64| {
            tous.values().flatten().find(|b| b.id == id).and_then(|b| tarification::appliquer(b, base_article, &ctx)).map(|p| {
                calcul::prix_net(p.prix, p.remise)
            })
        };
        regles::appliquer(regles_actives, base_article, &ctx, prix_bareme)
    };
    let base = effet.prix_fixe.as_ref().map(|(p, _)| *p).or(base_article);

    let mut stmt = conn.prepare(
        "SELECT t.nom, p.quantite_min, p.prix, p.remise, p.debut, p.fin, p.libelle
           FROM prix_particuliers p JOIN tarifs t ON t.id = p.tarif_id
          WHERE p.article_id = ?1 AND p.tarif_id = ?2 ORDER BY p.ordre, p.id",
    )?;
    let lignes: Vec<LignePrix> = stmt
        .query_map(rusqlite::params![article_id, tarif], |r| {
            Ok(LignePrix {
                tarif: r.get(0)?,
                quantite_min: r.get(1)?,
                prix: r.get(2)?,
                remise: r.get(3)?,
                debut: r.get(4)?,
                fin: r.get(5)?,
                libelle: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    // Une remise de liste de prix s'applique au prix de base : sans lui, elle ne joue pas.
    // Produit configuré : un prix fixe de liste ne peut pas tenir compte des réponses.
    let applicables: Vec<&LignePrix> = lignes
        .iter()
        .filter(|l| l.applicable(quantite, &date) && (l.prix.is_some() || base.is_some()))
        .filter(|l| configure.is_none() || l.prix.is_none())
        .collect();

    // 1. Départ : la meilleure ligne de la liste de prix (plus grande quantité minimale
    //    atteinte), sinon le prix de base (fixé par une règle, le cas échéant).
    let mut ligne_tarif: Option<&LignePrix> = None;
    for l in applicables.iter().copied() {
        let net = |l: &LignePrix| l.prix.or(base).unwrap_or(0) as i128 * (CENT_POUR_CENT - l.remise.unwrap_or(0)) as i128;
        let meilleure = match ligne_tarif {
            None => true,
            Some(m) => l.quantite_min > m.quantite_min || (l.quantite_min == m.quantite_min && net(l) < net(m)),
        };
        if meilleure {
            ligne_tarif = Some(l);
        }
    }
    let depart = match ligne_tarif {
        Some(l) => Some(Candidat {
            prix: l.prix.or(base).unwrap_or(0),
            remise: l.remise.unwrap_or(0),
            origine: OriginePrix::Tarif,
            libelle: l.libelle.clone().unwrap_or_else(|| format!("Tarif {}", l.tarif.clone().unwrap_or_default())),
        }),
        None => base.map(|prix| match &effet.prix_fixe {
            Some((_, regle)) => Candidat { prix, remise: 0, origine: OriginePrix::Regle, libelle: regle.clone() },
            None => Candidat { prix, remise: 0, origine: OriginePrix::Base, libelle: "Prix de base".into() },
        }),
    };

    // 2. Candidats : la remise du client sur le départ (à la place, jamais en plus), le
    //    meilleur barème du catalogue, puis les règles de remise.
    let mut candidats = Vec::new();
    if let (Some(client), Some(d)) = (contexte.client_id, &depart) {
        if let Some((remise, cible)) = remises::remise_pour(conn, client, article_id)? {
            candidats.push(Candidat {
                prix: d.prix,
                remise,
                origine: OriginePrix::RemiseClient,
                libelle: format!("Remise client sur {cible}"),
            });
        }
    }
    if let Some(b) = tarification::meilleur_prix(catalogue.baremes(article_id), base, &ctx).filter(|_| configure.is_none()) {
        candidats.push(Candidat { prix: b.prix, remise: b.remise, origine: b.origine, libelle: b.nom });
    }
    // Produit configuré : ses barèmes à prix fixe (le tableau de prix…) sont déjà dans le prix
    // configuré ; ses remises en % (promotion, palier en remise) s'appliquent sur lui (audit de
    // l'assistant : elles étaient perdues).
    if let (Some(_), Some(prix_configure)) = (configure, base) {
        // Seulement les barèmes de vente : une remise d'achat (fournisseur) n'est pas une
        // remise client (audit).
        for b in catalogue.baremes(article_id).iter().filter(|b| b.sorte == tarification::SorteBareme::Vente) {
            // Un barème en remise, reconnu sans son prix minimum : ramené à son minimum, il reste
            // un candidat (audit : la promotion disparaissait).
            let sans_minimum = tarification::Bareme { prix_min: None, ..b.clone() };
            let en_remise = tarification::appliquer(&sans_minimum, Some(prix_configure), &ctx).is_some_and(|p| p.remise > 0 && p.prix == prix_configure);
            if let Some(p) = tarification::appliquer(b, Some(prix_configure), &ctx).filter(|_| en_remise) {
                candidats.push(Candidat { prix: p.prix, remise: p.remise, origine: p.origine, libelle: p.nom });
            }
        }
    }
    if let Some((prix, remise, libelle)) = &effet.remise {
        candidats.push(Candidat { prix: *prix, remise: *remise, origine: OriginePrix::Regle, libelle: libelle.clone() });
    }

    // 3. Le prix net le plus bas l'emporte ; à égalité, le premier candidat reste.
    let tous: Vec<Candidat> = depart.into_iter().chain(candidats).collect();
    let mut retenu: Option<usize> = None;
    for (i, c) in tous.iter().enumerate() {
        if retenu.is_none_or(|r| c.net() < tous[r].net()) {
            retenu = Some(i);
        }
    }
    let details = tous
        .iter()
        .enumerate()
        .map(|(i, c)| CandidatDetail {
            libelle: c.libelle.clone(),
            origine: c.origine,
            prix_unitaire: c.prix,
            remise: c.remise,
            prix_net: calcul::prix_net(c.prix, c.remise),
            retenu: Some(i) == retenu,
        })
        .collect();
    let propose = match retenu.map(|i| &tous[i]) {
        None => PrixPropose {
            prix_unitaire: 0,
            remise: 0,
            prix_net: 0,
            prix_base: 0,
            origine: OriginePrix::Base,
            libelle: "Prix sur demande".into(),
            sur_demande: true,
        },
        Some(m) => PrixPropose {
            prix_net: calcul::prix_net(m.prix, m.remise),
            prix_unitaire: m.prix,
            remise: m.remise,
            prix_base: base.unwrap_or(0),
            origine: m.origine,
            libelle: m.libelle.clone(),
            sur_demande: false,
        },
    };
    Ok(DetailPrix {
        propose,
        candidats: details,
        regles: effet.appliquees,
        eco_contribution: evaluation.eco_contribution,
        quantite_offerte: effet.quantite_offerte.map_or(0, |(q, _)| q),
    })
}

/// Une ligne de la vue « Tarifs et promotions ».
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrixDuCatalogue {
    pub article_id: i64,
    pub code: String,
    pub designation: String,
    pub unite: String,
    pub tarif_id: Option<i64>,
    pub tarif: Option<String>,
    pub quantite_min: i64,
    pub prix: Option<i64>,
    pub remise: Option<i64>,
    pub debut: Option<String>,
    pub fin: Option<String>,
    pub libelle: Option<String>,
    pub prix_base: i64,
    /// Prix net obtenu (prix, ou prix de base remisé).
    pub prix_net: i64,
    /// Les dates encadrent aujourd'hui (ou il n'y a pas de dates).
    pub en_cours: bool,
    pub statut: super::Statut,
    /// Barème (prix pour tous les clients) ; vide pour une ligne de liste de prix.
    pub bareme_id: Option<i64>,
    pub type_bareme: Option<TypeBareme>,
}

pub fn lister(conn: &Connection, tarif_id: Option<i64>, en_cours: bool) -> Resultat<Vec<PrixDuCatalogue>> {
    let catalogue = Catalogue::charger(conn)?;
    let evaluations = catalogue.evaluer_tout()?;
    let aujourdhui: String = conn.query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))?;
    let dans_la_periode = |debut: &Option<String>, fin: &Option<String>| {
        debut.as_deref().is_none_or(|d| d <= aujourdhui.as_str()) && fin.as_deref().is_none_or(|f| aujourdhui.as_str() <= f)
    };
    let base_de = |article_id: i64| evaluations.get(&article_id).map(|e| e.prix_vente).unwrap_or(0);
    let mut stmt = conn.prepare(
        "SELECT a.id, a.code, a.designation, u.code, p.tarif_id, t.nom, p.quantite_min, p.prix, p.remise,
                p.debut, p.fin, p.libelle, a.statut
           FROM prix_particuliers p
           JOIN articles a ON a.id = p.article_id
           JOIN unites u ON u.id = a.unite_id
           JOIN tarifs t ON t.id = p.tarif_id
          WHERE (?1 IS NULL OR p.tarif_id = ?1)
          ORDER BY a.code COLLATE NOCASE, p.ordre, p.id",
    )?;
    let mut liste = stmt
        .query_map([tarif_id], |r| {
            let article_id: i64 = r.get(0)?;
            let prix: Option<i64> = r.get(7)?;
            let remise: Option<i64> = r.get(8)?;
            let debut: Option<String> = r.get(9)?;
            let fin: Option<String> = r.get(10)?;
            let prix_base = base_de(article_id);
            Ok(PrixDuCatalogue {
                article_id,
                code: r.get(1)?,
                designation: r.get(2)?,
                unite: r.get(3)?,
                tarif_id: r.get(4)?,
                tarif: r.get(5)?,
                quantite_min: r.get(6)?,
                prix_net: calcul::prix_net(prix.unwrap_or(prix_base), remise.unwrap_or(0)),
                prix,
                remise,
                en_cours: dans_la_periode(&debut, &fin),
                debut,
                fin,
                libelle: r.get(11)?,
                statut: r.get(12)?,
                prix_base,
                bareme_id: None,
                type_bareme: None,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    // Barèmes de vente : une ligne par barème, ou par palier de sa grille. Un article
    // configurable (étape C6) n'y figure pas : son prix vient du configurateur (sa grille de
    // dimensions n'est pas un prix pour tous).
    if tarif_id.is_none() {
        let mut stmt = conn.prepare(
            "SELECT a.id, a.code, a.designation, u.code, a.statut
               FROM articles a JOIN unites u ON u.id = a.unite_id
              WHERE a.modele_configuration_id IS NULL
                AND EXISTS (SELECT 1 FROM articles_baremes ab JOIN baremes b ON b.id = ab.bareme_id
                             WHERE ab.article_id = a.id AND b.sorte = 'vente')
              ORDER BY a.code COLLATE NOCASE",
        )?;
        let articles: Vec<(i64, String, String, String, super::Statut)> =
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<rusqlite::Result<_>>()?;
        for (article_id, code, designation, unite, statut) in articles {
            let prix_base = base_de(article_id);
            for b in catalogue.baremes(article_id).iter().filter(|b| b.sorte == tarification::SorteBareme::Vente) {
                let paliers: Vec<(i64, Option<i64>, Option<i64>)> = match &b.grille {
                    Some(lignes) => lignes.iter().map(|l| (l.quantite_min().unwrap_or(0), l.prix_base, l.remise)).collect(),
                    None => vec![(0, b.prix_base, b.remise)],
                };
                for (quantite_min, prix, remise) in paliers {
                    let prix_unitaire =
                        prix.map(|p| crate::commun::calcul::diviser_arrondi(p as i128 * 1000, (b.prix_pour as i128).max(1)).clamp(0, i64::MAX as i128) as i64);
                    liste.push(PrixDuCatalogue {
                        article_id,
                        code: code.clone(),
                        designation: designation.clone(),
                        unite: unite.clone(),
                        tarif_id: None,
                        tarif: None,
                        quantite_min,
                        prix: prix_unitaire,
                        remise,
                        debut: b.debut.clone(),
                        fin: b.fin.clone(),
                        libelle: Some(b.nom.clone()),
                        prix_base,
                        prix_net: calcul::prix_net(prix_unitaire.unwrap_or(prix_base), remise.unwrap_or(0)),
                        en_cours: dans_la_periode(&b.debut, &b.fin),
                        statut,
                        bareme_id: Some(b.id),
                        type_bareme: Some(b.type_bareme),
                    });
                }
            }
        }
        liste.sort_by(|a, b| a.code.to_lowercase().cmp(&b.code.to_lowercase()));
    }
    Ok(liste.into_iter().filter(|p| !en_cours || p.en_cours).collect())
}
