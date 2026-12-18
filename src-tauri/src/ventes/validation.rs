//! Nettoyage et contrôles de la saisie d'un document, sans accès à la base.

use chrono::NaiveDate;

use super::model::{SaisieDocument, SaisieLigne};
use super::{NatureFacture, TypeDocument};
use crate::commun::calcul::{RemiseGlobale, TypeLigne, CENT_POUR_CENT};
use crate::commun::saisie::texte;
use crate::error::{AppError, Resultat};
use crate::tr;

fn erreur<T>(champ: impl Into<String>, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

pub fn date_valide(texte: &str) -> bool {
    texte.len() == 10 && NaiveDate::parse_from_str(texte, "%Y-%m-%d").is_ok()
}

fn verifier_date(champ: &str, valeur: Option<&str>) -> Resultat<()> {
    match valeur {
        Some(d) if !date_valide(d) => erreur(champ, tr!("Date invalide.")),
        _ => Ok(()),
    }
}

fn nettoyer_ligne(mut l: SaisieLigne) -> SaisieLigne {
    l.code = texte(l.code);
    l.designation = l.designation.trim().to_string();
    l.description = texte(l.description);
    l.unite = texte(l.unite);
    l.nature = texte(l.nature);
    if l.type_ligne == TypeLigne::Deduction {
        // Déduction d'acompte : montant et TVA imposés par le serveur, taux de l'acompte.
        l.article_id = None;
        l.code = None;
        l.unite = None;
        l.nature = None;
        l.cout_unitaire = None;
        l.avancement = None;
    } else if !l.type_ligne.a_un_montant() {
        // Titre, texte, sous-total : aucune valeur chiffrée.
        l.article_id = None;
        l.code = None;
        l.unite = None;
        l.nature = None;
        l.quantite = 0;
        l.prix_unitaire = 0;
        l.remise = 0;
        l.taux_tva_id = None;
        l.cout_unitaire = None;
        l.avancement = None;
        if l.type_ligne == TypeLigne::SousTotal {
            l.designation.clear();
            l.description = None;
        }
    }
    if l.type_ligne == TypeLigne::Libre {
        l.article_id = None;
        l.nature = None;
    }
    // La copie d'une configuration n'appartient qu'à une ligne d'article (étape C7a).
    if l.type_ligne != TypeLigne::Article {
        l.configuration = None;
    }
    l
}

pub fn nettoyer(mut s: SaisieDocument) -> SaisieDocument {
    s.date = s.date.trim().to_string();
    s.objet = texte(s.objet);
    s.reference_client = texte(s.reference_client);
    s.date_validite = texte(s.date_validite);
    s.date_debut_travaux = texte(s.date_debut_travaux);
    s.duree_travaux = texte(s.duree_travaux);
    s.date_livraison = texte(s.date_livraison);
    s.gestion_dechets = texte(s.gestion_dechets);
    s.introduction = texte(s.introduction);
    s.pied = texte(s.pied);
    s.notes_internes = texte(s.notes_internes);
    s.date_echeance_retenue = texte(s.date_echeance_retenue);
    s.categorie_operation = texte(s.categorie_operation);
    // Champs propres à chaque type de document.
    match s.type_document {
        TypeDocument::Devis => s.date_livraison = None,
        TypeDocument::CommandeClient => {
            s.date_validite = None;
            s.hors_etablissement = false;
            s.gestion_dechets = None;
        }
        TypeDocument::BonLivraison => {
            s.date_validite = None;
            s.hors_etablissement = false;
            s.gestion_dechets = None;
            s.acompte_pourcent = None;
            s.date_debut_travaux = None;
            s.duree_travaux = None;
            s.date_livraison = None;
            s.condition_paiement_id = None;
            s.retenue_pourcent = 0;
        }
        TypeDocument::Facture | TypeDocument::Avoir => {
            s.date_validite = None;
            s.hors_etablissement = false;
            s.gestion_dechets = None;
            // Le pourcentage d'acompte n'a de sens que sur une facture d'acompte.
            if s.type_document == TypeDocument::Avoir || s.nature != NatureFacture::Acompte {
                s.acompte_pourcent = None;
                s.acompte_montant_ttc = None;
            }
        }
    }
    if !matches!(s.type_document, TypeDocument::Facture | TypeDocument::Avoir) {
        s.date_echeance_retenue = None;
        s.categorie_operation = None;
        s.acompte_montant_ttc = None;
    }
    s.lignes = s.lignes.into_iter().map(nettoyer_ligne).collect();
    s
}

/// Contrôles de forme. Les références (client, articles, taux…) sont vérifiées par `repo`.
pub fn valider(s: &SaisieDocument, type_document: TypeDocument) -> Resultat<()> {
    if s.client_id.is_none() {
        return erreur("clientId", tr!("Choisissez un client."));
    }
    if !date_valide(&s.date) {
        return erreur("date", tr!("Date du document invalide."));
    }
    s.langue.verifier_pour_documents("langue")?;
    verifier_date("dateValidite", s.date_validite.as_deref())?;
    verifier_date("dateDebutTravaux", s.date_debut_travaux.as_deref())?;
    verifier_date("dateLivraison", s.date_livraison.as_deref())?;
    verifier_date("dateEcheanceRetenue", s.date_echeance_retenue.as_deref())?;
    if let Some(l) = &s.date_livraison {
        // Une facture peut suivre la livraison ; une commande la précède.
        if type_document == TypeDocument::CommandeClient && l < &s.date {
            return erreur("dateLivraison", tr!("La livraison prévue ne peut pas précéder la date de la commande."));
        }
    }
    if !(0..=500).contains(&s.retenue_pourcent) {
        return erreur(
            "retenuePourcent",
            tr!("La retenue de garantie est de 5 % au plus (loi n° 71-584 du 16 juillet 1971)."),
        );
    }
    if let Some(c) = &s.categorie_operation {
        if !matches!(c.as_str(), "biens" | "services" | "mixte") {
            return erreur("categorieOperation", tr!("Catégorie de l'opération inconnue."));
        }
    }
    if s.acompte_montant_ttc.is_some_and(|m| m <= 0) {
        return erreur("acompteMontantTtc", tr!("Le montant de l'acompte doit être positif."));
    }
    if let Some(v) = &s.date_validite {
        if v < &s.date {
            return erreur("dateValidite", tr!("La date de validité ne peut pas précéder la date du devis."));
        }
    }
    if let Some(p) = s.acompte_pourcent {
        if !(0..=CENT_POUR_CENT).contains(&p) {
            return erreur("acomptePourcent", tr!("L'acompte va de 0 à 100 %."));
        }
    }
    match s.remise_globale {
        RemiseGlobale::Pourcentage(p) if !(0..=CENT_POUR_CENT).contains(&p) => {
            return erreur("remiseGlobale", tr!("La remise va de 0 à 100 %."));
        }
        RemiseGlobale::Montant(m) if m < 0 => return erreur("remiseGlobale", tr!("La remise ne peut pas être négative.")),
        _ => {}
    }
    if s.lignes.len() > 2000 {
        return erreur("lignes", tr!("Un document ne peut pas dépasser 2 000 lignes."));
    }
    for (i, l) in s.lignes.iter().enumerate() {
        let champ = |nom: &str| format!("lignes.{i}.{nom}");
        match l.type_ligne {
            TypeLigne::Deduction if !matches!(type_document, TypeDocument::Facture | TypeDocument::Avoir) => {
                return erreur(champ("type"), tr!("Les déductions d'acompte ne figurent que sur les factures."));
            }
            TypeLigne::Article if l.article_id.is_none() => {
                return erreur(champ("code"), tr!("Ligne {numero} : choisissez un article dans le catalogue.", numero = i + 1));
            }
            TypeLigne::Titre | TypeLigne::Texte if l.designation.trim().is_empty() => {
                return erreur(champ("designation"), tr!("Ligne {numero} : le texte est vide.", numero = i + 1));
            }
            _ => {}
        }
        if l.type_ligne.a_un_montant() {
            if l.designation.trim().is_empty() {
                return erreur(champ("designation"), tr!("Ligne {numero} : la désignation est obligatoire.", numero = i + 1));
            }
            if !(0..=CENT_POUR_CENT).contains(&l.remise) {
                return erreur(champ("remise"), tr!("Ligne {numero} : la remise va de 0 à 100 %.", numero = i + 1));
            }
            if l.avancement.is_some_and(|a| !(0..=CENT_POUR_CENT).contains(&a)) {
                return erreur(champ("avancement"), tr!("Ligne {numero} : l'avancement va de 0 à 100 %.", numero = i + 1));
            }
            if l.quantite.abs() > 1_000_000_000_000 || l.prix_unitaire.abs() > 100_000_000_000_000 {
                return erreur(champ("quantite"), tr!("Ligne {numero} : montant trop élevé.", numero = i + 1));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saisie() -> SaisieDocument {
        SaisieDocument { client_id: Some(1), date: "2026-12-10".into(), ..Default::default() }
    }

    #[test]
    fn controles_de_forme() {
        assert!(valider(&saisie(), TypeDocument::Devis).is_ok());
        assert!(valider(&SaisieDocument { client_id: None, ..saisie() }, TypeDocument::Devis).is_err());
        assert!(valider(&SaisieDocument { date: "10/12/2026".into(), ..saisie() }, TypeDocument::Devis).is_err());
        let avant = SaisieDocument { date_validite: Some("2026-12-01".into()), ..saisie() };
        assert!(valider(&avant, TypeDocument::Devis).is_err(), "validité avant la date du devis");

        let ligne = |type_ligne, designation: &str| SaisieLigne { type_ligne, designation: designation.into(), ..Default::default() };
        let sans_article = SaisieDocument { lignes: vec![ligne(TypeLigne::Article, "Porte")], ..saisie() };
        assert!(valider(&sans_article, TypeDocument::Devis).is_err());
        let titre_vide = SaisieDocument { lignes: vec![ligne(TypeLigne::Titre, " ")], ..saisie() };
        assert!(valider(&titre_vide, TypeDocument::Devis).is_err());
        let deduction = SaisieDocument { lignes: vec![ligne(TypeLigne::Deduction, "Acompte")], ..saisie() };
        assert!(valider(&deduction, TypeDocument::Devis).is_err());
    }

    #[test]
    fn champs_propres_a_chaque_type() {
        let complet = SaisieDocument {
            date_validite: Some("2026-12-31".into()),
            date_livraison: Some("2026-12-20".into()),
            date_debut_travaux: Some("2026-12-15".into()),
            acompte_pourcent: Some(3000),
            gestion_dechets: Some("Déchèterie".into()),
            hors_etablissement: true,
            condition_paiement_id: Some(1),
            ..saisie()
        };
        let devis = nettoyer(SaisieDocument { type_document: TypeDocument::Devis, ..complet.clone() });
        assert!(devis.date_livraison.is_none() && devis.date_validite.is_some() && devis.hors_etablissement);
        let commande = nettoyer(SaisieDocument { type_document: TypeDocument::CommandeClient, ..complet.clone() });
        assert!(commande.date_validite.is_none() && commande.gestion_dechets.is_none() && !commande.hors_etablissement);
        assert_eq!((commande.acompte_pourcent, commande.date_livraison.as_deref()), (Some(3000), Some("2026-12-20")));
        let bon = nettoyer(SaisieDocument { type_document: TypeDocument::BonLivraison, ..complet });
        assert!(bon.acompte_pourcent.is_none() && bon.date_debut_travaux.is_none() && bon.date_livraison.is_none());
        assert!(bon.condition_paiement_id.is_none());
        let avant = SaisieDocument { date_livraison: Some("2026-12-01".into()), ..saisie() };
        assert!(valider(&avant, TypeDocument::CommandeClient).is_err(), "livraison avant la commande");
        assert!(valider(&avant, TypeDocument::Facture).is_ok(), "une facture suit la livraison");
        assert!(valider(&SaisieDocument { retenue_pourcent: 600, ..saisie() }, TypeDocument::Facture).is_err());
        let deduction = nettoyer(SaisieDocument {
            type_document: TypeDocument::Facture,
            lignes: vec![SaisieLigne { type_ligne: TypeLigne::Deduction, designation: "Acompte".into(), taux_tva_id: Some(1), ..Default::default() }],
            ..saisie()
        });
        assert_eq!(deduction.lignes[0].taux_tva_id, Some(1), "la déduction garde le taux de l'acompte");
    }

    #[test]
    fn nettoyage_des_lignes_sans_montant() {
        let s = nettoyer(SaisieDocument {
            lignes: vec![SaisieLigne {
                type_ligne: TypeLigne::Titre,
                designation: "  Cuisine  ".into(),
                quantite: 5,
                taux_tva_id: Some(1),
                ..Default::default()
            }],
            ..saisie()
        });
        assert_eq!(s.lignes[0].quantite, 0);
        assert_eq!(s.lignes[0].taux_tva_id, None);
        assert_eq!(s.lignes[0].designation, "Cuisine");
    }
}
