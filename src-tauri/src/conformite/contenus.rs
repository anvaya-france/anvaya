//! Contenu scellé de chaque pièce, calculé depuis la base. La même fonction sert au scellement
//! et à la vérification : une pièce modifiée après coup (même en SQL) ne donne plus le contenu
//! scellé. Données du BOI-TVA-DECLA-30-10-30 § 50 : numéro, date, total, lignes, taux de TVA,
//! mode de règlement. Le client n'y figure que par son code ; son nom et ses adresses sont
//! couverts par l'empreinte de la pièce (`piece`), sans être recopiés dans le journal, qui ne
//! s'efface jamais (données personnelles).

use rusqlite::{Connection, OptionalExtension};
use serde_json::{json, Value};

use super::scellement::canonique;
use crate::error::Resultat;
use crate::impression::fichiers::empreinte;

/// Facture ou avoir émis : son type (`facture`, `avoir`) et son contenu. `None` : pas une vente émise.
pub fn vente(conn: &Connection, id: i64) -> Resultat<Option<(String, Value)>> {
    let tete: Option<(String, Value, Value)> = conn
        .query_row(
            "SELECT type, nature, numero, date, emis_le, client_code, total_ht, total_tva, total_ttc, net_a_payer, retenue_garantie,
                    client_nom, client_type, client_siret, client_tva, adresse_facturation, adresse_chantier, contact, objet,
                    reference_client, condition_paiement, date_echeance, mentions, emetteur, client_pays, client_identifiant
               FROM documents_vente WHERE id = ?1 AND type IN ('facture', 'avoir') AND etat = 'emis'",
            [id],
            |r| {
                let contenu = json!({
                    "type": r.get::<_, String>(0)?,
                    "nature": r.get::<_, String>(1)?,
                    "numero": r.get::<_, Option<String>>(2)?,
                    "date": r.get::<_, String>(3)?,
                    "emisLe": r.get::<_, Option<String>>(4)?,
                    "client": r.get::<_, String>(5)?,
                    "totalHt": r.get::<_, i64>(6)?,
                    "totalTva": r.get::<_, i64>(7)?,
                    "totalTtc": r.get::<_, i64>(8)?,
                    "netAPayer": r.get::<_, i64>(9)?,
                    "retenue": r.get::<_, i64>(10)?,
                });
                let piece = json!({
                    "clientNom": r.get::<_, String>(11)?,
                    "clientType": r.get::<_, String>(12)?,
                    "clientSiret": r.get::<_, Option<String>>(13)?,
                    "clientTva": r.get::<_, Option<String>>(14)?,
                    "adresseFacturation": r.get::<_, Option<String>>(15)?,
                    "adresseChantier": r.get::<_, Option<String>>(16)?,
                    "contact": r.get::<_, Option<String>>(17)?,
                    "objet": r.get::<_, Option<String>>(18)?,
                    "referenceClient": r.get::<_, Option<String>>(19)?,
                    "conditionPaiement": r.get::<_, Option<String>>(20)?,
                    "dateEcheance": r.get::<_, Option<String>>(21)?,
                    "mentions": r.get::<_, Option<String>>(22)?,
                    "emetteur": r.get::<_, Option<String>>(23)?,
                });
                // Pays et identifiant étranger du client (0053) : ajoutés seulement s'ils sont
                // renseignés, pour que les pièces scellées avant gardent leur contenu.
                let mut piece = piece;
                for (cle, colonne) in [("clientPays", 24), ("clientIdentifiant", 25)] {
                    if let Some(v) = r.get::<_, Option<String>>(colonne)? {
                        piece[cle] = Value::String(v);
                    }
                }
                Ok((r.get::<_, String>(0)?, contenu, piece))
            },
        )
        .optional()?;
    let Some((type_document, mut contenu, piece)) = tete else { return Ok(None) };
    let lignes: Vec<Value> = conn
        .prepare(
            "SELECT type, code, designation, quantite, prix_unitaire, remise, taux_tva, total_ht FROM documents_vente_lignes
              WHERE document_id = ?1 AND total_ht IS NOT NULL ORDER BY ordre, id",
        )?
        .query_map([id], |r| {
            Ok(json!({
                "type": r.get::<_, String>(0)?,
                "code": r.get::<_, Option<String>>(1)?,
                "designation": r.get::<_, String>(2)?,
                "quantite": r.get::<_, i64>(3)?,
                "prixUnitaire": r.get::<_, i64>(4)?,
                "remise": r.get::<_, i64>(5)?,
                "tauxTva": r.get::<_, i64>(6)?,
                "totalHt": r.get::<_, Option<i64>>(7)?,
            }))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let tva: Vec<Value> = conn
        .prepare("SELECT taux_tva, net_ht, tva FROM documents_vente_tva WHERE document_id = ?1 ORDER BY ordre")?
        .query_map([id], |r| Ok(json!({ "taux": r.get::<_, i64>(0)?, "netHt": r.get::<_, i64>(1)?, "tva": r.get::<_, i64>(2)? })))?
        .collect::<rusqlite::Result<_>>()?;
    let pdf: Option<String> = conn
        .query_row(
            "SELECT sha256 FROM documents_fichiers WHERE document_id = ?1 AND origine = 'emission' ORDER BY version LIMIT 1",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    contenu["lignes"] = Value::Array(lignes);
    contenu["tva"] = Value::Array(tva);
    contenu["pdf"] = json!(pdf);
    contenu["piece"] = json!(empreinte(canonique(&piece).as_bytes()));
    Ok(Some((type_document, contenu)))
}

/// Règlement reçu ou remboursement : ce qui a été reçu ou rendu (ce qui ne change jamais).
/// Son type (`encaissement`, `remboursement`) et son contenu.
pub fn reglement(conn: &Connection, id: i64) -> Resultat<Option<(String, Value)>> {
    Ok(conn
        .query_row(
            "SELECT r.sens, r.numero, r.date, c.code, r.moyen, r.montant, r.reference, r.tireur, r.banque_emettrice, a.numero
               FROM reglements_clients r JOIN clients c ON c.id = r.client_id
               LEFT JOIN reglements_clients a ON a.id = r.remplace_id
              WHERE r.id = ?1",
            [id],
            |r| {
                let sens: String = r.get(0)?;
                Ok((
                    sens.clone(),
                    json!({
                        "sens": sens,
                        "numero": r.get::<_, String>(1)?,
                        "date": r.get::<_, String>(2)?,
                        "client": r.get::<_, String>(3)?,
                        "moyen": r.get::<_, String>(4)?,
                        "montant": r.get::<_, i64>(5)?,
                        "reference": r.get::<_, Option<String>>(6)?,
                        "tireur": r.get::<_, Option<String>>(7)?,
                        "banqueEmettrice": r.get::<_, Option<String>>(8)?,
                        "remplace": r.get::<_, Option<String>>(9)?,
                    }),
                ))
            },
        )
        .optional()?)
}

/// Rejet (`rejet`) ou annulation (`annulation`) d'un règlement : `None` s'il compte toujours.
pub fn annulation(conn: &Connection, id: i64) -> Resultat<Option<(String, Value)>> {
    Ok(conn
        .query_row(
            "SELECT numero, sens, montant, coalesce(nature_rejet, 'impaye'), date_rejet, motif_rejet, rejet_enregistre_le
               FROM reglements_clients WHERE id = ?1 AND date_rejet IS NOT NULL",
            [id],
            |r| {
                let nature: String = r.get(3)?;
                Ok((
                    if nature == "impaye" { "rejet" } else { "annulation" }.to_string(),
                    json!({
                        "numero": r.get::<_, String>(0)?,
                        "sens": r.get::<_, String>(1)?,
                        "montant": r.get::<_, i64>(2)?,
                        "nature": nature,
                        "date": r.get::<_, String>(4)?,
                        "motif": r.get::<_, Option<String>>(5)?,
                        "enregistreLe": r.get::<_, Option<String>>(6)?,
                    }),
                ))
            },
        )
        .optional()?)
}

/// Répartition en vigueur d'un encaissement (`reglement`) ou imputations d'un avoir (`avoir`).
pub fn repartition(conn: &Connection, credit: &str, id: i64) -> Resultat<Value> {
    let (numero, condition) = match credit {
        "avoir" => (
            conn.query_row("SELECT coalesce(numero, '') FROM documents_vente WHERE id = ?1", [id], |r| r.get::<_, String>(0))?,
            "a.avoir_id = ?1 AND a.debit_type = 'echeance'",
        ),
        _ => (
            conn.query_row("SELECT numero FROM reglements_clients WHERE id = ?1", [id], |r| r.get::<_, String>(0))?,
            "a.reglement_id = ?1 AND a.debit_type <> 'remboursement'",
        ),
    };
    let parts: Vec<Value> = conn
        .prepare(&format!(
            "SELECT CASE WHEN a.credit_type = 'ecart' THEN 'ecart' WHEN a.debit_type = 'ecart' THEN 'excedent' ELSE 'affectation' END,
                    d.numero, e.nature, a.montant, a.date
               FROM affectations a
               LEFT JOIN echeances_clients e ON e.id = a.echeance_id
               LEFT JOIN documents_vente d ON d.id = e.document_id
              WHERE {condition} AND a.annulee_le IS NULL
              ORDER BY a.id"
        ))?
        .query_map([id], |r| {
            Ok(json!({
                "type": r.get::<_, String>(0)?,
                "facture": r.get::<_, Option<String>>(1)?,
                "echeance": r.get::<_, Option<String>>(2)?,
                "montant": r.get::<_, i64>(3)?,
                "date": r.get::<_, String>(4)?,
            }))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(json!({ "numero": numero, "parts": parts }))
}
