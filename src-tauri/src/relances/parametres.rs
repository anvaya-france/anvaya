//! Réglages des relances (Préférences › Relances) : taux des pénalités, indemnité, délais, et
//! les trois niveaux (délai, canal, textes de la lettre et de l'email avec leurs variables).

use rusqlite::{named_params, Connection};

use super::model::{NiveauRelance, ParametresRelances, ReglagesRelances};
use crate::email::modeles::verifier_avec;
use crate::error::{AppError, Resultat};

/// Variables des textes de relance et leur description.
pub const VARIABLES: &[(&str, &str)] = &[
    ("formule", "Formule d'appel : « Madame, Monsieur, » ; « Bonjour Madame Roux, » dans un email"),
    ("client", "Nom du client"),
    ("code_client", "Code du client"),
    ("entreprise", "Nom de votre entreprise"),
    ("tableau", "Lettre : le tableau des factures (sur sa ligne) ; email : la liste des factures"),
    ("liste_factures", "Liste des factures en retard, une par ligne"),
    ("nombre_factures", "Nombre de factures en retard"),
    ("montant_du", "Total restant dû"),
    ("plus_ancienne_echeance", "Date de la plus ancienne échéance"),
    ("jours_retard", "Jours de retard de la plus ancienne échéance"),
    ("penalites", "Pénalités de retard réclamées"),
    ("taux_penalites", "Taux annuel des pénalités (8,25 %)"),
    ("indemnite", "Indemnité forfaitaire réclamée (40 € par facture)"),
    ("paragraphe_penalites", "Phrase sur les pénalités et l'indemnité, vide s'il n'y en a pas"),
    ("total_reclame", "Total réclamé (reste dû, pénalités, indemnité)"),
    ("date_limite", "Date limite de paiement"),
    ("iban", "IBAN de votre banque par défaut"),
    ("telephone", "Téléphone de l'entreprise"),
    ("email", "Email de l'entreprise"),
    ("signature", "Signature des réglages email"),
];

/// Variables de l'email du relevé de compte (étape 6D).
pub const VARIABLES_RELEVE: &[(&str, &str)] = &[
    ("formule", "Formule d'appel"),
    ("client", "Nom du client"),
    ("entreprise", "Nom de votre entreprise"),
    ("solde", "Solde du compte"),
    ("date", "Date du relevé"),
    ("signature", "Signature des réglages email"),
];

fn erreur<T>(champ: impl Into<String>, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

pub fn lire(conn: &Connection) -> Resultat<ParametresRelances> {
    Ok(conn.query_row(
        "SELECT taux_penalites, indemnite, delai_paiement_jours, montant_minimum, intervalle_min_jours, objet_releve, corps_releve
           FROM parametres_relances WHERE id = 1",
        [],
        |r| {
            Ok(ParametresRelances {
                taux_penalites: r.get(0)?,
                indemnite: r.get(1)?,
                delai_paiement_jours: r.get(2)?,
                montant_minimum: r.get(3)?,
                intervalle_min_jours: r.get(4)?,
                objet_releve: r.get(5)?,
                corps_releve: r.get(6)?,
            })
        },
    )?)
}

pub fn niveaux(conn: &Connection) -> Resultat<Vec<NiveauRelance>> {
    let mut stmt = conn.prepare(
        "SELECT niveau, libelle, delai_jours, canal, objet_lettre, corps_lettre, objet_email, corps_email,
                joindre_factures, penalites, recommande
           FROM niveaux_relance ORDER BY niveau",
    )?;
    let liste = stmt
        .query_map([], |r| {
            Ok(NiveauRelance {
                niveau: r.get(0)?,
                libelle: r.get(1)?,
                delai_jours: r.get(2)?,
                canal: r.get(3)?,
                objet_lettre: r.get(4)?,
                corps_lettre: r.get(5)?,
                objet_email: r.get(6)?,
                corps_email: r.get(7)?,
                joindre_factures: r.get(8)?,
                penalites: r.get(9)?,
                recommande: r.get(10)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

pub fn niveau(conn: &Connection, n: i64) -> Resultat<NiveauRelance> {
    niveaux(conn)?.into_iter().find(|x| x.niveau == n).ok_or_else(|| AppError::validation("niveau", "Le niveau de relance va de 1 à 3."))
}

pub fn lire_reglages(conn: &Connection) -> Resultat<ReglagesRelances> {
    Ok(ReglagesRelances { parametres: lire(conn)?, niveaux: niveaux(conn)? })
}

/// Enregistre les réglages et les trois niveaux ; les textes n'utilisent que des variables connues.
pub fn enregistrer(conn: &mut Connection, r: ReglagesRelances) -> Resultat<ReglagesRelances> {
    let p = &r.parametres;
    if !(0..=10_000).contains(&p.taux_penalites) {
        return erreur("parametres.tauxPenalites", "Le taux des pénalités va de 0 à 100 % par an.");
    }
    if !(0..=90).contains(&p.delai_paiement_jours) {
        return erreur("parametres.delaiPaiementJours", "Le délai de paiement va de 0 à 90 jours.");
    }
    if p.montant_minimum < 0 {
        return erreur("parametres.montantMinimum", "Le montant minimum ne peut pas être négatif.");
    }
    if !(0..=365).contains(&p.intervalle_min_jours) {
        return erreur("parametres.intervalleMinJours", "L'intervalle va de 0 à 365 jours.");
    }
    verifier_avec(&p.objet_releve, "parametres.objetReleve", VARIABLES_RELEVE)?;
    verifier_avec(&p.corps_releve, "parametres.corpsReleve", VARIABLES_RELEVE)?;
    let mut niveaux = r.niveaux.clone();
    niveaux.sort_by_key(|n| n.niveau);
    if niveaux.iter().map(|n| n.niveau).collect::<Vec<_>>() != [1, 2, 3] {
        return erreur("niveaux", "Les trois niveaux de relance sont attendus.");
    }
    for (i, n) in niveaux.iter().enumerate() {
        let champ = |c: &str| format!("niveaux.{i}.{c}");
        if n.libelle.trim().is_empty() {
            return erreur(champ("libelle"), "Le libellé est obligatoire.");
        }
        if !(0..=365).contains(&n.delai_jours) {
            return erreur(champ("delaiJours"), "Le délai va de 0 à 365 jours de retard.");
        }
        if i > 0 && n.delai_jours < niveaux[i - 1].delai_jours {
            return erreur(champ("delaiJours"), "Un niveau vient après le précédent : son délai ne peut pas être plus court.");
        }
        if !matches!(n.canal.as_str(), "email" | "lettre") {
            return erreur(champ("canal"), "Canal : email ou lettre.");
        }
        for (texte, c) in [(&n.objet_lettre, "objetLettre"), (&n.corps_lettre, "corpsLettre"), (&n.objet_email, "objetEmail"), (&n.corps_email, "corpsEmail")] {
            if texte.trim().is_empty() {
                return erreur(champ(c), "Ce texte est obligatoire.");
            }
            verifier_avec(texte, &champ(c), VARIABLES)?;
        }
    }
    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE parametres_relances SET taux_penalites = :taux, indemnite = :indemnite, delai_paiement_jours = :delai,
                montant_minimum = :minimum, intervalle_min_jours = :intervalle, objet_releve = :objet, corps_releve = :corps
          WHERE id = 1",
        named_params! {
            ":taux": p.taux_penalites, ":indemnite": p.indemnite, ":delai": p.delai_paiement_jours,
            ":minimum": p.montant_minimum, ":intervalle": p.intervalle_min_jours,
            ":objet": p.objet_releve.trim(), ":corps": p.corps_releve.trim_end(),
        },
    )?;
    for n in &niveaux {
        tx.execute(
            "UPDATE niveaux_relance SET libelle = :libelle, delai_jours = :delai, canal = :canal, objet_lettre = :objet_lettre,
                    corps_lettre = :corps_lettre, objet_email = :objet_email, corps_email = :corps_email,
                    joindre_factures = :joindre, penalites = :penalites, recommande = :recommande
              WHERE niveau = :niveau",
            named_params! {
                ":libelle": n.libelle.trim(), ":delai": n.delai_jours, ":canal": n.canal,
                ":objet_lettre": n.objet_lettre.trim(), ":corps_lettre": n.corps_lettre.trim_end(),
                ":objet_email": n.objet_email.trim(), ":corps_email": n.corps_email.trim_end(),
                ":joindre": n.joindre_factures, ":penalites": n.penalites, ":recommande": n.recommande, ":niveau": n.niveau,
            },
        )?;
    }
    tx.commit()?;
    lire_reglages(conn)
}
