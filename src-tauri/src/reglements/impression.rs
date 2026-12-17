//! PDF des règlements (phase 6B) : bordereau de remise de chèques (`modeles/bordereau.typ`) et
//! reçu de paiement (`modeles/lettre.typ` avec le tableau des factures réglées). Les données
//! arrivent mises en forme ; les modèles ne calculent rien.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{json, Value};

use crate::error::{AppError, Resultat};
use crate::impression::donnees::{emetteur_imprime, euros, iban_lisible, ligne_legale};
use crate::impression::pieces::{self, PdfPiece, TypePiece};
use crate::impression::{emetteur, fichiers, rendu};
use crate::ventes::mentions::date_fr;
use super::etats::moyen_en_toutes_lettres;

/// Colonne d'un tableau simple : largeur en mm (`None` : le reste), aligné à droite ou non.
#[derive(Debug, Serialize)]
pub(crate) struct Colonne {
    pub titre: &'static str,
    pub largeur: Option<f64>,
    pub droite: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct Total {
    pub libelle: String,
    pub montant: String,
    pub fort: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct Tableau {
    pub colonnes: Vec<Colonne>,
    pub lignes: Vec<Vec<String>>,
    pub totaux: Vec<Total>,
    /// Ligne de total en bas du tableau (états), une cellule par colonne.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pied: Option<Vec<String>>,
}

pub(crate) const fn colonne(titre: &'static str, largeur: Option<f64>, droite: bool) -> Colonne {
    Colonne { titre, largeur, droite }
}

/// Rend `modeles/<modele>.typ` avec ses données, dans la charte d'impression (ou le style déjà
/// donné par l'appelant : documents d'achat) ; sans les labels, puis sans le logo, s'ils sont
/// illisibles (une image ne bloque jamais une validation). Renvoie le PDF et les avertissements.
pub(crate) fn rendre(conn: &rusqlite::Connection, modele: &str, donnees: Value, ident: &str, date: &str) -> Resultat<(Vec<u8>, Vec<String>)> {
    let principal = format!("#import \"/modeles/{modele}.typ\": {modele}\n#{modele}(json(\"/donnees.json\"))\n");
    let mut donnees = donnees;
    if donnees.get("style").is_none_or(Value::is_null) {
        let habillage = crate::impression::modeles::habillage_charte(conn)?;
        donnees["style"] = serde_json::to_value(&habillage.style).map_err(|e| AppError::base(e.to_string()))?;
    }
    let labels = crate::impression::modeles::labels_imprimes(conn)?;
    let avec_labels = donnees["style"]["labels"].as_array().is_some_and(|l| !l.is_empty());
    let logo = crate::impression::logo(conn)?;
    let essai = |logo: Option<&(&'static str, Vec<u8>)>, avec_labels: bool| -> Resultat<rendu::Rendu> {
        let mut d = donnees.clone();
        d["emetteur"]["logo"] = logo.map(|(chemin, _)| Value::String(chemin.to_string())).unwrap_or(Value::Null);
        if !avec_labels {
            crate::impression::modeles::retirer_labels_json(&mut d["style"]);
        }
        let json = serde_json::to_vec(&d).map_err(|e| AppError::base(e.to_string()))?;
        let mut fichiers = vec![("/donnees.json", json)];
        if let Some((chemin, octets)) = logo {
            fichiers.push((chemin, octets.clone()));
        }
        if avec_labels {
            fichiers.extend(labels.iter().map(|(chemin, octets)| (chemin.as_str(), octets.clone())));
        }
        rendu::rendre(&principal, fichiers, ident, date)
    };
    let erreur = match essai(logo.as_ref(), avec_labels) {
        Ok(r) => return Ok((r.pdf, r.avertissements)),
        Err(e) => e,
    };
    let mut avertissements = Vec::new();
    if avec_labels {
        match essai(logo.as_ref(), false) {
            Ok(r) => {
                let mut a = r.avertissements;
                a.push(crate::impression::modeles::AVERTISSEMENT_LABELS.into());
                return Ok((r.pdf, a));
            }
            Err(_) => avertissements.push(crate::impression::modeles::AVERTISSEMENT_LABELS.to_string()),
        }
    }
    if logo.is_none() {
        return Err(erreur);
    }
    let r = essai(None, false)?;
    avertissements.extend(r.avertissements);
    avertissements.push("Le logo de l'entreprise n'a pas pu être imprimé : vérifiez l'image dans Préférences › Société.".into());
    Ok((r.pdf, avertissements))
}

fn lignes(texte: &str) -> Vec<String> {
    texte.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()
}

/// Adresse de facturation d'un client (sinon sa première adresse), sans la ligne de son nom.
pub(crate) fn adresse_client(conn: &rusqlite::Connection, client_id: i64, nom: &str) -> Resultat<Vec<String>> {
    let infos = crate::ventes::repo::infos_client(conn, client_id)?;
    Ok(infos
        .adresses
        .iter()
        .find(|a| Some(a.id) == infos.adresse_facturation_id)
        .or_else(|| infos.adresses.first())
        .map(|a| lignes(&a.texte))
        .unwrap_or_default()
        .into_iter()
        .filter(|l| l.trim() != nom.trim())
        .collect())
}

/// « Lyon, le 13/12/2026 » (ville de l'entreprise), sinon « Le 13/12/2026 ».
pub(crate) fn lieu_date(e: &crate::impression::emetteur::EmetteurFige, jour: &str) -> String {
    match e.societe.ville.clone().filter(|v| !v.trim().is_empty()) {
        Some(v) => format!("{v}, le {}", date_fr(jour)),
        None => format!("Le {}", date_fr(jour)),
    }
}

/// Bordereau de remise rendu à partir des données actuelles (brouillon, ou à la validation).
pub fn bordereau(conn: &rusqlite::Connection, id: i64) -> Resultat<PdfPiece> {
    let d = super::remises::lire(conn, id)?;
    let e = emetteur::actuel(conn)?;
    let (banque, domiciliation, iban, bic): (String, Option<String>, Option<String>, Option<String>) =
        conn.query_row("SELECT nom, domiciliation, iban, bic FROM banques WHERE id = ?1", [d.resume.banque_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?;
    let brouillon = d.resume.etat == "brouillon";
    let mut references = vec![json!({ "libelle": "Compte à créditer", "valeur": e.nom_legal })];
    if let Some(i) = &iban {
        references.push(json!({ "libelle": "IBAN", "valeur": iban_lisible(i) }));
    }
    if let Some(b) = &bic {
        references.push(json!({ "libelle": "BIC", "valeur": b }));
    }
    let nombre = d.cheques.len();
    references.push(json!({ "libelle": "Chèques remis", "valeur": nombre.to_string() }));
    let tableau = Tableau {
        colonnes: vec![
            colonne("Reçu le", Some(18.0), false),
            colonne("Client / tireur", None, false),
            colonne("Banque du chèque", Some(38.0), false),
            colonne("N° du chèque", Some(26.0), false),
            colonne("Montant", Some(24.0), true),
        ],
        lignes: d
            .cheques
            .iter()
            .map(|c| {
                let tireur = match &c.tireur {
                    Some(t) if t.trim() != c.client_nom.trim() => format!("{} (pour {})", t, c.client_nom),
                    _ => c.client_nom.clone(),
                };
                vec![date_fr(&c.date), tireur, c.banque_emettrice.clone().unwrap_or_default(), c.reference.clone().unwrap_or_default(), euros(c.montant)]
            })
            .collect(),
        totaux: vec![
            Total { libelle: "Nombre de chèques".into(), montant: nombre.to_string(), fort: false },
            Total { libelle: "Total de la remise".into(), montant: euros(d.resume.total), fort: true },
        ],
        pied: None,
    };
    let numero = d.resume.numero.clone();
    let donnees = json!({
        "rappel": format!("Remise de chèques {}", numero.clone().unwrap_or_else(|| "en préparation".into())),
        "filigrane": if brouillon { Value::from("BROUILLON") } else { Value::Null },
        "ligneLegale": ligne_legale(&e),
        "emetteur": emetteur_imprime(&e, None),
        "titre": "Remise de chèques",
        "numero": numero,
        "sansNumero": "Numéro attribué à la validation",
        "date": date_fr(&d.resume.date),
        "references": references,
        "destinataire": { "nom": banque, "lignes": domiciliation.as_deref().map(lignes).unwrap_or_default(), "attention": Value::Null },
        "tableau": tableau,
        "signature": { "textes": d.remarque.as_deref().map(lignes).unwrap_or_default(), "cadre": "Date et signature du remettant" },
    });
    // Reproductible : la date du PDF est celle de la remise.
    let (octets, avertissements) = rendre(conn, "bordereau", donnees, &format!("anvaya/remise_cheques/{id}"), &d.resume.date)?;
    let nom = fichiers::nom_propre(&format!("Remise de chèques {} - {}", numero.unwrap_or_else(|| "brouillon".into()), d.resume.banque));
    Ok(PdfPiece { octets, nom, fige: false, avertissements, annee: d.resume.date.get(0..4).unwrap_or("0000").to_string() })
}

/// PDF d'un bordereau : l'original archivé à la validation, ou le brouillon rendu à jour.
pub fn pdf_bordereau(conn: &rusqlite::Connection, id: i64) -> Resultat<PdfPiece> {
    let (etat, date, numero, banque): (String, String, Option<String>, String) = conn.query_row(
        "SELECT rc.etat, rc.date, rc.numero, b.nom FROM remises_cheques rc JOIN banques b ON b.id = rc.banque_id WHERE rc.id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    if etat == "validee"
        && let Some(octets) = pieces::original(conn, TypePiece::RemiseCheques, id)?
    {
        let nom = fichiers::nom_propre(&format!("Remise de chèques {} - {banque}", numero.unwrap_or_default()));
        return Ok(PdfPiece { octets, nom, fige: true, avertissements: Vec::new(), annee: date.get(0..4).unwrap_or("0000").to_string() });
    }
    bordereau(conn, id)
}

/// Reçu de paiement : ce que le client a payé et les factures que ce règlement solde. Une
/// facture émise ne change jamais (pas de mention « acquittée ») : le reçu en tient lieu.
pub fn recu(conn: &rusqlite::Connection, id: i64) -> Resultat<PdfPiece> {
    let r = super::repo::lire(conn, id)?;
    if r.resume.rejete {
        return Err(AppError::validation("id", "Ce règlement a été rejeté : il n'a pas de reçu."));
    }
    let e = emetteur::actuel(conn)?;
    let adresse = adresse_client(conn, r.resume.client_id, &r.resume.client_nom)?;

    // Montant réglé par facture (net et retenue ensemble), écarts à part.
    let mut par_facture: BTreeMap<(String, i64), (String, i64, bool)> = BTreeMap::new();
    for a in r.affectations.iter().filter(|a| !a.ecart) {
        let Some(doc) = a.document_id else { continue };
        let date: String = conn.query_row("SELECT date FROM documents_vente WHERE id = ?1", [doc], |x| x.get(0))?;
        let entree = par_facture.entry((date.clone(), doc)).or_insert((a.numero.clone().unwrap_or_default(), 0, false));
        entree.1 += a.montant;
        entree.2 |= a.nature == Some(super::model::NatureEcheance::Retenue);
    }
    let regle: i64 = par_facture.values().map(|v| v.1).sum();
    let moyen = moyen_en_toutes_lettres(&r.resume.moyen, r.resume.reference.as_deref(), r.resume.banque_emettrice.as_deref());
    let mut corps = vec![
        "Madame, Monsieur,".to_string(),
        format!(
            "Nous attestons avoir reçu de {} la somme de {} le {}, {}.",
            r.resume.client_nom,
            euros(r.resume.montant),
            date_fr(&r.resume.date),
            moyen
        ),
    ];
    let tableau = if par_facture.is_empty() {
        None
    } else {
        corps.push(if par_facture.len() > 1 { "Ce règlement s'applique aux factures suivantes :".into() } else { "Ce règlement s'applique à la facture suivante :".into() });
        Some(Tableau {
            colonnes: vec![colonne("Facture", None, false), colonne("Date de la facture", Some(32.0), false), colonne("Montant réglé", Some(30.0), true)],
            lignes: par_facture
                .iter()
                .map(|((date, _), (numero, montant, retenue))| {
                    let n = if *retenue { format!("{numero} (dont retenue de garantie)") } else { numero.clone() };
                    vec![n, date_fr(date), euros(*montant)]
                })
                .collect(),
            totaux: vec![Total { libelle: "Total réglé".into(), montant: euros(regle), fort: true }],
            pied: None,
        })
    };
    let mut conclusion = Vec::new();
    if r.resume.libre > 0 {
        conclusion.push(format!("{} restent au crédit de votre compte.", euros(r.resume.libre)));
    }
    conclusion.push("Nous vous remercions de votre règlement. Ce reçu ne remplace pas les factures, qui restent les pièces justificatives.".into());
    let lieu_date = lieu_date(&e, &r.resume.date);
    let emetteur_imprime = emetteur_imprime(&e, None);
    let donnees = json!({
        "rappel": format!("Reçu de paiement {}", r.resume.numero),
        "filigrane": Value::Null,
        "ligneLegale": ligne_legale(&e),
        "signature": [emetteur_imprime.nom.clone()],
        "emetteur": emetteur_imprime,
        "destinataire": { "nom": r.resume.client_nom, "lignes": adresse },
        "lieuDate": lieu_date,
        "objet": format!("Reçu de paiement n° {}", r.resume.numero),
        "corps": corps,
        "tableau": tableau,
        "conclusion": conclusion,
    });
    let (octets, avertissements) = rendre(conn, "lettre", donnees, &format!("anvaya/recu/{id}"), &r.resume.date)?;
    let nom = fichiers::nom_propre(&format!("Reçu {} - {}", r.resume.numero, r.resume.client_nom));
    Ok(PdfPiece { octets, nom, fige: false, avertissements, annee: r.resume.date.get(0..4).unwrap_or("0000").to_string() })
}
