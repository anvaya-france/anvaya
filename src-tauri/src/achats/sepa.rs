//! Virements SEPA (étape 7D, docs/achats.md) : un fichier pain.001 de virements aux fournisseurs,
//! à déposer sur l'espace de la banque.
//!
//! « Préparer un virement SEPA » part d'échéances à payer (de un ou plusieurs fournisseurs) : un
//! paiement par fournisseur (moyen « virement », daté du jour d'exécution) solde ses échéances ;
//! le fichier est construit par le crate `sepa` (pain.001.001.09 ou .03 selon la banque,
//! caractères transposés selon la table EPC). Identifiant de bout en bout : le numéro du
//! paiement ; libellé : les numéros des factures du fournisseur (140 caractères au plus). Le
//! virement préparé se supprime (ses paiements avec lui) ; « Marquer comme exporté » le fige.

use std::collections::HashMap;

use rusqlite::{params, Connection, OptionalExtension};
use sepa::{CharsetPolicy, CreditTransferEntry, CreditTransferGroup, CreditTransferSchema, IsoDate, Pain001Builder, Transliteration};
use serde_json::json;

use super::model::{EcheanceFournisseur, SaisieVirement, VirementSepa};
use super::paiements;
use crate::commun::audit::{self, ActionAudit};
use crate::commun::numerotation;
use crate::i18n::Langue;
use crate::tr;
use crate::error::{AppError, Resultat};
use crate::ventes::repo::aujourd_hui;
use crate::ventes::validation::date_valide;

pub const ENTITE: &str = "virement_sepa";
/// Longueurs maximales des champs SEPA (EPC) : nom 70, libellé non structuré 140.
const NOM_MAX: usize = 70;
const LIBELLE_MAX: usize = 140;

/// Notre banque : nom, IBAN, BIC, format des virements, active.
type BanqueLue = (String, Option<String>, Option<String>, String, bool);

fn erreur<T>(champ: &str, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

fn tronquer(texte: &str, max: usize) -> String {
    texte.chars().take(max).collect()
}

/// Libellé du virement, lu par le fournisseur sur son relevé (dans sa langue) : les numéros des
/// factures chez lui (sinon les nôtres).
pub fn libelle_virement(langue: Langue, factures: &[&EcheanceFournisseur]) -> String {
    let numeros: Vec<String> = factures.iter().map(|e| e.numero_fournisseur.clone().or_else(|| e.numero.clone()).unwrap_or_default()).collect();
    let numeros = numeros.join(", ");
    let texte = if factures.len() > 1 {
        tr!(langue; "Factures {numeros}", numeros = numeros)
    } else {
        tr!(langue; "Facture {numero}", numero = numeros)
    };
    tronquer(&texte, LIBELLE_MAX)
}

/// Le libellé en français (tests existants).

fn iso(date: &str) -> Resultat<IsoDate> {
    date.parse::<IsoDate>().map_err(|e| AppError::validation("dateExecution", tr!("Date d'exécution invalide : {erreur}.", erreur = e)))
}

/// Prépare un virement SEPA : contrôles (IBAN de notre banque et des fournisseurs, montants),
/// un paiement par fournisseur, le fichier pain.001.
pub fn preparer(conn: &mut Connection, s: SaisieVirement) -> Resultat<VirementSepa> {
    let banque_id = match s.banque_id {
        Some(b) => b,
        None => conn
            .query_row("SELECT id FROM banques WHERE par_defaut = 1 AND actif = 1", [], |r| r.get(0))
            .optional()?
            .ok_or_else(|| AppError::validation("banqueId", tr!("Choisissez la banque qui paie.")))?,
    };
    let banque: Option<BanqueLue> = conn
        .query_row("SELECT nom, iban, bic, format_sepa, actif FROM banques WHERE id = ?1", [banque_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })
        .optional()?;
    let Some((banque_nom, banque_iban, banque_bic, format, actif)) = banque else { return erreur("banqueId", tr!("Banque introuvable.")) };
    if !actif {
        return erreur("banqueId", tr!("Cette banque est désactivée."));
    }
    let iban_banque = sepa::validate_iban(banque_iban.as_deref().unwrap_or_default())
        .map_err(|_| AppError::validation("banqueId", tr!("{banque} : IBAN manquant ou invalide (Trésorerie › Banque › Banques).", banque = banque_nom)))?;
    let bic_banque = match banque_bic.as_deref().map(str::trim).filter(|b| !b.is_empty()) {
        Some(b) => Some(sepa::validate_bic(b).map_err(|_| AppError::validation("banqueId", tr!("{banque} : BIC invalide (Trésorerie › Banque › Banques).", banque = banque_nom)))?),
        None => None,
    };
    let schema: CreditTransferSchema = format.parse().map_err(|_| AppError::validation("banqueId", tr!("Format de virement inconnu : {format}.", format = format)))?;
    let date_execution = s.date_execution.trim().to_string();
    if !date_valide(&date_execution) {
        return erreur("dateExecution", tr!("Date d'exécution invalide."));
    }
    if date_execution < aujourd_hui() {
        return erreur("dateExecution", tr!("La date d'exécution ne peut pas être passée."));
    }
    if s.echeances.is_empty() {
        return erreur("echeances", tr!("Choisissez au moins une facture à payer."));
    }

    // Les échéances choisies, regroupées par fournisseur (dans l'ordre où elles viennent).
    let ouvertes: HashMap<i64, EcheanceFournisseur> =
        paiements::echeances_ouvertes(conn, None, &aujourd_hui())?.into_iter().map(|e| (e.id, e)).collect();
    let mut groupes: Vec<(i64, Vec<(&EcheanceFournisseur, i64)>)> = Vec::new();
    let mut deja: HashMap<i64, i64> = HashMap::new();
    for (i, choix) in s.echeances.iter().enumerate() {
        let Some(e) = ouvertes.get(&choix.echeance_id) else { return erreur("echeances", tr!("Une facture choisie est déjà payée.")) };
        let total = deja.entry(e.id).or_default();
        *total += choix.montant;
        if choix.montant <= 0 || *total > e.reste {
            return erreur(&format!("echeances.{i}.montant"), tr!("Le montant va de 0 au reste à payer de la facture."));
        }
        match groupes.iter_mut().find(|(f, _)| *f == e.fournisseur_id) {
            Some((_, liste)) => liste.push((e, choix.montant)),
            None => groupes.push((e.fournisseur_id, vec![(e, choix.montant)])),
        }
    }
    let societe = crate::parametres::societe::lire(conn)?;
    let donneur = tronquer(societe.raison_sociale.trim(), NOM_MAX);
    if donneur.is_empty() {
        return erreur("societe", tr!("Renseignez la raison sociale de l'entreprise (Préférences › Société)."));
    }

    // Bénéficiaires : IBAN obligatoire, BIC facultatif (SEPA : l'IBAN suffit).
    let mut beneficiaires = Vec::new();
    for (fournisseur_id, liste) in &groupes {
        let (nom, iban, bic, langue): (String, Option<String>, Option<String>, Langue) = conn.query_row(
            "SELECT raison_sociale, iban, bic, langue FROM fournisseurs WHERE id = ?1",
            [fournisseur_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;
        let iban = sepa::validate_iban(iban.as_deref().unwrap_or_default())
            .map_err(|_| AppError::validation("echeances", tr!("{fournisseur} : IBAN manquant ou invalide (fiche fournisseur).", fournisseur = nom)))?;
        let bic = match bic.as_deref().map(str::trim).filter(|b| !b.is_empty()) {
            Some(b) => Some(sepa::validate_bic(b).map_err(|_| AppError::validation("echeances", tr!("{fournisseur} : BIC invalide (fiche fournisseur).", fournisseur = nom)))?),
            None => None,
        };
        let total: i64 = liste.iter().map(|(_, m)| m).sum();
        let factures: Vec<&EcheanceFournisseur> = liste.iter().map(|(e, _)| *e).collect();
        beneficiaires.push((*fournisseur_id, tronquer(nom.trim(), NOM_MAX), iban, bic, total, libelle_virement(langue, &factures), liste.clone()));
    }

    let tx = conn.transaction()?;
    let numero = numerotation::prochain_numero(&tx, "virement_sepa", &date_execution)?;
    let mut groupe = CreditTransferGroup::new(donneur.clone(), &iban_banque).execution_date(iso(&date_execution)?).payment_info_id(numero.clone());
    if let Some(b) = bic_banque {
        groupe = groupe.debtor_bic(b);
    }
    let mut paiements_crees = Vec::new();
    let mut total_virement = 0;
    for (fournisseur_id, nom, iban, bic, total, libelle, liste) in beneficiaires {
        let numero_paiement = numerotation::prochain_numero(&tx, "paiement_fournisseur", &date_execution)?;
        tx.execute(
            "INSERT INTO paiements_fournisseurs (numero, fournisseur_id, date, moyen, montant, banque_id, reference, date_debit)
             VALUES (?1, ?2, ?3, 'virement', ?4, ?5, ?6, ?3)",
            params![numero_paiement, fournisseur_id, date_execution, total, banque_id, numero],
        )?;
        let paiement_id = tx.last_insert_rowid();
        for (e, montant) in &liste {
            tx.execute(
                "INSERT INTO affectations_fournisseurs (credit_type, paiement_id, debit_type, echeance_id, montant, date)
                 VALUES ('paiement', ?1, 'echeance', ?2, ?3, ?4)",
                params![paiement_id, e.id, montant, date_execution],
            )?;
        }
        let mut entree = CreditTransferEntry::new(nom, iban, total, numero_paiement.clone()).with_description(libelle);
        if let Some(b) = bic {
            entree = entree.with_bic(b);
        }
        groupe = groupe.add_entry(entree);
        paiements_crees.push(paiement_id);
        total_virement += total;
    }
    let xml = Pain001Builder::new(donneur)
        .msg_id(numero.clone())
        .schema(schema)
        .charset(CharsetPolicy::Transliterate(Transliteration::Epc))
        .add_group(groupe)
        .build()
        .map_err(|e| AppError::validation("sepa", tr!("Fichier de virement refusé : {erreur}.", erreur = e)))?;
    let nom_fichier = format!("Virement {numero}.xml");
    tx.execute(
        "INSERT INTO virements_sepa (numero, banque_id, date_execution, format, nombre, total, nom_fichier, contenu, sha256)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            numero,
            banque_id,
            date_execution,
            format,
            paiements_crees.len() as i64,
            total_virement,
            nom_fichier,
            xml.as_bytes(),
            crate::impression::fichiers::empreinte(xml.as_bytes())
        ],
    )?;
    let id = tx.last_insert_rowid();
    for p in &paiements_crees {
        tx.execute("UPDATE paiements_fournisseurs SET virement_id = ?2 WHERE id = ?1", params![p, id])?;
    }
    audit::tracer(&tx, ENTITE, id, ActionAudit::Creation, Some(&json!({ "numero": numero, "paiements": paiements_crees.len(), "total": total_virement })))?;
    tx.commit()?;
    lire(conn, id)
}

const SELECT_VIREMENT: &str = "SELECT v.id, v.numero, v.banque_id, b.nom, v.date_execution, v.format, v.etat, v.nombre, v.total, v.nom_fichier,
        v.cree_le, v.exporte_le
   FROM virements_sepa v JOIN banques b ON b.id = v.banque_id";

fn virement(r: &rusqlite::Row<'_>) -> rusqlite::Result<VirementSepa> {
    Ok(VirementSepa {
        id: r.get(0)?,
        numero: r.get(1)?,
        banque_id: r.get(2)?,
        banque_nom: r.get(3)?,
        date_execution: r.get(4)?,
        format: r.get(5)?,
        etat: r.get(6)?,
        nombre: r.get(7)?,
        total: r.get(8)?,
        nom_fichier: r.get(9)?,
        cree_le: r.get(10)?,
        exporte_le: r.get(11)?,
        paiements: Vec::new(),
    })
}

pub fn lister(conn: &Connection) -> Resultat<Vec<VirementSepa>> {
    // i18n-ignorer : SQL
    let mut stmt = conn.prepare(&format!("{SELECT_VIREMENT} ORDER BY v.date_execution DESC, v.id DESC"))?;
    let liste = stmt.query_map([], virement)?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

pub fn lire(conn: &Connection, id: i64) -> Resultat<VirementSepa> {
    let mut v = conn
        .query_row(&format!("{SELECT_VIREMENT} WHERE v.id = ?1"), [id], virement)
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Virement introuvable.")))?;
    v.paiements = paiements::lister(conn, None, Some(id))?;
    Ok(v)
}

/// Le fichier XML du virement.
pub fn fichier(conn: &Connection, id: i64) -> Resultat<(String, Vec<u8>)> {
    conn.query_row("SELECT nom_fichier, contenu FROM virements_sepa WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Virement introuvable.")))
}

/// Le fichier est déposé à la banque : le virement et ses paiements ne changent plus.
pub fn marquer_exporte(conn: &mut Connection, id: i64) -> Resultat<VirementSepa> {
    let v = lire(conn, id)?;
    if v.etat != "prepare" {
        return erreur("id", tr!("Ce virement est déjà exporté."));
    }
    let tx = conn.transaction()?;
    tx.execute("UPDATE virements_sepa SET etat = 'exporte', exporte_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1", [id])?;
    audit::tracer(&tx, ENTITE, id, ActionAudit::Validation, Some(&json!({ "numero": v.numero, "action": "exporte" })))?;
    tx.commit()?;
    lire(conn, id)
}

/// Supprime un virement préparé et ses paiements : ses factures redeviennent à payer.
pub fn supprimer(conn: &mut Connection, id: i64) -> Resultat<()> {
    let v = lire(conn, id)?;
    if v.etat != "prepare" {
        return erreur("id", tr!("Un virement exporté ne se supprime pas."));
    }
    let tx = conn.transaction()?;
    tx.execute(
        "DELETE FROM affectations_fournisseurs WHERE paiement_id IN (SELECT id FROM paiements_fournisseurs WHERE virement_id = ?1)",
        [id],
    )?;
    tx.execute("DELETE FROM paiements_fournisseurs WHERE virement_id = ?1", [id])?;
    tx.execute("DELETE FROM virements_sepa WHERE id = ?1", [id])?;
    audit::tracer(&tx, ENTITE, id, ActionAudit::Suppression, Some(&json!({ "numero": v.numero, "total": v.total })))?;
    tx.commit()?;
    Ok(())
}
