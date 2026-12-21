//! Vérification du journal scellé et des pièces (docs/conformite.md « Vérification ») :
//! 1. la chaîne : numéros sans trou, empreinte précédente, empreinte recalculée, signature ;
//! 2. les totaux perpétuels recalculés enregistrement par enregistrement ;
//! 3. (complète) chaque pièce de la base face à son contenu scellé, et aucune pièce sans scellement ;
//! 4. les déclencheurs et les vues identiques à ceux de cette version ;
//! 5. l'horloge : pas de retour en arrière par rapport au dernier enregistrement.
//!
//! La vérification ne répare rien : elle dit ce qu'elle trouve.

use std::collections::HashMap;

use rusqlite::Connection;
use serde::Serialize;

use super::cles::signature_valide;
use super::contenus;
use super::scellement::{Enregistrement, Totaux, COLONNES, ORIGINE};
use crate::error::Resultat;
use crate::impression::fichiers::empreinte;
use crate::tr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Gravite {
    /// La preuve est atteinte : une donnée a été modifiée ou retirée hors d'anvaya.
    Erreur,
    /// À regarder : horloge, déclencheurs reposés, pièces d'avant la mise en service…
    Avertissement,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Anomalie {
    pub gravite: Gravite,
    /// Code stable (tests, Clippy) : `chaine`, `empreinte`, `signature`, `totaux`, `piece_modifiee`,
    /// `piece_non_scellee`, `piece_disparue`, `declencheurs`, `horloge`, `horodatage_absent`,
    /// `horodatage_altere`, `horodatage_non_verifie`, `horodatage_certificat`.
    pub code: String,
    pub numero: Option<i64>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rapport {
    /// Aucune erreur.
    pub ok: bool,
    /// Vérification complète (pièces comprises) ou rapide (chaîne et déclencheurs).
    pub complete: bool,
    pub enregistrements: i64,
    pub premier: Option<String>,
    pub dernier: Option<String>,
    /// Empreinte du dernier enregistrement (tête de la chaîne).
    pub tete: Option<String>,
    pub totaux: Totaux,
    pub cles: i64,
    pub anomalies: Vec<Anomalie>,
}

fn anomalie(gravite: Gravite, code: &str, numero: Option<i64>, message: String) -> Anomalie {
    Anomalie { gravite, code: code.into(), numero, message }
}

pub fn verifier(conn: &Connection, complete: bool) -> Resultat<Rapport> {
    let journal: Vec<Enregistrement> = conn
        .prepare(&format!("SELECT {COLONNES} FROM journal_scelle j LEFT JOIN cles_scellement c ON c.id = j.cle_id ORDER BY j.numero"))?
        .query_map([], |r| {
            // Une clé retirée (en SQL) laisse la colonne vide : la signature ne se vérifie plus.
            depuis_ligne_tolerante(r)
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut anomalies = Vec::new();

    // 1-2. Chaîne, empreintes, signatures, totaux.
    let mut precedente = ORIGINE.to_string();
    let mut totaux = Totaux::default();
    for (i, e) in journal.iter().enumerate() {
        let attendu = i as i64 + 1;
        let n = Some(e.numero);
        if e.numero != attendu {
            anomalies.push(anomalie(Gravite::Erreur, "chaine", n, tr!("Enregistrement {attendu} manquant : la chaîne passe directement à l'enregistrement {numero}.", attendu = attendu, numero = e.numero)));
        }
        if e.precedente != precedente {
            anomalies.push(anomalie(Gravite::Erreur, "chaine", n, tr!("Enregistrement {numero} : il ne suit pas l'enregistrement précédent.", numero = e.numero)));
        }
        if empreinte(e.message().as_bytes()) != e.empreinte {
            anomalies.push(anomalie(Gravite::Erreur, "empreinte", n, tr!("Enregistrement {numero} : son contenu a été modifié après son scellement.", numero = e.numero)));
        }
        if !signature_valide(&e.cle, e.empreinte.as_bytes(), &e.signature) {
            anomalies.push(anomalie(Gravite::Erreur, "signature", n, tr!("Enregistrement {numero} : signature invalide.", numero = e.numero)));
        }
        let contenu: serde_json::Value = serde_json::from_str(&e.contenu).unwrap_or_default();
        totaux = totaux.apres(&e.type_enregistrement, &contenu);
        if totaux != e.totaux {
            anomalies.push(anomalie(Gravite::Erreur, "totaux", n, tr!("Enregistrement {numero} : les totaux perpétuels ne suivent pas les pièces.", numero = e.numero)));
            totaux = e.totaux;
        }
        if e.type_enregistrement == "horloge_en_recul" {
            anomalies.push(anomalie(Gravite::Avertissement, "horloge", n, tr!("Enregistrement {numero} : l'horloge de l'ordinateur était revenue en arrière.", numero = e.numero)));
        }
        if e.type_enregistrement == "regression_detectee" {
            anomalies.push(anomalie(
                Gravite::Avertissement,
                "regression",
                n,
                tr!("Enregistrement {numero} : la base était en retard sur son témoin (remplacée par une copie plus ancienne, ou la fin du journal retirée).", numero = e.numero),
            ));
        }
        if e.type_enregistrement == "restauration" && contenu.get("ecartees").and_then(serde_json::Value::as_i64).unwrap_or(0) > 0 {
            anomalies.push(anomalie(
                Gravite::Avertissement,
                "restauration",
                n,
                tr!("Enregistrement {numero} : une sauvegarde plus ancienne a été restaurée ; les pièces écartées sont gardées à part.", numero = e.numero),
            ));
        }
        if e.type_enregistrement == "declencheurs_reposes" {
            anomalies.push(anomalie(
                Gravite::Avertissement,
                "declencheurs",
                n,
                tr!("Enregistrement {numero} : des protections de la base avaient été retirées ou modifiées ; elles ont été remises.", numero = e.numero),
            ));
        }
        precedente = e.empreinte.clone();
    }

    // 4. Déclencheurs et vues.
    let ecarts = crate::db::ecarts_declencheurs(conn)?;
    if !ecarts.is_empty() {
        anomalies.push(anomalie(
            Gravite::Erreur,
            "declencheurs",
            None,
            tr!("Les protections de la base ont été modifiées ({ecarts}) : redémarrez l'application pour les remettre.", ecarts = ecarts.join(", ")),
        ));
    }

    // 5. Horloge.
    if let Some(d) = journal.last() {
        let en_avance: bool = conn.query_row("SELECT julianday(?1) > julianday('now') + 300.0 / 86400", [&d.horodatage], |r| r.get(0))?;
        if en_avance {
            anomalies.push(anomalie(
                Gravite::Avertissement,
                "horloge",
                Some(d.numero),
                tr!("Le dernier enregistrement est daté après l'heure de l'ordinateur : l'horloge a reculé."),
            ));
        }
    }

    // 3. Pièces.
    if complete {
        pieces(conn, &journal, &mut anomalies)?;
    }

    // 6. Horodatages chez des tiers (étape F7) : demandes trop anciennes ; en vérification
    // complète, chaque jeton face à son scellement et au journal.
    anomalies.extend(super::horodatage::controler(conn, complete)?);

    let cles: i64 = conn.query_row("SELECT count(*) FROM cles_scellement", [], |r| r.get(0))?;
    Ok(Rapport {
        ok: !anomalies.iter().any(|a| a.gravite == Gravite::Erreur),
        complete,
        enregistrements: journal.len() as i64,
        premier: journal.first().map(|e| e.horodatage.clone()),
        dernier: journal.last().map(|e| e.horodatage.clone()),
        tete: journal.last().map(|e| e.empreinte.clone()),
        totaux: journal.last().map(|e| e.totaux).unwrap_or_default(),
        cles,
        anomalies,
    })
}

fn depuis_ligne_tolerante(r: &rusqlite::Row<'_>) -> rusqlite::Result<Enregistrement> {
    // La clé publique (colonne 18) manque si sa ligne de `cles_scellement` a disparu.
    let mut e = depuis_ligne_sans_cle(r)?;
    e.cle = r.get::<_, Option<String>>(18)?.unwrap_or_default();
    Ok(e)
}

fn depuis_ligne_sans_cle(r: &rusqlite::Row<'_>) -> rusqlite::Result<Enregistrement> {
    Ok(Enregistrement {
        numero: r.get(0)?,
        horodatage: r.get(1)?,
        type_enregistrement: r.get(2)?,
        entite: r.get(3)?,
        entite_id: r.get(4)?,
        contenu: r.get(5)?,
        operateur: r.get(6)?,
        compte: r.get(7)?,
        poste: r.get(8)?,
        version: r.get(9)?,
        build: r.get(10)?,
        essai: r.get(11)?,
        totaux: Totaux { ventes: r.get(12)?, ventes_absolu: r.get(13)?, encaissements: r.get(14)?, encaissements_absolu: r.get(15)? },
        precedente: r.get(16)?,
        empreinte: r.get(17)?,
        cle: String::new(),
        signature: r.get(19)?,
    })
}

/// Le dernier contenu scellé de chaque pièce, par (entité, id, famille) : `piece` (la vente ou
/// ce qui a été reçu), `annulation` (rejet ou annulation).
fn scelles(journal: &[Enregistrement]) -> HashMap<(String, i64, &'static str), &Enregistrement> {
    let mut m = HashMap::new();
    for e in journal {
        let (Some(entite), Some(id)) = (&e.entite, e.entite_id) else { continue };
        let famille = match e.type_enregistrement.strip_prefix("reprise_").unwrap_or(&e.type_enregistrement) {
            "facture" | "avoir" | "encaissement" | "remboursement" => "piece",
            "rejet" | "annulation" => "annulation",
            _ => continue,
        };
        m.insert((entite.clone(), id, famille), e);
    }
    m
}

fn pieces(conn: &Connection, journal: &[Enregistrement], anomalies: &mut Vec<Anomalie>) -> Resultat<()> {
    let scelles = scelles(journal);
    let mise_en_service = journal.iter().any(|e| e.type_enregistrement == "mise_en_service");
    let manque = if mise_en_service { Gravite::Erreur } else { Gravite::Avertissement };
    let comparer = |entite: &str, id: i64, famille: &'static str, calcule: Option<(String, serde_json::Value)>, numero: &str, anomalies: &mut Vec<Anomalie>| {
        let scelle = scelles.get(&(entite.to_string(), id, famille));
        match (calcule, scelle) {
            (Some((_, contenu)), Some(e)) => {
                if super::scellement::canonique(&contenu) != e.contenu {
                    anomalies.push(anomalie(
                        Gravite::Erreur,
                        "piece_modifiee",
                        Some(e.numero),
                        tr!("{piece} : la pièce ne correspond plus à son enregistrement scellé {numero}.", piece = numero, numero = e.numero),
                    ));
                }
            }
            (Some(_), None) => anomalies.push(anomalie(manque, "piece_non_scellee", None, tr!("{piece} : aucun enregistrement scellé.", piece = numero))),
            (None, Some(e)) => anomalies.push(anomalie(
                Gravite::Erreur,
                "piece_disparue",
                Some(e.numero),
                tr!("{piece} : la pièce scellée a disparu ou a changé d'état.", piece = numero),
            )),
            (None, None) => {}
        }
    };
    // Ventes émises.
    let ventes: Vec<(i64, String)> = conn
        .prepare("SELECT id, coalesce(numero, '') FROM documents_vente WHERE type IN ('facture', 'avoir') AND etat = 'emis' ORDER BY id")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, numero) in &ventes {
        comparer("document_vente", *id, "piece", contenus::vente(conn, *id)?, numero, anomalies);
    }
    // Ventes scellées qui ne sont plus émises (ou plus là).
    for ((entite, id, famille), e) in &scelles {
        if entite == "document_vente" && *famille == "piece" && !ventes.iter().any(|(v, _)| v == id) {
            let numero = serde_json::from_str::<serde_json::Value>(&e.contenu).ok().and_then(|c| c["numero"].as_str().map(String::from)).unwrap_or_default();
            comparer("document_vente", *id, "piece", None, &numero, anomalies);
        }
    }
    // Règlements et remboursements, et leurs rejets ou annulations.
    let reglements: Vec<(i64, String)> =
        conn.prepare("SELECT id, numero FROM reglements_clients ORDER BY id")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    for (id, numero) in &reglements {
        comparer("reglement", *id, "piece", contenus::reglement(conn, *id)?, numero, anomalies);
        comparer("reglement", *id, "annulation", contenus::annulation(conn, *id)?, numero, anomalies);
    }
    for ((entite, id, famille), e) in &scelles {
        if entite == "reglement" && *famille == "piece" && !reglements.iter().any(|(r, _)| r == id) {
            let numero = serde_json::from_str::<serde_json::Value>(&e.contenu).ok().and_then(|c| c["numero"].as_str().map(String::from)).unwrap_or_default();
            comparer("reglement", *id, "piece", None, &numero, anomalies);
        }
    }
    Ok(())
}
