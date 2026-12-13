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
use super::impression::{adresse_client, colonne, lieu_date, rendre, Tableau, Total};
use super::model::ModeReleve;
use crate::commun::audit::{self, ActionAudit};
use crate::email::envoi::{self as courriel, CanalEnvoi, Courriel, PreparationEnvoi, SaisieEnvoi};
use crate::email::modeles::resoudre_avec;
use crate::email::parametres as reglages_email;
use crate::error::{AppError, Resultat};
use crate::impression::donnees::{emetteur_imprime, euros, iban_lisible, ligne_legale};
use crate::impression::emetteur::{self, EmetteurFige};
use crate::impression::fichiers::{self, empreinte};
use crate::impression::pieces::{self, PdfPiece, TypePiece};
use crate::relances::lettres::{formule_lettre, signature_email};
use crate::relances::parametres::VARIABLES_RELEVE;
use crate::relances::propositions::{email_client, libelle_nature, plus_jours};
use crate::ventes::mentions::{date_fr, euros_fr};
use crate::ventes::repo::aujourd_hui;

fn annee(date: &str) -> String {
    date.get(0..4).unwrap_or("0000").to_string()
}

/// Montant, ou rien s'il est nul (colonnes clairsemées).
fn ou_vide(montant: i64) -> String {
    if montant == 0 { String::new() } else { euros(montant) }
}

/// « Au 13/12/2026, le solde de votre compte est de … en notre faveur. »
fn phrase_solde(solde: i64, au: &str) -> String {
    match solde.cmp(&0) {
        Ordering::Greater => format!("Au {}, le solde de votre compte est de {} en notre faveur.", date_fr(au), euros(solde)),
        Ordering::Less => format!("Au {}, le solde de votre compte est de {} en votre faveur.", date_fr(au), euros(-solde)),
        Ordering::Equal => format!("Au {}, votre compte est soldé.", date_fr(au)),
    }
}

/// Fin du relevé : IBAN pour régler s'il reste dû, contact.
fn fin_de_lettre(conn: &Connection, e: &EmetteurFige, solde: i64) -> Resultat<Vec<String>> {
    let mut fin = Vec::new();
    if solde > 0
        && let Some(iban) = crate::parametres::banques::par_defaut(conn)?.and_then(|b| b.iban)
    {
        fin.push(format!("Pour un règlement par virement : IBAN {}, en rappelant votre code client.", iban_lisible(&iban)));
    }
    fin.push(match e.societe.telephone.clone().filter(|t| !t.trim().is_empty()) {
        Some(t) => format!("Pour toute question sur ce relevé, n'hésitez pas à nous contacter au {}.", t.trim()),
        None => "Pour toute question sur ce relevé, n'hésitez pas à nous contacter.".into(),
    });
    Ok(fin)
}

/// Nom du PDF d'un relevé.
fn nom_releve(mode: ModeReleve, client: &str, au: &str) -> String {
    let titre = match mode {
        ModeReleve::Releve => "Relevé de compte",
        ModeReleve::Situation => "Situation de compte",
    };
    fichiers::nom_propre(&format!("{titre} - {client} - {au}"))
}

/// Relevé de compte (mouvements du `du` au `au`) ou situation de compte (éléments ouverts au
/// `au`) d'un client, en lettre datée d'aujourd'hui.
pub fn pdf_releve(conn: &Connection, client_id: i64, mode: ModeReleve, du: &str, au: &str) -> Resultat<PdfPiece> {
    let jour = aujourd_hui();
    let e = emetteur::actuel(conn)?;
    let (client_code, client_nom, objet, mut corps, tableau, mut conclusion, solde) = match mode {
        ModeReleve::Releve => {
            let r = etats::releve(conn, client_id, du, au)?;
            let veille = plus_jours(du, -1);
            let mut lignes = vec![vec![
                String::new(),
                String::new(),
                format!("Solde au {}", date_fr(&veille)),
                String::new(),
                String::new(),
                String::new(),
                euros(r.solde_initial),
            ]];
            lignes.extend(r.mouvements.iter().map(|m| {
                vec![
                    date_fr(&m.date),
                    m.numero.clone().unwrap_or_default(),
                    m.libelle.clone(),
                    m.echeance.as_deref().map(date_fr).unwrap_or_default(),
                    ou_vide(m.debit),
                    ou_vide(m.credit),
                    euros(m.solde),
                ]
            }));
            let tableau = Tableau {
                colonnes: vec![
                    colonne("Date", Some(20.0), false),
                    colonne("Pièce", Some(26.0), false),
                    colonne("Libellé", None, false),
                    colonne("Échéance", Some(20.0), false),
                    colonne("Débit", Some(22.0), true),
                    colonne("Crédit", Some(22.0), true),
                    colonne("Solde", Some(23.0), true),
                ],
                lignes,
                totaux: vec![
                    Total { libelle: "Total des débits".into(), montant: euros(r.total_debit), fort: false },
                    Total { libelle: "Total des crédits".into(), montant: euros(r.total_credit), fort: false },
                    Total { libelle: format!("Solde au {}", date_fr(au)), montant: euros(r.solde_final), fort: true },
                ],
                pied: None,
            };
            let corps = vec![format!("Voici le relevé de votre compte du {} au {}.", date_fr(du), date_fr(au))];
            let objet = format!("Relevé de compte du {} au {}", date_fr(du), date_fr(au));
            (r.client_code, r.client_nom, objet, corps, Some(tableau), vec![phrase_solde(r.solde_final, au)], r.solde_final)
        }
        ModeReleve::Situation => {
            let s = etats::situation(conn, client_id, au)?;
            let lignes: Vec<Vec<String>> = s
                .elements
                .iter()
                .map(|el| {
                    let numero = el.numero.clone().unwrap_or_default();
                    let piece = match el.type_element {
                        "echeance" => format!(
                            "Facture {numero}{}{}",
                            el.nature.map(libelle_nature).unwrap_or_default(),
                            if el.litige { " (en litige)" } else { "" }
                        ),
                        "avoir" => format!("Avoir {numero}"),
                        _ => format!("Règlement {numero} non affecté"),
                    };
                    vec![
                        piece,
                        date_fr(&el.date),
                        el.date_echeance.as_deref().map(date_fr).unwrap_or_default(),
                        euros(el.montant),
                        euros(el.reste),
                        if el.jours_retard > 0 { format!("{} j", el.jours_retard) } else { String::new() },
                    ]
                })
                .collect();
            let mut totaux = Vec::new();
            if s.echu > 0 {
                totaux.push(Total { libelle: "Échu".into(), montant: euros(s.echu), fort: false });
            }
            if s.a_echoir > 0 {
                totaux.push(Total { libelle: "À échoir".into(), montant: euros(s.a_echoir), fort: false });
            }
            if s.credits > 0 {
                totaux.push(Total { libelle: "Crédits à déduire".into(), montant: euros(-s.credits), fort: false });
            }
            totaux.push(Total { libelle: "Solde".into(), montant: euros(s.solde), fort: true });
            let vide = s.elements.is_empty();
            let corps = vec![if vide {
                format!("Au {}, votre compte ne présente aucune facture restant à régler.", date_fr(au))
            } else {
                format!("Voici la situation de votre compte au {} : les factures restant à régler et, s'il y en a, les sommes à votre crédit.", date_fr(au))
            }];
            let mut conclusion = Vec::new();
            if !vide {
                conclusion.push(phrase_solde(s.solde, au));
            }
            if s.echu > 0 {
                conclusion.push(format!("Nous vous remercions de bien vouloir régler les sommes échues ({}).", euros(s.echu)));
            }
            let tableau = (!vide).then(|| Tableau {
                colonnes: vec![
                    colonne("Pièce", None, false),
                    colonne("Date", Some(20.0), false),
                    colonne("Échéance", Some(20.0), false),
                    colonne("Montant", Some(24.0), true),
                    colonne("Reste dû", Some(24.0), true),
                    colonne("Retard", Some(15.0), true),
                ],
                lignes,
                totaux,
                pied: None,
            });
            (s.client_code, s.client_nom, format!("Situation de compte au {}", date_fr(au)), corps, tableau, conclusion, s.solde)
        }
    };
    corps.insert(0, formule_lettre(conn, client_id)?);
    conclusion.extend(fin_de_lettre(conn, &e, solde)?);
    let imprime = emetteur_imprime(&e, None);
    let donnees = json!({
        "rappel": objet,
        "filigrane": Value::Null,
        "ligneLegale": ligne_legale(&e),
        "signature": [imprime.nom.clone()],
        "emetteur": imprime,
        "destinataire": { "nom": client_nom, "lignes": adresse_client(conn, client_id, &client_nom)? },
        "lieuDate": lieu_date(&e, &jour),
        "reference": format!("Votre code client : {client_code}"),
        "objet": objet,
        "corps": corps,
        "tableau": tableau,
        "conclusion": conclusion,
    });
    let (octets, avertissements) = rendre(conn, "lettre", donnees, &format!("anvaya/releve/{client_id}/{au}"), &jour)?;
    Ok(PdfPiece { octets, nom: nom_releve(mode, &client_nom, au), fige: false, avertissements, annee: annee(au) })
}

/// Le dernier relevé envoyé à un client (archivé à l'envoi).
pub fn dernier_envoye(conn: &Connection, client_id: i64) -> Resultat<PdfPiece> {
    let (octets, nom, cree_le) =
        pieces::dernier(conn, TypePiece::Releve, client_id)?.ok_or_else(|| AppError::validation("id", "Aucun relevé n'a été envoyé à ce client."))?;
    Ok(PdfPiece { octets, nom, fige: true, avertissements: Vec::new(), annee: annee(&cree_le) })
}

/// Données d'un état (`modeles/etat.typ`) en paysage.
fn donnees_etat(e: &EmetteurFige, titre: &str, au: &str, jour: &str, tableau: Tableau, notes: Vec<String>) -> Value {
    let sous_titre = if au == jour { format!("Au {}", date_fr(au)) } else { format!("Au {} · établi le {}", date_fr(au), date_fr(jour)) };
    json!({
        "rappel": format!("{titre} au {}", date_fr(au)),
        "filigrane": Value::Null,
        "ligneLegale": ligne_legale(e),
        "emetteur": emetteur_imprime(e, None),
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
        format!(
            "Situation au {} : factures, avoirs et règlements datés de ce jour ou d'avant, affectations et rejets connus à cette date.",
            date_fr(au)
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
            colonne("Code", Some(22.0), false),
            colonne("Client", None, false),
            colonne("Non échu", Some(24.0), true),
            colonne("1 à 30 j", Some(24.0), true),
            colonne("31 à 60 j", Some(24.0), true),
            colonne("61 à 90 j", Some(24.0), true),
            colonne("Plus de 90 j", Some(24.0), true),
            colonne("Total dû", Some(26.0), true),
            colonne("Crédits", Some(24.0), true),
            colonne("Solde", Some(26.0), true),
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
            format!("Total ({} client{})", b.lignes.len(), if b.lignes.len() > 1 { "s" } else { "" }),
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
        "Reste dû par ancienneté du retard, compté à partir de l'échéance (reportée s'il y a lieu). Retenues de garantie comprises.".to_string(),
        "Crédits : avoirs non imputés et règlements non affectés. Solde : total dû moins crédits.".to_string(),
    ];
    notes.extend(note_date(au, &jour));
    let donnees = donnees_etat(&e, "Balance âgée des clients", au, &jour, tableau, notes);
    let (octets, avertissements) = rendre(conn, "etat", donnees, &format!("anvaya/balance-agee/{au}"), &jour)?;
    Ok(PdfPiece { octets, nom: fichiers::nom_propre(&format!("Balance âgée des clients - {au}")), fige: false, avertissements, annee: annee(au) })
}

/// Liste des débiteurs à la date `au`.
pub fn pdf_debiteurs(conn: &Connection, au: &str) -> Resultat<PdfPiece> {
    let jour = aujourd_hui();
    let liste = etats::debiteurs(conn, au)?;
    let e = emetteur::actuel(conn)?;
    let jours = |j: Option<i64>| j.map(|j| format!("{j} j")).unwrap_or_default();
    let tableau = Tableau {
        colonnes: vec![
            colonne("Client", None, false),
            colonne("Téléphone", Some(27.0), false),
            colonne("Dû", Some(23.0), true),
            colonne("Échu", Some(23.0), true),
            colonne("Factures", Some(15.0), true),
            colonne("Plus ancienne échéance", Some(22.0), false),
            colonne("Retard max.", Some(16.0), true),
            colonne("Délai moyen", Some(16.0), true),
            colonne("Dernier règlement", Some(21.0), false),
            colonne("Dernière relance", Some(27.0), false),
        ],
        lignes: liste
            .iter()
            .map(|d| {
                let mut client = format!("{} ({})", d.client_nom, d.client_code);
                if d.litige {
                    client.push_str(" · litige");
                }
                if d.relances_suspendues {
                    client.push_str(" · relances suspendues");
                }
                vec![
                    client,
                    d.telephone.clone().unwrap_or_default(),
                    euros(d.du),
                    ou_vide(d.echu),
                    d.nombre_factures.to_string(),
                    d.plus_ancienne_echeance.as_deref().map(date_fr).unwrap_or_default(),
                    if d.retard_max > 0 { format!("{} j", d.retard_max) } else { String::new() },
                    jours(d.delai_moyen),
                    d.dernier_reglement.as_deref().map(date_fr).unwrap_or_default(),
                    match (&d.derniere_relance_niveau, &d.derniere_relance_date) {
                        (Some(n), Some(date)) => format!("Niveau {n}, {}", date_fr(date)),
                        _ => String::new(),
                    },
                ]
            })
            .collect(),
        totaux: Vec::new(),
        pied: Some(vec![
            format!("Total ({} débiteur{})", liste.len(), if liste.len() > 1 { "s" } else { "" }),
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
        "Le plus échu d'abord. Délai moyen : jours entre la facture et son règlement, sur les 12 derniers mois, pondérés par les montants.".to_string(),
    ];
    notes.extend(note_date(au, &jour));
    let donnees = donnees_etat(&e, "Débiteurs", au, &jour, tableau, notes);
    let (octets, avertissements) = rendre(conn, "etat", donnees, &format!("anvaya/debiteurs/{au}"), &jour)?;
    Ok(PdfPiece { octets, nom: fichiers::nom_propre(&format!("Débiteurs - {au}")), fige: false, avertissements, annee: annee(au) })
}

// ---------------------------------------------------------------------------
// Envoi par email
// ---------------------------------------------------------------------------

/// Objet et texte de l'email d'un relevé (Préférences › Relances), variables remplacées.
fn textes_email(conn: &Connection, client_id: i64, client_nom: &str, solde: i64, au: &str) -> Resultat<(String, String)> {
    let p = crate::relances::parametres::lire(conn)?;
    let e = emetteur::actuel(conn)?;
    let contact: Option<i64> =
        conn.query_row("SELECT id FROM contacts WHERE client_id = ?1 AND principal = 1", [client_id], |r| r.get(0)).optional()?;
    let mut v: HashMap<&'static str, String> = HashMap::new();
    v.insert("formule", courriel::formule_client(conn, client_id, contact)?);
    v.insert("client", client_nom.to_string());
    v.insert("entreprise", e.societe.nom_commercial.clone().unwrap_or_else(|| e.nom_legal.clone()));
    v.insert("solde", euros_fr(solde));
    v.insert("date", date_fr(au));
    v.insert("signature", signature_email(conn, &e)?);
    Ok((resoudre_avec(&p.objet_releve, &v, VARIABLES_RELEVE).trim().to_string(), resoudre_avec(&p.corps_releve, &v, VARIABLES_RELEVE)))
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
    let (objet, corps) = textes_email(conn, client_id, &client_nom, solde, au)?;
    Ok(PreparationEnvoi {
        a: email_client(conn, client_id)?.unwrap_or_default(),
        cc: String::new(),
        suggestions: courriel::suggestions(conn, client_id, &client_nom)?,
        modeles: Vec::new(),
        modele_id: None,
        objet,
        corps,
        piece_jointe: courriel::nom_ascii(&nom_releve(mode, &client_nom, au)),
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
        return Err(AppError::validation("email", "L'envoi d'emails n'est pas réglé : Préférences › Email."));
    }
    let a = courriel::adresses(&saisie.a, "a")?;
    if a.is_empty() {
        return Err(AppError::validation("a", "Indiquez au moins un destinataire."));
    }
    let cc = courriel::adresses(&saisie.cc, "cc")?;
    let objet = saisie.objet.trim().to_string();
    if objet.is_empty() {
        return Err(AppError::validation("objet", "L'objet est obligatoire."));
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
    let libelle = match mode {
        ModeReleve::Releve => format!("Relevé du {} au {}", date_fr(du), date_fr(au)),
        ModeReleve::Situation => format!("Situation au {}", date_fr(au)),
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
