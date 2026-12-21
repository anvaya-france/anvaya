//! Scellement : chaque enregistrement du journal porte l'empreinte du précédent, sa propre
//! empreinte et sa signature. Format (docs/conformite.md « Format d'un enregistrement ») :
//! - le message est le JSON canonique (clés triées, sans espace, entiers seulement) de l'objet
//!   `{numero, horodatage, type, entite, entiteId, contenu, operateur, compte, poste, version,
//!   build, essai, totalVentes, totalVentesAbsolu, totalEncaissements, totalEncaissementsAbsolu,
//!   precedente, cle}` ;
//! - l'empreinte est son SHA-256, en hexadécimal ;
//! - la signature est la signature Ed25519 de l'empreinte (ses 64 caractères ASCII), par `cle`.

use std::sync::atomic::{AtomicBool, Ordering};

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Map, Value};

use super::cles::{self, Cle};
use super::{contenus, operateur};
use crate::error::Resultat;
use crate::impression::fichiers::empreinte;

/// Empreinte « précédente » du tout premier enregistrement.
pub const ORIGINE: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// Une horloge en retard de plus de cinq minutes sur le dernier enregistrement est suspecte.
const TOLERANCE_HORLOGE_S: i64 = 300;

/// JSON canonique : clés triées, sans espace.
pub fn canonique(v: &Value) -> String {
    match v {
        Value::Object(m) => {
            let mut cles: Vec<&String> = m.keys().collect();
            cles.sort();
            let champs: Vec<String> = cles.iter().map(|k| format!("{}:{}", Value::String((*k).clone()), canonique(&m[*k]))).collect();
            format!("{{{}}}", champs.join(","))
        }
        Value::Array(a) => format!("[{}]", a.iter().map(canonique).collect::<Vec<_>>().join(",")),
        autre => autre.to_string(),
    }
}

/// Totaux perpétuels, en centimes : ventes (factures − avoirs) et encaissements (reçus − rendus,
/// rejetés, annulés), en valeur nette et en valeur absolue.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Totaux {
    pub ventes: i64,
    pub ventes_absolu: i64,
    pub encaissements: i64,
    pub encaissements_absolu: i64,
}

impl Totaux {
    /// Les totaux après un enregistrement de ce type et de ce contenu (une reprise compte comme
    /// la pièce reprise).
    pub fn apres(self, type_enregistrement: &str, contenu: &Value) -> Totaux {
        let n = |cle: &str| contenu.get(cle).and_then(Value::as_i64).unwrap_or(0);
        let mut t = self;
        match type_enregistrement.strip_prefix("reprise_").unwrap_or(type_enregistrement) {
            "facture" => {
                t.ventes += n("totalTtc");
                t.ventes_absolu += n("totalTtc").abs();
            }
            "avoir" => {
                t.ventes -= n("totalTtc");
                t.ventes_absolu += n("totalTtc").abs();
            }
            "encaissement" => {
                t.encaissements += n("montant");
                t.encaissements_absolu += n("montant");
            }
            "remboursement" => {
                t.encaissements -= n("montant");
                t.encaissements_absolu += n("montant");
            }
            "rejet" | "annulation" => {
                let sens = if contenu.get("sens").and_then(Value::as_str) == Some("remboursement") { 1 } else { -1 };
                t.encaissements += sens * n("montant");
                t.encaissements_absolu += n("montant");
            }
            _ => {}
        }
        t
    }
}

/// Un enregistrement du journal, tel que stocké.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Enregistrement {
    pub numero: i64,
    pub horodatage: String,
    #[serde(rename = "type")]
    pub type_enregistrement: String,
    pub entite: Option<String>,
    pub entite_id: Option<i64>,
    pub contenu: String,
    pub operateur: String,
    pub compte: String,
    pub poste: String,
    pub version: String,
    pub build: String,
    pub essai: bool,
    pub totaux: Totaux,
    pub precedente: String,
    pub empreinte: String,
    pub cle: String,
    pub signature: String,
}

impl Enregistrement {
    /// Le message dont l'empreinte est calculée.
    pub fn message(&self) -> String {
        let contenu: Value = serde_json::from_str(&self.contenu).unwrap_or(Value::Null);
        canonique(&json!({
            "numero": self.numero,
            "horodatage": self.horodatage,
            "type": self.type_enregistrement,
            "entite": self.entite,
            "entiteId": self.entite_id,
            "contenu": contenu,
            "operateur": self.operateur,
            "compte": self.compte,
            "poste": self.poste,
            "version": self.version,
            "build": self.build,
            "essai": self.essai,
            "totalVentes": self.totaux.ventes,
            "totalVentesAbsolu": self.totaux.ventes_absolu,
            "totalEncaissements": self.totaux.encaissements,
            "totalEncaissementsAbsolu": self.totaux.encaissements_absolu,
            "precedente": self.precedente,
            "cle": self.cle,
        }))
    }
}

pub const COLONNES: &str = "j.numero, j.horodatage, j.type, j.entite, j.entite_id, j.contenu, j.operateur, j.compte, j.poste, j.version, j.build,
    j.essai, j.total_ventes, j.total_ventes_absolu, j.total_encaissements, j.total_encaissements_absolu, j.precedente, j.empreinte,
    c.cle_publique, j.signature";

pub fn depuis_ligne(r: &rusqlite::Row<'_>) -> rusqlite::Result<Enregistrement> {
    Ok(Enregistrement {
        numero: r.get(0)?,
        horodatage: r.get(1)?,
        type_enregistrement: r.get(2)?,
        entite: r.get(3)?,
        entite_id: r.get(4)?,
        contenu: r.get(5)?,
        operateur: r.get(6)?,
        compte: r.get(7)?,
        poste: r.get(8)?,
        version: r.get(9)?,
        build: r.get(10)?,
        essai: r.get(11)?,
        totaux: Totaux { ventes: r.get(12)?, ventes_absolu: r.get(13)?, encaissements: r.get(14)?, encaissements_absolu: r.get(15)? },
        precedente: r.get(16)?,
        empreinte: r.get(17)?,
        cle: r.get(18)?,
        signature: r.get(19)?,
    })
}

/// Le dernier enregistrement du journal.
pub fn dernier(conn: &Connection) -> Resultat<Option<Enregistrement>> {
    Ok(conn
        .query_row(
            &format!("SELECT {COLONNES} FROM journal_scelle j JOIN cles_scellement c ON c.id = j.cle_id ORDER BY j.numero DESC LIMIT 1"),
            [],
            depuis_ligne,
        )
        .optional()?)
}

/// Version d'anvaya qui scelle.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Commit d'où vient un build officiel (posé par `scripts/construire-version.mjs`).
pub fn commit() -> Option<&'static str> {
    option_env!("ANVAYA_COMMIT")
}

/// Société d'essai (« mode école ») : ses enregistrements portent la marque d'essai.
pub fn essai(conn: &Connection) -> Resultat<bool> {
    Ok(conn.query_row("SELECT essai FROM societe WHERE id = 1", [], |r| r.get(0)).optional()?.unwrap_or(false))
}

/// Déclare la société comme société d'essai (définitif ; refusé si elle a déjà des ventes ou
/// des règlements scellés). C'est scellé.
pub fn declarer_essai(conn: &Connection) -> Resultat<()> {
    if essai(conn)? {
        return Ok(());
    }
    conn.execute("UPDATE societe SET essai = 1 WHERE id = 1", []).map_err(crate::error::AppError::from)?;
    sceller(conn, "societe_essai", None, json!({ "essai": true }))?;
    Ok(())
}

/// Nature du build : un build de développement le dit ; un build de version est « non officiel »
/// tant que le script des versions publiées ne l'a pas marqué (étape F5).
pub fn build() -> &'static str {
    if cfg!(debug_assertions) {
        "developpement"
    } else {
        match option_env!("ANVAYA_BUILD_OFFICIEL") {
            Some(_) => "officiel",
            None => "non officiel", // i18n-ignorer : code technique, libellé à l'écran
        }
    }
}

fn maintenant(conn: &Connection) -> Resultat<String> {
    Ok(conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now')", [], |r| r.get(0))?)
}

/// Secondes entre deux horodatages (`b` − `a`).
fn ecart_s(conn: &Connection, a: &str, b: &str) -> Resultat<i64> {
    Ok(conn.query_row("SELECT CAST(round((julianday(?2) - julianday(?1)) * 86400) AS INTEGER)", params![a, b], |r| r.get(0))?)
}

/// L'horloge en recul n'est signalée qu'une fois par lancement.
static HORLOGE_SIGNALEE: AtomicBool = AtomicBool::new(false);

/// Ajoute un enregistrement au journal, avec la clé du poste. À appeler dans la transaction de
/// l'opération : si le scellement échoue (clé indisponible), l'opération échoue aussi.
pub fn sceller(conn: &Connection, type_enregistrement: &str, entite: Option<(&str, i64)>, contenu: Value) -> Resultat<i64> {
    let cle = cles::active()?;
    sceller_avec(conn, &cle, type_enregistrement, entite, contenu)
}

pub fn sceller_avec(conn: &Connection, cle: &Cle, type_enregistrement: &str, entite: Option<(&str, i64)>, contenu: Value) -> Resultat<i64> {
    let poste = operateur::poste();
    // La clé de ce poste, ajoutée à la base la première fois qu'elle y signe.
    let cle_id: Option<i64> = conn.query_row("SELECT id FROM cles_scellement WHERE cle_publique = ?1", [&cle.publique], |r| r.get(0)).optional()?;
    let cle_id = match cle_id {
        Some(id) => id,
        None => {
            let changement = dernier(conn)?.map(|d| d.cle);
            conn.execute("INSERT INTO cles_scellement (cle_publique, poste) VALUES (?1, ?2)", params![cle.publique, poste])?;
            let id = conn.last_insert_rowid();
            if let Some(ancienne) = changement {
                ajouter(conn, cle, id, "cle", None, json!({ "nouvelle": cle.publique, "precedente": ancienne, "poste": poste }))?;
            }
            id
        }
    };
    let horodatage = maintenant(conn)?;
    if let Some(d) = dernier(conn)?
        && ecart_s(conn, &d.horodatage, &horodatage)? < -TOLERANCE_HORLOGE_S
        && !HORLOGE_SIGNALEE.swap(true, Ordering::Relaxed)
    {
        ajouter(conn, cle, cle_id, "horloge_en_recul", None, json!({ "dernier": d.horodatage, "maintenant": horodatage }))?;
    }
    ajouter(conn, cle, cle_id, type_enregistrement, entite, contenu)
}

fn ajouter(conn: &Connection, cle: &Cle, cle_id: i64, type_enregistrement: &str, entite: Option<(&str, i64)>, contenu: Value) -> Resultat<i64> {
    let precedent = dernier(conn)?;
    let op = operateur::actuel();
    let mut e = Enregistrement {
        numero: precedent.as_ref().map_or(1, |p| p.numero + 1),
        horodatage: maintenant(conn)?,
        type_enregistrement: type_enregistrement.to_string(),
        entite: entite.map(|(e, _)| e.to_string()),
        entite_id: entite.map(|(_, i)| i),
        contenu: canonique(&contenu),
        operateur: op.nom,
        compte: op.compte,
        poste: op.poste,
        version: version().to_string(),
        build: build().to_string(),
        essai: essai(conn)?,
        totaux: precedent.as_ref().map(|p| p.totaux).unwrap_or_default().apres(type_enregistrement, &contenu),
        precedente: precedent.as_ref().map_or_else(|| ORIGINE.to_string(), |p| p.empreinte.clone()),
        empreinte: String::new(),
        cle: cle.publique.clone(),
        signature: String::new(),
    };
    e.empreinte = empreinte(e.message().as_bytes());
    e.signature = cle.signer(e.empreinte.as_bytes());
    conn.execute(
        "INSERT INTO journal_scelle (numero, horodatage, type, entite, entite_id, contenu, operateur, compte, poste, version, build, essai,
                                     total_ventes, total_ventes_absolu, total_encaissements, total_encaissements_absolu,
                                     precedente, empreinte, cle_id, signature)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)",
        params![
            e.numero,
            e.horodatage,
            e.type_enregistrement,
            e.entite,
            e.entite_id,
            e.contenu,
            e.operateur,
            e.compte,
            e.poste,
            e.version,
            e.build,
            e.essai,
            e.totaux.ventes,
            e.totaux.ventes_absolu,
            e.totaux.encaissements,
            e.totaux.encaissements_absolu,
            e.precedente,
            e.empreinte,
            cle_id,
            e.signature
        ],
    )?;
    Ok(e.numero)
}

// ---------------------------------------------------------------------------
// Pièces : chaque point d'appel scelle avec le contenu calculé depuis la base.
// ---------------------------------------------------------------------------

/// Facture ou avoir qui vient d'être émis.
pub fn sceller_vente(conn: &Connection, id: i64) -> Resultat<()> {
    if let Some((type_document, contenu)) = contenus::vente(conn, id)? {
        sceller(conn, &type_document, Some(("document_vente", id)), contenu)?;
    }
    Ok(())
}

/// Règlement reçu ou remboursement qui vient d'être enregistré.
pub fn sceller_reglement(conn: &Connection, id: i64) -> Resultat<()> {
    if let Some((type_reglement, contenu)) = contenus::reglement(conn, id)? {
        sceller(conn, &type_reglement, Some(("reglement", id)), contenu)?;
    }
    Ok(())
}

/// Rejet ou annulation d'un règlement, qui vient d'être enregistré.
pub fn sceller_annulation(conn: &Connection, id: i64) -> Resultat<()> {
    if let Some((type_annulation, contenu)) = contenus::annulation(conn, id)? {
        sceller(conn, &type_annulation, Some(("reglement", id)), contenu)?;
    }
    Ok(())
}

/// Nouvelle répartition d'un encaissement (`reglement`) ou imputations d'un avoir (`avoir`).
pub fn sceller_repartition(conn: &Connection, credit: &str, id: i64) -> Resultat<()> {
    let contenu = contenus::repartition(conn, credit, id)?;
    let (type_enregistrement, entite) = if credit == "avoir" { ("imputation", "document_vente") } else { ("repartition", "reglement") };
    sceller(conn, type_enregistrement, Some((entite, id)), contenu)?;
    Ok(())
}

/// Réglage qui touche les montants ou la numérotation (taux de TVA, numérotation, identité de la
/// société, écart de règlement toléré) : ce qui a changé.
pub fn sceller_reglage(conn: &Connection, reglage: &str, details: Value) -> Resultat<()> {
    let mut contenu = Map::new();
    contenu.insert("reglage".into(), json!(reglage));
    contenu.insert("details".into(), details);
    sceller(conn, "reglage", None, Value::Object(contenu))?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Ouverture d'une base
// ---------------------------------------------------------------------------

/// À l'ouverture d'une base : mise en service du journal (reprise des pièces existantes), ou
/// changement de version d'anvaya ; déclencheurs altérés reposés et signalés.
pub fn a_l_ouverture(conn: &mut Connection) -> Resultat<()> {
    let ecarts = crate::db::ecarts_declencheurs(conn)?;
    if !ecarts.is_empty() {
        crate::db::reposer_declencheurs(conn)?;
    }
    let tx = conn.transaction()?;
    match dernier(&tx)? {
        None => mettre_en_service(&tx)?,
        Some(d) if d.version != version() => {
            sceller(&tx, "version", None, json!({ "de": d.version, "vers": version(), "build": build() }))?;
        }
        Some(_) => {}
    }
    if !ecarts.is_empty() {
        sceller(&tx, "declencheurs_reposes", None, json!({ "ecarts": ecarts }))?;
    }
    // Horodatage chez un tiers choisi à la création de la société : la décision est scellée.
    super::horodatage::sceller_decision(&tx)?;
    // Clôtures automatiques des jours d'activité, des mois et des exercices écoulés (étape F4).
    super::periodes::cloturer(&tx, &crate::ventes::repo::aujourd_hui())?;
    tx.commit()?;
    Ok(())
}

/// Premier enregistrement d'une base : ce qu'elle contient, puis une reprise de chaque pièce
/// existante dans l'ordre où elle a été faite. Les suppressions d'encaissements d'avant (connues
/// du journal d'audit) sont comptées : elles ne peuvent plus être prouvées.
fn mettre_en_service(conn: &Connection) -> Resultat<()> {
    let compter = |sql: &str| -> Resultat<i64> { Ok(conn.query_row(sql, [], |r| r.get(0))?) };
    let factures = compter("SELECT count(*) FROM documents_vente WHERE type = 'facture' AND etat = 'emis'")?;
    let avoirs = compter("SELECT count(*) FROM documents_vente WHERE type = 'avoir' AND etat = 'emis'")?;
    let encaissements = compter("SELECT count(*) FROM reglements_clients WHERE sens = 'encaissement'")?;
    let remboursements = compter("SELECT count(*) FROM reglements_clients WHERE sens = 'remboursement'")?;
    let suppressions = compter("SELECT count(*) FROM journal_audit WHERE entite IN ('reglement', 'remboursement') AND action = 'suppression'")?;
    sceller(
        conn,
        "mise_en_service",
        None,
        json!({
            "factures": factures,
            "avoirs": avoirs,
            "encaissements": encaissements,
            "remboursements": remboursements,
            "suppressionsAnterieures": suppressions,
        }),
    )?;
    let ventes: Vec<i64> = conn
        .prepare("SELECT id FROM documents_vente WHERE type IN ('facture', 'avoir') AND etat = 'emis' ORDER BY coalesce(emis_le, date), id")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in ventes {
        if let Some((t, contenu)) = contenus::vente(conn, id)? {
            sceller(conn, &format!("reprise_{t}"), Some(("document_vente", id)), contenu)?;
        }
    }
    let reglements: Vec<i64> =
        conn.prepare("SELECT id FROM reglements_clients ORDER BY cree_le, id")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    for id in &reglements {
        if let Some((t, contenu)) = contenus::reglement(conn, *id)? {
            sceller(conn, &format!("reprise_{t}"), Some(("reglement", *id)), contenu)?;
        }
    }
    let annules: Vec<i64> = conn
        .prepare("SELECT id FROM reglements_clients WHERE date_rejet IS NOT NULL ORDER BY coalesce(rejet_enregistre_le, modifie_le), id")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in annules {
        if let Some((t, contenu)) = contenus::annulation(conn, id)? {
            sceller(conn, &format!("reprise_{t}"), Some(("reglement", id)), contenu)?;
        }
    }
    Ok(())
}
