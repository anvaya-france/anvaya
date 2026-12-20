//! Réglages des documents commerciaux (devis, factures).

use rusqlite::{named_params, Connection};
use serde::{Deserialize, Serialize};
use tauri::State;

use super::erreur;
use crate::commun::textes;
use crate::db::Db;
use crate::error::Resultat;
use crate::i18n::Langue;
use crate::tr;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParametresDocuments {
    pub validite_devis_jours: i64,
    /// Acompte proposé, en centièmes de pourcent.
    pub acompte_pourcent: i64,
    pub retenue_garantie_active: bool,
    /// Retenue de garantie, en centièmes de pourcent (5 % au plus).
    pub retenue_garantie_pourcent: i64,
    pub penalites_retard: String,
    /// Mention de l'indemnité forfaitaire de 40 € pour frais de recouvrement (clients professionnels).
    pub indemnite_recouvrement: bool,
    pub escompte: String,
    pub mentions_devis: String,
    pub mentions_facture: String,
    pub conditions_generales: String,
    /// Gestion des déchets de chantier, proposée sur chaque nouveau devis.
    #[serde(default)]
    pub mention_dechets: String,
    pub condition_clients: Option<i64>,
    pub condition_fournisseurs: Option<i64>,
    /// Conditions générales de vente imprimées à la fin des devis, commandes, factures.
    #[serde(default = "vrai")]
    pub cgv_devis: bool,
    #[serde(default)]
    pub cgv_commande: bool,
    #[serde(default)]
    pub cgv_facture: bool,
    /// Coordonnées bancaires (banque par défaut) sur les factures.
    #[serde(default = "vrai")]
    pub rib_sur_factures: bool,
    /// Dessin des produits configurés sous leur ligne, sur les devis et les commandes (C7b).
    #[serde(default = "vrai")]
    pub dessin_configures: bool,
    /// Écart de prix d'achat (centièmes de %) au-delà duquel une facture fournisseur propose de
    /// mettre à jour le prix du fournisseur ; 0 : toute différence (7C).
    #[serde(default)]
    pub tolerance_prix_achat: i64,
}

fn vrai() -> bool {
    true
}

pub fn lire(conn: &Connection) -> Resultat<ParametresDocuments> {
    Ok(conn.query_row(
        "SELECT validite_devis_jours, acompte_pourcent, retenue_garantie_active, retenue_garantie_pourcent,
                penalites_retard, indemnite_recouvrement, escompte, mentions_devis, mentions_facture,
                conditions_generales, condition_clients, condition_fournisseurs, mention_dechets,
                cgv_devis, cgv_commande, cgv_facture, rib_sur_factures, dessin_configures, tolerance_prix_achat
           FROM parametres_documents WHERE id = 1",
        [],
        |r| {
            Ok(ParametresDocuments {
                validite_devis_jours: r.get(0)?,
                acompte_pourcent: r.get(1)?,
                retenue_garantie_active: r.get(2)?,
                retenue_garantie_pourcent: r.get(3)?,
                penalites_retard: r.get(4)?,
                indemnite_recouvrement: r.get(5)?,
                escompte: r.get(6)?,
                mentions_devis: r.get(7)?,
                mentions_facture: r.get(8)?,
                conditions_generales: r.get(9)?,
                condition_clients: r.get(10)?,
                condition_fournisseurs: r.get(11)?,
                mention_dechets: r.get(12)?,
                cgv_devis: r.get(13)?,
                cgv_commande: r.get(14)?,
                cgv_facture: r.get(15)?,
                rib_sur_factures: r.get(16)?,
                dessin_configures: r.get(17)?,
                tolerance_prix_achat: r.get(18)?,
            })
        },
    )?)
}

/// Les réglages lus, dans `langue` : les textes imprimés (pénalités, escompte, mentions, CGV,
/// déchets) dans leur traduction, sinon en français.
pub fn lire_dans(conn: &Connection, langue: Langue) -> Resultat<ParametresDocuments> {
    let mut p = lire(conn)?;
    for (champ, texte) in [
        ("penalites_retard", &mut p.penalites_retard),
        ("escompte", &mut p.escompte),
        ("mentions_devis", &mut p.mentions_devis),
        ("mentions_facture", &mut p.mentions_facture),
        ("conditions_generales", &mut p.conditions_generales),
        ("mention_dechets", &mut p.mention_dechets),
    ] {
        *texte = textes::traduit(conn, "parametres_documents", 1, champ, langue, texte);
    }
    Ok(p)
}

fn verifier_condition(conn: &Connection, champ: &str, id: Option<i64>) -> Resultat<()> {
    if let Some(id) = id {
        let active: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM conditions_paiement WHERE id = ?1 AND actif = 1)",
            [id],
            |r| r.get(0),
        )?;
        if !active {
            return erreur(champ, tr!("Condition de paiement inconnue ou désactivée."));
        }
    }
    Ok(())
}

pub fn enregistrer(conn: &Connection, p: ParametresDocuments) -> Resultat<ParametresDocuments> {
    if !(1..=365).contains(&p.validite_devis_jours) {
        return erreur("validiteDevisJours", tr!("La validité d'un devis va de 1 à 365 jours."));
    }
    if !(0..=10_000).contains(&p.acompte_pourcent) {
        return erreur("acomptePourcent", tr!("L'acompte va de 0 à 100 %."));
    }
    if !(0..=500).contains(&p.retenue_garantie_pourcent) {
        return erreur(
            "retenueGarantiePourcent",
            tr!("La retenue de garantie est de 5 % au plus (loi n° 71-584 du 16 juillet 1971)."),
        );
    }
    if p.penalites_retard.trim().is_empty() {
        return erreur("penalitesRetard", tr!("Les pénalités de retard doivent figurer sur les factures."));
    }
    if !(0..=10_000).contains(&p.tolerance_prix_achat) {
        return erreur("tolerancePrixAchat", tr!("L'écart toléré va de 0 à 100 %."));
    }
    verifier_condition(conn, "conditionClients", p.condition_clients)?;
    verifier_condition(conn, "conditionFournisseurs", p.condition_fournisseurs)?;
    conn.execute(
        "UPDATE parametres_documents SET
            validite_devis_jours = :validite, acompte_pourcent = :acompte,
            retenue_garantie_active = :rg_active, retenue_garantie_pourcent = :rg,
            penalites_retard = :penalites, indemnite_recouvrement = :indemnite, escompte = :escompte,
            mentions_devis = :devis, mentions_facture = :facture, conditions_generales = :cgv,
            condition_clients = :cond_clients, condition_fournisseurs = :cond_fournisseurs,
            mention_dechets = :dechets, cgv_devis = :cgv_devis, cgv_commande = :cgv_commande,
            cgv_facture = :cgv_facture, rib_sur_factures = :rib, dessin_configures = :dessin,
            tolerance_prix_achat = :tolerance
          WHERE id = 1",
        named_params! {
            ":validite": p.validite_devis_jours, ":acompte": p.acompte_pourcent,
            ":rg_active": p.retenue_garantie_active, ":rg": p.retenue_garantie_pourcent,
            ":penalites": p.penalites_retard.trim(), ":indemnite": p.indemnite_recouvrement,
            ":escompte": p.escompte.trim(), ":devis": p.mentions_devis.trim(),
            ":facture": p.mentions_facture.trim(), ":cgv": p.conditions_generales.trim(),
            ":cond_clients": p.condition_clients, ":cond_fournisseurs": p.condition_fournisseurs,
            ":dechets": p.mention_dechets.trim(),
            ":cgv_devis": p.cgv_devis, ":cgv_commande": p.cgv_commande, ":cgv_facture": p.cgv_facture,
            ":rib": p.rib_sur_factures, ":dessin": p.dessin_configures, ":tolerance": p.tolerance_prix_achat,
        },
    )?;
    lire(conn)
}

#[tauri::command]
pub async fn lire_parametres_documents(db: State<'_, Db>) -> Resultat<ParametresDocuments> {
    lire(&*db.connexion()?)
}

#[tauri::command]
pub async fn enregistrer_parametres_documents(db: State<'_, Db>, parametres: ParametresDocuments) -> Resultat<ParametresDocuments> {
    let conn = db.connexion()?;
    let lus = enregistrer(&conn, parametres)?;
    // Un texte standard repris (texte type de gestion des déchets d'un métier) reçoit sa traduction.
    if let Err(e) = crate::commun::textes_standard::mettre_en_place(&conn) {
        eprintln!("Traductions des textes standard non posées : {e}");
    }
    Ok(lus)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::ouvrir_en_memoire;

    #[test]
    fn valeurs_par_defaut_et_limites() {
        let conn = ouvrir_en_memoire();
        let p = lire(&conn).unwrap();
        assert_eq!(p.validite_devis_jours, 30);
        assert_eq!(p.retenue_garantie_pourcent, 500);
        assert!(p.penalites_retard.contains("trois fois le taux d'intérêt légal"));
        assert!(p.indemnite_recouvrement);
        assert_eq!(p.condition_clients, Some(1));

        let modifie = enregistrer(&conn, ParametresDocuments { validite_devis_jours: 60, ..p.clone() }).unwrap();
        assert_eq!(modifie.validite_devis_jours, 60);
        assert!(enregistrer(&conn, ParametresDocuments { retenue_garantie_pourcent: 600, ..p.clone() }).is_err());
        assert!(enregistrer(&conn, ParametresDocuments { penalites_retard: " ".into(), ..p.clone() }).is_err());
        assert!(enregistrer(&conn, ParametresDocuments { condition_clients: Some(99), ..p }).is_err());
    }
}
