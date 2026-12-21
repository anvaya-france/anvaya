use rusqlite::{named_params, Connection, OptionalExtension, Row, Transaction};
use serde_json::json;

use super::model::{nom_affiche, ClientDetail, ClientResume, SaisieClient, TypeClient};
use super::validation;
use crate::tr;
use crate::catalogue::remises;
use crate::commun::archive::{self, TableArchivable};
use crate::commun::audit::{self, ActionAudit};
use crate::error::{AppError, Resultat};
use crate::tiers::{self, adresses, contacts, LibellesTiers, Proprietaire, Referentiel, TypeTiers};

const ENTITE: &str = "client";

/// Champs de la fiche ignorés pour détecter une modification (calculés ou techniques).
const CHAMPS_CALCULES: &[&str] = &["libelles", "nomAffiche", "modifieLe", "creeLe", "archive"];

/// Colonnes lues pour une ligne de la liste (voir `ligne_resume`).
const SELECT_RESUME: &str = "
    SELECT c.id, c.type, c.civilite, c.nom, c.prenom, c.raison_sociale,
           c.email, coalesce(c.telephone, c.mobile), a.ville, c.cree_le,
           (SELECT trim(coalesce(ct.prenom || ' ', '') || ct.nom)
              FROM contacts ct
             WHERE ct.client_id = c.id
             ORDER BY ct.principal DESC, ct.id
             LIMIT 1),
           c.archive, c.code, c.bloque, k.nom,
           trim(coalesce(m.prenom || ' ', '') || m.nom), c.encours_max, c.pays
      FROM clients c
      LEFT JOIN adresses a ON a.client_id = c.id AND a.type = 'principale'
      LEFT JOIN categories_comptables k ON k.id = c.categorie_comptable_id
      LEFT JOIN commerciaux m ON m.id = c.commercial_id";

/// Valide puis enregistre un nouveau client, ses adresses et ses contacts (une transaction).
pub fn creer(conn: &mut Connection, saisie: SaisieClient) -> Resultat<ClientResume> {
    let mut c = validation::preparer(saisie)?;
    let tx = conn.transaction()?;
    if c.compte_collectif.is_none() {
        c.compte_collectif = Some(tiers::compte_collectif_par_defaut(&tx, "clients", "411")?);
    }
    if c.condition_paiement_id.is_none() {
        c.condition_paiement_id = tiers::condition_par_defaut(&tx, TypeTiers::Client)?;
    }
    verifier(&tx, &c, None)?;
    let code = tiers::attribuer_code(&tx, "client")?;

    tx.execute(
        "INSERT INTO clients (
            code, type, civilite, nom, prenom, raison_sociale, forme_juridique, siret, tva_intracom,
            rna, code_service, immatriculation_copro, syndic, email, telephone, mobile, site_web,
            taux_tva_id, condition_paiement_id, categorie_comptable_id, tarif_id, commercial_id,
            encours_max, compte_collectif, iban, bic, bloque, motif_blocage, alerte, notes, langue,
            pays, identifiant_entreprise
        ) VALUES (
            :code, :type, :civilite, :nom, :prenom, :raison_sociale, :forme_juridique, :siret, :tva_intracom,
            :rna, :code_service, :immatriculation_copro, :syndic, :email, :telephone, :mobile, :site_web,
            :taux_tva_id, :condition_paiement_id, :categorie_comptable_id, :tarif_id, :commercial_id,
            :encours_max, :compte_collectif, :iban, :bic, :bloque, :motif_blocage, :alerte, :notes, :langue,
            :pays, :identifiant_entreprise
        )",
        named_params! {
            ":code": code,
            ":type": c.type_client,
            ":civilite": c.civilite,
            ":nom": c.nom,
            ":prenom": c.prenom,
            ":raison_sociale": c.raison_sociale,
            ":forme_juridique": c.forme_juridique,
            ":siret": c.siret,
            ":tva_intracom": c.tva_intracom,
            ":rna": c.rna,
            ":code_service": c.code_service,
            ":immatriculation_copro": c.immatriculation_copro,
            ":syndic": c.syndic,
            ":email": c.email,
            ":telephone": c.telephone,
            ":mobile": c.mobile,
            ":site_web": c.site_web,
            ":taux_tva_id": c.taux_tva_id,
            ":condition_paiement_id": c.condition_paiement_id,
            ":categorie_comptable_id": c.categorie_comptable_id,
            ":tarif_id": c.tarif_id,
            ":commercial_id": c.commercial_id,
            ":encours_max": c.encours_max,
            ":compte_collectif": c.compte_collectif,
            ":iban": c.iban,
            ":bic": c.bic,
            ":bloque": c.bloque,
            ":motif_blocage": c.motif_blocage,
            ":alerte": c.alerte,
            ":notes": c.notes,
            ":langue": c.langue,
            ":pays": c.pays,
            ":identifiant_entreprise": c.identifiant_entreprise,
        },
    )?;
    let id = tx.last_insert_rowid();
    adresses::enregistrer(&tx, Proprietaire::Client(id), c.adresse.as_ref(), &c.autres_adresses)?;
    contacts::enregistrer(&tx, Proprietaire::Client(id), &c.contacts)?;
    if let Some(r) = &c.remises {
        remises::enregistrer(&tx, id, r)?;
    }

    let resume = lire_resume(&tx, id)?;
    audit::tracer(
        &tx,
        ENTITE,
        id,
        ActionAudit::Creation,
        Some(&json!({ "type": c.type_client.as_str(), "nom": resume.nom_affiche, "code": resume.code })),
    )?;
    tx.commit()?;
    Ok(resume)
}

/// Modifie un client (le code ne change jamais). Sans changement réel, rien n'est écrit ;
/// sinon le journal d'audit liste les champs modifiés.
pub fn modifier(conn: &mut Connection, id: i64, saisie: SaisieClient) -> Resultat<ClientDetail> {
    let mut c = validation::preparer(saisie)?;
    let tx = conn.transaction()?;
    let avant = lire(&tx, id)?;
    if c.compte_collectif.is_none() {
        c.compte_collectif = Some(avant.compte_collectif.clone());
    }
    verifier(&tx, &c, Some(&avant))?;

    tx.execute(
        "UPDATE clients SET
            type = :type, civilite = :civilite, nom = :nom, prenom = :prenom,
            raison_sociale = :raison_sociale, forme_juridique = :forme_juridique, siret = :siret,
            tva_intracom = :tva_intracom, rna = :rna, code_service = :code_service,
            immatriculation_copro = :immatriculation_copro, syndic = :syndic,
            email = :email, telephone = :telephone, mobile = :mobile, site_web = :site_web,
            taux_tva_id = :taux_tva_id, condition_paiement_id = :condition_paiement_id,
            categorie_comptable_id = :categorie_comptable_id, tarif_id = :tarif_id, commercial_id = :commercial_id,
            encours_max = :encours_max, compte_collectif = :compte_collectif, iban = :iban, bic = :bic,
            bloque = :bloque, motif_blocage = :motif_blocage, alerte = :alerte, notes = :notes, langue = :langue,
            pays = :pays, identifiant_entreprise = :identifiant_entreprise
          WHERE id = :id",
        named_params! {
            ":id": id,
            ":type": c.type_client,
            ":civilite": c.civilite,
            ":nom": c.nom,
            ":prenom": c.prenom,
            ":raison_sociale": c.raison_sociale,
            ":forme_juridique": c.forme_juridique,
            ":siret": c.siret,
            ":tva_intracom": c.tva_intracom,
            ":rna": c.rna,
            ":code_service": c.code_service,
            ":immatriculation_copro": c.immatriculation_copro,
            ":syndic": c.syndic,
            ":email": c.email,
            ":telephone": c.telephone,
            ":mobile": c.mobile,
            ":site_web": c.site_web,
            ":taux_tva_id": c.taux_tva_id,
            ":condition_paiement_id": c.condition_paiement_id,
            ":categorie_comptable_id": c.categorie_comptable_id,
            ":tarif_id": c.tarif_id,
            ":commercial_id": c.commercial_id,
            ":encours_max": c.encours_max,
            ":compte_collectif": c.compte_collectif,
            ":iban": c.iban,
            ":bic": c.bic,
            ":bloque": c.bloque,
            ":motif_blocage": c.motif_blocage,
            ":alerte": c.alerte,
            ":notes": c.notes,
            ":langue": c.langue,
            ":pays": c.pays,
            ":identifiant_entreprise": c.identifiant_entreprise,
        },
    )?;
    adresses::enregistrer(&tx, Proprietaire::Client(id), c.adresse.as_ref(), &c.autres_adresses)?;
    contacts::enregistrer(&tx, Proprietaire::Client(id), &c.contacts)?;
    if let Some(r) = &c.remises {
        remises::enregistrer(&tx, id, r)?;
    }

    let apres = lire(&tx, id)?;
    let champs = audit::champs_modifies(
        &serde_json::to_value(&avant).map_err(|e| AppError::base(e.to_string()))?,
        &serde_json::to_value(&apres).map_err(|e| AppError::base(e.to_string()))?,
        CHAMPS_CALCULES,
    );
    if champs.is_empty() {
        return Ok(avant); // la transaction est abandonnée : rien n'a changé
    }
    tx.execute("UPDATE clients SET modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1", [id])?;
    audit::tracer(&tx, ENTITE, id, ActionAudit::Modification, Some(&json!({ "champs": champs })))?;
    let apres = lire(&tx, id)?;
    tx.commit()?;
    Ok(apres)
}

/// Contrôles qui demandent la base : références actives, compte collectif, SIRET unique.
fn verifier(tx: &Transaction<'_>, c: &SaisieClient, avant: Option<&ClientDetail>) -> Resultat<()> {
    let ancien = |f: fn(&ClientDetail) -> Option<i64>| avant.and_then(f);
    tiers::verifier_reference(tx, Referentiel::TauxTva, "tauxTvaId", c.taux_tva_id, ancien(|a| a.taux_tva_id))?;
    tiers::verifier_reference(
        tx,
        Referentiel::ConditionPaiement,
        "conditionPaiementId",
        c.condition_paiement_id,
        ancien(|a| a.condition_paiement_id),
    )?;
    tiers::verifier_reference(
        tx,
        Referentiel::CategorieComptable,
        "categorieComptableId",
        c.categorie_comptable_id,
        ancien(|a| a.categorie_comptable_id),
    )?;
    tiers::verifier_reference(tx, Referentiel::Tarif, "tarifId", c.tarif_id, ancien(|a| a.tarif_id))?;
    tiers::verifier_reference(tx, Referentiel::Commercial, "commercialId", c.commercial_id, ancien(|a| a.commercial_id))?;
    if let Some(categorie) = c.categorie_comptable_id {
        if c.type_client == TypeClient::Particulier && tiers::categorie_professionnelle(tx, categorie)? {
            return Err(AppError::validation(
                "categorieComptableId",
                tr!("Cette catégorie comptable est réservée aux clients professionnels."),
            ));
        }
    }
    let compte = c.compte_collectif.as_deref().unwrap_or_default();
    tiers::verifier_compte_collectif(tx, "compteCollectif", compte, "411", avant.map(|a| a.compte_collectif.as_str()))?;

    if let Some(siret) = &c.siret {
        let existant: Option<String> = tx
            .query_row(
                "SELECT coalesce(raison_sociale, nom) FROM clients WHERE siret = ?1 AND id IS NOT ?2",
                rusqlite::params![siret, avant.map(|a| a.id)],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(nom) = existant {
            return Err(AppError::Doublon {
                champ: "siret".into(),
                message: tr!("Ce SIRET est déjà utilisé par le client « {nom} ».", nom = nom),
            });
        }
    }
    Ok(())
}

/// Fiche complète d'un client, archivé ou non.
pub fn lire(conn: &Connection, id: i64) -> Resultat<ClientDetail> {
    let mut client = conn
        .query_row(
            "SELECT c.id, c.code, c.type, c.civilite, c.nom, c.prenom, c.raison_sociale, c.forme_juridique,
                    c.siret, c.tva_intracom, c.rna, c.code_service, c.immatriculation_copro, c.syndic,
                    c.email, c.telephone, c.mobile, c.site_web,
                    c.taux_tva_id, c.condition_paiement_id, c.categorie_comptable_id, c.tarif_id, c.commercial_id,
                    c.encours_max, c.compte_collectif, c.iban, c.bic, c.bloque, c.motif_blocage, c.alerte, c.notes,
                    c.archive, c.cree_le, c.modifie_le,
                    t.libelle, cp.libelle, k.nom, tf.nom, trim(coalesce(m.prenom || ' ', '') || m.nom), co.libelle,
                    c.langue, c.pays, c.identifiant_entreprise
               FROM clients c
               LEFT JOIN taux_tva t ON t.id = c.taux_tva_id
               LEFT JOIN conditions_paiement cp ON cp.id = c.condition_paiement_id
               LEFT JOIN categories_comptables k ON k.id = c.categorie_comptable_id
               LEFT JOIN tarifs tf ON tf.id = c.tarif_id
               LEFT JOIN commerciaux m ON m.id = c.commercial_id
               LEFT JOIN comptes co ON co.numero = c.compte_collectif
              WHERE c.id = ?1",
            [id],
            ligne_detail,
        )
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Ce client n'existe pas ou plus.")))?;
    let (principale, autres) = adresses::lire(conn, Proprietaire::Client(id))?;
    client.adresse = principale;
    client.autres_adresses = autres;
    client.contacts = contacts::lire(conn, Proprietaire::Client(id))?;
    client.remises = remises::lire(conn, id)?;
    Ok(client)
}

fn ligne_detail(r: &Row<'_>) -> rusqlite::Result<ClientDetail> {
    let type_client: TypeClient = r.get(2)?;
    let civilite = r.get(3)?;
    let nom: Option<String> = r.get(4)?;
    let prenom: Option<String> = r.get(5)?;
    let raison_sociale: Option<String> = r.get(6)?;
    Ok(ClientDetail {
        id: r.get(0)?,
        code: r.get(1)?,
        nom_affiche: nom_affiche(type_client, civilite, nom.as_deref(), prenom.as_deref(), raison_sociale.as_deref()),
        type_client,
        civilite,
        nom,
        prenom,
        raison_sociale,
        pays: r.get(41)?,
        identifiant_entreprise: r.get(42)?,
        forme_juridique: r.get(7)?,
        siret: r.get(8)?,
        tva_intracom: r.get(9)?,
        rna: r.get(10)?,
        code_service: r.get(11)?,
        immatriculation_copro: r.get(12)?,
        syndic: r.get(13)?,
        email: r.get(14)?,
        telephone: r.get(15)?,
        mobile: r.get(16)?,
        site_web: r.get(17)?,
        taux_tva_id: r.get(18)?,
        condition_paiement_id: r.get(19)?,
        categorie_comptable_id: r.get(20)?,
        tarif_id: r.get(21)?,
        commercial_id: r.get(22)?,
        encours_max: r.get(23)?,
        langue: r.get(40)?,
        compte_collectif: r.get(24)?,
        iban: r.get(25)?,
        bic: r.get(26)?,
        bloque: r.get(27)?,
        motif_blocage: r.get(28)?,
        alerte: r.get(29)?,
        notes: r.get(30)?,
        archive: r.get(31)?,
        cree_le: r.get(32)?,
        modifie_le: r.get(33)?,
        adresse: None,
        autres_adresses: Vec::new(),
        contacts: Vec::new(),
        remises: Vec::new(),
        libelles: LibellesTiers {
            taux_tva: r.get(34)?,
            condition_paiement: r.get(35)?,
            categorie_comptable: r.get(36)?,
            tarif: r.get(37)?,
            commercial: r.get(38)?,
            compte_collectif: r.get(39)?,
            compte_charge: None,
        },
    })
}

fn lire_resume(conn: &Connection, id: i64) -> Resultat<ClientResume> {
    Ok(conn.query_row(&format!("{SELECT_RESUME} WHERE c.id = ?1"), [id], ligne_resume)?)
}

/// Clients, les plus récents d'abord ; les archivés seulement si demandé.
pub fn lister(conn: &Connection, inclure_archives: bool) -> Resultat<Vec<ClientResume>> {
    let filtre = if inclure_archives { "" } else { "WHERE c.archive = 0" };
    let mut stmt = conn.prepare(&format!("{SELECT_RESUME} {filtre} ORDER BY c.id DESC"))?; // i18n-ignorer : SQL
    let clients = stmt
        .query_map([], ligne_resume)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(clients)
}

fn ligne_resume(r: &Row<'_>) -> rusqlite::Result<ClientResume> {
    let type_client: TypeClient = r.get(1)?;
    let nom: Option<String> = r.get(3)?;
    let prenom: Option<String> = r.get(4)?;
    let raison_sociale: Option<String> = r.get(5)?;
    Ok(ClientResume {
        id: r.get(0)?,
        nom_affiche: nom_affiche(type_client, r.get(2)?, nom.as_deref(), prenom.as_deref(), raison_sociale.as_deref()),
        type_client,
        email: r.get(6)?,
        telephone: r.get(7)?,
        ville: r.get(8)?,
        cree_le: r.get(9)?,
        contact_principal: r.get(10)?,
        archive: r.get(11)?,
        code: r.get(12)?,
        bloque: r.get(13)?,
        categorie: r.get(14)?,
        commercial: r.get(15)?,
        encours_max: r.get(16)?,
        pays: r.get(17)?,
    })
}

pub fn archiver(conn: &mut Connection, id: i64) -> Resultat<()> {
    let tx = conn.transaction()?;
    archive::archiver(&tx, TableArchivable::Clients, id)?;
    tx.commit()?;
    Ok(())
}

pub fn restaurer(conn: &mut Connection, id: i64) -> Resultat<()> {
    let tx = conn.transaction()?;
    archive::restaurer(&tx, TableArchivable::Clients, id)?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clients::model::Civilite;
    use crate::db::ouvrir_en_memoire;
    use crate::tiers::adresses::{Adresse, TypeAdresse};
    use crate::tiers::contacts::Contact;

    fn s(v: &str) -> Option<String> {
        Some(v.to_string())
    }

    fn contact(nom: &str) -> Contact {
        Contact { nom: s(nom), ..Default::default() }
    }

    fn hotel() -> SaisieClient {
        SaisieClient {
            type_client: TypeClient::Entreprise,
            raison_sociale: s("Hôtel du Lac"),
            forme_juridique: s("SAS"),
            siret: s("73282932000074"),
            tva_intracom: s("FR44732829320"),
            adresse: Some(Adresse { ville: s("Évian-les-Bains"), code_postal: s("74500"), ..Default::default() }),
            contacts: vec![
                contact("Martin"),
                Contact {
                    civilite: Some(Civilite::Madame),
                    prenom: s("Nathalie"),
                    fonction: s("Directrice"),
                    principal: true,
                    ..contact("Roux")
                },
            ],
            ..Default::default()
        }
    }

    /// Saisie équivalente à la fiche (ce que renvoie le formulaire sans modification).
    fn saisie_de(d: &ClientDetail) -> SaisieClient {
        SaisieClient {
            type_client: d.type_client,
            civilite: d.civilite,
            nom: d.nom.clone(),
            prenom: d.prenom.clone(),
            raison_sociale: d.raison_sociale.clone(),
            pays: Some(d.pays.clone()),
            identifiant_entreprise: d.identifiant_entreprise.clone(),
            forme_juridique: d.forme_juridique.clone(),
            siret: d.siret.clone(),
            tva_intracom: d.tva_intracom.clone(),
            email: d.email.clone(),
            telephone: d.telephone.clone(),
            mobile: d.mobile.clone(),
            adresse: d.adresse.clone(),
            autres_adresses: d.autres_adresses.clone(),
            contacts: d.contacts.clone(),
            taux_tva_id: d.taux_tva_id,
            condition_paiement_id: d.condition_paiement_id,
            categorie_comptable_id: d.categorie_comptable_id,
            tarif_id: d.tarif_id,
            commercial_id: d.commercial_id,
            encours_max: d.encours_max,
            langue: d.langue,
            compte_collectif: Some(d.compte_collectif.clone()),
            bloque: d.bloque,
            motif_blocage: d.motif_blocage.clone(),
            alerte: d.alerte.clone(),
            notes: d.notes.clone(),
            remises: Some(d.remises.clone()),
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
    fn creation_puis_liste_avec_codes_et_contacts() {
        let mut conn = ouvrir_en_memoire();
        let cree = creer(&mut conn, hotel()).unwrap();
        assert_eq!(cree.nom_affiche, "Hôtel du Lac");
        assert_eq!(cree.code, "CLI00001");
        assert_eq!(cree.ville.as_deref(), Some("Évian-les-Bains"));
        assert_eq!(cree.contact_principal.as_deref(), Some("Nathalie Roux"));
        assert!(cree.cree_le.ends_with('Z'));

        let couple = SaisieClient {
            civilite: Some(Civilite::MonsieurEtMadame),
            nom: s("Dupont"),
            mobile: s("06 12 45 78 90"),
            ..Default::default()
        };
        assert_eq!(creer(&mut conn, couple).unwrap().code, "CLI00002");

        let liste = lister(&conn, false).unwrap();
        assert_eq!(liste.len(), 2);
        assert_eq!(liste[0].nom_affiche, "M. et Mme Dupont");
        assert_eq!(liste[0].telephone.as_deref(), Some("06 12 45 78 90"));

        // Valeurs par défaut : compte 411 et condition des clients (Préférences).
        let fiche = lire(&conn, cree.id).unwrap();
        assert_eq!(fiche.compte_collectif, "411");
        assert_eq!(fiche.libelles.condition_paiement.as_deref(), Some("À réception"));
        assert_eq!(fiche.contacts.len(), 2);
        assert_eq!(fiche.adresse.unwrap().code_postal.as_deref(), Some("74500"));
    }

    #[test]
    fn modification_tracee_et_identifiants_conserves() {
        let mut conn = ouvrir_en_memoire();
        let id = creer(&mut conn, hotel()).unwrap().id;
        let avant = lire(&conn, id).unwrap();
        let ids: Vec<Option<i64>> = avant.contacts.iter().map(|c| c.id).collect();

        // Enregistrer sans rien changer n'écrit rien.
        let inchange = modifier(&mut conn, id, saisie_de(&avant)).unwrap();
        assert_eq!(inchange.modifie_le, avant.modifie_le);
        assert_eq!(audit::historique(&conn, ENTITE, id).unwrap().len(), 1);

        // Changement d'email, du contact principal, ajout d'un contact et d'une adresse de chantier.
        let mut saisie = saisie_de(&avant);
        saisie.email = s("accueil@hotel-du-lac.fr");
        saisie.contacts[0].principal = true;
        saisie.contacts[1].principal = false;
        saisie.contacts.push(contact("Petit"));
        saisie.autres_adresses =
            vec![Adresse { type_adresse: TypeAdresse::Livraison, libelle: s("Chantier"), ville: s("Thonon"), ..Default::default() }];
        let apres = modifier(&mut conn, id, saisie).unwrap();
        assert_eq!(apres.code, avant.code, "le code ne change jamais");
        assert_eq!(apres.contacts[0].id, ids[0]);
        assert_eq!(apres.contacts[1].id, ids[1]);
        assert!(apres.contacts[0].principal && !apres.contacts[1].principal);
        assert_eq!(apres.contacts.len(), 3);
        assert!(apres.autres_adresses[0].par_defaut);

        let h = audit::historique(&conn, ENTITE, id).unwrap();
        assert_eq!(h.last().unwrap().action, "modification");
        assert_eq!(h.last().unwrap().details, Some(json!({ "champs": ["autresAdresses", "contacts", "email"] })));

        // Retrait d'un contact : supprimé, les autres gardent leur identifiant.
        let mut saisie = saisie_de(&apres);
        saisie.contacts.remove(1);
        let apres = modifier(&mut conn, id, saisie).unwrap();
        assert_eq!(apres.contacts.iter().map(|c| c.id).collect::<Vec<_>>()[0], ids[0]);
        assert_eq!(apres.contacts.len(), 2);
    }

    #[test]
    fn contact_d_un_autre_client_refuse() {
        let mut conn = ouvrir_en_memoire();
        let hotel_id = creer(&mut conn, hotel()).unwrap().id;
        let autre = creer(
            &mut conn,
            SaisieClient { type_client: TypeClient::Entreprise, raison_sociale: s("Bois & Co"), ..Default::default() },
        )
        .unwrap();
        let contact_hotel = lire(&conn, hotel_id).unwrap().contacts[0].id;
        let mut saisie = saisie_de(&lire(&conn, autre.id).unwrap());
        saisie.contacts = vec![Contact { id: contact_hotel, ..contact("Intrus") }];
        assert_eq!(champ_en_erreur(modifier(&mut conn, autre.id, saisie)), "contacts.0");
        assert_eq!(lire(&conn, hotel_id).unwrap().contacts.len(), 2, "rien n'a été modifié");
    }

    #[test]
    fn changement_de_type_et_siret() {
        let mut conn = ouvrir_en_memoire();
        let id = creer(&mut conn, hotel()).unwrap().id;
        let mairie = SaisieClient {
            type_client: TypeClient::Collectivite,
            raison_sociale: s("Mairie de Saint-Genis"),
            siret: s("44306184100047"),
            ..Default::default()
        };
        let mairie_id = creer(&mut conn, mairie).unwrap().id;

        // Son propre SIRET est accepté, celui d'un autre client non.
        let mut saisie = saisie_de(&lire(&conn, id).unwrap());
        saisie.telephone = s("04 50 00 00 00");
        modifier(&mut conn, id, saisie.clone()).unwrap();
        saisie.siret = s("44306184100047");
        saisie.tva_intracom = None;
        assert_eq!(champ_en_erreur(modifier(&mut conn, id, saisie)), "siret");

        // Entreprise → particulier : contacts et SIRET retirés.
        let mut particulier = saisie_de(&lire(&conn, id).unwrap());
        particulier.type_client = TypeClient::Particulier;
        particulier.nom = s("Lac");
        let apres = modifier(&mut conn, id, particulier).unwrap();
        assert!(apres.contacts.is_empty() && apres.siret.is_none() && apres.raison_sociale.is_none());
        assert_eq!(apres.nom_affiche, "Lac");
        assert_eq!(lire(&conn, mairie_id).unwrap().siret.as_deref(), Some("44306184100047"));
    }

    #[test]
    fn references_et_compte_collectif() {
        let mut conn = ouvrir_en_memoire();
        let client = || SaisieClient { nom: s("Dupont"), ..Default::default() };

        // Compte collectif : un sous-compte de 411 est accepté, 401 non.
        let id = creer(&mut conn, SaisieClient { compte_collectif: s("4111"), ..client() }).unwrap().id;
        assert_eq!(lire(&conn, id).unwrap().compte_collectif, "4111");
        assert_eq!(champ_en_erreur(creer(&mut conn, SaisieClient { compte_collectif: s("401"), ..client() })), "compteCollectif");

        // Taux de TVA : 2,1 % existe mais est désactivé.
        let taux_21: i64 = conn.query_row("SELECT id FROM taux_tva WHERE taux = 210", [], |r| r.get(0)).unwrap();
        assert_eq!(champ_en_erreur(creer(&mut conn, SaisieClient { taux_tva_id: Some(taux_21), ..client() })), "tauxTvaId");
        assert_eq!(champ_en_erreur(creer(&mut conn, SaisieClient { tarif_id: Some(99), ..client() })), "tarifId");

        // Une valeur désactivée depuis reste acceptée si elle ne change pas.
        let condition: i64 = conn.query_row("SELECT id FROM conditions_paiement WHERE libelle = '60 jours'", [], |r| r.get(0)).unwrap();
        let id = creer(&mut conn, SaisieClient { condition_paiement_id: Some(condition), ..client() }).unwrap().id;
        conn.execute("UPDATE conditions_paiement SET actif = 0 WHERE id = ?1", [condition]).unwrap();
        let mut saisie = saisie_de(&lire(&conn, id).unwrap());
        saisie.telephone = s("01 02 03 04 05");
        assert!(modifier(&mut conn, id, saisie).is_ok());
        assert_eq!(
            champ_en_erreur(creer(&mut conn, SaisieClient { condition_paiement_id: Some(condition), ..client() })),
            "conditionPaiementId"
        );

        // Catégorie « Sous-traitance BTP » : réservée aux professionnels.
        let btp: i64 = conn.query_row("SELECT id FROM categories_comptables WHERE nom LIKE 'Sous-traitance%'", [], |r| r.get(0)).unwrap();
        assert_eq!(
            champ_en_erreur(creer(&mut conn, SaisieClient { categorie_comptable_id: Some(btp), ..client() })),
            "categorieComptableId"
        );
        let mut pro = hotel();
        pro.categorie_comptable_id = Some(btp);
        assert!(creer(&mut conn, pro).is_ok());
    }

    #[test]
    fn archives_masques_par_defaut_et_creation_tracee() {
        let mut conn = ouvrir_en_memoire();
        let cree = creer(&mut conn, SaisieClient { nom: s("Dupont"), ..Default::default() }).unwrap();
        archiver(&mut conn, cree.id).unwrap();
        assert!(lister(&conn, false).unwrap().is_empty());
        let tous = lister(&conn, true).unwrap();
        assert_eq!(tous.len(), 1);
        assert!(tous[0].archive);
        assert!(lire(&conn, cree.id).unwrap().archive, "un client archivé reste consultable");
        restaurer(&mut conn, cree.id).unwrap();
        assert_eq!(lister(&conn, false).unwrap().len(), 1);

        let actions: Vec<String> = audit::historique(&conn, ENTITE, cree.id)
            .unwrap()
            .into_iter()
            .map(|e| e.action)
            .collect();
        assert_eq!(actions, ["creation", "archivage", "restauration"]);
    }

    #[test]
    fn siret_en_double_refuse() {
        let mut conn = ouvrir_en_memoire();
        let client = |nom: &str| SaisieClient {
            type_client: TypeClient::Collectivite,
            raison_sociale: s(nom),
            siret: s("44306184100047"),
            ..Default::default()
        };
        creer(&mut conn, client("Mairie de Saint-Genis")).unwrap();

        match creer(&mut conn, client("Autre mairie")) {
            Err(AppError::Doublon { champ, message }) => {
                assert_eq!(champ, "siret");
                assert!(message.contains("Mairie de Saint-Genis"));
            }
            autre => panic!("doublon attendu, obtenu {autre:?}"),
        }
        assert_eq!(lister(&conn, false).unwrap().len(), 1);
        // Le compteur n'avance pas quand l'enregistrement échoue.
        assert_eq!(creer(&mut conn, SaisieClient { nom: s("Martin"), ..Default::default() }).unwrap().code, "CLI00002");
    }

    #[test]
    fn saisie_invalide_n_ecrit_rien() {
        let mut conn = ouvrir_en_memoire();
        let invalide = SaisieClient {
            type_client: TypeClient::Entreprise,
            raison_sociale: s("Test"),
            contacts: vec![Contact { email: s("x@exemple.fr"), ..Default::default() }],
            ..Default::default()
        };
        assert!(matches!(creer(&mut conn, invalide), Err(AppError::Validation { .. })));
        assert!(lister(&conn, false).unwrap().is_empty());
    }

    #[test]
    fn langue_des_documents() {
        use crate::i18n::Langue;
        let mut conn = ouvrir_en_memoire();
        let id = creer(&mut conn, SaisieClient { nom: s("Smith"), ..Default::default() }).unwrap().id;
        assert_eq!(lire(&conn, id).unwrap().langue, Langue::Fr, "français par défaut");
        let fiche = lire(&conn, id).unwrap();
        let anglais = modifier(&mut conn, id, SaisieClient { langue: Langue::EnGb, ..saisie_de(&fiche) }).unwrap();
        assert_eq!(anglais.langue, Langue::EnGb);
        let historique = audit::historique(&conn, ENTITE, id).unwrap();
        assert_eq!(historique.last().unwrap().details.as_ref().unwrap()["champs"], json!(["langue"]), "modification tracée");
        // La pseudo-langue de développement n'est pas une langue de documents.
        let pseudo = SaisieClient { langue: Langue::Pseudo, ..saisie_de(&anglais) };
        assert_eq!(champ_en_erreur(modifier(&mut conn, id, pseudo)), "langue");
        // Une saisie sans langue (ancien écran, Clippy) vaut le français.
        let saisie: SaisieClient = serde_json::from_value(json!({ "type": "particulier", "nom": "Martin" })).unwrap();
        assert_eq!(saisie.langue, Langue::Fr);
    }
}
