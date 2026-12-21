//! Textes et lettres de relance : variables remplacées, tableau des factures en retard, pénalités,
//! lettre (`modeles/lettre.typ`), aperçu d'une proposition, impression de plusieurs lettres
//! ensemble (`modeles/lettres.typ`).

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Value};

use super::model::{NiveauRelance, ParametresRelances, Proposition};
use super::parametres::variables;
use super::propositions::numero_avec_nature;
use crate::commun::{format, textes};
use crate::email::modeles::resoudre_avec;
use crate::error::{AppError, Resultat};
use crate::i18n::{langue_interface, Langue};
use crate::impression::donnees::{emetteur_imprime, iban_lisible, ligne_legale};
use crate::impression::emetteur::{self, EmetteurFige};
use crate::impression::libelles::{langue_typst, libelles};
use crate::impression::pieces::{self, PdfPiece, TypePiece};
use crate::impression::{fichiers, rendu};
use crate::reglements::impression::{colonne, langue_client, lieu_date, rendre, Tableau, Total};
use crate::reglements::model::NatureEcheance;
use crate::tr;

/// Place du tableau des factures dans le texte d'une lettre.
const MARQUE_TABLEAU: &str = "\u{1}TABLEAU\u{1}";

/// Textes d'une relance, variables remplacées.
#[derive(Debug, Clone)]
pub struct TextesRelance {
    /// Langue de la relance : celle du client (enregistrée sur la relance faite).
    pub langue: Langue,
    pub objet_lettre: String,
    /// Paragraphes avant le tableau, puis après.
    pub avant: Vec<String>,
    pub apres: Vec<String>,
    pub objet_email: String,
    pub corps_email: String,
    /// La lettre en texte (le tableau en liste) : ce qui est figé sur la relance.
    pub lettre_texte: String,
}

/// Formule d'une lettre dans `langue` : « Monsieur, », « Madame, », sinon « Madame, Monsieur, ».
pub(crate) fn formule_lettre(conn: &Connection, client: i64, langue: Langue) -> Resultat<String> {
    let civilite: Option<(Option<String>, String)> =
        conn.query_row("SELECT civilite, type FROM clients WHERE id = ?1", [client], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    Ok(match civilite {
        Some((Some(c), t)) if t == "particulier" && c == "M." => tr!(langue, sens = "formule d'appel d'une lettre"; "Monsieur,"),
        Some((Some(c), t)) if t == "particulier" && c == "Mme" => tr!(langue, sens = "formule d'appel d'une lettre"; "Madame,"), // i18n-ignorer : donnée (civilité)
        _ => crate::email::envoi::formule_sans_nom(langue),
    })
}

/// Les factures en retard, une par ligne (variable `{liste_factures}`, `{tableau}` d'un email).
fn liste_factures(prop: &Proposition, langue: Langue) -> String {
    prop.echeances
        .iter()
        .map(|e| {
            let (numero, date, echeance, reste) =
                (e.numero.clone().unwrap_or_default(), format::date(langue, &e.date_document), format::date(langue, &e.date_echeance), format::euros(langue, e.reste));
            match e.nature {
                NatureEcheance::Net => tr!(langue;
                    "- Facture {numero} du {date}, échue le {echeance} : {reste} restant dû",
                    numero = numero, date = date, echeance = echeance, reste = reste),
                NatureEcheance::Retenue => tr!(langue;
                    "- Facture {numero} du {date} (retenue de garantie), échue le {echeance} : {reste} restant dû",
                    numero = numero, date = date, echeance = echeance, reste = reste),
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn paragraphe_penalites(prop: &Proposition, p: &ParametresRelances, langue: Langue) -> String {
    let taux = format::pourcent(langue, p.taux_penalites);
    let (penalites, indemnites) = (format::euros(langue, prop.penalites), format::euros(langue, prop.indemnites));
    match (prop.penalites > 0, prop.indemnites > 0) {
        (true, true) => tr!(langue;
            "Ce montant comprend {penalites} de pénalités de retard au taux annuel de {taux} (art. L441-10 du Code de commerce) et {indemnites} d'indemnité forfaitaire pour frais de recouvrement, 40 € par facture (art. D441-5).",
            penalites = penalites, taux = taux, indemnites = indemnites),
        (true, false) => tr!(langue;
            "Ce montant comprend {penalites} de pénalités de retard au taux annuel de {taux} (art. L441-10 du Code de commerce).",
            penalites = penalites, taux = taux),
        (false, true) => tr!(langue;
            "Ce montant comprend {indemnites} d'indemnité forfaitaire pour frais de recouvrement, 40 € par facture (art. D441-5 du Code de commerce).",
            indemnites = indemnites),
        (false, false) => String::new(),
    }
}

fn valeurs(conn: &Connection, prop: &Proposition, p: &ParametresRelances, e: &EmetteurFige, langue: Langue) -> Resultat<HashMap<&'static str, String>> {
    let s = &e.societe;
    let mut v: HashMap<&'static str, String> = HashMap::new();
    let entreprise = s.nom_commercial.clone().unwrap_or_else(|| e.nom_legal.clone());
    v.insert("client", prop.client_nom.clone());
    v.insert("code_client", prop.client_code.clone());
    v.insert("entreprise", entreprise);
    v.insert("liste_factures", liste_factures(prop, langue));
    let factures: std::collections::BTreeSet<i64> = prop.echeances.iter().map(|x| x.document_id).collect();
    v.insert("nombre_factures", factures.len().to_string());
    v.insert("montant_du", format::euros(langue, prop.total_du));
    v.insert("plus_ancienne_echeance", prop.echeances.iter().map(|x| x.date_echeance.clone()).min().map(|d| format::date(langue, &d)).unwrap_or_default());
    v.insert("jours_retard", prop.echeances.iter().map(|x| x.jours_retard).max().unwrap_or(0).to_string());
    v.insert("penalites", format::euros(langue, prop.penalites));
    v.insert("taux_penalites", format::pourcent(langue, p.taux_penalites));
    v.insert("indemnite", format::euros(langue, prop.indemnites));
    v.insert("paragraphe_penalites", paragraphe_penalites(prop, p, langue));
    v.insert("total_reclame", format::euros(langue, prop.total_reclame));
    v.insert("date_limite", format::date(langue, &prop.date_limite));
    let iban = crate::parametres::banques::par_defaut(conn)?.and_then(|b| b.iban).map(|i| iban_lisible(&i)).unwrap_or_default();
    v.insert("iban", iban);
    v.insert("telephone", s.telephone.clone().unwrap_or_default());
    v.insert("email", s.email.clone().unwrap_or_default());
    v.insert("signature", signature_email(conn, e, langue)?);
    Ok(v)
}

/// Signature des réglages email dans `langue`, avec ses propres variables (entreprise, téléphone,
/// email, site web).
pub(crate) fn signature_email(conn: &Connection, e: &EmetteurFige, langue: Langue) -> Resultat<String> {
    let s = &e.societe;
    let signature: String = conn.query_row("SELECT signature FROM parametres_email WHERE id = 1", [], |r| r.get(0)).optional()?.unwrap_or_default();
    let signature = textes::traduit(conn, "parametres_email", 1, "signature", langue, &signature);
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

/// Textes de la relance d'une proposition au niveau `n`, dans la langue du client.
pub fn textes(conn: &Connection, prop: &Proposition, n: &NiveauRelance, p: &ParametresRelances, e: &EmetteurFige) -> Resultat<TextesRelance> {
    textes_dans(conn, prop, n, p, e, langue_client(conn, prop.client_id)?)
}

/// Textes de la relance dans `langue`. Les textes du niveau (objet, corps de la lettre et de
/// l'email) sont pris dans leur traduction, sinon en français.
pub(crate) fn textes_dans(conn: &Connection, prop: &Proposition, n: &NiveauRelance, p: &ParametresRelances, e: &EmetteurFige, langue: Langue) -> Resultat<TextesRelance> {
    let mut v = valeurs(conn, prop, p, e, langue)?;
    let texte = |champ: &str, francais: &str| textes::traduit(conn, "niveaux_relance", n.niveau, champ, langue, francais);
    let (objet_lettre, corps_lettre) = (texte("objet_lettre", &n.objet_lettre), texte("corps_lettre", &n.corps_lettre));
    let (objet_email, corps_email) = (texte("objet_email", &n.objet_email), texte("corps_email", &n.corps_email));
    let liste = v["liste_factures"].clone();
    let variables = variables();

    // Lettre : le tableau à sa place (ou après le texte), la formule de courrier.
    v.insert("formule", formule_lettre(conn, prop.client_id, langue)?);
    v.insert("tableau", MARQUE_TABLEAU.to_string());
    let corps = resoudre_avec(&corps_lettre, &v, &variables);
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
    let objet_lettre = resoudre_avec(&objet_lettre, &v, &variables).trim().to_string();
    v.insert("tableau", liste.clone());
    let lettre_texte = paragraphes(&resoudre_avec(&corps_lettre, &v, &variables)).join("\n\n");

    // Email : la formule d'appel d'un email, la liste des factures en texte.
    let contact: Option<i64> = conn
        .query_row("SELECT id FROM contacts WHERE client_id = ?1 AND principal = 1", [prop.client_id], |r| r.get(0))
        .optional()?;
    v.insert("formule", crate::email::envoi::formule_client(conn, prop.client_id, contact, langue)?);
    let objet_email = resoudre_avec(&objet_email, &v, &variables).trim().to_string();
    // Paragraphes vides retirés (pénalités absentes), le reste du texte tel quel.
    let corps_email = resoudre_avec(&corps_email, &v, &variables)
        .replace("\r\n", "\n")
        .split("\n\n")
        .map(|p| p.trim_end())
        .filter(|p| !p.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    Ok(TextesRelance { langue, objet_lettre, avant, apres, objet_email, corps_email, lettre_texte })
}

/// Tableau des factures en retard de la lettre, avec les pénalités et le total réclamé.
fn tableau(prop: &Proposition, p: &ParametresRelances, langue: Langue) -> Tableau {
    let euros = |centimes: i64| format::euros_imprime(langue, centimes);
    let date = |iso: &str| format::date(langue, iso);
    let mut totaux = vec![Total {
        libelle: tr!(langue, sens = "colonne ou total d'une lettre de relance"; "Restant dû"),
        montant: euros(prop.total_du),
        fort: prop.penalites + prop.indemnites == 0,
    }];
    if prop.penalites > 0 {
        totaux.push(Total {
            libelle: tr!(langue; "Pénalités de retard ({taux} l'an)", taux = format::pourcent(langue, p.taux_penalites)),
            montant: euros(prop.penalites),
            fort: false,
        });
    }
    if prop.indemnites > 0 {
        totaux.push(Total { libelle: tr!(langue; "Indemnité forfaitaire de recouvrement"), montant: euros(prop.indemnites), fort: false });
    }
    if prop.penalites + prop.indemnites > 0 {
        totaux.push(Total { libelle: tr!(langue; "Total réclamé"), montant: euros(prop.total_reclame), fort: true });
    }
    Tableau {
        colonnes: vec![
            colonne(tr!(langue, sens = "colonne d'une lettre de relance"; "Facture"), None, false),
            colonne(tr!(langue, sens = "colonne d'une lettre de relance"; "Date"), Some(19.0), false),
            colonne(tr!(langue, sens = "échéance (date)"; "Échéance"), Some(19.0), false),
            colonne(tr!(langue, sens = "colonne d'une lettre de relance"; "Montant"), Some(23.0), true),
            colonne(tr!(langue, sens = "colonne d'une lettre de relance, montant déjà payé"; "Réglé"), Some(22.0), true),
            colonne(tr!(langue, sens = "colonne ou total d'une lettre de relance"; "Restant dû"), Some(23.0), true),
            colonne(tr!(langue, sens = "colonne d'une lettre de relance"; "Retard"), Some(15.0), true),
        ],
        lignes: prop
            .echeances
            .iter()
            .map(|e| {
                vec![
                    numero_avec_nature(langue, &e.numero.clone().unwrap_or_default(), e.nature),
                    date(&e.date_document),
                    date(&e.date_echeance),
                    euros(e.montant),
                    euros(e.regle),
                    euros(e.reste),
                    tr!(langue; "{jours} j", jours = e.jours_retard),
                ]
            })
            .collect(),
        totaux,
        pied: None,
    }
}

/// Données de la lettre (modeles/lettre.typ), dans la langue des textes `t`. `numero` : vide
/// pour un aperçu.
pub fn donnees_lettre(
    conn: &Connection,
    prop: &Proposition,
    n: &NiveauRelance,
    p: &ParametresRelances,
    t: &TextesRelance,
    numero: Option<&str>,
    jour: &str,
) -> Resultat<Value> {
    let langue = t.langue;
    let e = emetteur::actuel(conn)?;
    let infos = crate::ventes::repo::infos_client(conn, prop.client_id)?;
    let adresse: Vec<String> = infos
        .adresses
        .iter()
        .find(|a| Some(a.id) == infos.adresse_facturation_id)
        .or_else(|| infos.adresses.first())
        .map(|a| a.texte.lines().map(str::trim).filter(|l| !l.is_empty() && *l != prop.client_nom.trim()).map(String::from).collect())
        .unwrap_or_default();
    let imprime = emetteur_imprime(langue, &e, None);
    let reference = numero.map(|x| tr!(langue; "Notre référence : {reference}", reference = x));
    Ok(json!({
        "langue": langue_typst(langue),
        "libelles": libelles(langue),
        "rappel": match numero {
            Some(x) => tr!(langue; "Relance {numero}", numero = x),
            None => tr!(langue; "Relance (aperçu)"),
        },
        "filigrane": if numero.is_none() { Value::from(tr!(langue, sens = "filigrane d'un PDF"; "APERÇU")) } else { Value::Null },
        "ligneLegale": ligne_legale(langue, &e),
        "signature": [imprime.nom.clone()],
        "emetteur": imprime,
        "destinataire": { "nom": prop.client_nom, "lignes": adresse },
        "lieuDate": lieu_date(&e, jour, langue),
        "mention": if n.recommande { Value::from(tr!(langue; "Lettre recommandée avec accusé de réception")) } else { Value::Null },
        "reference": reference,
        "objet": t.objet_lettre,
        "corps": t.avant,
        "tableau": tableau(prop, p, langue),
        "conclusion": t.apres,
    }))
}

/// PDF d'une lettre à partir de ses données.
pub fn rendre_lettre(conn: &Connection, donnees: Value, ident: &str, date: &str, langue: Langue) -> Resultat<(Vec<u8>, Vec<String>)> {
    rendre(conn, "lettre", donnees, ident, date, langue)
}

/// PDF d'une relance faite : l'original archivé (lettre ou email) ; une relance par téléphone n'en a pas.
pub fn pdf_relance(conn: &Connection, id: i64) -> Resultat<PdfPiece> {
    let (numero, date, canal, client, langue): (String, String, String, String, Langue) = conn
        .query_row(
            &format!(
                "SELECT r.numero, r.date, r.canal, {}, r.langue FROM relances r JOIN clients c ON c.id = r.client_id WHERE r.id = ?1",
                crate::reglements::statut::nom_client_sql("c")
            ),
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Relance introuvable.")))?;
    if canal == "telephone" {
        return Err(AppError::validation("id", tr!("Une relance par téléphone n'a pas de lettre.")));
    }
    let octets = pieces::original(conn, TypePiece::Relance, id)?.ok_or_else(|| AppError::validation("id", tr!("La lettre de cette relance n'a pas été archivée.")))?;
    Ok(PdfPiece {
        octets,
        nom: nom_lettre(langue, &numero, &client),
        fige: true,
        avertissements: Vec::new(),
        annee: date.get(0..4).unwrap_or("0000").to_string(),
    })
}

/// Nom du PDF d'une lettre de relance, dans la langue de la relance.
pub fn nom_lettre(langue: Langue, numero: &str, client: &str) -> String {
    fichiers::nom_propre(&tr!(langue, sens = "nom du fichier d'une lettre de relance"; "Relance {numero} - {client}", numero = numero, client = client))
}

/// Plusieurs lettres de relance dans un seul PDF, pour les imprimer ensemble. Chaque lettre est
/// réimprimée depuis ses données figées, dans sa langue ; la page commune (titre du PDF) est dans
/// la langue de l'interface.
pub fn imprimer(conn: &Connection, ids: &[i64]) -> Resultat<Vec<u8>> {
    let mut lettres = Vec::new();
    for id in ids {
        let donnees: Option<String> = conn.query_row("SELECT donnees FROM relances WHERE id = ?1 AND canal = 'lettre'", [id], |r| r.get(0)).optional()?.flatten();
        if let Some(d) = donnees {
            lettres.push(serde_json::from_str::<Value>(&d).map_err(|e| AppError::base(e.to_string()))?);
        }
    }
    if lettres.is_empty() {
        return Err(AppError::validation("ids", tr!("Aucune lettre à imprimer.")));
    }
    let e = emetteur::actuel(conn)?;
    // La charte d'impression (couleur, texte et labels du pied) vaut pour toutes les lettres.
    let langue = langue_interface();
    let habillage = crate::impression::modeles::habillage_charte(conn, langue)?;
    let page = json!({
        "langue": langue_typst(langue),
        "libelles": libelles(langue),
        "rappel": tr!("Lettres de relance ({nombre})", nombre = lettres.len()),
        "filigrane": Value::Null,
        "ligneLegale": ligne_legale(langue, &e),
        "emetteur": emetteur_imprime(langue, &e, None),
        "sansPagination": true,
        "style": habillage.style,
    });
    let mut page = page;
    crate::conformite::impression::marquer_essai(conn, langue, &mut page)?;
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

#[cfg(test)]
mod tests_langue {
    use super::*;
    use crate::db::ouvrir_en_memoire;
    use crate::reglements::impression::pseudo::{donnees_lettre as mots_des_donnees, hors_crochets, texte_lettre, verifier};
    use crate::relances::{parametres, propositions};
    use crate::ventes::model::SaisieLigne;
    use crate::ventes::repo::aujourd_hui;
    use crate::ventes::tests::{emettre, entreprise, facture, societe_complete, taux};

    #[test]
    fn lettre_et_email_de_relance_dans_la_langue_du_client() {
        let mut conn = ouvrir_en_memoire();
        societe_complete(&conn);
        let hotel = entreprise(&mut conn, "Hôtel du Lac", None);
        let t20 = taux(&conn, 2000);
        let f = crate::ventes::repo::creer(&mut conn, facture(hotel, vec![SaisieLigne::libre("Travaux", 1_000, 500_00 * 100, t20)])).unwrap();
        let f = emettre(&mut conn, f.id).unwrap();
        let jour = propositions::plus_jours(&aujourd_hui(), 40);
        let prop = propositions::pour_client(&conn, &jour, hotel, Some(3)).unwrap();
        let p = parametres::lire(&conn).unwrap();
        let e = emetteur::actuel(&conn).unwrap();
        let mut n = parametres::niveau(&conn, 3).unwrap();

        // Le français ne change pas.
        let t = textes_dans(&conn, &prop, &n, &p, &e, Langue::Fr).unwrap();
        assert!(t.apres.iter().any(|x| x.contains("pénalités de retard au taux annuel de 8,25 % (art. L441-10 du Code de commerce)")));
        assert!(t.lettre_texte.contains(&format!("- Facture {} du {}, échue le", f.numero.as_deref().unwrap(), format::date(Langue::Fr, &f.date))), "{}", t.lettre_texte);

        // Les textes du niveau, configurables (étape 4d) : sans traduction, la pseudo-langue encadre
        // le français ; une traduction enregistrée est prise dans sa langue.
        let t = textes_dans(&conn, &prop, &n, &p, &e, Langue::Pseudo).unwrap();
        assert!(t.objet_lettre.starts_with('⟦') && t.objet_email.starts_with('⟦'), "{} / {}", t.objet_lettre, t.objet_email);
        assert!(t.avant.first().is_some_and(|x| x.starts_with('⟦')) && t.corps_email.starts_with('⟦'), "{:?}\n{}", t.avant, t.corps_email);
        let signature = crate::email::modeles::resoudre(&crate::i18n::pseudo("L'équipe de {entreprise}"), &HashMap::from([("entreprise", e.societe.nom_commercial.clone().unwrap_or_else(|| e.nom_legal.clone()))]));
        conn.execute("INSERT OR REPLACE INTO parametres_email (id, signature) VALUES (1, 'L''équipe de {entreprise}')", []).unwrap();
        assert_eq!(signature_email(&conn, &e, Langue::Pseudo).unwrap(), signature);
        crate::commun::textes::enregistrer(
            &mut conn,
            "niveaux_relance",
            3,
            vec![crate::commun::textes::TexteTraduit { champ: "objet_email".into(), langue: "en-GB".into(), texte: "Final reminder: {montant_du}".into() }],
        )
        .unwrap();
        let t = textes_dans(&conn, &prop, &n, &p, &e, Langue::EnGb).unwrap();
        assert_eq!(t.objet_email, format!("Final reminder: {}", format::euros(Langue::EnGb, prop.total_du)));

        // Les textes du niveau réduits à leurs variables :
        // tout ce qui reste vient d'anvaya et doit passer par la langue du client.
        n.objet_lettre = "{montant_du}".into();
        n.corps_lettre = "{formule}\n\n{tableau}\n\n{paragraphe_penalites}".into();
        n.objet_email = "{total_reclame}".into();
        n.corps_email = "{formule}\n\n{liste_factures}\n\n{paragraphe_penalites}".into();
        let t = textes_dans(&conn, &prop, &n, &p, &e, Langue::Pseudo).unwrap();
        let numeros = vec![f.numero.clone().unwrap(), "R2026-0001".to_string()];

        // La lettre, puis son aperçu.
        let d = donnees_lettre(&conn, &prop, &n, &p, &t, Some("R2026-0001"), &jour).unwrap();
        let mut donnees = mots_des_donnees(&d);
        donnees.extend(numeros.iter().cloned());
        verifier(
            &texte_lettre(&d),
            &[
                "Madame, Monsieur,", "Notre référence : R2026-0001", "Lettre recommandée avec accusé de réception", "Ce montant comprend", "Facture", "Date",
                "Échéance", "Montant", "Réglé", "Restant dû", "Retard", "40 j", "Pénalités de retard (8,25 % l'an)", "Indemnité forfaitaire de recouvrement",
                "Total réclamé", "Objet :", "Lyon, le", "Page",
            ],
            &donnees,
        );
        let apercu = donnees_lettre(&conn, &prop, &n, &p, &t, None, &jour).unwrap();
        assert!(apercu["filigrane"].as_str().unwrap().starts_with("⟦APERÇU"));
        assert!(apercu["rappel"].as_str().unwrap().starts_with("⟦Relance (aperçu)"));
        assert!(nom_lettre(Langue::Pseudo, "R2026-0001", "Hôtel du Lac").starts_with("⟦Relance R2026-0001 - Hôtel du Lac"));

        // L'e-mail : formule d'appel, liste des factures, pénalités.
        for a in ["⟦Madame, Monsieur,", "⟦- Facture ", "⟦Ce montant comprend"] {
            assert!(t.corps_email.contains(a), "« {a} » absent de :\n{}", t.corps_email);
        }
        let hors = hors_crochets(&t.corps_email);
        let restes: Vec<&str> = hors
            .split(|c: char| !c.is_alphanumeric())
            .filter(|m| m.chars().any(char::is_alphabetic))
            .filter(|m| !numeros.iter().any(|x| x.contains(m)))
            .collect();
        assert!(restes.is_empty(), "textes hors de la langue du client : {restes:?}\n{}", t.corps_email);
        assert!(!t.objet_email.is_empty());
    }
}
