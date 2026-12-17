//! Textes et lettres de relance : variables remplacées, tableau des factures en retard, pénalités,
//! lettre (`modeles/lettre.typ`), aperçu d'une proposition, impression de plusieurs lettres
//! ensemble (`modeles/lettres.typ`).

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Value};

use super::model::{NiveauRelance, ParametresRelances, Proposition};
use super::parametres::VARIABLES;
use super::propositions::libelle_nature;
use crate::email::modeles::resoudre_avec;
use crate::error::{AppError, Resultat};
use crate::impression::donnees::{emetteur_imprime, euros, iban_lisible, ligne_legale};
use crate::impression::emetteur::{self, EmetteurFige};
use crate::impression::pieces::{self, PdfPiece, TypePiece};
use crate::impression::{fichiers, rendu};
use crate::reglements::impression::{colonne, rendre, Tableau, Total};
use crate::ventes::mentions::{date_fr, euros_fr, pourcent_fr};

/// Place du tableau des factures dans le texte d'une lettre.
const MARQUE_TABLEAU: &str = "\u{1}TABLEAU\u{1}";

/// Textes d'une relance, variables remplacées.
#[derive(Debug, Clone)]
pub struct TextesRelance {
    pub objet_lettre: String,
    /// Paragraphes avant le tableau, puis après.
    pub avant: Vec<String>,
    pub apres: Vec<String>,
    pub objet_email: String,
    pub corps_email: String,
    /// La lettre en texte (le tableau en liste) : ce qui est figé sur la relance.
    pub lettre_texte: String,
}

/// Formule d'une lettre : « Monsieur, », « Madame, », sinon « Madame, Monsieur, ».
pub(crate) fn formule_lettre(conn: &Connection, client: i64) -> Resultat<String> {
    let civilite: Option<(Option<String>, String)> =
        conn.query_row("SELECT civilite, type FROM clients WHERE id = ?1", [client], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    Ok(match civilite {
        Some((Some(c), t)) if t == "particulier" && c == "M." => "Monsieur,".into(),
        Some((Some(c), t)) if t == "particulier" && c == "Mme" => "Madame,".into(),
        _ => "Madame, Monsieur,".into(),
    })
}

fn liste_factures(prop: &Proposition) -> String {
    prop.echeances
        .iter()
        .map(|e| {
            format!(
                "- Facture {} du {}{}, échue le {} : {} restant dû",
                e.numero.clone().unwrap_or_default(),
                date_fr(&e.date_document),
                libelle_nature(e.nature),
                date_fr(&e.date_echeance),
                euros_fr(e.reste)
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn paragraphe_penalites(prop: &Proposition, p: &ParametresRelances) -> String {
    let taux = pourcent_fr(p.taux_penalites);
    match (prop.penalites > 0, prop.indemnites > 0) {
        (true, true) => format!(
            "Ce montant comprend {} de pénalités de retard au taux annuel de {taux} (art. L441-10 du Code de commerce) et {} d'indemnité forfaitaire pour frais de recouvrement, 40 € par facture (art. D441-5).",
            euros_fr(prop.penalites),
            euros_fr(prop.indemnites)
        ),
        (true, false) => format!(
            "Ce montant comprend {} de pénalités de retard au taux annuel de {taux} (art. L441-10 du Code de commerce).",
            euros_fr(prop.penalites)
        ),
        (false, true) => format!(
            "Ce montant comprend {} d'indemnité forfaitaire pour frais de recouvrement, 40 € par facture (art. D441-5 du Code de commerce).",
            euros_fr(prop.indemnites)
        ),
        (false, false) => String::new(),
    }
}

fn valeurs(conn: &Connection, prop: &Proposition, p: &ParametresRelances, e: &EmetteurFige) -> Resultat<HashMap<&'static str, String>> {
    let s = &e.societe;
    let mut v: HashMap<&'static str, String> = HashMap::new();
    let entreprise = s.nom_commercial.clone().unwrap_or_else(|| e.nom_legal.clone());
    v.insert("client", prop.client_nom.clone());
    v.insert("code_client", prop.client_code.clone());
    v.insert("entreprise", entreprise);
    v.insert("liste_factures", liste_factures(prop));
    let factures: std::collections::BTreeSet<i64> = prop.echeances.iter().map(|x| x.document_id).collect();
    v.insert("nombre_factures", factures.len().to_string());
    v.insert("montant_du", euros_fr(prop.total_du));
    v.insert("plus_ancienne_echeance", prop.echeances.iter().map(|x| x.date_echeance.clone()).min().map(|d| date_fr(&d)).unwrap_or_default());
    v.insert("jours_retard", prop.echeances.iter().map(|x| x.jours_retard).max().unwrap_or(0).to_string());
    v.insert("penalites", euros_fr(prop.penalites));
    v.insert("taux_penalites", pourcent_fr(p.taux_penalites));
    v.insert("indemnite", euros_fr(prop.indemnites));
    v.insert("paragraphe_penalites", paragraphe_penalites(prop, p));
    v.insert("total_reclame", euros_fr(prop.total_reclame));
    v.insert("date_limite", date_fr(&prop.date_limite));
    let iban = crate::parametres::banques::par_defaut(conn)?.and_then(|b| b.iban).map(|i| iban_lisible(&i)).unwrap_or_default();
    v.insert("iban", iban);
    v.insert("telephone", s.telephone.clone().unwrap_or_default());
    v.insert("email", s.email.clone().unwrap_or_default());
    v.insert("signature", signature_email(conn, e)?);
    Ok(v)
}

/// Signature des réglages email, avec ses propres variables (entreprise, téléphone, email, site web).
pub(crate) fn signature_email(conn: &Connection, e: &EmetteurFige) -> Resultat<String> {
    let s = &e.societe;
    let signature: String = conn.query_row("SELECT signature FROM parametres_email WHERE id = 1", [], |r| r.get(0)).optional()?.unwrap_or_default();
    let mut pour_signature: HashMap<&str, String> = HashMap::new();
    pour_signature.insert("entreprise", s.nom_commercial.clone().unwrap_or_else(|| e.nom_legal.clone()));
    pour_signature.insert("telephone", s.telephone.clone().unwrap_or_default());
    pour_signature.insert("email", s.email.clone().unwrap_or_default());
    pour_signature.insert("site_web", s.site_web.clone().unwrap_or_default());
    Ok(crate::email::modeles::resoudre(&signature, &pour_signature))
}

/// Paragraphes d'un texte (séparés par une ligne vide), sans les vides.
fn paragraphes(texte: &str) -> Vec<String> {
    texte.replace("\r\n", "\n").split("\n\n").map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect()
}

/// Textes de la relance d'une proposition au niveau `n`.
pub fn textes(conn: &Connection, prop: &Proposition, n: &NiveauRelance, p: &ParametresRelances, e: &EmetteurFige) -> Resultat<TextesRelance> {
    let mut v = valeurs(conn, prop, p, e)?;
    let liste = v["liste_factures"].clone();

    // Lettre : le tableau à sa place (ou après le texte), la formule de courrier.
    v.insert("formule", formule_lettre(conn, prop.client_id)?);
    v.insert("tableau", MARQUE_TABLEAU.to_string());
    let corps = resoudre_avec(&n.corps_lettre, &v, VARIABLES);
    let (mut avant, mut apres) = (Vec::new(), Vec::new());
    let mut vu = false;
    for p in paragraphes(&corps) {
        match p.split_once(MARQUE_TABLEAU) {
            Some((a, b)) if !vu => {
                vu = true;
                avant.extend(Some(a.trim().to_string()).filter(|x| !x.is_empty()));
                apres.extend(Some(b.trim().to_string()).filter(|x| !x.is_empty()));
            }
            _ if vu => apres.push(p.replace(MARQUE_TABLEAU, "")),
            _ => avant.push(p),
        }
    }
    let objet_lettre = resoudre_avec(&n.objet_lettre, &v, VARIABLES).trim().to_string();
    v.insert("tableau", liste.clone());
    let lettre_texte = paragraphes(&resoudre_avec(&n.corps_lettre, &v, VARIABLES)).join("\n\n");

    // Email : la formule d'appel d'un email, la liste des factures en texte.
    let contact: Option<i64> = conn
        .query_row("SELECT id FROM contacts WHERE client_id = ?1 AND principal = 1", [prop.client_id], |r| r.get(0))
        .optional()?;
    v.insert("formule", crate::email::envoi::formule_client(conn, prop.client_id, contact)?);
    let objet_email = resoudre_avec(&n.objet_email, &v, VARIABLES).trim().to_string();
    // Paragraphes vides retirés (pénalités absentes), le reste du texte tel quel.
    let corps_email = resoudre_avec(&n.corps_email, &v, VARIABLES)
        .replace("\r\n", "\n")
        .split("\n\n")
        .map(|p| p.trim_end())
        .filter(|p| !p.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    Ok(TextesRelance { objet_lettre, avant, apres, objet_email, corps_email, lettre_texte })
}

/// Tableau des factures en retard de la lettre, avec les pénalités et le total réclamé.
fn tableau(prop: &Proposition, p: &ParametresRelances) -> Tableau {
    let mut totaux = vec![Total { libelle: "Restant dû".into(), montant: euros(prop.total_du), fort: prop.penalites + prop.indemnites == 0 }];
    if prop.penalites > 0 {
        totaux.push(Total {
            libelle: format!("Pénalités de retard ({} l'an)", pourcent_fr(p.taux_penalites)),
            montant: euros(prop.penalites),
            fort: false,
        });
    }
    if prop.indemnites > 0 {
        totaux.push(Total { libelle: "Indemnité forfaitaire de recouvrement".into(), montant: euros(prop.indemnites), fort: false });
    }
    if prop.penalites + prop.indemnites > 0 {
        totaux.push(Total { libelle: "Total réclamé".into(), montant: euros(prop.total_reclame), fort: true });
    }
    Tableau {
        colonnes: vec![
            colonne("Facture", None, false),
            colonne("Date", Some(19.0), false),
            colonne("Échéance", Some(19.0), false),
            colonne("Montant", Some(23.0), true),
            colonne("Réglé", Some(22.0), true),
            colonne("Restant dû", Some(23.0), true),
            colonne("Retard", Some(15.0), true),
        ],
        lignes: prop
            .echeances
            .iter()
            .map(|e| {
                vec![
                    format!("{}{}", e.numero.clone().unwrap_or_default(), libelle_nature(e.nature)),
                    date_fr(&e.date_document),
                    date_fr(&e.date_echeance),
                    euros(e.montant),
                    euros(e.regle),
                    euros(e.reste),
                    format!("{} j", e.jours_retard),
                ]
            })
            .collect(),
        totaux,
        pied: None,
    }
}

/// Données de la lettre (modeles/lettre.typ). `numero` : vide pour un aperçu.
pub fn donnees_lettre(
    conn: &Connection,
    prop: &Proposition,
    n: &NiveauRelance,
    p: &ParametresRelances,
    t: &TextesRelance,
    numero: Option<&str>,
    jour: &str,
) -> Resultat<Value> {
    let e = emetteur::actuel(conn)?;
    let infos = crate::ventes::repo::infos_client(conn, prop.client_id)?;
    let adresse: Vec<String> = infos
        .adresses
        .iter()
        .find(|a| Some(a.id) == infos.adresse_facturation_id)
        .or_else(|| infos.adresses.first())
        .map(|a| a.texte.lines().map(str::trim).filter(|l| !l.is_empty() && *l != prop.client_nom.trim()).map(String::from).collect())
        .unwrap_or_default();
    let ville = e.societe.ville.clone().filter(|v| !v.trim().is_empty());
    let imprime = emetteur_imprime(&e, None);
    let reference = numero.map(|x| format!("Notre référence : {x}"));
    Ok(json!({
        "rappel": match numero { Some(x) => format!("Relance {x}"), None => "Relance (aperçu)".into() },
        "filigrane": if numero.is_none() { Value::from("APERÇU") } else { Value::Null },
        "ligneLegale": ligne_legale(&e),
        "signature": [imprime.nom.clone()],
        "emetteur": imprime,
        "destinataire": { "nom": prop.client_nom, "lignes": adresse },
        "lieuDate": match ville { Some(v) => format!("{v}, le {}", date_fr(jour)), None => format!("Le {}", date_fr(jour)) },
        "mention": if n.recommande { Value::from("Lettre recommandée avec accusé de réception") } else { Value::Null },
        "reference": reference,
        "objet": t.objet_lettre,
        "corps": t.avant,
        "tableau": tableau(prop, p),
        "conclusion": t.apres,
    }))
}

/// PDF d'une lettre à partir de ses données.
pub fn rendre_lettre(conn: &Connection, donnees: Value, ident: &str, date: &str) -> Resultat<(Vec<u8>, Vec<String>)> {
    rendre(conn, "lettre", donnees, ident, date)
}

/// PDF d'une relance faite : l'original archivé (lettre ou email) ; une relance par téléphone n'en a pas.
pub fn pdf_relance(conn: &Connection, id: i64) -> Resultat<PdfPiece> {
    let (numero, date, canal, client): (String, String, String, String) = conn
        .query_row(
            &format!(
                "SELECT r.numero, r.date, r.canal, {} FROM relances r JOIN clients c ON c.id = r.client_id WHERE r.id = ?1",
                crate::reglements::statut::nom_client_sql("c")
            ),
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::validation("id", "Relance introuvable."))?;
    if canal == "telephone" {
        return Err(AppError::validation("id", "Une relance par téléphone n'a pas de lettre."));
    }
    let octets = pieces::original(conn, TypePiece::Relance, id)?.ok_or_else(|| AppError::validation("id", "La lettre de cette relance n'a pas été archivée."))?;
    Ok(PdfPiece {
        octets,
        nom: nom_lettre(&numero, &client),
        fige: true,
        avertissements: Vec::new(),
        annee: date.get(0..4).unwrap_or("0000").to_string(),
    })
}

pub fn nom_lettre(numero: &str, client: &str) -> String {
    fichiers::nom_propre(&format!("Relance {numero} - {client}"))
}

/// Plusieurs lettres de relance dans un seul PDF, pour les imprimer ensemble.
pub fn imprimer(conn: &Connection, ids: &[i64]) -> Resultat<Vec<u8>> {
    let mut lettres = Vec::new();
    for id in ids {
        let donnees: Option<String> = conn.query_row("SELECT donnees FROM relances WHERE id = ?1 AND canal = 'lettre'", [id], |r| r.get(0)).optional()?.flatten();
        if let Some(d) = donnees {
            lettres.push(serde_json::from_str::<Value>(&d).map_err(|e| AppError::base(e.to_string()))?);
        }
    }
    if lettres.is_empty() {
        return Err(AppError::validation("ids", "Aucune lettre à imprimer."));
    }
    let e = emetteur::actuel(conn)?;
    // La charte d'impression (couleur, texte et labels du pied) vaut pour toutes les lettres.
    let habillage = crate::impression::modeles::habillage_charte(conn)?;
    let page = json!({
        "rappel": format!("Lettres de relance ({})", lettres.len()),
        "filigrane": Value::Null,
        "ligneLegale": ligne_legale(&e),
        "emetteur": emetteur_imprime(&e, None),
        "sansPagination": true,
        "style": habillage.style,
    });
    let principal = "#import \"/modeles/lettres.typ\": lettres\n#lettres(json(\"/donnees.json\"))\n";
    let date = crate::ventes::repo::aujourd_hui();
    // Le logo en tête de chaque lettre, comme sur la lettre archivée ; sans lui s'il est illisible.
    let logo = crate::impression::logo(conn)?;
    let essai = |logo: Option<&(&'static str, Vec<u8>)>| -> Resultat<Vec<u8>> {
        let mut lettres = lettres.clone();
        for l in &mut lettres {
            l["emetteur"]["logo"] = logo.map(|(chemin, _)| Value::String(chemin.to_string())).unwrap_or(Value::Null);
        }
        let donnees = json!({ "page": page, "lettres": lettres });
        let json = serde_json::to_vec(&donnees).map_err(|err| AppError::base(err.to_string()))?;
        let mut fichiers = vec![("/donnees.json", json)];
        if let Some((chemin, octets)) = logo {
            fichiers.push((chemin, octets.clone()));
        }
        fichiers.extend(habillage.fichiers.iter().map(|(chemin, octets)| (chemin.as_str(), octets.clone())));
        Ok(rendu::rendre(principal, fichiers, "anvaya/relances", &date)?.pdf)
    };
    match essai(logo.as_ref()) {
        Ok(pdf) => Ok(pdf),
        Err(e) if logo.is_none() => Err(e),
        Err(_) => essai(None),
    }
}
