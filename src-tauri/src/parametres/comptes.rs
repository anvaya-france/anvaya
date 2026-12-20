//! Plan comptable de l'entreprise, journaux et comptes par défaut.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use tauri::State;

use super::erreur;
use crate::db::Db;
use crate::error::Resultat;
use crate::tr;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Compte {
    pub numero: String,
    pub libelle: String,
    pub classe: i64,
    /// `pcg` ou `utilisateur`.
    pub origine: String,
    pub actif: bool,
    /// Référencé par un paramètre (taux de TVA, banque, compte par défaut…).
    pub utilise: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Journal {
    pub code: String,
    pub libelle: String,
    #[serde(rename = "type")]
    pub type_journal: String,
    pub actif: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompteDefaut {
    pub cle: String,
    pub compte: String,
}

/// Le compte est-il référencé par un paramètre, un tiers, un article ou une famille d'articles ?
/// Une écriture comptable aussi (phase 10).
const UTILISE: &str = "(EXISTS (SELECT 1 FROM comptes_defaut d WHERE d.compte = c.numero)
    OR EXISTS (SELECT 1 FROM taux_tva t WHERE t.compte_collecte = c.numero OR t.compte_deductible = c.numero)
    OR EXISTS (SELECT 1 FROM moyens_paiement m WHERE m.compte = c.numero)
    OR EXISTS (SELECT 1 FROM banques b WHERE b.compte = c.numero)
    OR EXISTS (SELECT 1 FROM categories_comptables k WHERE k.compte_vente = c.numero OR k.compte_achat = c.numero)
    OR EXISTS (SELECT 1 FROM clients x WHERE x.compte_collectif = c.numero)
    OR EXISTS (SELECT 1 FROM fournisseurs f WHERE f.compte_collectif = c.numero)
    OR EXISTS (SELECT 1 FROM fournisseurs f WHERE f.compte_charge = c.numero)
    OR EXISTS (SELECT 1 FROM articles a WHERE a.compte_vente = c.numero)
    OR EXISTS (SELECT 1 FROM articles a WHERE a.compte_achat = c.numero)
    OR EXISTS (SELECT 1 FROM familles_articles fa WHERE fa.compte_vente = c.numero OR fa.compte_achat = c.numero)
    OR EXISTS (SELECT 1 FROM documents_vente_lignes l WHERE l.compte_vente = c.numero)
    OR EXISTS (SELECT 1 FROM ecritures_lignes e WHERE e.compte = c.numero)
    OR EXISTS (SELECT 1 FROM releves_contreparties r WHERE r.compte = c.numero))";

pub fn lister(conn: &Connection) -> Resultat<Vec<Compte>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT c.numero, c.libelle, c.origine, c.actif, {UTILISE} FROM comptes c ORDER BY c.numero"
    ))?;
    let liste = stmt
        .query_map([], |r| {
            let numero: String = r.get(0)?;
            Ok(Compte {
                classe: numero[..1].parse().unwrap_or(0),
                numero,
                libelle: r.get(1)?,
                origine: r.get(2)?,
                actif: r.get(3)?,
                utilise: r.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

fn lire(conn: &Connection, numero: &str) -> Resultat<Option<Compte>> {
    Ok(lister_un(conn, numero)?)
}

fn lister_un(conn: &Connection, numero: &str) -> rusqlite::Result<Option<Compte>> {
    conn.query_row(
        &format!("SELECT c.numero, c.libelle, c.origine, c.actif, {UTILISE} FROM comptes c WHERE c.numero = ?1"),
        [numero],
        |r| {
            let numero: String = r.get(0)?;
            Ok(Compte {
                classe: numero[..1].parse().unwrap_or(0),
                numero,
                libelle: r.get(1)?,
                origine: r.get(2)?,
                actif: r.get(3)?,
                utilise: r.get(4)?,
            })
        },
    )
    .optional()
}

/// Vérifie qu'un compte existe et est actif (pour les paramètres qui y font référence).
pub fn verifier_compte(conn: &Connection, champ: &str, numero: &str) -> Resultat<()> {
    match lire(conn, numero)? {
        None => erreur(champ, tr!("Le compte {numero} n'existe pas dans le plan comptable.", numero = numero)),
        Some(c) if !c.actif => erreur(champ, tr!("Le compte {numero} est désactivé.", numero = numero)),
        Some(_) => Ok(()),
    }
}

/// Crée un compte : numérique, commençant par un compte existant du plan (ex. 51211 sous 5121).
pub fn creer(conn: &Connection, numero: &str, libelle: &str) -> Resultat<()> {
    let numero = numero.trim();
    let libelle = libelle.trim();
    if !(2..=12).contains(&numero.len()) || !numero.bytes().all(|b| b.is_ascii_digit()) {
        return erreur("numero", tr!("Le numéro de compte comporte de 2 à 12 chiffres."));
    }
    if !matches!(numero.as_bytes()[0], b'1'..=b'8') {
        return erreur("numero", tr!("Le numéro de compte commence par la classe, de 1 à 8."));
    }
    if libelle.is_empty() {
        return erreur("libelle", tr!("Le libellé est obligatoire."));
    }
    if lire(conn, numero)?.is_some() {
        return erreur("numero", tr!("Le compte {numero} existe déjà.", numero = numero));
    }
    let parent = (2..numero.len()).rev().map(|n| &numero[..n]).find(|p| lister_un(conn, p).ok().flatten().is_some());
    if parent.is_none() {
        return erreur(
            "numero",
            tr!("Le compte doit commencer par un compte existant du plan comptable (ex. 51211 sous 5121 Comptes en euros)."),
        );
    }
    conn.execute(
        "INSERT INTO comptes (numero, libelle, origine) VALUES (?1, ?2, 'utilisateur')",
        params![numero, libelle],
    )?;
    Ok(())
}

pub fn renommer(conn: &Connection, numero: &str, libelle: &str) -> Resultat<()> {
    let libelle = libelle.trim();
    if libelle.is_empty() {
        return erreur("libelle", tr!("Le libellé est obligatoire."));
    }
    if conn.execute("UPDATE comptes SET libelle = ?1 WHERE numero = ?2", params![libelle, numero])? == 0 {
        return erreur("numero", tr!("Compte introuvable."));
    }
    Ok(())
}

pub fn changer_actif(conn: &Connection, numero: &str, actif: bool) -> Resultat<()> {
    let Some(compte) = lire(conn, numero)? else {
        return erreur("numero", tr!("Compte introuvable."));
    };
    if !actif && compte.utilise {
        return erreur(
            "numero",
            tr!(
                "Le compte {numero} est utilisé (paramètres, tiers ou catalogue) : choisissez d'abord un autre compte.",
                numero = numero
            ),
        );
    }
    conn.execute("UPDATE comptes SET actif = ?1 WHERE numero = ?2", params![actif, numero])?;
    Ok(())
}

/// Supprime un compte créé dans l'application et inutilisé (les comptes du PCG se désactivent).
pub fn supprimer(conn: &Connection, numero: &str) -> Resultat<()> {
    let Some(compte) = lire(conn, numero)? else {
        return erreur("numero", tr!("Compte introuvable."));
    };
    if compte.origine == "pcg" {
        return erreur("numero", tr!("Les comptes du plan comptable général ne se suppriment pas : désactivez-le."));
    }
    if compte.utilise {
        return erreur("numero", tr!("Le compte {numero} est utilisé (paramètres, tiers ou catalogue).", numero = numero));
    }
    conn.execute("DELETE FROM comptes WHERE numero = ?1", [numero])?;
    Ok(())
}

// --- Journaux ------------------------------------------------------------------

pub fn lister_journaux(conn: &Connection) -> Resultat<Vec<Journal>> {
    let mut stmt = conn.prepare("SELECT code, libelle, type, actif FROM journaux ORDER BY code")?;
    let liste = stmt
        .query_map([], |r| {
            Ok(Journal { code: r.get(0)?, libelle: r.get(1)?, type_journal: r.get(2)?, actif: r.get(3)? })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

/// Crée ou modifie un journal (le code identifie le journal).
pub fn enregistrer_journal(conn: &Connection, j: &Journal) -> Resultat<()> {
    let code = j.code.trim().to_uppercase();
    if !(1..=6).contains(&code.len()) || !code.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return erreur("code", tr!("Le code journal comporte 1 à 6 lettres ou chiffres."));
    }
    if j.libelle.trim().is_empty() {
        return erreur("libelle", tr!("Le libellé est obligatoire."));
    }
    if !["achats", "ventes", "banque", "caisse", "od", "an"].contains(&j.type_journal.as_str()) {
        return erreur("type", tr!("Type de journal inconnu."));
    }
    conn.execute(
        "INSERT INTO journaux (code, libelle, type, actif) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (code) DO UPDATE SET libelle = excluded.libelle, type = excluded.type, actif = excluded.actif",
        params![code, j.libelle.trim(), j.type_journal, j.actif],
    )?;
    Ok(())
}

// --- Comptes par défaut ----------------------------------------------------------

/// Libellé d'un compte par défaut, tel que l'affiche Préférences › Comptes par défaut
/// (`GROUPES_COMPTES_DEFAUT`, src/app/core/parametres/parametres.model.ts) : les messages qui
/// signalent un compte par défaut manquant le citent ainsi. Un test vérifie que les deux listes
/// sont identiques. Jamais employé pour un libellé d'écriture (le FEC reste en français).
pub fn libelle_defaut(cle: &str, langue: crate::i18n::Langue) -> String {
    match cle {
        "clients" => tr!(langue, sens = "compte comptable par défaut"; "Clients"),
        "vente_produits" => tr!(langue, sens = "compte comptable par défaut"; "Ventes de produits finis (fabrication)"),
        "travaux" => tr!(langue, sens = "compte comptable par défaut"; "Travaux (pose)"),
        "vente_services" => tr!(langue, sens = "compte comptable par défaut"; "Prestations de services"),
        "vente_marchandises" => tr!(langue, sens = "compte comptable par défaut"; "Ventes de marchandises"),
        "port_vente" => tr!(langue, sens = "compte comptable par défaut"; "Ports et frais facturés"),
        "avances_clients" => tr!(langue, sens = "compte comptable par défaut"; "Acomptes reçus des clients"),
        "retenues_garantie" => tr!(langue, sens = "compte comptable par défaut"; "Retenues de garantie"),
        "fournisseurs" => tr!(langue, sens = "compte comptable par défaut"; "Fournisseurs"),
        "effets_a_payer" => tr!(langue, sens = "compte comptable par défaut"; "Effets à payer"),
        "achats_matieres" => tr!(langue, sens = "compte comptable par défaut"; "Achats de matières premières"),
        "achats_marchandises" => tr!(langue, sens = "compte comptable par défaut"; "Achats de marchandises"),
        "sous_traitance" => tr!(langue, sens = "compte comptable par défaut"; "Sous-traitance"),
        "port_achat" => tr!(langue, sens = "compte comptable par défaut"; "Transports sur achats"),
        "tva_collectee" => tr!(langue, sens = "compte comptable par défaut"; "TVA collectée"),
        "tva_collectee_attente" => tr!(langue, sens = "compte comptable par défaut"; "TVA collectée en attente d'encaissement (services)"),
        "tva_deductible" => tr!(langue, sens = "compte comptable par défaut"; "TVA déductible (biens et services)"),
        "tva_deductible_attente" => tr!(langue, sens = "compte comptable par défaut"; "TVA déductible en attente de paiement (services)"),
        "tva_immobilisations" => tr!(langue, sens = "compte comptable par défaut"; "TVA déductible sur immobilisations"),
        "tva_intracom" => tr!(langue, sens = "compte comptable par défaut"; "TVA due intracommunautaire"),
        "tva_autoliquidee" => tr!(langue, sens = "compte comptable par défaut"; "TVA autoliquidée"),
        "banque" => tr!(langue, sens = "compte comptable par défaut"; "Banque"),
        "caisse" => tr!(langue, sens = "compte comptable par défaut"; "Caisse"),
        "cheques_a_encaisser" => tr!(langue, sens = "compte comptable par défaut"; "Chèques à encaisser"),
        "ecarts_reglement_charge" => tr!(langue, sens = "compte comptable par défaut"; "Écarts de règlement (charge)"),
        "ecarts_reglement_produit" => tr!(langue, sens = "compte comptable par défaut"; "Écarts de règlement (produit)"),
        "resultat_benefice" => tr!(langue, sens = "compte comptable par défaut"; "Résultat (bénéfice)"),
        "resultat_perte" => tr!(langue, sens = "compte comptable par défaut"; "Résultat (perte)"),
        "bilan_ouverture" => tr!(langue, sens = "compte comptable par défaut"; "Bilan d'ouverture"),
        "bilan_cloture" => tr!(langue, sens = "compte comptable par défaut"; "Bilan de clôture"),
        autre => autre.to_string(),
    }
}

pub fn lister_defauts(conn: &Connection) -> Resultat<Vec<CompteDefaut>> {
    let mut stmt = conn.prepare("SELECT cle, compte FROM comptes_defaut ORDER BY cle")?;
    let liste = stmt
        .query_map([], |r| Ok(CompteDefaut { cle: r.get(0)?, compte: r.get(1)? }))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

/// Enregistre les comptes par défaut ; chaque compte doit exister et être actif.
pub fn enregistrer_defauts(conn: &mut Connection, defauts: &[CompteDefaut]) -> Resultat<()> {
    let tx = conn.transaction()?;
    for d in defauts {
        let compte = d.compte.trim();
        // Comptes collectifs des tiers : le changement ne concerne que les nouvelles fiches.
        let racine = match d.cle.as_str() {
            "clients" => Some("411"),
            "fournisseurs" => Some("401"),
            _ => None,
        };
        if let Some(r) = racine {
            if !compte.starts_with(r) {
                return erreur(d.cle.clone(), tr!("Ce compte collectif doit commencer par {r}.", r = r));
            }
        }
        verifier_compte(&tx, &d.cle, compte)?;
        if tx.execute("UPDATE comptes_defaut SET compte = ?1 WHERE cle = ?2", params![compte, d.cle])? == 0 {
            return erreur(d.cle.clone(), tr!("Compte par défaut inconnu."));
        }
    }
    tx.commit()?;
    Ok(())
}

// --- Commandes ---------------------------------------------------------------------

#[tauri::command]
pub async fn lister_comptes(db: State<'_, Db>) -> Resultat<Vec<Compte>> {
    lister(&*db.connexion()?)
}

#[tauri::command]
pub async fn creer_compte(db: State<'_, Db>, numero: String, libelle: String) -> Resultat<()> {
    creer(&*db.connexion()?, &numero, &libelle)
}

#[tauri::command]
pub async fn renommer_compte(db: State<'_, Db>, numero: String, libelle: String) -> Resultat<()> {
    renommer(&*db.connexion()?, &numero, &libelle)
}

#[tauri::command]
pub async fn changer_actif_compte(db: State<'_, Db>, numero: String, actif: bool) -> Resultat<()> {
    changer_actif(&*db.connexion()?, &numero, actif)
}

#[tauri::command]
pub async fn supprimer_compte(db: State<'_, Db>, numero: String) -> Resultat<()> {
    supprimer(&*db.connexion()?, &numero)
}

#[tauri::command]
pub async fn lister_journaux_comptables(db: State<'_, Db>) -> Resultat<Vec<Journal>> {
    lister_journaux(&*db.connexion()?)
}

#[tauri::command]
pub async fn enregistrer_journal_comptable(db: State<'_, Db>, journal: Journal) -> Resultat<()> {
    enregistrer_journal(&*db.connexion()?, &journal)
}

#[tauri::command]
pub async fn lister_comptes_defaut(db: State<'_, Db>) -> Resultat<Vec<CompteDefaut>> {
    lister_defauts(&*db.connexion()?)
}

#[tauri::command]
pub async fn enregistrer_comptes_defaut(db: State<'_, Db>, defauts: Vec<CompteDefaut>) -> Resultat<()> {
    enregistrer_defauts(&mut *db.connexion()?, &defauts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::ouvrir_en_memoire;
    use std::collections::HashMap;

    /// Les libellés cités par les messages (`libelle_defaut`) sont ceux de l'écran Préférences ›
    /// Comptes par défaut, et chaque clé de la base en a un.
    #[test]
    fn libelles_des_comptes_par_defaut_comme_a_l_ecran() {
        let ts = include_str!("../../../src/app/core/parametres/parametres.model.ts");
        let debut = ts.find("export const GROUPES_COMPTES_DEFAUT").expect("GROUPES_COMPTES_DEFAUT");
        let bloc = &ts[debut..ts[debut..].find("];").map(|f| debut + f).expect("fin du tableau")];
        let motif = regex::Regex::new(r#"\{ cle: "([a-z_]+)", libelle: \$localize`:[^:`]*:([^`]*)` \}"#).unwrap();
        let ecran: Vec<(String, String)> = motif.captures_iter(bloc).map(|c| (c[1].to_string(), c[2].to_string())).collect();
        assert!(ecran.len() >= 30, "{} comptes lus à l'écran", ecran.len());
        for (cle, libelle) in &ecran {
            assert_eq!(&libelle_defaut(cle, crate::i18n::Langue::Fr), libelle, "{cle}");
        }
        let conn = ouvrir_en_memoire();
        for d in lister_defauts(&conn).unwrap() {
            assert!(ecran.iter().any(|(c, _)| *c == d.cle), "« {} » absent de l'écran", d.cle);
        }
    }

    #[test]
    fn plan_comptable_2025_charge() {
        let conn = ouvrir_en_memoire();
        let tous = lister(&conn).unwrap();
        // Les deux comptes de TVA en attente (0032, TVA sur les encaissements) s'ajoutent au PCG.
        assert_eq!(tous.iter().filter(|c| c.origine == "utilisateur").map(|c| c.numero.as_str()).collect::<Vec<_>>(), ["44564", "44574"]);
        assert_eq!(tous.iter().filter(|c| c.origine == "pcg").count(), 851);
        let comptes = tous;
        let par_classe = comptes.iter().fold(HashMap::new(), |mut m, c| {
            *m.entry(c.classe).or_insert(0) += 1;
            m
        });
        assert_eq!(par_classe.len(), 8, "classes 1 à 8");
        assert!(par_classe.values().all(|&n| n >= 20 || n == 22));
        let libelle = |n: &str| comptes.iter().find(|c| c.numero == n).map(|c| c.libelle.as_str());
        assert_eq!(libelle("4117"), Some("Clients - Retenues de garantie"));
        assert_eq!(libelle("704"), Some("Travaux"));
        assert_eq!(libelle("53"), Some("Caisse"));
        assert_eq!(libelle("891"), Some("Bilan de clôture"));
        // Tous les comptes utilisés par les paramètres initiaux existent et sont marqués « utilisés ».
        for d in lister_defauts(&conn).unwrap() {
            assert!(comptes.iter().any(|c| c.numero == d.compte && c.utilise), "{}", d.compte);
        }
    }

    #[test]
    fn creer_renommer_supprimer() {
        let conn = ouvrir_en_memoire();
        creer(&conn, "51211", "Banque Crédit Agricole").unwrap();
        assert!(creer(&conn, "51211", "Doublon").is_err());
        assert!(creer(&conn, "9123", "Classe 9").is_err());
        assert!(creer(&conn, "4X1", "Lettres").is_err());
        assert!(creer(&conn, "6999999", "").is_err());
        creer(&conn, "6999999", "Sous-compte libre").unwrap(); // parent 69 existe
        renommer(&conn, "51211", "Banque CA Lyon").unwrap();
        supprimer(&conn, "51211").unwrap();
        assert!(supprimer(&conn, "512").is_err(), "compte du PCG");
        assert!(changer_actif(&conn, "411", false).is_err(), "compte par défaut des clients");
        changer_actif(&conn, "6999999", false).unwrap();
        assert!(verifier_compte(&conn, "x", "6999999").is_err(), "désactivé");
    }

    #[test]
    fn journaux_et_comptes_par_defaut() {
        let mut conn = ouvrir_en_memoire();
        assert_eq!(lister_journaux(&conn).unwrap().len(), 6);
        enregistrer_journal(&conn, &Journal { code: "b2".into(), libelle: "Banque 2".into(), type_journal: "banque".into(), actif: true }).unwrap();
        assert!(lister_journaux(&conn).unwrap().iter().any(|j| j.code == "B2"));
        assert!(enregistrer_journal(&conn, &Journal { code: "TROP-LONG".into(), libelle: "x".into(), type_journal: "od".into(), actif: true }).is_err());

        enregistrer_defauts(&mut conn, &[CompteDefaut { cle: "travaux".into(), compte: "706".into() }]).unwrap();
        assert!(lister_defauts(&conn).unwrap().iter().any(|d| d.cle == "travaux" && d.compte == "706"));
        assert!(enregistrer_defauts(&mut conn, &[CompteDefaut { cle: "travaux".into(), compte: "999".into() }]).is_err());
        assert!(enregistrer_defauts(&mut conn, &[CompteDefaut { cle: "inconnue".into(), compte: "706".into() }]).is_err());
    }
}
