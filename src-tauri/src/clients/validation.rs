//! Nettoyage et validation de la saisie d'un client (création ou modification).
//!
//! Les noms de champ renvoyés dans les erreurs sont ceux du formulaire Angular
//! (camelCase ; `adresse.codePostal`, `autresAdresses.<i>.ville`, `contacts.<i>.nom`).

use super::model::{SaisieClient, TypeClient};
use crate::tr;
use crate::commun::identifiants::{bic_valide, email_valide, iban_valide, rna_valide, siret_valide, verifier_tva};
use crate::commun::saisie::{compact, email, texte};
use crate::error::{AppError, Resultat};
use crate::tiers::{adresses, contacts, TypeTiers};

/// Nettoie la saisie, retire les champs étrangers au type de client, puis valide.
pub fn preparer(client: SaisieClient) -> Resultat<SaisieClient> {
    let client = nettoyer(client);
    valider(&client)?;
    Ok(client)
}

// ---------------------------------------------------------------------------
// Nettoyage
// ---------------------------------------------------------------------------

fn garder<T>(autorise: bool, v: Option<T>) -> Option<T> {
    if autorise { v } else { None }
}

fn nettoyer(mut c: SaisieClient) -> SaisieClient {
    use TypeClient::*;
    let t = c.type_client;

    // Identité : seuls les champs du type choisi sont conservés.
    c.civilite = garder(t == Particulier, c.civilite);
    c.nom = garder(t == Particulier, texte(c.nom));
    c.prenom = garder(t == Particulier, texte(c.prenom));
    c.raison_sociale = garder(t != Particulier, texte(c.raison_sociale));
    c.forme_juridique = garder(matches!(t, Entreprise | Collectivite), texte(c.forme_juridique));
    c.siret = garder(t != Particulier, compact(c.siret));
    c.tva_intracom = garder(matches!(t, Entreprise | Association), compact(c.tva_intracom));
    c.rna = garder(t == Association, compact(c.rna));
    c.code_service = garder(t == Collectivite, texte(c.code_service));
    c.immatriculation_copro = garder(t == Copropriete, compact(c.immatriculation_copro));
    c.syndic = garder(t == Copropriete, texte(c.syndic));

    // Coordonnées
    c.email = email(c.email);
    c.telephone = texte(c.telephone);
    c.mobile = texte(c.mobile);
    c.site_web = texte(c.site_web);
    c.adresse = adresses::nettoyer_principale(c.adresse);
    c.autres_adresses = adresses::nettoyer_autres(c.autres_adresses);
    // Les contacts sont réservés aux personnes morales.
    c.contacts = if t == Particulier { Vec::new() } else { contacts::nettoyer(c.contacts) };

    // Comptabilité, banque, blocage
    c.compte_collectif = texte(c.compte_collectif);
    c.iban = compact(c.iban);
    c.bic = compact(c.bic);
    c.motif_blocage = garder(c.bloque, texte(c.motif_blocage));
    c.alerte = texte(c.alerte);
    c.notes = texte(c.notes);
    c
}

// ---------------------------------------------------------------------------
// Validation
// ---------------------------------------------------------------------------

fn erreur<T>(champ: impl Into<String>, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

fn valider(c: &SaisieClient) -> Resultat<()> {
    use TypeClient::*;

    match c.type_client {
        Particulier if c.nom.is_none() => return erreur("nom", tr!("Le nom est obligatoire.")),
        Particulier => {}
        t if c.raison_sociale.is_none() => {
            let message = match t {
                Entreprise => tr!("La raison sociale est obligatoire."),
                Collectivite => tr!("Le nom de la collectivité est obligatoire."),
                Association => tr!("Le nom de l'association est obligatoire."),
                _ => tr!("Le nom de la copropriété est obligatoire."),
            };
            return erreur("raisonSociale", message);
        }
        _ => {}
    }

    if let Some(siret) = &c.siret {
        if siret.len() != 14 || !siret.bytes().all(|b| b.is_ascii_digit()) {
            return erreur("siret", tr!("Le SIRET doit comporter 14 chiffres."));
        }
        if !siret_valide(siret) {
            return erreur("siret", tr!("Ce numéro SIRET n'est pas valide (clé de contrôle incorrecte)."));
        }
    }

    if let Some(tva) = &c.tva_intracom {
        if let Err(message) = verifier_tva(tva, c.siret.as_deref()) {
            return erreur("tvaIntracom", &message);
        }
    }

    if let Some(rna) = &c.rna {
        if !rna_valide(rna) {
            return erreur("rna", tr!("Le numéro RNA commence par W suivi de 9 caractères (ex. W751234567)."));
        }
    }

    if let Some(e) = &c.email {
        if !email_valide(e) {
            return erreur("email", tr!("Adresse email invalide."));
        }
    }

    c.langue.verifier_pour_documents("langue")?;
    adresses::valider(TypeTiers::Client, c.adresse.as_ref(), &c.autres_adresses)?;
    contacts::valider(&c.contacts)?;
    if let Some(remises) = &c.remises {
        crate::catalogue::remises::valider(remises)?;
    }

    if c.encours_max.is_some_and(|m| m < 0) {
        return erreur("encoursMax", tr!("Le plafond d'encours ne peut pas être négatif."));
    }
    if let Some(iban) = &c.iban {
        if !iban_valide(iban) {
            return erreur("iban", tr!("Cet IBAN n'est pas valide (vérifiez les caractères et la clé)."));
        }
    }
    if let Some(bic) = &c.bic {
        if !bic_valide(bic) {
            return erreur("bic", tr!("Le BIC comporte 8 ou 11 caractères (ex. AGRIFRPP882)."));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tiers::adresses::{Adresse, TypeAdresse};
    use crate::tiers::contacts::Contact;

    fn s(v: &str) -> Option<String> {
        Some(v.to_string())
    }

    fn entreprise() -> SaisieClient {
        SaisieClient {
            type_client: TypeClient::Entreprise,
            raison_sociale: s("Menuiserie Exemple"),
            ..Default::default()
        }
    }

    fn champ_en_erreur(r: Resultat<SaisieClient>) -> String {
        match r {
            Err(AppError::Validation { champ, .. }) => champ,
            autre => panic!("erreur de validation attendue, obtenu {autre:?}"),
        }
    }

    #[test]
    fn tva_verifiee_et_rapprochee_du_siret() {
        let mut c = entreprise();
        c.siret = s("732 829 320 00074");
        c.tva_intracom = s("fr 44 732829320");
        let c = preparer(c).expect("valide");
        assert_eq!(c.siret.as_deref(), Some("73282932000074"));
        assert_eq!(c.tva_intracom.as_deref(), Some("FR44732829320"));

        let mut mauvaise_cle = entreprise();
        mauvaise_cle.tva_intracom = s("FR45732829320");
        assert_eq!(champ_en_erreur(preparer(mauvaise_cle)), "tvaIntracom");

        let mut autre_siren = entreprise();
        autre_siren.siret = s("44306184100047");
        autre_siren.tva_intracom = s("FR44732829320");
        assert_eq!(champ_en_erreur(preparer(autre_siren)), "tvaIntracom");

        let mut belge = entreprise();
        belge.tva_intracom = s("BE0123456789");
        assert!(preparer(belge).is_ok());
    }

    #[test]
    fn champs_obligatoires_selon_le_type() {
        let particulier = SaisieClient::default();
        assert_eq!(champ_en_erreur(preparer(particulier)), "nom");

        for t in [
            TypeClient::Entreprise,
            TypeClient::Collectivite,
            TypeClient::Association,
            TypeClient::Copropriete,
        ] {
            // Un nom de particulier ne suffit pas pour une personne morale.
            let c = SaisieClient { type_client: t, nom: s("Dupont"), ..Default::default() };
            assert_eq!(champ_en_erreur(preparer(c)), "raisonSociale", "{t:?}");
        }
    }

    #[test]
    fn champs_etrangers_au_type_retires() {
        let particulier = SaisieClient {
            nom: s("  Dupont "),
            raison_sociale: s("Ignorée"),
            siret: s("73282932000074"),
            contacts: vec![Contact { nom: s("X"), ..Default::default() }],
            autres_adresses: vec![Adresse { type_adresse: TypeAdresse::Livraison, ville: s("Annecy"), ..Default::default() }],
            ..Default::default()
        };
        let c = preparer(particulier).unwrap();
        assert_eq!(c.nom.as_deref(), Some("Dupont"));
        assert!(c.raison_sociale.is_none() && c.siret.is_none());
        assert!(c.contacts.is_empty());
        assert_eq!(c.autres_adresses.len(), 1, "un particulier peut avoir une adresse de chantier");

        let mut asso = entreprise();
        asso.type_client = TypeClient::Association;
        asso.rna = s("w751234567");
        asso.forme_juridique = s("SARL");
        let c = preparer(asso).unwrap();
        assert_eq!(c.rna.as_deref(), Some("W751234567"));
        assert!(c.forme_juridique.is_none());
    }

    #[test]
    fn contacts_nettoyes_avec_un_seul_principal() {
        let mut c = entreprise();
        c.contacts = vec![
            Contact { prenom: s(" "), ..Default::default() }, // vide : ignoré
            Contact { nom: s("Moreau"), ..Default::default() },
            Contact { nom: s("Roux"), principal: true, ..Default::default() },
        ];
        let c = preparer(c).unwrap();
        assert_eq!(c.contacts.len(), 2);
        assert!(!c.contacts[0].principal && c.contacts[1].principal);

        let mut sans_nom = entreprise();
        sans_nom.contacts = vec![Contact { prenom: s("Claire"), ..Default::default() }];
        assert_eq!(champ_en_erreur(preparer(sans_nom)), "contacts.0.nom");
    }

    #[test]
    fn coordonnees_banque_et_blocage() {
        let mut cp = entreprise();
        cp.adresse = Some(Adresse { code_postal: s("6900"), ..Default::default() });
        assert_eq!(champ_en_erreur(preparer(cp)), "adresse.codePostal");

        let mut etranger = entreprise();
        etranger.adresse = Some(Adresse { pays: s("Belgique"), code_postal: s("1000"), ..Default::default() });
        assert!(preparer(etranger).is_ok());

        let mut mail = entreprise();
        mail.email = s("contact@exemple");
        assert_eq!(champ_en_erreur(preparer(mail)), "email");

        let mut rna = entreprise();
        rna.type_client = TypeClient::Association;
        rna.rna = s("751234567");
        assert_eq!(champ_en_erreur(preparer(rna)), "rna");

        let mut iban = entreprise();
        iban.iban = s("FR76 3000 6000 0112 3456 7890 188");
        assert_eq!(champ_en_erreur(preparer(iban)), "iban");

        let mut plafond = entreprise();
        plafond.encours_max = Some(-1);
        assert_eq!(champ_en_erreur(preparer(plafond)), "encoursMax");

        // Le motif de blocage n'est gardé que si le client est bloqué.
        let mut debloque = entreprise();
        debloque.motif_blocage = s("Impayés");
        assert!(preparer(debloque).unwrap().motif_blocage.is_none());
    }
}
