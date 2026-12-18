//! Nettoyage et validation de la saisie d'un article (sans accès à la base).
//!
//! Champs en erreur : ceux du formulaire Angular (`designation`, `composants.<i>.quantite`,
//! `fournisseurs.<i>.prixAchat`, `prixParticuliers.<i>.fin`, `baremes.<i>.paliers.<j>.prix`…).
//! Les contrôles qui demandent la base (réglages hérités des familles, barèmes de l'article)
//! sont dans `repo::verifier`.

use std::collections::HashSet;

use chrono::NaiveDate;

use super::eco::FILIERES;
use super::model::{SaisieArticle, SaisieEcoArticle};
use super::tarification::{SorteBareme, TypeBareme};
use super::{ModePrix, Nature};
use crate::commun::saisie::texte;
use crate::error::{AppError, Resultat};
use crate::tr;

fn erreur<T>(champ: impl Into<String>, message: String) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

fn pourcentage_valide(v: i64) -> bool {
    (0..=10_000).contains(&v)
}

fn date_valide(d: &str) -> bool {
    NaiveDate::parse_from_str(d, "%Y-%m-%d").is_ok()
}

pub fn preparer(saisie: SaisieArticle) -> Resultat<SaisieArticle> {
    let a = nettoyer(saisie);
    valider(&a)?;
    Ok(a)
}

fn nettoyer(mut a: SaisieArticle) -> SaisieArticle {
    a.code = texte(a.code);
    a.designation = texte(a.designation);
    a.description = texte(a.description);
    a.compte_vente = texte(a.compte_vente);
    a.compte_achat = texte(a.compte_achat);
    a.code_barre = texte(a.code_barre).map(|c| c.replace(' ', ""));
    a.notes = texte(a.notes);
    if a.nature == Nature::Ouvrage {
        // Le coût d'un ouvrage se calcule ; il ne s'achète pas.
        a.prix_achat = None;
        a.fournisseurs.clear();
    } else if a.mode_prix == Some(ModePrix::Composants) {
        a.mode_prix = Some(ModePrix::Fixe);
    }
    // Mode hérité (vide) : coefficient et prix de vente gardés, l'un ou l'autre servira
    // selon le mode de la famille.
    match a.mode_prix {
        Some(ModePrix::Fixe) => a.coefficient = None,
        Some(ModePrix::Coefficient) => a.prix_vente = None,
        Some(ModePrix::Composants) => {
            a.coefficient = None;
            a.prix_vente = None;
        }
        None => {}
    }
    for b in &mut a.baremes {
        b.nom = texte(b.nom.take()).or_else(|| {
            Some(match (b.sorte, b.type_bareme) {
                (SorteBareme::Achat, _) => "Prix d'achat",
                (_, TypeBareme::Promotion) => "Promotion",
                _ => "Prix pour tous",
            })
            .map(String::from)
        });
        b.debut = texte(b.debut.take());
        b.fin = texte(b.fin.take());
        if !b.lignes.is_empty() {
            b.prix = None;
            b.remise = None;
            b.paliers.clear();
            for l in &mut b.lignes {
                l.formule = texte(l.formule.take());
                for c in &mut l.conditions {
                    c.operande = c.operande.trim().to_string();
                    c.valeur = c.valeur.trim().to_string();
                    c.valeur_max = texte(c.valeur_max.take());
                }
            }
        } else if !b.paliers.is_empty() {
            b.prix = None;
            b.remise = None;
            b.paliers.sort_by_key(|p| p.quantite_min);
        }
    }
    for f in &mut a.fournisseurs {
        f.reference = texte(f.reference.take());
        f.date_prix = texte(f.date_prix.take());
    }
    // Au plus un fournisseur principal : le premier coché.
    let premier = a.fournisseurs.iter().position(|f| f.principal);
    for (i, f) in a.fournisseurs.iter_mut().enumerate() {
        f.principal = Some(i) == premier;
    }
    for p in &mut a.prix_particuliers {
        p.debut = texte(p.debut.take());
        p.fin = texte(p.fin.take());
        p.libelle = texte(p.libelle.take());
    }
    // Données d'article (C4a) : les lignes restent à leur place (les erreurs désignent la
    // ligne du formulaire) ; une ligne vide est ignorée à l'écriture.
    for p in &mut a.proprietes {
        p.valeur = texte(p.valeur.take());
    }
    for r in &mut a.references {
        r.reference = texte(r.reference.take());
    }
    for e in &mut a.eco_contributions {
        e.filiere = texte(e.filiere.take());
        e.expression_montant = texte(e.expression_montant.take());
    }
    a
}

/// Ligne d'éco-contribution laissée vide (ni filière, ni source).
pub fn eco_vide(e: &SaisieEcoArticle) -> bool {
    e.filiere.is_none() && e.eco_contribution_id.is_none() && e.montant.is_none() && e.expression_montant.is_none()
}

fn valider(a: &SaisieArticle) -> Resultat<()> {
    if a.designation.is_none() {
        return erreur("designation", tr!("La désignation est obligatoire."));
    }
    if a.unite_id.is_none() {
        return erreur("uniteId", tr!("Choisissez une unité."));
    }
    // TVA et coefficient vides : ceux de la famille (contrôlé avec la base). Prix fixe
    // vide : « Prix sur demande ».
    if a.coefficient.is_some_and(|c| c <= 0) {
        return erreur("coefficient", tr!("Indiquez un coefficient positif (ex. 1,35)."));
    }
    if a.prix_vente.is_some_and(|p| p < 0) {
        return erreur("prixVente", tr!("Le prix de vente ne peut pas être négatif."));
    }
    if a.nature != Nature::Ouvrage {
        if a.prix_achat.is_some_and(|p| p < 0) {
            return erreur("prixAchat", tr!("Le prix d'achat ne peut pas être négatif."));
        }
        if !a.composants.is_empty() {
            return erreur("composants", tr!("Seul un ouvrage a une composition."));
        }
    }
    if a.perte_defaut.is_some_and(|p| !pourcentage_valide(p)) {
        return erreur("perteDefaut", tr!("La perte va de 0 à 100 %."));
    }
    for (champ, v) in [("longueur", a.longueur), ("largeur", a.largeur), ("epaisseur", a.epaisseur)] {
        if v.is_some_and(|v| v <= 0) {
            return erreur(champ, tr!("Dimension en millimètres, supérieure à zéro."));
        }
    }

    let mut vus = HashSet::new();
    for (i, c) in a.composants.iter().enumerate() {
        let Some(id) = c.article_id else {
            return erreur(format!("composants.{i}.articleId"), tr!("Choisissez un article."));
        };
        if !vus.insert(id) {
            return erreur(format!("composants.{i}.articleId"), tr!("Cet article figure déjà dans la composition."));
        }
        if c.quantite.is_none_or(|q| q <= 0) {
            return erreur(format!("composants.{i}.quantite"), tr!("Quantité supérieure à zéro."));
        }
        if !pourcentage_valide(c.perte) {
            return erreur(format!("composants.{i}.perte"), tr!("La perte va de 0 à 100 %."));
        }
    }

    let mut vus = HashSet::new();
    for (i, f) in a.fournisseurs.iter().enumerate() {
        let Some(id) = f.fournisseur_id else {
            return erreur(format!("fournisseurs.{i}.fournisseurId"), tr!("Choisissez un fournisseur."));
        };
        if !vus.insert(id) {
            return erreur(format!("fournisseurs.{i}.fournisseurId"), tr!("Ce fournisseur figure déjà dans la liste."));
        }
        if f.prix_achat.is_none_or(|p| p < 0) {
            return erreur(format!("fournisseurs.{i}.prixAchat"), tr!("Indiquez le prix d'achat."));
        }
        if !pourcentage_valide(f.remise) {
            return erreur(format!("fournisseurs.{i}.remise"), tr!("La remise va de 0 à 100 %."));
        }
        if f.conditionnement.is_some_and(|c| c <= 0) {
            return erreur(format!("fournisseurs.{i}.conditionnement"), tr!("Conditionnement supérieur à zéro."));
        }
        if f.delai_jours.is_some_and(|d| d < 0) {
            return erreur(format!("fournisseurs.{i}.delaiJours"), tr!("Délai en jours, positif."));
        }
        if f.date_prix.as_deref().is_some_and(|d| !date_valide(d)) {
            return erreur(format!("fournisseurs.{i}.datePrix"), tr!("Date invalide."));
        }
    }

    let mut vus = HashSet::new();
    for (i, p) in a.prix_particuliers.iter().enumerate() {
        match (p.prix, p.remise) {
            (None, None) => return erreur(format!("prixParticuliers.{i}.valeur"), tr!("Indiquez un prix ou une remise.")),
            (Some(_), Some(_)) => return erreur(format!("prixParticuliers.{i}.valeur"), tr!("Un prix ou une remise, pas les deux.")),
            (Some(prix), None) if prix < 0 => return erreur(format!("prixParticuliers.{i}.valeur"), tr!("Prix négatif.")),
            (None, Some(r)) if !(1..=10_000).contains(&r) => {
                return erreur(format!("prixParticuliers.{i}.valeur"), tr!("La remise va de 0,01 à 100 %."))
            }
            _ => {}
        }
        if p.quantite_min < 0 {
            return erreur(format!("prixParticuliers.{i}.quantiteMin"), tr!("Quantité minimale positive."));
        }
        for (champ, d) in [("debut", &p.debut), ("fin", &p.fin)] {
            if d.as_deref().is_some_and(|d| !date_valide(d)) {
                return erreur(format!("prixParticuliers.{i}.{champ}"), tr!("Date invalide."));
            }
        }
        if let (Some(debut), Some(fin)) = (&p.debut, &p.fin) {
            if fin < debut {
                return erreur(format!("prixParticuliers.{i}.fin"), tr!("La fin précède le début."));
            }
        }
        if p.tarif_id.is_none() {
            return erreur(
                format!("prixParticuliers.{i}.tarifId"),
                tr!("Choisissez la liste de prix (un prix pour tous les clients se saisit dans les barèmes)."),
            );
        }
        if !vus.insert((p.tarif_id, p.quantite_min, p.debut.clone(), p.fin.clone())) {
            return erreur(format!("prixParticuliers.{i}"), tr!("Ce prix fait double emploi avec une autre ligne."));
        }
    }

    let mut vues = HashSet::new();
    for (i, p) in a.proprietes.iter().enumerate() {
        match p.propriete_id {
            None if p.valeur.is_some() || p.valeur_id.is_some() => {
                return erreur(format!("proprietes.{i}.proprieteId"), tr!("Choisissez la propriété."))
            }
            Some(id) if !vues.insert(id) => return erreur(format!("proprietes.{i}.proprieteId"), tr!("Cette propriété figure déjà.")),
            _ => {}
        }
    }
    let mut vues = HashSet::new();
    for (i, r) in a.references.iter().enumerate() {
        let Some(reference) = &r.reference else { continue };
        if !vues.insert((r.type_reference, reference.to_lowercase())) {
            return erreur(format!("references.{i}.reference"), tr!("Cette référence figure déjà."));
        }
    }
    for (i, s) in a.associations.iter().enumerate() {
        if s.article_id.is_some() && s.quantite.is_some_and(|q| q <= 0) {
            return erreur(format!("associations.{i}.quantite"), tr!("Quantité supérieure à zéro."));
        }
    }
    let mut vues = HashSet::new();
    for (i, e) in a.eco_contributions.iter().enumerate() {
        if eco_vide(e) {
            continue;
        }
        let c = |x: &str| format!("ecoContributions.{i}.{x}");
        let Some(filiere) = e.filiere.as_deref().filter(|f| FILIERES.contains(f)) else {
            return erreur(c("filiere"), tr!("Choisissez la filière."));
        };
        if !vues.insert(filiere.to_string()) {
            return erreur(c("filiere"), tr!("Cette filière figure déjà : une ligne par filière."));
        }
        let sources = [e.eco_contribution_id.is_some(), e.montant.is_some(), e.expression_montant.is_some()];
        match sources.iter().filter(|s| **s).count() {
            0 => return erreur(c("source"), tr!("Choisissez une ligne du barème, ou indiquez un montant ou une formule.")),
            1 => {}
            _ => return erreur(c("source"), tr!("Une ligne du barème, un montant ou une formule : une seule source.")),
        }
        if e.montant.is_some_and(|m| m < 0) {
            return erreur(c("montant"), tr!("Le montant ne peut pas être négatif."));
        }
    }

    let mut ids = HashSet::new();
    for (i, b) in a.baremes.iter().enumerate() {
        if b.id.is_some_and(|id| !ids.insert(id)) {
            return erreur(format!("baremes.{i}"), tr!("Ce barème figure deux fois."));
        }
        verifier_bareme(i, b, a.nature)?;
    }
    Ok(())
}

/// Un barème (fiche article, ou fichier de modèle importé : sixième audit, il n'était pas
/// contrôlé) ; ses erreurs visent `baremes.<i>.…`.
pub fn verifier_bareme(i: usize, b: &crate::catalogue::model::SaisieBareme, nature: Nature) -> Resultat<()> {
    let champ = |c: &str| format!("baremes.{i}.{c}");
    let a_nature = nature;
    if b.sorte == SorteBareme::Achat && a_nature == Nature::Ouvrage {
        return erreur(champ("sorte"), tr!("Un ouvrage n'a pas de barème d'achat : son coût est la somme de ses composants."));
    }
    if !b.lignes.is_empty() {
        for (j, l) in b.lignes.iter().enumerate() {
            let c = |x: &str| format!("baremes.{i}.lignes.{j}.{x}");
            match (l.prix, l.remise, &l.formule) {
                (None, None, None) => return erreur(c("prix"), tr!("Indiquez un prix, une remise ou une formule.")),
                (_, Some(_), _) if l.prix.is_some() || l.formule.is_some() => {
                    return erreur(c("remise"), tr!("Une remise seule, sans prix ni formule."))
                }
                (Some(p), _, _) if p < 0 => return erreur(c("prix"), tr!("Prix négatif.")),
                (None, Some(r), None) if !(1..=10_000).contains(&r) => return erreur(c("remise"), tr!("La remise va de 0,01 à 100 %.")),
                _ => {}
            }
            for (k, cond) in l.conditions.iter().enumerate() {
                let cc = |x: &str| format!("baremes.{i}.lignes.{j}.conditions.{k}.{x}");
                if cond.operande.is_empty() {
                    return erreur(cc("operande"), tr!("Indiquez ce qui est comparé (ex. quantite, client.tarif)."));
                }
                if !OPERATEURS.contains(&cond.operateur.as_str()) {
                    return erreur(cc("operateur"), tr!("Opérateur inconnu."));
                }
                if cond.valeur.is_empty() {
                    return erreur(cc("valeur"), tr!("Indiquez la valeur."));
                }
                if cond.operateur == "entre" && cond.valeur_max.is_none() {
                    return erreur(cc("valeurMax"), tr!("Indiquez la valeur maximale."));
                }
                if cond.operateur == "dans" && serde_json::from_str::<Vec<serde_json::Value>>(&cond.valeur).is_err() {
                    return erreur(cc("valeur"), tr!("Indiquez une liste de valeurs (ex. ob; fixe)."));
                }
            }
        }
    } else if b.paliers.is_empty() {
        prix_ou_remise(b.prix, b.remise, &champ("prix"), &champ("remise"))?;
    } else {
        let mut seuils = HashSet::new();
        for (j, palier) in b.paliers.iter().enumerate() {
            let c = |x: &str| format!("baremes.{i}.paliers.{j}.{x}");
            prix_ou_remise(palier.prix, palier.remise, &c("prix"), &c("remise"))?;
            if palier.quantite_min < 0 {
                return erreur(c("quantiteMin"), tr!("Quantité positive."));
            }
            if !seuils.insert(palier.quantite_min) {
                return erreur(c("quantiteMin"), tr!("Ce palier figure déjà."));
            }
        }
    }
    if b.prix_pour.is_some_and(|p| p <= 0) {
        return erreur(champ("prixPour"), tr!("Quantité supérieure à zéro (ex. 100 pour un prix au cent)."));
    }
    if b.prix_min.is_some_and(|p| p < 0) {
        return erreur(champ("prixMin"), tr!("Prix minimal positif."));
    }
    for (c, d) in [("debut", &b.debut), ("fin", &b.fin)] {
        if d.as_deref().is_some_and(|d| !date_valide(d)) {
            return erreur(champ(c), tr!("Date invalide."));
        }
    }
    if let (Some(debut), Some(fin)) = (&b.debut, &b.fin) {
        if fin < debut {
            return erreur(champ("fin"), tr!("La fin précède le début."));
        }
    }
    // Bornes : au-delà, les calculs de prix déborderaient (sixième audit).
    let trop = |p: Option<i64>| p.is_some_and(|p| p > PRIX_MAX);
    if trop(b.prix) || trop(b.prix_min) || b.paliers.iter().any(|p| trop(p.prix)) || b.lignes.iter().any(|l| trop(l.prix)) {
        return erreur(champ("prix"), tr!("Un prix de moins de dix milliards d'euros."));
    }
    if b.prix_pour.is_some_and(|p| p > 1_000_000_000) {
        return erreur(champ("prixPour"), tr!("Un million d'unités au plus."));
    }
    Ok(())
}

/// Prix d'un barème au plus (1/10 000 € : dix milliards d'euros).
const PRIX_MAX: i64 = 100_000_000_000_000;

/// Opérateurs des conditions de grille.
pub const OPERATEURS: [&str; 8] = ["egal", "different", "sup", "sup_egal", "inf", "inf_egal", "entre", "dans"];

/// Un barème ou un palier : un prix (positif) ou une remise (0,01 à 100 %), pas les deux.
fn prix_ou_remise(prix: Option<i64>, remise: Option<i64>, champ_prix: &str, champ_remise: &str) -> Resultat<()> {
    match (prix, remise) {
        (None, None) => erreur(champ_prix, tr!("Indiquez un prix ou une remise.")),
        (Some(_), Some(_)) => erreur(champ_prix, tr!("Un prix ou une remise, pas les deux.")),
        (Some(p), None) if p < 0 => erreur(champ_prix, tr!("Prix négatif.")),
        (None, Some(r)) if !(1..=10_000).contains(&r) => erreur(champ_remise, tr!("La remise va de 0,01 à 100 %.")),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalogue::model::{SaisieComposant, SaisieFournisseurArticle, SaisiePrixParticulier};

    fn article() -> SaisieArticle {
        SaisieArticle {
            designation: Some("Vis inox".into()),
            unite_id: Some(1),
            taux_tva_id: Some(1),
            prix_achat: Some(1000),
            prix_vente: Some(2000),
            ..Default::default()
        }
    }

    fn champ(r: Resultat<SaisieArticle>) -> String {
        match r {
            Err(AppError::Validation { champ, .. }) => champ,
            autre => panic!("erreur attendue, obtenu {autre:?}"),
        }
    }

    #[test]
    fn regles_de_prix_et_de_nature() {
        assert_eq!(champ(preparer(SaisieArticle { designation: Some(" ".into()), ..article() })), "designation");
        // Prix fixe vide : « Prix sur demande » ; coefficient vide : celui de la famille.
        assert!(preparer(SaisieArticle { prix_vente: None, ..article() }).is_ok());
        assert!(preparer(SaisieArticle { mode_prix: Some(ModePrix::Coefficient), coefficient: None, ..article() }).is_ok());
        assert_eq!(
            champ(preparer(SaisieArticle { mode_prix: Some(ModePrix::Coefficient), coefficient: Some(0), ..article() })),
            "coefficient"
        );
        // Un article simple n'a pas de composition ; le mode « composants » revient au prix fixe.
        let composant = SaisieComposant { article_id: Some(2), quantite: Some(1000), perte: 0 };
        assert_eq!(champ(preparer(SaisieArticle { composants: vec![composant.clone()], ..article() })), "composants");
        let a = preparer(SaisieArticle { mode_prix: Some(ModePrix::Composants), ..article() }).unwrap();
        assert_eq!(a.mode_prix, Some(ModePrix::Fixe));
        // Un ouvrage n'a ni prix d'achat ni fournisseur.
        let ouvrage = preparer(SaisieArticle {
            nature: Nature::Ouvrage,
            mode_prix: Some(ModePrix::Composants),
            composants: vec![composant.clone(), SaisieComposant { article_id: Some(3), ..composant.clone() }],
            fournisseurs: vec![SaisieFournisseurArticle { fournisseur_id: Some(1), prix_achat: Some(5), ..Default::default() }],
            ..article()
        })
        .unwrap();
        assert!(ouvrage.prix_achat.is_none() && ouvrage.fournisseurs.is_empty() && ouvrage.prix_vente.is_none());
        let double = SaisieArticle { nature: Nature::Ouvrage, composants: vec![composant.clone(), composant], ..article() };
        assert_eq!(champ(preparer(double)), "composants.1.articleId");
    }

    #[test]
    fn fournisseurs_et_prix_particuliers() {
        let f = |id, principal| SaisieFournisseurArticle { fournisseur_id: Some(id), prix_achat: Some(100), principal, ..Default::default() };
        let a = preparer(SaisieArticle { fournisseurs: vec![f(1, false), f(2, true), f(3, true)], ..article() }).unwrap();
        assert_eq!(a.fournisseurs.iter().map(|f| f.principal).collect::<Vec<_>>(), [false, true, false]);
        assert_eq!(champ(preparer(SaisieArticle { fournisseurs: vec![f(1, true), f(1, false)], ..article() })), "fournisseurs.1.fournisseurId");

        let p = |tarif, qte, prix: Option<i64>, remise: Option<i64>| SaisiePrixParticulier {
            tarif_id: tarif,
            quantite_min: qte,
            prix,
            remise,
            ..Default::default()
        };
        assert_eq!(champ(preparer(SaisieArticle { prix_particuliers: vec![p(Some(1), 0, None, None)], ..article() })), "prixParticuliers.0.valeur");
        // Une ligne de prix particulier appartient à une liste de prix.
        assert_eq!(
            champ(preparer(SaisieArticle { prix_particuliers: vec![p(None, 0, Some(10), None)], ..article() })),
            "prixParticuliers.0.tarifId"
        );
        let promo = SaisiePrixParticulier { debut: Some("2026-12-31".into()), fin: Some("2026-12-01".into()), ..p(Some(1), 0, None, Some(500)) };
        assert_eq!(champ(preparer(SaisieArticle { prix_particuliers: vec![promo], ..article() })), "prixParticuliers.0.fin");
        let doublon = vec![p(Some(1), 0, Some(10), None), p(Some(1), 0, None, Some(500))];
        assert_eq!(champ(preparer(SaisieArticle { prix_particuliers: doublon, ..article() })), "prixParticuliers.1");
    }

    #[test]
    fn baremes() {
        use crate::catalogue::model::{SaisieBareme, SaisiePalier};
        let b = |prix: Option<i64>, remise: Option<i64>| SaisieBareme { prix, remise, ..Default::default() };
        let a = preparer(SaisieArticle { baremes: vec![b(Some(10), None)], ..article() }).unwrap();
        assert_eq!(a.baremes[0].nom.as_deref(), Some("Prix pour tous"), "nom par défaut");
        assert_eq!(champ(preparer(SaisieArticle { baremes: vec![b(None, None)], ..article() })), "baremes.0.prix");
        assert_eq!(champ(preparer(SaisieArticle { baremes: vec![b(Some(1), Some(500))], ..article() })), "baremes.0.prix");
        assert_eq!(champ(preparer(SaisieArticle { baremes: vec![b(None, Some(0))], ..article() })), "baremes.0.remise");
        let dates = SaisieBareme { debut: Some("2026-06-30".into()), fin: Some("2026-06-01".into()), ..b(Some(1), None) };
        assert_eq!(champ(preparer(SaisieArticle { baremes: vec![dates], ..article() })), "baremes.0.fin");
        // Paliers : prix et remise du barème ignorés, seuils triés et uniques.
        let palier = |q, prix| SaisiePalier { quantite_min: q, prix: Some(prix), remise: None };
        let grille = SaisieBareme { paliers: vec![palier(20_000, 8), palier(5_000, 9)], ..b(Some(10), None) };
        let a = preparer(SaisieArticle { baremes: vec![grille], ..article() }).unwrap();
        assert_eq!((a.baremes[0].prix, a.baremes[0].paliers[0].quantite_min), (None, 5_000));
        let doublon = SaisieBareme { paliers: vec![palier(5_000, 8), palier(5_000, 9)], ..b(None, None) };
        assert_eq!(champ(preparer(SaisieArticle { baremes: vec![doublon], ..article() })), "baremes.0.paliers.1.quantiteMin");
        // Un ouvrage n'a pas de barème d'achat.
        let achat = SaisieBareme { sorte: SorteBareme::Achat, ..b(Some(1), None) };
        let ouvrage = SaisieArticle { nature: Nature::Ouvrage, baremes: vec![achat], ..article() };
        assert_eq!(champ(preparer(ouvrage)), "baremes.0.sorte");
    }
}
