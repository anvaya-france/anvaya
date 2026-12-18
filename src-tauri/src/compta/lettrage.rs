//! Lettrage (étape 10D) : un code (AA, AB…, puis AAA) commun aux lignes d'un même compte et d'un
//! même tiers qui se soldent (lettrage complet) ou se règlent en partie (partiel : leur somme
//! n'est pas nulle).
//!
//! - **Automatique**, refait à chaque actualisation : les pièces liées par une affectation
//!   (règlement, avoir ou écart sur une échéance, remboursement d'un crédit ; paiement ou avoir
//!   fournisseur, virement SEPA du paiement) forment un groupe ; sur chaque compte de tiers, ses
//!   lignes sont lettrées si elles se soldent, ou en partie si plusieurs pièces se règlent l'une
//!   l'autre. Un code reste tant que son groupe reste ; un code abandonné ne resert pas.
//! - **Manuel** : « Lettrer » les lignes choisies (un même compte, un même tiers), « Délettrer » ;
//!   le lettrage automatique ne touche plus aux lignes lettrées à la main.
//! - **Par montant et référence**, sur demande : les lignes non lettrées d'un compte qui se
//!   soldent ensemble, ou une à une par montant égal (la référence de la pièce départage).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde_json::json;

use super::model::{FiltreLettrage, LigneLettrage, ResultatLettrage, TableauLettrage, VueLettrage};
use crate::commun::audit::{self, ActionAudit};
use crate::error::{AppError, Resultat};
use crate::tr;
use crate::ventes::repo::aujourd_hui;

/// Compte et tiers : le périmètre d'un code de lettrage.
type Portee = (String, Option<i64>, Option<i64>);

/// Ordre des codes : les plus courts d'abord, puis alphabétique (AA < AZ < BA < ZZ < AAA).
fn cle_code(code: &str) -> (usize, &str) {
    (code.len(), code)
}

/// Code qui suit `code` (« AZ » → « BA », « ZZ » → « AAA ») ; le premier est « AA ».
pub fn code_suivant(code: Option<&str>) -> String {
    let Some(code) = code.filter(|c| !c.is_empty() && c.bytes().all(|b| b.is_ascii_uppercase())) else {
        return "AA".into();
    };
    let mut octets = code.as_bytes().to_vec();
    for i in (0..octets.len()).rev() {
        if octets[i] < b'Z' {
            octets[i] += 1;
            return String::from_utf8(octets).unwrap_or_else(|_| "AA".into());
        }
        octets[i] = b'A';
    }
    "A".repeat(code.len() + 1)
}

/// Le plus grand code déjà donné dans chaque périmètre (lettré à la main ou non).
fn derniers_codes(conn: &Connection) -> Resultat<HashMap<Portee, String>> {
    let mut m: HashMap<Portee, String> = HashMap::new();
    let mut stmt = conn.prepare("SELECT DISTINCT compte, client_id, fournisseur_id, lettrage FROM ecritures_lignes WHERE lettrage IS NOT NULL")?;
    let lignes = stmt.query_map([], |r| Ok(((r.get(0)?, r.get(1)?, r.get(2)?), r.get::<_, String>(3)?)))?;
    for ligne in lignes {
        let (portee, code) = ligne?;
        match m.get(&portee) {
            Some(c) if cle_code(c) >= cle_code(&code) => {}
            _ => {
                m.insert(portee, code);
            }
        }
    }
    Ok(m)
}

fn nouveau_code(derniers: &mut HashMap<Portee, String>, portee: &Portee) -> String {
    let code = code_suivant(derniers.get(portee).map(String::as_str));
    derniers.insert(portee.clone(), code.clone());
    code
}

/// Ensembles disjoints de sources (`vente:12`, `reglement:5`…).
#[derive(Default)]
struct Unions {
    parent: HashMap<String, String>,
}

impl Unions {
    fn trouver(&mut self, x: &str) -> String {
        let mut racine = x.to_string();
        while let Some(p) = self.parent.get(&racine).filter(|p| **p != racine) {
            racine = p.clone();
        }
        // Compression du chemin.
        let mut courant = x.to_string();
        while let Some(p) = self.parent.get(&courant).cloned().filter(|p| *p != courant) {
            self.parent.insert(courant, racine.clone());
            courant = p;
        }
        racine
    }

    fn unir(&mut self, a: &str, b: &str) {
        let (ra, rb) = (self.trouver(a), self.trouver(b));
        if ra != rb {
            // La plus petite clé devient la racine : résultat stable d'une fois sur l'autre.
            let (petite, grande) = if ra < rb { (ra, rb) } else { (rb, ra) };
            self.parent.insert(grande, petite.clone());
            self.parent.entry(petite.clone()).or_insert(petite);
        }
    }
}

/// La pièce d'une source : un à-nouveau est rattaché à sa pièce d'origine.
fn piece_de(source: &str) -> String {
    let mut parties = source.splitn(3, ':');
    let genre = parties.next().unwrap_or_default();
    let id = parties.next().unwrap_or_default();
    format!("{}:{id}", genre.strip_prefix("ouv_").unwrap_or(genre))
}

/// Affectation d'un client : id, crédit (type, règlement, avoir), débit (type, facture, remboursement).
type AffectationClient = (i64, String, Option<i64>, Option<i64>, String, Option<i64>, Option<i64>);
/// Affectation d'un fournisseur : crédit (type, paiement, son virement, avoir), débit (type, facture, remboursement).
type AffectationFournisseur = (String, Option<i64>, Option<i64>, Option<i64>, String, Option<i64>, Option<i64>);

/// Pièces liées par les affectations encore actives.
fn liens(conn: &Connection) -> Resultat<Unions> {
    let mut u = Unions::default();
    let clients: Vec<AffectationClient> = conn
        .prepare(
            "SELECT a.id, a.credit_type, a.reglement_id, a.avoir_id, a.debit_type, e.document_id, a.remboursement_id
               FROM affectations a LEFT JOIN echeances_clients e ON e.id = a.echeance_id
              WHERE a.annulee_le IS NULL",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, credit_type, reglement, avoir, debit_type, document, remboursement) in clients {
        let credit = match credit_type.as_str() {
            "reglement" => reglement.map(|r| format!("reglement:{r}")),
            "avoir" => avoir.map(|a| format!("vente:{a}")),
            _ => Some(format!("ecart:{id}")),
        };
        let debit = match debit_type.as_str() {
            "echeance" => document.map(|d| format!("vente:{d}")),
            "remboursement" => remboursement.map(|r| format!("reglement:{r}")),
            _ => Some(format!("ecart:{id}")),
        };
        if let (Some(c), Some(d)) = (credit, debit) {
            u.unir(&c, &d);
        }
    }
    let fournisseurs: Vec<AffectationFournisseur> = conn
        .prepare(
            "SELECT a.credit_type, a.paiement_id, p.virement_id, a.avoir_id, a.debit_type, e.document_id, a.remboursement_id
               FROM affectations_fournisseurs a
               LEFT JOIN paiements_fournisseurs p ON p.id = a.paiement_id
               LEFT JOIN echeances_fournisseurs e ON e.id = a.echeance_id",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (credit_type, paiement, virement, avoir, debit_type, document, remboursement) in fournisseurs {
        // Un paiement d'un virement SEPA n'a pas d'écriture : celle du virement le porte.
        let credit = match (credit_type.as_str(), virement) {
            ("paiement", Some(v)) => Some(format!("virement:{v}")),
            ("paiement", None) => paiement.map(|p| format!("paiement:{p}")),
            _ => avoir.map(|a| format!("achat:{a}")),
        };
        let debit = match debit_type.as_str() {
            "echeance" => document.map(|d| format!("achat:{d}")),
            _ => remboursement.map(|r| format!("paiement:{r}")),
        };
        if let (Some(c), Some(d)) = (credit, debit) {
            u.unir(&c, &d);
        }
    }
    Ok(u)
}

/// Ligne d'un compte de tiers tenue par le lettrage automatique.
struct LigneAuto {
    id: i64,
    montant: i64,
    lettrage: Option<String>,
    date_lettrage: Option<String>,
    piece: String,
    date: String,
}

/// Refait le lettrage automatique ; le nombre de lignes dont le lettrage a changé.
pub fn automatique(conn: &Connection) -> Resultat<usize> {
    let mut unions = liens(conn)?;
    let mut groupes: BTreeMap<(Portee, String), Vec<LigneAuto>> = BTreeMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT l.id, l.compte, l.client_id, l.fournisseur_id, l.debit - l.credit, l.lettrage, l.date_lettrage, e.source, e.date
               FROM ecritures_lignes l JOIN ecritures e ON e.id = l.ecriture_id
              WHERE (l.client_id IS NOT NULL OR l.fournisseur_id IS NOT NULL) AND l.lettrage_manuel = 0 AND e.source IS NOT NULL
              ORDER BY l.id",
        )?;
        let lignes = stmt.query_map([], |r| {
            Ok((
                (r.get::<_, String>(1)?, r.get::<_, Option<i64>>(2)?, r.get::<_, Option<i64>>(3)?),
                LigneAuto {
                    id: r.get(0)?,
                    montant: r.get(4)?,
                    lettrage: r.get(5)?,
                    date_lettrage: r.get(6)?,
                    piece: piece_de(&r.get::<_, String>(7)?),
                    date: r.get(8)?,
                },
            ))
        })?;
        for ligne in lignes {
            let (portee, l) = ligne?;
            let racine = unions.trouver(&l.piece);
            groupes.entry((portee, racine)).or_default().push(l);
        }
    }
    // Codes des lettrages manuels : jamais repris.
    let mut pris: BTreeSet<(Portee, String)> = conn
        .prepare("SELECT DISTINCT compte, client_id, fournisseur_id, lettrage FROM ecritures_lignes WHERE lettrage IS NOT NULL AND lettrage_manuel = 1")?
        .query_map([], |r| Ok(((r.get(0)?, r.get(1)?, r.get(2)?), r.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut derniers = derniers_codes(conn)?;

    // Les groupes à lettrer, et le code qu'ils gardent s'ils en ont déjà un.
    let mut voulus: Vec<(&(Portee, String), Option<String>)> = Vec::new();
    for (cle, lignes) in &groupes {
        let somme: i64 = lignes.iter().map(|l| l.montant).sum();
        let pieces: BTreeSet<&str> = lignes.iter().map(|l| l.piece.as_str()).collect();
        let deux_sens = lignes.iter().any(|l| l.montant > 0) && lignes.iter().any(|l| l.montant < 0);
        let a_lettrer = lignes.len() >= 2 && (somme == 0 || (deux_sens && pieces.len() >= 2));
        if !a_lettrer {
            continue;
        }
        let mut anciens: Vec<&str> = lignes.iter().filter_map(|l| l.lettrage.as_deref()).collect();
        anciens.sort_by_key(|c| cle_code(c));
        let garde = anciens.into_iter().find(|c| !pris.contains(&(cle.0.clone(), c.to_string()))).map(String::from);
        if let Some(c) = &garde {
            pris.insert((cle.0.clone(), c.clone()));
        }
        voulus.push((cle, garde));
    }
    let mut cibles: HashMap<i64, (Option<String>, Option<String>)> = HashMap::new();
    for (cle, garde) in voulus {
        let lignes = &groupes[cle];
        let code = garde.unwrap_or_else(|| nouveau_code(&mut derniers, &cle.0));
        let date = lignes.iter().map(|l| l.date.clone()).max();
        for l in lignes {
            cibles.insert(l.id, (Some(code.clone()), date.clone()));
        }
    }
    let mut changees = 0;
    let mut maj = conn.prepare("UPDATE ecritures_lignes SET lettrage = ?2, date_lettrage = ?3 WHERE id = ?1")?;
    for lignes in groupes.values() {
        for l in lignes {
            let (code, date) = cibles.remove(&l.id).unwrap_or((None, None));
            if code != l.lettrage || date != l.date_lettrage {
                maj.execute(params![l.id, code, date])?;
                changees += 1;
            }
        }
    }
    Ok(changees)
}

// ---------------------------------------------------------------------------
// Page « Lettrage »
// ---------------------------------------------------------------------------

/// Lignes d'un compte (et d'un tiers) avec leur lettrage ; actualise d'abord.
pub fn tableau(conn: &mut Connection, f: &FiltreLettrage) -> Resultat<TableauLettrage> {
    super::repo::actualiser(conn)?;
    let compte = f.compte.trim().to_string();
    let compte_libelle: String = conn
        .query_row("SELECT libelle FROM comptes WHERE numero = ?1", [&compte], |r| r.get(0))
        .optional()?
        .ok_or_else(|| AppError::validation("compte", tr!("Compte inconnu.")))?;
    let mut lignes: Vec<LigneLettrage> = conn
        .prepare(
            "SELECT l.id, e.id, e.date, e.journal, e.piece_ref, l.libelle, l.client_id, l.fournisseur_id, coalesce(cl.code, fo.code),
                    l.debit, l.credit, l.echeance, l.lettrage, l.lettrage_manuel, l.date_lettrage, e.validee_le IS NOT NULL
               FROM ecritures_lignes l
               JOIN ecritures e ON e.id = l.ecriture_id
               LEFT JOIN clients cl ON cl.id = l.client_id
               LEFT JOIN fournisseurs fo ON fo.id = l.fournisseur_id
              WHERE l.compte = ?1 AND (?2 IS NULL OR l.client_id = ?2) AND (?3 IS NULL OR l.fournisseur_id = ?3)
              ORDER BY e.date, e.id, l.ordre",
        )?
        .query_map(params![compte, f.client_id, f.fournisseur_id], |r| {
            Ok(LigneLettrage {
                id: r.get(0)?,
                ecriture_id: r.get(1)?,
                date: r.get(2)?,
                journal: r.get(3)?,
                piece_ref: r.get(4)?,
                libelle: r.get(5)?,
                client_id: r.get(6)?,
                fournisseur_id: r.get(7)?,
                tiers_code: r.get(8)?,
                debit: r.get(9)?,
                credit: r.get(10)?,
                echeance: r.get(11)?,
                lettrage: r.get(12)?,
                partiel: false,
                manuel: r.get(13)?,
                date_lettrage: r.get(14)?,
                validee: r.get(15)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut sommes: HashMap<(Option<i64>, Option<i64>, String), i64> = HashMap::new();
    for l in &lignes {
        if let Some(code) = &l.lettrage {
            *sommes.entry((l.client_id, l.fournisseur_id, code.clone())).or_default() += l.debit - l.credit;
        }
    }
    for l in &mut lignes {
        l.partiel = l.lettrage.as_ref().is_some_and(|c| sommes.get(&(l.client_id, l.fournisseur_id, c.clone())).is_some_and(|s| *s != 0));
    }
    let solde_non_lettre = lignes.iter().filter(|l| l.lettrage.is_none()).map(|l| l.debit - l.credit).sum();
    if f.vue == VueLettrage::ALettrer {
        lignes.retain(|l| l.lettrage.is_none() || l.partiel);
    }
    Ok(TableauLettrage { compte, compte_libelle, lignes, solde_non_lettre })
}

/// Ligne lue pour lettrer ou délettrer.
struct LigneChoisie {
    id: i64,
    portee: Portee,
    montant: i64,
    lettrage: Option<String>,
    manuel: bool,
}

fn choisies(conn: &Connection, ids: &[i64]) -> Resultat<Vec<LigneChoisie>> {
    let mut stmt = conn.prepare("SELECT compte, client_id, fournisseur_id, debit - credit, lettrage, lettrage_manuel FROM ecritures_lignes WHERE id = ?1")?;
    let mut liste = Vec::new();
    for &id in ids {
        let l = stmt
            .query_row([id], |r| {
                Ok(LigneChoisie { id, portee: (r.get(0)?, r.get(1)?, r.get(2)?), montant: r.get(3)?, lettrage: r.get(4)?, manuel: r.get(5)? })
            })
            .optional()?
            .ok_or_else(|| AppError::validation("lignes", tr!("Ligne d'écriture introuvable.")))?;
        liste.push(l);
    }
    Ok(liste)
}

/// Les lignes d'un code dans un périmètre.
fn lignes_du_code(tx: &Connection, portee: &Portee, code: &str) -> Resultat<Vec<(i64, i64)>> {
    let lignes = tx
        .prepare(
            "SELECT id, debit - credit FROM ecritures_lignes
              WHERE compte = ?1 AND client_id IS ?2 AND fournisseur_id IS ?3 AND lettrage = ?4",
        )?
        .query_map(params![portee.0, portee.1, portee.2, code], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(lignes)
}

fn lettre_auto() -> String {
    tr!("Une ligne choisie est lettrée d'après les affectations (règlement, avoir, écart) : corrigez l'affectation depuis la fiche de la pièce.")
}

fn tracer(tx: &Transaction<'_>, action: ActionAudit, portee: &Portee, code: &str, lignes: &[i64]) -> Resultat<()> {
    let details = json!({ "compte": portee.0, "clientId": portee.1, "fournisseurId": portee.2, "code": code, "lignes": lignes });
    audit::tracer(tx, "lettrage", lignes.iter().copied().min().unwrap_or(0), action, Some(&details))
}

/// « Lettrer » : les lignes choisies (et les groupes manuels qu'elles touchent) prennent un même
/// code ; partiel si elles ne se soldent pas.
pub fn lettrer(conn: &mut Connection, ids: &[i64]) -> Resultat<ResultatLettrage> {
    let lignes = choisies(conn, ids)?;
    let Some(premiere) = lignes.first() else {
        return Err(AppError::validation("lignes", tr!("Choisissez les lignes à lettrer.")));
    };
    let portee = premiere.portee.clone();
    if lignes.iter().any(|l| l.portee != portee) {
        return Err(AppError::validation("lignes", tr!("Les lignes à lettrer sont sur un même compte et un même client ou fournisseur.")));
    }
    if lignes.iter().any(|l| l.lettrage.is_some() && !l.manuel) {
        return Err(AppError::validation("lignes", lettre_auto()));
    }
    let tx = conn.transaction()?;
    // Les groupes manuels touchés se fondent dans le nouveau lettrage.
    let mut membres: BTreeMap<i64, i64> = lignes.iter().map(|l| (l.id, l.montant)).collect();
    let codes: BTreeSet<String> = lignes.iter().filter_map(|l| l.lettrage.clone()).collect();
    for code in &codes {
        membres.extend(lignes_du_code(&tx, &portee, code)?);
    }
    if membres.len() < 2 {
        return Err(AppError::validation("lignes", tr!("Choisissez au moins deux lignes.")));
    }
    let code = match codes.iter().min_by_key(|c| cle_code(c)) {
        Some(c) => c.clone(),
        None => {
            let mut derniers = derniers_codes(&tx)?;
            nouveau_code(&mut derniers, &portee)
        }
    };
    let jour = aujourd_hui();
    for id in membres.keys() {
        tx.execute("UPDATE ecritures_lignes SET lettrage = ?2, date_lettrage = ?3, lettrage_manuel = 1 WHERE id = ?1", params![id, code, jour])?;
    }
    let ids_membres: Vec<i64> = membres.keys().copied().collect();
    tracer(&tx, ActionAudit::Creation, &portee, &code, &ids_membres)?;
    tx.commit()?;
    Ok(ResultatLettrage { partiel: membres.values().sum::<i64>() != 0, lignes: membres.len(), code })
}

/// « Délettrer » : les groupes des lignes choisies perdent leur code ; le lettrage automatique
/// peut de nouveau s'en occuper.
pub fn delettrer(conn: &mut Connection, ids: &[i64]) -> Resultat<usize> {
    let lignes = choisies(conn, ids)?;
    if lignes.iter().any(|l| l.lettrage.is_some() && !l.manuel) {
        return Err(AppError::validation("lignes", lettre_auto()));
    }
    let groupes: BTreeSet<(Portee, String)> = lignes.iter().filter_map(|l| l.lettrage.clone().map(|c| (l.portee.clone(), c))).collect();
    if groupes.is_empty() {
        return Err(AppError::validation("lignes", tr!("Aucune des lignes choisies n'est lettrée.")));
    }
    let tx = conn.transaction()?;
    let mut total = 0;
    for (portee, code) in &groupes {
        let membres: Vec<i64> = lignes_du_code(&tx, portee, code)?.into_iter().map(|(id, _)| id).collect();
        for id in &membres {
            tx.execute("UPDATE ecritures_lignes SET lettrage = NULL, date_lettrage = NULL, lettrage_manuel = 0 WHERE id = ?1", [id])?;
        }
        tracer(&tx, ActionAudit::Suppression, portee, code, &membres)?;
        total += membres.len();
    }
    // Les lignes rendues au lettrage automatique : refait tout de suite.
    automatique(&tx)?;
    tx.commit()?;
    Ok(total)
}

/// Ligne non lettrée candidate au lettrage par montant.
struct Candidate {
    id: i64,
    montant: i64,
    piece: String,
    libelle: String,
}

/// La référence de `a` se lit dans la pièce ou le libellé de `b` (ou l'inverse).
fn se_citent(a: &Candidate, b: &Candidate) -> bool {
    let cite = |x: &Candidate, y: &Candidate| {
        let p = x.piece.trim().to_lowercase();
        p.len() >= 3 && (y.piece.to_lowercase().contains(&p) || y.libelle.to_lowercase().contains(&p))
    };
    cite(a, b) || cite(b, a)
}

/// Lettrage par montant et référence des lignes non lettrées d'un compte (et d'un tiers) :
/// celles d'un tiers qui se soldent ensemble, sinon une à une par montant égal, la référence
/// départageant ; le nombre de lettrages faits.
pub fn par_montant(conn: &mut Connection, compte: &str, client_id: Option<i64>, fournisseur_id: Option<i64>) -> Resultat<usize> {
    super::repo::actualiser(conn)?;
    let mut par_portee: BTreeMap<Portee, Vec<Candidate>> = BTreeMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT l.id, l.compte, l.client_id, l.fournisseur_id, l.debit - l.credit, e.piece_ref, l.libelle
               FROM ecritures_lignes l JOIN ecritures e ON e.id = l.ecriture_id
              WHERE l.compte = ?1 AND l.lettrage IS NULL AND (?2 IS NULL OR l.client_id = ?2) AND (?3 IS NULL OR l.fournisseur_id = ?3)
              ORDER BY e.date, l.id",
        )?;
        let lignes = stmt.query_map(params![compte.trim(), client_id, fournisseur_id], |r| {
            Ok(((r.get(1)?, r.get(2)?, r.get(3)?), Candidate { id: r.get(0)?, montant: r.get(4)?, piece: r.get(5)?, libelle: r.get(6)? }))
        })?;
        for ligne in lignes {
            let (portee, c) = ligne?;
            par_portee.entry(portee).or_default().push(c);
        }
    }
    let mut groupes: Vec<(Portee, Vec<i64>)> = Vec::new();
    for (portee, lignes) in par_portee {
        if lignes.len() >= 2 && lignes.iter().map(|l| l.montant).sum::<i64>() == 0 {
            groupes.push((portee, lignes.iter().map(|l| l.id).collect()));
            continue;
        }
        let mut pris: BTreeSet<i64> = BTreeSet::new();
        for d in lignes.iter().filter(|l| l.montant > 0) {
            let libres = |pris: &BTreeSet<i64>| -> Vec<&Candidate> { lignes.iter().filter(|c| c.montant == -d.montant && !pris.contains(&c.id)).collect() };
            if pris.contains(&d.id) {
                continue;
            }
            let candidates = libres(&pris);
            let choisie = candidates.iter().find(|c| se_citent(d, c)).copied().or_else(|| {
                // Sans référence commune : seulement si ce montant n'a qu'un débit et qu'un crédit.
                let debits = lignes.iter().filter(|x| x.montant == d.montant && !pris.contains(&x.id)).count();
                (candidates.len() == 1 && debits == 1).then(|| candidates[0])
            });
            if let Some(c) = choisie {
                pris.insert(d.id);
                pris.insert(c.id);
                groupes.push((portee.clone(), vec![d.id, c.id]));
            }
        }
    }
    let tx = conn.transaction()?;
    let mut derniers = derniers_codes(&tx)?;
    let jour = aujourd_hui();
    for (portee, ids) in &groupes {
        let code = nouveau_code(&mut derniers, portee);
        for id in ids {
            tx.execute("UPDATE ecritures_lignes SET lettrage = ?2, date_lettrage = ?3, lettrage_manuel = 1 WHERE id = ?1", params![id, code, jour])?;
        }
        tracer(&tx, ActionAudit::Creation, portee, &code, ids)?;
    }
    tx.commit()?;
    Ok(groupes.len())
}
