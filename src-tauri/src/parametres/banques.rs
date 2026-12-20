//! Banques de l'entreprise (Trésorerie › Banque › Banques).

use rusqlite::{named_params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use tauri::State;

use super::comptes::verifier_compte;
use super::{erreur, texte};
use crate::commun::identifiants::{bic_valide, compacter, iban_valide};
use crate::db::Db;
use crate::error::Resultat;
use crate::tr;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Banque {
    #[serde(default)]
    pub id: Option<i64>,
    pub nom: String,
    pub domiciliation: Option<String>,
    pub iban: Option<String>,
    pub bic: Option<String>,
    /// Compte 512… ; s'il est vide et `creer_compte` est demandé, un sous-compte 5121x est créé.
    pub compte: Option<String>,
    pub journal: Option<String>,
    #[serde(default)]
    pub par_defaut: bool,
    #[serde(default = "vrai")]
    pub actif: bool,
    /// Format des fichiers de virement SEPA (phase 7D) : pain.001.001.09, ou .03 pour une banque
    /// qui ne lit pas encore le format de 2019.
    #[serde(default = "format_sepa_defaut")]
    pub format_sepa: String,
}

fn format_sepa_defaut() -> String {
    "pain.001.001.09".into()
}

fn vrai() -> bool {
    true
}

pub fn lister(conn: &Connection) -> Resultat<Vec<Banque>> {
    let mut stmt = conn.prepare(
        "SELECT id, nom, domiciliation, iban, bic, compte, journal, par_defaut, actif, format_sepa FROM banques ORDER BY nom",
    )?;
    let liste = stmt
        .query_map([], |r| {
            Ok(Banque {
                id: r.get(0)?,
                nom: r.get(1)?,
                domiciliation: r.get(2)?,
                iban: r.get(3)?,
                bic: r.get(4)?,
                compte: r.get(5)?,
                journal: r.get(6)?,
                par_defaut: r.get(7)?,
                actif: r.get(8)?,
                format_sepa: r.get(9)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

/// Banque par défaut (« RIB imprimé sur les documents »), si elle est active.
pub fn par_defaut(conn: &Connection) -> Resultat<Option<Banque>> {
    Ok(lister(conn)?.into_iter().find(|b| b.par_defaut && b.actif))
}

/// Prochain sous-compte de banque libre, sous 5121 « Comptes en euros » : 51211, 51212… puis 512110…
pub fn prochain_compte_banque(conn: &Connection) -> Resultat<String> {
    let libre = |numero: &str| -> Resultat<bool> {
        Ok(conn
            .query_row("SELECT 1 FROM comptes WHERE numero = ?1", [numero], |_| Ok(()))
            .optional()?
            .is_none())
    };
    for candidat in (1..=9).map(|n| format!("5121{n}")).chain((10..=99).map(|n| format!("5121{n}0"))) {
        if libre(&candidat)? {
            return Ok(candidat);
        }
    }
    erreur("compte", tr!("Plus aucun sous-compte de banque disponible."))
}

/// Crée ou modifie une banque dans `tx`. Avec `creer_compte`, un sous-compte 512x est créé.
pub(crate) fn enregistrer_dans(tx: &Transaction<'_>, saisie: Banque, creer_compte: bool) -> Resultat<i64> {
    let nom = saisie.nom.trim().to_string();
    if nom.is_empty() {
        return erreur("nom", tr!("Le nom de la banque est obligatoire."));
    }
    let iban = texte(saisie.iban).map(|v| compacter(&v));
    let bic = texte(saisie.bic).map(|v| compacter(&v));
    if let Some(i) = &iban {
        if !iban_valide(i) {
            return erreur("iban", tr!("Cet IBAN n'est pas valide (vérifiez les caractères et la clé)."));
        }
    }
    if let Some(b) = &bic {
        if !bic_valide(b) {
            return erreur("bic", tr!("Le BIC comporte 8 ou 11 caractères (ex. AGRIFRPP882)."));
        }
    }
    let mut compte = texte(saisie.compte);
    if compte.is_none() && creer_compte {
        let numero = prochain_compte_banque(tx)?;
        tx.execute(
            "INSERT INTO comptes (numero, libelle, origine) VALUES (?1, ?2, 'utilisateur')",
            rusqlite::params![numero, format!("Banque {nom}")], // i18n-ignorer : FEC (libellé du compte)
        )?;
        compte = Some(numero);
    }
    if let Some(c) = &compte {
        if !c.starts_with("51") {
            return erreur("compte", tr!("Le compte d'une banque est un compte de classe 51 (ex. 51211)."));
        }
        verifier_compte(tx, "compte", c)?;
    }
    let journal = texte(saisie.journal).or_else(|| Some("BQ".into()));
    if let Some(j) = &journal {
        let banque: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM journaux WHERE code = ?1 AND type = 'banque' AND actif = 1)",
            [j],
            |r| r.get(0),
        )?;
        if !banque {
            return erreur("journal", tr!("Choisissez un journal de banque actif."));
        }
    }
    if saisie.par_defaut && !saisie.actif {
        return erreur("actif", tr!("La banque par défaut doit rester active."));
    }
    let premiere: bool = tx.query_row("SELECT NOT EXISTS (SELECT 1 FROM banques WHERE par_defaut = 1)", [], |r| r.get(0))?;
    let par_defaut = saisie.par_defaut || (premiere && saisie.actif);
    if par_defaut {
        tx.execute("UPDATE banques SET par_defaut = 0 WHERE par_defaut = 1", [])?;
    }
    if !matches!(saisie.format_sepa.as_str(), "pain.001.001.09" | "pain.001.001.03") {
        return erreur("formatSepa", tr!("Format de virement SEPA inconnu."));
    }
    let valeurs = named_params! {
        ":nom": nom, ":domiciliation": texte(saisie.domiciliation), ":iban": iban, ":bic": bic,
        ":compte": compte, ":journal": journal, ":par_defaut": par_defaut, ":actif": saisie.actif,
        ":format": saisie.format_sepa,
    };
    match saisie.id {
        Some(id) => {
            let mut avec_id: Vec<(&str, &dyn rusqlite::ToSql)> = valeurs.to_vec();
            avec_id.push((":id", &id));
            let n = tx.execute(
                "UPDATE banques SET nom = :nom, domiciliation = :domiciliation, iban = :iban, bic = :bic,
                        compte = :compte, journal = :journal, par_defaut = :par_defaut, actif = :actif, format_sepa = :format
                  WHERE id = :id",
                avec_id.as_slice(),
            )?;
            if n == 0 {
                return erreur("id", tr!("Banque introuvable."));
            }
            Ok(id)
        }
        None => {
            tx.execute(
                "INSERT INTO banques (nom, domiciliation, iban, bic, compte, journal, par_defaut, actif, format_sepa)
                 VALUES (:nom, :domiciliation, :iban, :bic, :compte, :journal, :par_defaut, :actif, :format)",
                valeurs,
            )?;
            Ok(tx.last_insert_rowid())
        }
    }
}

pub fn enregistrer(conn: &mut Connection, saisie: Banque, creer_compte: bool) -> Resultat<i64> {
    let tx = conn.transaction()?;
    let id = enregistrer_dans(&tx, saisie, creer_compte)?;
    tx.commit()?;
    Ok(id)
}

pub fn supprimer(conn: &Connection, id: i64) -> Resultat<()> {
    let par_defaut: Option<bool> = conn
        .query_row("SELECT par_defaut FROM banques WHERE id = ?1", [id], |r| r.get(0))
        .optional()?;
    match par_defaut {
        None => erreur("id", tr!("Banque introuvable.")),
        Some(true) => erreur("id", tr!("La banque par défaut ne peut pas être supprimée : choisissez-en une autre d'abord.")),
        Some(false) => {
            conn.execute("DELETE FROM banques WHERE id = ?1", [id])?;
            Ok(())
        }
    }
}

#[tauri::command]
pub async fn lister_banques(db: State<'_, Db>) -> Resultat<Vec<Banque>> {
    lister(&*db.connexion()?)
}

#[tauri::command]
pub async fn enregistrer_banque(db: State<'_, Db>, banque: Banque, creer_compte: bool) -> Resultat<i64> {
    enregistrer(&mut *db.connexion()?, banque, creer_compte)
}

#[tauri::command]
pub async fn supprimer_banque(db: State<'_, Db>, id: i64) -> Resultat<()> {
    supprimer(&*db.connexion()?, id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::ouvrir_en_memoire;

    fn banque(nom: &str) -> Banque {
        Banque {
            id: None,
            nom: nom.into(),
            domiciliation: None,
            iban: Some("fr76 3000 6000 0112 3456 7890 189".into()),
            bic: Some("agrifrpp".into()),
            compte: None,
            journal: None,
            par_defaut: false,
            actif: true,
            format_sepa: "pain.001.001.09".into(),
        }
    }

    #[test]
    fn creation_avec_sous_compte_et_banque_par_defaut() {
        let mut conn = ouvrir_en_memoire();
        let a = enregistrer(&mut conn, banque("Crédit Agricole"), true).unwrap();
        let b = enregistrer(&mut conn, banque("La Poste"), true).unwrap();
        let liste = lister(&conn).unwrap();
        let ca = liste.iter().find(|x| x.id == Some(a)).unwrap();
        assert_eq!(ca.compte.as_deref(), Some("51211"));
        assert_eq!(ca.iban.as_deref(), Some("FR7630006000011234567890189"));
        assert_eq!(ca.journal.as_deref(), Some("BQ"));
        assert!(ca.par_defaut, "la première banque devient la banque par défaut");
        let lp = liste.iter().find(|x| x.id == Some(b)).unwrap();
        assert_eq!(lp.compte.as_deref(), Some("51212"));
        assert!(!lp.par_defaut);

        enregistrer(&mut conn, Banque { id: Some(b), par_defaut: true, ..lp.clone() }, false).unwrap();
        let liste = lister(&conn).unwrap();
        assert_eq!(liste.iter().filter(|x| x.par_defaut).count(), 1);
        assert!(supprimer(&conn, b).is_err(), "banque par défaut");
        supprimer(&conn, a).unwrap();
    }

    #[test]
    fn validation() {
        let mut conn = ouvrir_en_memoire();
        assert!(enregistrer(&mut conn, Banque { iban: Some("FR7630006000011234567890188".into()), ..banque("X") }, true).is_err());
        assert!(enregistrer(&mut conn, Banque { bic: Some("AGRI1".into()), ..banque("X") }, true).is_err());
        assert!(enregistrer(&mut conn, Banque { compte: Some("411".into()), ..banque("X") }, false).is_err());
        assert!(enregistrer(&mut conn, Banque { journal: Some("VE".into()), ..banque("X") }, true).is_err());
        assert!(enregistrer(&mut conn, Banque { nom: " ".into(), ..banque("X") }, true).is_err());
        // Aucune écriture partielle : le sous-compte n'a pas été créé.
        assert_eq!(prochain_compte_banque(&conn).unwrap(), "51211");
    }
}
