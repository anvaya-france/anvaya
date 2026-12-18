//! Familles d'articles (Bibliothèque › Référentiel › Familles d'articles) : arborescence.
//!
//! Comptes, mode de prix, coefficient et taux de TVA sont hérités par les articles qui ne
//! les fixent pas (la famille, puis les familles parentes : `heritage.rs`).

use std::collections::HashMap;

use rusqlite::{named_params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use tauri::State;

use super::catalogue_propre;
use crate::commun::saisie::texte;
use crate::db::Db;
use crate::error::{AppError, Resultat};
use crate::tr;
use crate::tiers;

/// Profondeur maximale de l'arborescence (garde-fou contre les boucles).
const PROFONDEUR_MAX: usize = 16;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FamilleArticle {
    #[serde(default)]
    pub id: Option<i64>,
    pub parent_id: Option<i64>,
    /// Code unique dans le catalogue ; vide à l'enregistrement : construit à partir du nom.
    #[serde(default)]
    pub code: Option<String>,
    pub nom: String,
    pub compte_vente: Option<String>,
    pub compte_achat: Option<String>,
    pub taux_tva_id: Option<i64>,
    /// Mode de prix des articles qui n'en fixent pas (fixe ou coefficient) ; vide : celui de la famille parente.
    #[serde(default)]
    pub mode_prix: Option<super::ModePrix>,
    /// Coefficient de vente (millièmes) des articles qui n'en fixent pas.
    pub coefficient: Option<i64>,
    #[serde(default = "vrai")]
    pub actif: bool,
    #[serde(default)]
    pub ordre: i64,
    /// Articles directement dans la famille (lecture seule).
    #[serde(default)]
    pub articles: i64,
    /// Sous-familles directes (lecture seule).
    #[serde(default)]
    pub enfants: i64,
    /// Propriétés attendues sur les articles de la famille et de ses sous-familles (étape C4a).
    #[serde(default)]
    pub proprietes: Vec<ProprieteAttendue>,
}

/// Propriété attendue par une famille ; obligatoire : sa valeur doit être indiquée.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProprieteAttendue {
    pub propriete_id: i64,
    #[serde(default)]
    pub obligatoire: bool,
}

fn vrai() -> bool {
    true
}

fn erreur<T>(champ: &str, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

pub fn lister(conn: &Connection) -> Resultat<Vec<FamilleArticle>> {
    let mut stmt = conn.prepare(
        "SELECT f.id, f.parent_id, f.nom, f.compte_vente, f.compte_achat, f.taux_tva_id, f.coefficient, f.actif, f.ordre,
                (SELECT count(*) FROM articles a WHERE a.famille_id = f.id),
                (SELECT count(*) FROM familles_articles e WHERE e.parent_id = f.id),
                f.code, f.mode_prix
           FROM familles_articles f
          WHERE f.catalogue_id = ?1
          ORDER BY f.ordre, f.nom COLLATE NOCASE",
    )?;
    let liste = stmt
        .query_map([catalogue_propre(conn)?], |r| {
            Ok(FamilleArticle {
                id: r.get(0)?,
                parent_id: r.get(1)?,
                code: r.get(11)?,
                mode_prix: r.get::<_, Option<String>>(12)?.as_deref().and_then(super::ModePrix::parse),
                nom: r.get(2)?,
                compte_vente: r.get(3)?,
                compte_achat: r.get(4)?,
                taux_tva_id: r.get(5)?,
                coefficient: r.get(6)?,
                actif: r.get(7)?,
                ordre: r.get(8)?,
                articles: r.get(9)?,
                enfants: r.get(10)?,
                proprietes: Vec::new(),
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut liste = liste;
    let mut attendues: HashMap<i64, Vec<ProprieteAttendue>> = HashMap::new();
    let mut stmt = conn.prepare("SELECT famille_id, propriete_id, obligatoire FROM familles_proprietes ORDER BY famille_id, ordre, propriete_id")?;
    let lignes = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, ProprieteAttendue { propriete_id: r.get(1)?, obligatoire: r.get(2)? })))?;
    for l in lignes {
        let (famille, attendue) = l?;
        attendues.entry(famille).or_default().push(attendue);
    }
    for f in &mut liste {
        f.proprietes = f.id.and_then(|id| attendues.remove(&id)).unwrap_or_default();
    }
    Ok(liste)
}

/// Parents de chaque famille (pour remonter l'arborescence sans requête par niveau).
pub fn parents(conn: &Connection) -> Resultat<HashMap<i64, Option<i64>>> {
    let mut stmt = conn.prepare("SELECT id, parent_id FROM familles_articles")?;
    let map = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<HashMap<i64, Option<i64>>>>()?;
    Ok(map)
}

/// La famille et ses ancêtres, de la plus proche à la racine.
pub fn chaine(parents: &HashMap<i64, Option<i64>>, famille: Option<i64>) -> Vec<i64> {
    let mut chaine = Vec::new();
    let mut courante = famille;
    while let Some(id) = courante {
        if chaine.contains(&id) || chaine.len() >= PROFONDEUR_MAX {
            break;
        }
        chaine.push(id);
        courante = parents.get(&id).copied().flatten();
    }
    chaine
}

/// Chemin lisible « Bois massif › Chêne ».
pub fn chemin(conn: &Connection, famille: i64) -> Resultat<String> {
    let parents = parents(conn)?;
    let mut noms = Vec::new();
    for id in chaine(&parents, Some(famille)).into_iter().rev() {
        let nom: String = conn.query_row("SELECT nom FROM familles_articles WHERE id = ?1", [id], |r| r.get(0))?;
        noms.push(nom);
    }
    Ok(noms.join(" › "))
}

/// Compte hérité de la famille ou d'une famille parente : (numéro, nom de la famille).
pub fn compte_herite(conn: &Connection, famille: Option<i64>, vente: bool) -> Resultat<Option<(String, String)>> {
    let colonne = if vente { "compte_vente" } else { "compte_achat" };
    for id in chaine(&parents(conn)?, famille) {
        let trouve: Option<(Option<String>, String)> = conn
            .query_row(&format!("SELECT {colonne}, nom FROM familles_articles WHERE id = ?1"), [id], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()?;
        if let Some((Some(compte), nom)) = trouve {
            return Ok(Some((compte, nom)));
        }
    }
    Ok(None)
}

/// Vérifie un compte de famille ou d'article : classe 7 pour la vente, 6 (ou 2) pour l'achat.
pub fn verifier_compte_catalogue(
    conn: &Connection,
    champ: &str,
    compte: &str,
    vente: bool,
    ancien: Option<&str>,
) -> Resultat<()> {
    let classe_ok = if vente { compte.starts_with('7') } else { compte.starts_with('6') || compte.starts_with('2') };
    if !classe_ok {
        return erreur(
            champ,
            if vente {
                tr!("Un compte de vente est un compte de classe 7 (ex. 704).")
            } else {
                tr!("Un compte d'achat est un compte de classe 6 (ex. 601), ou 2 pour une immobilisation.")
            },
        );
    }
    tiers::verifier_compte(conn, champ, compte, ancien)
}

/// Longueur maximale d'un code construit à partir du nom.
const LONGUEUR_CODE: usize = 20;

fn code_pris(conn: &Connection, catalogue: i64, code: &str, id: Option<i64>) -> Resultat<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM familles_articles WHERE catalogue_id = ?1 AND code = ?2 COLLATE NOCASE AND id IS NOT ?3)",
        rusqlite::params![catalogue, code, id],
        |r| r.get(0),
    )?)
}

/// Code lisible construit à partir du nom (commun::saisie::code_depuis_nom), libre dans le catalogue.
fn code_depuis_nom(conn: &Connection, catalogue: i64, nom: &str, id: Option<i64>) -> Resultat<String> {
    crate::commun::saisie::code_depuis_nom(nom, LONGUEUR_CODE, "FAMILLE", |code| code_pris(conn, catalogue, code, id))
}

pub fn enregistrer(conn: &Connection, saisie: FamilleArticle) -> Resultat<i64> {
    let Some(nom) = texte(Some(saisie.nom.clone())) else {
        return erreur("nom", tr!("Le nom de la famille est obligatoire."));
    };
    let ancienne = match saisie.id {
        Some(id) => Some(
            lister(conn)?
                .into_iter()
                .find(|f| f.id == Some(id))
                .ok_or_else(|| AppError::validation("id", tr!("Famille introuvable.")))?,
        ),
        None => None,
    };
    if let Some(parent) = saisie.parent_id {
        if !super::famille_propre(conn, parent)? {
            return erreur("parentId", tr!("La famille parente n'existe pas."));
        }
        if let Some(id) = saisie.id {
            if chaine(&parents(conn)?, Some(parent)).contains(&id) {
                return erreur("parentId", tr!("Une famille ne peut pas être rangée dans l'une de ses sous-familles."));
            }
        }
    }
    let catalogue = catalogue_propre(conn)?;
    let existe: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM familles_articles
                         WHERE catalogue_id = ?4 AND coalesce(parent_id, 0) = coalesce(?1, 0) AND nom = ?2 COLLATE NOCASE
                           AND id IS NOT ?3)",
        rusqlite::params![saisie.parent_id, nom, saisie.id, catalogue],
        |r| r.get(0),
    )?;
    if existe {
        return erreur("nom", tr!("Une famille de ce nom existe déjà à cet endroit."));
    }
    let code = match texte(saisie.code.clone()) {
        Some(code) => {
            if code_pris(conn, catalogue, &code, saisie.id)? {
                return Err(AppError::Doublon { champ: "code".into(), message: tr!("Ce code est déjà utilisé par une autre famille.") });
            }
            code
        }
        None => code_depuis_nom(conn, catalogue, &nom, saisie.id)?,
    };
    let compte_vente = texte(saisie.compte_vente);
    let compte_achat = texte(saisie.compte_achat);
    if let Some(c) = &compte_vente {
        verifier_compte_catalogue(conn, "compteVente", c, true, ancienne.as_ref().and_then(|a| a.compte_vente.as_deref()))?;
    }
    if let Some(c) = &compte_achat {
        verifier_compte_catalogue(conn, "compteAchat", c, false, ancienne.as_ref().and_then(|a| a.compte_achat.as_deref()))?;
    }
    tiers::verifier_reference(
        conn,
        tiers::Referentiel::TauxTva,
        "tauxTvaId",
        saisie.taux_tva_id,
        ancienne.as_ref().and_then(|a| a.taux_tva_id),
    )?;
    if saisie.coefficient.is_some_and(|c| c <= 0) {
        return erreur("coefficient", tr!("Le coefficient doit être positif (ex. 1,35)."));
    }
    if saisie.mode_prix == Some(super::ModePrix::Composants) {
        return erreur("modePrix", tr!("Une famille propose un prix fixe ou au coefficient."));
    }
    // Propriétés attendues : connues du catalogue, chacune une fois.
    for (i, a) in saisie.proprietes.iter().enumerate() {
        let champ = format!("proprietes.{i}.proprieteId");
        let existe: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM proprietes WHERE id = ?1 AND catalogue_id = ?2)",
            [a.propriete_id, catalogue],
            |r| r.get(0),
        )?;
        if !existe {
            return erreur(&champ, tr!("Propriété introuvable."));
        }
        if saisie.proprietes[..i].iter().any(|b| b.propriete_id == a.propriete_id) {
            return erreur(&champ, tr!("Cette propriété est déjà attendue."));
        }
    }
    let valeurs = named_params! {
        ":parent_id": saisie.parent_id,
        ":code": code,
        ":nom": nom,
        ":compte_vente": compte_vente,
        ":compte_achat": compte_achat,
        ":taux_tva_id": saisie.taux_tva_id,
        ":coefficient": saisie.coefficient,
        ":mode_prix": saisie.mode_prix.map(|m| m.as_str()),
        ":actif": saisie.actif,
    };
    match saisie.id {
        Some(id) => {
            let mut avec_id: Vec<(&str, &dyn rusqlite::ToSql)> = valeurs.to_vec();
            avec_id.push((":id", &id));
            conn.execute(
                "UPDATE familles_articles SET parent_id = :parent_id, code = :code, nom = :nom, compte_vente = :compte_vente,
                        compte_achat = :compte_achat, taux_tva_id = :taux_tva_id, coefficient = :coefficient,
                        mode_prix = :mode_prix, actif = :actif
                  WHERE id = :id",
                avec_id.as_slice(),
            )?;
            ecrire_attendues(conn, id, &saisie.proprietes)?;
            Ok(id)
        }
        None => {
            conn.execute(
                "INSERT INTO familles_articles (catalogue_id, parent_id, code, nom, compte_vente, compte_achat, taux_tva_id,
                        coefficient, mode_prix, actif, ordre)
                 VALUES ((SELECT id FROM catalogues WHERE type = 'propre'), :parent_id, :code, :nom, :compte_vente,
                         :compte_achat, :taux_tva_id, :coefficient, :mode_prix, :actif,
                         (SELECT coalesce(max(ordre), 0) + 1 FROM familles_articles))",
                valeurs,
            )?;
            let id = conn.last_insert_rowid();
            ecrire_attendues(conn, id, &saisie.proprietes)?;
            Ok(id)
        }
    }
}

fn ecrire_attendues(conn: &Connection, famille: i64, attendues: &[ProprieteAttendue]) -> Resultat<()> {
    conn.execute("DELETE FROM familles_proprietes WHERE famille_id = ?1", [famille])?;
    for (ordre, a) in attendues.iter().enumerate() {
        conn.execute(
            "INSERT INTO familles_proprietes (famille_id, propriete_id, obligatoire, ordre) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![famille, a.propriete_id, a.obligatoire, ordre as i64],
        )?;
    }
    Ok(())
}

/// Supprime une famille vide : ni sous-famille, ni article, ni remise client.
pub fn supprimer(conn: &Connection, id: i64) -> Resultat<()> {
    let compte = |sql: &str| -> Resultat<i64> { Ok(conn.query_row(sql, [id], |r| r.get(0))?) };
    let existe: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM familles_articles WHERE id = ?1)", [id], |r| r.get(0))?;
    if !existe {
        return erreur("id", tr!("Famille introuvable."));
    }
    if !super::famille_propre(conn, id)? {
        return erreur("id", tr!("Cette famille appartient à un catalogue fournisseur : elle suit ses imports."));
    }
    if compte("SELECT count(*) FROM familles_articles WHERE famille_liee_id = ?1")? + compte("SELECT count(*) FROM catalogues WHERE famille_liee_id = ?1")? > 0 {
        return erreur("id", tr!("Des familles de catalogues fournisseurs sont liées à cette famille : retirez le lien d'abord."));
    }
    if compte("SELECT count(*) FROM familles_articles WHERE parent_id = ?1")? > 0 {
        return erreur("id", tr!("Cette famille contient des sous-familles : supprimez-les ou déplacez-les d'abord."));
    }
    let articles = compte("SELECT count(*) FROM articles WHERE famille_id = ?1")?;
    if articles > 0 {
        return erreur("id", tr!("Cette famille contient {articles} article(s) : déplacez-les ou désactivez la famille.", articles = articles));
    }
    if compte("SELECT count(*) FROM remises_clients WHERE famille_id = ?1")? > 0 {
        return erreur("id", tr!("Des clients ont une remise sur cette famille : retirez-la de leur fiche d'abord."));
    }
    conn.execute("DELETE FROM familles_articles WHERE id = ?1", [id])?;
    Ok(())
}

#[tauri::command]
pub async fn lister_familles_articles(db: State<'_, Db>) -> Resultat<Vec<FamilleArticle>> {
    lister(&*db.connexion()?)
}

#[tauri::command]
pub async fn enregistrer_famille_article(db: State<'_, Db>, famille: FamilleArticle) -> Resultat<i64> {
    // La famille et ses propriétés attendues, ensemble ou pas du tout.
    let mut conn = db.connexion()?;
    let tx = conn.transaction()?;
    let id = enregistrer(&tx, famille)?;
    tx.commit()?;
    Ok(id)
}

#[tauri::command]
pub async fn supprimer_famille_article(db: State<'_, Db>, id: i64) -> Resultat<()> {
    supprimer(&*db.connexion()?, id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::ouvrir_en_memoire;

    fn famille(nom: &str, parent: Option<i64>) -> FamilleArticle {
        FamilleArticle { nom: nom.into(), parent_id: parent, actif: true, ..Default::default() }
    }

    #[test]
    fn arborescence_noms_et_boucles() {
        let conn = ouvrir_en_memoire();
        let bois = enregistrer(&conn, FamilleArticle { compte_vente: Some("701".into()), ..famille("Bois massif", None) }).unwrap();
        let chene = enregistrer(&conn, famille("Chêne", Some(bois))).unwrap();
        let rouvre = enregistrer(&conn, famille("Chêne rouvre", Some(chene))).unwrap();
        assert!(enregistrer(&conn, famille("bois MASSIF", None)).is_err(), "même nom à la racine");
        enregistrer(&conn, famille("Chêne", None)).unwrap();
        // Ranger « Bois massif » dans sa propre sous-famille : refusé.
        assert!(enregistrer(&conn, FamilleArticle { id: Some(bois), ..famille("Bois massif", Some(rouvre)) }).is_err());

        assert_eq!(chemin(&conn, rouvre).unwrap(), "Bois massif › Chêne › Chêne rouvre");
        assert_eq!(compte_herite(&conn, Some(rouvre), true).unwrap(), Some(("701".into(), "Bois massif".into())));
        assert_eq!(compte_herite(&conn, Some(rouvre), false).unwrap(), None);

        // Comptes contrôlés : classe 7 pour la vente.
        assert!(enregistrer(&conn, FamilleArticle { compte_vente: Some("601".into()), ..famille("Divers", None) }).is_err());
        assert!(enregistrer(&conn, FamilleArticle { compte_achat: Some("601".into()), ..famille("Divers", None) }).is_ok());

        assert!(supprimer(&conn, chene).is_err(), "elle contient une sous-famille");
        supprimer(&conn, rouvre).unwrap();
        supprimer(&conn, chene).unwrap();
    }
}
