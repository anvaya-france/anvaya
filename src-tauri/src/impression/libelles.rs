//! Textes fixes des gabarits Typst (modeles/commun.typ) et langue du document, à ajouter aux
//! données de chaque PDF destiné à un client ou à un fournisseur (docs/i18n.md). Les gabarits
//! retombent sur le français quand un document est préparé sans eux.

use serde::Serialize;

use crate::i18n::Langue;
use crate::tr;

/// `set text(lang:, region:)` de Typst : césure et guillemets de la langue du document.
#[derive(Debug, Clone, Serialize)]
pub struct LangueTypst {
    pub lang: &'static str,
    pub region: &'static str,
}

/// L'unité imprimée sur une ligne de document. Les unités créées par défaut ont un code français
/// (`ml` pour mètre linéaire, qu'un lecteur anglais lirait millilitre ; `u`, `forfait`…) : dans un
/// document anglais ou espagnol, leur abréviation suit la langue du document. Une unité créée par
/// l'utilisateur, et les symboles universels (kg, l, m², m³, mm, cm, h), s'impriment tels quels.
pub fn unite_imprimee(langue: Langue, code: &str) -> String {
    if langue == Langue::Fr {
        return code.to_string();
    }
    match code {
        "u" => tr!(langue, sens = "abréviation d'unité imprimée"; "u"),
        "paire" => tr!(langue, sens = "abréviation d'unité imprimée"; "paire"),
        "boîte" => tr!(langue, sens = "abréviation d'unité imprimée"; "boîte"),
        "lot" => tr!(langue, sens = "abréviation d'unité imprimée"; "lot"),
        "ml" => tr!(langue, sens = "abréviation d'unité imprimée"; "ml"),
        "j" => tr!(langue, sens = "abréviation d'unité imprimée"; "j"),
        "forfait" => tr!(langue, sens = "abréviation d'unité imprimée"; "forfait"),
        autre => autre.to_string(),
    }
}

pub fn langue_typst(langue: Langue) -> LangueTypst {
    match langue {
        Langue::EnGb => LangueTypst { lang: "en", region: "GB" },
        Langue::EsEs => LangueTypst { lang: "es", region: "ES" },
        Langue::Fr | Langue::Pseudo => LangueTypst { lang: "fr", region: "FR" },
    }
}

/// Les textes que les gabarits écrivent eux-mêmes ; les titres de colonnes du modèle
/// d'impression, choisis par l'utilisateur, gardent la priorité.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Libelles {
    pub suite: String,
    pub page: String,
    pub numero: String,
    pub numero_emission: String,
    pub date: String,
    pub sous_total: String,
    pub cgv: String,
    pub objet: String,
    pub code: String,
    pub designation: String,
    pub marche: String,
    pub avancement: String,
    pub cumul: String,
    pub deja: String,
    pub tva: String,
    pub montant: String,
    pub commande: String,
    pub livre: String,
    pub quantite: String,
    pub unite: String,
    pub reste: String,
    pub prix: String,
    pub remise: String,
    pub total: String,
    /// Entre un libellé et sa valeur (« Lieu de livraison : … ») : espace avant en français.
    pub deux_points: String,
    /// Intitulés des deux blocs d'un en-tête face à face.
    pub emetteur: String,
    pub client: String,
}

pub fn libelles(langue: Langue) -> Libelles {
    Libelles {
        suite: tr!(langue, sens = "en-tête des pages suivantes d'un PDF"; "(suite)"),
        page: tr!(langue, sens = "pied de page d'un PDF, suivi de « 1 / 2 »"; "Page"),
        numero: tr!(langue, sens = "numéro d'un document imprimé, abrégé"; "N°"),
        numero_emission: tr!(langue; "Numéro attribué à l'émission"),
        date: tr!(langue, sens = "date d'un document imprimé, suivie de la date"; "Date :"),
        sous_total: tr!(langue; "Sous-total"),
        cgv: tr!(langue; "Conditions générales de vente"),
        objet: tr!(langue, sens = "objet d'un document ou d'une lettre, suivi de l'objet"; "Objet :"),
        code: tr!(langue, sens = "colonne d'un document imprimé"; "Code"),
        designation: tr!(langue, sens = "colonne d'un document imprimé"; "Désignation"),
        marche: tr!(langue, sens = "colonne d'une situation de travaux"; "Marché HT"),
        avancement: tr!(langue, sens = "colonne d'une situation de travaux, avancement abrégé"; "Avanc."),
        cumul: tr!(langue, sens = "colonne d'une situation de travaux"; "Cumul HT"),
        deja: tr!(langue, sens = "colonne d'une situation de travaux"; "Déjà facturé"),
        tva: tr!(langue, sens = "colonne d'un document imprimé"; "TVA"),
        montant: tr!(langue, sens = "colonne d'une situation de travaux"; "Montant HT"),
        commande: tr!(langue, sens = "colonne d'un bon de livraison, quantité commandée"; "Commandé"),
        livre: tr!(langue, sens = "colonne d'un bon de livraison, quantité livrée"; "Livré"),
        quantite: tr!(langue, sens = "colonne d'un document imprimé, quantité abrégée"; "Qté"),
        unite: tr!(langue, sens = "colonne d'un document imprimé"; "Unité"),
        reste: tr!(langue, sens = "colonne d'un bon de livraison, reste à livrer"; "Reste"),
        prix: tr!(langue, sens = "colonne d'un document imprimé, prix unitaire hors taxe abrégé"; "PU HT"),
        remise: tr!(langue, sens = "colonne d'un document imprimé, remise de prix abrégée"; "Rem."),
        total: tr!(langue, sens = "colonne d'un document imprimé"; "Total HT"),
        deux_points: tr!(langue, sens = "séparateur entre un libellé et sa valeur, espace avant en français"; " : "),
        emetteur: tr!(langue, sens = "intitulé du bloc de l'entreprise sur un document imprimé"; "Émetteur"),
        client: tr!(langue, sens = "intitulé du bloc d'adresse du client sur un document imprimé"; "Client"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn francais_par_defaut_et_pseudo_langue() {
        let fr = libelles(Langue::Fr);
        assert_eq!((fr.page.as_str(), fr.numero.as_str(), fr.date.as_str()), ("Page", "N°", "Date :"));
        assert!(libelles(Langue::Pseudo).total.starts_with("⟦Total HT"));
        assert_eq!(langue_typst(Langue::EsEs).lang, "es");
    }

    #[test]
    fn unites_imprimees_dans_la_langue_du_document() {
        // « ml » (mètre linéaire) se lirait millilitre en anglais.
        assert_eq!(unite_imprimee(Langue::Fr, "ml"), "ml");
        assert_eq!(unite_imprimee(Langue::EnGb, "ml"), "lm");
        assert_eq!(unite_imprimee(Langue::EnGb, "forfait"), "lump sum");
        assert_eq!(unite_imprimee(Langue::EsEs, "u"), "ud.");
        assert_eq!(unite_imprimee(Langue::EsEs, "forfait"), "tanto alzado");
        // Symboles universels et unités de l'utilisateur : tels quels.
        assert_eq!(unite_imprimee(Langue::EnGb, "m²"), "m²");
        assert_eq!(unite_imprimee(Langue::EsEs, "sac"), "sac");
    }
}
