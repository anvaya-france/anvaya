//! TVA et prix des lignes d'un document de vente.
//!
//! Taux de TVA d'une nouvelle ligne :
//! 1. franchise en base de TVA : aucune TVA ;
//! 2. taux imposé par la catégorie comptable du client (autoliquidation, export) ;
//! 3. taux par défaut du client (ex. 10 % pour des travaux de rénovation chez un particulier) ;
//! 4. taux de l'article ;
//! 5. taux par défaut de l'entreprise.
//! Le prix est le meilleur prix du catalogue pour ce client (catalogue::prix, docs/prix.md).
//! Un article configurable passe par le configurateur (étape C7a) : la ligne prend le texte, la
//! description, le prix et la copie de la configuration ; ses articles ajoutés (pose…) et son
//! éco-contribution deviennent des sous-lignes.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension};

use super::model::{ContexteLignes, DemandeLigne, LignePreparee, SaisieLigne};
use super::rattachement::{designation_offerte, Rattachement};
use crate::catalogue::evaluation::{Catalogue, EcoDetail};
use crate::catalogue::model::TypeAssociation;
use crate::catalogue::prix::{self as prix_catalogue, ContextePrix, OriginePrix};
use crate::catalogue::regles;
use crate::commun::calcul::diviser_arrondi;
use crate::clients::model::ClientDetail;
use crate::clients::repo as clients;
use crate::commun::calcul::TypeLigne;
use crate::configurateur::etat::SaisieConfiguration;
use crate::configurateur::DemandeConfiguration;
use crate::error::{AppError, Resultat};
use crate::i18n::Langue;
use crate::tr;

/// Taux de TVA connus : id → (pourcentage, libellé, mention, actif).
#[derive(Debug, Clone)]
pub struct InfoTaux {
    pub taux: i64,
    pub libelle: String,
    pub mention: Option<String>,
    pub actif: bool,
}

pub fn taux_connus(conn: &Connection) -> Resultat<HashMap<i64, InfoTaux>> {
    let mut stmt = conn.prepare("SELECT id, taux, libelle, mention, actif FROM taux_tva")?;
    let liste = stmt
        .query_map([], |r| {
            Ok((r.get(0)?, InfoTaux { taux: r.get(1)?, libelle: r.get(2)?, mention: r.get(3)?, actif: r.get(4)? }))
        })?
        .collect::<rusqlite::Result<HashMap<_, _>>>()?;
    Ok(liste)
}

pub fn franchise(conn: &Connection) -> Resultat<bool> {
    Ok(conn.query_row("SELECT regime_tva = 'franchise' FROM societe WHERE id = 1", [], |r| r.get(0))?)
}

/// Taux imposé par une catégorie comptable (ex. autoliquidation).
pub fn taux_impose(conn: &Connection, categorie_id: Option<i64>) -> Resultat<Option<i64>> {
    let Some(id) = categorie_id else { return Ok(None) };
    Ok(conn
        .query_row("SELECT taux_tva_vente_id FROM categories_comptables WHERE id = ?1", [id], |r| r.get(0))
        .optional()?
        .flatten())
}

#[derive(Debug, Clone, Copy, Default)]
pub struct RegleTva {
    pub franchise: bool,
    pub impose: Option<i64>,
    pub client: Option<i64>,
    pub defaut: Option<i64>,
}

impl RegleTva {
    pub fn charger(conn: &Connection, client: Option<&ClientDetail>) -> Resultat<Self> {
        let defaut = conn.query_row("SELECT id FROM taux_tva WHERE par_defaut = 1", [], |r| r.get(0)).optional()?;
        Ok(Self {
            franchise: franchise(conn)?,
            impose: taux_impose(conn, client.and_then(|c| c.categorie_comptable_id))?,
            client: client.and_then(|c| c.taux_tva_id),
            defaut,
        })
    }

    /// Taux d'une ligne d'article (ou d'une ligne libre si `taux_article` est vide).
    pub fn pour_ligne(&self, taux_article: Option<i64>) -> Option<i64> {
        if self.franchise {
            return None;
        }
        self.impose.or(self.client).or(taux_article).or(self.defaut)
    }
}

/// Lignes prêtes à insérer pour des articles : désignation, unité, coût, meilleur prix, TVA,
/// et leurs sous-lignes (étape C4b) : unités offertes, éco-contribution, articles obligatoires.
pub fn preparer_lignes(conn: &Connection, contexte: &ContexteLignes, demandes: &[DemandeLigne]) -> Resultat<Vec<LignePreparee>> {
    preparer_lignes_chacune(conn, contexte, demandes)?.into_iter().collect()
}

/// Comme `preparer_lignes`, chaque ligne avec son propre résultat (une liste de codes collée :
/// une ligne refusée n'empêche pas les autres) ; le catalogue et les règles sont lus une fois.
pub fn preparer_lignes_chacune(conn: &Connection, contexte: &ContexteLignes, demandes: &[DemandeLigne]) -> Resultat<Vec<Resultat<LignePreparee>>> {
    let client = match contexte.client_id {
        Some(id) => Some(clients::lire(conn, id)?),
        None => None,
    };
    let contexte_prix = ContextePrix { client_id: contexte.client_id, tarif_id: contexte.tarif_id, date: contexte.date.clone() };
    let date = prix_catalogue::date_de(conn, &contexte_prix)?;
    // Coût et prix à la date du document (barèmes), réglages hérités des familles, règles ;
    // articles des catalogues fournisseurs demandés (étape C5b).
    let mut catalogue = Catalogue::charger_au(conn, &date)?;
    catalogue.ajouter_fournisseurs(conn, &demandes.iter().map(|d| d.article_id).collect::<Vec<_>>())?;
    // Langue des textes écrits dans les lignes : celle du document (un brouillon dont on a changé
    // la langue), sinon celle du client, que le document reprend à sa création (sans client, le
    // français).
    let langue = contexte.langue.unwrap_or_else(|| client.as_ref().map(|c| c.langue).unwrap_or_default());
    let preparation = Preparation {
        conn,
        langue,
        regle: RegleTva::charger(conn, client.as_ref())?,
        taux: taux_connus(conn)?,
        catalogue,
        regles: regles::lister(conn, true)?,
        contexte_prix,
        date,
    };
    Ok(demandes
        .iter()
        .map(|d| {
            let quantite = d.quantite.unwrap_or(1000);
            match &d.configuration {
                Some(saisie) => preparation.configuree(d.article_id, quantite, saisie),
                None => preparation.ligne(d.article_id, quantite, true),
            }
        })
        .collect())
}

/// Code, désignation, description, unité, nature, taux de TVA propre et famille d'un article.
type InfosArticle = (String, String, Option<String>, String, String, Option<i64>, Option<i64>);

struct Preparation<'a> {
    conn: &'a Connection,
    /// Langue du document : désignations des sous-lignes créées.
    langue: Langue,
    regle: RegleTva,
    taux: HashMap<i64, InfoTaux>,
    catalogue: Catalogue,
    regles: Vec<regles::RegleDePrix>,
    contexte_prix: ContextePrix,
    date: String,
}

impl Preparation<'_> {
    fn taux(&self, id: Option<i64>) -> i64 {
        id.and_then(|id| self.taux.get(&id)).map_or(0, |t| t.taux)
    }

    fn infos(&self, article_id: i64) -> Resultat<InfosArticle> {
        self.conn
            .query_row(
                "SELECT a.code, a.designation, a.description, u.code, a.nature, a.taux_tva_id, a.famille_id
                   FROM articles a JOIN unites u ON u.id = a.unite_id WHERE a.id = ?1",
                [article_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
            )
            .optional()?
            .ok_or_else(|| AppError::validation("articleId", tr!("Cet article n'existe pas.")))
    }

    fn configurable(&self, article_id: i64) -> Resultat<bool> {
        Ok(self.conn.query_row("SELECT modele_configuration_id IS NOT NULL FROM articles WHERE id = ?1", [article_id], |r| r.get(0))?)
    }

    /// Sous-ligne prête (prix de base, sans suggestion) : sa TVA est celle de sa saisie.
    fn sous_ligne(&self, ligne: SaisieLigne, libelle: &str) -> LignePreparee {
        LignePreparee {
            taux_tva: self.taux(ligne.taux_tva_id),
            ligne,
            origine_prix: OriginePrix::Base,
            libelle_prix: libelle.into(),
            sur_demande: false,
            sous_lignes: Vec::new(),
            suggestions: Vec::new(),
            avertissements: Vec::new(),
        }
    }

    /// Éco-contribution : une sous-ligne par filière, sur les unités payées et offertes, jamais
    /// remisée, même TVA que sa ligne.
    fn eco(&self, detail: Vec<EcoDetail>, unite: &str, quantite: i64, taux_tva_id: Option<i64>) -> Vec<LignePreparee> {
        detail
            .into_iter()
            .map(|e| {
                let langue = self.langue;
                let designation = match e.filiere.as_str() {
                    "ameublement" => tr!(langue; "dont éco-contribution ameublement"),
                    "pmcb" => tr!(langue; "dont éco-contribution PMCB"),
                    "deee" => tr!(langue; "dont éco-contribution DEEE"),
                    "composants" => tr!(langue; "dont éco-contribution (composants)"),
                    _ => tr!(langue; "dont éco-contribution"),
                };
                self.sous_ligne(
                    SaisieLigne {
                        type_ligne: TypeLigne::Libre,
                        code: e.code,
                        designation,
                        description: e.libelle,
                        unite: Some(unite.to_string()),
                        quantite,
                        prix_unitaire: e.montant,
                        taux_tva_id,
                        cout_unitaire: Some(e.montant),
                        rattachement: Some(Rattachement::EcoContribution),
                        ..Default::default()
                    },
                    &tr!("Éco-contribution"),
                )
            })
            .collect()
    }

    /// Articles liés : les obligatoires sont ajoutés (quantité × celle du lien) ; les autres,
    /// proposés.
    fn liees(&self, article_id: i64, quantite: i64, sous_lignes: &mut Vec<LignePreparee>, suggestions: &mut Vec<crate::catalogue::model::AssociationArticle>, avertissements: &mut Vec<String>) -> Resultat<()> {
        for a in crate::catalogue::repo::associations_de(self.conn, article_id)? {
            if a.type_association != TypeAssociation::Obligatoire {
                if a.statut.refus().is_none() {
                    suggestions.push(a);
                }
                continue;
            }
            if a.statut.refus().is_some() {
                avertissements.push(match a.statut {
                    crate::catalogue::Statut::Brouillon => tr!(
                        "L'article obligatoire « {designation} » est en brouillon : il n'est pas ajouté.",
                        designation = a.designation
                    ),
                    _ => tr!("L'article obligatoire « {designation} » est archivé : il n'est pas ajouté.", designation = a.designation),
                });
                continue;
            }
            let q = diviser_arrondi(quantite as i128 * a.quantite as i128, 1000) as i64;
            let mut lie = self.ligne(a.article_id, q, false)?;
            lie.ligne.rattachement = Some(Rattachement::Obligatoire);
            sous_lignes.push(lie);
        }
        Ok(())
    }

    /// Ligne d'un article ; `premier_niveau` : avec unités offertes, articles obligatoires et
    /// suggestions (un article obligatoire n'a que son éco-contribution).
    fn ligne(&self, article_id: i64, quantite: i64, premier_niveau: bool) -> Resultat<LignePreparee> {
        let (code, designation, description, unite, nature, taux_propre, famille) = self.infos(article_id)?;
        // Un article configurable passe par l'assistant (étape C7a) : la demande porte ses réponses.
        if self.configurable(article_id)? {
            return Err(AppError::validation("articleId", tr!("« {designation} » se configure : utilisez « Configurer » sur sa ligne.", designation = designation)));
        }
        // Article importé : taux de sa famille liée, sinon du fichier (étape C5b).
        let taux_article = self.catalogue.taux_tva_article(article_id, taux_propre, famille);
        let cout = self.catalogue.evaluer(article_id)?.cout;
        let detail =
            prix_catalogue::detailler_avec(self.conn, &self.catalogue, &self.regles, article_id, &self.contexte_prix, quantite, &self.date)?;
        let prix = detail.propose;
        let taux_tva_id = self.regle.pour_ligne(taux_article);
        let mut sous_lignes = Vec::new();
        let mut suggestions = Vec::new();
        let mut avertissements = Vec::new();

        // Unités offertes : même article, 0 €, au coût de l'article (le cadeau baisse la marge).
        let offertes = if premier_niveau { detail.quantite_offerte } else { 0 };
        if offertes > 0 {
            sous_lignes.push(self.sous_ligne(
                SaisieLigne {
                    type_ligne: TypeLigne::Article,
                    article_id: Some(article_id),
                    code: Some(code.clone()),
                    designation: designation_offerte(self.langue, offertes),
                    unite: Some(unite.clone()),
                    nature: Some(nature.clone()),
                    quantite: offertes,
                    taux_tva_id,
                    cout_unitaire: Some(cout),
                    rattachement: Some(Rattachement::QuantiteOfferte),
                    ..Default::default()
                },
                &tr!("Unités offertes"),
            ));
        }
        sous_lignes.extend(self.eco(self.catalogue.eco_detail(article_id)?, &unite, quantite + offertes, taux_tva_id));
        if premier_niveau {
            self.liees(article_id, quantite, &mut sous_lignes, &mut suggestions, &mut avertissements)?;
        }
        Ok(LignePreparee {
            taux_tva: self.taux(taux_tva_id),
            ligne: SaisieLigne {
                id: None,
                type_ligne: TypeLigne::Article,
                article_id: Some(article_id),
                code: Some(code),
                designation,
                description,
                unite: Some(unite),
                nature: Some(nature),
                quantite,
                prix_unitaire: prix.prix_unitaire,
                remise: prix.remise,
                taux_tva_id,
                cout_unitaire: Some(cout),
                ..Default::default()
            },
            origine_prix: prix.origine,
            libelle_prix: prix.libelle,
            sur_demande: prix.sur_demande,
            sous_lignes,
            suggestions,
            avertissements,
        })
    }

    /// Ligne d'un produit configuré (étape C7a) : la configuration est évaluée avec le contexte
    /// du document ; elle doit être complète. La ligne prend le texte, la description, le prix
    /// proposé au client, le coût et la copie de la configuration ; sous-lignes : unités
    /// offertes, éco-contribution par filière, articles ajoutés par les règles (pose…), articles
    /// liés obligatoires.
    fn configuree(&self, article_id: i64, quantite: i64, saisie: &SaisieConfiguration) -> Resultat<LignePreparee> {
        let (code, designation, _, unite, nature, taux_propre, famille) = self.infos(article_id)?;
        if !self.configurable(article_id)? {
            return Err(AppError::validation("articleId", tr!("« {designation} » ne se configure plus : son modèle lui a été retiré.", designation = designation)));
        }
        let etat = crate::configurateur::evaluer(
            self.conn,
            &DemandeConfiguration {
                article_id,
                saisie: saisie.clone(),
                quantite: Some(quantite),
                client_id: self.contexte_prix.client_id,
                tarif_id: self.contexte_prix.tarif_id,
                date: Some(self.date.clone()),
                // Le oui / non de la désignation dans la langue du document.
                langue: Some(self.langue),
                // La version publiée en vigueur à la date du document (étape U2).
                ..Default::default()
            },
        )?;
        if !etat.complet {
            let raison = etat.blocages.first().cloned().or_else(|| etat.erreurs.first().map(|e| format!("{} : {}", e.chemin, e.message))).unwrap_or_default();
            return Err(AppError::validation("configuration", tr!("« {designation} » : configuration incomplète ({raison}).", designation = designation, raison = raison)));
        }
        let taux_tva_id = self.regle.pour_ligne(self.catalogue.taux_tva_article(article_id, taux_propre, famille));
        let cout = etat.prix.cout_unitaire;
        let propose = etat.propose.as_ref().map(|d| &d.propose);
        let offertes = etat.propose.as_ref().map_or(0, |d| d.quantite_offerte);
        let mut sous_lignes = Vec::new();
        let mut suggestions = Vec::new();
        // Avertissements du moteur (règles, formules, articles ajoutés « sur demande ») : ils
        // suivent la ligne jusqu'au devis (audit : on ne les voyait que dans l'assistant).
        let mut avertissements: Vec<String> = Vec::new();
        // Les réponses retirées parce qu'elles ne sont plus possibles aussi (audit).
        for a in etat.avertissements.iter().chain(&etat.anomalies).chain(&etat.notices) {
            let a = format!("{code} : {a}");
            if !avertissements.contains(&a) {
                avertissements.push(a);
            }
        }
        if offertes > 0 {
            sous_lignes.push(self.sous_ligne(
                SaisieLigne {
                    type_ligne: TypeLigne::Article,
                    article_id: Some(article_id),
                    code: Some(code.clone()),
                    designation: designation_offerte(self.langue, offertes),
                    unite: Some(unite.clone()),
                    nature: Some(nature.clone()),
                    quantite: offertes,
                    taux_tva_id,
                    cout_unitaire: Some(cout),
                    rattachement: Some(Rattachement::QuantiteOfferte),
                    // Pas de copie : les unités offertes sont celles de la ligne, dont la
                    // configuration fait foi (audit : une copie ici restait l'ancienne).
                    configuration: None,
                    ..Default::default()
                },
                &tr!("Unités offertes"),
            ));
        }
        sous_lignes.extend(self.eco(etat.prix.eco.clone(), &unite, quantite + offertes, taux_tva_id));
        // Articles ajoutés par les règles (pose…) : au prix du client, quantité × celle de la ligne.
        for a in &etat.prix.ajouts {
            // La quantité exacte par produit × celle de la ligne, arrondie une fois.
            let q = a
                .quantite_exacte
                .checked_mul(rust_decimal::Decimal::new(quantite, 3))
                .and_then(crate::expression::unites::vers_quantite)
                .unwrap_or_else(|| diviser_arrondi(quantite as i128 * a.quantite as i128, 1000) as i64);
            if q <= 0 {
                continue;
            }
            let mut ajout = self.ligne(a.article_id, q, false)?;
            ajout.ligne.rattachement = Some(Rattachement::AjoutConfiguration);
            sous_lignes.push(ajout);
        }
        self.liees(article_id, quantite, &mut sous_lignes, &mut suggestions, &mut avertissements)?;
        // Le prix proposé pour la ligne, gardé dans la copie : rouvert plus tard, le document
        // sait qu'un prix jamais retouché suit encore la quantité (sixième audit).
        let mut configuration = etat.configuration;
        if let Some(o) = configuration.as_object_mut() {
            o.insert(
                "prixLigne".into(),
                serde_json::json!({ "prixUnitaire": propose.map_or(0, |p| p.prix_unitaire), "remise": propose.map_or(0, |p| p.remise) }),
            );
        }
        Ok(LignePreparee {
            taux_tva: self.taux(taux_tva_id),
            ligne: SaisieLigne {
                type_ligne: TypeLigne::Article,
                article_id: Some(article_id),
                code: Some(code),
                designation: etat.texte.clone(),
                description: (!etat.description.is_empty()).then(|| etat.description.join("\n")),
                unite: Some(unite),
                nature: Some(nature),
                quantite,
                prix_unitaire: propose.map_or(0, |p| p.prix_unitaire),
                remise: propose.map_or(0, |p| p.remise),
                taux_tva_id,
                cout_unitaire: Some(cout),
                configuration: Some(configuration),
                ..Default::default()
            },
            origine_prix: propose.map_or(OriginePrix::Base, |p| p.origine),
            libelle_prix: propose.map_or_else(|| tr!("Prix sur demande"), |p| p.libelle.clone()),
            sur_demande: propose.is_none_or(|p| p.sur_demande),
            sous_lignes,
            suggestions,
            avertissements,
        })
    }
}
