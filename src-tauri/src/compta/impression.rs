//! États comptables imprimés (étape 10C, `modeles/etat.typ` en paysage) : consultation d'un
//! compte, grand livre, balance, journal centralisateur, détail d'un journal. Les calculs sont
//! dans `etats.rs` ; ici, la mise en forme.

use rusqlite::Connection;
use serde_json::{json, Value};

use super::etats;
use super::model::{CompteMouvemente, FiltreEtat, GenreEtat, MontantsBalance};
use crate::error::Resultat;
use crate::impression::donnees::{emetteur_imprime, ligne_legale};
use crate::impression::emetteur::{self, EmetteurFige};
use crate::impression::fichiers;
use crate::impression::pieces::PdfPiece;
use crate::reglements::impression::{colonne, rendre, Colonne, Tableau};
use crate::ventes::mentions::{date_fr, euros_fr};
use crate::ventes::repo::aujourd_hui;

/// Montant sans symbole (colonnes d'un état comptable), vide s'il est nul.
fn montant(centimes: i64) -> String {
    if centimes == 0 { String::new() } else { euros_fr(centimes).replace(" €", "") }
}

/// Solde avec son sens : « 1 234,56 D » (débiteur) ou « C » (créditeur).
fn solde(centimes: i64) -> String {
    match centimes.signum() {
        0 => "0,00".into(),
        1 => format!("{} D", montant(centimes)),
        _ => format!("{} C", montant(-centimes)),
    }
}

/// Code de lettrage imprimé : en minuscules s'il est partiel (usage des logiciels comptables).
pub(crate) fn code_lettrage(code: Option<&str>, partiel: bool) -> String {
    match code {
        Some(c) if partiel => c.to_lowercase(),
        Some(c) => c.to_string(),
        None => String::new(),
    }
}

/// Un tableau avec le style de chaque ligne (`titre`, `total` ou rien).
fn tableau(colonnes: Vec<Colonne>, lignes: Vec<(Option<&str>, Vec<String>)>, pied: Option<Vec<String>>) -> Value {
    let styles: Vec<Option<&str>> = lignes.iter().map(|(s, _)| *s).collect();
    let t = Tableau { colonnes, lignes: lignes.into_iter().map(|(_, l)| l).collect(), totaux: Vec::new(), pied };
    let mut v = serde_json::to_value(t).unwrap_or(Value::Null);
    v["styles"] = json!(styles);
    v
}

fn note_validees(f: &FiltreEtat) -> String {
    if f.validees {
        "Écritures validées seulement.".into()
    } else {
        "Écritures validées et provisoires : une écriture pas encore validée peut encore changer.".into()
    }
}

const NOTE_REPORT: &str = "Report : solde au début de la période. Les comptes de charges et de produits (classes 6 et 7) \
                           repartent de zéro au début de l'exercice.";

fn donnees(e: &EmetteurFige, titre: &str, f: &FiltreEtat, jour: &str, tableau: Value, notes: Vec<String>) -> Value {
    let periode = format!("Du {} au {}", date_fr(&f.du), date_fr(&f.au));
    json!({
        "rappel": format!("{titre} · {}", periode.to_lowercase()),
        "filigrane": Value::Null,
        "ligneLegale": ligne_legale(e),
        "emetteur": emetteur_imprime(e, None),
        "paysage": true,
        "titre": titre,
        "sousTitre": format!("{periode} · établi le {}", date_fr(jour)),
        "tableau": tableau,
        "notes": notes,
    })
}

fn piece(conn: &Connection, titre: &str, f: &FiltreEtat, t: Value, notes: Vec<String>, ident: &str) -> Resultat<PdfPiece> {
    let jour = aujourd_hui();
    let e = emetteur::actuel(conn)?;
    let d = donnees(&e, titre, f, &jour, t, notes);
    let (octets, avertissements) = rendre(conn, "etat", d, &format!("anvaya/{ident}/{}/{}", f.du, f.au), &jour)?;
    Ok(PdfPiece {
        octets,
        nom: fichiers::nom_propre(&format!("{titre} - {} au {}", f.du, f.au)),
        fige: false,
        avertissements,
        annee: f.au.get(..4).unwrap_or("0000").to_string(),
    })
}

fn colonnes_mouvements(avec_compte: bool) -> Vec<Colonne> {
    let mut c = vec![colonne("Date", Some(19.0), false), colonne("Jnl", Some(11.0), false), colonne("Pièce", Some(28.0), false)];
    if avec_compte {
        c.push(colonne("Compte", Some(20.0), false));
    }
    c.extend([
        colonne("Libellé", None, false),
        colonne("Let.", Some(11.0), false),
        colonne("Débit", Some(26.0), true),
        colonne("Crédit", Some(26.0), true),
        colonne("Solde", Some(29.0), true),
    ]);
    c
}

/// Lignes d'un compte : report, mouvements, total (avec un titre au grand livre).
fn lignes_compte(c: &CompteMouvemente, f: &FiltreEtat, avec_compte: bool, titre: bool) -> Vec<(Option<&'static str>, Vec<String>)> {
    let vide = |n: usize| vec![String::new(); n];
    let mut lignes = Vec::new();
    let avant = if avec_compte { 4 } else { 3 };
    if titre {
        let mut l = vide(avant);
        l[2] = c.numero.clone();
        l.extend([c.libelle.clone(), String::new(), String::new(), String::new(), String::new()]);
        lignes.push((Some("titre"), l));
    }
    let mut report = vec![date_fr(&f.du)];
    report.extend(vide(avant - 1));
    report.extend([format!("Report au {}", date_fr(&f.du)), String::new(), montant(c.report.max(0)), montant((-c.report).max(0)), solde(c.report)]);
    lignes.push((None, report));
    for m in &c.mouvements {
        let mut l = vec![date_fr(&m.date), m.journal.clone(), m.piece_ref.clone()];
        if avec_compte {
            l.push(m.compte.clone());
        }
        let libelle = match (&m.tiers_code, avec_compte) {
            (Some(code), false) => format!("{} ({code})", m.libelle),
            _ => m.libelle.clone(),
        };
        l.extend([libelle, code_lettrage(m.lettrage.as_deref(), m.lettrage_partiel), montant(m.debit), montant(m.credit), solde(m.solde)]);
        lignes.push((None, l));
    }
    let mut total = vide(avant);
    total.extend([format!("Total {}", c.numero), String::new(), montant(c.debit), montant(c.credit), solde(c.solde)]);
    lignes.push((Some("total"), total));
    lignes
}

pub fn pdf_consultation(conn: &mut Connection, f: &FiltreEtat) -> Resultat<PdfPiece> {
    let c = etats::consultation(conn, f)?;
    // Un tiers sur tous ses comptes : la colonne du compte.
    let avec_compte = f.compte.as_deref().is_none_or(|x| x.trim().is_empty());
    let t = tableau(colonnes_mouvements(avec_compte), lignes_compte(&c, f, avec_compte, false), None);
    let titre = format!("Compte {} · {}", c.numero, c.libelle);
    piece(conn, &titre, f, t, vec![note_validees(f), NOTE_REPORT.into()], "consultation")
}

pub fn pdf_grand_livre(conn: &mut Connection, f: &FiltreEtat) -> Resultat<PdfPiece> {
    let g = etats::grand_livre(conn, f)?;
    let mut lignes = Vec::new();
    for c in &g.comptes {
        lignes.extend(lignes_compte(c, f, false, true));
    }
    let pied = vec![String::new(), String::new(), String::new(), "Total général".into(), String::new(), montant(g.debit), montant(g.credit), String::new()];
    let t = tableau(colonnes_mouvements(false), lignes, Some(pied));
    let titre = match f.genre {
        GenreEtat::Generale => "Grand livre",
        GenreEtat::Clients => "Grand livre des clients",
        GenreEtat::Fournisseurs => "Grand livre des fournisseurs",
    };
    let mut notes = vec![note_validees(f), NOTE_REPORT.into()];
    let borne = |b: &Option<String>| b.as_deref().map(str::trim).filter(|x| !x.is_empty()).map(String::from);
    let (de, a) = (borne(&f.compte_de), borne(&f.compte_a));
    if de.is_some() || a.is_some() {
        notes.push(format!("Comptes {}.", plage(de.as_deref().unwrap_or(""), a.as_deref())));
    }
    piece(conn, titre, f, t, notes, "grand-livre")
}

/// « de 4 à 5 », « à partir de 4 », « jusqu'à 5 ».
fn plage(de: &str, a: Option<&str>) -> String {
    match (de.is_empty(), a) {
        (false, Some(a)) => format!("de {de} à {a}"),
        (false, None) => format!("à partir de {de}"),
        (true, Some(a)) => format!("jusqu'à {a}"),
        (true, None) => String::new(),
    }
}

fn cellules_balance(m: &MontantsBalance) -> [String; 6] {
    [montant(m.ouverture_debit), montant(m.ouverture_credit), montant(m.debit), montant(m.credit), montant(m.solde_debit), montant(m.solde_credit)]
}

pub fn pdf_balance(conn: &mut Connection, f: &FiltreEtat) -> Resultat<PdfPiece> {
    let b = etats::balance(conn, f)?;
    let colonnes = vec![
        colonne(if f.genre == GenreEtat::Generale { "Compte" } else { "Code" }, Some(22.0), false),
        colonne("Intitulé", None, false),
        colonne("Ouverture débit", Some(25.0), true),
        colonne("Ouverture crédit", Some(25.0), true),
        colonne("Mouvements débit", Some(25.0), true),
        colonne("Mouvements crédit", Some(25.0), true),
        colonne("Solde débiteur", Some(25.0), true),
        colonne("Solde créditeur", Some(25.0), true),
    ];
    let mut lignes: Vec<(Option<&str>, Vec<String>)> = Vec::new();
    for (i, l) in b.lignes.iter().enumerate() {
        let mut cellules = vec![l.numero.clone(), l.libelle.clone()];
        cellules.extend(cellules_balance(&l.montants));
        lignes.push((None, cellules));
        // Sous-total de la classe après son dernier compte.
        let classe = l.numero.get(..1).unwrap_or_default();
        let fin_classe = b.lignes.get(i + 1).is_none_or(|s| s.numero.get(..1).unwrap_or_default() != classe);
        if let Some(c) = b.classes.iter().find(|c| fin_classe && c.classe == classe) {
            let mut cellules = vec![String::new(), format!("Total classe {} · {}", c.classe, c.libelle)];
            cellules.extend(cellules_balance(&c.montants));
            lignes.push((Some("total"), cellules));
        }
    }
    let mut pied = vec![String::new(), "Total".into()];
    pied.extend(cellules_balance(&b.total));
    let t = tableau(colonnes, lignes, Some(pied));
    let titre = match f.genre {
        GenreEtat::Generale => "Balance générale",
        GenreEtat::Clients => "Balance des clients",
        GenreEtat::Fournisseurs => "Balance des fournisseurs",
    };
    piece(conn, titre, f, t, vec![note_validees(f), NOTE_REPORT.into()], "balance")
}

/// Journal centralisateur, ou le détail d'un journal quand le filtre en nomme un.
pub fn pdf_journaux(conn: &mut Connection, f: &FiltreEtat) -> Resultat<PdfPiece> {
    if f.journal.as_deref().is_some_and(|j| !j.trim().is_empty()) {
        return pdf_journal(conn, f);
    }
    let c = etats::centralisateur(conn, f)?;
    let colonnes = vec![
        colonne("Journal", Some(16.0), false),
        colonne("Intitulé", None, false),
        colonne("Mois", Some(30.0), false),
        colonne("Écritures", Some(20.0), true),
        colonne("Débit", Some(30.0), true),
        colonne("Crédit", Some(30.0), true),
    ];
    let mut lignes: Vec<(Option<&str>, Vec<String>)> = Vec::new();
    for (i, l) in c.lignes.iter().enumerate() {
        lignes.push((None, vec![l.journal.clone(), l.journal_libelle.clone(), mois_fr(&l.mois), l.ecritures.to_string(), montant(l.debit), montant(l.credit)]));
        let fin = c.lignes.get(i + 1).is_none_or(|s| s.journal != l.journal);
        let du_journal: Vec<_> = c.lignes.iter().filter(|x| x.journal == l.journal).collect();
        if fin && du_journal.len() > 1 {
            lignes.push((
                Some("total"),
                vec![
                    String::new(),
                    format!("Total {}", l.journal),
                    String::new(),
                    du_journal.iter().map(|x| x.ecritures).sum::<i64>().to_string(),
                    montant(du_journal.iter().map(|x| x.debit).sum()),
                    montant(du_journal.iter().map(|x| x.credit).sum()),
                ],
            ));
        }
    }
    let pied = vec![String::new(), "Total".into(), String::new(), c.ecritures.to_string(), montant(c.debit), montant(c.credit)];
    let t = tableau(colonnes, lignes, Some(pied));
    piece(conn, "Journal centralisateur", f, t, vec![note_validees(f)], "journaux")
}

fn pdf_journal(conn: &mut Connection, f: &FiltreEtat) -> Resultat<PdfPiece> {
    let j = etats::journal(conn, f)?;
    let colonnes = vec![
        colonne("Date", Some(19.0), false),
        colonne("Pièce", Some(28.0), false),
        colonne("Compte", Some(20.0), false),
        colonne("Tiers", Some(22.0), false),
        colonne("Libellé", None, false),
        colonne("Débit", Some(28.0), true),
        colonne("Crédit", Some(28.0), true),
    ];
    let lignes = j
        .lignes
        .iter()
        .map(|l| {
            (
                None,
                vec![
                    date_fr(&l.date),
                    l.piece_ref.clone(),
                    l.compte.clone(),
                    l.tiers_code.clone().unwrap_or_default(),
                    l.libelle.clone(),
                    montant(l.debit),
                    montant(l.credit),
                ],
            )
        })
        .collect();
    let pied = vec![String::new(), String::new(), String::new(), String::new(), "Total".into(), montant(j.debit), montant(j.credit)];
    let t = tableau(colonnes, lignes, Some(pied));
    piece(conn, &format!("Journal {} · {}", j.journal, j.libelle), f, t, vec![note_validees(f)], "journal")
}

const MOIS: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];

/// « 2026-11 » → « novembre 2026 ».
fn mois_fr(mois: &str) -> String {
    match (mois.get(..4), mois.get(5..7).and_then(|m| m.parse::<usize>().ok())) {
        (Some(a), Some(m)) if (1..=12).contains(&m) => format!("{} {a}", MOIS[m - 1]),
        _ => mois.to_string(),
    }
}

// ---------------------------------------------------------------------------
// État de rapprochement (étape 10E)
// ---------------------------------------------------------------------------

/// Montant signé, toujours écrit (zéro compris).
fn signe(centimes: i64) -> String {
    if centimes == 0 { "0,00".into() } else { euros_fr(centimes).replace(" €", "") }
}

pub fn pdf_etat_rapprochement(conn: &mut Connection, banque_id: i64, au: Option<&str>) -> Resultat<PdfPiece> {
    let e = super::rapprochement::etat(conn, banque_id, au)?;
    let colonnes = vec![colonne("Date", Some(20.0), false), colonne("Pièce", Some(34.0), false), colonne("Libellé", None, false), colonne("Montant", Some(32.0), true)];
    let vide = String::new;
    let mut lignes: Vec<(Option<&str>, Vec<String>)> = vec![
        (
            Some("titre"),
            vec![vide(), vide(), format!("Solde de la banque au {} d'après les relevés", date_fr(&e.au)), e.solde_releve.map(signe).unwrap_or_else(|| "inconnu".into())],
        ),
        (None, vec![vide(), vide(), format!("Solde du compte {} au {}", e.compte, date_fr(&e.au)), signe(e.solde_comptable)]),
        (Some("titre"), vec![vide(), vide(), "Écritures pas encore passées en banque (à retrancher)".into(), vide()]),
    ];
    for l in &e.ecritures {
        lignes.push((None, vec![date_fr(&l.date), l.piece_ref.clone(), l.libelle.clone(), signe(l.montant)]));
    }
    lignes.push((Some("total"), vec![vide(), vide(), "Total".into(), signe(e.ecritures.iter().map(|l| l.montant).sum())]));
    lignes.push((Some("titre"), vec![vide(), vide(), "Opérations du relevé pas encore comptabilisées (à ajouter)".into(), vide()]));
    for l in &e.releve {
        lignes.push((None, vec![date_fr(&l.date), l.reference.clone().unwrap_or_default(), l.libelle.clone(), signe(l.montant)]));
    }
    lignes.push((Some("total"), vec![vide(), vide(), "Total".into(), signe(e.releve.iter().map(|l| l.montant).sum())]));
    lignes.push((Some("total"), vec![vide(), vide(), "Solde rapproché".into(), signe(e.solde_rapproche)]));
    let pied = vec![vide(), vide(), "Écart avec la banque".into(), e.ecart.map(signe).unwrap_or_else(|| "—".into())];
    let t = tableau(colonnes, lignes, Some(pied));
    let mut notes = vec!["Montants positifs : entrées d'argent ; négatifs : sorties.".to_string()];
    if e.solde_releve.is_none() {
        notes.push("Les relevés de cette banque ne donnent pas de solde (fichier CSV) : l'écart ne se calcule pas.".into());
    }
    let jour = aujourd_hui();
    let em = emetteur::actuel(conn)?;
    let titre = format!("État de rapprochement · {}", e.banque);
    let d = json!({
        "rappel": format!("{titre} au {}", date_fr(&e.au)),
        "filigrane": Value::Null,
        "ligneLegale": ligne_legale(&em),
        "emetteur": emetteur_imprime(&em, None),
        "paysage": false,
        "titre": titre,
        "sousTitre": format!("Au {} · établi le {}", date_fr(&e.au), date_fr(&jour)),
        "tableau": t,
        "notes": notes,
    });
    let (octets, avertissements) = rendre(conn, "etat", d, &format!("anvaya/rapprochement/{banque_id}/{}", e.au), &jour)?;
    Ok(PdfPiece {
        octets,
        nom: fichiers::nom_propre(&format!("État de rapprochement {} - {}", e.banque, e.au)),
        fige: false,
        avertissements,
        annee: e.au.get(..4).unwrap_or("0000").to_string(),
    })
}
