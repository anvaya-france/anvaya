//! Modèles d'email (Paramètres › Modèles d'email) et variables remplacées à l'envoi :
//! « Facture {numero} – {entreprise} » → « Facture FA2026-0001 – Atelier du Chêne ».

use std::collections::HashMap;

use rusqlite::{named_params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::commun::saisie::texte;
use crate::commun::textes::traduit;
use crate::error::{AppError, Resultat};
use crate::i18n::Langue;
use crate::tr;

/// Variables des modèles et leur description (affichée dans Paramètres › Modèles d'email).
pub fn variables() -> Vec<(&'static str, String)> {
    vec![
        ("type_document", tr!("Type du document (devis, facture…)")),
        ("numero", tr!("Numéro du document")),
        ("date", tr!("Date du document")),
        ("objet", tr!("Objet du document")),
        ("reference_client", tr!("Référence donnée par le client")),
        ("total_ht", tr!("Total HT")),
        ("total_ttc", tr!("Total TTC")),
        ("net_a_payer", tr!("Net à payer (après retenue de garantie)")),
        ("echeance", tr!("Date d'échéance (facture)")),
        ("validite", tr!("Fin de validité (devis)")),
        ("client", tr!("Nom du client")),
        ("code_client", tr!("Code du client")),
        ("contact", tr!("Nom du contact")),
        ("formule", tr!("Formule d'appel : « Bonjour Madame Roux, » ou « Madame, Monsieur, »")),
        ("entreprise", tr!("Nom de votre entreprise")),
        ("telephone", tr!("Téléphone de l'entreprise")),
        ("email", tr!("Email de l'entreprise")),
        ("site_web", tr!("Site web de l'entreprise")),
        ("commercial", tr!("Nom du commercial")),
        ("signature", tr!("Signature des réglages email")),
        ("fournisseur", tr!("Nom du fournisseur (demande de prix, commande fournisseur)")),
        ("notre_numero_client", tr!("Notre numéro de client chez le fournisseur")),
        ("livraison", tr!("Date de livraison souhaitée (commande fournisseur)")),
    ]
}

/// Types de documents d'un modèle.
pub const TYPES: &[&str] = &["devis", "commande_client", "bon_livraison", "facture", "avoir", "demande_prix", "commande_fournisseur"];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModeleEmail {
    #[serde(default)]
    pub id: Option<i64>,
    pub nom: String,
    /// Vide : pour tous les documents.
    pub type_document: Option<String>,
    pub objet: String,
    /// Objet dans la langue de l'interface (liste des modèles) : sa traduction si elle existe.
    /// Ignoré à l'enregistrement.
    #[serde(default)]
    pub objet_affiche: String,
    pub corps: String,
    #[serde(default)]
    pub par_defaut: bool,
    #[serde(default = "vrai")]
    pub actif: bool,
    #[serde(default)]
    pub ordre: i64,
}

fn vrai() -> bool {
    true
}

fn erreur<T>(champ: &str, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

/// Découpe un texte en morceaux littéraux et variables ; refuse une variable inconnue ou une
/// accolade non fermée.
fn morceaux(texte: &str) -> Result<Vec<(bool, &str)>, String> {
    morceaux_avec(texte, &variables())
}

/// Comme `morceaux`, avec une autre liste de variables (relances, relevés : phase 6).
fn morceaux_avec<'a, D>(texte: &'a str, variables: &[(&str, D)]) -> Result<Vec<(bool, &'a str)>, String> {
    let mut sortie = Vec::new();
    let mut reste = texte;
    while let Some(debut) = reste.find('{') {
        sortie.push((false, &reste[..debut]));
        let apres = &reste[debut + 1..];
        let Some(fin) = apres.find('}') else {
            return Err(tr!("Accolade « { » non fermée."));
        };
        let nom = &apres[..fin];
        if !variables.iter().any(|(v, _)| *v == nom) {
            return Err(tr!("Variable inconnue : {variable}.", variable = format!("{{{nom}}}")));
        }
        sortie.push((true, nom));
        reste = &apres[fin + 1..];
    }
    sortie.push((false, reste));
    Ok(sortie)
}

/// Vérifie qu'un texte n'utilise que des variables connues.
pub fn verifier(texte: &str, champ: &str) -> Resultat<()> {
    morceaux(texte).map(|_| ()).map_err(|m| AppError::validation(champ, m))
}

/// Vérifie un texte qui utilise une autre liste de variables (relances, relevés).
pub fn verifier_avec<D>(texte: &str, champ: &str, variables: &[(&str, D)]) -> Resultat<()> {
    morceaux_avec(texte, variables).map(|_| ()).map_err(|m| AppError::validation(champ, m))
}

/// Remplace les variables d'une autre liste ; une variable sans valeur disparaît.
pub fn resoudre_avec<D>(texte: &str, valeurs: &HashMap<&str, String>, variables: &[(&str, D)]) -> String {
    match morceaux_avec(texte, variables) {
        Ok(m) => m.into_iter().map(|(variable, t)| if variable { valeurs.get(t).cloned().unwrap_or_default() } else { t.to_string() }).collect(),
        Err(_) => texte.to_string(),
    }
}

/// Remplace les variables ; une variable sans valeur disparaît.
pub fn resoudre(texte: &str, valeurs: &HashMap<&str, String>) -> String {
    match morceaux(texte) {
        Ok(m) => m.into_iter().map(|(variable, t)| if variable { valeurs.get(t).cloned().unwrap_or_default() } else { t.to_string() }).collect(),
        Err(_) => texte.to_string(),
    }
}

const COLONNES: &str = "id, nom, type_document, objet, corps, par_defaut, actif, ordre";

fn modele(r: &rusqlite::Row<'_>) -> rusqlite::Result<ModeleEmail> {
    Ok(ModeleEmail {
        id: r.get(0)?,
        nom: r.get(1)?,
        type_document: r.get(2)?,
        objet_affiche: r.get(3)?,
        objet: r.get(3)?,
        corps: r.get(4)?,
        par_defaut: r.get(5)?,
        actif: r.get(6)?,
        ordre: r.get(7)?,
    })
}

/// Les modèles, objets affichés dans `langue` (celle de l'interface).
pub fn lister(conn: &Connection, langue: Langue) -> Resultat<Vec<ModeleEmail>> {
    let mut stmt = conn.prepare(&format!("SELECT {COLONNES} FROM modeles_email ORDER BY ordre, nom"))?;
    let liste = stmt.query_map([], modele)?.collect::<rusqlite::Result<Vec<ModeleEmail>>>()?;
    Ok(liste
        .into_iter()
        .map(|m| ModeleEmail { objet_affiche: traduit(conn, "modeles_email", m.id.unwrap_or_default(), "objet", langue, &m.objet), ..m })
        .collect())
}

/// Modèles actifs utilisables pour un type de document, le modèle par défaut d'abord.
pub fn du_type(conn: &Connection, type_document: &str) -> Resultat<Vec<ModeleEmail>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLONNES} FROM modeles_email
          WHERE actif = 1 AND (type_document = ?1 OR type_document IS NULL)
          ORDER BY par_defaut DESC, type_document IS NULL, ordre, nom"
    ))?;
    let liste = stmt.query_map([type_document], modele)?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

pub fn lire(conn: &Connection, id: i64) -> Resultat<Option<ModeleEmail>> {
    Ok(conn.query_row(&format!("SELECT {COLONNES} FROM modeles_email WHERE id = ?1"), [id], modele).optional()?)
}

pub fn enregistrer(conn: &mut Connection, saisie: ModeleEmail) -> Resultat<i64> {
    let Some(nom) = texte(Some(saisie.nom)) else {
        return erreur("nom", tr!(sens = "modèle de document"; "Le nom du modèle est obligatoire."));
    };
    let type_document = texte(saisie.type_document);
    if let Some(t) = &type_document {
        if !TYPES.contains(&t.as_str()) {
            return erreur("typeDocument", tr!("Type de document inconnu."));
        }
    }
    let objet = saisie.objet.trim().to_string();
    if objet.is_empty() {
        return erreur("objet", tr!("L'objet est obligatoire."));
    }
    if saisie.corps.trim().is_empty() {
        return erreur("corps", tr!("Le message est obligatoire."));
    }
    verifier(&objet, "objet")?;
    verifier(&saisie.corps, "corps")?;
    let par_defaut = saisie.par_defaut && saisie.actif;
    let tx = conn.transaction()?;
    if par_defaut {
        tx.execute(
            "UPDATE modeles_email SET par_defaut = 0 WHERE coalesce(type_document, '') = coalesce(?1, '') AND id IS NOT ?2",
            rusqlite::params![type_document, saisie.id],
        )?;
    }
    let valeurs = named_params! {
        ":nom": nom, ":type": type_document, ":objet": objet, ":corps": saisie.corps.trim_end(),
        ":defaut": par_defaut, ":actif": saisie.actif,
    };
    let id = match saisie.id {
        Some(id) => {
            let mut avec_id: Vec<(&str, &dyn rusqlite::ToSql)> = valeurs.to_vec();
            avec_id.push((":id", &id));
            let n = tx.execute(
                "UPDATE modeles_email SET nom = :nom, type_document = :type, objet = :objet, corps = :corps,
                        par_defaut = :defaut, actif = :actif WHERE id = :id",
                avec_id.as_slice(),
            )?;
            if n == 0 {
                return erreur("id", tr!("Modèle introuvable."));
            }
            id
        }
        None => {
            tx.execute(
                "INSERT INTO modeles_email (nom, type_document, objet, corps, par_defaut, actif, ordre)
                 VALUES (:nom, :type, :objet, :corps, :defaut, :actif, (SELECT coalesce(max(ordre), 0) + 1 FROM modeles_email))",
                valeurs,
            )?;
            tx.last_insert_rowid()
        }
    };
    tx.commit()?;
    Ok(id)
}

pub fn supprimer(conn: &Connection, id: i64) -> Resultat<()> {
    if conn.execute("DELETE FROM modeles_email WHERE id = ?1", [id])? == 0 {
        return erreur("id", tr!("Modèle introuvable."));
    }
    Ok(())
}
