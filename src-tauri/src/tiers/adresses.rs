//! Adresses des clients et des fournisseurs.
//!
//! Chaque tiers a au plus une adresse principale (siège, domicile) et des adresses
//! supplémentaires : facturation, livraison / chantier, enlèvement, autre. Pour chaque
//! type, une adresse est « par défaut » ; sans adresse de facturation ou de livraison,
//! c'est l'adresse principale qui sert.
//!
//! L'enregistrement conserve les identifiants des adresses : les documents (phase 4)
//! pourront y faire référence.

use std::collections::HashSet;

use rusqlite::{named_params, Connection, OptionalExtension, Row, Transaction};
use serde::{Deserialize, Serialize};

use super::{Proprietaire, TypeTiers};
use crate::tr;
use crate::commun::saisie::{code_postal_valide, est_france, texte, texte_sql};
use crate::error::{AppError, Resultat};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypeAdresse {
    #[default]
    Principale,
    Facturation,
    Livraison,
    Enlevement,
    Autre,
}

impl TypeAdresse {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Principale => "principale",
            Self::Facturation => "facturation",
            Self::Livraison => "livraison",
            Self::Enlevement => "enlevement",
            Self::Autre => "autre",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "principale" => Self::Principale,
            "facturation" => Self::Facturation,
            "livraison" => Self::Livraison,
            "enlevement" => Self::Enlevement,
            "autre" => Self::Autre,
            _ => return None,
        })
    }

    /// Types d'adresses supplémentaires possibles pour un tiers.
    fn autorise_pour(self, tiers: TypeTiers) -> bool {
        match tiers {
            TypeTiers::Client => matches!(self, Self::Facturation | Self::Livraison | Self::Autre),
            TypeTiers::Fournisseur => matches!(self, Self::Enlevement | Self::Autre),
        }
    }
}
texte_sql!(TypeAdresse);

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Adresse {
    #[serde(default)]
    pub id: Option<i64>,
    #[serde(rename = "type", default)]
    pub type_adresse: TypeAdresse,
    pub libelle: Option<String>,
    pub destinataire: Option<String>,
    pub ligne1: Option<String>,
    pub ligne2: Option<String>,
    pub code_postal: Option<String>,
    pub ville: Option<String>,
    pub pays: Option<String>,
    #[serde(default)]
    pub par_defaut: bool,
}

// ---------------------------------------------------------------------------
// Nettoyage et validation
// ---------------------------------------------------------------------------

fn nettoyer(mut a: Adresse) -> Adresse {
    a.libelle = texte(a.libelle);
    a.destinataire = texte(a.destinataire);
    a.ligne1 = texte(a.ligne1);
    a.ligne2 = texte(a.ligne2);
    a.ville = texte(a.ville);
    a.pays = Some(super::identite::nettoyer_pays(a.pays));
    a.code_postal = texte(a.code_postal);
    if est_france(a.pays.as_deref()) {
        a.code_postal = a.code_postal.map(|cp| cp.replace(' ', ""));
    }
    a
}

/// Une adresse sans aucune information (le pays seul ne compte pas).
fn est_vide(a: &Adresse) -> bool {
    a.libelle.is_none()
        && a.destinataire.is_none()
        && a.ligne1.is_none()
        && a.ligne2.is_none()
        && a.code_postal.is_none()
        && a.ville.is_none()
}

/// Adresse principale nettoyée ; `None` si elle est vide.
pub fn nettoyer_principale(a: Option<Adresse>) -> Option<Adresse> {
    let mut a = nettoyer(a?);
    a.id = None;
    a.type_adresse = TypeAdresse::Principale;
    a.par_defaut = false;
    (!est_vide(&a)).then_some(a)
}

/// Adresses supplémentaires nettoyées : lignes vides retirées, exactement une adresse
/// par défaut pour chaque type présent (la première si aucune n'est cochée).
pub fn nettoyer_autres(adresses: Vec<Adresse>) -> Vec<Adresse> {
    let mut liste: Vec<Adresse> = adresses.into_iter().map(nettoyer).filter(|a| !est_vide(a)).collect();
    let types: Vec<TypeAdresse> = liste.iter().map(|a| a.type_adresse).collect();
    let mut vus = HashSet::new();
    for t in types {
        if !vus.insert(t) {
            continue;
        }
        let choisie = liste
            .iter()
            .position(|a| a.type_adresse == t && a.par_defaut)
            .or_else(|| liste.iter().position(|a| a.type_adresse == t))
            .unwrap_or_default();
        for (i, a) in liste.iter_mut().enumerate() {
            if a.type_adresse == t {
                a.par_defaut = i == choisie;
            }
        }
    }
    liste
}

fn verifier_code_postal(champ: String, a: &Adresse) -> Resultat<()> {
    if let Some(cp) = &a.code_postal {
        if est_france(a.pays.as_deref()) && !code_postal_valide(cp) {
            return Err(AppError::validation(champ, tr!("Le code postal doit comporter 5 chiffres.")));
        }
    }
    Ok(())
}

/// Champs en erreur : `adresse.codePostal`, `autresAdresses.<i>.ville`…
pub fn valider(tiers: TypeTiers, principale: Option<&Adresse>, autres: &[Adresse]) -> Resultat<()> {
    if let Some(a) = principale {
        verifier_code_postal("adresse.codePostal".into(), a)?;
    }
    for (i, a) in autres.iter().enumerate() {
        if !a.type_adresse.autorise_pour(tiers) {
            return Err(AppError::validation(format!("autresAdresses.{i}.type"), tr!("Type d'adresse non prévu ici.")));
        }
        if a.ville.is_none() {
            return Err(AppError::validation(format!("autresAdresses.{i}.ville"), tr!("La ville est obligatoire.")));
        }
        let pays = a.pays.as_deref().unwrap_or("FR");
        if !crate::commun::pays::connu(pays) {
            return Err(AppError::validation(
                format!("autresAdresses.{i}.pays"),
                tr!("Pays non reconnu : « {pays} ». Choisissez-le dans la liste.", pays = pays),
            ));
        }
        verifier_code_postal(format!("autresAdresses.{i}.codePostal"), a)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Lecture et enregistrement
// ---------------------------------------------------------------------------

const COLONNES: &str = "id, type, libelle, destinataire, ligne1, ligne2, code_postal, ville, pays, par_defaut";

fn ligne(r: &Row<'_>) -> rusqlite::Result<Adresse> {
    Ok(Adresse {
        id: r.get(0)?,
        type_adresse: r.get(1)?,
        libelle: r.get(2)?,
        destinataire: r.get(3)?,
        ligne1: r.get(4)?,
        ligne2: r.get(5)?,
        code_postal: r.get(6)?,
        ville: r.get(7)?,
        pays: r.get(8)?,
        par_defaut: r.get(9)?,
    })
}

/// Adresse principale et adresses supplémentaires d'un tiers (dans l'ordre de saisie).
pub fn lire(conn: &Connection, proprietaire: Proprietaire) -> Resultat<(Option<Adresse>, Vec<Adresse>)> {
    let col = proprietaire.colonne();
    let principale = conn
        .query_row(
            &format!("SELECT {COLONNES} FROM adresses WHERE {col} = ?1 AND type = 'principale'"),
            [proprietaire.id()],
            ligne,
        )
        .optional()?;
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLONNES} FROM adresses WHERE {col} = ?1 AND type <> 'principale' ORDER BY ordre, id"
    ))?;
    let autres = stmt
        .query_map([proprietaire.id()], ligne)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok((principale, autres))
}

/// Adresse par défaut d'un type (facturation, livraison…) ; à défaut, l'adresse principale.
pub fn par_defaut<'a>(principale: Option<&'a Adresse>, autres: &'a [Adresse], type_adresse: TypeAdresse) -> Option<&'a Adresse> {
    let du_type = || autres.iter().filter(move |a| a.type_adresse == type_adresse);
    du_type().find(|a| a.par_defaut).or_else(|| du_type().next()).or(principale)
}

/// Adresse sur plusieurs lignes, telle qu'elle figure sur un document
/// (le pays n'est écrit que hors de France, nommé dans `langue`).
pub fn en_texte(a: &Adresse, langue: crate::i18n::Langue) -> String {
    let mut lignes: Vec<String> = Vec::new();
    lignes.extend(a.destinataire.clone());
    lignes.extend(a.ligne1.clone());
    lignes.extend(a.ligne2.clone());
    let ville = [a.code_postal.as_deref(), a.ville.as_deref()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
    if !ville.is_empty() {
        lignes.push(ville);
    }
    if !est_france(a.pays.as_deref()) {
        lignes.extend(a.pays.as_deref().map(|p| crate::commun::pays::nom_dans(langue, p)));
    }
    lignes.join("\n")
}

/// Enregistre les adresses d'un tiers (déjà nettoyées et validées), en conservant les
/// identifiants des adresses gardées. Une adresse d'un autre tiers est refusée.
pub fn enregistrer(
    tx: &Transaction<'_>,
    proprietaire: Proprietaire,
    principale: Option<&Adresse>,
    autres: &[Adresse],
) -> Resultat<()> {
    let col = proprietaire.colonne();
    let tiers = proprietaire.id();

    // Adresse principale : une seule ligne, mise à jour sur place.
    let existante: Option<i64> = tx
        .query_row(
            &format!("SELECT id FROM adresses WHERE {col} = ?1 AND type = 'principale'"),
            [tiers],
            |r| r.get(0),
        )
        .optional()?;
    match (principale, existante) {
        (Some(a), Some(id)) => ecrire(tx, col, tiers, Some(id), a, 0)?,
        (Some(a), None) => ecrire(tx, col, tiers, None, a, 0)?,
        (None, Some(id)) => {
            tx.execute("DELETE FROM adresses WHERE id = ?1", [id])?;
        }
        (None, None) => {}
    }

    // Adresses supplémentaires : suppression des retirées, puis mise à jour ou ajout.
    let mut stmt = tx.prepare(&format!("SELECT id FROM adresses WHERE {col} = ?1 AND type <> 'principale'"))?;
    let existantes: HashSet<i64> = stmt
        .query_map([tiers], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    drop(stmt);
    for (i, a) in autres.iter().enumerate() {
        if let Some(id) = a.id {
            if !existantes.contains(&id) {
                return Err(AppError::validation(format!("autresAdresses.{i}"), tr!("Cette adresse n'appartient pas à cette fiche.")));
            }
        }
    }
    let gardees: HashSet<i64> = autres.iter().filter_map(|a| a.id).collect();
    for id in existantes.difference(&gardees) {
        tx.execute("DELETE FROM adresses WHERE id = ?1", [id])?;
    }
    // Les drapeaux « par défaut » sont remis à zéro avant d'écrire (index uniques).
    tx.execute(&format!("UPDATE adresses SET par_defaut = 0 WHERE {col} = ?1"), [tiers])?;
    for (i, a) in autres.iter().enumerate() {
        ecrire(tx, col, tiers, a.id, a, i as i64)?;
    }
    Ok(())
}

fn ecrire(tx: &Transaction<'_>, col: &str, tiers: i64, id: Option<i64>, a: &Adresse, ordre: i64) -> Resultat<()> {
    let valeurs = named_params! {
        ":type": a.type_adresse,
        ":libelle": a.libelle,
        ":destinataire": a.destinataire,
        ":ligne1": a.ligne1,
        ":ligne2": a.ligne2,
        ":code_postal": a.code_postal,
        ":ville": a.ville,
        ":pays": a.pays.as_deref().unwrap_or("France"), // i18n-ignorer : donnée
        ":par_defaut": a.par_defaut && a.type_adresse != TypeAdresse::Principale,
        ":ordre": ordre,
        ":tiers": tiers,
    };
    match id {
        Some(id) => {
            let mut avec_id: Vec<(&str, &dyn rusqlite::ToSql)> = valeurs.to_vec();
            avec_id.push((":id", &id));
            tx.execute(
                &format!(
                    "UPDATE adresses SET type = :type, libelle = :libelle, destinataire = :destinataire,
                            ligne1 = :ligne1, ligne2 = :ligne2, code_postal = :code_postal, ville = :ville,
                            pays = :pays, par_defaut = :par_defaut, ordre = :ordre
                      WHERE id = :id AND {col} = :tiers"
                ),
                avec_id.as_slice(),
            )?;
        }
        None => {
            tx.execute(
                &format!(
                    "INSERT INTO adresses ({col}, type, libelle, destinataire, ligne1, ligne2, code_postal, ville,
                                           pays, par_defaut, ordre)
                     VALUES (:tiers, :type, :libelle, :destinataire, :ligne1, :ligne2, :code_postal, :ville,
                             :pays, :par_defaut, :ordre)"
                ),
                valeurs,
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adresse(t: TypeAdresse, ville: &str) -> Adresse {
        Adresse { type_adresse: t, ville: Some(ville.into()), ..Default::default() }
    }

    #[test]
    fn une_adresse_par_defaut_par_type() {
        let liste = nettoyer_autres(vec![
            adresse(TypeAdresse::Livraison, "Lyon"),
            Adresse { par_defaut: true, ..adresse(TypeAdresse::Livraison, "Annecy") },
            Adresse { ligne1: Some("  ".into()), ..Default::default() },
            adresse(TypeAdresse::Facturation, "Paris"),
            Adresse { par_defaut: true, ..adresse(TypeAdresse::Livraison, "Évian") },
        ]);
        assert_eq!(liste.len(), 4, "la ligne vide est retirée");
        let defauts: Vec<(&str, bool)> = liste.iter().map(|a| (a.ville.as_deref().unwrap(), a.par_defaut)).collect();
        assert_eq!(defauts, [("Lyon", false), ("Annecy", true), ("Paris", true), ("Évian", false)]);
    }

    #[test]
    fn principale_vide_et_validation() {
        assert!(nettoyer_principale(Some(Adresse { pays: Some("Belgique".into()), ..Default::default() })).is_none());
        let p = nettoyer_principale(Some(Adresse { code_postal: Some("74 500".into()), ..Default::default() })).unwrap();
        assert_eq!(p.code_postal.as_deref(), Some("74500"));
        assert_eq!(p.pays.as_deref(), Some("FR"), "pays enregistré par son code");
        let belge = nettoyer_principale(Some(Adresse { ville: Some("Bruxelles".into()), pays: Some("Belgique".into()), ..Default::default() })).unwrap();
        assert_eq!(belge.pays.as_deref(), Some("BE"));

        let mauvais_cp = Adresse { code_postal: Some("7450".into()), pays: Some("France".into()), ..Default::default() };
        let erreur = valider(TypeTiers::Client, Some(&mauvais_cp), &[]).unwrap_err();
        assert!(matches!(erreur, AppError::Validation { champ, .. } if champ == "adresse.codePostal"));

        let sans_ville = Adresse { type_adresse: TypeAdresse::Livraison, ligne1: Some("Chantier".into()), ..Default::default() };
        let erreur = valider(TypeTiers::Client, None, &[adresse(TypeAdresse::Autre, "Lyon"), sans_ville]).unwrap_err();
        assert!(matches!(erreur, AppError::Validation { champ, .. } if champ == "autresAdresses.1.ville"));

        // Une adresse d'enlèvement ne concerne que les fournisseurs.
        assert!(valider(TypeTiers::Client, None, &[adresse(TypeAdresse::Enlevement, "Lyon")]).is_err());
        assert!(valider(TypeTiers::Fournisseur, None, &[adresse(TypeAdresse::Enlevement, "Lyon")]).is_ok());
        assert!(valider(TypeTiers::Fournisseur, None, &[adresse(TypeAdresse::Livraison, "Lyon")]).is_err());

        // Pays d'une autre adresse : un code connu ; un nom non reconnu est à choisir dans la liste.
        let inconnu = nettoyer_autres(vec![Adresse { pays: Some("Atlantide".into()), ..adresse(TypeAdresse::Livraison, "Poséidonia") }]);
        let erreur = valider(TypeTiers::Client, None, &inconnu).unwrap_err();
        assert!(matches!(erreur, AppError::Validation { champ, .. } if champ == "autresAdresses.0.pays"));
        let roumaine = nettoyer_autres(vec![Adresse { pays: Some("ro".into()), code_postal: Some("010011".into()), ..adresse(TypeAdresse::Livraison, "București") }]);
        assert!(valider(TypeTiers::Client, None, &roumaine).is_ok(), "code postal étranger libre");
    }
}
