//! Taux de TVA et comptes associés.

use rusqlite::{named_params, params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::State;

use super::comptes::verifier_compte;
use super::{erreur, texte};
use crate::commun::textes::traduit;
use crate::db::Db;
use crate::error::Resultat;
use crate::i18n::{self, Langue};
use crate::tr;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TauxTva {
    pub id: i64,
    /// Libellé français (champ du formulaire).
    pub libelle: String,
    /// Libellé dans la langue de l'interface (listes, choix) : sa traduction si elle existe.
    pub libelle_affiche: String,
    /// En centièmes de pourcent (20 % → 2000).
    pub taux: i64,
    pub compte_collecte: Option<String>,
    pub compte_deductible: Option<String>,
    pub mention: Option<String>,
    pub par_defaut: bool,
    pub actif: bool,
    pub ordre: i64,
    /// Utilisé comme taux par défaut d'un client.
    pub utilise: bool,
    /// Catégorie de TVA de la facture électronique : S, Z, E, AE, K, G, O.
    pub categorie_tva: String,
    /// Motif d'exonération (VATEX) des taux à 0 %.
    pub code_exoneration: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieTaux {
    pub id: Option<i64>,
    pub libelle: String,
    pub taux: i64,
    pub compte_collecte: Option<String>,
    pub compte_deductible: Option<String>,
    pub mention: Option<String>,
    pub actif: bool,
    /// Vide : S pour un taux positif, E pour un taux nul.
    #[serde(default)]
    pub categorie_tva: Option<String>,
    #[serde(default)]
    pub code_exoneration: Option<String>,
}

/// Les taux, libellés affichés dans `langue` (celle de l'interface).
pub fn lister(conn: &Connection, langue: Langue) -> Resultat<Vec<TauxTva>> {
    let mut stmt = conn.prepare(
        "SELECT t.id, t.libelle, t.taux, t.compte_collecte, t.compte_deductible, t.mention,
                t.par_defaut, t.actif, t.ordre,
                (EXISTS (SELECT 1 FROM clients c WHERE c.taux_tva_id = t.id)
                 OR EXISTS (SELECT 1 FROM categories_comptables k
                             WHERE k.taux_tva_vente_id = t.id OR k.taux_tva_achat_id = t.id)
                 OR EXISTS (SELECT 1 FROM articles a WHERE a.taux_tva_id = t.id)
                 OR EXISTS (SELECT 1 FROM familles_articles fa WHERE fa.taux_tva_id = t.id)
                 OR EXISTS (SELECT 1 FROM documents_vente_lignes l WHERE l.taux_tva_id = t.id)
                 OR EXISTS (SELECT 1 FROM documents_vente_tva v WHERE v.taux_tva_id = t.id)
                 OR EXISTS (SELECT 1 FROM documents_vente d WHERE d.taux_tva_defaut_id = t.id))
                , t.categorie_tva, t.code_exoneration
           FROM taux_tva t ORDER BY t.ordre, t.id",
    )?;
    let liste = stmt
        .query_map([], |r| {
            Ok(TauxTva {
                id: r.get(0)?,
                libelle: r.get(1)?,
                libelle_affiche: String::new(),
                taux: r.get(2)?,
                compte_collecte: r.get(3)?,
                compte_deductible: r.get(4)?,
                mention: r.get(5)?,
                par_defaut: r.get(6)?,
                actif: r.get(7)?,
                ordre: r.get(8)?,
                utilise: r.get(9)?,
                categorie_tva: r.get(10)?,
                code_exoneration: r.get(11)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<TauxTva>>>()?;
    Ok(liste
        .into_iter()
        .map(|t| TauxTva { libelle_affiche: traduit(conn, "taux_tva", t.id, "libelle", langue, &t.libelle), ..t })
        .collect())
}

/// Crée (sans `id`) ou modifie un taux. Renvoie son identifiant.
pub fn enregistrer(conn: &Connection, saisie: SaisieTaux) -> Resultat<i64> {
    let libelle = saisie.libelle.trim();
    if libelle.is_empty() {
        return erreur("libelle", tr!("Le libellé est obligatoire."));
    }
    if !(0..=10_000).contains(&saisie.taux) {
        return erreur("taux", tr!("Le taux doit être compris entre 0 et 100 %."));
    }
    let collecte = texte(saisie.compte_collecte);
    let deductible = texte(saisie.compte_deductible);
    if let Some(c) = &collecte {
        verifier_compte(conn, "compteCollecte", c)?;
    }
    if let Some(c) = &deductible {
        verifier_compte(conn, "compteDeductible", c)?;
    }
    if saisie.taux > 0 && (collecte.is_none() || deductible.is_none()) {
        return erreur("compteCollecte", tr!("Indiquez les comptes de TVA collectée et déductible."));
    }
    let mention = texte(saisie.mention);
    let (categorie, motif) = crate::impression::facturx::verifier_categorie(saisie.categorie_tva.as_deref(), saisie.code_exoneration.as_deref())?;
    let categorie = categorie.unwrap_or_else(|| if saisie.taux > 0 { "S".into() } else { "E".into() });
    if (categorie == "S") != (saisie.taux > 0) {
        return erreur(
            "categorieTva",
            tr!("Un taux positif est de catégorie S ; un taux à 0 % est exonéré, autoliquidé, intracommunautaire, à l'export, à taux zéro ou hors champ."),
        );
    }
    match saisie.id {
        Some(id) => {
            let defaut: bool = conn
                .query_row("SELECT par_defaut FROM taux_tva WHERE id = ?1", [id], |r| r.get(0))
                .or_else(|_| erreur("id", tr!("Taux introuvable.")))?;
            if defaut && !saisie.actif {
                return erreur("actif", tr!("Choisissez d'abord un autre taux par défaut avant de désactiver celui-ci."));
            }
            let (ancien, dans_documents): (i64, bool) = conn.query_row(
                "SELECT taux, EXISTS (SELECT 1 FROM documents_vente_lignes WHERE taux_tva_id = ?1)
                               OR EXISTS (SELECT 1 FROM documents_vente_tva WHERE taux_tva_id = ?1)
                   FROM taux_tva WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            if dans_documents && ancien != saisie.taux {
                return erreur(
                    "taux",
                    tr!("Ce taux figure sur des documents : son pourcentage ne peut plus changer. Créez un nouveau taux."),
                );
            }
            conn.execute(
                "UPDATE taux_tva SET libelle = :libelle, taux = :taux, compte_collecte = :collecte,
                        compte_deductible = :deductible, mention = :mention, actif = :actif,
                        categorie_tva = :categorie, code_exoneration = :motif
                  WHERE id = :id",
                named_params! {
                    ":libelle": libelle, ":taux": saisie.taux, ":collecte": collecte,
                    ":deductible": deductible, ":mention": mention, ":actif": saisie.actif, ":id": id,
                    ":categorie": categorie, ":motif": motif,
                },
            )?;
            crate::conformite::sceller_reglage(
                conn,
                "taux_tva",
                json!({ "id": id, "libelle": libelle, "taux": saisie.taux, "ancienTaux": ancien, "actif": saisie.actif, "categorie": categorie }),
            )?;
            Ok(id)
        }
        None => {
            conn.execute(
                "INSERT INTO taux_tva (libelle, taux, compte_collecte, compte_deductible, mention, actif, categorie_tva, code_exoneration, ordre)
                 VALUES (:libelle, :taux, :collecte, :deductible, :mention, :actif, :categorie, :motif,
                         (SELECT coalesce(max(ordre), 0) + 1 FROM taux_tva))",
                named_params! {
                    ":libelle": libelle, ":taux": saisie.taux, ":collecte": collecte,
                    ":deductible": deductible, ":mention": mention, ":actif": saisie.actif,
                    ":categorie": categorie, ":motif": motif,
                },
            )?;
            let id = conn.last_insert_rowid();
            crate::conformite::sceller_reglage(conn, "taux_tva", json!({ "id": id, "libelle": libelle, "taux": saisie.taux, "actif": saisie.actif, "categorie": categorie }))?;
            Ok(id)
        }
    }
}

pub fn definir_par_defaut(conn: &mut Connection, id: i64) -> Resultat<()> {
    let tx = conn.transaction()?;
    let actif: bool = tx
        .query_row("SELECT actif FROM taux_tva WHERE id = ?1", [id], |r| r.get(0))
        .or_else(|_| erreur("id", tr!("Taux introuvable.")))?;
    if !actif {
        return erreur("id", tr!("Un taux désactivé ne peut pas être le taux par défaut."));
    }
    tx.execute("UPDATE taux_tva SET par_defaut = 0 WHERE par_defaut = 1", [])?;
    tx.execute("UPDATE taux_tva SET par_defaut = 1 WHERE id = ?1", [id])?;
    tx.commit()?;
    Ok(())
}

/// Supprime un taux jamais utilisé ; sinon, il faut le désactiver.
pub fn supprimer(conn: &Connection, id: i64) -> Resultat<()> {
    let Some(taux) = lister(conn, Langue::Fr)?.into_iter().find(|t| t.id == id) else {
        return erreur("id", tr!("Taux introuvable."));
    };
    if taux.par_defaut {
        return erreur("id", tr!("Le taux par défaut ne peut pas être supprimé."));
    }
    if taux.utilise {
        return erreur("id", tr!("Ce taux est utilisé (clients, catégories comptables, catalogue ou documents) : désactivez-le plutôt."));
    }
    conn.execute("DELETE FROM taux_tva WHERE id = ?1", params![id])?;
    crate::conformite::sceller_reglage(conn, "taux_tva", json!({ "id": id, "supprime": true, "libelle": taux.libelle, "taux": taux.taux }))?;
    Ok(())
}

#[tauri::command]
pub async fn lister_taux_tva(db: State<'_, Db>) -> Resultat<Vec<TauxTva>> {
    lister(&*db.connexion()?, i18n::langue_interface())
}

#[tauri::command]
pub async fn enregistrer_taux_tva(db: State<'_, Db>, taux: SaisieTaux) -> Resultat<i64> {
    enregistrer(&*db.connexion()?, taux)
}

#[tauri::command]
pub async fn definir_taux_tva_par_defaut(db: State<'_, Db>, id: i64) -> Resultat<()> {
    definir_par_defaut(&mut *db.connexion()?, id)
}

#[tauri::command]
pub async fn supprimer_taux_tva(db: State<'_, Db>, id: i64) -> Resultat<()> {
    supprimer(&*db.connexion()?, id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::ouvrir_en_memoire;

    fn saisie(taux: i64) -> SaisieTaux {
        SaisieTaux {
            id: None,
            libelle: format!("TVA {taux}"),
            taux,
            compte_collecte: Some("44571".into()),
            compte_deductible: Some("44566".into()),
            mention: None,
            actif: true,
            categorie_tva: None,
            code_exoneration: None,
        }
    }

    #[test]
    fn taux_initiaux_et_defaut_unique() {
        let mut conn = ouvrir_en_memoire();
        let liste = lister(&conn, Langue::Fr).unwrap();
        assert_eq!(liste.iter().filter(|t| t.par_defaut).count(), 1);
        assert_eq!(liste.iter().find(|t| t.par_defaut).unwrap().taux, 2000);

        let id = enregistrer(&conn, saisie(850)).unwrap();
        definir_par_defaut(&mut conn, id).unwrap();
        let liste = lister(&conn, Langue::Fr).unwrap();
        assert_eq!(liste.iter().filter(|t| t.par_defaut).count(), 1);
        assert!(liste.iter().any(|t| t.id == id && t.par_defaut));

        // Le taux par défaut ne se désactive pas et ne se supprime pas.
        assert!(enregistrer(&conn, SaisieTaux { id: Some(id), actif: false, ..saisie(850) }).is_err());
        assert!(supprimer(&conn, id).is_err());
    }

    #[test]
    fn validation_et_suppression() {
        let conn = ouvrir_en_memoire();
        assert!(enregistrer(&conn, saisie(10_001)).is_err());
        assert!(enregistrer(&conn, SaisieTaux { compte_collecte: Some("999".into()), ..saisie(850) }).is_err());
        assert!(enregistrer(&conn, SaisieTaux { compte_collecte: None, ..saisie(850) }).is_err());
        let zero = enregistrer(&conn, SaisieTaux { compte_collecte: None, compte_deductible: None, ..saisie(0) }).unwrap();
        supprimer(&conn, zero).unwrap();

        conn.execute(
            "INSERT INTO clients (code, type, nom, compte_collectif, taux_tva_id)
             VALUES ('CLI00001', 'particulier', 'Dupont', '411', (SELECT id FROM taux_tva WHERE taux = 1000))",
            [],
        )
        .unwrap();
        let dix = lister(&conn, Langue::Fr).unwrap().into_iter().find(|t| t.taux == 1000).unwrap();
        assert!(dix.utilise);
        assert!(supprimer(&conn, dix.id).is_err(), "taux utilisé par un client");
    }
}
