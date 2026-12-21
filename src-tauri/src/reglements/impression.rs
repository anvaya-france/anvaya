//! PDF des règlements (phase 6B) : bordereau de remise de chèques (`modeles/bordereau.typ`) et
//! reçu de paiement (`modeles/lettre.typ` avec le tableau des factures réglées). Les données
//! arrivent mises en forme ; les modèles ne calculent rien.

use std::collections::BTreeMap;

use rusqlite::OptionalExtension;
use serde::Serialize;
use serde_json::{json, Value};

use super::etats::Moyen;
use crate::commun::format;
use crate::error::{AppError, Resultat};
use crate::i18n::{langue_interface, Langue};
use crate::impression::donnees::{emetteur_imprime, iban_lisible, ligne_legale};
use crate::impression::libelles::{langue_typst, libelles};
use crate::impression::pieces::{self, PdfPiece, TypePiece};
use crate::impression::{emetteur, fichiers, rendu};
use crate::tr;

/// Colonne d'un tableau simple : largeur en mm (`None` : le reste), aligné à droite ou non.
#[derive(Debug, Serialize)]
pub(crate) struct Colonne {
    pub titre: String,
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

pub(crate) fn colonne(titre: impl Into<String>, largeur: Option<f64>, droite: bool) -> Colonne {
    Colonne { titre: titre.into(), largeur, droite }
}

/// Rend `modeles/<modele>.typ` avec ses données, dans la charte d'impression (ou le style déjà
/// donné par l'appelant : documents d'achat) ; sans les labels, puis sans le logo, s'ils sont
/// illisibles (une image ne bloque jamais une validation). Renvoie le PDF et les avertissements.
pub(crate) fn rendre(conn: &rusqlite::Connection, modele: &str, donnees: Value, ident: &str, date: &str, langue: Langue) -> Resultat<(Vec<u8>, Vec<String>)> {
    let principal = format!("#import \"/modeles/{modele}.typ\": {modele}\n#{modele}(json(\"/donnees.json\"))\n");
    let mut donnees = donnees;
    // Société d'essai : « FACTICE » sur ses états, lettres, bordereaux et documents d'achat.
    crate::conformite::impression::marquer_essai(conn, langue, &mut donnees)?;
    if donnees.get("style").is_none_or(Value::is_null) {
        let habillage = crate::impression::modeles::habillage_charte(conn, langue)?;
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
                a.push(crate::impression::modeles::avertissement_labels());
                return Ok((r.pdf, a));
            }
            Err(_) => avertissements.push(crate::impression::modeles::avertissement_labels()),
        }
    }
    if logo.is_none() {
        return Err(erreur);
    }
    let r = essai(None, false)?;
    avertissements.extend(r.avertissements);
    avertissements.push(tr!("Le logo de l'entreprise n'a pas pu être imprimé : vérifiez l'image dans Préférences › Société."));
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

/// Langue des documents d'un client (relances, relevés, reçus) ; le français s'il est introuvable.
pub(crate) fn langue_client(conn: &rusqlite::Connection, client_id: i64) -> Resultat<Langue> {
    Ok(conn.query_row("SELECT langue FROM clients WHERE id = ?1", [client_id], |r| r.get(0)).optional()?.unwrap_or_default())
}

/// « Lyon, le 13/12/2026 » (ville de l'entreprise), sinon « Le 13/12/2026 », dans `langue`.
pub(crate) fn lieu_date(e: &crate::impression::emetteur::EmetteurFige, jour: &str, langue: Langue) -> String {
    let date = format::date(langue, jour);
    match e.societe.ville.clone().filter(|v| !v.trim().is_empty()) {
        Some(v) => tr!(langue, sens = "lieu et date d'une lettre"; "{ville}, le {date}", ville = v, date = date),
        None => tr!(langue, sens = "date d'une lettre, sans lieu"; "Le {date}", date = date),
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
    // Bordereau remis à la banque, imprimé dans la langue de l'interface.
    let langue = langue_interface();
    let mut references = vec![json!({ "libelle": tr!("Compte à créditer"), "valeur": e.nom_legal })];
    if let Some(i) = &iban {
        references.push(json!({ "libelle": "IBAN", "valeur": iban_lisible(i) }));
    }
    if let Some(b) = &bic {
        references.push(json!({ "libelle": "BIC", "valeur": b }));
    }
    let nombre = d.cheques.len();
    references.push(json!({ "libelle": tr!("Chèques remis"), "valeur": nombre.to_string() }));
    let tableau = Tableau {
        colonnes: vec![
            colonne(tr!("Reçu le"), Some(18.0), false),
            colonne(tr!("Client / tireur"), None, false),
            colonne(tr!("Banque du chèque"), Some(38.0), false),
            colonne(tr!("N° du chèque"), Some(26.0), false),
            colonne(tr!("Montant"), Some(24.0), true),
        ],
        lignes: d
            .cheques
            .iter()
            .map(|c| {
                let tireur = match &c.tireur {
                    Some(t) if t.trim() != c.client_nom.trim() => tr!("{tireur} (pour {client})", tireur = t, client = c.client_nom),
                    _ => c.client_nom.clone(),
                };
                vec![format::date(langue, &c.date), tireur, c.banque_emettrice.clone().unwrap_or_default(), c.reference.clone().unwrap_or_default(), format::euros_imprime(langue, c.montant)]
            })
            .collect(),
        totaux: vec![
            Total { libelle: tr!("Nombre de chèques"), montant: nombre.to_string(), fort: false },
            Total { libelle: tr!("Total de la remise"), montant: format::euros_imprime(langue, d.resume.total), fort: true },
        ],
        pied: None,
    };
    let numero = d.resume.numero.clone();
    let donnees = json!({
        "langue": langue_typst(langue),
        "libelles": libelles(langue),
        "rappel": match &numero {
            Some(n) => tr!("Remise de chèques {numero}", numero = n),
            None => tr!("Remise de chèques en préparation"),
        },
        "filigrane": if brouillon { Value::from(tr!("BROUILLON")) } else { Value::Null },
        "ligneLegale": ligne_legale(langue, &e),
        "emetteur": emetteur_imprime(langue, &e, None),
        "titre": tr!("Remise de chèques"),
        "numero": numero,
        "sansNumero": tr!("Numéro attribué à la validation"),
        "date": format::date(langue, &d.resume.date),
        "references": references,
        "destinataire": {
            "nom": banque,
            "lignes": domiciliation.as_deref().map(lignes).unwrap_or_default(),
            "attention": Value::Null,
            "intitule": tr!(langue, sens = "intitulé du bloc d'adresse de la banque sur un bordereau imprimé"; "Banque"),
        },
        "tableau": tableau,
        "signature": { "textes": d.remarque.as_deref().map(lignes).unwrap_or_default(), "cadre": tr!("Date et signature du remettant") },
    });
    // Reproductible : la date du PDF est celle de la remise.
    let (octets, avertissements) = rendre(conn, "bordereau", donnees, &format!("anvaya/remise_cheques/{id}"), &d.resume.date, langue)?;
    // i18n-ignorer : nom de fichier (phase 4)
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
        // i18n-ignorer : nom de fichier (phase 4)
        let nom = fichiers::nom_propre(&format!("Remise de chèques {} - {banque}", numero.unwrap_or_default()));
        return Ok(PdfPiece { octets, nom, fige: true, avertissements: Vec::new(), annee: date.get(0..4).unwrap_or("0000").to_string() });
    }
    bordereau(conn, id)
}

/// Reçu de paiement : ce que le client a payé et les factures que ce règlement solde. Une
/// facture émise ne change jamais (pas de mention « acquittée ») : le reçu en tient lieu. Dans la
/// langue du client.
pub fn recu(conn: &rusqlite::Connection, id: i64) -> Resultat<PdfPiece> {
    let client: Option<i64> = conn.query_row("SELECT client_id FROM reglements_clients WHERE id = ?1", [id], |r| r.get(0)).optional()?;
    let langue = match client {
        Some(c) => langue_client(conn, c)?,
        None => Langue::Fr,
    };
    let (donnees, date, nom) = donnees_recu(conn, id, langue)?;
    let (octets, avertissements) = rendre(conn, "lettre", donnees, &format!("anvaya/recu/{id}"), &date, langue)?;
    Ok(PdfPiece { octets, nom, fige: false, avertissements, annee: date.get(0..4).unwrap_or("0000").to_string() })
}

/// « Nous attestons avoir reçu de … la somme de … le …, par chèque n° … » : une phrase entière
/// par moyen de paiement.
fn phrase_recu(langue: Langue, client: &str, montant: &str, date: &str, moyen: Moyen<'_>) -> String {
    match moyen {
        Moyen::Cheque { reference: Some(r), banque: Some(b) } => tr!(langue;
            "Nous attestons avoir reçu de {client} la somme de {montant} le {date}, par chèque n°\u{a0}{reference} ({banque}).",
            client = client, montant = montant, date = date, reference = r, banque = b),
        Moyen::Cheque { reference: Some(r), banque: None } => tr!(langue;
            "Nous attestons avoir reçu de {client} la somme de {montant} le {date}, par chèque n°\u{a0}{reference}.",
            client = client, montant = montant, date = date, reference = r),
        Moyen::Cheque { reference: None, banque: Some(b) } => tr!(langue;
            "Nous attestons avoir reçu de {client} la somme de {montant} le {date}, par chèque ({banque}).",
            client = client, montant = montant, date = date, banque = b),
        Moyen::Cheque { reference: None, banque: None } => tr!(langue;
            "Nous attestons avoir reçu de {client} la somme de {montant} le {date}, par chèque.",
            client = client, montant = montant, date = date),
        Moyen::Especes => tr!(langue;
            "Nous attestons avoir reçu de {client} la somme de {montant} le {date}, en espèces.",
            client = client, montant = montant, date = date),
        Moyen::Carte => tr!(langue;
            "Nous attestons avoir reçu de {client} la somme de {montant} le {date}, par carte bancaire.",
            client = client, montant = montant, date = date),
        Moyen::Prelevement => tr!(langue;
            "Nous attestons avoir reçu de {client} la somme de {montant} le {date}, par prélèvement.",
            client = client, montant = montant, date = date),
        Moyen::Traite => tr!(langue;
            "Nous attestons avoir reçu de {client} la somme de {montant} le {date}, par traite.",
            client = client, montant = montant, date = date),
        Moyen::Virement => tr!(langue;
            "Nous attestons avoir reçu de {client} la somme de {montant} le {date}, par virement.",
            client = client, montant = montant, date = date),
    }
}

/// Données du reçu d'un règlement (`modeles/lettre.typ`) dans `langue`, sa date et le nom du PDF.
pub(crate) fn donnees_recu(conn: &rusqlite::Connection, id: i64, langue: Langue) -> Resultat<(Value, String, String)> {
    let r = super::repo::lire(conn, id)?;
    if r.resume.rejete {
        return Err(AppError::validation("id", tr!("Ce règlement a été rejeté : il n'a pas de reçu.")));
    }
    let e = emetteur::actuel(conn)?;
    let adresse = adresse_client(conn, r.resume.client_id, &r.resume.client_nom)?;
    let montant = |centimes: i64| format::euros_imprime(langue, centimes);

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
    let moyen = Moyen::depuis(&r.resume.moyen, r.resume.reference.as_deref(), r.resume.banque_emettrice.as_deref());
    let mut corps = vec![
        crate::email::envoi::formule_sans_nom(langue),
        phrase_recu(langue, &r.resume.client_nom, &montant(r.resume.montant), &format::date(langue, &r.resume.date), moyen),
    ];
    let tableau = if par_facture.is_empty() {
        None
    } else {
        corps.push(if par_facture.len() > 1 {
            tr!(langue, sens = "règlement client"; "Ce règlement s'applique aux factures suivantes :")
        } else {
            tr!(langue, sens = "règlement client"; "Ce règlement s'applique à la facture suivante :")
        });
        Some(Tableau {
            colonnes: vec![
                colonne(tr!(langue, sens = "colonne d'un reçu de paiement"; "Facture"), None, false),
                colonne(tr!(langue, sens = "colonne d'un reçu de paiement"; "Date de la facture"), Some(32.0), false),
                colonne(tr!(langue, sens = "colonne d'un reçu de paiement"; "Montant réglé"), Some(30.0), true),
            ],
            lignes: par_facture
                .iter()
                .map(|((date, _), (numero, regle, retenue))| {
                    let n = if *retenue { tr!(langue; "{numero} (dont retenue de garantie)", numero = numero) } else { numero.clone() };
                    vec![n, format::date(langue, date), montant(*regle)]
                })
                .collect(),
            totaux: vec![Total { libelle: tr!(langue, sens = "total d'un reçu de paiement"; "Total réglé"), montant: montant(regle), fort: true }],
            pied: None,
        })
    };
    let mut conclusion = Vec::new();
    if r.resume.libre > 0 {
        conclusion.push(tr!(langue; "{montant} restent au crédit de votre compte.", montant = montant(r.resume.libre)));
    }
    conclusion.push(tr!(
        langue;
        "Nous vous remercions de votre règlement. Ce reçu ne remplace pas les factures, qui restent les pièces justificatives."
    ));
    let imprime = emetteur_imprime(langue, &e, None);
    let donnees = json!({
        "langue": langue_typst(langue),
        "libelles": libelles(langue),
        "rappel": tr!(langue; "Reçu de paiement {numero}", numero = r.resume.numero),
        "filigrane": Value::Null,
        "ligneLegale": ligne_legale(langue, &e),
        "signature": [imprime.nom.clone()],
        "emetteur": imprime,
        "destinataire": { "nom": r.resume.client_nom, "lignes": adresse },
        "lieuDate": lieu_date(&e, &r.resume.date, langue),
        "objet": tr!(langue; "Reçu de paiement n° {numero}", numero = r.resume.numero),
        "corps": corps,
        "tableau": tableau,
        "conclusion": conclusion,
    });
    let nom = fichiers::nom_propre(&tr!(langue, sens = "nom du fichier d'un reçu de paiement"; "Reçu {numero} - {client}", numero = r.resume.numero, client = r.resume.client_nom));
    Ok((donnees, r.resume.date, nom))
}

/// Aides des tests en pseudo-langue des lettres (relances, relevés, reçus) : texte du PDF rendu,
/// et contrôle que tout texte fixe passe par la langue du document.
#[cfg(test)]
pub(crate) mod pseudo {
    use std::collections::BTreeSet;

    use serde_json::Value;
    use typst::layout::{Frame, FrameItem, Point};

    use crate::impression::rendu;

    fn parcourir(frame: &Frame, origine: Point, sortie: &mut Vec<String>) {
        for (position, item) in frame.items() {
            let p = origine + *position;
            match item {
                FrameItem::Group(g) => parcourir(&g.frame, p + Point::new(g.transform.tx, g.transform.ty), sortie),
                FrameItem::Text(t) => sortie.push(t.text.to_string()),
                _ => {}
            }
        }
    }

    /// Texte d'une lettre (`modeles/lettre.typ`), rendue sans charte ni logo, espaces normalisés.
    /// La police n'a pas les `⟦…⟧` de la pseudo-langue (ils seraient imprimés « ? ») : ils passent
    /// par `[…]` le temps du rendu.
    pub(crate) fn texte_lettre(donnees: &Value) -> String {
        let principal = "#import \"/modeles/lettre.typ\": lettre\n#lettre(json(\"/donnees.json\"))\n";
        let json = serde_json::to_string(donnees).unwrap();
        let json = json.replace('⟦', "[").replace('⟧', "]").into_bytes();
        let r = rendu::rendre(principal, vec![("/donnees.json", json)], "anvaya/essai", "2026-12-18").unwrap();
        let mut morceaux = Vec::new();
        for page in r.document.pages() {
            parcourir(&page.frame, Point::zero(), &mut morceaux);
        }
        morceaux.join(" ").replace('[', "⟦").replace(']', "⟧").split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// Le texte hors des `⟦…⟧` de la pseudo-langue.
    pub(crate) fn hors_crochets(texte: &str) -> String {
        let mut profondeur = 0usize;
        let mut sortie = String::new();
        for c in texte.chars() {
            match c {
                '⟦' => profondeur += 1,
                '⟧' => profondeur = profondeur.saturating_sub(1),
                _ if profondeur == 0 => sortie.push(c),
                _ => sortie.push(' '),
            }
        }
        sortie
    }

    /// Les textes encadrés de `⟦…⟧`, en minuscules, espaces normalisés.
    fn entre_crochets(texte: &str) -> Vec<String> {
        texte
            .split('⟦')
            .skip(1)
            .filter_map(|s| s.split_once('⟧').map(|(dedans, _)| dedans.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()))
            .collect()
    }

    fn mots(texte: &str) -> Vec<String> {
        texte.split(|c: char| !c.is_alphanumeric()).filter(|m| m.chars().any(char::is_alphabetic)).map(str::to_lowercase).collect()
    }

    /// Les mots des données d'une lettre : émetteur, destinataire, ligne légale, signature.
    pub(crate) fn donnees_lettre(d: &Value) -> Vec<String> {
        let mut textes = Vec::new();
        let mut ajouter = |v: &Value| match v {
            Value::String(t) => textes.push(t.clone()),
            Value::Array(l) => textes.extend(l.iter().filter_map(|x| x.as_str().map(String::from))),
            _ => {}
        };
        ajouter(&d["emetteur"]["nom"]);
        ajouter(&d["emetteur"]["lignes"]);
        ajouter(&d["destinataire"]["nom"]);
        ajouter(&d["destinataire"]["lignes"]);
        ajouter(&d["ligneLegale"]);
        ajouter(&d["signature"]);
        textes
    }

    /// Vérifie qu'un texte produit en pseudo-langue contient les `attendus` (encadrés de `⟦…⟧`) et
    /// qu'aucun mot ne reste hors des crochets, à part ceux des `donnees` du test.
    pub(crate) fn verifier(texte: &str, attendus: &[&str], donnees: &[String]) {
        let segments = entre_crochets(texte);
        for a in attendus {
            assert!(segments.iter().any(|s| s.contains(&a.to_lowercase())), "« {a} » absent des textes traduits de :\n{texte}");
        }
        let permis: BTreeSet<String> = donnees.iter().flat_map(|d| mots(d)).collect();
        let restes: Vec<String> = mots(&hors_crochets(texte)).into_iter().filter(|m| !permis.contains(m)).collect();
        assert!(restes.is_empty(), "textes hors de la langue du document : {restes:?}\ndans :\n{texte}");
    }
}

#[cfg(test)]
mod tests_langue {
    use super::pseudo::{donnees_lettre, texte_lettre, verifier};
    use super::*;
    use crate::db::ouvrir_en_memoire;
    use crate::reglements::model::{SaisieAffectation, SaisieReglement};
    use crate::ventes::model::SaisieLigne;
    use crate::ventes::repo::aujourd_hui;
    use crate::ventes::tests::{emettre, facture, particulier, societe_complete, taux};

    #[test]
    fn recu_de_paiement_dans_la_langue_du_client() {
        let mut conn = ouvrir_en_memoire();
        societe_complete(&conn);
        let client = particulier(&mut conn, "Dupont", None);
        let t20 = taux(&conn, 2000);
        let f = crate::ventes::repo::creer(&mut conn, facture(client, vec![SaisieLigne::libre("Travaux", 1_000, 100_00 * 100, t20)])).unwrap();
        let f = emettre(&mut conn, f.id).unwrap();
        let echeance = f.paiement.as_ref().unwrap().echeances[0].id;
        let r = crate::reglements::repo::creer(
            &mut conn,
            SaisieReglement {
                client_id: Some(client),
                date: aujourd_hui(),
                moyen: "cheque".into(),
                montant: 150_00,
                reference: Some("1234567".into()),
                banque_emettrice: Some("LCL".into()),
                affectations: vec![SaisieAffectation { echeance_id: echeance, montant: 120_00 }],
                ..Default::default()
            },
        )
        .unwrap();

        // Le français ne change pas.
        let (fr, _, nom) = donnees_recu(&conn, r.resume.id, Langue::Fr).unwrap();
        assert_eq!(fr["corps"][1], format!("Nous attestons avoir reçu de Jean Dupont la somme de 150,00\u{a0}€ le {}, par chèque n°\u{a0}1234567 (LCL).", format::date(Langue::Fr, &aujourd_hui())));
        assert_eq!(fr["conclusion"][0], "30,00\u{a0}€ restent au crédit de votre compte.");
        assert!(nom.starts_with("Reçu RG") && nom.ends_with(" - Jean Dupont.pdf"), "{nom}");

        // Pseudo-langue : chaque texte fixe passe par la langue du client.
        let (d, _, nom) = donnees_recu(&conn, r.resume.id, Langue::Pseudo).unwrap();
        assert!(nom.starts_with("⟦Reçu RG"), "{nom}");
        let texte = texte_lettre(&d);
        let mut donnees = donnees_lettre(&d);
        donnees.push(f.numero.clone().unwrap());
        donnees.push(r.resume.numero.clone());
        verifier(
            &texte,
            &["Madame, Monsieur,", "Nous attestons avoir reçu de Jean Dupont", "Ce règlement s'applique à la facture suivante", "Facture", "Date de la facture", "Montant réglé", "Total réglé", "30,00 € restent au crédit", "Nous vous remercions", "Reçu de paiement n°", "Objet :", "Lyon, le", "Page"],
            &donnees,
        );
    }
}
