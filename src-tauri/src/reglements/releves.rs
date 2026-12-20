//! Relevés et états imprimés (étape 6D) : relevé ou situation de compte d'un client (une lettre,
//! `modeles/lettre.typ`), balance âgée et liste des débiteurs (`modeles/etat.typ`, en paysage),
//! envoi du relevé par email avec le texte de Préférences › Relances. Les calculs sont dans
//! `etats.rs` ; ici, la mise en forme.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

use super::etats;
use super::impression::{adresse_client, colonne, langue_client, lieu_date, rendre, Tableau, Total};
use super::model::ModeReleve;
use crate::commun::audit::{self, ActionAudit};
use crate::commun::{format, textes};
use crate::email::envoi::{self as courriel, CanalEnvoi, Courriel, PreparationEnvoi, SaisieEnvoi};
use crate::email::modeles::resoudre_avec;
use crate::email::parametres as reglages_email;
use crate::error::{AppError, Resultat};
use crate::i18n::{langue_interface, Langue};
use crate::impression::donnees::{emetteur_imprime, iban_lisible, ligne_legale};
use crate::impression::emetteur::{self, EmetteurFige};
use crate::impression::fichiers::{self, empreinte};
use crate::impression::libelles::{langue_typst, libelles};
use crate::impression::pieces::{self, PdfPiece, TypePiece};
use crate::relances::lettres::{formule_lettre, signature_email};
use crate::relances::parametres::VARIABLES_RELEVE;
use crate::relances::propositions::{email_client, plus_jours};
use crate::reglements::model::NatureEcheance;
use crate::ventes::repo::aujourd_hui;
use crate::tr;

fn annee(date: &str) -> String {
    date.get(0..4).unwrap_or("0000").to_string()
}

/// Montant d'un état interne (balance âgée, débiteurs), dans la langue de l'interface.
fn euros(centimes: i64) -> String {
    format::euros_imprime(langue_interface(), centimes)
}

/// Montant, ou rien s'il est nul (colonnes clairsemées) : états internes.
fn ou_vide(montant: i64) -> String {
    if montant == 0 { String::new() } else { euros(montant) }
}

/// « Au 13/12/2026, le solde de votre compte est de … en notre faveur. »
fn phrase_solde(langue: Langue, solde: i64, au: &str) -> String {
    let date = format::date(langue, au);
    match solde.cmp(&0) {
        Ordering::Greater => tr!(langue; "Au {date}, le solde de votre compte est de {montant} en notre faveur.", date = date, montant = format::euros_imprime(langue, solde)),
        Ordering::Less => tr!(langue; "Au {date}, le solde de votre compte est de {montant} en votre faveur.", date = date, montant = format::euros_imprime(langue, -solde)),
        Ordering::Equal => tr!(langue; "Au {date}, votre compte est soldé.", date = date),
    }
}

/// Fin du relevé : IBAN pour régler s'il reste dû, contact.
fn fin_de_lettre(conn: &Connection, e: &EmetteurFige, solde: i64, langue: Langue) -> Resultat<Vec<String>> {
    let mut fin = Vec::new();
    if solde > 0
        && let Some(iban) = crate::parametres::banques::par_defaut(conn)?.and_then(|b| b.iban)
    {
        fin.push(tr!(langue; "Pour un règlement par virement : IBAN {iban}, en rappelant votre code client.", iban = iban_lisible(&iban)));
    }
    fin.push(match e.societe.telephone.clone().filter(|t| !t.trim().is_empty()) {
        Some(t) => tr!(langue; "Pour toute question sur ce relevé, n'hésitez pas à nous contacter au {telephone}.", telephone = t.trim()),
        None => tr!(langue; "Pour toute question sur ce relevé, n'hésitez pas à nous contacter."),
    });
    Ok(fin)
}

/// Nom du PDF d'un relevé, dans la langue du client.
fn nom_releve(langue: Langue, mode: ModeReleve, client: &str, au: &str) -> String {
    let nom = match mode {
        ModeReleve::Releve => tr!(langue, sens = "nom du fichier d'un relevé"; "Relevé de compte - {client} - {date}", client = client, date = au),
        ModeReleve::Situation => tr!(langue, sens = "nom du fichier d'un relevé"; "Situation de compte - {client} - {date}", client = client, date = au),
    };
    fichiers::nom_propre(&nom)
}

/// Pièce d'une échéance dans la situation de compte : une phrase par nature et litige.
fn piece_echeance(langue: Langue, numero: &str, nature: Option<NatureEcheance>, litige: bool) -> String {
    match (nature == Some(NatureEcheance::Retenue), litige) {
        (false, false) => tr!(langue; "Facture {numero}", numero = numero),
        (false, true) => tr!(langue; "Facture {numero} (en litige)", numero = numero),
        (true, false) => tr!(langue; "Facture {numero} (retenue de garantie)", numero = numero),
        (true, true) => tr!(langue; "Facture {numero} (retenue de garantie) (en litige)", numero = numero),
    }
}

/// Relevé de compte (mouvements du `du` au `au`) ou situation de compte (éléments ouverts au
/// `au`) d'un client, en lettre datée d'aujourd'hui, dans la langue du client.
pub fn pdf_releve(conn: &Connection, client_id: i64, mode: ModeReleve, du: &str, au: &str) -> Resultat<PdfPiece> {
    let jour = aujourd_hui();
    let langue = langue_client(conn, client_id)?;
    let (donnees, nom) = donnees_releve(conn, client_id, mode, du, au, &jour, langue)?;
    let (octets, avertissements) = rendre(conn, "lettre", donnees, &format!("anvaya/releve/{client_id}/{au}"), &jour, langue)?;
    Ok(PdfPiece { octets, nom, fige: false, avertissements, annee: annee(au) })
}

/// Données d'un relevé ou d'une situation de compte (`modeles/lettre.typ`) dans `langue`, datés
/// du `jour`, et le nom de son PDF.
pub(crate) fn donnees_releve(conn: &Connection, client_id: i64, mode: ModeReleve, du: &str, au: &str, jour: &str, langue: Langue) -> Resultat<(Value, String)> {
    let e = emetteur::actuel(conn)?;
    let euros = |centimes: i64| format::euros_imprime(langue, centimes);
    let ou_vide = |centimes: i64| if centimes == 0 { String::new() } else { euros(centimes) };
    let date = |iso: &str| format::date(langue, iso);
    let retard = |jours: i64| tr!(langue; "{jours} j", jours = jours);
    let (client_code, client_nom, objet, mut corps, tableau, mut conclusion, solde) = match mode {
        ModeReleve::Releve => {
            let r = etats::releve_dans(conn, client_id, du, au, langue)?;
            let veille = plus_jours(du, -1);
            let mut lignes = vec![vec![
                String::new(),
                String::new(),
                tr!(langue, sens = "solde comptable"; "Solde au {date}", date = date(&veille)),
                String::new(),
                String::new(),
                String::new(),
                euros(r.solde_initial),
            ]];
            lignes.extend(r.mouvements.iter().map(|m| {
                vec![
                    date(&m.date),
                    m.numero.clone().unwrap_or_default(),
                    m.libelle.clone(),
                    m.echeance.as_deref().map(date).unwrap_or_default(),
                    ou_vide(m.debit),
                    ou_vide(m.credit),
                    euros(m.solde),
                ]
            }));
            let tableau = Tableau {
                colonnes: vec![
                    colonne(tr!(langue, sens = "colonne d'un relevé de compte"; "Date"), Some(20.0), false),
                    colonne(tr!(langue, sens = "colonne d'un relevé de compte"; "Pièce"), Some(26.0), false),
                    colonne(tr!(langue, sens = "colonne d'un relevé de compte"; "Libellé"), None, false),
                    colonne(tr!(langue, sens = "échéance (date)"; "Échéance"), Some(20.0), false),
                    colonne(tr!(langue, sens = "colonne d'un relevé de compte"; "Débit"), Some(22.0), true),
                    colonne(tr!(langue, sens = "colonne d'un relevé de compte"; "Crédit"), Some(22.0), true),
                    colonne(tr!(langue, sens = "solde comptable"; "Solde"), Some(23.0), true),
                ],
                lignes,
                totaux: vec![
                    Total { libelle: tr!(langue; "Total des débits"), montant: euros(r.total_debit), fort: false },
                    Total { libelle: tr!(langue; "Total des crédits"), montant: euros(r.total_credit), fort: false },
                    Total { libelle: tr!(langue, sens = "solde comptable"; "Solde au {date}", date = date(au)), montant: euros(r.solde_final), fort: true },
                ],
                pied: None,
            };
            let corps = vec![tr!(langue; "Voici le relevé de votre compte du {du} au {au}.", du = date(du), au = date(au))];
            let objet = tr!(langue; "Relevé de compte du {du} au {au}", du = date(du), au = date(au));
            (r.client_code, r.client_nom, objet, corps, Some(tableau), vec![phrase_solde(langue, r.solde_final, au)], r.solde_final)
        }
        ModeReleve::Situation => {
            let s = etats::situation(conn, client_id, au)?;
            let lignes: Vec<Vec<String>> = s
                .elements
                .iter()
                .map(|el| {
                    let numero = el.numero.clone().unwrap_or_default();
                    let piece = match el.type_element {
                        "echeance" => piece_echeance(langue, &numero, el.nature, el.litige),
                        "avoir" => tr!(langue, sens = "avoir (document)"; "Avoir {numero}", numero = numero),
                        _ => tr!(langue, sens = "règlement client"; "Règlement {numero} non affecté", numero = numero),
                    };
                    vec![
                        piece,
                        date(&el.date),
                        el.date_echeance.as_deref().map(date).unwrap_or_default(),
                        euros(el.montant),
                        euros(el.reste),
                        if el.jours_retard > 0 { retard(el.jours_retard) } else { String::new() },
                    ]
                })
                .collect();
            let mut totaux = Vec::new();
            if s.echu > 0 {
                totaux.push(Total { libelle: tr!(langue, sens = "total d'une situation de compte, montant échu"; "Échu"), montant: euros(s.echu), fort: false });
            }
            if s.a_echoir > 0 {
                totaux.push(Total { libelle: tr!(langue, sens = "total d'une situation de compte, montant à échoir"; "À échoir"), montant: euros(s.a_echoir), fort: false });
            }
            if s.credits > 0 {
                totaux.push(Total { libelle: tr!(langue; "Crédits à déduire"), montant: euros(-s.credits), fort: false });
            }
            totaux.push(Total { libelle: tr!(langue, sens = "solde comptable"; "Solde"), montant: euros(s.solde), fort: true });
            let vide = s.elements.is_empty();
            let corps = vec![if vide {
                tr!(langue; "Au {date}, votre compte ne présente aucune facture restant à régler.", date = date(au))
            } else {
                tr!(
                    langue;
                    "Voici la situation de votre compte au {date} : les factures restant à régler et, s'il y en a, les sommes à votre crédit.",
                    date = date(au)
                )
            }];
            let mut conclusion = Vec::new();
            if !vide {
                conclusion.push(phrase_solde(langue, s.solde, au));
            }
            if s.echu > 0 {
                conclusion.push(tr!(langue; "Nous vous remercions de bien vouloir régler les sommes échues ({montant}).", montant = euros(s.echu)));
            }
            let tableau = (!vide).then(|| Tableau {
                colonnes: vec![
                    colonne(tr!(langue, sens = "colonne d'un relevé de compte"; "Pièce"), None, false),
                    colonne(tr!(langue, sens = "colonne d'un relevé de compte"; "Date"), Some(20.0), false),
                    colonne(tr!(langue, sens = "échéance (date)"; "Échéance"), Some(20.0), false),
                    colonne(tr!(langue, sens = "colonne d'un relevé de compte"; "Montant"), Some(24.0), true),
                    colonne(tr!(langue, sens = "colonne d'un relevé de compte"; "Reste dû"), Some(24.0), true),
                    colonne(tr!(langue, sens = "colonne d'un relevé de compte"; "Retard"), Some(15.0), true),
                ],
                lignes,
                totaux,
                pied: None,
            });
            (s.client_code, s.client_nom, tr!(langue; "Situation de compte au {date}", date = date(au)), corps, tableau, conclusion, s.solde)
        }
    };
    corps.insert(0, formule_lettre(conn, client_id, langue)?);
    conclusion.extend(fin_de_lettre(conn, &e, solde, langue)?);
    let imprime = emetteur_imprime(langue, &e, None);
    let donnees = json!({
        "langue": langue_typst(langue),
        "libelles": libelles(langue),
        "rappel": objet,
        "filigrane": Value::Null,
        "ligneLegale": ligne_legale(langue, &e),
        "signature": [imprime.nom.clone()],
        "emetteur": imprime,
        "destinataire": { "nom": client_nom, "lignes": adresse_client(conn, client_id, &client_nom)? },
        "lieuDate": lieu_date(&e, jour, langue),
        "reference": tr!(langue; "Votre code client : {code}", code = client_code),
        "objet": objet,
        "corps": corps,
        "tableau": tableau,
        "conclusion": conclusion,
    });
    Ok((donnees, nom_releve(langue, mode, &client_nom, au)))
}

/// Le dernier relevé envoyé à un client (archivé à l'envoi).
pub fn dernier_envoye(conn: &Connection, client_id: i64) -> Resultat<PdfPiece> {
    let (octets, nom, cree_le) =
        pieces::dernier(conn, TypePiece::Releve, client_id)?.ok_or_else(|| AppError::validation("id", tr!("Aucun relevé n'a été envoyé à ce client.")))?;
    Ok(PdfPiece { octets, nom, fige: true, avertissements: Vec::new(), annee: annee(&cree_le) })
}

/// Données d'un état (`modeles/etat.typ`) en paysage ; `rappel` : le titre et sa date, en une phrase.
fn donnees_etat(e: &EmetteurFige, titre: &str, rappel: String, au: &str, jour: &str, tableau: Tableau, notes: Vec<String>) -> Value {
    let sous_titre = if au == jour {
        tr!("Au {date}", date = format::date(langue_interface(), au))
    } else {
        tr!("Au {date} · établi le {jour}", date = format::date(langue_interface(), au), jour = format::date(langue_interface(), jour))
    };
    let langue = langue_interface();
    json!({
        "langue": langue_typst(langue),
        "libelles": libelles(langue),
        "rappel": rappel,
        "filigrane": Value::Null,
        "ligneLegale": ligne_legale(langue, e),
        "emetteur": emetteur_imprime(langue, e, None),
        "paysage": true,
        "titre": titre,
        "sousTitre": sous_titre,
        "tableau": tableau,
        "notes": notes,
    })
}

/// Note des états reconstitués à une date passée ou à venir.
fn note_date(au: &str, jour: &str) -> Option<String> {
    (au != jour).then(|| {
        tr!(
            "Situation au {date} : factures, avoirs et règlements datés de ce jour ou d'avant, affectations et rejets connus à cette date.",
            date = format::date(langue_interface(), au)
        )
    })
}

/// Balance âgée des clients à la date `au`.
pub fn pdf_balance_agee(conn: &Connection, au: &str) -> Resultat<PdfPiece> {
    let jour = aujourd_hui();
    let b = etats::balance_agee(conn, au)?;
    let e = emetteur::actuel(conn)?;
    let t = &b.total;
    let tableau = Tableau {
        colonnes: vec![
            colonne(tr!("Code"), Some(22.0), false),
            colonne(tr!("Client"), None, false),
            colonne(tr!("Non échu"), Some(24.0), true),
            colonne(tr!("1 à 30 j"), Some(24.0), true),
            colonne(tr!("31 à 60 j"), Some(24.0), true),
            colonne(tr!("61 à 90 j"), Some(24.0), true),
            colonne(tr!("Plus de 90 j"), Some(24.0), true),
            colonne(tr!("Total dû"), Some(26.0), true),
            colonne(tr!("Crédits"), Some(24.0), true),
            colonne(tr!(sens = "solde comptable"; "Solde"), Some(26.0), true),
        ],
        lignes: b
            .lignes
            .iter()
            .map(|l| {
                vec![
                    l.client_code.clone(),
                    l.client_nom.clone(),
                    ou_vide(l.non_echu),
                    ou_vide(l.de1a30),
                    ou_vide(l.de31a60),
                    ou_vide(l.de61a90),
                    ou_vide(l.plus90),
                    euros(l.du),
                    ou_vide(l.credits),
                    euros(l.solde),
                ]
            })
            .collect(),
        totaux: Vec::new(),
        pied: Some(vec![
            String::new(),
            if b.lignes.len() > 1 {
                tr!("Total ({nombre} clients)", nombre = b.lignes.len())
            } else {
                tr!("Total ({nombre} client)", nombre = b.lignes.len())
            },
            euros(t.non_echu),
            euros(t.de1a30),
            euros(t.de31a60),
            euros(t.de61a90),
            euros(t.plus90),
            euros(t.du),
            euros(t.credits),
            euros(t.solde),
        ]),
    };
    let mut notes = vec![
        tr!("Reste dû par ancienneté du retard, compté à partir de l'échéance (reportée s'il y a lieu). Retenues de garantie comprises."),
        tr!("Crédits : avoirs non imputés et règlements non affectés. Solde : total dû moins crédits."),
    ];
    notes.extend(note_date(au, &jour));
    let rappel = tr!("Balance âgée des clients au {date}", date = format::date(langue_interface(), au));
    let donnees = donnees_etat(&e, &tr!("Balance âgée des clients"), rappel, au, &jour, tableau, notes);
    let (octets, avertissements) = rendre(conn, "etat", donnees, &format!("anvaya/balance-agee/{au}"), &jour, langue_interface())?;
    // i18n-ignorer : nom de fichier (phase 4)
    let nom = fichiers::nom_propre(&format!("Balance âgée des clients - {au}"));
    Ok(PdfPiece { octets, nom, fige: false, avertissements, annee: annee(au) })
}

/// Liste des débiteurs à la date `au`.
pub fn pdf_debiteurs(conn: &Connection, au: &str) -> Resultat<PdfPiece> {
    let jour = aujourd_hui();
    let liste = etats::debiteurs(conn, au)?;
    let e = emetteur::actuel(conn)?;
    let jours = |j: Option<i64>| j.map(|j| tr!("{jours} j", jours = j)).unwrap_or_default();
    let tableau = Tableau {
        colonnes: vec![
            colonne(tr!("Client"), None, false),
            colonne(tr!("Téléphone"), Some(27.0), false),
            colonne(tr!("Dû"), Some(23.0), true),
            colonne(tr!("Échu"), Some(23.0), true),
            colonne(tr!("Factures"), Some(15.0), true),
            colonne(tr!("Plus ancienne échéance"), Some(22.0), false),
            colonne(tr!("Retard max."), Some(16.0), true),
            colonne(tr!("Délai moyen"), Some(16.0), true),
            colonne(tr!(sens = "règlement client"; "Dernier règlement"), Some(21.0), false),
            colonne(tr!("Dernière relance"), Some(27.0), false),
        ],
        lignes: liste
            .iter()
            .map(|d| {
                let (nom, code) = (&d.client_nom, &d.client_code);
                let client = match (d.litige, d.relances_suspendues) {
                    (false, false) => format!("{nom} ({code})"),
                    (true, false) => tr!("{client} ({code}) · litige", client = nom, code = code),
                    (false, true) => tr!("{client} ({code}) · relances suspendues", client = nom, code = code),
                    (true, true) => tr!("{client} ({code}) · litige · relances suspendues", client = nom, code = code),
                };
                vec![
                    client,
                    d.telephone.clone().unwrap_or_default(),
                    euros(d.du),
                    ou_vide(d.echu),
                    d.nombre_factures.to_string(),
                    d.plus_ancienne_echeance.as_deref().map(|d| format::date(langue_interface(), d)).unwrap_or_default(),
                    if d.retard_max > 0 { tr!("{jours} j", jours = d.retard_max) } else { String::new() },
                    jours(d.delai_moyen),
                    d.dernier_reglement.as_deref().map(|d| format::date(langue_interface(), d)).unwrap_or_default(),
                    match (&d.derniere_relance_niveau, &d.derniere_relance_date) {
                        (Some(n), Some(date)) => tr!("Niveau {niveau}, {date}", niveau = n, date = format::date(langue_interface(), date)),
                        _ => String::new(),
                    },
                ]
            })
            .collect(),
        totaux: Vec::new(),
        pied: Some(vec![
            if liste.len() > 1 {
                tr!("Total ({nombre} débiteurs)", nombre = liste.len())
            } else {
                tr!("Total ({nombre} débiteur)", nombre = liste.len())
            },
            String::new(),
            euros(liste.iter().map(|d| d.du).sum()),
            euros(liste.iter().map(|d| d.echu).sum()),
            liste.iter().map(|d| d.nombre_factures).sum::<i64>().to_string(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
        ]),
    };
    let mut notes = vec![
        tr!("Le plus échu d'abord. Délai moyen : jours entre la facture et son règlement, sur les 12 derniers mois, pondérés par les montants."),
    ];
    notes.extend(note_date(au, &jour));
    let rappel = tr!("Débiteurs au {date}", date = format::date(langue_interface(), au));
    let donnees = donnees_etat(&e, &tr!("Débiteurs"), rappel, au, &jour, tableau, notes);
    let (octets, avertissements) = rendre(conn, "etat", donnees, &format!("anvaya/debiteurs/{au}"), &jour, langue_interface())?;
    // i18n-ignorer : nom de fichier (phase 4)
    let nom = fichiers::nom_propre(&format!("Débiteurs - {au}"));
    Ok(PdfPiece { octets, nom, fige: false, avertissements, annee: annee(au) })
}

// ---------------------------------------------------------------------------
// Envoi par email
// ---------------------------------------------------------------------------

/// Objet et texte de l'email d'un relevé (Préférences › Relances), variables remplacées dans
/// `langue`, celle du client. Les textes sont pris dans leur traduction, sinon en français.
fn textes_email(conn: &Connection, client_id: i64, client_nom: &str, solde: i64, au: &str, langue: Langue) -> Resultat<(String, String)> {
    let p = crate::relances::parametres::lire(conn)?;
    let e = emetteur::actuel(conn)?;
    let contact: Option<i64> =
        conn.query_row("SELECT id FROM contacts WHERE client_id = ?1 AND principal = 1", [client_id], |r| r.get(0)).optional()?;
    let mut v: HashMap<&'static str, String> = HashMap::new();
    v.insert("formule", courriel::formule_client(conn, client_id, contact, langue)?);
    v.insert("client", client_nom.to_string());
    v.insert("entreprise", e.societe.nom_commercial.clone().unwrap_or_else(|| e.nom_legal.clone()));
    v.insert("solde", format::euros(langue, solde));
    v.insert("date", format::date(langue, au));
    v.insert("signature", signature_email(conn, &e, langue)?);
    let objet = textes::traduit(conn, "parametres_relances", 1, "objet_releve", langue, &p.objet_releve);
    let corps = textes::traduit(conn, "parametres_relances", 1, "corps_releve", langue, &p.corps_releve);
    Ok((resoudre_avec(&objet, &v, VARIABLES_RELEVE).trim().to_string(), resoudre_avec(&corps, &v, VARIABLES_RELEVE)))
}

/// Nom et solde du client à la date `au` (le solde est le même en relevé et en situation).
fn nom_et_solde(conn: &Connection, client_id: i64, au: &str) -> Resultat<(String, i64)> {
    let s = etats::situation(conn, client_id, au)?;
    Ok((s.client_nom, s.solde))
}

/// La boîte d'envoi d'un relevé : destinataire (contact principal ou email du client), texte
/// des réglages, PDF joint.
pub fn preparer_envoi(conn: &Connection, chemin_base: &Path, client_id: i64, mode: ModeReleve, au: &str) -> Resultat<PreparationEnvoi> {
    let p = reglages_email::lire(conn, chemin_base)?;
    let (client_nom, solde) = nom_et_solde(conn, client_id, au)?;
    let langue = langue_client(conn, client_id)?;
    let (objet, corps) = textes_email(conn, client_id, &client_nom, solde, au, langue)?;
    Ok(PreparationEnvoi {
        a: email_client(conn, client_id)?.unwrap_or_default(),
        cc: String::new(),
        suggestions: courriel::suggestions(conn, client_id, &client_nom)?,
        modeles: Vec::new(),
        modele_id: None,
        objet,
        corps,
        piece_jointe: courriel::nom_ascii(&nom_releve(langue, mode, &client_nom, au)),
        fige: false,
        configure: p.configure,
        expediteur: p.expediteur_email.clone(),
        copie_a_moi: p.copie_a_moi,
    })
}

/// Email d'un relevé prêt à partir, et ce qu'il faut en garder.
pub struct PretReleve {
    pub canal: CanalEnvoi,
    pub client_id: i64,
    libelle: String,
    destinataires: Value,
    objet: String,
    corps: String,
    piece: String,
    octets: Vec<u8>,
    message_id: String,
}

/// Construit l'email d'un relevé (sans l'envoyer).
pub fn preparer_message(
    conn: &Connection,
    chemin_base: &Path,
    client_id: i64,
    mode: ModeReleve,
    du: &str,
    au: &str,
    saisie: &SaisieEnvoi,
) -> Resultat<PretReleve> {
    let p = reglages_email::lire(conn, chemin_base)?;
    if !p.configure {
        return Err(AppError::validation("email", tr!("L'envoi d'emails n'est pas réglé : Préférences › Email.")));
    }
    let a = courriel::adresses(&saisie.a, "a")?;
    if a.is_empty() {
        return Err(AppError::validation("a", tr!("Indiquez au moins un destinataire.")));
    }
    let cc = courriel::adresses(&saisie.cc, "cc")?;
    let objet = saisie.objet.trim().to_string();
    if objet.is_empty() {
        return Err(AppError::validation("objet", tr!("L'objet est obligatoire.")));
    }
    let corps = saisie.corps.trim_end().to_string();
    let pdf = pdf_releve(conn, client_id, mode, du, au)?;
    let e = emetteur::actuel(conn)?;
    let de = courriel::expediteur(&p, &e)?;
    let message_id = courriel::identifiant_message(client_id, &de);
    let piece = courriel::nom_ascii(&pdf.nom);
    let pieces_jointes = vec![(piece.clone(), pdf.octets.clone())];
    let (canal, destinataires) =
        courriel::construire_canal(conn, chemin_base, &p, &de, &Courriel { a: &a, cc: &cc, objet: &objet, corps: &corps, pieces: &pieces_jointes }, &message_id)?;
    // Libellé du journal des e-mails, à l'écran : langue de l'interface.
    let libelle = match mode {
        ModeReleve::Releve => tr!("Relevé du {du} au {au}", du = format::date(langue_interface(), du), au = format::date(langue_interface(), au)),
        ModeReleve::Situation => tr!("Situation au {date}", date = format::date(langue_interface(), au)),
    };
    Ok(PretReleve { canal, client_id, libelle, destinataires, objet, corps, piece: pdf.nom, octets: pdf.octets, message_id })
}

/// Inscrit l'envoi d'un relevé au journal des emails ; envoyé, le PDF est archivé (rattaché au
/// client) et l'envoi tracé.
pub fn journaliser(conn: &mut Connection, pret: &PretReleve, erreur: Option<&str>) -> Resultat<()> {
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO envois_email (document_id, document_type, document_numero, destinataires, objet, corps, piece_jointe,
                                   fichier_sha256, statut, erreur, message_id)
         VALUES (?1, 'releve', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            pret.client_id,
            pret.libelle,
            pret.destinataires.to_string(),
            pret.objet,
            pret.corps,
            courriel::nom_ascii(&pret.piece),
            empreinte(&pret.octets),
            if erreur.is_none() { "envoye" } else { "echec" },
            erreur,
            pret.message_id,
        ],
    )?;
    let envoi = tx.last_insert_rowid();
    if erreur.is_none() {
        let f = pieces::stocker(&tx, TypePiece::Releve, pret.client_id, &pret.piece, &pret.octets)?;
        audit::tracer(
            &tx,
            "client",
            pret.client_id,
            ActionAudit::Validation,
            Some(&json!({ "action": "envoyer_releve", "releve": pret.libelle, "a": pret.destinataires["a"], "version": f.version, "envoi": envoi })),
        )?;
    }
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests_langue {
    use super::*;
    use crate::db::ouvrir_en_memoire;
    use crate::reglements::impression::pseudo::{donnees_lettre, texte_lettre, verifier};
    use crate::reglements::model::{SaisieAffectation, SaisieReglement};
    use crate::ventes::model::SaisieLigne;
    use crate::ventes::tests::{entreprise, facture, societe_complete, taux};

    #[test]
    fn releve_et_situation_dans_la_langue_du_client() {
        let mut conn = ouvrir_en_memoire();
        societe_complete(&conn);
        let hotel = entreprise(&mut conn, "Hôtel du Lac", None);
        let t20 = taux(&conn, 2000);
        let jour = aujourd_hui();
        let il_y_a = |n: i64| plus_jours(&jour, -n);
        let f = crate::ventes::repo::creer(&mut conn, facture(hotel, vec![SaisieLigne::libre("Travaux", 1_000, 1_000_00 * 100, t20)])).unwrap();
        let f = crate::ventes::emission::emettre(&mut conn, f.id, Some(il_y_a(40))).unwrap();
        let echeance = f.paiement.as_ref().unwrap().echeances[0].id;
        let r = crate::reglements::repo::creer(
            &mut conn,
            SaisieReglement {
                client_id: Some(hotel),
                date: il_y_a(20),
                moyen: "cheque".into(),
                montant: 400_00,
                reference: Some("1234567".into()),
                banque_emettrice: Some("LCL".into()),
                affectations: vec![SaisieAffectation { echeance_id: echeance, montant: 400_00 }],
                ..Default::default()
            },
        )
        .unwrap();
        let numeros = [f.numero.clone().unwrap(), r.resume.numero.clone()];

        // Le français ne change pas.
        let (fr, nom) = donnees_releve(&conn, hotel, ModeReleve::Releve, &il_y_a(60), &jour, &jour, Langue::Fr).unwrap();
        assert!(nom.starts_with("Relevé de compte - Hôtel du Lac - "), "{nom}");
        assert_eq!(fr["tableau"]["lignes"][2][2], "Règlement par chèque n°\u{a0}1234567 (LCL)");
        assert_eq!(fr["conclusion"][0], format!("Au {}, le solde de votre compte est de 800,00\u{a0}€ en notre faveur.", format::date(Langue::Fr, &jour)));

        // Pseudo-langue : relevé de compte, puis situation de compte.
        let (d, nom) = donnees_releve(&conn, hotel, ModeReleve::Releve, &il_y_a(60), &jour, &jour, Langue::Pseudo).unwrap();
        assert!(nom.starts_with("⟦Relevé de compte - Hôtel du Lac"), "{nom}");
        let mut donnees = donnees_lettre(&d);
        donnees.extend(numeros.iter().cloned());
        verifier(
            &texte_lettre(&d),
            &[
                "Madame, Monsieur,", "Voici le relevé de votre compte", "Relevé de compte du", "Votre code client :", "Date", "Pièce", "Libellé",
                "Échéance", "Débit", "Crédit", "Solde", "Solde au", "Facture", "Règlement par chèque n°", "Total des débits", "Total des crédits",
                "Au ", "Pour toute question sur ce relevé", "Objet :", "Lyon, le",
            ],
            &donnees,
        );
        let (d, nom) = donnees_releve(&conn, hotel, ModeReleve::Situation, &jour, &jour, &jour, Langue::Pseudo).unwrap();
        assert!(nom.starts_with("⟦Situation de compte - Hôtel du Lac"), "{nom}");
        let mut donnees = donnees_lettre(&d);
        donnees.extend(numeros.iter().cloned());
        verifier(
            &texte_lettre(&d),
            &["Voici la situation de votre compte", "Situation de compte au", "Pièce", "Montant", "Reste dû", "Retard", "Facture", "40 j", "Échu", "Solde", "Nous vous remercions de bien vouloir régler"],
            &donnees,
        );

        // E-mail du relevé : les variables (formule, solde, date) dans la langue du client, comme
        // les textes de Préférences › Relances (sans traduction : le français encadré).
        let (objet, corps) = textes_email(&conn, hotel, "Hôtel du Lac", 800_00, &jour, Langue::Pseudo).unwrap();
        assert!(corps.contains("⟦Madame, Monsieur,"), "{corps}");
        assert!(objet.starts_with('⟦') && corps.starts_with('⟦'), "{objet}\n{corps}");
    }
}
