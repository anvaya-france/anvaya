//! Accès à la base des documents de vente (tables documents_vente*, migration 0007).

use std::collections::HashMap;

use chrono::{Duration, Local, NaiveDate};
use rusqlite::{named_params, params, Connection, OptionalExtension, Row, Transaction};
use serde_json::{json, Value};

use super::etats::{self, Contexte};
use super::mentions::{self, Mention, MentionsCalculees, TauxUtilise};
use super::model::{
    AdresseDocument, ContactDocument, DetailsTransition, DocumentDetail, DocumentResume, EtatLivraison, InfosClientDocument,
    LibellesDocument, LienDocument, Ligne, LigneTva, SaisieDocument, SaisieLigne, Totaux,
};
use super::prix::{self, InfoTaux, RegleTva};
use super::rattachement::{self, Rattachement};
use super::facturation::{self, ModeFacturation};
use super::suivi;
use super::validation;
use super::{Action, Etat, NatureAvoir, NatureFacture, TypeDocument};
use crate::catalogue::Statut;
use crate::clients::model::ClientDetail;
use crate::clients::repo as clients;
use crate::commun::audit::{self, ActionAudit};
use crate::commun::calcul::{self, diviser_arrondi, LigneCalcul, OptionsCalcul, RemiseGlobale, ResultatCalcul, TypeLigne};
use crate::commun::liens::{self, RefDocument};
use crate::commun::numerotation;
use crate::commun::saisie::texte;
use crate::commun::textes;
use crate::error::{AppError, Resultat};
use crate::tr;
use crate::impression::{self, emetteur, facturx, fichiers, fichiers::Origine};
use crate::parametres::{documents, societe};
use crate::reglements;
use crate::tiers::adresses::{self, Adresse, TypeAdresse};
use crate::tiers::contacts::Contact;
use crate::tiers::{self, Referentiel};

/// Champs calculés ou techniques, ignorés pour détecter une modification.
const CHAMPS_CALCULES: &[&str] = &[
    "etatAffiche",
    "tva",
    "totaux",
    "mentions",
    "mentionsFigees",
    "avertissements",
    "blocages",
    "actions",
    "liens",
    "libelles",
    "conditionPaiement",
    "suivi",
    "livraison",
    "facturation",
    "annulee",
    "emisLe",
    "creeLe",
    "modifieLe",
];

fn erreur<T>(champ: impl Into<String>, message: impl Into<String>) -> Resultat<T> {
    Err(AppError::validation(champ, message))
}

fn json_err(e: serde_json::Error) -> AppError {
    AppError::base(e.to_string())
}

pub fn aujourd_hui() -> String {
    #[cfg(debug_assertions)]
    if let Some(jour) = horloge_de_test::jour() {
        return jour;
    }
    Local::now().date_naive().format("%Y-%m-%d").to_string()
}

/// Horloge des tests de bout en bout (développement seulement, base de test `ANVAYA_DATA_DIR`) :
/// un scénario avance « aujourd'hui » pour que des factures émises le jour même soient en retard
/// (relances, phase 6C), puis la remet à l'heure.
#[cfg(debug_assertions)]
pub mod horloge_de_test {
    use std::sync::Mutex;

    static JOUR: Mutex<Option<String>> = Mutex::new(None);

    pub fn jour() -> Option<String> {
        JOUR.lock().ok().and_then(|j| j.clone())
    }

    pub fn definir(jour: Option<String>) {
        if let Ok(mut j) = JOUR.lock() {
            *j = jour;
        }
    }
}

/// Avance (ou remet à l'heure, `None`) la date du jour du serveur : tests de bout en bout seulement.
/// Absente d'un build de version (conformité anti-fraude : aucune horloge de test distribuée).
#[cfg(debug_assertions)]
#[tauri::command]
pub async fn definir_date_du_jour_de_test(jour: Option<String>) -> Resultat<String> {
    if std::env::var_os("ANVAYA_DATA_DIR").is_some() {
        if let Some(j) = &jour {
            if NaiveDate::parse_from_str(j, "%Y-%m-%d").is_err() {
                return Err(AppError::validation("jour", tr!("Date invalide.")));
            }
        }
        horloge_de_test::definir(jour);
        return Ok(aujourd_hui());
    }
    let _ = jour;
    Err(AppError::validation("jour", tr!("Réservé aux tests de bout en bout.")))
}

fn plus_jours(date: &str, jours: i64) -> Option<String> {
    NaiveDate::parse_from_str(date, "%Y-%m-%d").ok().map(|d| (d + Duration::days(jours)).format("%Y-%m-%d").to_string())
}

fn nom_contact(c: &Contact) -> String {
    [c.civilite.map(|x| x.as_str()), c.prenom.as_deref(), c.nom.as_deref()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ")
}

fn lire_client(conn: &Connection, id: i64) -> Resultat<ClientDetail> {
    let existe: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM clients WHERE id = ?1)", [id], |r| r.get(0))?;
    if !existe {
        return erreur("clientId", tr!("Ce client n'existe pas."));
    }
    clients::lire(conn, id)
}

fn toutes_adresses(c: &ClientDetail) -> impl Iterator<Item = &Adresse> {
    c.adresse.iter().chain(c.autres_adresses.iter())
}

// ---------------------------------------------------------------------------
// Client choisi : valeurs proposées
// ---------------------------------------------------------------------------

pub fn infos_client(conn: &Connection, client_id: i64) -> Resultat<InfosClientDocument> {
    let c = lire_client(conn, client_id)?;
    let regle = RegleTva::charger(conn, Some(&c))?;
    let defaut = |t| adresses::par_defaut(c.adresse.as_ref(), &c.autres_adresses, t).and_then(|a| a.id);
    let categorie: Option<String> = match c.categorie_comptable_id {
        Some(id) => conn.query_row("SELECT nom FROM categories_comptables WHERE id = ?1", [id], |r| r.get(0)).optional()?,
        None => None,
    };
    let contacts: Vec<ContactDocument> = c
        .contacts
        .iter()
        .filter_map(|ct| ct.id.map(|id| ContactDocument { id, nom: nom_contact(ct), principal: ct.principal }))
        .collect();
    Ok(InfosClientDocument {
        id: c.id,
        code: c.code.clone(),
        nom: c.nom_affiche.clone(),
        type_client: c.type_client,
        bloque: c.bloque,
        motif_blocage: c.motif_blocage.clone(),
        alerte: c.alerte.clone(),
        archive: c.archive,
        adresses: toutes_adresses(&c)
            .filter_map(|a| {
                a.id.map(|id| AdresseDocument { id, type_adresse: a.type_adresse, libelle: a.libelle.clone(), texte: adresses::en_texte(a, crate::i18n::langue_interface()) })
            })
            .collect(),
        contact_id: contacts.iter().find(|x| x.principal).or(contacts.first()).map(|x| x.id),
        contacts,
        adresse_facturation_id: defaut(TypeAdresse::Facturation),
        adresse_chantier_id: defaut(TypeAdresse::Livraison),
        commercial_id: c.commercial_id,
        tarif_id: c.tarif_id,
        condition_paiement_id: c.condition_paiement_id,
        categorie_comptable_id: c.categorie_comptable_id,
        categorie_comptable: categorie,
        taux_tva_id: regle.pour_ligne(None),
        taux_client_id: if regle.franchise { None } else { c.taux_tva_id },
        taux_impose_id: if regle.franchise { None } else { regle.impose },
        franchise: regle.franchise,
        langue: c.langue,
    })
}

/// Formulaire d'un nouveau document, vide ou copié d'un autre (`depuis`).
pub fn nouveau(conn: &Connection, type_document: TypeDocument, client_id: Option<i64>, depuis: Option<i64>) -> Resultat<SaisieDocument> {
    verifier_type_disponible(type_document)?;
    let parametres = documents::lire(conn)?;
    // Déchets et retenue de garantie : travaux du bâtiment seulement (étape G2).
    let travaux = crate::parametres::societe::lire(conn)?.travaux();
    let date = aujourd_hui();
    let mut s = match depuis {
        Some(id) => {
            let source = lire(conn, id)?;
            if source.type_document != type_document {
                // Passer d'un type à l'autre se fait par un transfert (transferts.rs), qui garde les liens.
                return erreur("type", tr!("Ce document n'est pas du même type."));
            }
            copie(&source, Copie::Duplication)
        }
        None => SaisieDocument::default(),
    };
    s.type_document = type_document;
    s.date = date.clone();
    if type_document == TypeDocument::Devis {
        s.date_validite = plus_jours(&date, parametres.validite_devis_jours);
    }
    if depuis.is_none() && matches!(type_document, TypeDocument::Devis | TypeDocument::CommandeClient) {
        s.acompte_pourcent = Some(parametres.acompte_pourcent).filter(|p| *p > 0);
        // La retenue de garantie fait partie du contrat ; les factures en héritent.
        s.retenue_pourcent = if parametres.retenue_garantie_active && travaux { parametres.retenue_garantie_pourcent } else { 0 };
    }
    if depuis.is_none() {
        if let Some(id) = client_id {
            let infos = infos_client(conn, id)?;
            s.client_id = Some(infos.id);
            s.adresse_facturation_id = infos.adresse_facturation_id;
            s.adresse_chantier_id = infos.adresse_chantier_id;
            s.contact_id = infos.contact_id;
            s.commercial_id = infos.commercial_id;
            s.tarif_id = infos.tarif_id;
            s.condition_paiement_id = infos.condition_paiement_id;
            s.langue = infos.langue;
        }
        // Gestion des déchets proposée dans la langue du document (celle du client).
        if type_document == TypeDocument::Devis && travaux {
            let francais = parametres.mention_dechets.clone();
            s.gestion_dechets = texte(Some(textes::traduit(conn, "parametres_documents", 1, "mention_dechets", s.langue, &francais)));
        }
    }
    Ok(s)
}

/// Copie d'un document : duplication (nouveau document indépendant) ou transfert (devis →
/// commande, commande → livraison : les lignes gardent le lien vers leur ligne d'origine).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Copie {
    Duplication,
    Transfert,
}

/// Ligne copiée d'une ligne enregistrée (sans identifiant).
pub(super) fn copie_ligne(l: &Ligne) -> SaisieLigne {
    SaisieLigne {
        id: None,
        type_ligne: l.type_ligne,
        article_id: l.article_id,
        code: l.code.clone(),
        designation: l.designation.clone(),
        description: l.description.clone(),
        unite: l.unite.clone(),
        nature: l.nature.clone(),
        quantite: l.quantite,
        prix_unitaire: l.prix_unitaire,
        remise: l.remise,
        taux_tva_id: l.taux_tva_id,
        cout_unitaire: l.cout_unitaire,
        ligne_source_id: None,
        ligne_pilote_id: None,
        avancement: None,
        montant: None,
        tva: None,
        document_deduit_id: None,
        taux_tva_fige: false,
        rattachement: l.rattachement,
        rattachee_a: None,
        // La copie de la configuration suit la ligne partout (jamais recalculée).
        configuration: l.configuration.clone(),
    }
}

/// Saisie reprenant un document existant : mêmes client, en-tête et lignes.
pub(super) fn copie(d: &DocumentDetail, mode: Copie) -> SaisieDocument {
    let transfert = mode == Copie::Transfert;
    SaisieDocument {
        type_document: d.type_document,
        client_id: Some(d.client_id),
        date: d.date.clone(),
        adresse_facturation_id: d.adresse_facturation_id,
        adresse_chantier_id: d.adresse_chantier_id,
        contact_id: d.contact_id,
        objet: d.objet.clone(),
        reference_client: d.reference_client.clone().filter(|_| transfert),
        commercial_id: d.commercial_id,
        tarif_id: d.tarif_id,
        condition_paiement_id: d.condition_paiement_id,
        date_validite: None,
        date_debut_travaux: d.date_debut_travaux.clone().filter(|_| transfert),
        duree_travaux: d.duree_travaux.clone(),
        date_livraison: d.date_livraison.clone().filter(|_| transfert),
        hors_etablissement: d.hors_etablissement,
        gestion_dechets: d.gestion_dechets.clone(),
        acompte_pourcent: d.acompte_pourcent,
        remise_globale: d.remise_globale,
        introduction: d.introduction.clone(),
        pied: d.pied.clone(),
        notes_internes: d.notes_internes.clone().filter(|_| transfert),
        retenue_pourcent: d.retenue_pourcent,
        date_echeance_retenue: None,
        categorie_operation: None,
        acompte_montant_ttc: None,
        nature: NatureFacture::Standard,
        contrat_id: None,
        facture_origine_id: None,
        nature_avoir: None,
        situation_numero: None,
        // La langue suit le document : une copie, une transformation ou un avoir parlent au
        // client dans la langue du document d'origine.
        langue: d.langue,
        lignes: rattachement::retenir(
            d.lignes
                .iter()
                .map(|l| SaisieLigne {
                    ligne_source_id: Some(l.id).filter(|_| transfert),
                    rattachee_a: l.ligne_rattachee_id.and_then(|id| d.lignes.iter().position(|x| x.id == id)),
                    ..copie_ligne(l)
                })
                .collect(),
            |l| l.type_ligne != TypeLigne::Deduction,
        ),
    }
}

/// Un avoir ne se saisit pas librement : il se crée depuis une facture émise (transferts::crediter).
fn verifier_type_disponible(t: TypeDocument) -> Resultat<()> {
    if t == TypeDocument::Avoir {
        erreur("type", tr!("Un avoir se crée depuis une facture émise."))
    } else {
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Enregistrement
// ---------------------------------------------------------------------------

struct LigneNormalisee {
    saisie: SaisieLigne,
    taux_tva: i64,
    total_ht: Option<i64>,
}

/// Tout ce qui est écrit dans l'en-tête et les lignes, contrôlé et calculé.
struct Prepare {
    s: SaisieDocument,
    client: ClientDetail,
    adresse_facturation: AdresseRetenue,
    adresse_chantier: AdresseRetenue,
    contact: (Option<i64>, Option<String>),
    taux_defaut_id: Option<i64>,
    condition_libelle: Option<String>,
    lignes: Vec<LigneNormalisee>,
    resultat: ResultatCalcul,
    total_cout: i64,
    taux: HashMap<i64, InfoTaux>,
}

/// Adresse reprise sur le document : identifiant, texte affiché, détail en JSON (destinataire,
/// lignes, code postal, ville, pays) pour la facture électronique.
type AdresseRetenue = (Option<i64>, Option<String>, Option<String>);

fn adresse_choisie(c: &ClientDetail, choisie: Option<i64>, type_adresse: TypeAdresse, champ: &str, langue: crate::i18n::Langue) -> Resultat<AdresseRetenue> {
    let adresse = match choisie {
        Some(id) => match toutes_adresses(c).find(|a| a.id == Some(id)) {
            Some(a) => Some(a),
            None => return erreur(champ, tr!("Cette adresse n'appartient pas au client.")),
        },
        None => adresses::par_defaut(c.adresse.as_ref(), &c.autres_adresses, type_adresse),
    };
    let texte = adresse.map(|a| adresses::en_texte(a, langue)).filter(|t| !t.is_empty());
    let detail = adresse.filter(|_| texte.is_some()).map(|a| {
        json!({
            "destinataire": a.destinataire, "ligne1": a.ligne1, "ligne2": a.ligne2,
            "codePostal": a.code_postal, "ville": a.ville, "pays": a.pays,
        })
        .to_string()
    });
    Ok((adresse.and_then(|a| a.id), texte, detail))
}

/// Ce que l'on enregistre : un nouveau document, la modification d'un document, ou un document
/// créé par transfert depuis un autre. Les valeurs désactivées (taux, tarif, article archivé…)
/// restent acceptées si elles viennent du document modifié ou du document d'origine.
#[derive(Debug, Clone, Copy)]
pub(super) enum Base<'a> {
    Nouveau,
    Modification(&'a DocumentDetail),
    /// Documents d'origine (plusieurs bons de livraison peuvent devenir une seule facture).
    Transfert(&'a [DocumentDetail]),
}

impl<'a> Base<'a> {
    fn document(self) -> Option<&'a DocumentDetail> {
        match self {
            Self::Nouveau => None,
            Self::Modification(d) => Some(d),
            Self::Transfert(sources) => sources.first(),
        }
    }

    fn sources(self) -> &'a [DocumentDetail] {
        match self {
            Self::Nouveau => &[],
            Self::Modification(d) => std::slice::from_ref(d),
            Self::Transfert(sources) => sources,
        }
    }
}

/// Recharge les champs posés par le serveur (jamais reçus de l'écran) depuis le document enregistré.
fn recharger(s: &mut SaisieDocument, a: &DocumentDetail) {
    s.nature = a.nature;
    s.contrat_id = a.contrat_id;
    s.facture_origine_id = a.facture_origine_id;
    s.nature_avoir = a.nature_avoir;
    s.situation_numero = a.situation_numero;
    if a.nature_avoir == Some(NatureAvoir::Annulation) {
        // Avoir d'annulation : il reprend toute la facture ; seuls les textes et la date changent.
        s.lignes = rattachement::saisies_depuis(&a.lignes);
        s.remise_globale = a.remise_globale;
        s.retenue_pourcent = a.retenue_pourcent;
        return;
    }
    for l in &mut s.lignes {
        if let Some(p) = l.id.and_then(|id| a.lignes.iter().find(|x| x.id == id)) {
            l.ligne_source_id = p.ligne_source_id;
            l.ligne_pilote_id = p.ligne_pilote_id;
            l.montant = p.montant;
            l.tva = p.tva;
            l.document_deduit_id = p.document_deduit_id;
        }
    }
}

/// Unités offertes livrées ou facturées sans leur article (détachées) : toujours à 0 €, la
/// désignation suit la quantité, dans la langue du document. Reconnues par leur ligne de
/// commande (pilote).
fn offertes_detachees(tx: &Transaction<'_>, langue: crate::i18n::Langue, lignes: &mut [SaisieLigne]) -> Resultat<()> {
    for l in lignes.iter_mut().filter(|l| l.rattachement.is_none() && l.type_ligne == TypeLigne::Article) {
        let Some(pilote) = l.ligne_pilote_id else { continue };
        let origine: Option<(Option<Rattachement>, Option<String>)> = tx
            .query_row(
                "SELECT c.rattachement, p.designation FROM documents_vente_lignes c
                   LEFT JOIN documents_vente_lignes p ON p.id = c.ligne_rattachee_id
                  WHERE c.id = ?1",
                [pilote],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((Some(Rattachement::QuantiteOfferte), article)) = origine {
            l.prix_unitaire = 0;
            l.remise = 0;
            l.designation = rattachement::designation_offerte_detachee(langue, article.as_deref().unwrap_or(""), l.quantite);
        }
    }
    Ok(())
}

/// Coût d'une ligne en centimes : quantité × coût unitaire ; une ligne au montant imposé
/// (situation) au prorata de ce montant sur le total de la ligne (règle reprise en TypeScript,
/// `coutTotal`).
pub fn cout_ligne(quantite: i64, cout_unitaire: i64, ligne: &LigneCalcul) -> i64 {
    let plein = diviser_arrondi(quantite as i128 * cout_unitaire as i128, 100_000) as i64;
    let Some(montant) = ligne.montant else { return plein };
    let base = calcul::total_ligne(&LigneCalcul { montant: None, ..*ligne });
    if base <= 0 {
        return 0;
    }
    diviser_arrondi(plein as i128 * montant as i128, base as i128) as i64
}

/// Copie de configuration acceptée sur une ligne (étape C7a) : version 1, du même article, avec
/// sa saisie, 256 Ko au plus.
fn copie_lisible(c: &serde_json::Value, article_id: i64) -> bool {
    c.get("version").and_then(serde_json::Value::as_i64) == Some(1)
        && c.pointer("/article/id").and_then(serde_json::Value::as_i64) == Some(article_id)
        && c.get("saisie").is_some_and(serde_json::Value::is_object)
        && c.to_string().len() <= 256 * 1024
}

fn preparer(tx: &Transaction<'_>, type_document: TypeDocument, mut s: SaisieDocument, base: Base<'_>) -> Resultat<Prepare> {
    s.type_document = type_document;
    match base {
        Base::Modification(a) => recharger(&mut s, a),
        Base::Nouveau => {
            s.nature = NatureFacture::Standard;
            s.contrat_id = None;
        }
        Base::Transfert(_) => {}
    }
    if !matches!(base, Base::Transfert(_)) {
        // Ce qui vient de l'écran : ni déduction nouvelle, ni avancement hors d'une ligne de contrat.
        for (i, l) in s.lignes.iter().enumerate() {
            if l.type_ligne == TypeLigne::Deduction && l.id.is_none() {
                return erreur(format!("lignes.{i}"), tr!("Les déductions d'acompte sont ajoutées par la facture finale."));
            }
            if l.avancement.is_some() && l.ligne_pilote_id.is_none() {
                return erreur(
                    format!("lignes.{i}.avancement"),
                    tr!("Ligne {numero} : l'avancement ne concerne que les lignes du contrat.", numero = i + 1),
                );
            }
        }
    }
    for l in &mut s.lignes {
        // Taux repris d'un autre document : avoir, déduction, acompte (accepté même désactivé).
        l.taux_tva_fige = l.taux_tva_fige
            || type_document == TypeDocument::Avoir
            || l.type_ligne == TypeLigne::Deduction
            || (type_document == TypeDocument::Facture && s.nature == NatureFacture::Acompte);
    }
    let mut s = validation::nettoyer(s);
    // Sous-lignes (étape C4b) : structure, puis alignement sur leur ligne. Un avoir
    // d'annulation reprend les lignes de la facture telles quelles.
    rattachement::verifier(&s.lignes)?;
    if s.nature_avoir != Some(NatureAvoir::Annulation) {
        rattachement::aligner(s.langue, &mut s.lignes);
        offertes_detachees(tx, s.langue, &mut s.lignes)?;
    }
    validation::valider(&s, type_document)?;
    let id_document = match base {
        Base::Modification(a) => Some(a.id),
        _ => None,
    };
    match type_document {
        TypeDocument::Facture => facturation::completer(tx, &mut s, id_document)?,
        TypeDocument::Avoir => facturation::completer_avoir(tx, &mut s, id_document)?,
        _ => {}
    }
    let client_id = s.client_id.unwrap_or_default();
    let client = lire_client(tx, client_id)?;
    let avant = base.document();
    let nouveau_client = !matches!(base, Base::Modification(a) if a.client_id == client_id);
    if nouveau_client && client.archive && type_document != TypeDocument::Avoir {
        return erreur("clientId", tr!("Ce client est archivé : restaurez-le avant de lui établir un document."));
    }
    if nouveau_client && client.bloque && type_document != TypeDocument::Avoir {
        let message = match client.motif_blocage.as_deref() {
            Some(motif) => tr!("Ce client est bloqué ({motif}) : aucun nouveau document ne peut lui être établi.", motif = motif),
            None => tr!("Ce client est bloqué : aucun nouveau document ne peut lui être établi."),
        };
        return erreur("clientId", message);
    }

    // Une valeur désactivée reste acceptée si le document la portait déjà, ou si c'est celle
    // du client (un tarif désactivé continue de s'appliquer aux clients qui l'ont).
    let deja = |choisie: Option<i64>, document: Option<i64>, du_client: Option<i64>| {
        choisie.filter(|id| document == Some(*id) || du_client == Some(*id))
    };
    tiers::verifier_reference(
        tx,
        Referentiel::Commercial,
        "commercialId",
        s.commercial_id,
        deja(s.commercial_id, avant.and_then(|a| a.commercial_id), client.commercial_id),
    )?;
    tiers::verifier_reference(
        tx,
        Referentiel::Tarif,
        "tarifId",
        s.tarif_id,
        deja(s.tarif_id, avant.and_then(|a| a.tarif_id), client.tarif_id),
    )?;
    tiers::verifier_reference(
        tx,
        Referentiel::ConditionPaiement,
        "conditionPaiementId",
        s.condition_paiement_id,
        deja(s.condition_paiement_id, avant.and_then(|a| a.condition_paiement_id), client.condition_paiement_id),
    )?;
    // Libellé copié sur le document, dans sa langue.
    let condition_libelle: Option<String> = match s.condition_paiement_id {
        Some(id) => tx
            .query_row("SELECT libelle FROM conditions_paiement WHERE id = ?1", [id], |r| r.get::<_, String>(0))
            .optional()?
            .map(|l| textes::traduit(tx, "conditions_paiement", id, "libelle", s.langue, &l)),
        None => None,
    };

    let adresse_facturation = adresse_choisie(&client, s.adresse_facturation_id, TypeAdresse::Facturation, "adresseFacturationId", s.langue)?;
    let adresse_chantier = adresse_choisie(&client, s.adresse_chantier_id, TypeAdresse::Livraison, "adresseChantierId", s.langue)?;
    let contact = match s.contact_id {
        Some(id) => match client.contacts.iter().find(|c| c.id == Some(id)) {
            Some(c) => (Some(id), Some(nom_contact(c))),
            None => return erreur("contactId", tr!("Ce contact n'appartient pas au client.")),
        },
        None => (None, None),
    };

    let regle = RegleTva::charger(tx, Some(&client))?;
    let taux = prix::taux_connus(tx)?;
    let lignes_avant: HashMap<i64, &Ligne> = base.sources().iter().flat_map(|a| a.lignes.iter().map(|l| (l.id, l))).collect();
    let mut lignes = Vec::with_capacity(s.lignes.len());
    for (i, l) in s.lignes.iter().enumerate() {
        let numero = i + 1;
        // Ligne de référence : la même ligne avant modification, ou la ligne d'origine d'un transfert.
        let reference = match base {
            Base::Modification(_) => l.id,
            Base::Transfert(_) => l.ligne_source_id,
            Base::Nouveau => None,
        };
        let precedente = match (l.id, reference) {
            (Some(_), _) if !matches!(base, Base::Modification(_)) => {
                return erreur(format!("lignes.{i}"), tr!("Ligne {numero} : ligne inconnue sur ce document.", numero = numero));
            }
            (_, Some(id)) => match lignes_avant.get(&id) {
                Some(p) => Some(*p),
                None => return erreur(format!("lignes.{i}"), tr!("Ligne {numero} : ligne inconnue sur ce document.", numero = numero)),
            },
            _ => None,
        };
        // Une ligne enregistrée garde son rattachement (sinon une suppression en cascade pourrait
        // emporter une sous-ligne sans le dire).
        if let (Base::Modification(_), Some(p)) = (&base, precedente) {
            let parent = l.rattachee_a.and_then(|k| s.lignes.get(k)).and_then(|x| x.id);
            if p.rattachement != l.rattachement || p.ligne_rattachee_id != parent {
                return erreur(format!("lignes.{i}"), tr!("Ligne {numero} : son rattachement ne peut pas changer.", numero = numero));
            }
        }
        let mut l = l.clone();
        let mut taux_tva = 0;
        if l.taux_tva_fige && (l.type_ligne.a_un_montant() || l.type_ligne == TypeLigne::Deduction) {
            // Taux d'un autre document (acompte, déduction, avoir) : repris tel quel.
            taux_tva = l.taux_tva_id.and_then(|id| taux.get(&id)).map_or(0, |t| t.taux);
        } else if l.type_ligne.a_un_montant() {
            if regle.franchise {
                l.taux_tva_id = None;
            } else {
                let Some(id) = l.taux_tva_id else {
                    return erreur(format!("lignes.{i}.tauxTvaId"), tr!("Ligne {numero} : choisissez un taux de TVA.", numero = numero));
                };
                let Some(info) = taux.get(&id) else {
                    return erreur(format!("lignes.{i}.tauxTvaId"), tr!("Ligne {numero} : ce taux de TVA n'existe pas.", numero = numero));
                };
                if let Some(impose) = regle.impose.filter(|t| *t != id) {
                    let nom = taux.get(&impose).map(|t| t.libelle.as_str()).unwrap_or("?");
                    return erreur(
                        format!("lignes.{i}.tauxTvaId"),
                        tr!("Ligne {numero} : la catégorie comptable du client impose le taux « {nom} ».", numero = numero, nom = nom),
                    );
                }
                if !info.actif && precedente.is_none_or(|p| p.taux_tva_id != Some(id)) {
                    return erreur(format!("lignes.{i}.tauxTvaId"), tr!("Ligne {numero} : le taux « {nom} » est désactivé.", numero = numero, nom = info.libelle));
                }
                taux_tva = info.taux;
            }
        }
        if l.type_ligne == TypeLigne::Article {
            let article_id = l.article_id.unwrap_or_default();
            let article: Option<(String, Statut, String, bool)> = tx
                .query_row(
                    "SELECT nature, statut, designation, modele_configuration_id IS NOT NULL FROM articles WHERE id = ?1",
                    [article_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .optional()?;
            let nouvel_article = precedente.is_none_or(|p| p.article_id != Some(article_id));
            match article {
                None => return erreur(format!("lignes.{i}.code"), tr!("Ligne {numero} : cet article n'existe pas.", numero = numero)),
                Some((_, statut, _, _)) if statut.refus().is_some() && nouvel_article => {
                    let message = match statut {
                        Statut::Brouillon => tr!("Ligne {numero} : cet article est en brouillon.", numero = numero),
                        _ => tr!("Ligne {numero} : cet article est archivé.", numero = numero),
                    };
                    return erreur(format!("lignes.{i}.code"), message);
                }
                // Produit configurable (étape C7a) : une ligne nouvelle, ou dont l'article change,
                // porte la copie de sa configuration (les lignes déjà enregistrées restent telles quelles).
                Some((_, _, designation, true))
                    if nouvel_article && l.configuration.is_none() && l.rattachement != Some(Rattachement::QuantiteOfferte) =>
                {
                    return erreur(
                        format!("lignes.{i}.code"),
                        tr!(
                            "Ligne {numero} : « {designation} » se configure : utilisez « Configurer » sur sa ligne.",
                            numero = numero,
                            designation = designation
                        ),
                    );
                }
                Some((nature, _, _, _)) => l.nature = Some(nature),
            }
            if let Some(c) = &l.configuration {
                if !copie_lisible(c, article_id) {
                    return erreur(format!("lignes.{i}"), tr!("Ligne {numero} : configuration illisible.", numero = numero));
                }
            }
        }
        lignes.push(LigneNormalisee { saisie: l, taux_tva, total_ht: None });
    }

    let entree: Vec<LigneCalcul> = lignes
        .iter()
        .map(|l| LigneCalcul {
            type_ligne: l.saisie.type_ligne,
            quantite: l.saisie.quantite,
            prix_unitaire: l.saisie.prix_unitaire,
            remise: l.saisie.remise,
            taux_tva: l.taux_tva,
            cle_tva: l.saisie.taux_tva_id,
            montant: l.saisie.montant,
            tva: l.saisie.tva,
            hors_remise: l.saisie.rattachement == Some(Rattachement::EcoContribution),
        })
        .collect();
    let resultat = calcul::calculer(&entree, &OptionsCalcul { remise_globale: s.remise_globale, retenue_garantie: s.retenue_pourcent })?;
    for (l, total) in lignes.iter_mut().zip(&resultat.totaux_lignes) {
        l.total_ht = *total;
    }
    // Coût d'une ligne au montant imposé (situation) : au prorata de ce montant sur le total de
    // la ligne, comme dans l'éditeur (audit : l'éditeur comptait tout le coût, le document rien).
    let total_cout = lignes
        .iter()
        .zip(&entree)
        .filter(|(l, _)| l.saisie.type_ligne.a_un_montant())
        .filter_map(|(l, e)| l.saisie.cout_unitaire.map(|c| cout_ligne(l.saisie.quantite, c, e)))
        .sum();

    Ok(Prepare {
        taux_defaut_id: regle.pour_ligne(None),
        s,
        client,
        adresse_facturation,
        adresse_chantier,
        contact,
        condition_libelle,
        lignes,
        resultat,
        total_cout,
        taux,
    })
}

/// Écrit l'en-tête (création si `id` est vide). Renvoie l'identifiant.
fn ecrire_entete(tx: &Transaction<'_>, id: Option<i64>, type_document: TypeDocument, numero: Option<&str>, p: &Prepare) -> Resultat<i64> {
    let s = &p.s;
    let r = &p.resultat;
    let (remise_type, remise_valeur) = match s.remise_globale {
        RemiseGlobale::Aucune => ("aucune", 0),
        RemiseGlobale::Pourcentage(v) => ("pourcentage", v),
        RemiseGlobale::Montant(v) => ("montant", v),
    };
    let client_type = p.client.type_client.as_str();
    let etat = type_document.etat_initial();
    let valeurs = named_params! {
        ":client_id": p.client.id,
        ":client_code": p.client.code,
        ":client_nom": p.client.nom_affiche,
        ":client_type": client_type,
        ":client_siret": p.client.siret,
        ":client_tva": p.client.tva_intracom,
        ":client_pays": p.client.pays,
        ":client_identifiant": p.client.identifiant_entreprise,
        ":adresse_facturation_id": p.adresse_facturation.0,
        ":adresse_facturation": p.adresse_facturation.1,
        ":adresse_chantier_id": p.adresse_chantier.0,
        ":adresse_chantier": p.adresse_chantier.1,
        ":adresse_facturation_detail": p.adresse_facturation.2,
        ":adresse_chantier_detail": p.adresse_chantier.2,
        ":contact_id": p.contact.0,
        ":contact": p.contact.1,
        ":date": s.date,
        ":objet": s.objet,
        ":reference_client": s.reference_client,
        ":commercial_id": s.commercial_id,
        ":tarif_id": s.tarif_id,
        ":categorie_comptable_id": p.client.categorie_comptable_id,
        ":taux_tva_defaut_id": p.taux_defaut_id,
        ":condition_paiement_id": s.condition_paiement_id,
        ":condition_paiement": p.condition_libelle,
        ":date_validite": s.date_validite,
        ":date_debut_travaux": s.date_debut_travaux,
        ":duree_travaux": s.duree_travaux,
        ":date_livraison": s.date_livraison,
        ":hors_etablissement": s.hors_etablissement,
        ":gestion_dechets": s.gestion_dechets,
        ":acompte_pourcent": s.acompte_pourcent,
        ":remise_type": remise_type,
        ":remise_valeur": remise_valeur,
        ":introduction": s.introduction,
        ":pied": s.pied,
        ":notes_internes": s.notes_internes,
        ":total_brut_ht": r.total_brut_ht,
        ":remise_ht": r.remise_globale,
        ":total_deductions_ht": r.total_deductions_ht,
        ":total_ht": r.total_ht,
        ":total_tva": r.total_tva,
        ":total_ttc": r.total_ttc,
        ":retenue_garantie": r.retenue_garantie,
        ":net_a_payer": r.net_a_payer,
        ":total_cout": p.total_cout,
        ":retenue_pourcent": s.retenue_pourcent,
        ":date_echeance_retenue": s.date_echeance_retenue,
        ":categorie_operation": s.categorie_operation,
        ":acompte_montant_ttc": s.acompte_montant_ttc,
        ":id": id,
        ":type": type_document,
        ":numero": numero,
        ":etat": etat,
        ":nature": s.nature,
        ":nature_avoir": s.nature_avoir,
        ":facture_origine_id": s.facture_origine_id,
        ":contrat_id": s.contrat_id,
        ":situation_numero": s.situation_numero,
        ":langue": s.langue,
    };
    const COLONNES: &str = "client_id, client_code, client_nom, client_type, client_siret, client_tva, client_pays, client_identifiant,
        adresse_facturation_id, adresse_facturation, adresse_chantier_id, adresse_chantier, contact_id, contact,
        date, objet, reference_client, commercial_id, tarif_id, categorie_comptable_id, taux_tva_defaut_id,
        condition_paiement_id, condition_paiement, date_validite, date_debut_travaux, duree_travaux, date_livraison,
        hors_etablissement, gestion_dechets, acompte_pourcent, remise_type, remise_valeur, introduction, pied,
        notes_internes, total_brut_ht, remise_ht, total_deductions_ht, total_ht, total_tva, total_ttc,
        retenue_garantie, net_a_payer, total_cout, retenue_pourcent, date_echeance_retenue, categorie_operation,
        acompte_montant_ttc, adresse_facturation_detail, adresse_chantier_detail, langue";
    // Écrits à la création seulement (le type et la filiation d'un document ne changent plus).
    const CREATION: &str = "type, numero, etat, nature, nature_avoir, facture_origine_id, contrat_id, situation_numero";
    match id {
        None => {
            let parametres = format!("{CREATION}, {COLONNES}").split(',').map(|c| format!(":{}", c.trim())).collect::<Vec<_>>().join(", ");
            let sql = format!("INSERT INTO documents_vente ({CREATION}, {COLONNES}) VALUES ({parametres})");
            tx.prepare(&sql)?.execute(filtrer(valeurs, &sql).as_slice())?;
            Ok(tx.last_insert_rowid())
        }
        Some(id) => {
            let affectations = COLONNES.split(',').map(|c| format!("{0} = :{0}", c.trim())).collect::<Vec<_>>().join(", ");
            let sql = format!("UPDATE documents_vente SET {affectations} WHERE id = :id");
            tx.prepare(&sql)?.execute(filtrer(valeurs, &sql).as_slice())?;
            Ok(id)
        }
    }
}

/// Paramètres nommés réellement présents dans la requête (rusqlite refuse les autres).
fn filtrer<'a>(valeurs: &'a [(&'a str, &'a dyn rusqlite::ToSql)], sql: &str) -> Vec<(&'a str, &'a dyn rusqlite::ToSql)> {
    valeurs
        .iter()
        .filter(|(nom, _)| {
            sql.match_indices(nom).any(|(i, _)| !sql[i + nom.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_'))
        })
        .copied()
        .collect()
}

fn ecrire_lignes(tx: &Transaction<'_>, document_id: i64, p: &Prepare, avant: Option<&DocumentDetail>) -> Resultat<()> {
    let gardees: Vec<i64> = p.lignes.iter().filter_map(|l| l.saisie.id).collect();
    let lignes_avant = avant.map(|a| a.lignes.as_slice()).unwrap_or_default();
    let retirees: Vec<&Ligne> = lignes_avant.iter().filter(|l| !gardees.contains(&l.id)).collect();
    // Tout est contrôlé avant de supprimer : la suppression d'une ligne emporte ses sous-lignes.
    for l in &retirees {
        let suites: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM documents_vente_lignes WHERE ligne_source_id = ?1 OR ligne_pilote_id = ?1)",
            [l.id],
            |r| r.get(0),
        )?;
        if suites {
            let nom = l
                .ligne_rattachee_id
                .and_then(|id| lignes_avant.iter().find(|x| x.id == id))
                .map_or_else(|| l.designation.clone(), |parent| format!("{} ({})", l.designation, parent.designation));
            return erreur("lignes", tr!("La ligne « {nom} » a été reprise sur un autre document : elle ne peut pas être supprimée.", nom = nom));
        }
    }
    for l in &retirees {
        tx.execute("DELETE FROM documents_vente_lignes WHERE id = ?1 AND document_id = ?2", params![l.id, document_id])?;
    }
    // Identifiants des lignes écrites, dans l'ordre : une sous-ligne nouvelle y trouve sa ligne.
    let mut ids: Vec<i64> = Vec::with_capacity(p.lignes.len());
    for (ordre, l) in p.lignes.iter().enumerate() {
        let s = &l.saisie;
        let ordre = ordre as i64;
        let type_ligne = s.type_ligne.code();
        let valeurs = named_params! {
            ":document_id": document_id,
            ":ordre": ordre,
            ":type": type_ligne,
            ":article_id": s.article_id,
            ":code": s.code,
            ":designation": s.designation,
            ":description": s.description,
            ":unite": s.unite,
            ":nature": s.nature,
            ":quantite": s.quantite,
            ":prix_unitaire": s.prix_unitaire,
            ":remise": s.remise,
            ":taux_tva_id": s.taux_tva_id,
            ":taux_tva": l.taux_tva,
            ":cout_unitaire": s.cout_unitaire,
            ":total_ht": l.total_ht,
            ":ligne_source_id": s.ligne_source_id,
            ":ligne_pilote_id": s.ligne_pilote_id,
            ":montant": s.montant,
            ":tva": s.tva,
            ":avancement": s.avancement,
            ":document_deduit_id": s.document_deduit_id,
            ":rattachement": s.rattachement,
            ":ligne_rattachee_id": s.rattachee_a.and_then(|k| ids.get(k).copied()),
            ":configuration": s.configuration.as_ref().map(|c| c.to_string()),
            ":id": s.id,
        };
        // Les liens (ligne d'origine, ligne suivie) ne s'écrivent qu'à la création de la ligne.
        let sql = match s.id {
            Some(_) => {
                "UPDATE documents_vente_lignes SET ordre = :ordre, type = :type, article_id = :article_id, code = :code,
                        designation = :designation, description = :description, unite = :unite, nature = :nature,
                        quantite = :quantite, prix_unitaire = :prix_unitaire, remise = :remise,
                        taux_tva_id = :taux_tva_id, taux_tva = :taux_tva, cout_unitaire = :cout_unitaire,
                        total_ht = :total_ht, montant = :montant, tva = :tva, avancement = :avancement,
                        configuration = :configuration
                  WHERE id = :id AND document_id = :document_id"
            }
            // id vide : SQLite attribue le prochain identifiant.
            None => {
                "INSERT INTO documents_vente_lignes (id, document_id, ordre, type, article_id, code, designation, description,
                        unite, nature, quantite, prix_unitaire, remise, taux_tva_id, taux_tva, cout_unitaire, total_ht,
                        ligne_source_id, ligne_pilote_id, montant, tva, avancement, document_deduit_id, rattachement,
                        ligne_rattachee_id, configuration)
                 VALUES (:id, :document_id, :ordre, :type, :article_id, :code, :designation, :description, :unite, :nature,
                        :quantite, :prix_unitaire, :remise, :taux_tva_id, :taux_tva, :cout_unitaire, :total_ht,
                        :ligne_source_id, :ligne_pilote_id, :montant, :tva, :avancement, :document_deduit_id, :rattachement,
                        :ligne_rattachee_id, :configuration)"
            }
        };
        tx.execute(sql, filtrer(valeurs, sql).as_slice())?;
        ids.push(s.id.unwrap_or_else(|| tx.last_insert_rowid()));
    }

    tx.execute("DELETE FROM documents_vente_tva WHERE document_id = ?1", [document_id])?;
    for (ordre, t) in p.resultat.taux.iter().enumerate() {
        // Libellé imprimé dans le tableau de TVA : écrit dans la langue du document.
        let libelle = match t.cle_tva.and_then(|id| p.taux.get(&id).map(|info| (id, info))) {
            Some((id, info)) => textes::traduit(tx, "taux_tva", id, "libelle", p.s.langue, &info.libelle),
            None => tr!(p.s.langue; "TVA non applicable"),
        };
        tx.execute(
            "INSERT INTO documents_vente_tva (document_id, ordre, taux_tva_id, taux_tva, libelle, base_ht, remise,
                    deduction_ht, deduction_tva, net_ht, tva)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                document_id,
                ordre as i64,
                t.cle_tva,
                t.taux_tva,
                libelle,
                t.base_ht,
                t.remise,
                t.deduction_ht,
                t.deduction_tva,
                t.net_ht,
                t.tva
            ],
        )?;
    }
    Ok(())
}

/// Enregistre un nouveau document (création ou transfert) dans la transaction : contrôles,
/// numéro, en-tête, lignes, journal et lien vers le document d'origine. Renvoie son identifiant.
pub(super) fn inserer(tx: &Transaction<'_>, saisie: SaisieDocument, base: Base<'_>) -> Resultat<i64> {
    let type_document = saisie.type_document;
    let p = preparer(tx, type_document, saisie, base)?;
    let numero = if type_document.numerote_a_la_creation() {
        Some(numerotation::prochain_numero(tx, type_document.as_str(), &p.s.date)?)
    } else {
        None
    };
    let id = ecrire_entete(tx, None, type_document, numero.as_deref(), &p)?;
    ecrire_lignes(tx, id, &p, None)?;
    let depuis = match base {
        Base::Transfert(sources) if !sources.is_empty() => {
            for source in sources {
                liens::lier(tx, &RefDocument::new(source.type_document.as_str(), source.id), &RefDocument::new(type_document.as_str(), id))?;
            }
            let numeros: Vec<String> = sources.iter().filter_map(|d| d.numero.clone()).collect();
            Some(json!({ "type": sources[0].type_document, "id": sources[0].id, "numero": numeros.join(", ") }))
        }
        _ => None,
    };
    audit::tracer(tx, type_document.as_str(), id, ActionAudit::Creation, Some(&json!({ "numero": numero, "depuis": depuis })))?;
    Ok(id)
}

pub fn creer(conn: &mut Connection, saisie: SaisieDocument) -> Resultat<DocumentDetail> {
    verifier_type_disponible(saisie.type_document)?;
    let tx = conn.transaction()?;
    let id = inserer(&tx, saisie, Base::Nouveau)?;
    tx.commit()?;
    lire(conn, id)
}

pub fn modifier(conn: &mut Connection, id: i64, saisie: SaisieDocument) -> Resultat<DocumentDetail> {
    let tx = conn.transaction()?;
    let avant = lire(&tx, id)?;
    if !etats::modifiable(avant.type_document, avant.etat) {
        return erreur("etat", plus_modifiable(avant.type_document));
    }
    let lie = !avant.liens.is_empty()
        || avant.lignes.iter().any(|l| l.ligne_source_id.is_some() || l.ligne_pilote_id.is_some());
    if saisie.client_id.is_some_and(|c| c != avant.client_id) && lie {
        return erreur("clientId", tr!("Ce document est lié à d'autres documents : son client ne peut plus changer."));
    }
    let mut p = preparer(&tx, avant.type_document, saisie, Base::Modification(&avant))?;
    let saisies: Vec<SaisieLigne> = p.lignes.iter().map(|l| l.saisie.clone()).collect();
    // Ligne figée dont seule la quantité a changé : elle garde sa configuration (et son texte
    // s'il venait de la nouvelle), même si le modèle a changé depuis (relecture du sixième audit).
    for i in verifier_configurations_commandees(&tx, &avant, &saisies)? {
        let Some(a) = p.lignes[i].saisie.id.and_then(|id| avant.lignes.iter().find(|x| x.id == id)) else { continue };
        let nouvelle = p.lignes[i].saisie.configuration.take();
        let texte_de = |c: &Option<serde_json::Value>, cle: &str| c.as_ref().and_then(|v| v.get(cle)).cloned();
        if texte_de(&nouvelle, "texte").and_then(|t| t.as_str().map(String::from)).is_some_and(|t| t == p.lignes[i].saisie.designation) {
            p.lignes[i].saisie.designation = a.designation.clone();
            p.lignes[i].saisie.description = a.description.clone();
        }
        p.lignes[i].saisie.configuration = a.configuration.clone();
    }
    let saisies: Vec<SaisieLigne> = p.lignes.iter().map(|l| l.saisie.clone()).collect();
    match avant.type_document {
        TypeDocument::CommandeClient => {
            suivi::verifier_commande(&avant, &saisies)?;
            verifier_commande_facturee(&tx, &avant, &saisies)?;
        }
        TypeDocument::BonLivraison => suivi::verifier_bon(&avant, &saisies)?,
        _ => {}
    }
    ecrire_entete(&tx, Some(id), avant.type_document, None, &p)?;
    ecrire_lignes(&tx, id, &p, Some(&avant))?;

    let apres = lire(&tx, id)?;
    // Devis déjà finalisé : une modification ne peut pas le faire bloquer par une règle.
    if apres.type_document == TypeDocument::Devis && apres.etat == Etat::EnAttente && !apres.blocages.is_empty() {
        return erreur("regles", tr!("Le devis ne peut pas être enregistré ainsi : {raisons}", raisons = apres.blocages.join(" ; ")));
    }
    let champs = audit::champs_modifies(
        &serde_json::to_value(&avant).map_err(json_err)?,
        &serde_json::to_value(&apres).map_err(json_err)?,
        CHAMPS_CALCULES,
    );
    if champs.is_empty() {
        return Ok(avant); // transaction abandonnée : rien n'a changé
    }
    if avant.mentions_figees {
        // Devis déjà envoyé puis corrigé : les mentions figées suivent le nouveau contenu.
        figer(&tx, &apres)?;
    }
    tx.execute("UPDATE documents_vente SET modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1", [id])?;
    audit::tracer(&tx, avant.type_document.as_str(), id, ActionAudit::Modification, Some(&json!({ "champs": champs })))?;
    if avant.type_document == TypeDocument::Facture {
        if let Some(contrat) = avant.contrat_id {
            facturation::actualiser_brouillons(&tx, contrat)?;
        }
    }
    tx.commit()?;
    lire(conn, id)
}

/// Réenregistre un brouillon tel quel : montants de situation, déductions et totaux recalculés
/// d'après l'état actuel du contrat (sans journal : rien n'est saisi).
pub(super) fn reenregistrer(tx: &Transaction<'_>, id: i64) -> Resultat<()> {
    let avant = lire(tx, id)?;
    let p = preparer(tx, avant.type_document, SaisieDocument::depuis(&avant), Base::Modification(&avant))?;
    ecrire_entete(tx, Some(id), avant.type_document, None, &p)?;
    ecrire_lignes(tx, id, &p, Some(&avant))?;
    Ok(())
}

/// Réenregistre un brouillon avec une autre saisie (émission : la date choisie).
pub(super) fn reenregistrer_avec(tx: &Transaction<'_>, id: i64, saisie: SaisieDocument) -> Resultat<()> {
    let avant = lire(tx, id)?;
    let p = preparer(tx, avant.type_document, saisie, Base::Modification(&avant))?;
    ecrire_entete(tx, Some(id), avant.type_document, None, &p)?;
    ecrire_lignes(tx, id, &p, Some(&avant))?;
    Ok(())
}

/// Une ligne de commande déjà facturée ne descend pas sous ce qui est facturé (ou réservé) ;
/// à l'avancement, son montant ne descend pas sous ce qui est déjà facturé.
/// Une ligne configurée déjà reprise dans un document d'achat (commande ou demande de prix
/// fournisseur non annulée) garde sa configuration : le fournisseur fabrique ce qu'il a reçu
/// (audit). La quantité et le prix restent libres.
/// Les réponses qu'une configuration a vraiment retenues (sans libellés) : une réponse devenue
/// impossible est remplacée par le moteur sans que la saisie change (sixième audit).
fn reponses_retenues(v: &serde_json::Value) -> serde_json::Value {
    match v {
        serde_json::Value::Object(o) => serde_json::Value::Object(
            o.iter()
                .filter(|(k, _)| ["question", "valeur", "code", "instances", "reponses", "sousProduits"].contains(&k.as_str()))
                .map(|(k, x)| (k.clone(), reponses_retenues(x)))
                .collect(),
        ),
        serde_json::Value::Array(l) => serde_json::Value::Array(l.iter().map(reponses_retenues).collect()),
        autre => autre.clone(),
    }
}

/// Refuse une configuration changée sur une ligne figée (livrée, facturée, transmise au
/// fournisseur) ; renvoie les lignes figées dont la saisie n'a pas changé mais dont les réponses
/// retenues diffèrent (modèle changé depuis) : elles gardent leur configuration.
fn verifier_configurations_commandees(conn: &Connection, avant: &DocumentDetail, lignes: &[SaisieLigne]) -> Resultat<Vec<usize>> {
    let mut garder = Vec::new();
    // La saisie, et les réponses retenues (un changement de quantité peut en remplacer une).
    let saisie_de = |c: &Option<serde_json::Value>| {
        c.as_ref().map(|v| (v.get("saisie").cloned(), v.get("reponses").map(reponses_retenues), v.get("sousProduits").map(reponses_retenues)))
    };
    let mut contrat = None;
    for (i, l) in lignes.iter().enumerate() {
        let Some(id) = l.id else { continue };
        let Some(a) = avant.lignes.iter().find(|x| x.id == id) else { continue };
        if a.configuration.is_none() || saisie_de(&a.configuration) == saisie_de(&l.configuration) {
            continue;
        }
        let meme_saisie = a.configuration.as_ref().and_then(|c| c.get("saisie")) == l.configuration.as_ref().and_then(|c| c.get("saisie"));
        let mut verrou: Option<String> = None;
        // Déjà livrée ou facturée (commande client) : le client a reçu ou payé cette
        // configuration (audit : la facture disait A, la suite de la chaîne B).
        if avant.suivi.iter().any(|s| s.ligne_id == id && s.livre + s.en_preparation > 0) {
            verrou = Some(tr!("Ligne {numero} : déjà livrée ou en préparation, sa configuration ne peut plus changer.", numero = i + 1));
        }
        if verrou.is_none() && avant.type_document == TypeDocument::CommandeClient {
            if contrat.is_none() {
                contrat = Some(facturation::du_contrat(conn, avant.id, None)?);
            }
            if contrat.as_ref().and_then(|e| e.ligne(id)).is_some_and(|c| c.qte_emise + c.qte_brouillon > 0 || c.ht_emis + c.ht_brouillon > 0) {
                verrou = Some(tr!(
                    "Ligne {numero} : déjà facturée, sa configuration ne peut plus changer. Ajoutez une nouvelle ligne pour l'autre configuration.",
                    numero = i + 1
                ));
            }
        }
        // Toute la famille de la ligne : la ligne de devis dont elle vient, ou celles tirées
        // d'elle (audit : une commande passée depuis le devis ne protégeait pas la commande client).
        if verrou.is_none() {
            let achat: Option<String> = conn
                .query_row(
                    &format!(
                        "SELECT coalesce(d.numero, 'brouillon') FROM documents_vente_lignes v
                           JOIN documents_achat_lignes al ON al.ligne_vente_id IN {famille}
                           JOIN documents_achat d ON d.id = al.document_id
                          WHERE v.id = ?1 AND d.etat NOT IN ('annulee', 'refusee') ORDER BY d.id LIMIT 1",
                        famille = crate::achats::suivi::famille_sql("v"),
                    ),
                    [id],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(numero) = achat {
                verrou = Some(tr!(
                    "Ligne {numero} : déjà transmise au fournisseur ({document}) : sa configuration ne peut plus changer. Annulez d'abord le document fournisseur, ou ajoutez une nouvelle ligne.",
                    numero = i + 1,
                    document = numero
                ));
            }
        }
        match verrou {
            // Seule la quantité a changé : la ligne garde sa configuration.
            Some(_) if meme_saisie => garder.push(i),
            Some(message) => return erreur(format!("lignes.{i}.configuration"), message),
            None => {}
        }
    }
    Ok(garder)
}

fn verifier_commande_facturee(conn: &Connection, avant: &DocumentDetail, lignes: &[SaisieLigne]) -> Resultat<()> {
    let e = facturation::du_contrat(conn, avant.id, None)?;
    for (i, l) in lignes.iter().enumerate() {
        let Some(c) = l.id.and_then(|id| e.ligne(id)) else { continue };
        let engage = c.qte_emise + c.qte_brouillon;
        if e.mode == ModeFacturation::Quantites && l.quantite < engage {
            return erreur(
                format!("lignes.{i}.quantite"),
                tr!("Ligne {numero} : {quantite} au moins (déjà facturé).", numero = i + 1, quantite = crate::commun::format::quantite(crate::i18n::langue_interface(), engage)),
            );
        }
        if e.mode == ModeFacturation::Avancement {
            let total = calcul::total_ligne(&LigneCalcul { quantite: l.quantite, prix_unitaire: l.prix_unitaire, remise: l.remise, ..Default::default() });
            if total < c.ht_emis + c.ht_brouillon {
                return erreur(format!("lignes.{i}.quantite"), tr!("Ligne {numero} : son montant passerait sous ce qui est déjà facturé.", numero = i + 1));
            }
        }
    }
    Ok(())
}

/// « Ce devis n'est plus modifiable. », une phrase entière par type de document.
fn plus_modifiable(t: TypeDocument) -> String {
    match t {
        TypeDocument::Devis => tr!("Ce devis n'est plus modifiable."),
        TypeDocument::CommandeClient => tr!("Cette commande n'est plus modifiable."),
        TypeDocument::BonLivraison => tr!("Ce bon de livraison n'est plus modifiable."),
        TypeDocument::Facture => tr!("Cette facture n'est plus modifiable."),
        TypeDocument::Avoir => tr!("Cet avoir n'est plus modifiable."),
    }
}

/// Suppression refusée : le document a déjà une suite.
fn deja_repris(t: TypeDocument) -> String {
    match t {
        TypeDocument::Devis => tr!("Ce devis a déjà été repris sur un autre document : il ne peut plus être supprimé."),
        TypeDocument::CommandeClient => tr!("Cette commande a déjà été reprise sur un autre document : elle ne peut plus être supprimée."),
        TypeDocument::BonLivraison => tr!("Ce bon de livraison a déjà été repris sur un autre document : il ne peut plus être supprimé."),
        TypeDocument::Facture => tr!("Cette facture a déjà été reprise sur un autre document : elle ne peut plus être supprimée."),
        TypeDocument::Avoir => tr!("Cet avoir a déjà été repris sur un autre document : il ne peut plus être supprimé."),
    }
}

/// Suppression refusée par l'état du document.
fn non_supprimable(t: TypeDocument) -> String {
    match t {
        TypeDocument::Devis => tr!("Ce devis ne peut pas être supprimé dans son état actuel."),
        TypeDocument::CommandeClient => tr!("Cette commande ne peut pas être supprimée dans son état actuel."),
        TypeDocument::BonLivraison => tr!("Ce bon de livraison ne peut pas être supprimé dans son état actuel."),
        TypeDocument::Facture => tr!("Cette facture ne peut pas être supprimée dans son état actuel."),
        TypeDocument::Avoir => tr!("Cet avoir ne peut pas être supprimé dans son état actuel."),
    }
}

fn non_duplicable(t: TypeDocument) -> String {
    match t {
        TypeDocument::Devis => tr!("Ce devis ne peut pas être dupliqué."),
        TypeDocument::CommandeClient => tr!("Cette commande ne peut pas être dupliquée."),
        TypeDocument::BonLivraison => tr!("Ce bon de livraison ne peut pas être dupliqué."),
        TypeDocument::Facture => tr!("Cette facture ne peut pas être dupliquée."),
        TypeDocument::Avoir => tr!("Cet avoir ne peut pas être dupliqué."),
    }
}

/// Fige les mentions et l'identité de l'émetteur dans le document.
fn figer(tx: &Transaction<'_>, d: &DocumentDetail) -> Resultat<()> {
    let calculees = mentions_du_document(tx, d)?;
    let emetteur = emetteur::actuel(tx)?;
    tx.execute(
        "UPDATE documents_vente SET mentions = ?1, emetteur = ?2,
                emis_le = coalesce(emis_le, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
          WHERE id = ?3",
        params![serde_json::to_string(&calculees.mentions).map_err(json_err)?, emetteur::en_json(&emetteur)?, d.id],
    )?;
    // Le devis tel qu'il est remis au client est archivé (version « finalisation »).
    let fige = lire(tx, d.id)?;
    let rendu = impression::rendre_document(tx, &fige, &emetteur)?;
    fichiers::stocker(tx, d.id, Origine::Finalisation, &fichiers::nom_fichier(&fige), &rendu.pdf, false)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Lecture
// ---------------------------------------------------------------------------

fn remise_globale(type_remise: &str, valeur: i64) -> RemiseGlobale {
    match type_remise {
        "pourcentage" => RemiseGlobale::Pourcentage(valeur),
        "montant" => RemiseGlobale::Montant(valeur),
        _ => RemiseGlobale::Aucune,
    }
}

fn ligne(r: &Row<'_>) -> rusqlite::Result<Ligne> {
    let type_ligne: String = r.get("type")?;
    Ok(Ligne {
        id: r.get("id")?,
        type_ligne: TypeLigne::depuis_code(&type_ligne).unwrap_or_default(),
        article_id: r.get("article_id")?,
        code: r.get("code")?,
        designation: r.get("designation")?,
        description: r.get("description")?,
        unite: r.get("unite")?,
        nature: r.get("nature")?,
        quantite: r.get("quantite")?,
        prix_unitaire: r.get("prix_unitaire")?,
        remise: r.get("remise")?,
        taux_tva_id: r.get("taux_tva_id")?,
        taux_tva: r.get("taux_tva")?,
        cout_unitaire: r.get("cout_unitaire")?,
        montant: r.get("montant")?,
        tva: r.get("tva")?,
        avancement: r.get("avancement")?,
        total_ht: r.get("total_ht")?,
        ligne_source_id: r.get("ligne_source_id")?,
        ligne_pilote_id: r.get("ligne_pilote_id")?,
        document_deduit_id: r.get("document_deduit_id")?,
        compte_vente: r.get("compte_vente")?,
        rattachement: r.get("rattachement")?,
        ligne_rattachee_id: r.get("ligne_rattachee_id")?,
        configuration: r.get::<_, Option<String>>("configuration")?.and_then(|t| serde_json::from_str(&t).ok()),
    })
}

fn liens_du_document(conn: &Connection, type_document: TypeDocument, id: i64) -> Resultat<Vec<LienDocument>> {
    let moi = RefDocument::new(type_document.as_str(), id);
    let mut liste = Vec::new();
    for (sens, refs) in [("source", liens::sources(conn, &moi)?), ("suite", liens::cibles(conn, &moi)?)] {
        for r in refs {
            let sql = format!(
                "SELECT d.type, d.numero, d.date, d.etat, d.total_ttc, d.etat = 'emis' AND NOT {}
                   FROM documents_vente d WHERE d.id = ?1",
                facturation::non_annulee_sql("d")
            );
            let trouve = conn
                .query_row(&sql, [r.id], |x| {
                    Ok((x.get::<_, TypeDocument>(0)?, x.get(1)?, x.get(2)?, x.get(3)?, x.get(4)?, x.get(5)?))
                })
                .optional()?;
            if let Some((type_document, numero, date, etat, total_ttc, annulee)) = trouve {
                liste.push(LienDocument { sens, type_document, id: r.id, numero, date, etat, total_ttc, annulee });
            }
        }
    }
    Ok(liste)
}

pub fn lire(conn: &Connection, id: i64) -> Resultat<DocumentDetail> {
    let sql = format!(
        "SELECT d.*, trim(coalesce(m.prenom || ' ', '') || m.nom) AS lib_commercial, t.nom AS lib_tarif,
                k.nom AS lib_categorie, d.type = 'facture' AND d.etat = 'emis' AND NOT {} AS annulee
           FROM documents_vente d
           LEFT JOIN commerciaux m ON m.id = d.commercial_id
           LEFT JOIN tarifs t ON t.id = d.tarif_id
           LEFT JOIN categories_comptables k ON k.id = d.categorie_comptable_id
          WHERE d.id = ?1",
        facturation::non_annulee_sql("d")
    );
    let mut d = conn
        .query_row(
            &sql,
            [id],
            |r| {
                let mentions: Option<String> = r.get("mentions")?;
                let type_remise: String = r.get("remise_type")?;
                let client_type: String = r.get("client_type")?;
                Ok(DocumentDetail {
                    id: r.get("id")?,
                    type_document: r.get("type")?,
                    nature: r.get("nature")?,
                    numero: r.get("numero")?,
                    date: r.get("date")?,
                    etat: r.get("etat")?,
                    etat_affiche: String::new(),
                    client_id: r.get("client_id")?,
                    client_code: r.get("client_code")?,
                    client_nom: r.get("client_nom")?,
                    client_type: serde_json::from_value(Value::String(client_type)).unwrap_or_default(),
                    client_siret: r.get("client_siret")?,
                    client_tva: r.get("client_tva")?,
                    client_pays: r.get("client_pays")?,
                    client_identifiant: r.get("client_identifiant")?,
                    adresse_facturation_id: r.get("adresse_facturation_id")?,
                    adresse_facturation: r.get("adresse_facturation")?,
                    adresse_chantier_id: r.get("adresse_chantier_id")?,
                    adresse_chantier: r.get("adresse_chantier")?,
                    contact_id: r.get("contact_id")?,
                    contact: r.get("contact")?,
                    objet: r.get("objet")?,
                    reference_client: r.get("reference_client")?,
                    commercial_id: r.get("commercial_id")?,
                    tarif_id: r.get("tarif_id")?,
                    categorie_comptable_id: r.get("categorie_comptable_id")?,
                    taux_tva_defaut_id: r.get("taux_tva_defaut_id")?,
                    condition_paiement_id: r.get("condition_paiement_id")?,
                    condition_paiement: r.get("condition_paiement")?,
                    date_echeance: r.get("date_echeance")?,
                    date_validite: r.get("date_validite")?,
                    date_debut_travaux: r.get("date_debut_travaux")?,
                    duree_travaux: r.get("duree_travaux")?,
                    date_livraison: r.get("date_livraison")?,
                    hors_etablissement: r.get("hors_etablissement")?,
                    gestion_dechets: r.get("gestion_dechets")?,
                    acompte_pourcent: r.get("acompte_pourcent")?,
                    date_acceptation: r.get("date_acceptation")?,
                    motif_refus: r.get("motif_refus")?,
                    remise_globale: remise_globale(&type_remise, r.get("remise_valeur")?),
                    retenue_pourcent: r.get("retenue_pourcent")?,
                    date_echeance_retenue: r.get("date_echeance_retenue")?,
                    categorie_operation: r.get("categorie_operation")?,
                    acompte_montant_ttc: r.get("acompte_montant_ttc")?,
                    situation_numero: r.get("situation_numero")?,
                    contrat_id: r.get("contrat_id")?,
                    facture_origine_id: r.get("facture_origine_id")?,
                    nature_avoir: r.get("nature_avoir")?,
                    annulee: r.get("annulee")?,
                    introduction: r.get("introduction")?,
                    pied: r.get("pied")?,
                    notes_internes: r.get("notes_internes")?,
                    langue: r.get("langue")?,
                    lignes: Vec::new(),
                    tva: Vec::new(),
                    totaux: Totaux {
                        total_brut_ht: r.get("total_brut_ht")?,
                        remise_ht: r.get("remise_ht")?,
                        total_deductions_ht: r.get("total_deductions_ht")?,
                        total_ht: r.get("total_ht")?,
                        total_tva: r.get("total_tva")?,
                        total_ttc: r.get("total_ttc")?,
                        retenue_garantie: r.get("retenue_garantie")?,
                        net_a_payer: r.get("net_a_payer")?,
                        total_cout: r.get("total_cout")?,
                        marge: 0,
                        eco_contribution_ht: 0,
                        eco_contribution_ttc: 0,
                    },
                    mentions_figees: mentions.is_some(),
                    mentions: mentions.and_then(|m| serde_json::from_str::<Vec<Mention>>(&m).ok()).unwrap_or_default(),
                    avertissements: Vec::new(),
                    blocages: Vec::new(),
                    actions: Vec::new(),
                    liens: Vec::new(),
                    suivi: Vec::new(),
                    livraison: None,
                    facturation: Vec::new(),
                    libelles: LibellesDocument {
                        commercial: r.get::<_, Option<String>>("lib_commercial")?.filter(|s| !s.is_empty()),
                        tarif: r.get("lib_tarif")?,
                        categorie_comptable: r.get("lib_categorie")?,
                    },
                    paiement: None,
                    credit: None,
                    acomptes_recus: Vec::new(),
                    circuit: None,
                    plateforme: None,
                    emis_le: r.get("emis_le")?,
                    cree_le: r.get("cree_le")?,
                    modifie_le: r.get("modifie_le")?,
                })
            },
        )
        .optional()?
        .ok_or_else(|| AppError::validation("id", tr!("Document introuvable.")))?;

    let mut stmt = conn.prepare("SELECT * FROM documents_vente_lignes WHERE document_id = ?1 ORDER BY ordre, id")?;
    d.lignes = stmt.query_map([id], ligne)?.collect::<rusqlite::Result<Vec<_>>>()?;
    let mut stmt = conn.prepare(
        "SELECT taux_tva_id, taux_tva, libelle, base_ht, remise, deduction_ht, deduction_tva, net_ht, tva
           FROM documents_vente_tva WHERE document_id = ?1 ORDER BY ordre",
    )?;
    d.tva = stmt
        .query_map([id], |r| {
            Ok(LigneTva {
                taux_tva_id: r.get(0)?,
                taux_tva: r.get(1)?,
                libelle: r.get(2)?,
                base_ht: r.get(3)?,
                remise: r.get(4)?,
                deduction_ht: r.get(5)?,
                deduction_tva: r.get(6)?,
                net_ht: r.get(7)?,
                tva: r.get(8)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    d.totaux.marge = d.totaux.total_ht - d.totaux.total_cout;
    // « dont éco-contribution » : HT des lignes d'éco-contribution, TTC avec la TVA de chaque taux.
    let mut eco_par_taux: Vec<(i64, i64)> = Vec::new();
    for l in d.lignes.iter().filter(|l| l.rattachement == Some(Rattachement::EcoContribution)) {
        let ht = l.total_ht.unwrap_or(0);
        match eco_par_taux.iter_mut().find(|(t, _)| *t == l.taux_tva) {
            Some((_, total)) => *total += ht,
            None => eco_par_taux.push((l.taux_tva, ht)),
        }
    }
    d.totaux.eco_contribution_ht = eco_par_taux.iter().map(|(_, ht)| ht).sum();
    d.totaux.eco_contribution_ttc =
        d.totaux.eco_contribution_ht + eco_par_taux.iter().map(|(t, ht)| calcul::pourcentage_de(*ht, *t)).sum::<i64>();
    d.etat_affiche = etats::etat_affiche(d.type_document, d.etat, d.date_validite.as_deref(), &aujourd_hui(), d.annulee).to_string();
    d.liens = liens_du_document(conn, d.type_document, id)?;
    d.suivi = match d.type_document {
        TypeDocument::CommandeClient => suivi::de_la_commande(conn, id)?,
        TypeDocument::BonLivraison => suivi::du_bon(conn, id)?,
        _ => Vec::new(),
    };
    if d.type_document == TypeDocument::CommandeClient {
        d.livraison = Some(suivi::etat_livraison(&d.suivi));
        let contrat = facturation::du_contrat(conn, id, None)?;
        for s in &mut d.suivi {
            s.facturee = contrat.ligne(s.ligne_id).is_some_and(|c| c.qte_emise + c.qte_brouillon > 0 || c.ht_emis + c.ht_brouillon > 0);
        }
    }
    if matches!(d.type_document, TypeDocument::Facture | TypeDocument::Avoir) {
        d.facturation = facturation::suivi_document(conn, &d)?;
    }
    let suite_active = |l: &LienDocument| {
        l.sens == "suite" && !l.annulee && !(l.type_document == TypeDocument::CommandeClient && l.etat == Etat::Annulee)
    };
    let contrat = matches!((d.type_document, d.etat), (TypeDocument::Devis, Etat::EnAttente | Etat::Accepte))
        || (d.type_document == TypeDocument::CommandeClient && matches!(d.etat, Etat::EnCours | Etat::Cloturee));
    let resume = if contrat {
        let e = facturation::du_contrat(conn, id, None)?;
        Some(etats::ResumeFacturation { mode: e.mode, a_facturer: e.a_facturer(), solde_existant: e.solde_existant })
    } else {
        None
    };
    let a_crediter = d.type_document == TypeDocument::Facture
        && d.etat == Etat::Emis
        && !conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM documents_vente WHERE facture_origine_id = ?1 AND nature_avoir = 'annulation')",
            [id],
            |r| r.get::<_, bool>(0),
        )?;
    // Phase 6 : paiement d'une facture émise, crédit d'un avoir, acomptes reçus sur un contrat.
    match (d.type_document, d.etat) {
        (TypeDocument::Facture, Etat::Emis) if !d.annulee => d.paiement = Some(reglements::statut::paiement_facture(conn, id)?),
        (TypeDocument::Avoir, Etat::Emis) => d.credit = Some(reglements::statut::credit_avoir(conn, id)?),
        (TypeDocument::Devis | TypeDocument::CommandeClient, _) => d.acomptes_recus = reglements::statut::acomptes_recus(conn, id)?,
        _ => {}
    }
    // Phase 12 : plateforme agréée ou e-reporting.
    if matches!(d.type_document, TypeDocument::Facture | TypeDocument::Avoir) {
        let circuit = crate::pdp::circuit::circuit_document(conn, id)?;
        if circuit.par_plateforme() && d.etat == Etat::Emis {
            d.plateforme = Some(crate::pdp::circuit::etat_plateforme(conn, id)?);
        }
        d.circuit = Some(circuit);
    }
    let contexte = Contexte {
        a_encaisser: d.paiement.as_ref().is_some_and(|p| p.reste > 0),
        a_des_suites: d.liens.iter().any(|l| l.sens == "suite"),
        suites_actives: d.liens.iter().any(suite_active),
        commande_active: d
            .liens
            .iter()
            .any(|l| l.sens == "suite" && l.type_document == TypeDocument::CommandeClient && l.etat != Etat::Annulee),
        a_livrer: d.suivi.iter().any(|s| s.livrable && s.disponible > 0),
        facturee: d.liens.iter().any(|l| suite_active(l) && l.type_document == TypeDocument::Facture),
        facturation: resume,
        annulee: d.annulee,
        a_crediter,
        avoir_interne: d.plateforme == Some(crate::pdp::circuit::EtatPlateforme::AvoirInterne),
    };
    d.actions = etats::actions(d.type_document, d.etat, &contexte);

    let modifiable = etats::modifiable(d.type_document, d.etat);
    if !d.mentions_figees || modifiable {
        let calculees = if d.type_document.a_des_mentions() {
            mentions_du_document(conn, &d)?
        } else {
            MentionsCalculees::default()
        };
        if !d.mentions_figees {
            d.mentions = calculees.mentions;
        }
        if modifiable {
            d.avertissements = calculees.avertissements;
            let client: Option<(bool, Option<String>, Option<String>)> = conn
                .query_row("SELECT bloque, motif_blocage, alerte FROM clients WHERE id = ?1", [d.client_id], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                })
                .optional()?;
            if let Some((bloque, motif, alerte)) = client {
                if bloque {
                    let message = match motif {
                        Some(motif) => tr!("Client bloqué : {motif}.", motif = motif),
                        None => tr!("Client bloqué."),
                    };
                    d.avertissements.insert(0, message);
                }
                if let Some(alerte) = alerte {
                    d.avertissements.insert(0, tr!("Client : {alerte}", alerte = alerte));
                }
            }
            // Article « Prix sur demande » laissé à 0 € : le prix est à indiquer (non bloquant).
            if d.lignes.iter().any(|l| l.type_ligne == TypeLigne::Article && l.prix_unitaire == 0) {
                let mut catalogue = crate::catalogue::evaluation::Catalogue::charger(conn)?;
                let ids: Vec<i64> = d.lignes.iter().filter_map(|l| l.article_id).collect();
                catalogue.ajouter_fournisseurs(conn, &ids)?;
                for (i, l) in d.lignes.iter().enumerate() {
                    // Une ligne configurée suit sa copie (un sous-produit sans prix rend toute la
                    // configuration « sur demande », audit), les autres l'article du catalogue.
                    let copie_sur_demande = l.configuration.as_ref().and_then(|c| c.get("surDemande")).and_then(serde_json::Value::as_bool);
                    let sur_demande = l.type_ligne == TypeLigne::Article
                        && l.prix_unitaire == 0
                        && l.rattachement != Some(Rattachement::QuantiteOfferte)
                        && copie_sur_demande.unwrap_or_else(|| l.article_id.and_then(|a| catalogue.evaluer(a).ok()).is_some_and(|e| e.sur_demande));
                    if sur_demande {
                        d.avertissements.push(tr!("Ligne {numero} : prix sur demande, à indiquer.", numero = i + 1));
                    }
                }
            }
            // Règles de validation des devis (étape C7b) : blocages et points d'attention.
            if d.type_document == TypeDocument::Devis {
                let c = super::controles::controler(conn, &d)?;
                d.blocages = c.blocages;
                d.avertissements.extend(c.avertissements);
            }
        }
    }
    Ok(d)
}

/// Devis d'origine d'une facture (directement, par la commande, ou par les bons de livraison) :
/// numéro, date et taux réduits certifiés par le client (mentions figées du devis).
fn devis_certifie(conn: &Connection, d: &DocumentDetail) -> Resultat<Option<(String, String, Vec<i64>)>> {
    let pilote = d.lignes.iter().find_map(|l| l.ligne_pilote_id);
    let commande_ou_devis: Option<i64> = match (d.contrat_id, pilote) {
        (Some(c), _) => Some(c),
        (None, Some(p)) => conn.query_row("SELECT document_id FROM documents_vente_lignes WHERE id = ?1", [p], |r| r.get(0)).optional()?,
        _ => None,
    };
    let Some(mut id) = commande_ou_devis else { return Ok(None) };
    let type_document: TypeDocument = conn.query_row("SELECT type FROM documents_vente WHERE id = ?1", [id], |r| r.get(0))?;
    if type_document == TypeDocument::CommandeClient {
        let devis: Option<i64> = conn
            .query_row(
                "SELECT source_id FROM liens_documents WHERE cible_type = 'commande_client' AND cible_id = ?1 AND source_type = 'devis'",
                [id],
                |r| r.get(0),
            )
            .optional()?;
        match devis {
            Some(devis) => id = devis,
            None => return Ok(None),
        }
    }
    let (numero, date, mentions): (Option<String>, String, Option<String>) =
        conn.query_row("SELECT numero, date, mentions FROM documents_vente WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    let mentions: Vec<Mention> = mentions.and_then(|m| serde_json::from_str(&m).ok()).unwrap_or_default();
    let taux: Vec<i64> = [("certification_tva_10", 1000), ("certification_tva_5_5", 550)]
        .into_iter()
        .filter(|(code, _)| mentions.iter().any(|m| m.code == *code))
        .map(|(_, t)| t)
        .collect();
    Ok(Some((numero.unwrap_or_default(), date, taux)))
}

/// Ce que les mentions d'une facture ou d'un avoir doivent savoir.
fn contexte_facture(conn: &Connection, d: &DocumentDetail) -> Resultat<mentions::ContexteFacture> {
    let contrat: Option<(TypeDocument, String)> = match d.contrat_id {
        Some(id) => conn
            .query_row("SELECT type, numero FROM documents_vente WHERE id = ?1", [id], |r| {
                let t: TypeDocument = r.get(0)?;
                let n: Option<String> = r.get(1)?;
                Ok((t, n.unwrap_or_default()))
            })
            .optional()?,
        None => None,
    };
    let mut acomptes: Vec<(String, String, i64)> = Vec::new();
    let mut deduits: Vec<i64> = Vec::new();
    for l in d.lignes.iter().filter(|l| l.type_ligne == TypeLigne::Deduction) {
        let Some(f) = l.document_deduit_id else { continue };
        let ttc = -(l.montant.unwrap_or(0) + l.tva.unwrap_or(0));
        match deduits.iter().position(|x| *x == f) {
            Some(i) => acomptes[i].2 += ttc,
            None => {
                let (numero, date): (Option<String>, String) =
                    conn.query_row("SELECT numero, date FROM documents_vente WHERE id = ?1", [f], |r| Ok((r.get(0)?, r.get(1)?)))?;
                deduits.push(f);
                acomptes.push((numero.unwrap_or_default(), date, ttc));
            }
        }
    }
    let situation = d.situation_numero.map(|n| {
        let (cumul, marche) = d.lignes.iter().filter_map(|l| {
            let suivi = d.facturation.iter().find(|s| s.ligne_id == l.id)?;
            Some((calcul::pourcentage_de(suivi.reference, l.avancement?), suivi.reference))
        })
        .fold((0i64, 0i64), |(a, b), (x, y)| (a + x, b + y));
        let global = if marche > 0 { diviser_arrondi(cumul as i128 * 10_000, marche as i128) as i64 } else { 0 };
        (n, global)
    });
    let retenue = (d.totaux.retenue_garantie != 0).then(|| {
        (d.retenue_pourcent, d.totaux.retenue_garantie, d.date_echeance_retenue.clone().or_else(|| super::emission::liberation_retenue(&d.date)))
    });
    let certifie = if d.type_document == TypeDocument::Facture { devis_certifie(conn, d)? } else { None };
    let facture_origine = match d.facture_origine_id {
        Some(f) => conn
            .query_row("SELECT numero, date FROM documents_vente WHERE id = ?1", [f], |r| {
                Ok((r.get::<_, Option<String>>(0)?.unwrap_or_default(), r.get(1)?))
            })
            .optional()?,
        None => None,
    };
    Ok(mentions::ContexteFacture {
        nature: d.nature,
        avoir: d.type_document == TypeDocument::Avoir,
        date: d.date.clone(),
        date_echeance: match &d.date_echeance {
            Some(e) => Some(e.clone()),
            None => super::emission::echeance(conn, d.condition_paiement_id, &d.date)?,
        },
        date_livraison: d.date_livraison.clone(),
        client_siret: d.client_siret.clone(),
        client_tva: d.client_tva.clone(),
        client_identifiant: d.client_identifiant.clone(),
        adresse_facturation: d.adresse_facturation.clone(),
        adresse_livraison: d.adresse_chantier.clone(),
        categorie_operation: super::emission::categorie_operation(conn, d)?,
        contrat,
        acompte_pourcent: d.acompte_pourcent.filter(|_| d.nature == NatureFacture::Acompte),
        acomptes_deduits: acomptes,
        situation,
        retenue,
        taux_certifies: certifie.as_ref().map(|c| c.2.clone()).unwrap_or_default(),
        devis_certifie: certifie.map(|(n, date, _)| (n, date)),
        facture_origine,
    })
}

/// Mentions d'un document d'après les réglages actuels.
pub(crate) fn mentions_du_document(conn: &Connection, d: &DocumentDetail) -> Resultat<MentionsCalculees> {
    let s = societe::lire(conn)?;
    // Textes des Préférences, mentions de TVA et de catégorie : dans la langue du document.
    let parametres = documents::lire_dans(conn, d.langue)?;
    let taux = prix::taux_connus(conn)?;
    let mut utilises: Vec<TauxUtilise> = Vec::new();
    for l in d.lignes.iter().filter(|l| l.type_ligne.a_un_montant()) {
        let mention = l
            .taux_tva_id
            .and_then(|id| taux.get(&id).and_then(|t| textes::traduit_option(conn, "taux_tva", id, "mention", d.langue, t.mention.as_deref())));
        let t = TauxUtilise { taux: l.taux_tva, mention };
        if !utilises.contains(&t) {
            utilises.push(t);
        }
    }
    let categorie_mention: Option<String> = match d.categorie_comptable_id {
        Some(id) => conn
            .query_row("SELECT mention FROM categories_comptables WHERE id = ?1", [id], |r| r.get::<_, Option<String>>(0))
            .optional()?
            .flatten()
            .map(|m| textes::traduit(conn, "categories_comptables", id, "mention", d.langue, &m)),
        None => None,
    };
    let contexte = mentions::Contexte {
        langue: d.langue,
        type_document: d.type_document,
        date: Some(d.date.as_str()),
        societe: &s,
        parametres: &parametres,
        client_type: d.client_type,
        categorie_mention: categorie_mention.as_deref(),
        taux: &utilises,
        total_ttc: d.totaux.total_ttc,
        date_validite: d.date_validite.as_deref(),
        date_debut_travaux: d.date_debut_travaux.as_deref(),
        duree_travaux: d.duree_travaux.as_deref(),
        adresse_chantier: d.adresse_chantier.as_deref(),
        gestion_dechets: d.gestion_dechets.as_deref(),
        acompte_pourcent: d.acompte_pourcent,
        hors_etablissement: d.hors_etablissement,
    };
    if !matches!(d.type_document, TypeDocument::Facture | TypeDocument::Avoir) {
        return Ok(mentions::calculer(&contexte));
    }
    let mut calculees = mentions::calculer_facture(&contexte, &contexte_facture(conn, d)?);
    // Points d'attention d'une facture en brouillon.
    if d.etat == Etat::Brouillon {
        let manquantes: Vec<String> = societe::mentions_manquantes(&s)
            .into_iter()
            .filter(|m| matches!(m.champ, "raisonSociale" | "adresseLigne1" | "siret" | "tvaIntracom"))
            .map(|m| m.libelle)
            .collect();
        if !manquantes.is_empty() {
            calculees.avertissements.push(tr!("Fiche de l'entreprise incomplète : {champs}.", champs = manquantes.join(", ")));
        }
        if d.adresse_facturation.is_none() {
            calculees.avertissements.push(tr!("Le client n'a pas d'adresse de facturation."));
        }
        let circuit = crate::pdp::circuit::circuit_document(conn, d.id)?;
        if circuit.par_plateforme() && crate::pdp::model::extraire_siren(d.client_siret.as_deref()).is_none() {
            calculees.avertissements.push(tr!("SIRET du client non renseigné : le SIREN du client est obligatoire pour émettre cette facture."));
        } else if circuit != crate::pdp::circuit::Circuit::International
            && d.client_type != crate::clients::model::TypeClient::Particulier
            && d.client_siret.is_none()
        {
            // Client français seulement : à l'étranger, le SIRET n'existe pas.
            calculees.avertissements.push(tr!("SIRET du client non renseigné (SIREN obligatoire sur les factures)."));
        }
        if d.client_tva.is_none() && matches!(crate::pdp::circuit::categorie_tva_document(conn, d.id)?.as_deref(), Some("K" | "AE")) {
            calculees.avertissements.push(tr!(
                "N° de TVA du client non renseigné : il est obligatoire sur une facture en autoliquidation ou pour une livraison intracommunautaire."
            ));
        }
        if d.type_document == TypeDocument::Facture {
            let encours_max: Option<i64> =
                conn.query_row("SELECT encours_max FROM clients WHERE id = ?1", [d.client_id], |r| r.get(0)).optional()?.flatten();
            if let Some(max) = encours_max {
                let encours = reglements::statut::encours(conn, d.client_id)? + d.totaux.total_ttc;
                if encours > max {
                    calculees.avertissements.push(tr!(
                        "Encours du client après cette facture : {encours} pour un plafond de {plafond}.",
                        encours = crate::commun::format::euros(crate::i18n::langue_interface(), encours),
                        plafond = crate::commun::format::euros(crate::i18n::langue_interface(), max)
                    ));
                }
            }
            if let Some(contrat) = d.contrat_id {
                let e = facturation::du_contrat(conn, contrat, Some(d.id))?;
                let a_deduire: Vec<String> = e.acomptes_a_deduire().map(|a| a.numero.clone()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
                let deduit = d.lignes.iter().any(|l| l.type_ligne == TypeLigne::Deduction);
                if !a_deduire.is_empty() && !deduit && d.nature != NatureFacture::Acompte {
                    calculees.avertissements.push(tr!(
                        "Acomptes à déduire sur la facture finale du contrat : {acomptes}.",
                        acomptes = a_deduire.join(", ")
                    ));
                }
            }
        }
        // Ce que la facture électronique refuserait à l'émission (dès qu'il y a des lignes chiffrées).
        if d.lignes.iter().any(|l| l.type_ligne.a_un_montant()) {
            for a in facturx::avertissements(conn, d, &emetteur::actuel(conn)?) {
                if !calculees.avertissements.contains(&a) {
                    calculees.avertissements.push(a);
                }
            }
        }
    }
    Ok(calculees)
}

pub fn lister(conn: &Connection, type_document: TypeDocument) -> Resultat<Vec<DocumentResume>> {
    let aujourd_hui = aujourd_hui();
    let livraisons = if type_document == TypeDocument::CommandeClient {
        suivi::etats_des_commandes(conn)?
    } else {
        HashMap::new()
    };
    let paiements = if type_document == TypeDocument::Facture { reglements::statut::paiements_factures(conn)? } else { HashMap::new() };
    let factures = matches!(type_document, TypeDocument::Facture | TypeDocument::Avoir);
    let plateforme = if factures { crate::pdp::circuit::etats_plateforme(conn)? } else { HashMap::new() };
    let sql = format!(
        "SELECT d.id, d.type, d.nature, d.numero, d.date, d.etat, d.client_id, d.client_code, d.client_nom, d.objet,
                trim(coalesce(m.prenom || ' ', '') || m.nom), d.date_validite, d.date_echeance,
                d.total_ht, d.total_ttc, d.net_a_payer, d.cree_le, d.date_livraison,
                EXISTS (SELECT 1 FROM liens_documents l WHERE l.source_type = d.type AND l.source_id = d.id),
                (SELECT s.numero FROM liens_documents l JOIN documents_vente s ON s.id = l.source_id
                  WHERE l.cible_type = d.type AND l.cible_id = d.id ORDER BY l.id LIMIT 1),
                d.situation_numero, d.nature_avoir,
                d.type = 'facture' AND d.etat = 'emis' AND NOT {non_annulee},
                d.etat = 'brouillon' AND EXISTS (SELECT 1 FROM echeances_facturation e WHERE e.facture_id = d.id),
                d.client_type, d.client_tva, d.adresse_facturation_detail, cc.categorie_tva, d.client_pays
           FROM documents_vente d
           LEFT JOIN commerciaux m ON m.id = d.commercial_id
           LEFT JOIN categories_comptables cc ON cc.id = d.categorie_comptable_id
          WHERE d.type = ?1
          ORDER BY d.date DESC, d.id DESC",
        non_annulee = facturation::non_annulee_sql("d"),
    );
    let mut stmt = conn.prepare(&sql)?;
    let liste = stmt
        .query_map([type_document], |r| {
            let type_document: TypeDocument = r.get(1)?;
            let etat: Etat = r.get(5)?;
            let date_validite: Option<String> = r.get(11)?;
            let id: i64 = r.get(0)?;
            let annulee: bool = r.get(22)?;
            // Sans le suivi des livraisons : suffisant pour les actions proposées dans la liste.
            let actions = etats::actions(type_document, etat, &Contexte { a_des_suites: r.get(18)?, ..Default::default() });
            let circuit = if factures {
                let adresse: Option<String> = r.get(26)?;
                let (tva, categorie): (Option<String>, Option<String>) = (r.get(25)?, r.get(27)?);
                let client_pays: Option<String> = r.get(28)?;
                let pays = crate::pdp::circuit::pays_document(adresse.as_deref(), client_pays.as_deref());
                Some(crate::pdp::circuit::circuit(r.get(24)?, tva.as_deref(), pays.as_deref(), categorie.as_deref()))
            } else {
                None
            };
            let etat_plateforme = (circuit.is_some_and(|c| c.par_plateforme()) && etat == Etat::Emis)
                .then(|| plateforme.get(&id).copied().unwrap_or(crate::pdp::circuit::EtatPlateforme::NonTransmise));
            Ok(DocumentResume {
                circuit,
                plateforme: etat_plateforme,
                livraison: (type_document == TypeDocument::CommandeClient)
                    .then(|| livraisons.get(&id).copied().unwrap_or(EtatLivraison::SansObjet)),
                origine: r.get(19)?,
                situation_numero: r.get(20)?,
                nature_avoir: r.get(21)?,
                // Facture émise sans échéance (tout déduit) : payée.
                paiement: (type_document == TypeDocument::Facture && etat == Etat::Emis && !annulee).then(|| {
                    paiements.get(&id).cloned().unwrap_or(crate::reglements::model::PaiementResume {
                        regle: 0,
                        reste: 0,
                        etat: crate::reglements::model::EtatPaiement::Payee,
                        jours_retard: 0,
                    })
                }),
                annulee,
                previsionnelle: r.get(23)?,
                modifiable: etats::modifiable(type_document, etat),
                supprimable: actions.contains(&Action::Supprimer),
                dupliquable: actions.contains(&Action::Dupliquer),
                date_livraison: r.get(17)?,
                id,
                type_document,
                nature: r.get::<_, NatureFacture>(2)?,
                numero: r.get(3)?,
                date: r.get(4)?,
                etat,
                etat_affiche: etats::etat_affiche(type_document, etat, date_validite.as_deref(), &aujourd_hui, annulee).into(),
                client_id: r.get(6)?,
                client_code: r.get(7)?,
                client_nom: r.get(8)?,
                objet: r.get(9)?,
                commercial: r.get::<_, Option<String>>(10)?.filter(|s| !s.is_empty()),
                date_validite,
                date_echeance: r.get(12)?,
                total_ht: r.get(13)?,
                total_ttc: r.get(14)?,
                net_a_payer: r.get(15)?,
                cree_le: r.get(16)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(liste)
}

// ---------------------------------------------------------------------------
// Suppression, états, duplication
// ---------------------------------------------------------------------------

pub fn supprimer(conn: &mut Connection, id: i64) -> Resultat<()> {
    let tx = conn.transaction()?;
    let d = lire(&tx, id)?;
    if !d.actions.contains(&Action::Supprimer) {
        return erreur(
            "id",
            if d.liens.iter().any(|l| l.sens == "suite") {
                deja_repris(d.type_document)
            } else {
                non_supprimable(d.type_document)
            },
        );
    }
    // Un acompte reçu (même annulé depuis) reste rattaché au devis ou à la commande : les
    // règlements ne se suppriment pas.
    let acompte: Option<String> = tx
        .query_row("SELECT numero FROM reglements_clients WHERE document_lie_id = ?1 ORDER BY id LIMIT 1", [id], |r| r.get(0))
        .optional()?;
    if let Some(numero) = acompte {
        return erreur("id", tr!("Un acompte a été reçu sur ce document (règlement {numero}) : il ne se supprime pas.", numero = numero));
    }
    let t = d.type_document.as_str();
    tx.execute(
        "DELETE FROM liens_documents WHERE (source_type = ?1 AND source_id = ?2) OR (cible_type = ?1 AND cible_id = ?2)",
        params![t, id],
    )?;
    tx.execute("DELETE FROM documents_vente WHERE id = ?1", [id])?;
    audit::tracer(&tx, t, id, ActionAudit::Suppression, Some(&json!({ "numero": d.numero, "client": d.client_nom })))?;
    // Une facture ou un avoir en brouillon (sans numéro) supprimé : tracé au journal scellé.
    if matches!(d.type_document, TypeDocument::Facture | TypeDocument::Avoir) {
        crate::conformite::scellement::sceller(
            &tx,
            "brouillon_supprime",
            Some(("document_vente", id)),
            json!({ "type": t, "client": d.client_code, "totalTtc": d.totaux.total_ttc }),
        )?;
    }
    if d.type_document == TypeDocument::Facture {
        if let Some(contrat) = d.contrat_id {
            facturation::actualiser_brouillons(&tx, contrat)?;
        }
    }
    tx.commit()?;
    Ok(())
}

pub fn changer_etat(conn: &mut Connection, id: i64, action: Action, details: DetailsTransition) -> Resultat<DocumentDetail> {
    let tx = conn.transaction()?;
    let d = lire(&tx, id)?;
    let nouvel = match etats::transition(d.type_document, d.etat, action) {
        Some(e) if d.actions.contains(&action) => e,
        _ => return erreur("action", tr!("Cette action n'est pas possible dans l'état actuel du document.")),
    };
    match action {
        Action::Finaliser => {
            let (bloque, motif): (bool, Option<String>) =
                tx.query_row("SELECT bloque, motif_blocage FROM clients WHERE id = ?1", [d.client_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
            if bloque {
                let message = match motif {
                    Some(motif) => tr!("Ce client est bloqué ({motif}) : le devis ne peut pas être finalisé.", motif = motif),
                    None => tr!("Ce client est bloqué : le devis ne peut pas être finalisé."),
                };
                return erreur("clientId", message);
            }
            if !d.lignes.iter().any(|l| l.type_ligne.a_un_montant()) {
                return erreur("lignes", tr!("Ajoutez au moins une ligne chiffrée avant de finaliser."));
            }
            // Règles de validation des devis (étape C7b).
            if !d.blocages.is_empty() {
                return erreur("regles", tr!("Le devis ne peut pas être finalisé : {raisons}", raisons = d.blocages.join(" ; ")));
            }
            tx.execute("UPDATE documents_vente SET etat = ?1 WHERE id = ?2", params![nouvel, id])?;
            figer(&tx, &d)?;
        }
        Action::Accepter => {
            let date = texte(details.date).unwrap_or_else(aujourd_hui);
            if !validation::date_valide(&date) {
                return erreur("date", tr!("Date d'acceptation invalide."));
            }
            if date < d.date || date > aujourd_hui() {
                return erreur("date", tr!("La date d'acceptation va de la date du devis à aujourd'hui."));
            }
            tx.execute("UPDATE documents_vente SET etat = ?1, date_acceptation = ?2 WHERE id = ?3", params![nouvel, date, id])?;
        }
        Action::Refuser => {
            tx.execute("UPDATE documents_vente SET etat = ?1, motif_refus = ?2 WHERE id = ?3", params![nouvel, texte(details.motif), id])?;
        }
        Action::Reouvrir if d.type_document == TypeDocument::Devis => {
            tx.execute(
                "UPDATE documents_vente SET etat = ?1, date_acceptation = NULL, motif_refus = NULL,
                        mentions = CASE WHEN ?1 = 'en_cours' THEN NULL ELSE mentions END,
                        emetteur = CASE WHEN ?1 = 'en_cours' THEN NULL ELSE emetteur END,
                        emis_le = CASE WHEN ?1 = 'en_cours' THEN NULL ELSE emis_le END
                  WHERE id = ?2",
                params![nouvel, id],
            )?;
        }
        Action::Reouvrir => {
            if d.etat == Etat::Annulee {
                // Le devis d'origine a pu recevoir une autre commande entre-temps.
                for devis in d.liens.iter().filter(|l| l.sens == "source" && l.type_document == TypeDocument::Devis) {
                    let autre: Option<String> = tx
                        .query_row(
                            "SELECT c.numero FROM liens_documents l JOIN documents_vente c ON c.id = l.cible_id
                              WHERE l.source_type = 'devis' AND l.source_id = ?1 AND l.cible_type = 'commande_client'
                                AND c.id <> ?2 AND c.etat <> 'annulee'",
                            params![devis.id, id],
                            |r| r.get(0),
                        )
                        .optional()?;
                    if let Some(numero) = autre {
                        return erreur(
                            "action",
                            tr!(
                                "Le devis {devis} a désormais une autre commande ({numero}) : cette commande ne peut pas être rouverte.",
                                devis = devis.numero.clone().unwrap_or_default(),
                                numero = numero
                            ),
                        );
                    }
                }
            }
            tx.execute("UPDATE documents_vente SET etat = ?1 WHERE id = ?2", params![nouvel, id])?;
        }
        Action::Cloturer => {
            if let Some(bon) = d.liens.iter().find(|l| l.sens == "suite" && l.type_document == TypeDocument::BonLivraison && l.etat == Etat::Brouillon) {
                return erreur(
                    "action",
                    tr!(
                        "Le bon de livraison {numero} est en préparation : validez-le ou supprimez-le avant de clôturer la commande.",
                        numero = bon.numero.clone().unwrap_or_default()
                    ),
                );
            }
            tx.execute("UPDATE documents_vente SET etat = ?1 WHERE id = ?2", params![nouvel, id])?;
        }
        Action::Annuler => {
            tx.execute("UPDATE documents_vente SET etat = ?1 WHERE id = ?2", params![nouvel, id])?;
        }
        Action::Valider => {
            let (bloque, motif): (bool, Option<String>) =
                tx.query_row("SELECT bloque, motif_blocage FROM clients WHERE id = ?1", [d.client_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
            if bloque {
                let message = match motif {
                    Some(motif) => tr!("Ce client est bloqué ({motif}) : la livraison ne peut pas être validée.", motif = motif),
                    None => tr!("Ce client est bloqué : la livraison ne peut pas être validée."),
                };
                return erreur("clientId", message);
            }
            if !d.lignes.iter().any(|l| l.type_ligne.a_un_montant() && l.quantite > 0) {
                return erreur("lignes", tr!("Ajoutez au moins une ligne avec une quantité livrée."));
            }
            if d.suivi.iter().any(|s| s.livrable && s.disponible < 0) {
                return erreur("lignes", tr!("Une quantité dépasse ce qui reste à livrer sur la commande."));
            }
            verifier_commande_en_cours(&d)?;
            tx.execute("UPDATE documents_vente SET etat = ?1 WHERE id = ?2", params![nouvel, id])?;
        }
        Action::Devalider => {
            verifier_commande_en_cours(&d)?;
            tx.execute("UPDATE documents_vente SET etat = ?1 WHERE id = ?2", params![nouvel, id])?;
        }
        _ => return erreur("action", tr!("Action inconnue.")),
    }
    tx.execute("UPDATE documents_vente SET modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?1", [id])?;
    let action_code = serde_json::to_value(action).map_err(json_err)?;
    audit::tracer(
        &tx,
        d.type_document.as_str(),
        id,
        ActionAudit::Validation,
        Some(&json!({ "action": action_code, "de": d.etat, "vers": nouvel, "numero": d.numero })),
    )?;
    tx.commit()?;
    lire(conn, id)
}

/// Un bon de livraison ne se valide ou ne se dévalide que si sa commande est en cours.
fn verifier_commande_en_cours(bon: &DocumentDetail) -> Resultat<()> {
    match bon.liens.iter().find(|l| l.sens == "source" && l.type_document == TypeDocument::CommandeClient) {
        Some(c) if c.etat != Etat::EnCours => erreur(
            "action",
            tr!("La commande {numero} est clôturée ou annulée : rouvrez-la d'abord.", numero = c.numero.clone().unwrap_or_default()),
        ),
        _ => Ok(()),
    }
}

pub fn dupliquer(conn: &mut Connection, id: i64) -> Resultat<DocumentDetail> {
    let source = lire(conn, id)?;
    if !source.actions.contains(&Action::Dupliquer) {
        return erreur("action", non_duplicable(source.type_document));
    }
    let saisie = nouveau(conn, source.type_document, None, Some(id))?;
    creer(conn, saisie)
}

