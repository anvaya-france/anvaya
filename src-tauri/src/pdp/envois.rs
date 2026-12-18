//! Orchestration locale des transmissions PDP : préparation, garde-fous, persistance dans
//! `transmissions_pdp`, journal d'audit et mise à jour asynchrone des statuts.

use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::json;

use super::model::{
    EvenementPdp, FOURNISSEUR_SUPERPDP, PreparationEnvoiPdp, TransmissionPdp, extraire_siren,
    info_statut, libelle_statut_enregistre, statut_principal, traduire_libelles,
};
use super::parametres;
use super::superpdp::FactureCreeeSuperPdp;
use crate::commun::audit::{self, ActionAudit};
use crate::error::{AppError, Resultat};
use crate::tr;
use crate::impression::fichiers::{self, FichierDocument};
use crate::ventes::{Action, TypeDocument, repo};

const COLONNES: &str = "id, document_id, fichier_id, fournisseur, environnement, identifiant_pdp, reference_externe, regle_traitement, statut_code, statut_libelle, evenements_json, erreur, envoye_le, mis_a_jour_le";

fn lire_ligne(r: &rusqlite::Row<'_>) -> rusqlite::Result<TransmissionPdp> {
    let statut_code: String = r.get(8)?;
    // Le libellé enregistré (`statut_libelle`, français) est une donnée : l'affichage le recalcule
    // depuis le code, dans la langue de l'interface.
    let (statut_libelle, categorie) = info_statut(&statut_code);
    let evenements_json: String = r.get(10)?;
    let mut evenements: Vec<EvenementPdp> = serde_json::from_str(&evenements_json).unwrap_or_default();
    traduire_libelles(&mut evenements);
    Ok(TransmissionPdp {
        id: r.get(0)?,
        document_id: r.get(1)?,
        fichier_id: r.get(2)?,
        fournisseur: r.get(3)?,
        environnement: r.get(4)?,
        identifiant_pdp: r.get(5)?,
        reference_externe: r.get(6)?,
        regle_traitement: r.get(7)?,
        statut_code,
        statut_libelle,
        statut_categorie: categorie.to_string(),
        evenements,
        erreur: r.get(11)?,
        envoye_le: r.get(12)?,
        mis_a_jour_le: r.get(13)?,
    })
}

/// Liste les transmissions PDP d'un document, de la plus récente à la plus ancienne.
pub fn lister(conn: &Connection, document_id: i64) -> Resultat<Vec<TransmissionPdp>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLONNES} FROM transmissions_pdp WHERE document_id = ?1 ORDER BY id DESC"
    ))?;
    let liste = stmt
        .query_map([document_id], lire_ligne)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

pub fn lire_une(conn: &Connection, transmission_id: i64) -> Resultat<TransmissionPdp> {
    conn.query_row(
        &format!("SELECT {COLONNES} FROM transmissions_pdp WHERE id = ?1"),
        [transmission_id],
        lire_ligne,
    )
    .optional()?
    .ok_or_else(|| AppError::validation("pdp", tr!("Transmission PDP introuvable.")))
}

/// Indique si au moins une transmission précédente a déjà abouti sans rejet ni erreur locale.
pub fn a_deja_transmission_active(transmissions: &[TransmissionPdp]) -> bool {
    transmissions
        .iter()
        .any(|t| t.identifiant_pdp.is_some() && t.statut_categorie != "erreur")
}

/// Récupère le PDF Factur-X figé d'une facture ou d'un avoir émis prêt à être envoyé au PDP.
pub fn charger_facturx_fige(conn: &Connection, document_id: i64) -> Resultat<(String, TypeDocument, FichierDocument, Vec<u8>)> {
    let d = repo::lire(conn, document_id)?;
    if !d.actions.contains(&Action::EnvoyerPdp) {
        return Err(AppError::validation(
            "action",
            tr!("Seule une facture émise (non annulée) ou un avoir émis peut être transmis par PDP."),
        ));
    }
    let numero = d.numero.clone().ok_or_else(|| {
        AppError::validation("document", tr!("Ce document n'a pas encore de numéro définitif."))
    })?;
    let (fichier, octets) = fichiers::fige(conn, document_id)?.ok_or_else(|| {
        AppError::validation(
            "fichier",
            tr!("Aucun PDF Factur-X figé n'est archivé pour ce document. Affichez d'abord l'aperçu PDF."),
        )
    })?;
    if !fichier.facturx {
        return Err(AppError::validation(
            "fichier",
            tr!("Le PDF archivé de ce document ne contient pas de données Factur-X (document antérieur à la génération Factur-X)."),
        ));
    }
    Ok((numero, d.type_document, fichier, octets))
}

/// Construit l'identifiant externe stable transmis à Super PDP (max 64 caractères).
pub fn reference_externe(document_id: i64, numero: &str) -> String {
    let propre: String = numero
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        .collect();
    let brut = format!("anvaya-{document_id}-{propre}");
    brut.chars().take(64).collect()
}

/// Prépare le contexte d'envoi PDP pour la boîte de dialogue d'une facture ou d'un avoir.
pub fn preparer(conn: &Connection, chemin_base: &Path, document_id: i64) -> Resultat<PreparationEnvoiPdp> {
    let d = repo::lire(conn, document_id)?;
    if !d.actions.contains(&Action::EnvoyerPdp) {
        return Err(AppError::validation(
            "action",
            tr!("Seule une facture émise (non annulée) ou un avoir émis peut être transmis par PDP."),
        ));
    }
    let p = parametres::lire(conn, chemin_base)?;
    let transmissions = lister(conn, document_id)?;
    let deja_transmis = a_deja_transmission_active(&transmissions);
    let derniere_transmission = transmissions.into_iter().next();

    let fige = fichiers::fige(conn, document_id)?;
    let (fichier_nom, fichier_taille, facturx_present) = match fige {
        Some((f, _)) => (f.nom_fichier, f.taille, f.facturx),
        None => (fichiers::nom_fichier(&d), 0, false),
    };

    let client_siren = extraire_siren(d.client_siret.as_deref());
    let adresse_acheteur = client_siren.as_ref().map(|s| format!("0225:{s}"));
    let vendeur_siren = p.siren_local.clone();

    let mut avertissements = Vec::new();
    if !facturx_present {
        avertissements.push(tr!(
            "Aucun PDF Factur-X figé n'est disponible pour ce document (impossible de le transmettre tel quel)."
        ));
    }
    if client_siren.is_none() {
        avertissements.push(tr!(
            "Le client n'a pas de SIRET renseigné sur cette facture : le routage PDP français (0225:SIREN) risque d'échouer."
        ));
    }
    if let (Some(soc_pdp), Some(siren_loc)) = (&p.societe, &vendeur_siren) {
        if soc_pdp.siren != *siren_loc {
            avertissements.push(tr!(
                "Le SIREN du compte Super PDP ({siren_pdp}) diffère de celui de votre entreprise ({siren}).",
                siren_pdp = soc_pdp.siren,
                siren = siren_loc
            ));
        }
    }

    Ok(PreparationEnvoiPdp {
        document_id,
        numero: d.numero.unwrap_or_default(),
        client_nom: d.client_nom,
        client_siret: d.client_siret,
        client_siren,
        adresse_acheteur,
        vendeur_siren,
        fichier_nom,
        fichier_taille,
        facturx_present,
        configure: p.configure,
        environnement: p.societe.as_ref().map(|s| s.environnement.clone()),
        societe_pdp: p.societe.as_ref().map(|s| s.nom_legal.clone()),
        desactiver_precontrole: p.desactiver_precontrole,
        deja_transmis,
        derniere_transmission,
        avertissements,
    })
}

/// Enregistre une transmission réussie dans `transmissions_pdp` et trace l'opération dans `journal_audit`.
pub fn enregistrer_succes(
    conn: &mut Connection,
    document_id: i64,
    type_document: TypeDocument,
    fichier_id: i64,
    environnement: &str,
    reference_ext: &str,
    creee: &FactureCreeeSuperPdp,
) -> Resultat<TransmissionPdp> {
    let (statut_code, statut_libelle) = statut_principal(&creee.evenements);
    let evenements_json = serde_json::to_string(&creee.evenements)
        .map_err(|e| AppError::base(tr!("Sérialisation des événements PDP : {e}", e = e)))?;
    let identifiant_pdp = creee.id.to_string();
    let ref_ext = creee.external_id.as_deref().unwrap_or(reference_ext);
    let env = if environnement == "production" { "production" } else { "sandbox" };

    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO transmissions_pdp (
            document_id, fichier_id, fournisseur, environnement, identifiant_pdp,
            reference_externe, regle_traitement, statut_code, statut_libelle, evenements_json, erreur
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, NULL)",
        params![
            document_id,
            fichier_id,
            FOURNISSEUR_SUPERPDP,
            env,
            identifiant_pdp,
            ref_ext,
            creee.processing_rule,
            statut_code,
            statut_libelle,
            evenements_json,
        ],
    )?;
    let id = tx.last_insert_rowid();
    audit::tracer(
        &tx,
        type_document.as_str(),
        document_id,
        ActionAudit::Validation,
        Some(&json!({
            "evenement": "transmission_pdp",
            "fournisseur": FOURNISSEUR_SUPERPDP,
            "environnement": env,
            "identifiantPdp": identifiant_pdp,
            "statut": statut_code,
        })),
    )?;
    tx.commit()?;
    lire_une(conn, id)
}

/// Enregistre un échec synchrone d'envoi dans `transmissions_pdp` (pour traçabilité utilisateur).
pub fn enregistrer_echec(
    conn: &mut Connection,
    document_id: i64,
    fichier_id: i64,
    environnement: &str,
    reference_ext: &str,
    erreur: &str,
) -> Resultat<TransmissionPdp> {
    let libelle = libelle_statut_enregistre("local:erreur");
    let env = if environnement == "production" { "production" } else { "sandbox" };
    conn.execute(
        "INSERT INTO transmissions_pdp (
            document_id, fichier_id, fournisseur, environnement, identifiant_pdp,
            reference_externe, regle_traitement, statut_code, statut_libelle, evenements_json, erreur
         ) VALUES (?1, ?2, ?3, ?4, NULL, ?5, NULL, 'local:erreur', ?6, '[]', ?7)",
        params![
            document_id,
            fichier_id,
            FOURNISSEUR_SUPERPDP,
            env,
            reference_ext,
            libelle,
            erreur,
        ],
    )?;
    let id = conn.last_insert_rowid();
    lire_une(conn, id)
}

/// Met à jour les événements et le statut courant d'une transmission existante.
pub fn mettre_a_jour_evenements(
    conn: &Connection,
    transmission_id: i64,
    evenements: &[EvenementPdp],
) -> Resultat<TransmissionPdp> {
    let (statut_code, statut_libelle) = statut_principal(evenements);
    let evenements_json = serde_json::to_string(evenements)
        .map_err(|e| AppError::base(tr!("Sérialisation des événements PDP : {e}", e = e)))?;
    let erreur_ev = evenements
        .iter()
        .rev()
        .find(|e| e.categorie == "erreur")
        .map(|e| {
            let mut parties = Vec::new();
            if !e.texte_brut.trim().is_empty() {
                parties.push(e.texte_brut.trim().to_string());
            }
            if let Some(m) = &e.motif {
                parties.push(format!("Motif : {m}"));
            }
            if !e.notes.is_empty() {
                parties.push(e.notes.join(" - "));
            }
            if parties.is_empty() {
                e.libelle.clone()
            } else {
                parties.join(" · ")
            }
        });

    conn.execute(
        "UPDATE transmissions_pdp
            SET statut_code = ?2,
                statut_libelle = ?3,
                evenements_json = ?4,
                erreur = ?5,
                mis_a_jour_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
          WHERE id = ?1",
        params![transmission_id, statut_code, statut_libelle, evenements_json, erreur_ev],
    )?;
    lire_une(conn, transmission_id)
}
