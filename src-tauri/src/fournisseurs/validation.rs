//! Nettoyage et validation de la saisie d'un fournisseur.

use super::model::SaisieFournisseur;
use crate::tr;
use crate::commun::identifiants::{bic_valide, email_valide, iban_valide, siret_valide, verifier_tva};
use crate::commun::saisie::{compact, email, est_france, texte};
use crate::error::{AppError, Resultat};
use crate::tiers::{adresses, contacts, identite, TypeTiers};

pub fn preparer(f: SaisieFournisseur) -> Resultat<SaisieFournisseur> {
    let f = nettoyer(f);
    valider(&f)?;
    Ok(f)
}

fn nettoyer(mut f: SaisieFournisseur) -> SaisieFournisseur {
    f.raison_sociale = texte(f.raison_sociale);
    f.forme_juridique = texte(f.forme_juridique);
    f.siret = compact(f.siret);
    f.tva_intracom = compact(f.tva_intracom);
    // Pays : hors de France, pas de SIRET mais le numéro d'identification du pays.
    let pays = identite::nettoyer_pays(f.pays.or_else(|| f.adresse.as_ref().and_then(|a| a.pays.clone())));
    let france = est_france(Some(&pays));
    if !france {
        f.siret = None;
    }
    f.identifiant_entreprise = if france { None } else { identite::nettoyer_identifiant(f.identifiant_entreprise) };
    f.email = email(f.email);
    f.telephone = texte(f.telephone);
    f.mobile = texte(f.mobile);
    f.site_web = texte(f.site_web);
    // L'adresse principale est dans le pays d'établissement.
    f.adresse = adresses::nettoyer_principale(f.adresse).map(|a| adresses::Adresse { pays: Some(pays.clone()), ..a });
    f.autres_adresses = adresses::nettoyer_autres(f.autres_adresses);
    f.pays = Some(pays);
    f.contacts = contacts::nettoyer(f.contacts);
    f.compte_collectif = texte(f.compte_collectif);
    f.compte_charge = texte(f.compte_charge);
    f.iban = compact(f.iban);
    f.bic = compact(f.bic);
    f.conditions_port = texte(f.conditions_port);
    f.notre_numero_client = texte(f.notre_numero_client);
    f.notes = texte(f.notes);
    f
}

fn erreur<T>(champ: &str, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

fn valider(f: &SaisieFournisseur) -> Resultat<()> {
    if f.raison_sociale.is_none() {
        return erreur("raisonSociale", tr!("La raison sociale est obligatoire."));
    }
    identite::valider(TypeTiers::Fournisseur, f.pays.as_deref().unwrap_or("FR"), f.identifiant_entreprise.as_deref())?;
    if let Some(siret) = &f.siret {
        if siret.len() != 14 || !siret.bytes().all(|b| b.is_ascii_digit()) {
            return erreur("siret", tr!("Le SIRET doit comporter 14 chiffres."));
        }
        if !siret_valide(siret) {
            return erreur("siret", tr!("Ce numéro SIRET n'est pas valide (clé de contrôle incorrecte)."));
        }
    }
    if let Some(tva) = &f.tva_intracom {
        if let Err(message) = verifier_tva(tva, f.siret.as_deref()) {
            return erreur("tvaIntracom", &message);
        }
    }
    if let Some(e) = &f.email {
        if !email_valide(e) {
            return erreur("email", tr!("Adresse email invalide."));
        }
    }
    f.langue.verifier_pour_documents("langue")?;
    adresses::valider(TypeTiers::Fournisseur, f.adresse.as_ref(), &f.autres_adresses)?;
    contacts::valider(&f.contacts)?;
    if let Some(compte) = &f.compte_charge {
        if !(compte.starts_with('6') || compte.starts_with('2')) {
            return erreur(
                "compteCharge",
                tr!("Choisissez un compte de charge (classe 6, ex. 601 ou 607) ou d'immobilisation (classe 2)."),
            );
        }
    }
    if let Some(iban) = &f.iban {
        if !iban_valide(iban) {
            return erreur("iban", tr!("Cet IBAN n'est pas valide (vérifiez les caractères et la clé)."));
        }
    }
    if let Some(bic) = &f.bic {
        if !bic_valide(bic) {
            return erreur("bic", tr!("Le BIC comporte 8 ou 11 caractères (ex. AGRIFRPP882)."));
        }
    }
    Ok(())
}
