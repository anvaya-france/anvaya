use rusqlite::{named_params, Connection, OptionalExtension, Row, Transaction};
use serde_json::json;

use super::model::{FournisseurDetail, FournisseurResume, SaisieFournisseur};
use super::validation;
use crate::tr;
use crate::commun::archive::{self, TableArchivable};
use crate::commun::audit::{self, ActionAudit};
use crate::error::{AppError, Resultat};
use crate::tiers::{self, adresses, contacts, LibellesTiers, Proprietaire, Referentiel, TypeTiers};

const ENTITE: &str = "fournisseur";
const CHAMPS_CALCULES: &[&str] = &["libelles", "modifieLe", "creeLe", "archive"];

const SELECT_RESUME: &str = "
    SELECT f.id, f.code, f.raison_sociale, f.email, coalesce(f.telephone, f.mobile), a.ville, k.nom,
           f.cree_le, f.archive,
           (SELECT trim(coalesce(ct.prenom || ' ', '') || ct.nom)
              FROM contacts ct
             WHERE ct.fournisseur_id = f.id
             ORDER BY ct.principal DESC, ct.id
             LIMIT 1),
           f.pays
      FROM fournisseurs f
      LEFT JOIN adresses a ON a.fournisseur_id = f.id AND a.type = 'principale'
      LEFT JOIN categories_comptables k ON k.id = f.categorie_comptable_id";

fn ligne_resume(r: &Row<'_>) -> rusqlite::Result<FournisseurResume> {
    Ok(FournisseurResume {
        id: r.get(0)?,
        code: r.get(1)?,
        raison_sociale: r.get(2)?,
        email: r.get(3)?,
        telephone: r.get(4)?,
        ville: r.get(5)?,
        categorie: r.get(6)?,
        cree_le: r.get(7)?,
        archive: r.get(8)?,
        contact_principal: r.get(9)?,
        pays: r.get(10)?,
    })
}

/// Fournisseurs, les plus récents d'abord ; les archivés seulement si demandé.
pub fn lister(conn: &Connection, inclure_archives: bool) -> Resultat<Vec<FournisseurResume>> {
    let filtre = if inclure_archives { "" } else { "WHERE f.archive = 0" };
    let mut stmt = conn.prepare(&format!("{SELECT_RESUME} {filtre} ORDER BY f.id DESC"))?; // i18n-ignorer : SQL
    let liste = stmt
        .query_map([], ligne_resume)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

/// Valeurs SQL communes à la création et à la modification.
macro_rules! valeurs {
    ($f:ident, $($extra:tt)*) => {
        named_params! {
            ":raison_sociale": $f.raison_sociale,
            ":forme_juridique": $f.forme_juridique,
            ":siret": $f.siret,
            ":tva_intracom": $f.tva_intracom,
            ":email": $f.email,
            ":telephone": $f.telephone,
            ":mobile": $f.mobile,
            ":site_web": $f.site_web,
            ":iban": $f.iban,
            ":bic": $f.bic,
            ":tva_sur_debits": $f.tva_sur_debits,
            ":condition_paiement_id": $f.condition_paiement_id,
            ":compte_collectif": $f.compte_collectif,
            ":compte_charge": $f.compte_charge,
            ":categorie_comptable_id": $f.categorie_comptable_id,
            ":conditions_port": $f.conditions_port,
            ":notre_numero_client": $f.notre_numero_client,
            ":notes": $f.notes,
            ":langue": $f.langue,
            ":pays": $f.pays,
            ":identifiant_entreprise": $f.identifiant_entreprise,
            $($extra)*
        }
    };
}

pub fn creer(conn: &mut Connection, saisie: SaisieFournisseur) -> Resultat<FournisseurResume> {
    let mut f = validation::preparer(saisie)?;
    let tx = conn.transaction()?;
    if f.compte_collectif.is_none() {
        f.compte_collectif = Some(tiers::compte_collectif_par_defaut(&tx, "fournisseurs", "401")?);
    }
    if f.condition_paiement_id.is_none() {
        f.condition_paiement_id = tiers::condition_par_defaut(&tx, TypeTiers::Fournisseur)?;
    }
    verifier(&tx, &f, None)?;
    let code = tiers::attribuer_code(&tx, "fournisseur")?;
    tx.execute(
        "INSERT INTO fournisseurs (
            code, raison_sociale, forme_juridique, siret, tva_intracom, email, telephone, mobile, site_web,
            iban, bic, tva_sur_debits, condition_paiement_id, compte_collectif, compte_charge, categorie_comptable_id,
            conditions_port, notre_numero_client, notes, langue, pays, identifiant_entreprise
        ) VALUES (
            :code, :raison_sociale, :forme_juridique, :siret, :tva_intracom, :email, :telephone, :mobile, :site_web,
            :iban, :bic, :tva_sur_debits, :condition_paiement_id, :compte_collectif, :compte_charge, :categorie_comptable_id,
            :conditions_port, :notre_numero_client, :notes, :langue, :pays, :identifiant_entreprise
        )",
        valeurs!(f, ":code": code),
    )?;
    let id = tx.last_insert_rowid();
    adresses::enregistrer(&tx, Proprietaire::Fournisseur(id), f.adresse.as_ref(), &f.autres_adresses)?;
    contacts::enregistrer(&tx, Proprietaire::Fournisseur(id), &f.contacts)?;
    let resume = tx.query_row(&format!("{SELECT_RESUME} WHERE f.id = ?1"), [id], ligne_resume)?;
    audit::tracer(&tx, ENTITE, id, ActionAudit::Creation, Some(&json!({ "nom": resume.raison_sociale, "code": code })))?;
    tx.commit()?;
    Ok(resume)
}

pub fn modifier(conn: &mut Connection, id: i64, saisie: SaisieFournisseur) -> Resultat<FournisseurDetail> {
    let mut f = validation::preparer(saisie)?;
    let tx = conn.transaction()?;
    let avant = lire(&tx, id)?;
    if f.compte_collectif.is_none() {
        f.compte_collectif = Some(avant.compte_collectif.clone());
    }
    verifier(&tx, &f, Some(&avant))?;
    tx.execute(
        "UPDATE fournisseurs SET
            raison_sociale = :raison_sociale, forme_juridique = :forme_juridique, siret = :siret,
            tva_intracom = :tva_intracom, email = :email, telephone = :telephone, mobile = :mobile,
            site_web = :site_web, iban = :iban, bic = :bic, tva_sur_debits = :tva_sur_debits, condition_paiement_id = :condition_paiement_id,
            compte_collectif = :compte_collectif, compte_charge = :compte_charge,
            categorie_comptable_id = :categorie_comptable_id, conditions_port = :conditions_port,
            notre_numero_client = :notre_numero_client, notes = :notes, langue = :langue,
            pays = :pays, identifiant_entreprise = :identifiant_entreprise
          WHERE id = :id",
        valeurs!(f, ":id": id),
    )?;
    adresses::enregistrer(&tx, Proprietaire::Fournisseur(id), f.adresse.as_ref(), &f.autres_adresses)?;
    contacts::enregistrer(&tx, Proprietaire::Fournisseur(id), &f.contacts)?;

    let apres = lire(&tx, id)?;
    let champs = audit::champs_modifies(
        &serde_json::to_value(&avant).map_err(|e| AppError::base(e.to_string()))?,
        &serde_json::to_value(&apres).map_err(|e| AppError::base(e.to_string()))?,
        CHAMPS_CALCULES,
    );
    if champs.is_empty() {
        return Ok(avant);
    }
    tx.execute("UPDATE fournisseurs SET modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1", [id])?;
    audit::tracer(&tx, ENTITE, id, ActionAudit::Modification, Some(&json!({ "champs": champs })))?;
    let apres = lire(&tx, id)?;
    tx.commit()?;
    Ok(apres)
}

fn verifier(tx: &Transaction<'_>, f: &SaisieFournisseur, avant: Option<&FournisseurDetail>) -> Resultat<()> {
    tiers::verifier_reference(
        tx,
        Referentiel::ConditionPaiement,
        "conditionPaiementId",
        f.condition_paiement_id,
        avant.and_then(|a| a.condition_paiement_id),
    )?;
    tiers::verifier_reference(
        tx,
        Referentiel::CategorieComptable,
        "categorieComptableId",
        f.categorie_comptable_id,
        avant.and_then(|a| a.categorie_comptable_id),
    )?;
    let compte = f.compte_collectif.as_deref().unwrap_or_default();
    tiers::verifier_compte_collectif(tx, "compteCollectif", compte, "401", avant.map(|a| a.compte_collectif.as_str()))?;
    if let Some(charge) = &f.compte_charge {
        tiers::verifier_compte(tx, "compteCharge", charge, avant.and_then(|a| a.compte_charge.as_deref()))?;
    }
    if let Some(siret) = &f.siret {
        let existant: Option<String> = tx
            .query_row(
                "SELECT raison_sociale FROM fournisseurs WHERE siret = ?1 AND id IS NOT ?2",
                rusqlite::params![siret, avant.map(|a| a.id)],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(nom) = existant {
            return Err(AppError::Doublon {
                champ: "siret".into(),
                message: tr!("Ce SIRET est déjà utilisé par le fournisseur « {nom} ».", nom = nom),
            });
        }
    }
    Ok(())
}

pub fn lire(conn: &Connection, id: i64) -> Resultat<FournisseurDetail> {
    let mut f = conn
        .query_row(
            "SELECT f.id, f.code, f.raison_sociale, f.forme_juridique, f.siret, f.tva_intracom, f.email,
                    f.telephone, f.mobile, f.site_web, f.condition_paiement_id, f.categorie_comptable_id,
                    f.compte_collectif, f.compte_charge, f.iban, f.bic, f.conditions_port, f.notre_numero_client,
                    f.notes, f.archive, f.cree_le, f.modifie_le,
                    cp.libelle, k.nom, cc.libelle, ch.libelle, f.tva_sur_debits, f.langue,
                    f.pays, f.identifiant_entreprise
               FROM fournisseurs f
               LEFT JOIN conditions_paiement cp ON cp.id = f.condition_paiement_id
               LEFT JOIN categories_comptables k ON k.id = f.categorie_comptable_id
               LEFT JOIN comptes cc ON cc.numero = f.compte_collectif
               LEFT JOIN comptes ch ON ch.numero = f.compte_charge
              WHERE f.id = ?1",
            [id],
            |r| {
                Ok(FournisseurDetail {
                    id: r.get(0)?,
                    code: r.get(1)?,
                    raison_sociale: r.get(2)?,
                    pays: r.get(28)?,
                    identifiant_entreprise: r.get(29)?,
                    forme_juridique: r.get(3)?,
                    siret: r.get(4)?,
                    tva_intracom: r.get(5)?,
                    email: r.get(6)?,
                    telephone: r.get(7)?,
                    mobile: r.get(8)?,
                    site_web: r.get(9)?,
                    condition_paiement_id: r.get(10)?,
                    categorie_comptable_id: r.get(11)?,
                    compte_collectif: r.get(12)?,
                    compte_charge: r.get(13)?,
                    iban: r.get(14)?,
                    bic: r.get(15)?,
                    tva_sur_debits: r.get(26)?,
                    conditions_port: r.get(16)?,
                    notre_numero_client: r.get(17)?,
                    notes: r.get(18)?,
                    langue: r.get(27)?,
                    archive: r.get(19)?,
                    cree_le: r.get(20)?,
                    modifie_le: r.get(21)?,
                    adresse: None,
                    autres_adresses: Vec::new(),
                    contacts: Vec::new(),
                    libelles: LibellesTiers {
                        condition_paiement: r.get(22)?,
                        categorie_comptable: r.get(23)?,
                        compte_collectif: r.get(24)?,
                        compte_charge: r.get(25)?,
                        ..Default::default()
                    },
                })
            },
        )
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Ce fournisseur n'existe pas ou plus.")))?;
    let (principale, autres) = adresses::lire(conn, Proprietaire::Fournisseur(id))?;
    f.adresse = principale;
    f.autres_adresses = autres;
    f.contacts = contacts::lire(conn, Proprietaire::Fournisseur(id))?;
    Ok(f)
}

pub fn archiver(conn: &mut Connection, id: i64) -> Resultat<()> {
    let tx = conn.transaction()?;
    archive::archiver(&tx, TableArchivable::Fournisseurs, id)?;
    tx.commit()?;
    Ok(())
}

pub fn restaurer(conn: &mut Connection, id: i64) -> Resultat<()> {
    let tx = conn.transaction()?;
    archive::restaurer(&tx, TableArchivable::Fournisseurs, id)?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::ouvrir_en_memoire;
    use crate::tiers::adresses::{Adresse, TypeAdresse};
    use crate::tiers::contacts::Contact;

    fn s(v: &str) -> Option<String> {
        Some(v.to_string())
    }

    fn scierie() -> SaisieFournisseur {
        SaisieFournisseur {
            raison_sociale: s("Scierie du Jura"),
            siret: s("73282932000074"),
            adresse: Some(Adresse { ville: s("Morez"), code_postal: s("39400"), ..Default::default() }),
            autres_adresses: vec![Adresse {
                type_adresse: TypeAdresse::Enlevement,
                libelle: s("Dépôt"),
                ville: s("Champagnole"),
                ..Default::default()
            }],
            contacts: vec![Contact { nom: s("Girard"), fonction: s("Commercial"), ..Default::default() }],
            compte_charge: s("601"),
            ..Default::default()
        }
    }

    fn champ_en_erreur<T: std::fmt::Debug>(r: Resultat<T>) -> String {
        match r {
            Err(AppError::Validation { champ, .. } | AppError::Doublon { champ, .. }) => champ,
            autre => panic!("erreur attendue, obtenu {autre:?}"),
        }
    }

    #[test]
    fn creation_code_compte_et_valeurs_par_defaut() {
        let mut conn = ouvrir_en_memoire();
        let cree = creer(&mut conn, scierie()).unwrap();
        assert_eq!(cree.code, "FRS00001");
        assert_eq!(cree.ville.as_deref(), Some("Morez"));
        assert_eq!(cree.contact_principal.as_deref(), Some("Girard"));

        let fiche = lire(&conn, cree.id).unwrap();
        assert_eq!(fiche.compte_collectif, "401");
        assert_eq!(fiche.libelles.condition_paiement.as_deref(), Some("30 jours fin de mois"));
        assert_eq!(fiche.autres_adresses[0].type_adresse, TypeAdresse::Enlevement);
        assert!(fiche.libelles.compte_charge.is_some());

        // Le même SIRET peut appartenir à un client et à un fournisseur, pas à deux fournisseurs.
        conn.execute(
            "INSERT INTO clients (code, type, raison_sociale, siret, compte_collectif)
             VALUES ('CLI00001', 'entreprise', 'Scierie du Jura', '44306184100047', '411')",
            [],
        )
        .unwrap();
        let autre = SaisieFournisseur { raison_sociale: s("Négoce"), siret: s("44306184100047"), ..Default::default() };
        assert_eq!(creer(&mut conn, autre).unwrap().code, "FRS00002");
        let doublon = SaisieFournisseur { raison_sociale: s("Copie"), siret: s("73282932000074"), ..Default::default() };
        assert_eq!(champ_en_erreur(creer(&mut conn, doublon)), "siret");
    }

    #[test]
    fn comptes_controles() {
        let mut conn = ouvrir_en_memoire();
        let avec = |collectif: Option<&str>, charge: Option<&str>| SaisieFournisseur {
            raison_sociale: s("Bois & Co"),
            compte_collectif: collectif.map(str::to_string),
            compte_charge: charge.map(str::to_string),
            ..Default::default()
        };
        assert_eq!(champ_en_erreur(creer(&mut conn, avec(None, Some("411")))), "compteCharge");
        assert_eq!(champ_en_erreur(creer(&mut conn, avec(Some("411"), None))), "compteCollectif");
        assert_eq!(champ_en_erreur(creer(&mut conn, avec(None, Some("6999")))), "compteCharge");
        assert!(creer(&mut conn, avec(Some("4011"), Some("2154"))).is_ok());
        // Une adresse de livraison n'a pas de sens pour un fournisseur.
        let mut livraison = scierie();
        livraison.autres_adresses[0].type_adresse = TypeAdresse::Livraison;
        assert_eq!(champ_en_erreur(creer(&mut conn, livraison)), "autresAdresses.0.type");
    }

    #[test]
    fn modification_archivage_et_liste() {
        let mut conn = ouvrir_en_memoire();
        let id = creer(&mut conn, scierie()).unwrap().id;
        let fiche = lire(&conn, id).unwrap();
        let mut saisie = scierie();
        saisie.contacts = fiche.contacts.clone();
        saisie.autres_adresses = fiche.autres_adresses.clone();
        saisie.condition_paiement_id = fiche.condition_paiement_id;
        saisie.notre_numero_client = s("C-4521");
        let apres = modifier(&mut conn, id, saisie).unwrap();
        assert_eq!(apres.notre_numero_client.as_deref(), Some("C-4521"));
        assert_eq!(apres.contacts[0].id, fiche.contacts[0].id);
        let h = audit::historique(&conn, ENTITE, id).unwrap();
        assert_eq!(h.last().unwrap().details, Some(json!({ "champs": ["notreNumeroClient"] })));

        archiver(&mut conn, id).unwrap();
        assert!(lister(&conn, false).unwrap().is_empty());
        assert!(lister(&conn, true).unwrap()[0].archive);
        restaurer(&mut conn, id).unwrap();
        assert_eq!(lister(&conn, false).unwrap().len(), 1);
    }
}
