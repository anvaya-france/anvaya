//! Passages d'un document à l'autre : demande de prix acceptée → commande ; duplication ;
//! « Commander aux fournisseurs » depuis un devis accepté ou une commande client en cours (une
//! commande par fournisseur, reliée au document de vente et à ses lignes) (7A) ; commande →
//! réception, validation de la réception (7B).

use std::collections::{BTreeMap, HashMap};

use rusqlite::Connection;
use serde_json::json;

use super::model::{
    ChoixCommande, DemandeCommandes, DocumentAchat, DocumentAchatResume, FournisseurPropose, LigneACommander, PropositionCommandes,
    SaisieAchat, SaisieLigneAchat,
};
use super::{repo, suivi};
use super::{ActionAchat, EtatAchat, LieuLivraison, TypeAchat};
use crate::commun::audit::{self, ActionAudit};
use crate::commun::calcul::TypeLigne;
use crate::commun::liens::RefDocument;
use crate::tr;
use crate::error::{AppError, Resultat};
use crate::ventes::repo::aujourd_hui;
use crate::commun::format;
use crate::i18n::langue_interface;
use crate::ventes::{Etat, TypeDocument};

fn erreur<T>(champ: &str, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

/// Lignes d'un document copiées sur un nouveau (`source` : garder le lien à la ligne d'origine).
fn copier_lignes(d: &DocumentAchat, source: bool) -> Vec<SaisieLigneAchat> {
    d.lignes
        .iter()
        .map(|l| SaisieLigneAchat {
            id: None,
            type_ligne: l.type_ligne,
            article_id: l.article_id,
            code: l.code.clone(),
            designation: l.designation.clone(),
            description: l.description.clone(),
            unite: l.unite.clone(),
            nature: l.nature.clone(),
            quantite: l.quantite,
            prix_unitaire: l.prix_unitaire,
            remise: l.remise,
            taux_tva_id: l.taux_tva_id,
            montant: l.montant,
            compte_achat: l.compte_achat.clone(),
            ligne_source_id: source.then_some(l.id),
            ligne_pilote_id: None,
            ligne_vente_id: l.ligne_vente_id,
        })
        .collect()
}

/// En-tête repris pour un nouveau document du type donné, daté d'aujourd'hui.
fn saisie_depuis(d: &DocumentAchat, type_document: TypeAchat, source: bool) -> SaisieAchat {
    SaisieAchat {
        type_document,
        fournisseur_id: Some(d.fournisseur_id),
        date: aujourd_hui(),
        contact_id: d.contact_id,
        objet: d.objet.clone(),
        reference_fournisseur: d.reference_fournisseur.clone(),
        date_livraison: d.date_livraison.clone().filter(|l| *l >= aujourd_hui()),
        lieu_livraison: d.lieu_livraison,
        adresse_livraison: d.adresse_livraison.clone(),
        introduction: d.introduction.clone(),
        notes: d.notes.clone(),
        notes_internes: d.notes_internes.clone(),
        document_vente_id: d.document_vente_id,
        langue: Some(d.langue),
        lignes: copier_lignes(d, source),
        ..Default::default()
    }
}

/// « Accepter et commander » : la demande de prix passe à « acceptée » et sa commande est créée
/// en brouillon (lignes reprises, prix à compléter d'après la réponse du fournisseur).
pub fn accepter_demande(conn: &mut Connection, id: i64) -> Resultat<DocumentAchat> {
    let d = repo::lire(conn, id)?;
    if d.type_document != TypeAchat::DemandePrix || !d.actions.contains(&ActionAchat::Accepter) {
        return erreur("action", tr!("Seule une demande de prix envoyée peut être acceptée."));
    }
    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE documents_achat SET etat = 'acceptee', modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
        [id],
    )?;
    let commande = repo::inserer(&tx, saisie_depuis(&d, TypeAchat::CommandeFournisseur, true), Some(RefDocument::new(d.type_document.as_str(), id)))?;
    audit::tracer(&tx, d.type_document.as_str(), id, ActionAudit::Validation, Some(&json!({ "action": "accepter", "commande": commande })))?;
    tx.commit()?;
    repo::lire(conn, commande)
}

/// Copie en brouillon, datée d'aujourd'hui, sans lien avec l'original.
pub fn dupliquer(conn: &mut Connection, id: i64) -> Resultat<DocumentAchat> {
    let d = repo::lire(conn, id)?;
    if !d.actions.contains(&ActionAchat::Dupliquer) {
        return erreur("action", tr!("Ce document ne peut pas être dupliqué."));
    }
    let mut s = saisie_depuis(&d, d.type_document, false);
    for l in &mut s.lignes {
        l.ligne_vente_id = None;
    }
    s.document_vente_id = None;
    let tx = conn.transaction()?;
    let copie = repo::inserer(&tx, s, None)?;
    tx.commit()?;
    repo::lire(conn, copie)
}

/// Article qui se commande à un fournisseur : simple, fourniture, produit ou sous-traitance (la
/// main-d'œuvre et les prestations sont celles de l'entreprise).
/// Produit configuré (étapes C7a, U5) : le code de sa configuration (sinon celui de la ligne) et
/// son texte, pour que le fournisseur sache quoi fabriquer.
/// Unités offertes d'un produit configuré : la configuration est celle de leur ligne (audit :
/// la sous-ligne n'en porte plus de copie, et une ancienne copie pouvait être dépassée).
fn source_configuration<'a>(l: &'a crate::ventes::model::Ligne, lignes: &'a [crate::ventes::model::Ligne]) -> &'a crate::ventes::model::Ligne {
    if l.rattachement == Some(crate::ventes::rattachement::Rattachement::QuantiteOfferte) {
        if let Some(p) = l.ligne_rattachee_id.and_then(|p| lignes.iter().find(|x| x.id == p)) {
            if p.configuration.is_some() && p.article_id == l.article_id {
                return p;
            }
        }
    }
    l
}

/// Composants d'une unité d'un ouvrage configuré : sa nomenclature configurée (composants
/// gardés, à leurs quantités, et articles des réponses), sans les articles ajoutés par les règles
/// qui ont leur propre sous-ligne ; `None` sans copie de configuration.
fn nomenclature_configuree(l: &crate::ventes::model::Ligne) -> Option<Vec<(i64, i64)>> {
    let nomenclature = l.configuration.as_ref()?.get("nomenclature")?.as_array()?;
    let mut liste: Vec<(i64, i64)> = Vec::new();
    for x in nomenclature {
        let ajout = x.get("ajout").and_then(serde_json::Value::as_bool).unwrap_or(false)
            || x.get("origine").and_then(serde_json::Value::as_str).is_some_and(|o| o.contains("Règle « "));
        let (Some(article), Some(q)) = (x.get("articleId").and_then(serde_json::Value::as_i64), x.get("quantite").and_then(serde_json::Value::as_i64)) else { continue };
        if ajout || q <= 0 {
            continue;
        }
        match liste.iter_mut().find(|(a, _)| *a == article) {
            Some(e) => e.1 = e.1.saturating_add(q),
            None => liste.push((article, q)),
        }
    }
    Some(liste)
}

/// Description d'une ligne configurée pour le fabricant : toutes les réponses et tous les
/// sous-produits ; si le vendeur a retouché la description du devis (une note, une finition),
/// elle suit (audit : elle se perdait).
fn description_fournisseur(l: &crate::ventes::model::Ligne) -> Option<String> {
    let lignes = |cle: &str| {
        l.configuration
            .as_ref()
            .and_then(|c| c.get(cle))
            .and_then(serde_json::Value::as_array)
            .map(|x| x.iter().filter_map(serde_json::Value::as_str).collect::<Vec<_>>().join("\n"))
            .filter(|t| !t.is_empty())
    };
    let devis = l.description.clone().filter(|d| !d.trim().is_empty());
    match lignes("descriptionFabrication") {
        None => devis,
        Some(f) => match devis.filter(|d| Some(d.as_str()) != lignes("description").as_deref()) {
            Some(retouchee) => Some(format!("{f}\n{retouchee}")),
            None => Some(f),
        },
    }
}

fn configuree(l: &crate::ventes::model::Ligne) -> Option<(String, String)> {
    let c = l.configuration.as_ref()?;
    // Le code de configuration seulement : sans lui, chacun garde sa référence (la nôtre dans
    // la liste à commander, celle du fournisseur sur sa commande : sixième audit).
    let code = c.get("code").and_then(serde_json::Value::as_str).map(str::to_string).unwrap_or_default();
    Some((code, l.designation.clone()))
}

fn commandable(type_article: &str, nature: &str) -> bool {
    type_article == "simple" && matches!(nature, "fourniture" | "produit" | "sous_traitance")
}

/// Quantité arrondie au multiple supérieur du conditionnement.
fn arrondir_au_conditionnement(quantite: i64, conditionnement: Option<i64>) -> i64 {
    match conditionnement.filter(|c| *c > 0) {
        Some(c) => (quantite + c - 1) / c * c,
        None => quantite,
    }
}

fn fournisseurs_de(conn: &Connection, article_id: i64) -> Resultat<Vec<FournisseurPropose>> {
    let mut stmt = conn.prepare(
        "SELECT af.fournisseur_id, f.raison_sociale, af.reference, af.prix_achat, af.remise, af.conditionnement, af.principal
           FROM articles_fournisseurs af JOIN fournisseurs f ON f.id = af.fournisseur_id
          WHERE af.article_id = ?1 AND f.archive = 0
          ORDER BY af.principal DESC, af.ordre, af.id",
    )?;
    let liste = stmt
        .query_map([article_id], |r| {
            let (prix, remise): (i64, i64) = (r.get(3)?, r.get(4)?);
            Ok(FournisseurPropose {
                fournisseur_id: r.get(0)?,
                nom: r.get(1)?,
                reference: r.get(2)?,
                prix_net: crate::catalogue::calcul::prix_net(prix, remise),
                conditionnement: r.get(5)?,
                principal: r.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

/// Composants commandables d'un ouvrage pour `quantite` (millièmes) d'ouvrage : quantité fixe
/// du composant, perte comprise, au millième supérieur ; un ouvrage dans l'ouvrage est
/// développé. Vrai en second : des composants calculés (formule, condition) ou facultatifs
/// restent à commander à la main.
fn composants(conn: &Connection, ouvrage_id: i64, quantite: i64, profondeur: u8) -> Resultat<(Vec<(i64, i64)>, bool)> {
    if profondeur > 5 {
        return Ok((Vec::new(), true));
    }
    let mut stmt = conn.prepare(
        "SELECT c.article_id, c.quantite, c.perte, c.expression_quantite IS NOT NULL OR c.inclure_si IS NOT NULL OR c.facultatif = 1,
                a.type, a.nature
           FROM articles_composants c JOIN articles a ON a.id = c.article_id
          WHERE c.ouvrage_id = ?1 ORDER BY c.ordre, c.id",
    )?;
    let lignes = stmt
        .query_map([ouvrage_id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?, r.get::<_, bool>(3)?, r.get::<_, String>(4)?, r.get::<_, String>(5)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut liste: Vec<(i64, i64)> = Vec::new();
    let mut a_la_main = false;
    for (composant, q, perte, calcule, type_c, nature_c) in lignes {
        let compose = type_c == "compose";
        if !commandable(&type_c, &nature_c) && !compose {
            continue;
        }
        if calcule {
            a_la_main = true;
            continue;
        }
        let total = quantite as i128 * q as i128 * (10_000 + perte) as i128;
        let besoin = ((total + 10_000_000 - 1) / 10_000_000) as i64;
        let ajouts = if compose {
            let (sous, main) = composants(conn, composant, besoin, profondeur + 1)?;
            a_la_main |= main;
            sous
        } else {
            vec![(composant, besoin)]
        };
        for (article, q) in ajouts {
            match liste.iter_mut().find(|(a, _)| *a == article) {
                Some(existant) => existant.1 += q,
                None => liste.push((article, q)),
            }
        }
    }
    Ok((liste, a_la_main))
}

/// Le devis (accepté) ou la commande client (en cours) dont on commande les fournitures.
fn document_vente(conn: &Connection, id: i64) -> Resultat<crate::ventes::model::DocumentDetail> {
    let d = crate::ventes::repo::lire(conn, id)?;
    match (d.type_document, d.etat) {
        (TypeDocument::Devis, Etat::Accepte) | (TypeDocument::CommandeClient, Etat::EnCours) => Ok(d),
        _ => erreur("documentVenteId", tr!("On commande aux fournisseurs depuis un devis accepté ou une commande client en cours.")),
    }
}

/// « Commander aux fournisseurs » : les articles à commander, avec ce qui l'est déjà (commandes
/// non annulées) et le fournisseur principal proposé. Un ouvrage propose ses composants à
/// quantité fixe ; ceux calculés par formule restent à commander à la main.
pub fn proposer_commandes(conn: &Connection, document_vente_id: i64) -> Resultat<PropositionCommandes> {
    let d = document_vente(conn, document_vente_id)?;
    // Déjà commandé, par ligne de ce document et par article : les commandes passées pour la
    // ligne, pour la ligne de devis dont elle est issue, ou pour une ligne issue d'elle.
    let mut deja: HashMap<(i64, i64), i64> = HashMap::new();
    {
        let mut stmt = conn.prepare(&format!(
            "SELECT v.id, l.article_id, sum(l.quantite)
               FROM documents_vente_lignes v
               JOIN documents_achat_lignes l ON l.ligne_vente_id IN {famille} AND l.article_id IS NOT NULL
               JOIN documents_achat a ON a.id = l.document_id AND a.type = 'commande_fournisseur' AND a.etat <> 'annulee'
              WHERE v.document_id = ?1
              GROUP BY v.id, l.article_id",
            famille = suivi::famille_sql("v"),
        ))?;
        for r in stmt.query_map([document_vente_id], |r| Ok(((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?), r.get::<_, i64>(2)?)))? {
            let (cle, q) = r?;
            deja.insert(cle, q);
        }
    }
    let mut lignes = Vec::new();
    let mut avertissements = Vec::new();
    let mut ajouter = |conn: &Connection, ligne_vente_id: i64, article_id: i64, quantite: i64, ouvrage: Option<String>, configuree: Option<(String, String)>| -> Resultat<()> {
        let (code, designation, unite): (String, String, Option<String>) = conn.query_row(
            "SELECT a.code, a.designation, u.code FROM articles a LEFT JOIN unites u ON u.id = a.unite_id WHERE a.id = ?1",
            [article_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let (code, designation) = match configuree {
            Some((c, d)) => (if c.is_empty() { code } else { c }, d.lines().next().unwrap_or_default().to_string()),
            None => (code, designation),
        };
        let commandee = deja.get(&(ligne_vente_id, article_id)).copied().unwrap_or(0);
        let reste = quantite - commandee;
        if reste <= 0 {
            return Ok(());
        }
        let fournisseurs = fournisseurs_de(conn, article_id)?;
        let propose = fournisseurs.first();
        lignes.push(LigneACommander {
            ligne_vente_id,
            article_id,
            code,
            designation,
            unite,
            quantite_vendue: quantite,
            quantite_commandee: commandee,
            quantite_proposee: arrondir_au_conditionnement(reste, propose.and_then(|f| f.conditionnement)),
            fournisseur_id: propose.map(|f| f.fournisseur_id),
            fournisseurs,
            ouvrage,
        });
        Ok(())
    };
    for l in &d.lignes {
        let (TypeLigne::Article, Some(article_id)) = (l.type_ligne, l.article_id) else { continue };
        if l.quantite <= 0 {
            continue;
        }
        let (type_article, nature): (String, String) =
            conn.query_row("SELECT type, nature FROM articles WHERE id = ?1", [article_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        let source = source_configuration(l, &d.lignes);
        if commandable(&type_article, &nature) {
            ajouter(conn, l.id, article_id, l.quantite, None, configuree(source))?;
        } else if let (true, Some(nomenclature)) = (type_article == "compose", nomenclature_configuree(source)) {
            // Ouvrage configuré : les composants de sa configuration, pas ceux du catalogue
            // (audit : options retirées commandées, quantités du catalogue).
            let ouvrage = l.designation.lines().next().unwrap_or_default().to_string();
            let mut besoins: Vec<(i64, i64)> = Vec::new();
            let mut a_la_main = false;
            for (composant, q) in nomenclature {
                let besoin = ((l.quantite as i128 * q as i128 + 999) / 1000).min(i64::MAX as i128) as i64;
                let (type_c, nature_c): (String, String) =
                    conn.query_row("SELECT type, nature FROM articles WHERE id = ?1", [composant], |r| Ok((r.get(0)?, r.get(1)?)))?;
                let ajouts = if type_c == "compose" {
                    let (sous, main) = composants(conn, composant, besoin, 1)?;
                    a_la_main |= main;
                    sous
                } else if commandable(&type_c, &nature_c) {
                    vec![(composant, besoin)]
                } else {
                    Vec::new()
                };
                for (article, q) in ajouts {
                    match besoins.iter_mut().find(|(a, _)| *a == article) {
                        Some(e) => e.1 = e.1.saturating_add(q),
                        None => besoins.push((article, q)),
                    }
                }
            }
            for (composant, quantite) in besoins {
                ajouter(conn, l.id, composant, quantite, Some(ouvrage.clone()), None)?;
            }
            if a_la_main {
                avertissements.push(a_ajouter_a_la_main(&ouvrage));
            }
        } else if type_article == "compose" {
            let (composants, a_la_main) = composants(conn, article_id, l.quantite, 0)?;
            let ouvrage = l.designation.lines().next().unwrap_or_default().to_string();
            for (composant, quantite) in composants {
                ajouter(conn, l.id, composant, quantite, Some(ouvrage.clone()), None)?;
            }
            if a_la_main {
                avertissements.push(a_ajouter_a_la_main(&ouvrage));
            }
        }
    }
    if lignes.is_empty() && avertissements.is_empty() {
        avertissements.push(tr!("Rien à commander : les fournitures de ce document sont déjà commandées, ou il n'en a pas."));
    }
    Ok(PropositionCommandes {
        document_vente_id,
        numero: d.numero.clone(),
        client_nom: d.client_nom.clone(),
        adresse_chantier: d.adresse_chantier.clone().filter(|a| !a.trim().is_empty()),
        lignes,
        avertissements,
    })
}

/// Avertissement : un ouvrage dont des composants sont à ajouter à la main.
fn a_ajouter_a_la_main(ouvrage: &str) -> String {
    tr!("« {ouvrage} » : des composants dépendent de formules ou d'options, ajoutez-les à la main sur la commande.", ouvrage = ouvrage)
}

/// Crée une commande en brouillon par fournisseur, reliée au document de vente et à ses lignes.
pub fn creer_commandes(conn: &mut Connection, demande: DemandeCommandes) -> Resultat<Vec<DocumentAchatResume>> {
    let d = document_vente(conn, demande.document_vente_id)?;
    if demande.lignes.is_empty() {
        return erreur("lignes", tr!("Choisissez au moins un article à commander."));
    }
    let adresse = match demande.lieu_livraison {
        LieuLivraison::Chantier => match d.adresse_chantier.clone().filter(|a| !a.trim().is_empty()) {
            Some(a) => Some(a),
            None => return erreur("lieuLivraison", tr!("Ce document n'a pas d'adresse de chantier.")),
        },
        _ => None,
    };
    let lignes_vente: Vec<i64> = d.lignes.iter().map(|l| l.id).collect();
    // Par fournisseur, dans l'ordre où ils apparaissent.
    let mut par_fournisseur: BTreeMap<(usize, i64), Vec<&ChoixCommande>> = BTreeMap::new();
    let mut rang: HashMap<i64, usize> = HashMap::new();
    for c in &demande.lignes {
        if !lignes_vente.contains(&c.ligne_vente_id) {
            return erreur("lignes", tr!("Une ligne choisie n'appartient pas à ce document."));
        }
        if c.quantite <= 0 {
            return erreur("lignes", tr!("Chaque quantité commandée doit être positive."));
        }
        let n = rang.len();
        let r = *rang.entry(c.fournisseur_id).or_insert(n);
        par_fournisseur.entry((r, c.fournisseur_id)).or_default().push(c);
    }
    let objet = match &d.numero {
        Some(n) => format!("{} – {n}", d.client_nom),
        None => d.client_nom.clone(),
    };
    let tx = conn.transaction()?;
    let mut ids = Vec::new();
    for ((_, fournisseur_id), choix) in par_fournisseur {
        let mut lignes = Vec::with_capacity(choix.len());
        for c in choix {
            let p = repo::preparer_ligne(&tx, Some(fournisseur_id), c.article_id)?;
            // Produit configuré : son code, son texte et ses réponses ; au coût configuré.
            let vendue = d.lignes.iter().find(|l| l.id == c.ligne_vente_id && l.article_id == Some(c.article_id)).map(|l| source_configuration(l, &d.lignes));
            let (code, designation, description, prix_unitaire, remise) = match vendue.and_then(|l| configuree(l).map(|x| (l, x))) {
                Some((l, (code, designation))) => (
                    Some(code).filter(|x| !x.is_empty()).or(p.code),
                    designation,
                    // La description pour le fabricant (toutes les réponses, tous les
                    // sous-produits), sinon celle du devis (copies d'avant).
                    description_fournisseur(l),
                    l.cout_unitaire.unwrap_or(p.prix_unitaire),
                    if l.cout_unitaire.is_some() { 0 } else { p.remise },
                ),
                None => (p.code, p.designation, p.description, p.prix_unitaire, p.remise),
            };
            lignes.push(SaisieLigneAchat {
                type_ligne: TypeLigne::Article,
                article_id: Some(c.article_id),
                code,
                designation,
                description,
                unite: p.unite,
                nature: p.nature,
                quantite: c.quantite,
                prix_unitaire,
                remise,
                taux_tva_id: p.taux_tva_id,
                compte_achat: p.compte_achat,
                ligne_vente_id: Some(c.ligne_vente_id),
                ..Default::default()
            });
        }
        let s = SaisieAchat {
            type_document: TypeAchat::CommandeFournisseur,
            fournisseur_id: Some(fournisseur_id),
            date: aujourd_hui(),
            objet: Some(objet.clone()),
            date_livraison: demande.date_livraison.clone(),
            lieu_livraison: demande.lieu_livraison,
            adresse_livraison: adresse.clone(),
            document_vente_id: Some(d.id),
            lignes,
            ..Default::default()
        };
        ids.push(repo::inserer(&tx, s, None)?);
    }
    audit::tracer(&tx, d.type_document.as_str(), d.id, ActionAudit::Validation, Some(&json!({ "action": "commander_fournisseurs", "commandes": ids })))?;
    tx.commit()?;
    // Dans l'ordre de création (un fournisseur après l'autre).
    let toutes = repo::lister(conn, TypeAchat::CommandeFournisseur)?;
    Ok(ids.iter().filter_map(|id| toutes.iter().find(|c| c.id == *id).cloned()).collect())
}

/// Commandes fournisseurs passées pour un devis ou une commande client (fiche du document de
/// vente) : numéro, fournisseur, état, total.
pub fn commandes_du_document_vente(conn: &Connection, document_vente_id: i64) -> Resultat<Vec<DocumentAchatResume>> {
    let ids: Vec<i64> = {
        let mut stmt = conn.prepare(&format!(
            "SELECT id FROM documents_achat WHERE document_vente_id = ?1 AND type = 'commande_fournisseur'
             UNION
             SELECT c.document_id FROM documents_vente_lignes v
               JOIN documents_achat_lignes c ON c.ligne_vente_id IN {famille}
               JOIN documents_achat d ON d.id = c.document_id AND d.type = 'commande_fournisseur'
              WHERE v.document_id = ?1",
            famille = suivi::famille_sql("v"),
        ))?;
        stmt.query_map([document_vente_id], |r| r.get(0))?.collect::<rusqlite::Result<Vec<_>>>()?
    };
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    Ok(repo::lister(conn, TypeAchat::CommandeFournisseur)?.into_iter().filter(|c| ids.contains(&c.id)).collect())
}

/// « Réceptionner » une commande envoyée : une réception en brouillon reprend ce qui reste à
/// recevoir (hors réceptions déjà en brouillon), ligne à ligne, à compléter avec ce qui est
/// vraiment arrivé et le numéro du bon de livraison du fournisseur.
pub fn receptionner(conn: &mut Connection, commande_id: i64) -> Resultat<DocumentAchat> {
    let d = repo::lire(conn, commande_id)?;
    if d.type_document != TypeAchat::CommandeFournisseur || !d.actions.contains(&ActionAchat::Receptionner) {
        return erreur("action", tr!("Rien à réceptionner : la commande doit être envoyée et avoir un reste à recevoir hors réceptions en brouillon."));
    }
    let mut lignes = Vec::new();
    for l in &d.lignes {
        let Some(s) = d.suivi.iter().find(|s| s.ligne_id == l.id && s.recevable && s.disponible > 0) else { continue };
        lignes.push(SaisieLigneAchat {
            id: None,
            type_ligne: l.type_ligne,
            article_id: l.article_id,
            code: l.code.clone(),
            designation: l.designation.clone(),
            description: l.description.clone(),
            unite: l.unite.clone(),
            nature: l.nature.clone(),
            quantite: s.disponible,
            prix_unitaire: l.prix_unitaire,
            remise: l.remise,
            taux_tva_id: l.taux_tva_id,
            montant: None,
            compte_achat: l.compte_achat.clone(),
            ligne_source_id: Some(l.id),
            ligne_pilote_id: Some(l.id),
            ligne_vente_id: l.ligne_vente_id,
        });
    }
    let s = SaisieAchat {
        type_document: TypeAchat::BonReception,
        fournisseur_id: Some(d.fournisseur_id),
        date: aujourd_hui(),
        contact_id: d.contact_id,
        objet: d.objet.clone(),
        lieu_livraison: d.lieu_livraison,
        adresse_livraison: d.adresse_livraison.clone(),
        document_vente_id: d.document_vente_id,
        langue: Some(d.langue),
        lignes,
        ..Default::default()
    };
    let tx = conn.transaction()?;
    let id = repo::inserer(&tx, s, Some(RefDocument::new(d.type_document.as_str(), commande_id)))?;
    tx.commit()?;
    repo::lire(conn, id)
}

/// Valide une réception : ses quantités comptent comme reçues. Recevoir plus que commandé
/// demande `confirmer` (sinon l'erreur, sur le champ `depassement`, dit quelles lignes).
pub fn valider_reception(conn: &mut Connection, id: i64, confirmer: bool) -> Resultat<DocumentAchat> {
    let d = repo::lire(conn, id)?;
    if d.type_document != TypeAchat::BonReception || !d.actions.contains(&ActionAchat::Valider) {
        return erreur("action", tr!("Seule une réception en brouillon se valide."));
    }
    if !d.lignes.iter().any(|l| l.type_ligne.a_un_montant() && l.quantite > 0) {
        return erreur("lignes", tr!("Aucune quantité reçue : ajoutez ce qui est arrivé."));
    }
    // Par ligne de commande : déjà reçu (réceptions validées) + reçu ici, face au commandé.
    let mut par_ligne: Vec<(i64, i64, i64, i64, String)> = Vec::new();
    for l in &d.lignes {
        let (Some(pilote), Some(s)) = (l.ligne_pilote_id, d.suivi.iter().find(|s| s.ligne_id == l.id)) else { continue };
        match par_ligne.iter_mut().find(|p| p.0 == pilote) {
            Some(p) => p.3 += l.quantite,
            None => par_ligne.push((pilote, s.commande, s.recu, l.quantite, l.designation.lines().next().unwrap_or_default().to_string())),
        }
    }
    let depassements: Vec<String> = par_ligne
        .iter()
        .filter(|(_, commande, recu, ici, _)| recu + ici > *commande)
        .map(|(_, commande, recu, ici, designation)| tr!("{designation} : {recu} reçus pour {commande} commandés", designation = designation, recu = format::quantite(langue_interface(), recu + ici), commande = format::quantite(langue_interface(), *commande)))
        .collect();
    if !depassements.is_empty() && !confirmer {
        return erreur("depassement", tr!("Plus que commandé : {lignes}.", lignes = depassements.join(" ; ")));
    }
    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE documents_achat SET etat = ?2, modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1",
        rusqlite::params![id, EtatAchat::Valide],
    )?;
    audit::tracer(&tx, d.type_document.as_str(), id, ActionAudit::Validation, Some(&json!({ "action": "valider", "depassements": depassements })))?;
    tx.commit()?;
    repo::lire(conn, id)
}
