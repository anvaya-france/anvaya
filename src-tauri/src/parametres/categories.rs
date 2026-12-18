//! Catégories comptables (Comptabilité › Paramétrage › Catégories comptables) : régime de TVA particulier
//! d'un tiers (autoliquidation, Union européenne, export) et comptes de vente / d'achat.

use rusqlite::{named_params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use tauri::State;

use super::{erreur, texte};
use crate::db::Db;
use crate::error::Resultat;
use crate::tiers;
use crate::tr;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategorieComptable {
    #[serde(default)]
    pub id: Option<i64>,
    pub nom: String,
    /// Taux imposé sur les ventes (ex. autoliquidation) ; vide : taux habituels.
    pub taux_tva_vente_id: Option<i64>,
    pub taux_tva_achat_id: Option<i64>,
    pub compte_vente: Option<String>,
    pub compte_achat: Option<String>,
    /// Mention imprimée sur les documents ; à défaut, celle du taux.
    pub mention: Option<String>,
    #[serde(default)]
    pub professionnels_seulement: bool,
    #[serde(default = "vrai")]
    pub actif: bool,
    #[serde(default)]
    pub ordre: i64,
    /// Portée par au moins un client ou un fournisseur (lecture seule).
    #[serde(default)]
    pub utilise: bool,
    /// Catégorie de TVA de la facture électronique quand la catégorie impose son taux
    /// (vide : celle du taux) : AE autoliquidation, K intracommunautaire, G export…
    #[serde(default)]
    pub categorie_tva: Option<String>,
    #[serde(default)]
    pub code_exoneration: Option<String>,
    /// Taux de la TVA autoliquidée sur les achats (centièmes de %) : catégories AE et K.
    #[serde(default = "vingt_pour_cent")]
    pub taux_autoliquidation: i64,
}

fn vingt_pour_cent() -> i64 {
    2000
}

fn vrai() -> bool {
    true
}

pub fn lister(conn: &Connection) -> Resultat<Vec<CategorieComptable>> {
    let mut stmt = conn.prepare(
        "SELECT k.id, k.nom, k.taux_tva_vente_id, k.taux_tva_achat_id, k.compte_vente, k.compte_achat,
                k.mention, k.professionnels_seulement, k.actif, k.ordre,
                EXISTS (SELECT 1 FROM clients c WHERE c.categorie_comptable_id = k.id)
                OR EXISTS (SELECT 1 FROM fournisseurs f WHERE f.categorie_comptable_id = k.id)
                OR EXISTS (SELECT 1 FROM documents_vente d WHERE d.categorie_comptable_id = k.id),
                k.categorie_tva, k.code_exoneration, k.taux_autoliquidation
           FROM categories_comptables k ORDER BY k.ordre, k.nom",
    )?;
    let liste = stmt
        .query_map([], |r| {
            Ok(CategorieComptable {
                id: r.get(0)?,
                nom: r.get(1)?,
                taux_tva_vente_id: r.get(2)?,
                taux_tva_achat_id: r.get(3)?,
                compte_vente: r.get(4)?,
                compte_achat: r.get(5)?,
                mention: r.get(6)?,
                professionnels_seulement: r.get(7)?,
                actif: r.get(8)?,
                ordre: r.get(9)?,
                utilise: r.get(10)?,
                categorie_tva: r.get(11)?,
                code_exoneration: r.get(12)?,
                taux_autoliquidation: r.get(13)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

fn verifier_taux(conn: &Connection, champ: &str, id: Option<i64>) -> Resultat<()> {
    tiers::verifier_reference(conn, tiers::Referentiel::TauxTva, champ, id, None)
}

/// Crée (sans `id`) ou modifie une catégorie. Renvoie son identifiant.
pub fn enregistrer(conn: &Connection, saisie: CategorieComptable) -> Resultat<i64> {
    let nom = saisie.nom.trim().to_string();
    if nom.is_empty() {
        return erreur("nom", tr!("Le nom de la catégorie est obligatoire."));
    }
    let existe: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM categories_comptables WHERE nom = ?1 COLLATE NOCASE AND id IS NOT ?2)",
        rusqlite::params![nom, saisie.id],
        |r| r.get(0),
    )?;
    if existe {
        return erreur("nom", tr!("Une catégorie porte déjà ce nom."));
    }
    let ancienne = match saisie.id {
        Some(id) => Some(
            lister(conn)?
                .into_iter()
                .find(|k| k.id == Some(id))
                .ok_or_else(|| crate::error::AppError::validation("id", tr!("Catégorie introuvable.")))?,
        ),
        None => None,
    };
    verifier_taux(conn, "tauxTvaVenteId", saisie.taux_tva_vente_id)?;
    verifier_taux(conn, "tauxTvaAchatId", saisie.taux_tva_achat_id)?;
    let compte_vente = texte(saisie.compte_vente);
    let compte_achat = texte(saisie.compte_achat);
    if let Some(c) = &compte_vente {
        if !c.starts_with('7') {
            return erreur("compteVente", tr!("Le compte de vente est un compte de classe 7 (ex. 706)."));
        }
        tiers::verifier_compte(conn, "compteVente", c, ancienne.as_ref().and_then(|a| a.compte_vente.as_deref()))?;
    }
    if let Some(c) = &compte_achat {
        if !(c.starts_with('6') || c.starts_with('2')) {
            return erreur("compteAchat", tr!("Le compte d'achat est un compte de classe 6 (ou 2)."));
        }
        tiers::verifier_compte(conn, "compteAchat", c, ancienne.as_ref().and_then(|a| a.compte_achat.as_deref()))?;
    }
    let (categorie_tva, code_exoneration) =
        crate::impression::facturx::verifier_categorie(saisie.categorie_tva.as_deref(), saisie.code_exoneration.as_deref())?;
    if categorie_tva.is_some() && saisie.taux_tva_vente_id.is_none() {
        return erreur("categorieTva", tr!("La catégorie de TVA ne s'applique qu'avec un taux de vente imposé."));
    }
    if !(0..=10_000).contains(&saisie.taux_autoliquidation) {
        return erreur("tauxAutoliquidation", tr!("Taux entre 0 et 100 %."));
    }
    let valeurs = named_params! {
        ":taux_autoliquidation": saisie.taux_autoliquidation,
        ":categorie_tva": categorie_tva,
        ":code_exoneration": code_exoneration,
        ":nom": nom,
        ":taux_vente": saisie.taux_tva_vente_id,
        ":taux_achat": saisie.taux_tva_achat_id,
        ":compte_vente": compte_vente,
        ":compte_achat": compte_achat,
        ":mention": texte(saisie.mention),
        ":pro": saisie.professionnels_seulement,
        ":actif": saisie.actif,
    };
    match saisie.id {
        Some(id) => {
            let mut avec_id: Vec<(&str, &dyn rusqlite::ToSql)> = valeurs.to_vec();
            avec_id.push((":id", &id));
            conn.execute(
                "UPDATE categories_comptables SET nom = :nom, taux_tva_vente_id = :taux_vente,
                        taux_tva_achat_id = :taux_achat, compte_vente = :compte_vente, compte_achat = :compte_achat,
                        mention = :mention, professionnels_seulement = :pro, actif = :actif,
                        categorie_tva = :categorie_tva, code_exoneration = :code_exoneration,
                        taux_autoliquidation = :taux_autoliquidation
                  WHERE id = :id",
                avec_id.as_slice(),
            )?;
            Ok(id)
        }
        None => {
            conn.execute(
                "INSERT INTO categories_comptables (nom, taux_tva_vente_id, taux_tva_achat_id, compte_vente,
                        compte_achat, mention, professionnels_seulement, actif, categorie_tva, code_exoneration,
                        taux_autoliquidation, ordre)
                 VALUES (:nom, :taux_vente, :taux_achat, :compte_vente, :compte_achat, :mention, :pro, :actif,
                         :categorie_tva, :code_exoneration, :taux_autoliquidation,
                         (SELECT coalesce(max(ordre), 0) + 1 FROM categories_comptables))",
                valeurs,
            )?;
            Ok(conn.last_insert_rowid())
        }
    }
}

/// Supprime une catégorie jamais attribuée ; sinon, il faut la désactiver.
pub fn supprimer(conn: &Connection, id: i64) -> Resultat<()> {
    let utilise: Option<bool> = conn
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM clients WHERE categorie_comptable_id = ?1)
                    OR EXISTS (SELECT 1 FROM fournisseurs WHERE categorie_comptable_id = ?1)
                    OR EXISTS (SELECT 1 FROM documents_vente WHERE categorie_comptable_id = ?1)
               FROM categories_comptables WHERE id = ?1",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    match utilise {
        None => erreur("id", tr!("Catégorie introuvable.")),
        Some(true) => erreur("id", tr!("Cette catégorie est attribuée à des clients, des fournisseurs ou des documents : désactivez-la plutôt.")),
        Some(false) => {
            conn.execute("DELETE FROM categories_comptables WHERE id = ?1", [id])?;
            Ok(())
        }
    }
}

#[tauri::command]
pub async fn lister_categories_comptables(db: State<'_, Db>) -> Resultat<Vec<CategorieComptable>> {
    lister(&*db.connexion()?)
}

#[tauri::command]
pub async fn enregistrer_categorie_comptable(db: State<'_, Db>, categorie: CategorieComptable) -> Resultat<i64> {
    enregistrer(&*db.connexion()?, categorie)
}

#[tauri::command]
pub async fn supprimer_categorie_comptable(db: State<'_, Db>, id: i64) -> Resultat<()> {
    supprimer(&*db.connexion()?, id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::ouvrir_en_memoire;

    #[test]
    fn categories_initiales_et_regles() {
        let conn = ouvrir_en_memoire();
        let liste = lister(&conn).unwrap();
        let noms: Vec<&str> = liste.iter().map(|k| k.nom.as_str()).collect();
        assert_eq!(noms, ["Sous-traitance BTP (autoliquidation)", "Union européenne", "Export hors UE"]);
        assert!(liste.iter().all(|k| k.taux_tva_vente_id.is_some()));

        let nouvelle = CategorieComptable { nom: "Export".into(), actif: true, ..Default::default() };
        let id = enregistrer(&conn, CategorieComptable { compte_vente: Some("706".into()), ..nouvelle.clone() }).unwrap();
        assert!(enregistrer(&conn, CategorieComptable { nom: "export".into(), ..nouvelle.clone() }).is_err(), "nom en double");
        assert!(enregistrer(&conn, CategorieComptable { id: Some(id), compte_vente: Some("601".into()), ..nouvelle.clone() }).is_err());
        assert!(enregistrer(&conn, CategorieComptable { id: Some(id), compte_achat: Some("601".into()), ..nouvelle }).is_ok());

        // Attribuée à un client : suppression refusée.
        conn.execute(
            "INSERT INTO clients (code, type, raison_sociale, compte_collectif, categorie_comptable_id)
             VALUES ('CLI00001', 'entreprise', 'Hôtel', '411', ?1)",
            [id],
        )
        .unwrap();
        assert!(supprimer(&conn, id).is_err());
        conn.execute("DELETE FROM clients", []).unwrap();
        supprimer(&conn, id).unwrap();
    }
}
