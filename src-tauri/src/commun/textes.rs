//! Textes configurables dans la langue d'un document (étape 4d) : modèles d'e-mail, lettres de
//! relance, mentions, CGV, conditions de paiement, pied de page…
//!
//! Le français reste dans la colonne d'origine ; l'anglais et l'espagnol sont dans
//! `textes_traduits` (migration 0043). Un document lit son texte par [`traduit`], dans sa langue :
//! la traduction si elle existe, sinon le français. Seuls les couples (table, champ) de [`TEXTES`]
//! se traduisent. Une ligne supprimée emporte ses traductions (déclencheurs de la migration 0044).

use std::collections::HashMap;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::commun::textes_standard::meme_texte;
use crate::db::Db;
use crate::error::{AppError, Resultat};
use crate::i18n::{self, Langue};
use crate::tr;

/// Comment une table désigne la ligne d'un texte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ligne {
    /// Une ligne par identifiant : la colonne de la clé (`id`, ou `niveau` pour les niveaux de relance).
    ParCle(&'static str),
    /// Paramètre unique : `ligne_id` vaut 1.
    Unique,
}

/// Liste blanche : les textes configurables qui ont une traduction, par table.
pub const TEXTES: &[(&str, Ligne, &[&str])] = &[
    ("modeles_email", Ligne::ParCle("id"), &["objet", "corps"]),
    ("niveaux_relance", Ligne::ParCle("niveau"), &["objet_lettre", "corps_lettre", "objet_email", "corps_email"]),
    ("parametres_relances", Ligne::Unique, &["objet_releve", "corps_releve"]),
    (
        "parametres_documents",
        Ligne::Unique,
        &["penalites_retard", "escompte", "mentions_devis", "mentions_facture", "conditions_generales", "mention_dechets"],
    ),
    ("taux_tva", Ligne::ParCle("id"), &["libelle", "mention"]),
    ("categories_comptables", Ligne::ParCle("id"), &["mention"]),
    ("conditions_paiement", Ligne::ParCle("id"), &["libelle"]),
    ("charte_impression", Ligne::Unique, &["texte_pied"]),
    ("parametres_email", Ligne::Unique, &["signature"]),
];

/// La table (sa façon de désigner une ligne), si elle a des textes traduisibles.
fn table(nom: &str) -> Option<(Ligne, &'static [&'static str])> {
    TEXTES.iter().find(|(t, _, _)| *t == nom).map(|(_, l, c)| (*l, *c))
}

/// Le couple (table, champ) est-il dans la liste blanche ?
pub fn permis(table_nom: &str, champ: &str) -> bool {
    table(table_nom).is_some_and(|(_, champs)| champs.contains(&champ))
}

/// Texte configurable dans `langue` : la traduction si elle existe et n'est pas vide, sinon le
/// français. Le français décide de l'existence du texte : vide, il reste vide dans toutes les
/// langues. Une traduction standard posée automatiquement (`textes_standard`) ne sert que si le
/// français vaut toujours le texte qu'elle traduit. En français, la base n'est pas lue ; en
/// pseudo-langue, le français est encadré de `⟦…⟧` (les tests prouvent ainsi que le texte passe
/// par ici).
pub fn traduit(conn: &Connection, table: &str, ligne_id: i64, champ: &str, langue: Langue, francais: &str) -> String {
    debug_assert!(permis(table, champ), "texte non traduisible : {table}.{champ}");
    if francais.trim().is_empty() {
        return francais.to_string();
    }
    match langue {
        Langue::Fr => francais.to_string(),
        Langue::Pseudo => i18n::pseudo(francais),
        Langue::EnGb | Langue::EsEs => conn
            .query_row(
                "SELECT texte, francais_standard FROM textes_traduits
                  WHERE table_nom = ?1 AND ligne_id = ?2 AND champ = ?3 AND langue = ?4",
                params![table, ligne_id, champ, langue.code()],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)),
            )
            .optional()
            .ok()
            .flatten()
            // Une traduction standard automatique ne vaut que pour le français qu'elle traduit.
            .filter(|(t, source)| !t.trim().is_empty() && source.as_deref().is_none_or(|s| meme_texte(s, francais)))
            .map(|(t, _)| t)
            .unwrap_or_else(|| francais.to_string()),
    }
}

/// Comme [`traduit`], pour un texte facultatif.
pub fn traduit_option(conn: &Connection, table: &str, ligne_id: i64, champ: &str, langue: Langue, francais: Option<&str>) -> Option<String> {
    francais.map(|f| traduit(conn, table, ligne_id, champ, langue, f))
}

/// Une traduction d'un texte configurable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TexteTraduit {
    pub champ: String,
    /// `en-GB` ou `es-ES`.
    pub langue: String,
    pub texte: String,
}

fn table_permise(table_nom: &str) -> Resultat<(Ligne, &'static [&'static str])> {
    table(table_nom).ok_or_else(|| AppError::validation("tableNom", tr!("Ces textes n'ont pas de traduction.")))
}

/// Le français d'un champ de la ligne (`None` : ligne absente ou champ vide).
fn francais(conn: &Connection, table_nom: &str, ligne: Ligne, ligne_id: i64, champ: &str) -> Resultat<Option<String>> {
    let cle = match ligne {
        Ligne::ParCle(cle) => cle,
        Ligne::Unique => "id",
    };
    // Table, clé et champ viennent de la liste blanche.
    Ok(conn
        .query_row(&format!("SELECT {champ} FROM {table_nom} WHERE {cle} = ?1"), [ligne_id], |r| r.get::<_, Option<String>>(0))
        .optional()?
        .flatten())
}

/// Les traductions d'une ligne, tous champs (aucune : liste vide). Une traduction vidée par
/// l'utilisateur n'est pas rendue, ni une traduction automatique dont le français a changé : le
/// document reprend le français.
pub fn lire(conn: &Connection, table_nom: &str, ligne_id: i64) -> Resultat<Vec<TexteTraduit>> {
    let (ligne, _) = table_permise(table_nom)?;
    let mut stmt = conn.prepare(
        "SELECT champ, langue, texte, francais_standard FROM textes_traduits
          WHERE table_nom = ?1 AND ligne_id = ?2 AND texte <> '' ORDER BY champ, langue",
    )?;
    let lus = stmt
        .query_map(params![table_nom, ligne_id], |r| {
            Ok((TexteTraduit { champ: r.get(0)?, langue: r.get(1)?, texte: r.get(2)? }, r.get::<_, Option<String>>(3)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut textes = Vec::with_capacity(lus.len());
    for (t, source) in lus {
        if let Some(source) = source
            && !francais(conn, table_nom, ligne, ligne_id, &t.champ)?.is_some_and(|f| meme_texte(&source, &f))
        {
            continue;
        }
        textes.push(t);
    }
    Ok(textes)
}

/// Remplace les traductions des champs présents dans `textes` (les autres champs de la ligne ne
/// changent pas) : pour chacun de ces champs, une langue absente ou un texte vide supprime sa
/// traduction. Refuse un couple hors de la liste blanche, une langue autre que l'anglais ou
/// l'espagnol, et une ligne qui n'existe pas.
///
/// Traductions standard (`textes_standard`) : renvoyée telle quelle, une traduction automatique
/// le reste ; modifiée, elle devient une traduction saisie. Une traduction vidée par l'utilisateur
/// est gardée vide (le document reprend le français) : la traduction standard ne revient pas à
/// l'ouverture suivante.
pub fn enregistrer(conn: &mut Connection, table_nom: &str, ligne_id: i64, textes: Vec<TexteTraduit>) -> Resultat<()> {
    let (ligne, champs) = table_permise(table_nom)?;
    let existe = match ligne {
        Ligne::Unique => ligne_id == 1,
        // `table_nom` et la clé viennent de la liste blanche.
        Ligne::ParCle(cle) => conn
            .query_row(&format!("SELECT 1 FROM {table_nom} WHERE {cle} = ?1"), [ligne_id], |_| Ok(()))
            .optional()?
            .is_some(),
    };
    if !existe {
        return Err(AppError::validation("ligneId", tr!("Ce texte n'existe plus : enregistrez d'abord le texte français.")));
    }
    for t in &textes {
        if !champs.contains(&t.champ.as_str()) {
            return Err(AppError::validation("champ", tr!("Ce texte n'a pas de traduction.")));
        }
        if !matches!(t.langue.as_str(), "en-GB" | "es-ES") {
            return Err(AppError::validation("langue", tr!("Un texte se traduit en anglais ou en espagnol.")));
        }
    }
    let tx = conn.transaction()?;
    let mut vus: Vec<&str> = textes.iter().map(|t| t.champ.as_str()).collect();
    vus.sort_unstable();
    vus.dedup();
    // Les traductions en place de ces champs, telles que l'écran les a lues (`lire` : une
    // traduction automatique dont le français a changé n'y est pas) : (champ, langue) → (texte,
    // français standard).
    let mut avant: HashMap<(String, String), (String, Option<String>)> = HashMap::new();
    for champ in vus {
        let actuel = francais(&tx, table_nom, ligne, ligne_id, champ)?;
        let mut stmt = tx.prepare(
            "SELECT langue, texte, francais_standard FROM textes_traduits WHERE table_nom = ?1 AND ligne_id = ?2 AND champ = ?3",
        )?;
        for lu in stmt.query_map(params![table_nom, ligne_id, champ], |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?)))? {
            let (langue, texte, source): (String, String, Option<String>) = lu?;
            if source.as_deref().is_none_or(|s| actuel.as_deref().is_some_and(|f| meme_texte(s, f))) {
                avant.insert((champ.to_string(), langue), (texte, source));
            }
        }
        drop(stmt);
        tx.execute("DELETE FROM textes_traduits WHERE table_nom = ?1 AND ligne_id = ?2 AND champ = ?3", params![table_nom, ligne_id, champ])?;
    }
    for t in &textes {
        let texte = t.texte.trim_end();
        let precedente = avant.get(&(t.champ.clone(), t.langue.clone()));
        let (texte, source) = if texte.trim().is_empty() {
            // Vidée : gardée vide, comme une traduction saisie (rien à garder si elle n'existait pas).
            if precedente.is_none_or(|(p, _)| p.is_empty()) {
                continue;
            }
            ("", None)
        } else {
            (texte, precedente.and_then(|(p, source)| if p == texte { source.as_deref() } else { None }))
        };
        tx.execute(
            "INSERT OR REPLACE INTO textes_traduits (table_nom, ligne_id, champ, langue, texte, francais_standard)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![table_nom, ligne_id, t.champ, t.langue, texte, source],
        )?;
    }
    tx.commit()?;
    Ok(())
}

#[tauri::command]
pub async fn lire_textes_traduits(db: State<'_, Db>, table_nom: String, ligne_id: i64) -> Resultat<Vec<TexteTraduit>> {
    let conn = db.connexion()?;
    lire(&conn, &table_nom, ligne_id)
}

#[tauri::command]
pub async fn enregistrer_textes_traduits(db: State<'_, Db>, table_nom: String, ligne_id: i64, textes: Vec<TexteTraduit>) -> Resultat<()> {
    let mut conn = db.connexion()?;
    enregistrer(&mut conn, &table_nom, ligne_id, textes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::ouvrir_en_memoire;

    fn t(champ: &str, langue: &str, texte: &str) -> TexteTraduit {
        TexteTraduit { champ: champ.into(), langue: langue.into(), texte: texte.into() }
    }

    fn modele(conn: &Connection) -> i64 {
        conn.query_row("SELECT min(id) FROM modeles_email", [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn liste_blanche_et_tables_existantes() {
        let conn = ouvrir_en_memoire();
        for (table, ligne, champs) in TEXTES {
            let cle = match ligne {
                Ligne::ParCle(c) => *c,
                Ligne::Unique => "id",
            };
            for champ in champs.iter().chain([&cle]) {
                conn.prepare(&format!("SELECT {champ} FROM {table}")).unwrap_or_else(|e| panic!("{table}.{champ} : {e}"));
            }
        }
        assert!(permis("modeles_email", "objet"));
        assert!(!permis("modeles_email", "nom"));
        assert!(!permis("clients", "nom"));
        assert!(!permis("niveaux_relance", "libelle"));
    }

    #[test]
    fn traduit_repli_sur_le_francais() {
        let mut conn = ouvrir_en_memoire();
        let id = modele(&conn);
        // Français : la base n'est pas lue.
        assert_eq!(traduit(&conn, "modeles_email", id, "objet", Langue::Fr, "Votre facture"), "Votre facture");
        // Sans traduction : le français.
        assert_eq!(traduit(&conn, "modeles_email", id, "objet", Langue::EnGb, "Votre facture"), "Votre facture");
        enregistrer(&mut conn, "modeles_email", id, vec![t("objet", "en-GB", "Your invoice"), t("objet", "es-ES", "  ")]).unwrap();
        assert_eq!(traduit(&conn, "modeles_email", id, "objet", Langue::EnGb, "Votre facture"), "Your invoice");
        assert_eq!(traduit(&conn, "modeles_email", id, "objet", Langue::EsEs, "Votre facture"), "Votre facture");
        assert_eq!(traduit(&conn, "modeles_email", id, "objet", Langue::Fr, "Votre facture"), "Votre facture");
        // Pseudo-langue : le français encadré ; un texte vide reste vide.
        assert_eq!(traduit(&conn, "modeles_email", id, "objet", Langue::Pseudo, "Votre facture"), i18n::pseudo("Votre facture"));
        assert_eq!(traduit(&conn, "modeles_email", id, "objet", Langue::Pseudo, ""), "");
        assert_eq!(traduit(&conn, "modeles_email", id, "objet", Langue::EnGb, ""), "");
        assert_eq!(traduit_option(&conn, "modeles_email", id, "objet", Langue::EnGb, None), None);
    }

    #[test]
    fn enregistrer_remplace_et_supprime() {
        let mut conn = ouvrir_en_memoire();
        let id = modele(&conn);
        enregistrer(
            &mut conn,
            "modeles_email",
            id,
            vec![t("objet", "en-GB", "Your invoice"), t("objet", "es-ES", "Su factura"), t("corps", "en-GB", "Hello")],
        )
        .unwrap();
        assert_eq!(lire(&conn, "modeles_email", id).unwrap().len(), 3);

        // L'objet seul : ses deux langues remplacées (l'espagnol vidé), le corps garde la sienne.
        enregistrer(&mut conn, "modeles_email", id, vec![t("objet", "en-GB", "Invoice {numero}"), t("objet", "es-ES", "")]).unwrap();
        assert_eq!(lire(&conn, "modeles_email", id).unwrap(), vec![t("corps", "en-GB", "Hello"), t("objet", "en-GB", "Invoice {numero}")]);

        // Paramètre unique : ligne 1.
        enregistrer(&mut conn, "parametres_documents", 1, vec![t("conditions_generales", "es-ES", "Condiciones")]).unwrap();
        assert_eq!(lire(&conn, "parametres_documents", 1).unwrap(), vec![t("conditions_generales", "es-ES", "Condiciones")]);
        // Niveau de relance : la clé est le numéro du niveau.
        enregistrer(&mut conn, "niveaux_relance", 2, vec![t("objet_email", "en-GB", "Reminder")]).unwrap();
    }

    #[test]
    fn enregistrer_refuse_hors_liste_ligne_absente_et_langue() {
        let mut conn = ouvrir_en_memoire();
        let id = modele(&conn);
        let refuse = |conn: &mut Connection, table: &str, ligne: i64, textes: Vec<TexteTraduit>, champ: &str| match enregistrer(conn, table, ligne, textes) {
            Err(AppError::Validation { champ: c, .. }) => assert_eq!(c, champ),
            autre => panic!("refus attendu, obtenu {autre:?}"),
        };
        refuse(&mut conn, "clients", 1, vec![t("nom", "en-GB", "x")], "tableNom");
        refuse(&mut conn, "modeles_email", id, vec![t("nom", "en-GB", "x")], "champ");
        refuse(&mut conn, "modeles_email", id, vec![t("objet", "fr", "x")], "langue");
        refuse(&mut conn, "modeles_email", id, vec![t("objet", "qps", "x")], "langue");
        refuse(&mut conn, "modeles_email", id, vec![t("objet", "en", "x")], "langue");
        refuse(&mut conn, "modeles_email", 999_999, vec![t("objet", "en-GB", "x")], "ligneId");
        refuse(&mut conn, "parametres_documents", 2, vec![t("escompte", "en-GB", "x")], "ligneId");
        refuse(&mut conn, "niveaux_relance", 4, vec![t("objet_email", "en-GB", "x")], "ligneId");
        assert!(lire(&conn, "clients", 1).is_err());
        assert!(lire(&conn, "modeles_email", id).unwrap().is_empty());
    }

    #[test]
    fn ligne_supprimee_supprime_ses_traductions() {
        let mut conn = ouvrir_en_memoire();
        let id = modele(&conn);
        let autre: i64 = conn.query_row("SELECT max(id) FROM modeles_email", [], |r| r.get(0)).unwrap();
        assert_ne!(id, autre);
        enregistrer(&mut conn, "modeles_email", id, vec![t("objet", "en-GB", "Your invoice")]).unwrap();
        enregistrer(&mut conn, "modeles_email", autre, vec![t("objet", "en-GB", "Other")]).unwrap();
        crate::email::modeles::supprimer(&conn, id).unwrap();
        assert!(lire(&conn, "modeles_email", id).unwrap().is_empty());
        assert_eq!(lire(&conn, "modeles_email", autre).unwrap().len(), 1);

        // Taux de TVA, condition de paiement, catégorie comptable : même règle (déclencheurs).
        for (table, champ) in [("taux_tva", "mention"), ("conditions_paiement", "libelle"), ("categories_comptables", "mention")] {
            let id: i64 = conn.query_row(&format!("SELECT max(id) FROM {table}"), [], |r| r.get(0)).unwrap();
            enregistrer(&mut conn, table, id, vec![t(champ, "es-ES", "texto")]).unwrap();
            conn.execute_batch("PRAGMA foreign_keys = OFF").unwrap();
            conn.execute(&format!("DELETE FROM {table} WHERE id = ?1"), [id]).unwrap();
            conn.execute_batch("PRAGMA foreign_keys = ON").unwrap();
            assert!(lire(&conn, table, id).unwrap().is_empty(), "{table}");
        }
    }
}
