//! États comptables imprimés (étape 10C, `modeles/etat.typ` en paysage) : consultation d'un
//! compte, grand livre, balance, journal centralisateur, détail d'un journal. Les calculs sont
//! dans `etats.rs` ; ici, la mise en forme.

use rusqlite::Connection;
use serde_json::{json, Value};

use super::etats;
use super::model::{CompteMouvemente, FiltreEtat, GenreEtat, MontantsBalance};
use crate::error::Resultat;
use crate::tr;
use crate::impression::donnees::{emetteur_imprime, ligne_legale};
use crate::impression::emetteur::{self, EmetteurFige};
use crate::impression::fichiers;
use crate::impression::pieces::PdfPiece;
use crate::reglements::impression::{colonne, rendre, Colonne, Tableau};
use crate::commun::format;
use crate::i18n::langue_interface;
use crate::ventes::repo::aujourd_hui;

/// Montant sans symbole (colonnes d'un état comptable), vide s'il est nul.
fn montant(centimes: i64) -> String {
    if centimes == 0 { String::new() } else { format::montant_nu(langue_interface(), centimes) }
}

/// Solde avec son sens : « 1 234,56 D » (débiteur) ou « C » (créditeur).
fn solde(centimes: i64) -> String {
    match centimes.signum() {
        0 => format::montant_nu(langue_interface(), 0),
        1 => tr!("{montant} D", montant = montant(centimes)),
        _ => tr!("{montant} C", montant = montant(-centimes)),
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
        tr!("Écritures validées seulement.")
    } else {
        tr!("Écritures validées et provisoires : une écriture pas encore validée peut encore changer.")
    }
}

fn note_report() -> String {
    tr!("Report : solde au début de la période. Les comptes de charges et de produits (classes 6 et 7) repartent de zéro au début de l'exercice.")
}

fn donnees(e: &EmetteurFige, titre: &str, f: &FiltreEtat, jour: &str, tableau: Value, notes: Vec<String>) -> Value {
    let (du, au) = (format::date(langue_interface(), &f.du), format::date(langue_interface(), &f.au));
    json!({
        "rappel": tr!("{titre} · du {du} au {au}", titre = titre, du = du, au = au),
        "filigrane": Value::Null,
        "ligneLegale": ligne_legale(crate::i18n::langue_interface(), e),
        "emetteur": emetteur_imprime(crate::i18n::langue_interface(), e, None),
        "paysage": true,
        "titre": titre,
        "sousTitre": tr!("Du {du} au {au} · établi le {date}", du = du, au = au, date = format::date(langue_interface(), jour)),
        "tableau": tableau,
        "notes": notes,
    })
}

fn piece(conn: &Connection, titre: &str, f: &FiltreEtat, t: Value, notes: Vec<String>, ident: &str) -> Resultat<PdfPiece> {
    let jour = aujourd_hui();
    let e = emetteur::actuel(conn)?;
    let d = donnees(&e, titre, f, &jour, t, notes);
    let (octets, avertissements) = rendre(conn, "etat", d, &format!("anvaya/{ident}/{}/{}", f.du, f.au), &jour, crate::i18n::langue_interface())?;
    Ok(PdfPiece {
        octets,
        nom: fichiers::nom_propre(&format!("{titre} - {} au {}", f.du, f.au)), // i18n-ignorer : nom de fichier (phase 4)
        fige: false,
        avertissements,
        annee: f.au.get(..4).unwrap_or("0000").to_string(),
    })
}

fn colonnes_mouvements(avec_compte: bool) -> Vec<Colonne> {
    let mut c = vec![
        colonne(tr!("Date"), Some(19.0), false),
        colonne(tr!(sens = "journal comptable"; "Jnl"), Some(11.0), false),
        colonne(tr!("Pièce"), Some(28.0), false),
    ];
    if avec_compte {
        c.push(colonne(tr!("Compte"), Some(20.0), false));
    }
    c.extend([
        colonne(tr!("Libellé"), None, false),
        colonne(tr!("Let."), Some(11.0), false),
        colonne(tr!("Débit"), Some(26.0), true),
        colonne(tr!("Crédit"), Some(26.0), true),
        colonne(tr!(sens = "solde comptable"; "Solde"), Some(29.0), true),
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
    let mut report = vec![format::date(langue_interface(), &f.du)];
    report.extend(vide(avant - 1));
    report.extend([tr!("Report au {date}", date = format::date(langue_interface(), &f.du)), String::new(), montant(c.report.max(0)), montant((-c.report).max(0)), solde(c.report)]);
    lignes.push((None, report));
    for m in &c.mouvements {
        let mut l = vec![format::date(langue_interface(), &m.date), m.journal.clone(), m.piece_ref.clone()];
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
    total.extend([tr!("Total {compte}", compte = c.numero), String::new(), montant(c.debit), montant(c.credit), solde(c.solde)]);
    lignes.push((Some("total"), total));
    lignes
}

pub fn pdf_consultation(conn: &mut Connection, f: &FiltreEtat) -> Resultat<PdfPiece> {
    let c = etats::consultation(conn, f)?;
    // Un tiers sur tous ses comptes : la colonne du compte.
    let avec_compte = f.compte.as_deref().is_none_or(|x| x.trim().is_empty());
    let t = tableau(colonnes_mouvements(avec_compte), lignes_compte(&c, f, avec_compte, false), None);
    let titre = tr!("Compte {numero} · {libelle}", numero = c.numero, libelle = c.libelle);
    piece(conn, &titre, f, t, vec![note_validees(f), note_report()], "consultation")
}

pub fn pdf_grand_livre(conn: &mut Connection, f: &FiltreEtat) -> Resultat<PdfPiece> {
    let g = etats::grand_livre(conn, f)?;
    let mut lignes = Vec::new();
    for c in &g.comptes {
        lignes.extend(lignes_compte(c, f, false, true));
    }
    let pied = vec![String::new(), String::new(), String::new(), tr!("Total général"), String::new(), montant(g.debit), montant(g.credit), String::new()];
    let t = tableau(colonnes_mouvements(false), lignes, Some(pied));
    let titre = match f.genre {
        GenreEtat::Generale => tr!("Grand livre"),
        GenreEtat::Clients => tr!("Grand livre des clients"),
        GenreEtat::Fournisseurs => tr!("Grand livre des fournisseurs"),
    };
    let mut notes = vec![note_validees(f), note_report()];
    let borne = |b: &Option<String>| b.as_deref().map(str::trim).filter(|x| !x.is_empty()).map(String::from);
    if let Some(n) = note_plage(borne(&f.compte_de).as_deref(), borne(&f.compte_a).as_deref()) {
        notes.push(n);
    }
    piece(conn, &titre, f, t, notes, "grand-livre")
}

/// « Comptes de 4 à 5. », « Comptes à partir de 4. », « Comptes jusqu'à 5. »
fn note_plage(de: Option<&str>, a: Option<&str>) -> Option<String> {
    match (de, a) {
        (Some(de), Some(a)) => Some(tr!("Comptes de {de} à {a}.", de = de, a = a)),
        (Some(de), None) => Some(tr!("Comptes à partir de {de}.", de = de)),
        (None, Some(a)) => Some(tr!("Comptes jusqu'à {a}.", a = a)),
        (None, None) => None,
    }
}

fn cellules_balance(m: &MontantsBalance) -> [String; 6] {
    [montant(m.ouverture_debit), montant(m.ouverture_credit), montant(m.debit), montant(m.credit), montant(m.solde_debit), montant(m.solde_credit)]
}

pub fn pdf_balance(conn: &mut Connection, f: &FiltreEtat) -> Resultat<PdfPiece> {
    let b = etats::balance(conn, f)?;
    let colonnes = vec![
        colonne(if f.genre == GenreEtat::Generale { tr!("Compte") } else { tr!("Code") }, Some(22.0), false),
        colonne(tr!("Intitulé"), None, false),
        colonne(tr!("Ouverture débit"), Some(25.0), true),
        colonne(tr!("Ouverture crédit"), Some(25.0), true),
        colonne(tr!("Mouvements débit"), Some(25.0), true),
        colonne(tr!("Mouvements crédit"), Some(25.0), true),
        colonne(tr!("Solde débiteur"), Some(25.0), true),
        colonne(tr!("Solde créditeur"), Some(25.0), true),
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
            let mut cellules = vec![String::new(), tr!("Total classe {classe} · {libelle}", classe = c.classe, libelle = c.libelle)];
            cellules.extend(cellules_balance(&c.montants));
            lignes.push((Some("total"), cellules));
        }
    }
    let mut pied = vec![String::new(), tr!("Total")];
    pied.extend(cellules_balance(&b.total));
    let t = tableau(colonnes, lignes, Some(pied));
    let titre = match f.genre {
        GenreEtat::Generale => tr!(sens = "balance comptable"; "Balance générale"),
        GenreEtat::Clients => tr!(sens = "balance comptable"; "Balance des clients"),
        GenreEtat::Fournisseurs => tr!(sens = "balance comptable"; "Balance des fournisseurs"),
    };
    piece(conn, &titre, f, t, vec![note_validees(f), note_report()], "balance")
}

/// Journal centralisateur, ou le détail d'un journal quand le filtre en nomme un.
pub fn pdf_journaux(conn: &mut Connection, f: &FiltreEtat) -> Resultat<PdfPiece> {
    if f.journal.as_deref().is_some_and(|j| !j.trim().is_empty()) {
        return pdf_journal(conn, f);
    }
    let c = etats::centralisateur(conn, f)?;
    let colonnes = vec![
        colonne(tr!(sens = "journal comptable"; "Journal"), Some(16.0), false),
        colonne(tr!("Intitulé"), None, false),
        colonne(tr!("Mois"), Some(30.0), false),
        colonne(tr!(sens = "écriture comptable"; "Écritures"), Some(20.0), true),
        colonne(tr!("Débit"), Some(30.0), true),
        colonne(tr!("Crédit"), Some(30.0), true),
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
                    tr!("Total {journal}", journal = l.journal),
                    String::new(),
                    du_journal.iter().map(|x| x.ecritures).sum::<i64>().to_string(),
                    montant(du_journal.iter().map(|x| x.debit).sum()),
                    montant(du_journal.iter().map(|x| x.credit).sum()),
                ],
            ));
        }
    }
    let pied = vec![String::new(), tr!("Total"), String::new(), c.ecritures.to_string(), montant(c.debit), montant(c.credit)];
    let t = tableau(colonnes, lignes, Some(pied));
    piece(conn, &tr!(sens = "journal comptable"; "Journal centralisateur"), f, t, vec![note_validees(f)], "journaux")
}

fn pdf_journal(conn: &mut Connection, f: &FiltreEtat) -> Resultat<PdfPiece> {
    let j = etats::journal(conn, f)?;
    let colonnes = vec![
        colonne(tr!("Date"), Some(19.0), false),
        colonne(tr!("Pièce"), Some(28.0), false),
        colonne(tr!("Compte"), Some(20.0), false),
        colonne(tr!("Tiers"), Some(22.0), false),
        colonne(tr!("Libellé"), None, false),
        colonne(tr!("Débit"), Some(28.0), true),
        colonne(tr!("Crédit"), Some(28.0), true),
    ];
    let lignes = j
        .lignes
        .iter()
        .map(|l| {
            (
                None,
                vec![
                    format::date(langue_interface(), &l.date),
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
    let pied = vec![String::new(), String::new(), String::new(), String::new(), tr!("Total"), montant(j.debit), montant(j.credit)];
    let t = tableau(colonnes, lignes, Some(pied));
    let titre = tr!(sens = "journal comptable"; "Journal {code} · {libelle}", code = j.journal, libelle = j.libelle);
    piece(conn, &titre, f, t, vec![note_validees(f)], "journal")
}

/// « 2026-11 » → « novembre 2026 » : un état comptable est imprimé dans la langue de l'interface.
fn mois_fr(mois: &str) -> String {
    crate::commun::format::mois(crate::i18n::langue_interface(), mois)
}

// ---------------------------------------------------------------------------
// État de rapprochement (étape 10E)
// ---------------------------------------------------------------------------

/// Montant signé, toujours écrit (zéro compris).
fn signe(centimes: i64) -> String {
    format::montant_nu(langue_interface(), centimes)
}

pub fn pdf_etat_rapprochement(conn: &mut Connection, banque_id: i64, au: Option<&str>) -> Resultat<PdfPiece> {
    let e = super::rapprochement::etat(conn, banque_id, au)?;
    let colonnes = vec![
        colonne(tr!("Date"), Some(20.0), false),
        colonne(tr!("Pièce"), Some(34.0), false),
        colonne(tr!("Libellé"), None, false),
        colonne(tr!("Montant"), Some(32.0), true),
    ];
    let vide = String::new;
    let mut lignes: Vec<(Option<&str>, Vec<String>)> = vec![
        (
            Some("titre"),
            vec![
                vide(),
                vide(),
                tr!("Solde de la banque au {date} d'après les relevés", date = format::date(langue_interface(), &e.au)),
                e.solde_releve.map(signe).unwrap_or_else(|| tr!(sens = "accord avec « solde »"; "inconnu")),
            ],
        ),
        (None, vec![vide(), vide(), tr!("Solde du compte {compte} au {date}", compte = e.compte, date = format::date(langue_interface(), &e.au)), signe(e.solde_comptable)]),
        (Some("titre"), vec![vide(), vide(), tr!("Écritures pas encore passées en banque (à retrancher)"), vide()]),
    ];
    for l in &e.ecritures {
        lignes.push((None, vec![format::date(langue_interface(), &l.date), l.piece_ref.clone(), l.libelle.clone(), signe(l.montant)]));
    }
    lignes.push((Some("total"), vec![vide(), vide(), tr!("Total"), signe(e.ecritures.iter().map(|l| l.montant).sum())]));
    lignes.push((Some("titre"), vec![vide(), vide(), tr!("Opérations du relevé pas encore comptabilisées (à ajouter)"), vide()]));
    for l in &e.releve {
        lignes.push((None, vec![format::date(langue_interface(), &l.date), l.reference.clone().unwrap_or_default(), l.libelle.clone(), signe(l.montant)]));
    }
    lignes.push((Some("total"), vec![vide(), vide(), tr!("Total"), signe(e.releve.iter().map(|l| l.montant).sum())]));
    lignes.push((Some("total"), vec![vide(), vide(), tr!("Solde rapproché"), signe(e.solde_rapproche)]));
    let pied = vec![vide(), vide(), tr!("Écart avec la banque"), e.ecart.map(signe).unwrap_or_else(|| "—".into())];
    let t = tableau(colonnes, lignes, Some(pied));
    let mut notes = vec![tr!("Montants positifs : entrées d'argent ; négatifs : sorties.")];
    if e.solde_releve.is_none() {
        notes.push(tr!("Les relevés de cette banque ne donnent pas de solde (fichier CSV) : l'écart ne se calcule pas."));
    }
    let jour = aujourd_hui();
    let em = emetteur::actuel(conn)?;
    let titre = tr!("État de rapprochement · {banque}", banque = e.banque);
    let d = json!({
        "rappel": tr!("État de rapprochement · {banque} au {date}", banque = e.banque, date = format::date(langue_interface(), &e.au)),
        "filigrane": Value::Null,
        "ligneLegale": ligne_legale(crate::i18n::langue_interface(), &em),
        "emetteur": emetteur_imprime(crate::i18n::langue_interface(), &em, None),
        "paysage": false,
        "titre": titre,
        "sousTitre": tr!("Au {date} · établi le {jour}", date = format::date(langue_interface(), &e.au), jour = format::date(langue_interface(), &jour)),
        "tableau": t,
        "notes": notes,
    });
    let (octets, avertissements) = rendre(conn, "etat", d, &format!("anvaya/rapprochement/{banque_id}/{}", e.au), &jour, crate::i18n::langue_interface())?;
    Ok(PdfPiece {
        octets,
        nom: fichiers::nom_propre(&format!("État de rapprochement {} - {}", e.banque, e.au)), // i18n-ignorer : nom de fichier (phase 4)
        fige: false,
        avertissements,
        annee: e.au.get(..4).unwrap_or("0000").to_string(),
    })
}
