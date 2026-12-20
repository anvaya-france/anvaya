//! Écritures automatiques : une fonction pure par source calcule l'écriture d'après les documents
//! (docs/comptabilite.md « Schémas d'écritures »). Rien n'est écrit ici : `repo::actualiser`
//! compare avec ce qui est enregistré.

pub mod achats;
pub mod ouverture;
pub mod paiements;
pub mod reglements;
pub mod tva;
pub mod ventes;

use std::collections::{BTreeSet, HashMap};

use rusqlite::{Connection, OptionalExtension};
use crate::tr;

use super::model::EcritureCalculee;
use crate::commun::calcul::diviser_arrondi;
use crate::error::Resultat;
use crate::i18n::{langue_interface, Langue};

/// Ce qui ne dépend pas de la source : réglages, comptes, banques.
#[derive(Debug, Clone)]
pub struct Contexte {
    pub debut: String,
    pub verrou: Option<String>,
    pub journal_ventes: String,
    pub journal_achats: String,
    pub journal_banque: String,
    pub journal_caisse: String,
    pub journal_od: String,
    pub journal_ouverture: String,
    /// Option pour la TVA sur les débits (Préférences › Société).
    pub debits: bool,
    defauts: HashMap<String, String>,
    /// Banque → (compte, journal).
    banques: HashMap<i64, (Option<String>, Option<String>)>,
    banque_defaut: Option<i64>,
    moyens: HashMap<String, Option<String>>,
    /// Taux de TVA → (compte collecté, compte déductible, catégorie de TVA).
    taux: HashMap<i64, (Option<String>, Option<String>, String)>,
    /// Langue des messages (anomalies) : celle de l'interface. Les libellés d'écriture, eux,
    /// restent en français (FEC).
    pub langue: Langue,
}

/// Calcul d'une source : ses écritures, ou ce qui l'empêche ; des avertissements.
#[derive(Debug, Default)]
pub struct Calcul {
    pub ecritures: Vec<EcritureCalculee>,
    pub erreur: Option<String>,
    pub avertissements: Vec<String>,
}

/// Résultat d'un générateur : les écritures, ou un message (compte manquant, déséquilibre…).
pub type Sortie = Resultat<Result<Vec<EcritureCalculee>, String>>;

impl Contexte {
    pub fn charger(conn: &Connection) -> Resultat<Self> {
        let (debut, verrou, journal_ventes, journal_achats, journal_banque, journal_caisse, journal_od, journal_ouverture) = conn.query_row(
            "SELECT debut, date_verrouillage, journal_ventes, journal_achats, journal_banque, journal_caisse, journal_od, journal_ouverture
               FROM parametres_comptabilite WHERE id = 1",
            [],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, String>(7)?,
                ))
            },
        )?;
        let debits: bool = conn.query_row("SELECT tva_sur_debits FROM societe LIMIT 1", [], |r| r.get(0)).optional()?.unwrap_or(false);
        let mut defauts = HashMap::new();
        for ligne in conn.prepare("SELECT cle, compte FROM comptes_defaut")?.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
            let (cle, compte) = ligne?;
            defauts.insert(cle, compte);
        }
        let mut banques = HashMap::new();
        let mut banque_defaut = None;
        let mut stmt = conn.prepare("SELECT id, compte, journal, par_defaut FROM banques ORDER BY par_defaut DESC, actif DESC, id")?;
        for ligne in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, bool>(3)?)))? {
            let (id, compte, journal, defaut) = ligne?;
            if defaut || banque_defaut.is_none() {
                banque_defaut = banque_defaut.or(Some(id));
            }
            banques.insert(id, (compte, journal));
        }
        let mut moyens = HashMap::new();
        for ligne in conn.prepare("SELECT code, compte FROM moyens_paiement")?.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)))? {
            let (code, compte) = ligne?;
            moyens.insert(code, compte);
        }
        let mut taux = HashMap::new();
        for ligne in conn
            .prepare("SELECT id, compte_collecte, compte_deductible, categorie_tva FROM taux_tva")?
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, String>(3)?)))?
        {
            let (id, collecte, deductible, categorie) = ligne?;
            taux.insert(id, (collecte, deductible, categorie));
        }
        Ok(Contexte {
            debut,
            verrou,
            journal_ventes,
            journal_achats,
            journal_banque,
            journal_caisse,
            journal_od,
            journal_ouverture,
            debits,
            defauts,
            banques,
            banque_defaut,
            moyens,
            taux,
            langue: langue_interface(),
        })
    }

    /// Compte par défaut (Préférences › Comptes par défaut) ; s'il manque, le message cite son
    /// libellé tel que l'écran l'affiche (`parametres::comptes::libelle_defaut`).
    pub fn defaut(&self, cle: &str) -> Result<String, String> {
        self.defauts.get(cle).cloned().ok_or_else(|| {
            let libelle = crate::parametres::comptes::libelle_defaut(cle, self.langue);
            tr!(self.langue; "Compte par défaut « {libelle} » manquant : réglez-le dans Préférences › Comptes par défaut.", libelle = libelle)
        })
    }

    /// Compte de TVA collectée d'un taux (sinon celui par défaut).
    pub fn tva_collectee(&self, taux_tva_id: Option<i64>) -> Result<String, String> {
        match taux_tva_id.and_then(|id| self.taux.get(&id)).and_then(|t| t.0.clone()) {
            Some(c) => Ok(c),
            None => self.defaut("tva_collectee"),
        }
    }

    /// Compte de TVA déductible d'un taux (sinon celui par défaut).
    pub fn tva_deductible(&self, taux_tva_id: Option<i64>) -> Result<String, String> {
        match taux_tva_id.and_then(|id| self.taux.get(&id)).and_then(|t| t.1.clone()) {
            Some(c) => Ok(c),
            None => self.defaut("tva_deductible"),
        }
    }

    /// Catégorie de TVA d'un taux (S, AE, K…).
    pub fn categorie_taux(&self, taux_tva_id: Option<i64>) -> String {
        taux_tva_id.and_then(|id| self.taux.get(&id)).map(|t| t.2.clone()).unwrap_or_else(|| "S".into())
    }

    /// Compte et journal d'une banque (sinon la banque par défaut, sinon 512 et le journal de banque).
    pub fn banque(&self, banque_id: Option<i64>) -> Result<(String, String), String> {
        let id = banque_id.or(self.banque_defaut);
        let (compte, journal) = id.and_then(|i| self.banques.get(&i)).cloned().unwrap_or((None, None));
        let compte = match compte {
            Some(c) => c,
            None => self.defaut("banque")?,
        };
        Ok((compte, journal.unwrap_or_else(|| self.journal_banque.clone())))
    }

    /// Compte d'un moyen de paiement (chèques à encaisser, caisse…), sinon `defaut`.
    pub fn moyen(&self, code: &str, defaut: &str) -> Result<String, String> {
        match self.moyens.get(code).cloned().flatten() {
            Some(c) => Ok(c),
            None => self.defaut(defaut),
        }
    }
}

/// Part au prorata, arrondie au centime.
pub fn prorata(montant: i64, part: i64, total: i64) -> i64 {
    if total == 0 {
        0
    } else {
        diviser_arrondi(montant as i128 * part as i128, total as i128) as i64
    }
}

/// Identifiant d'une clé `type:id`.
fn identifiant(source: &str) -> Option<i64> {
    source.split(':').nth(1).and_then(|x| x.parse().ok())
}

/// Calcule les écritures d'une source.
pub fn calculer(conn: &Connection, ctx: &Contexte, source: &str) -> Resultat<Calcul> {
    let mut avertissements = Vec::new();
    let sortie = match source.split(':').next().unwrap_or_default() {
        "vente" => match identifiant(source) {
            Some(id) => ventes::vente(conn, ctx, id, &mut avertissements)?,
            None => Ok(Vec::new()),
        },
        "reglement" => match identifiant(source) {
            Some(id) => reglements::reglement(conn, ctx, id)?,
            None => Ok(Vec::new()),
        },
        "remise" => match identifiant(source) {
            Some(id) => reglements::remise(conn, ctx, id)?,
            None => Ok(Vec::new()),
        },
        "ecart" => match identifiant(source) {
            Some(id) => reglements::ecart(conn, ctx, id)?,
            None => Ok(Vec::new()),
        },
        "tva_enc" => tva::encaissements(conn, ctx, source.trim_start_matches("tva_enc:"))?,
        "tva_dec" => tva::decaissements(conn, ctx, source.trim_start_matches("tva_dec:"))?,
        "achat" => match identifiant(source) {
            Some(id) => achats::achat(conn, ctx, id, &mut avertissements)?,
            None => Ok(Vec::new()),
        },
        "paiement" => match identifiant(source) {
            Some(id) => paiements::paiement(conn, ctx, id)?,
            None => Ok(Vec::new()),
        },
        "virement" => match identifiant(source) {
            Some(id) => paiements::virement(conn, ctx, id)?,
            None => Ok(Vec::new()),
        },
        "ouv_vente" => match identifiant(source) {
            Some(id) => ouverture::vente(conn, ctx, id)?,
            None => Ok(Vec::new()),
        },
        "ouv_reglement" => match identifiant(source) {
            Some(id) => ouverture::reglement(conn, ctx, id)?,
            None => Ok(Vec::new()),
        },
        "ouv_achat" => match identifiant(source) {
            Some(id) => ouverture::achat(conn, ctx, id)?,
            None => Ok(Vec::new()),
        },
        _ => Ok(Vec::new()),
    };
    Ok(match sortie {
        Ok(ecritures) => Calcul { ecritures, erreur: None, avertissements },
        Err(message) => Calcul { ecritures: Vec::new(), erreur: Some(message), avertissements },
    })
}

/// Toutes les sources à calculer (`*`), dont celles qui ont des écritures ou des anomalies et ont
/// peut-être disparu.
pub fn sources(conn: &Connection) -> Resultat<BTreeSet<String>> {
    let mut stmt = conn.prepare(
        "SELECT 'vente:' || id FROM documents_vente WHERE type IN ('facture', 'avoir') AND etat = 'emis'
         UNION SELECT 'reglement:' || id FROM reglements_clients
         UNION SELECT 'remise:' || id FROM remises_cheques WHERE etat = 'validee'
         UNION SELECT 'ecart:' || id FROM affectations WHERE credit_type = 'ecart' OR debit_type = 'ecart'
         UNION SELECT 'achat:' || id FROM documents_achat WHERE type IN ('facture_fournisseur', 'avoir_fournisseur') AND etat = 'enregistree'
         UNION SELECT 'paiement:' || id FROM paiements_fournisseurs
         UNION SELECT 'virement:' || id FROM virements_sepa
         UNION SELECT 'ouv_vente:' || id FROM documents_vente
                WHERE type IN ('facture', 'avoir') AND etat = 'emis' AND date < (SELECT debut FROM parametres_comptabilite WHERE id = 1)
         UNION SELECT 'ouv_reglement:' || id FROM reglements_clients
                WHERE sens = 'encaissement' AND date < (SELECT debut FROM parametres_comptabilite WHERE id = 1)
         UNION SELECT 'ouv_achat:' || id FROM documents_achat
                WHERE type IN ('facture_fournisseur', 'avoir_fournisseur') AND etat = 'enregistree'
                  AND date < (SELECT debut FROM parametres_comptabilite WHERE id = 1)
         UNION SELECT DISTINCT source FROM ecritures WHERE source IS NOT NULL
         UNION SELECT DISTINCT source FROM compta_anomalies",
    )?;
    let mut toutes: BTreeSet<String> = stmt.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    for mois in tva::mois_actifs(conn)? {
        toutes.insert(format!("tva_enc:{mois}"));
    }
    for mois in tva::mois_actifs_decaissements(conn)? {
        toutes.insert(format!("tva_dec:{mois}"));
    }
    Ok(toutes)
}
