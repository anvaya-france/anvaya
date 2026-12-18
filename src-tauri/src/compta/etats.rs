//! États de la comptabilité (étape 10C) : consultation d'un compte, grand livre, balance
//! (générale, clients, fournisseurs), journal centralisateur et détail d'un journal. Toujours
//! après actualisation des écritures automatiques ; la date d'une écriture est sa date
//! comptable (EcritureDate).
//!
//! Report (solde au début de la période) : les comptes de charges et de produits (classes 6 et
//! 7) repartent de zéro au début de l'exercice ; les autres cumulent depuis le début, ou depuis
//! l'exercice qui suit le dernier exercice clôturé (ses à-nouveaux reprennent alors les soldes).

use std::collections::{BTreeMap, HashMap};

use chrono::NaiveDate;
use rusqlite::{types::ToSql, Connection, OptionalExtension};

use super::model::{
    Balance, Centralisateur, CompteMouvemente, DetailJournal, FiltreEtat, GenreEtat, GrandLivre, LigneBalance, LigneCentralisateur, LigneJournal,
    MontantsBalance, MouvementCompte, TotalClasse,
};
use super::repo;
use crate::error::{AppError, Resultat};
use crate::tr;

/// Périmètre commun (paramètres ?3 à ?10, voir `Parametres`).
// i18n-ignorer : SQL
const PERIMETRE: &str = "(?3 = 0 OR e.validee_le IS NOT NULL)
   AND (?4 IS NULL OR l.compte >= ?4)
   AND (?5 IS NULL OR l.compte <= ?5 OR l.compte LIKE ?5 || '%')
   AND (?6 IS NULL OR l.compte = ?6)
   AND (?7 IS NULL OR l.client_id = ?7)
   AND (?8 IS NULL OR l.fournisseur_id = ?8)
   AND (?9 = 0 OR (?9 = 1 AND l.client_id IS NOT NULL) OR (?9 = 2 AND l.fournisseur_id IS NOT NULL))
   AND (?10 IS NULL OR e.journal = ?10)";

/// Ce qui précède la période et entre dans le report (?1 : début de la période ; ?11 : début de
/// l'exercice ; ?12 : début des reports des comptes de bilan).
// i18n-ignorer : SQL
const AVANT: &str = "e.date < ?1 AND e.date >= CASE WHEN substr(l.compte, 1, 1) IN ('6', '7') THEN ?11 ELSE ?12 END";

/// Le groupe de lettrage de la ligne `l` ne se solde pas (lettrage partiel).
pub(crate) const PARTIEL: &str = "(l.lettrage IS NOT NULL AND (SELECT sum(x.debit - x.credit) FROM ecritures_lignes x
      WHERE x.compte = l.compte AND x.lettrage = l.lettrage AND x.client_id IS l.client_id AND x.fournisseur_id IS l.fournisseur_id) <> 0)";

/// Libellé d'une classe de comptes du PCG (sous-totaux de la balance, à l'écran et imprimée).
fn libelle_classe(classe: &str) -> String {
    match classe {
        "1" => tr!("Comptes de capitaux"),
        "2" => tr!("Comptes d'immobilisations"),
        "3" => tr!("Comptes de stocks et en-cours"),
        "4" => tr!("Comptes de tiers"),
        "5" => tr!("Comptes financiers"),
        "6" => tr!("Comptes de charges"),
        "7" => tr!("Comptes de produits"),
        "8" => tr!("Comptes spéciaux"),
        _ => String::new(),
    }
}

fn erreur<T>(champ: &str, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

fn texte(v: &Option<String>) -> Option<String> {
    v.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

/// Le filtre vérifié et ses paramètres SQL (?1 à ?12).
struct Parametres {
    du: String,
    au: String,
    validees: i64,
    compte_de: Option<String>,
    compte_a: Option<String>,
    compte: Option<String>,
    client_id: Option<i64>,
    fournisseur_id: Option<i64>,
    genre: i64,
    journal: Option<String>,
    debut_exercice: String,
    debut_bilan: String,
}

impl Parametres {
    fn new(conn: &Connection, f: &FiltreEtat) -> Resultat<Self> {
        let valide = |d: &str| d.len() == 10 && NaiveDate::parse_from_str(d, "%Y-%m-%d").is_ok();
        let (du, au) = (f.du.trim().to_string(), f.au.trim().to_string());
        if !valide(&du) {
            return erreur("du", tr!("Date de début invalide."));
        }
        if !valide(&au) {
            return erreur("au", tr!("Date de fin invalide."));
        }
        if du > au {
            return erreur("au", tr!("La fin de la période précède son début."));
        }
        let debut_exercice: Option<String> =
            conn.query_row("SELECT max(date_debut) FROM exercices WHERE date_debut <= ?1", [&du], |r| r.get(0)).optional()?.flatten();
        let debut_bilan: Option<String> = conn
            .query_row(
                "SELECT min(date_debut) FROM exercices
                  WHERE date_debut > (SELECT max(date_fin) FROM exercices WHERE cloture = 1 AND date_fin < ?1)",
                [&du],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        Ok(Parametres {
            debut_exercice: debut_exercice.unwrap_or_else(|| du.clone()),
            debut_bilan: debut_bilan.unwrap_or_else(|| "0000-00-00".into()),
            du,
            au,
            validees: i64::from(f.validees),
            compte_de: texte(&f.compte_de),
            compte_a: texte(&f.compte_a),
            compte: texte(&f.compte),
            client_id: f.client_id,
            fournisseur_id: f.fournisseur_id,
            genre: match f.genre {
                GenreEtat::Generale => 0,
                GenreEtat::Clients => 1,
                GenreEtat::Fournisseurs => 2,
            },
            journal: texte(&f.journal),
        })
    }

    fn tous(&self) -> [&dyn ToSql; 12] {
        [
            &self.du,
            &self.au,
            &self.validees,
            &self.compte_de,
            &self.compte_a,
            &self.compte,
            &self.client_id,
            &self.fournisseur_id,
            &self.genre,
            &self.journal,
            &self.debut_exercice,
            &self.debut_bilan,
        ]
    }
}

/// Clé de regroupement : le compte, ou le client, ou le fournisseur.
fn cle(genre: GenreEtat) -> &'static str {
    match genre {
        GenreEtat::Generale => "l.compte",
        GenreEtat::Clients => "CAST(l.client_id AS TEXT)", // i18n-ignorer : SQL
        GenreEtat::Fournisseurs => "CAST(l.fournisseur_id AS TEXT)", // i18n-ignorer : SQL
    }
}

/// Numéro et intitulé de chaque compte, ou code et nom de chaque client ou fournisseur.
fn intitules(conn: &Connection, genre: GenreEtat) -> Resultat<HashMap<String, (String, String)>> {
    let sql = match genre {
        GenreEtat::Generale => "SELECT numero, numero, libelle FROM comptes",
        GenreEtat::Clients => {
            "SELECT CAST(id AS TEXT), code, coalesce(CASE type WHEN 'particulier' THEN trim(coalesce(prenom || ' ', '') || coalesce(nom, ''))
                                                      ELSE raison_sociale END, '') FROM clients"
        }
        GenreEtat::Fournisseurs => "SELECT CAST(id AS TEXT), code, raison_sociale FROM fournisseurs",
    };
    let mut m = HashMap::new();
    for ligne in conn.prepare(sql)?.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))? {
        let (k, numero, libelle) = ligne?;
        m.insert(k, (numero, libelle));
    }
    Ok(m)
}

/// Reports par clé.
fn reports(conn: &Connection, p: &Parametres, genre: GenreEtat) -> Resultat<HashMap<String, i64>> {
    let sql = format!(
        "SELECT {k}, sum(l.debit) - sum(l.credit) FROM ecritures_lignes l JOIN ecritures e ON e.id = l.ecriture_id
          WHERE {AVANT} AND {PERIMETRE} GROUP BY 1",
        k = cle(genre)
    );
    let m = conn
        .prepare(&sql)?
        .query_map(&p.tous()[..], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(m)
}

fn ids(genre: GenreEtat, k: &str) -> (Option<i64>, Option<i64>) {
    match genre {
        GenreEtat::Generale => (None, None),
        GenreEtat::Clients => (k.parse().ok(), None),
        GenreEtat::Fournisseurs => (None, k.parse().ok()),
    }
}

/// Comptes (ou tiers) mouvementés ou avec un report, chacun avec ses mouvements de la période.
fn comptes_mouvementes(conn: &Connection, p: &Parametres, genre: GenreEtat) -> Resultat<Vec<CompteMouvemente>> {
    let sql = format!(
        "SELECT {k}, e.id, e.date, e.journal, e.piece_ref, l.compte, coalesce(cl.code, fo.code), l.libelle, l.debit, l.credit, l.echeance,
                e.validee_le IS NOT NULL, l.lettrage, {PARTIEL}
           FROM ecritures_lignes l
           JOIN ecritures e ON e.id = l.ecriture_id
           LEFT JOIN clients cl ON cl.id = l.client_id
           LEFT JOIN fournisseurs fo ON fo.id = l.fournisseur_id
          WHERE e.date BETWEEN ?1 AND ?2 AND {PERIMETRE}
          ORDER BY 1, e.date, e.id, l.ordre",
        k = cle(genre)
    );
    let mut groupes: BTreeMap<String, Vec<MouvementCompte>> = BTreeMap::new();
    let mut stmt = conn.prepare(&sql)?;
    let lignes = stmt.query_map(&p.tous()[..10], |r| {
        Ok((
            r.get::<_, String>(0)?,
            MouvementCompte {
                ecriture_id: r.get(1)?,
                date: r.get(2)?,
                journal: r.get(3)?,
                piece_ref: r.get(4)?,
                compte: r.get(5)?,
                tiers_code: r.get(6)?,
                libelle: r.get(7)?,
                debit: r.get(8)?,
                credit: r.get(9)?,
                solde: 0,
                echeance: r.get(10)?,
                validee: r.get(11)?,
                lettrage: r.get(12)?,
                lettrage_partiel: r.get(13)?,
            },
        ))
    })?;
    for ligne in lignes {
        let (k, m) = ligne?;
        groupes.entry(k).or_default().push(m);
    }
    drop(stmt);
    let reports = reports(conn, p, genre)?;
    for k in reports.keys() {
        groupes.entry(k.clone()).or_default();
    }
    let noms = intitules(conn, genre)?;
    let mut comptes: Vec<CompteMouvemente> = groupes
        .into_iter()
        .filter_map(|(k, mut mouvements)| {
            let report = reports.get(&k).copied().unwrap_or(0);
            if report == 0 && mouvements.is_empty() {
                return None;
            }
            let mut solde = report;
            let (mut debit, mut credit) = (0, 0);
            for m in &mut mouvements {
                solde += m.debit - m.credit;
                m.solde = solde;
                debit += m.debit;
                credit += m.credit;
            }
            let (numero, libelle) = noms.get(&k).cloned().unwrap_or_else(|| (k.clone(), String::new()));
            let (client_id, fournisseur_id) = ids(genre, &k);
            Some(CompteMouvemente { numero, libelle, client_id, fournisseur_id, report, mouvements, debit, credit, solde })
        })
        .collect();
    comptes.sort_by(|a, b| a.numero.cmp(&b.numero));
    Ok(comptes)
}

/// Consultation d'un compte : un compte général, un client ou un fournisseur (ou un tiers sur
/// un compte), avec son solde progressif.
pub fn consultation(conn: &mut Connection, f: &FiltreEtat) -> Resultat<CompteMouvemente> {
    repo::actualiser(conn)?;
    let compte = texte(&f.compte);
    let genre = match (&compte, f.client_id, f.fournisseur_id) {
        (Some(_), _, _) => GenreEtat::Generale,
        (None, Some(_), _) => GenreEtat::Clients,
        (None, None, Some(_)) => GenreEtat::Fournisseurs,
        (None, None, None) => return erreur("compte", tr!("Choisissez un compte, un client ou un fournisseur.")),
    };
    let filtre = FiltreEtat { genre: GenreEtat::Generale, compte_de: None, compte_a: None, journal: None, ..f.clone() };
    let p = Parametres::new(conn, &filtre)?;
    let mut liste = comptes_mouvementes(conn, &p, genre)?;
    // Avec un compte et un tiers : une seule clé (le compte), les lignes de ce tiers.
    let c = match liste.len() {
        0 => {
            let (numero, libelle) = match genre {
                GenreEtat::Generale => {
                    let n = compte.clone().unwrap_or_default();
                    let l: Option<String> = conn.query_row("SELECT libelle FROM comptes WHERE numero = ?1", [&n], |r| r.get(0)).optional()?;
                    (n, l.ok_or_else(|| AppError::validation("compte", tr!("Compte inconnu.")))?)
                }
                _ => {
                    let k = f.client_id.or(f.fournisseur_id).unwrap_or_default().to_string();
                    intitules(conn, genre)?.remove(&k).ok_or_else(|| AppError::validation("compte", tr!("Tiers introuvable.")))?
                }
            };
            CompteMouvemente {
                numero,
                libelle,
                client_id: f.client_id,
                fournisseur_id: f.fournisseur_id,
                report: 0,
                mouvements: Vec::new(),
                debit: 0,
                credit: 0,
                solde: 0,
            }
        }
        _ => liste.remove(0),
    };
    if genre == GenreEtat::Generale && (f.client_id.is_some() || f.fournisseur_id.is_some()) {
        let k = f.client_id.or(f.fournisseur_id).unwrap_or_default().to_string();
        let g = if f.client_id.is_some() { GenreEtat::Clients } else { GenreEtat::Fournisseurs };
        if let Some((code, nom)) = intitules(conn, g)?.remove(&k) {
            return Ok(CompteMouvemente { libelle: format!("{} · {code} {nom}", c.libelle), client_id: f.client_id, fournisseur_id: f.fournisseur_id, ..c });
        }
    }
    Ok(c)
}

/// Grand livre : les comptes de la plage (ou les clients, ou les fournisseurs), chacun avec son
/// report, ses mouvements et son solde.
pub fn grand_livre(conn: &mut Connection, f: &FiltreEtat) -> Resultat<GrandLivre> {
    repo::actualiser(conn)?;
    let filtre = FiltreEtat { compte: None, client_id: None, fournisseur_id: None, journal: None, ..f.clone() };
    let p = Parametres::new(conn, &filtre)?;
    let comptes = comptes_mouvementes(conn, &p, f.genre)?;
    let debit = comptes.iter().map(|c| c.debit).sum();
    let credit = comptes.iter().map(|c| c.credit).sum();
    Ok(GrandLivre { comptes, debit, credit })
}

fn montants(report: i64, debit: i64, credit: i64) -> MontantsBalance {
    let solde = report + debit - credit;
    MontantsBalance {
        ouverture_debit: report.max(0),
        ouverture_credit: (-report).max(0),
        debit,
        credit,
        solde_debit: solde.max(0),
        solde_credit: (-solde).max(0),
    }
}

/// Balance : soldes d'ouverture, mouvements et soldes de clôture de chaque compte (ou client, ou
/// fournisseur) ; sous-totaux par classe pour la balance générale.
pub fn balance(conn: &mut Connection, f: &FiltreEtat) -> Resultat<Balance> {
    repo::actualiser(conn)?;
    let filtre = FiltreEtat { compte: None, client_id: None, fournisseur_id: None, journal: None, ..f.clone() };
    let p = Parametres::new(conn, &filtre)?;
    let sql = format!(
        "SELECT {k}, sum(l.debit), sum(l.credit) FROM ecritures_lignes l JOIN ecritures e ON e.id = l.ecriture_id
          WHERE e.date BETWEEN ?1 AND ?2 AND {PERIMETRE} GROUP BY 1",
        k = cle(f.genre)
    );
    let mut cumuls: BTreeMap<String, (i64, i64, i64)> = BTreeMap::new();
    for ligne in conn.prepare(&sql)?.query_map(&p.tous()[..10], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?)))? {
        let (k, d, c) = ligne?;
        let e = cumuls.entry(k).or_default();
        e.1 += d;
        e.2 += c;
    }
    for (k, r) in reports(conn, &p, f.genre)? {
        cumuls.entry(k).or_default().0 += r;
    }
    let noms = intitules(conn, f.genre)?;
    let mut lignes: Vec<LigneBalance> = cumuls
        .into_iter()
        .filter(|(_, (r, d, c))| *r != 0 || *d != 0 || *c != 0)
        .map(|(k, (r, d, c))| {
            let (numero, libelle) = noms.get(&k).cloned().unwrap_or_else(|| (k.clone(), String::new()));
            let (client_id, fournisseur_id) = ids(f.genre, &k);
            LigneBalance { numero, libelle, client_id, fournisseur_id, montants: montants(r, d, c) }
        })
        .collect();
    lignes.sort_by(|a, b| a.numero.cmp(&b.numero));
    let mut total = MontantsBalance::default();
    let mut classes: Vec<TotalClasse> = Vec::new();
    for l in &lignes {
        total.ajouter(&l.montants);
        if f.genre == GenreEtat::Generale {
            let classe = l.numero.get(..1).unwrap_or_default().to_string();
            if classes.last().is_none_or(|c| c.classe != classe) {
                let libelle = libelle_classe(&classe);
                classes.push(TotalClasse { classe, libelle, montants: MontantsBalance::default() });
            }
            if let Some(c) = classes.last_mut() {
                c.montants.ajouter(&l.montants);
            }
        }
    }
    Ok(Balance { genre: f.genre, lignes, classes, total })
}

/// Journal centralisateur : total de chaque journal, mois par mois.
pub fn centralisateur(conn: &mut Connection, f: &FiltreEtat) -> Resultat<Centralisateur> {
    repo::actualiser(conn)?;
    let p = Parametres::new(conn, f)?;
    let lignes: Vec<LigneCentralisateur> = conn
        .prepare(
            "SELECT e.journal, j.libelle, substr(e.date, 1, 7), count(DISTINCT e.id), sum(l.debit), sum(l.credit)
               FROM ecritures_lignes l JOIN ecritures e ON e.id = l.ecriture_id JOIN journaux j ON j.code = e.journal
              WHERE e.date BETWEEN ?1 AND ?2 AND (?3 = 0 OR e.validee_le IS NOT NULL) AND (?4 IS NULL OR e.journal = ?4)
              GROUP BY 1, 3 ORDER BY 1, 3",
        )?
        .query_map(rusqlite::params![p.du, p.au, p.validees, p.journal], |r| {
            Ok(LigneCentralisateur {
                journal: r.get(0)?,
                journal_libelle: r.get(1)?,
                mois: r.get(2)?,
                ecritures: r.get(3)?,
                debit: r.get(4)?,
                credit: r.get(5)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Centralisateur {
        ecritures: lignes.iter().map(|l| l.ecritures).sum(),
        debit: lignes.iter().map(|l| l.debit).sum(),
        credit: lignes.iter().map(|l| l.credit).sum(),
        lignes,
    })
}

/// Détail d'un journal sur la période : ses écritures ligne à ligne.
pub fn journal(conn: &mut Connection, f: &FiltreEtat) -> Resultat<DetailJournal> {
    repo::actualiser(conn)?;
    let p = Parametres::new(conn, f)?;
    let Some(code) = p.journal.clone() else {
        return erreur("journal", tr!("Choisissez un journal."));
    };
    let libelle: String = conn
        .query_row("SELECT libelle FROM journaux WHERE code = ?1", [&code], |r| r.get(0))
        .optional()?
        .ok_or_else(|| AppError::validation("journal", tr!("Journal inconnu.")))?;
    let lignes: Vec<LigneJournal> = conn
        .prepare(
            "SELECT e.id, e.date, e.piece_ref, e.numero, l.compte, c.libelle, coalesce(cl.code, fo.code), l.libelle, l.debit, l.credit,
                    e.validee_le IS NOT NULL
               FROM ecritures_lignes l
               JOIN ecritures e ON e.id = l.ecriture_id
               JOIN comptes c ON c.numero = l.compte
               LEFT JOIN clients cl ON cl.id = l.client_id
               LEFT JOIN fournisseurs fo ON fo.id = l.fournisseur_id
              WHERE e.journal = ?4 AND e.date BETWEEN ?1 AND ?2 AND (?3 = 0 OR e.validee_le IS NOT NULL)
              ORDER BY e.date, e.id, l.ordre",
        )?
        .query_map(rusqlite::params![p.du, p.au, p.validees, code], |r| {
            Ok(LigneJournal {
                ecriture_id: r.get(0)?,
                date: r.get(1)?,
                piece_ref: r.get(2)?,
                numero: r.get(3)?,
                compte: r.get(4)?,
                compte_libelle: r.get(5)?,
                tiers_code: r.get(6)?,
                libelle: r.get(7)?,
                debit: r.get(8)?,
                credit: r.get(9)?,
                validee: r.get(10)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(DetailJournal {
        debit: lignes.iter().map(|l| l.debit).sum(),
        credit: lignes.iter().map(|l| l.credit).sum(),
        journal: code,
        libelle,
        lignes,
    })
}
