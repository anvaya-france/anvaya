//! Documents imprimés de la conformité (modèle `etat.typ`) : totaux d'une période, rapport de
//! vérification du journal scellé, attestation de l'éditeur avec son volet 2 prérempli.

use rusqlite::Connection;
use serde_json::{json, Value};

use super::periodes::TotauxPeriode;
use super::verification::{Gravite, Rapport};
use crate::commun::format;
use crate::error::Resultat;
use crate::i18n::{langue_interface, Langue};
use crate::impression::donnees::{emetteur_imprime, ligne_legale};
use crate::impression::emetteur;
use crate::impression::fichiers;
use crate::impression::pieces::PdfPiece;
use crate::reglements::impression::{colonne, rendre, Tableau};
use crate::tr;
use crate::ventes::repo::aujourd_hui;

/// Identité de l'éditeur d'anvaya, telle qu'elle figure sur l'attestation (docs/attestation-modele.md).
pub const EDITEUR: &str = "Andrei GACHE"; // i18n-ignorer : nom propre
/// « NOM Prénom », l'ordre du modèle officiel pour « Je soussigné ».
pub const EDITEUR_NOM_PRENOM: &str = "GACHE Andrei"; // i18n-ignorer : nom propre
pub const VILLE_EDITEUR: &str = "Nantes"; // i18n-ignorer : nom propre

fn euros(centimes: i64) -> String {
    format::euros_imprime(langue_interface(), centimes)
}

fn piece(conn: &Connection, langue: Langue, titre: &str, sous_titre: String, tableau: Tableau, notes: Vec<String>, filigrane: Option<String>, ident: &str, nom: &str) -> Resultat<PdfPiece> {
    let jour = aujourd_hui();
    let e = emetteur::actuel(conn)?;
    let d = json!({
        "rappel": titre,
        "filigrane": filigrane,
        "ligneLegale": ligne_legale(langue, &e),
        "emetteur": emetteur_imprime(langue, &e, None),
        "paysage": false,
        "titre": titre,
        "sousTitre": sous_titre,
        "tableau": serde_json::to_value(tableau).unwrap_or(Value::Null),
        "notes": notes,
    });
    let (octets, avertissements) = rendre(conn, "etat", d, ident, &jour, langue)?;
    Ok(PdfPiece { octets, nom: fichiers::nom_propre(nom), fige: false, avertissements, annee: jour.get(..4).unwrap_or("0000").to_string() })
}

/// Les totaux d'une période (écran Conformité), à remettre lors d'un contrôle.
pub fn pdf_totaux(conn: &Connection, t: &TotauxPeriode, libelle_moyen: impl Fn(&str) -> String) -> Resultat<PdfPiece> {
    let langue = langue_interface();
    let (du, au) = (format::date(langue, &t.du), format::date(langue, &t.au));
    let titre = tr!("Totaux du {du} au {au}", du = du, au = au);
    let base = if t.base == "enregistrement" {
        tr!("Selon la date d'enregistrement au journal scellé")
    } else {
        tr!("Selon la date des pièces")
    };
    let mut lignes: Vec<Vec<String>> = t
        .par_taux
        .iter()
        .map(|l| vec![tr!("Ventes à {taux}", taux = format::pourcent(langue, l.taux)), euros(l.ht), euros(l.tva), euros(l.ttc)])
        .collect();
    lignes.push(vec![tr!("Total des ventes"), euros(t.ventes_ht), euros(t.ventes_tva), euros(t.ventes_ttc)]);
    for m in &t.par_moyen {
        lignes.push(vec![tr!("Encaissé net : {moyen}", moyen = libelle_moyen(&m.moyen)), String::new(), String::new(), euros(m.montant)]);
    }
    lignes.push(vec![tr!("Règlements reçus"), String::new(), String::new(), euros(t.encaisse)]);
    lignes.push(vec![tr!("Remboursements"), String::new(), String::new(), euros(-t.rembourse)]);
    lignes.push(vec![tr!("Rejets (impayés)"), String::new(), String::new(), euros(-t.rejete)]);
    lignes.push(vec![tr!("Encaissements nets"), String::new(), String::new(), euros(t.encaissements_nets)]);
    let tableau = Tableau {
        colonnes: vec![colonne(tr!("Rubrique"), None, false), colonne(tr!("HT"), Some(30.0), true), colonne(tr!("TVA"), Some(30.0), true), colonne(tr!("TTC"), Some(32.0), true)],
        lignes,
        totaux: Vec::new(),
        pied: None,
    };
    let p = t.total_perpetuel;
    let notes = vec![
        tr!("Factures : {factures} ; avoirs : {avoirs} ; annulations de règlements saisis par erreur : {annulations}.", factures = t.factures, avoirs = t.avoirs, annulations = t.annulations),
        tr!(
            "Totaux perpétuels du journal scellé au {au} : ventes {ventes} (valeur absolue {ventes_absolu}), encaissements {encaissements} (valeur absolue {encaissements_absolu}).",
            au = au,
            ventes = euros(p.ventes),
            ventes_absolu = euros(p.ventes_absolu),
            encaissements = euros(p.encaissements),
            encaissements_absolu = euros(p.encaissements_absolu)
        ),
    ];
    piece(conn, langue, &titre, base, tableau, notes, None, &format!("anvaya/totaux/{}/{}", t.du, t.au), &format!("{titre}.pdf"))
}

/// Le rapport d'une vérification du journal scellé.
pub fn pdf_verification(conn: &Connection, r: &Rapport) -> Resultat<PdfPiece> {
    let langue = langue_interface();
    let maintenant: String = conn.query_row("SELECT strftime('%Y-%m-%d', 'now', 'localtime')", [], |x| x.get(0))?;
    let titre = tr!("Vérification du journal scellé");
    let sous_titre = if r.ok {
        tr!("Le {date} : journal intact, aucune erreur.", date = format::date(langue, &maintenant))
    } else {
        tr!("Le {date} : anomalies constatées.", date = format::date(langue, &maintenant))
    };
    let lignes: Vec<Vec<String>> = r
        .anomalies
        .iter()
        .map(|a| {
            vec![
                if a.gravite == Gravite::Erreur { tr!("Erreur") } else { tr!("Avertissement") },
                a.numero.map(|n| n.to_string()).unwrap_or_default(),
                a.message.clone(),
            ]
        })
        .collect();
    let tableau = Tableau {
        colonnes: vec![colonne(tr!("Gravité"), Some(30.0), false), colonne(tr!("Enregistrement"), Some(28.0), true), colonne(tr!("Constat"), None, false)],
        lignes,
        totaux: Vec::new(),
        pied: None,
    };
    let mut notes = vec![
        if r.complete {
            tr!("Vérification complète : chaîne, empreintes, signatures, totaux perpétuels, chaque pièce face à son contenu scellé, protections de la base, horloge.")
        } else {
            tr!("Contrôle rapide : chaîne, empreintes, signatures, totaux perpétuels, protections de la base, horloge.")
        },
        tr!("Enregistrements : {nombre} ; clés de signature : {cles}.", nombre = r.enregistrements, cles = r.cles),
    ];
    if let Some(t) = &r.tete {
        notes.push(tr!("Empreinte du dernier enregistrement : {empreinte}", empreinte = t));
    }
    notes.push(tr!(
        "Totaux perpétuels : ventes {ventes}, encaissements {encaissements}.",
        ventes = euros(r.totaux.ventes),
        encaissements = euros(r.totaux.encaissements)
    ));
    piece(conn, langue_interface(), &titre, sous_titre, tableau, notes, None, &format!("anvaya/verification/{maintenant}"), &format!("{titre} {maintenant}.pdf"))
}

// --- Attestation de l'éditeur (modèle BOI-LETTRE-000242) -----------------------------------
//
// Texte du modèle de l'administration, en vigueur depuis le 25/03/2026, adapté à un éditeur
// personne physique et rempli pour anvaya. Toujours en français : il est remis à l'administration
// fiscale française, quelle que soit la langue de l'interface. docs/attestation-modele.md le
// reproduit (test `attestation_conforme_au_modele_documente`).

/// Date de mise sur le marché de la version attestée (sortie de la 1.0.0). Sans elle, ou pour
/// une version 0.x, l'attestation est un modèle (filigrane « MODÈLE »).
pub const MISE_SUR_LE_MARCHE: Option<&str> = Some("22/12/2026");
/// Date de signature du volet 1 par l'éditeur, imprimée dans « Fait à …, le … ». Sans elle, un
/// blanc à remplir à la main.
pub const SIGNEE_LE: Option<&str> = Some("22/12/2026");
/// Adresse du code source, citée parmi les références du logiciel.
pub const CODE_SOURCE: &str = "https://github.com/anvaya-france/anvaya";

/// Élément d'une liste de fonctionnalités : début en gras, suite, sous-liste.
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct ElementAttestation {
    pub gras: &'static str,
    pub suite: &'static str,
    pub sous: &'static [&'static str],
}

const fn el(gras: &'static str, suite: &'static str, sous: &'static [&'static str]) -> ElementAttestation {
    ElementAttestation { gras, suite, sous }
}

/// Fonctionnalités couvertes par l'attestation (docs/conformite.md, docs/attestation-relecture.md).
pub const COUVERT: &[ElementAttestation] = &[
    el("Émission des factures et des avoirs.", " Le numéro est attribué par le logiciel à l'émission, dans l'ordre de la numérotation, et n'est jamais réutilisé. Le logiciel n'offre aucune fonction pour modifier ou supprimer une pièce émise : elle ne se corrige que par un avoir. Le PDF d'émission est conservé avec son empreinte SHA-256.", &[]), // i18n-ignorer : modèle officiel, en français
    el("Règlements reçus des clients et remboursements aux clients,", " y compris les acomptes, ainsi que leur répartition sur les factures. Ce qui a été reçu ou rendu (numéro, date, client, moyen de paiement, montant, référence) ne se modifie ni ne se supprime : un règlement ne se corrige que par une annulation ou un rejet, avec un motif.", &[]), // i18n-ignorer : modèle officiel, en français
    // i18n-ignorer : modèle officiel, en français
    el("Réglages qui touchent les montants ou la numérotation :", "", &[
        "les taux de TVA ;", // i18n-ignorer : modèle officiel, en français
        "la numérotation des factures, des avoirs, des règlements et des remboursements ;", // i18n-ignorer : modèle officiel, en français
        "l'identité de la société ;", // i18n-ignorer : modèle officiel, en français
        "l'écart de règlement toléré.", // i18n-ignorer : modèle officiel, en français
    ]),
    el("Journal scellé.", " Chaque opération ci-dessus y est inscrite. Le journal est chaîné par empreintes SHA-256 et signé (Ed25519, avec une clé propre à chaque poste). Chaque enregistrement porte la date et l'heure, le nom de l'opérateur, le compte Windows et l'ordinateur.", &[]), // i18n-ignorer : modèle officiel, en français
    // i18n-ignorer : modèle officiel, en français
    el("Vérification de l'intégrité (Aide › Conformité) :", "", &[
        "contrôle de la chaîne, des signatures et du contenu des pièces ;", // i18n-ignorer : modèle officiel, en français
        "un témoin conservé hors de la base révèle son remplacement par une copie plus ancienne ;", // i18n-ignorer : modèle officiel, en français
        "un recul de l'horloge du système est détecté.", // i18n-ignorer : modèle officiel, en français
    ]),
    el("Restauration d'une sauvegarde.", " Toute restauration faite dans le logiciel est inscrite au journal, avec son motif lorsqu'elle écarte des pièces. Les pièces écartées sont conservées, et leurs numéros ne sont jamais réutilisés.", &[]), // i18n-ignorer : modèle officiel, en français
    // i18n-ignorer : modèle officiel, en français
    el("Conservation :", "", &[
        "les pièces et le journal sont conservés sans aucune purge ;", // i18n-ignorer : modèle officiel, en français
        "totaux de toute période, par taux de TVA et par moyen de paiement, et totaux perpétuels ;", // i18n-ignorer : modèle officiel, en français
        "clôtures automatiques et définitives de chaque jour d'activité, de chaque mois et de chaque exercice (à défaut d'exercice, de chaque année civile).", // i18n-ignorer : modèle officiel, en français
    ]),
    el("Archivage.", " Archives fiscales signées, générées à la demande pour la période choisie (le logiciel rappelle chaque exercice clos qui n'en a pas), en formats ouverts, avec une notice en français. Elles se vérifient dans le logiciel, ou sans lui avec des outils standard.", &[]), // i18n-ignorer : modèle officiel, en français
    el("Société d'essai (fonction « école »).", " Ses opérations sont scellées comme les autres et marquées comme des essais ; ses documents portent le filigrane « FACTICE » ; l'opérateur est noté. Ce choix est définitif.", &[]), // i18n-ignorer : modèle officiel, en français
    el("Horodatage par des tiers (FreeTSA et OpenTimestamps),", " lorsque l'utilisateur garde cette option active.", &[]), // i18n-ignorer : modèle officiel, en français
];

/// Fonctionnalités que l'attestation ne couvre pas.
pub const NON_COUVERT: &[ElementAttestation] = &[
    el("Les devis, commandes clients, bons de livraison et factures en brouillon,", " et les outils qui servent à les préparer : catalogue, tarifs, configurateur de produits. Ce sont des documents préparatoires, modifiables tant qu'une facture n'est pas émise : seuls les factures et avoirs émis et les règlements enregistrés, acomptes compris, entrent dans le périmètre.", &[]), // i18n-ignorer : modèle officiel, en français
    // i18n-ignorer : modèle officiel, en français
    el("Les achats :", "", &[
        "demandes de prix, commandes fournisseurs et réceptions ;", // i18n-ignorer : modèle officiel, en français
        "factures et avoirs reçus des fournisseurs ;", // i18n-ignorer : modèle officiel, en français
        "paiements aux fournisseurs et virements SEPA.", // i18n-ignorer : modèle officiel, en français
    ]),
    // i18n-ignorer : modèle officiel, en français
    el("La comptabilité générale,", " qui obéit à ses propres règles (verrouillage des périodes validées) :", &[
        "écritures, saisie manuelle, lettrage et validation ;", // i18n-ignorer : modèle officiel, en français
        "rapprochement bancaire ;", // i18n-ignorer : modèle officiel, en français
        "états comptables et exports.", // i18n-ignorer : modèle officiel, en français
    ]),
    el("La transmission des factures à une plateforme agréée et l'e-reporting,", " qui relèvent de la réglementation de la facturation électronique.", &[]), // i18n-ignorer : modèle officiel, en français
    el("Les copies envoyées hors de l'ordinateur", " (Google Drive, serveurs FTPS ou SFTP) : leur conservation dépend du service qui les reçoit. Les archives fiscales qui y sont déposées restent vérifiables par leur signature.", &[]), // i18n-ignorer : modèle officiel, en français
    el("L'assistant Clippy.", "", &[]), // i18n-ignorer : modèle officiel, en français
    // i18n-ignorer : modèle officiel, en français
    el("Les versions non officielles :", "", &[
        "les versions modifiées ou recompilées par un tiers, signalées « version non officielle » dans le logiciel ;", // i18n-ignorer : modèle officiel, en français
        "les versions de développement ;", // i18n-ignorer : modèle officiel, en français
        "toute version dont l'installeur ne correspond pas à l'empreinte SHA-256 publiée par l'éditeur.", // i18n-ignorer : modèle officiel, en français
    ]),
];

const BLANC: &str = "____________";
const REMARQUE: &str = "Remarque : il est rappelé que l'établissement d'une fausse attestation est un délit pénal passible de trois ans d'emprisonnement et de 45 000 € d'amende (code pénal [C. pén.], art. 441-1). L'usage d'une fausse attestation est passible des mêmes peines."; // i18n-ignorer : modèle officiel, en français

/// Version attestée : celle installée, ou la 1.0.0 pour le modèle d'une version 0.x.
fn version_attestee(version: &str) -> &str {
    if version.starts_with("0.") { "1.0.0" } else { version }
}

fn texte(t: String) -> Value {
    json!({ "type": "texte", "texte": t })
}

/// Attestation de l'éditeur signée, intégrée à la compilation (build.rs,
/// src-tauri/attestation/README.md) quand le fichier de la version majeure existe.
#[cfg(attestation_signee)]
pub const ATTESTATION_SIGNEE: Option<&[u8]> = Some(include_bytes!(env!("ANVAYA_ATTESTATION_SIGNEE")));
#[cfg(not(attestation_signee))]
pub const ATTESTATION_SIGNEE: Option<&[u8]> = None;

/// Empreinte SHA-256 de l'attestation signée intégrée, s'il y en a une.
pub fn empreinte_attestation_signee() -> Option<String> {
    ATTESTATION_SIGNEE.map(fichiers::empreinte)
}

/// Ce que contient le document imprimé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContenuAttestation {
    /// Les deux volets : le document que l'éditeur signe (son volet 1).
    Complete,
    /// Le volet 2 seul, pour l'entreprise utilisatrice, qui renvoie au volet 1 signé intégré.
    Volet2,
}

/// Données du gabarit `attestation.typ`. `raison` (raison sociale et SIREN) et `depuis`
/// préremplissent le volet 2 imprimé seul ; dans le document complet, que l'éditeur signe pour
/// tous les utilisateurs, le volet 2 reste en blanc. `volet1_signe` : l'empreinte de
/// l'attestation signée, citée par le volet 2 seul.
pub fn donnees_attestation(version: &str, raison: &str, depuis: Option<&str>, contenu: ContenuAttestation, volet1_signe: Option<&str>) -> Value {
    let attestee = version_attestee(version);
    let racine = attestee.split('.').next().unwrap_or("1");
    let marche = MISE_SUR_LE_MARCHE.unwrap_or(BLANC);
    let modele = version.starts_with("0.") || MISE_SUR_LE_MARCHE.is_none();
    let mut preambule = vec![
        "Cette attestation n'a de valeur que si son volet 2 est dûment complété et signé par l'entreprise utilisatrice du logiciel. Les volets 1 et 2 de cette attestation doivent être présentés à l'administration fiscale en cas de contrôle.".to_string(), // i18n-ignorer : modèle officiel, en français
    ];
    if modele {
        preambule.insert(0, format!("Modèle : anvaya {version} n'est pas encore attesté. L'attestation sera signée à la sortie de la version {attestee}.")); // i18n-ignorer : modèle officiel, en français
    }
    if contenu == ContenuAttestation::Volet2 {
        let empreinte = volet1_signe.map(|e| format!(" (empreinte SHA-256 : {e})")).unwrap_or_default();
        preambule.push(format!("Volet 1 : l'attestation signée par l'éditeur, intégrée à anvaya {attestee} (Aide › Conformité › « Attestation signée »){empreinte}. Présentez-la avec ce volet 2, complété et signé.")); // i18n-ignorer : modèle officiel, en français
    }
    let volet1 = vec![
        texte(format!(
            "Je soussigné, {EDITEUR_NOM_PRENOM}, personne physique, éditeur du logiciel anvaya (logiciel libre de gestion commerciale et de facturation, publié sous licence GNU GPL v3, code source : {CODE_SOURCE} ; build officiel publié par l'éditeur, empreintes SHA-256 des installeurs publiées avec chaque version), atteste que les fonctionnalités de caisse de ce logiciel, mis sur le marché à compter du {marche}, dans sa version n° {attestee}, satisfont aux conditions d'inaltérabilité, de sécurisation, de conservation et d'archivage des données en vue du contrôle de l'administration fiscale, prévues au 3° bis du I de l'article 286 du code général des impôts." // i18n-ignorer : modèle officiel, en français
        )),
        texte(format!(
            "J'atteste que la dernière version majeure de ce logiciel est identifiée avec la racine suivante : {racine} et que les versions mineures développées ultérieurement à cette version majeure sont ou seront identifiées par les subdivisions suivantes de cette racine : {racine}.x.y. Je m'engage à ce que ces subdivisions ne soient utilisées par {EDITEUR} que pour l'identification des versions mineures ultérieures, à l'exclusion de toute version majeure. Les versions majeures et mineures du logiciel s'entendent au sens du III-A § 340 du BOI-TVA-DECLA-30-10-30." // i18n-ignorer : modèle officiel, en français
        )),
        json!({ "type": "intitule", "texte": "Le périmètre couvert par cette attestation concerne les fonctionnalités suivantes :" }), // i18n-ignorer : modèle officiel, en français
        json!({ "type": "liste", "elements": COUVERT }),
        json!({ "type": "intitule", "texte": "Les fonctionnalités suivantes ne sont pas couvertes par cette attestation :" }), // i18n-ignorer : modèle officiel, en français
        json!({ "type": "liste", "elements": NON_COUVERT }),
        json!({ "type": "signature", "lieu": format!("Fait à {VILLE_EDITEUR}, le {},", SIGNEE_LE.unwrap_or(BLANC)), "libelle": "Signature de l'éditeur du logiciel :" }), // i18n-ignorer : modèle officiel, en français
        json!({ "type": "remarque", "texte": REMARQUE }),
    ];
    // Le document complet sert à tous les utilisateurs : son volet 2 n'est rempli par personne.
    let (raison, depuis) = match contenu {
        ContenuAttestation::Complete => (BLANC, BLANC),
        ContenuAttestation::Volet2 => (raison, depuis.filter(|d| !d.is_empty()).unwrap_or(BLANC)),
    };
    let volet2 = vec![
        texte(format!("Je soussigné, {BLANC}, représentant légal de {raison}, certifie avoir acquis ou téléchargé le {BLANC}, auprès d'{EDITEUR}, le logiciel mentionné au volet 1 de cette attestation.")), // i18n-ignorer : modèle officiel, en français
        texte(format!("J'atteste utiliser ce logiciel pour enregistrer les règlements de mes clients particuliers, conformément à la réglementation fiscale en vigueur, depuis le {depuis}.")), // i18n-ignorer : modèle officiel, en français
        json!({ "type": "signature", "lieu": format!("Fait à {BLANC}, le {BLANC},"), "libelle": "Signature du représentant légal :" }), // i18n-ignorer : modèle officiel, en français
        json!({ "type": "remarque", "texte": REMARQUE.replace("code pénal [C. pén.], art. 441-1", "C. pén., art. 441-1") }),
    ];
    json!({
        "reference": "Modèle de l'administration fiscale · BOI-LETTRE-000242", // i18n-ignorer : modèle officiel, en français
        "titre": "Attestation individuelle relative à l'utilisation d'un logiciel ou d'un système de caisse sécurisé", // i18n-ignorer : modèle officiel, en français
        "sousTitre": "Article 286, I-3° bis du code général des impôts", // i18n-ignorer : modèle officiel, en français
        "preambule": preambule,
        "volets": match contenu {
            ContenuAttestation::Complete => json!([
                { "titre": "I. Volet 1 : partie à remplir par l'éditeur du logiciel", "blocs": volet1 }, // i18n-ignorer : modèle officiel, en français
                { "titre": "II. Volet 2 : partie à remplir par l'entreprise qui utilise le logiciel", "blocs": volet2 }, // i18n-ignorer : modèle officiel, en français
            ]),
            ContenuAttestation::Volet2 => json!([
                { "titre": "II. Volet 2 : partie à remplir par l'entreprise qui utilise le logiciel", "blocs": volet2 }, // i18n-ignorer : modèle officiel, en français
            ]),
        },
        "filigrane": modele.then_some("MODÈLE"), // i18n-ignorer : filigrane d'un document toujours en français
    })
}

/// L'attestation signée par l'éditeur, intégrée à cette version d'anvaya.
pub fn pdf_attestation_signee() -> Resultat<PdfPiece> {
    let octets = ATTESTATION_SIGNEE.ok_or_else(|| {
        crate::error::AppError::validation("attestation", tr!("Cette version d'anvaya ne contient pas l'attestation signée de l'éditeur."))
    })?;
    let version = super::scellement::version();
    Ok(PdfPiece {
        octets: octets.to_vec(),
        nom: fichiers::nom_propre(&format!("Attestation signée de l'éditeur, anvaya {version}.pdf")), // i18n-ignorer : document toujours en français
        fige: true,
        avertissements: Vec::new(),
        annee: aujourd_hui().get(..4).unwrap_or("0000").to_string(),
    })
}

/// L'attestation individuelle de l'éditeur (modèle BOI-LETTRE-000242), volet 2 prérempli avec
/// la société ouverte et la mise en service de son journal : complète (à faire signer par
/// l'éditeur) ou son volet 2 seul. Tant que la version n'est pas attestée (0.x, ou date de mise
/// sur le marché inconnue), elle porte le filigrane « MODÈLE ».
pub fn pdf_attestation(conn: &Connection, contenu: ContenuAttestation) -> Resultat<PdfPiece> {
    let langue = Langue::Fr;
    let version = super::scellement::version();
    let (raison, siret): (String, Option<String>) = conn.query_row("SELECT raison_sociale, siret FROM societe WHERE id = 1", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
    // Identité complète de l'entreprise (§ 390) : sa raison sociale et son SIREN.
    let siren: String = siret.unwrap_or_default().chars().filter(char::is_ascii_digit).take(9).collect();
    let raison = if siren.len() == 9 { format!("{raison} (SIREN {siren})") } else { raison };
    let mise_en_service: Option<String> =
        conn.query_row("SELECT date(min(horodatage), 'localtime') FROM journal_scelle", [], |r| r.get(0)).unwrap_or(None);
    let depuis = mise_en_service.map(|d| format::date(langue, &d));
    let signee = empreinte_attestation_signee();
    let mut d = donnees_attestation(version, &raison, depuis.as_deref(), contenu, signee.as_deref());
    let titre = match contenu {
        ContenuAttestation::Complete => "Attestation individuelle de l'éditeur", // i18n-ignorer : document toujours en français
        ContenuAttestation::Volet2 => "Attestation de l'éditeur, volet 2", // i18n-ignorer : document toujours en français
    };
    // Ni logo, ni labels, ni texte libre, ni ligne légale de la société : le volet 1 est celui de l'éditeur.
    d["rappel"] = json!(titre);
    d["emetteur"] = json!({ "nom": "anvaya", "lignes": [], "logo": Value::Null }); // i18n-ignorer : nom du logiciel
    d["ligneLegale"] = json!(format!("anvaya {version} · BOI-LETTRE-000242")); // i18n-ignorer : référence
    d["style"] = serde_json::to_value(crate::impression::modeles::StyleImprime::default()).unwrap_or(Value::Null);
    d["libelles"] = serde_json::to_value(crate::impression::libelles::libelles(langue)).unwrap_or(Value::Null);
    let jour = aujourd_hui();
    let (octets, avertissements) = rendre(conn, "attestation", d, &format!("anvaya/attestation/{version}"), &jour, langue)?;
    Ok(PdfPiece {
        octets,
        nom: fichiers::nom_propre(&format!("{titre} {version}.pdf")),
        fige: false,
        avertissements,
        annee: jour.get(..4).unwrap_or("0000").to_string(),
    })
}

// --- Marques imprimées sur les documents : société d'essai, repère du journal scellé -----------

/// « FACTICE » en fond de page, dans la langue du document, pour une société d'essai (« mode
/// école », BOI-TVA-DECLA-30-10-30 § 150) ; `None` pour une vraie société.
pub fn filigrane_essai(conn: &Connection, langue: Langue) -> Resultat<Option<String>> {
    Ok(super::scellement::essai(conn)?.then(|| tr!(langue, sens = "filigrane des documents d'une société d'essai"; "FACTICE")))
}

/// Pose « FACTICE » sur les données d'un PDF d'une société d'essai, sauf si un autre filigrane
/// (« BROUILLON », « PROJET », « APERÇU », « EXEMPLE ») dit déjà que la pièce n'est pas valable.
pub fn marquer_essai(conn: &Connection, langue: Langue, donnees: &mut Value) -> Resultat<()> {
    if let Some(objet) = donnees.as_object_mut() {
        if objet.get("filigrane").is_none_or(Value::is_null) {
            if let Some(f) = filigrane_essai(conn, langue)? {
                objet.insert("filigrane".into(), Value::String(f));
            }
        }
    }
    Ok(())
}

/// Repère imprimé en pied d'une facture ou d'un avoir émis : les 12 premiers caractères de
/// l'empreinte du dernier enregistrement du journal scellé avant son émission. La facture
/// remise au client garde ainsi une trace de l'état du journal : une réécriture de l'historique
/// ne la retrouverait plus. Les enregistrements ajoutés d'office avant une pièce (changement de
/// clé, horloge revenue en arrière) ne comptent pas : le repère reste le même si le PDF est
/// rendu de nouveau. Aucun repère pour une pièce reprise à la mise en service du journal.
pub fn repere(conn: &Connection, d: &crate::ventes::model::DocumentDetail) -> Resultat<Option<String>> {
    use crate::ventes::{Etat, TypeDocument};
    use rusqlite::OptionalExtension;
    if !matches!(d.type_document, TypeDocument::Facture | TypeDocument::Avoir) || d.etat != Etat::Emis {
        return Ok(None);
    }
    let scelle: Option<(i64, String)> = conn
        .query_row(
            "SELECT numero, type FROM journal_scelle WHERE entite = 'document_vente' AND entite_id = ?1
               AND type IN ('facture', 'avoir', 'reprise_facture', 'reprise_avoir') ORDER BY numero LIMIT 1",
            [d.id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    if scelle.as_ref().is_some_and(|(_, t)| t.starts_with("reprise")) {
        return Ok(None);
    }
    let avant = scelle.map_or(i64::MAX, |(n, _)| n);
    let empreinte: Option<String> = conn
        .query_row(
            "SELECT empreinte FROM journal_scelle WHERE numero < ?1 AND type NOT IN ('cle', 'horloge_en_recul')
              ORDER BY numero DESC LIMIT 1",
            [avant],
            |r| r.get(0),
        )
        .optional()?;
    Ok(empreinte.map(|e| tr!(d.langue, sens = "pied d'une facture imprimée, suivi des premiers caractères d'une empreinte"; "Journal scellé {repere}", repere = e.chars().take(12).collect::<String>())))
}
