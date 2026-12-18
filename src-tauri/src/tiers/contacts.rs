//! Contacts des clients (personnes morales) et des fournisseurs.
//!
//! Un seul contact principal par tiers. L'enregistrement conserve les identifiants :
//! les documents (phase 4) pourront désigner un contact.

use std::collections::HashSet;

use rusqlite::{named_params, Connection, Row, Transaction};
use serde::{Deserialize, Serialize};
use tauri::State;

use super::{Civilite, Proprietaire, TypeTiers};
use crate::tr;
use crate::commun::identifiants::email_valide;
use crate::commun::saisie::{email, texte};
use crate::db::Db;
use crate::error::{AppError, Resultat};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Contact {
    #[serde(default)]
    pub id: Option<i64>,
    pub civilite: Option<Civilite>,
    pub nom: Option<String>,
    pub prenom: Option<String>,
    pub fonction: Option<String>,
    pub service: Option<String>,
    pub email: Option<String>,
    pub telephone: Option<String>,
    pub mobile: Option<String>,
    #[serde(default)]
    pub principal: bool,
}

/// Ligne des listes « Liste des contacts » et « Liste des contacts fournisseurs ».
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContactResume {
    pub id: i64,
    pub proprietaire_id: i64,
    pub proprietaire_code: String,
    pub proprietaire_nom: String,
    pub proprietaire_archive: bool,
    pub civilite: Option<Civilite>,
    pub nom: String,
    pub prenom: Option<String>,
    pub fonction: Option<String>,
    pub service: Option<String>,
    pub email: Option<String>,
    pub telephone: Option<String>,
    pub mobile: Option<String>,
    pub principal: bool,
}

// ---------------------------------------------------------------------------
// Nettoyage et validation
// ---------------------------------------------------------------------------

fn nettoyer_un(mut ct: Contact) -> Contact {
    // « M. et Mme » n'a pas de sens pour une personne à contacter.
    ct.civilite = ct.civilite.filter(|c| *c != Civilite::MonsieurEtMadame);
    ct.nom = texte(ct.nom);
    ct.prenom = texte(ct.prenom);
    ct.fonction = texte(ct.fonction);
    ct.service = texte(ct.service);
    ct.email = email(ct.email);
    ct.telephone = texte(ct.telephone);
    ct.mobile = texte(ct.mobile);
    ct
}

fn est_vide(ct: &Contact) -> bool {
    ct.nom.is_none()
        && ct.prenom.is_none()
        && ct.fonction.is_none()
        && ct.service.is_none()
        && ct.email.is_none()
        && ct.telephone.is_none()
        && ct.mobile.is_none()
}

/// Contacts nettoyés : lignes vides retirées, exactement un contact principal.
pub fn nettoyer(contacts: Vec<Contact>) -> Vec<Contact> {
    let mut liste: Vec<Contact> = contacts.into_iter().map(nettoyer_un).filter(|ct| !est_vide(ct)).collect();
    let principal = liste.iter().position(|ct| ct.principal).unwrap_or(0);
    for (i, ct) in liste.iter_mut().enumerate() {
        ct.principal = i == principal;
    }
    liste
}

/// Champs en erreur : `contacts.<i>.nom`, `contacts.<i>.email`.
pub fn valider(contacts: &[Contact]) -> Resultat<()> {
    for (i, ct) in contacts.iter().enumerate() {
        if ct.nom.is_none() {
            return Err(AppError::validation(format!("contacts.{i}.nom"), tr!("Le nom du contact est obligatoire.")));
        }
        if let Some(e) = &ct.email {
            if !email_valide(e) {
                return Err(AppError::validation(format!("contacts.{i}.email"), tr!("Adresse email invalide.")));
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Lecture et enregistrement
// ---------------------------------------------------------------------------

const COLONNES: &str = "id, civilite, nom, prenom, fonction, service, email, telephone, mobile, principal";

fn ligne(r: &Row<'_>) -> rusqlite::Result<Contact> {
    Ok(Contact {
        id: r.get(0)?,
        civilite: r.get(1)?,
        nom: r.get(2)?,
        prenom: r.get(3)?,
        fonction: r.get(4)?,
        service: r.get(5)?,
        email: r.get(6)?,
        telephone: r.get(7)?,
        mobile: r.get(8)?,
        principal: r.get(9)?,
    })
}

/// Contacts d'un tiers, dans l'ordre de création.
pub fn lire(conn: &Connection, proprietaire: Proprietaire) -> Resultat<Vec<Contact>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLONNES} FROM contacts WHERE {} = ?1 ORDER BY id",
        proprietaire.colonne()
    ))?;
    let liste = stmt
        .query_map([proprietaire.id()], ligne)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

/// Enregistre les contacts d'un tiers (déjà nettoyés et validés), en conservant les
/// identifiants des contacts gardés. Un contact d'un autre tiers est refusé.
pub fn enregistrer(tx: &Transaction<'_>, proprietaire: Proprietaire, contacts: &[Contact]) -> Resultat<()> {
    let col = proprietaire.colonne();
    let tiers = proprietaire.id();
    let mut stmt = tx.prepare(&format!("SELECT id FROM contacts WHERE {col} = ?1"))?;
    let existants: HashSet<i64> = stmt
        .query_map([tiers], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    drop(stmt);
    for (i, ct) in contacts.iter().enumerate() {
        if let Some(id) = ct.id {
            if !existants.contains(&id) {
                return Err(AppError::validation(format!("contacts.{i}"), tr!("Ce contact n'appartient pas à cette fiche.")));
            }
        }
    }
    let gardes: HashSet<i64> = contacts.iter().filter_map(|ct| ct.id).collect();
    for id in existants.difference(&gardes) {
        tx.execute("DELETE FROM contacts WHERE id = ?1", [id])?;
    }
    // Le contact principal peut changer : remise à zéro avant d'écrire (index unique).
    tx.execute(&format!("UPDATE contacts SET principal = 0 WHERE {col} = ?1"), [tiers])?;
    for ct in contacts {
        let valeurs = named_params! {
            ":civilite": ct.civilite,
            ":nom": ct.nom,
            ":prenom": ct.prenom,
            ":fonction": ct.fonction,
            ":service": ct.service,
            ":email": ct.email,
            ":telephone": ct.telephone,
            ":mobile": ct.mobile,
            ":principal": ct.principal,
            ":tiers": tiers,
        };
        match ct.id {
            Some(id) => {
                let mut avec_id: Vec<(&str, &dyn rusqlite::ToSql)> = valeurs.to_vec();
                avec_id.push((":id", &id));
                tx.execute(
                    &format!(
                        "UPDATE contacts SET civilite = :civilite, nom = :nom, prenom = :prenom, fonction = :fonction,
                                service = :service, email = :email, telephone = :telephone, mobile = :mobile,
                                principal = :principal
                          WHERE id = :id AND {col} = :tiers"
                    ),
                    avec_id.as_slice(),
                )?;
            }
            None => {
                tx.execute(
                    &format!(
                        "INSERT INTO contacts ({col}, civilite, nom, prenom, fonction, service, email, telephone, mobile, principal)
                         VALUES (:tiers, :civilite, :nom, :prenom, :fonction, :service, :email, :telephone, :mobile, :principal)"
                    ),
                    valeurs,
                )?;
            }
        }
    }
    Ok(())
}

/// Contacts de tous les clients (ou de tous les fournisseurs), triés par nom.
pub fn lister(conn: &Connection, tiers: TypeTiers, inclure_archives: bool) -> Resultat<Vec<ContactResume>> {
    let (jointure, nom) = match tiers {
        TypeTiers::Client => (
            "JOIN clients p ON p.id = ct.client_id", // i18n-ignorer : SQL
            "coalesce(p.raison_sociale, trim(coalesce(p.prenom || ' ', '') || coalesce(p.nom, '')))",
        ),
        TypeTiers::Fournisseur => ("JOIN fournisseurs p ON p.id = ct.fournisseur_id", "p.raison_sociale"), // i18n-ignorer : SQL
    };
    let filtre = if inclure_archives { "" } else { "WHERE p.archive = 0" };
    let mut stmt = conn.prepare(&format!(
        "SELECT ct.id, p.id, p.code, {nom}, p.archive, ct.civilite, ct.nom, ct.prenom, ct.fonction, ct.service,
                ct.email, ct.telephone, ct.mobile, ct.principal
           FROM contacts ct {jointure} {filtre}
          ORDER BY ct.nom COLLATE NOCASE, ct.prenom COLLATE NOCASE, ct.id"
    ))?;
    let liste = stmt
        .query_map([], |r| {
            Ok(ContactResume {
                id: r.get(0)?,
                proprietaire_id: r.get(1)?,
                proprietaire_code: r.get(2)?,
                proprietaire_nom: r.get(3)?,
                proprietaire_archive: r.get(4)?,
                civilite: r.get(5)?,
                nom: r.get(6)?,
                prenom: r.get(7)?,
                fonction: r.get(8)?,
                service: r.get(9)?,
                email: r.get(10)?,
                telephone: r.get(11)?,
                mobile: r.get(12)?,
                principal: r.get(13)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

#[tauri::command]
pub async fn lister_contacts(
    db: State<'_, Db>,
    tiers: TypeTiers,
    inclure_archives: Option<bool>,
) -> Resultat<Vec<ContactResume>> {
    lister(&*db.connexion()?, tiers, inclure_archives.unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contact(nom: &str) -> Contact {
        Contact { nom: Some(nom.into()), ..Default::default() }
    }

    #[test]
    fn nettoyage_et_validation() {
        let liste = nettoyer(vec![
            Contact { civilite: Some(Civilite::MonsieurEtMadame), ..contact(" Roux ") },
            Contact { telephone: Some("  ".into()), ..Default::default() },
            Contact { principal: true, email: Some("Luc@Exemple.FR".into()), ..contact("Martin") },
        ]);
        assert_eq!(liste.len(), 2);
        assert_eq!(liste[0].civilite, None);
        assert_eq!(liste[0].nom.as_deref(), Some("Roux"));
        assert!(!liste[0].principal && liste[1].principal);
        assert_eq!(liste[1].email.as_deref(), Some("luc@exemple.fr"));

        let erreur = valider(&[contact("Roux"), Contact { prenom: Some("Luc".into()), ..Default::default() }]).unwrap_err();
        assert!(matches!(erreur, AppError::Validation { champ, .. } if champ == "contacts.1.nom"));
    }
}
