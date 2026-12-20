//! Textes standard d'une base neuve, dans les trois langues (i18n, phase 6).
//!
//! Les migrations écrivent en français les textes par défaut : modèles d'e-mail, lettres de
//! relance, mentions, taux de TVA, conditions de paiement… Ce module les reprend comme messages
//! traduisibles (`tr!`, extraits par `scripts/i18n.mjs`) ; le test `textes_identiques_aux_migrations`
//! vérifie qu'ils sont exactement ceux des migrations.
//!
//! - **Textes configurables** (liste blanche de [`crate::commun::textes::TEXTES`]) :
//!   [`mettre_en_place`] pose, à l'ouverture de chaque base, la traduction anglaise et espagnole
//!   d'un texte dont le français vaut encore le texte standard. Une traduction posée ainsi garde le
//!   français qu'elle traduit (`textes_traduits.francais_standard`, migration 0045) : elle suit la
//!   traduction standard d'une version à l'autre, et se retire quand le français change. Une
//!   traduction saisie (`francais_standard` vide) n'est jamais touchée.
//! - **Libellés hors liste blanche** (unités, « Mes articles », noms des modèles, catégories,
//!   niveaux de relance, moyens de paiement) : [`localiser_nouvelle_societe`] les écrit dans la
//!   langue de l'interface à la création d'une société, puis à chaque changement de langue tant
//!   qu'elle est vierge, s'ils valent encore leur texte par défaut dans l'une des trois langues.
//! - Restent en français, toujours : plan comptable, journaux (FEC), préfixes de numérotation.

use std::collections::HashMap;

use rusqlite::types::ToSql;
use rusqlite::{params, Connection};

use crate::commun::textes::{Ligne, TEXTES};
use crate::i18n::Langue;
use crate::parametres::metiers::METIERS;
use crate::tr;

/// Un texte standard configurable dans une langue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TexteStandard {
    pub table: &'static str,
    /// Clé de la ligne posée par les migrations (1 pour un paramètre unique) ; `None` : texte
    /// proposé ailleurs (texte de gestion des déchets d'un métier, posé par l'assistant).
    pub ligne: Option<i64>,
    pub champ: &'static str,
    pub texte: String,
}

fn t(table: &'static str, ligne: Option<i64>, champ: &'static str, texte: String) -> TexteStandard {
    TexteStandard { table, ligne, champ, texte }
}

/// Les textes standard configurables dans `l`, toujours dans le même ordre (le français d'abord
/// donne l'index du texte dans les autres langues).
pub fn textes(l: Langue) -> Vec<TexteStandard> {
    const E: &str = "modeles_email";
    const R: &str = "niveaux_relance";
    let mut v = vec![
        // Modèles d'e-mail (migrations 0011 et 0028).
        t(E, Some(1), "objet", tr!(l; "Devis {numero} – {entreprise}")),
        t(E, Some(1), "corps", tr!(l; "{formule}\n\nVeuillez trouver ci-joint notre devis {numero} du {date}, d'un montant de {total_ttc} TTC, valable jusqu'au {validite}.\n\nPour l'accepter, il suffit de nous le retourner signé avec la mention « Bon pour accord ». Nous restons à votre disposition pour toute question.\n\n{signature}")),
        t(E, Some(2), "objet", tr!(l; "Votre commande {numero} – {entreprise}")),
        t(E, Some(2), "corps", tr!(l; "{formule}\n\nNous vous remercions de votre commande. Vous trouverez ci-joint l'accusé de réception {numero} du {date}, d'un montant de {total_ttc} TTC.\n\n{signature}")),
        t(E, Some(3), "objet", tr!(l; "Bon de livraison {numero} – {entreprise}")),
        t(E, Some(3), "corps", tr!(l; "{formule}\n\nVeuillez trouver ci-joint le bon de livraison {numero} du {date}.\n\n{signature}")),
        t(E, Some(4), "objet", tr!(l; "Facture {numero} – {entreprise}")),
        t(E, Some(4), "corps", tr!(l; "{formule}\n\nVeuillez trouver ci-joint notre facture {numero} du {date}, d'un montant de {net_a_payer}, à régler au plus tard le {echeance}.\n\nNous vous remercions de votre confiance.\n\n{signature}")),
        t(E, Some(5), "objet", tr!(l; "Avoir {numero} – {entreprise}")),
        t(E, Some(5), "corps", tr!(l; "{formule}\n\nVeuillez trouver ci-joint notre avoir {numero} du {date}, d'un montant de {total_ttc} TTC.\n\n{signature}")),
        t(E, Some(6), "objet", tr!(l; "Demande de prix {numero} – {entreprise}")),
        t(E, Some(6), "corps", tr!(l; "{formule}\n\nPourriez-vous nous indiquer vos meilleurs prix et délais pour les articles de la demande {numero} ci-jointe ?\n\n{signature}")),
        t(E, Some(7), "objet", tr!(l; "Commande {numero} – {entreprise}")),
        t(E, Some(7), "corps", tr!(l; "{formule}\n\nVeuillez trouver ci-jointe notre commande {numero} du {date}, d'un montant de {total_ht} HT. Merci de nous confirmer sa bonne réception et la date de livraison.\n\n{signature}")),
        // Niveaux de relance (migration 0026) : lettre et e-mail.
        t(R, Some(1), "objet_lettre", tr!(l; "Rappel de paiement")),
        t(R, Some(1), "corps_lettre", tr!(l; "{formule}\n\nSauf erreur ou omission de notre part, nous n'avons pas encore reçu le règlement des factures suivantes, arrivées à échéance :\n\n{tableau}\n\nIl s'agit sans doute d'un simple oubli. Nous vous remercions de bien vouloir régler la somme de {montant_du} avant le {date_limite}. Si votre paiement nous est parvenu entre-temps, merci de ne pas tenir compte de ce courrier.\n\nNous restons à votre disposition pour toute question et vous prions d'agréer nos salutations distinguées.")),
        t(R, Some(1), "objet_email", tr!(l; "Rappel de paiement : {entreprise}")),
        t(R, Some(1), "corps_email", tr!(l; "{formule}\n\nSauf erreur de notre part, les factures suivantes sont arrivées à échéance et restent à régler :\n\n{liste_factures}\n\nTotal restant dû : {montant_du}.\n\nIl s'agit sans doute d'un simple oubli : pourriez-vous procéder au règlement avant le {date_limite} ? Si votre paiement est déjà parti, merci de ne pas tenir compte de ce message.\n\n{signature}")),
        t(R, Some(2), "objet_lettre", tr!(l; "Relance : factures impayées")),
        t(R, Some(2), "corps_lettre", tr!(l; "{formule}\n\nMalgré notre précédent rappel, les factures suivantes restent impayées à ce jour :\n\n{tableau}\n\n{paragraphe_penalites}\n\nNous vous demandons de régler la somme de {total_reclame} au plus tard le {date_limite}. À défaut, nous serons contraints de vous adresser une mise en demeure.\n\nVeuillez agréer nos salutations distinguées.")),
        t(R, Some(2), "objet_email", tr!(l; "Relance : factures impayées, {entreprise}")),
        t(R, Some(2), "corps_email", tr!(l; "{formule}\n\nMalgré notre précédent rappel, les factures suivantes restent impayées :\n\n{liste_factures}\n\nRestant dû : {montant_du}.\n{paragraphe_penalites}\n\nMerci de régler la somme de {total_reclame} au plus tard le {date_limite}.\n\n{signature}")),
        t(R, Some(3), "objet_lettre", tr!(l; "Mise en demeure de payer")),
        t(R, Some(3), "corps_lettre", tr!(l; "{formule}\n\nMalgré nos relances, les factures suivantes demeurent impayées :\n\n{tableau}\n\n{paragraphe_penalites}\n\nPar la présente, nous vous mettons en demeure de nous régler la somme de {total_reclame} au plus tard le {date_limite}.\n\nÀ défaut de paiement à cette date, nous engagerons sans autre avis une procédure de recouvrement (injonction de payer), dont les frais resteront à votre charge.\n\nVeuillez agréer nos salutations distinguées.")),
        t(R, Some(3), "objet_email", tr!(l; "Mise en demeure de payer : {entreprise}")),
        t(R, Some(3), "corps_email", tr!(l; "{formule}\n\nVous trouverez ci-joint notre mise en demeure de payer la somme de {total_reclame} au plus tard le {date_limite}, pour les factures suivantes :\n\n{liste_factures}\n\n{signature}")),
        // E-mail du relevé de compte (migration 0026).
        t("parametres_relances", Some(1), "objet_releve", tr!(l; "Relevé de compte : {entreprise}")),
        t("parametres_relances", Some(1), "corps_releve", tr!(l; "{formule}\n\nVeuillez trouver ci-joint le relevé de votre compte.\n\n{signature}")),
        // Mentions des documents (migration 0004).
        t(
            "parametres_documents",
            Some(1),
            "penalites_retard",
            tr!(l; "En cas de retard de paiement, des pénalités égales à trois fois le taux d'intérêt légal sont exigibles (art. L441-10 du Code de commerce)."),
        ),
        t("parametres_documents", Some(1), "escompte", tr!(l; "Pas d'escompte pour paiement anticipé.")),
        t("parametres_documents", Some(1), "mentions_devis", tr!(l; "Devis gratuit. Date, signature et mention « Bon pour accord ».")),
        // Taux de TVA (migration 0004).
        t("taux_tva", Some(1), "libelle", tr!(l, sens = "libellé d'un taux de TVA"; "TVA 20 %")),
        t("taux_tva", Some(2), "libelle", tr!(l, sens = "libellé d'un taux de TVA"; "TVA 10 %")),
        t("taux_tva", Some(3), "libelle", tr!(l, sens = "libellé d'un taux de TVA"; "TVA 5,5 %")),
        t("taux_tva", Some(4), "libelle", tr!(l, sens = "libellé d'un taux de TVA"; "TVA 2,1 %")),
        t("taux_tva", Some(5), "libelle", tr!(l, sens = "libellé d'un taux de TVA"; "Autoliquidation (sous-traitance BTP)")),
        t("taux_tva", Some(6), "libelle", tr!(l, sens = "libellé d'un taux de TVA"; "Exonérée")),
        t("taux_tva", Some(5), "mention", tr!(l; "Autoliquidation : TVA due par le preneur (art. 283-2 nonies du CGI).")),
        t("taux_tva", Some(6), "mention", tr!(l; "Exonération de TVA.")),
        // Catégories comptables (migration 0005).
        t("categories_comptables", Some(2), "mention", tr!(l; "Exonération de TVA, art. 262 ter I du CGI.")),
        t("categories_comptables", Some(3), "mention", tr!(l; "Exonération de TVA, art. 262 I du CGI.")),
        // Conditions de paiement (migration 0004).
        t("conditions_paiement", Some(1), "libelle", tr!(l, sens = "libellé d'une condition de paiement"; "À réception")),
        t("conditions_paiement", Some(2), "libelle", tr!(l, sens = "libellé d'une condition de paiement"; "30 jours")),
        t("conditions_paiement", Some(3), "libelle", tr!(l, sens = "libellé d'une condition de paiement"; "30 jours fin de mois")),
        t("conditions_paiement", Some(4), "libelle", tr!(l, sens = "libellé d'une condition de paiement"; "45 jours fin de mois")),
        t("conditions_paiement", Some(5), "libelle", tr!(l, sens = "libellé d'une condition de paiement"; "60 jours")),
    ];
    // Texte de gestion des déchets proposé par le métier (assistant de démarrage).
    v.extend(METIERS.iter().filter_map(|m| dechets(m.code, l)).map(|d| t("parametres_documents", None, "mention_dechets", d)));
    v
}

/// Texte type de gestion des déchets d'un métier (`parametres::metiers`), dans `l`.
pub fn dechets(code: &str, l: Langue) -> Option<String> {
    Some(match code {
        "maconnerie" => tr!(l; "Gravats et déchets inertes (béton, briques, parpaings) triés sur le chantier et évacués vers une installation de stockage de déchets inertes agréée ; coût d'enlèvement compris dans le devis."),
        "charpente" => tr!(l; "Chutes de bois et bois déposés triés sur le chantier et confiés à une filière de valorisation du bois ; coût d'enlèvement compris dans le devis."),
        "couverture" => tr!(l; "Tuiles, ardoises et gravats triés en déchets inertes ; zinc et métaux repris par un ferrailleur ; coût d'enlèvement compris dans le devis."),
        "etancheite" => tr!(l; "Membranes et isolants déposés triés et évacués en déchetterie professionnelle ; produits bitumineux usagés traités comme déchets dangereux ; coût d'enlèvement compris dans le devis."),
        "menuiserie" => tr!(l; "Menuiseries déposées (bois, PVC, aluminium) et vitrages triés et confiés à une filière de recyclage ; coût d'enlèvement compris dans le devis."),
        "serrurerie" => tr!(l; "Ferrailles et éléments métalliques déposés repris par un ferrailleur pour recyclage ; coût d'enlèvement compris dans le devis."),
        "electricite" => tr!(l; "Câbles, appareillages et équipements électriques déposés (DEEE) repris et confiés à une filière agréée ; coût d'enlèvement compris dans le devis."),
        "plomberie" => tr!(l; "Appareils sanitaires et canalisations déposés triés : métaux repris par un ferrailleur, chauffe-eau confiés à la filière DEEE, le reste en déchetterie professionnelle ; coût d'enlèvement compris dans le devis."),
        "chauffage" => tr!(l; "Chaudières, radiateurs et équipements déposés repris par la filière DEEE ou un ferrailleur ; fluides frigorigènes récupérés par un opérateur attesté ; coût d'enlèvement compris dans le devis."),
        "platrerie" => tr!(l; "Chutes de plaques de plâtre triées à part et confiées à une filière de recyclage du plâtre ; isolants et emballages évacués en déchetterie professionnelle ; coût d'enlèvement compris dans le devis."),
        "carrelage" => tr!(l; "Carrelages, faïences et gravats déposés triés en déchets inertes et évacués vers une installation de stockage agréée ; coût d'enlèvement compris dans le devis."),
        "peinture" => tr!(l; "Pots, solvants et restes de peinture (déchets dangereux) déposés en déchetterie professionnelle ; emballages vides et protections triés ; coût d'enlèvement compris dans le devis."),
        "facade" => tr!(l; "Gravats d'enduit triés en déchets inertes ; pots et produits de traitement déposés en déchetterie professionnelle ; coût d'enlèvement compris dans le devis."),
        "terrassement" => tr!(l; "Terres et matériaux excavés réemployés sur place autant que possible, l'excédent évacué vers une installation de stockage de déchets inertes agréée ; coût d'évacuation compris dans le devis."),
        "paysagisme" => tr!(l; "Déchets verts (tailles, souches, tontes) évacués vers une plateforme de compostage ; terres et gravats triés en déchets inertes ; coût d'enlèvement compris dans le devis."),
        "multi_services" => tr!(l; "Déchets du chantier triés (inertes, bois, métaux, plâtre, DEEE, déchets dangereux) et évacués en déchetterie professionnelle ; coût d'enlèvement compris dans le devis."),
        _ => return None,
    })
}

/// Deux textes français identiques, aux fins de ligne et aux blancs des bords près (une migration
/// lue avec des fins de ligne CRLF les garde dans la base ; une zone de saisie les ramène à LF).
pub fn meme_texte(a: &str, b: &str) -> bool {
    a.replace("\r\n", "\n").trim() == b.replace("\r\n", "\n").trim()
}

/// Pose les traductions standard des textes configurables (à l'ouverture de chaque base, après les
/// migrations ; idempotent, et sans écriture quand tout est en place). Pour chaque ligne dont le
/// français vaut un texte standard, ajoute sa traduction anglaise et espagnole si la ligne n'en a
/// pas, ou remet à jour une traduction automatique ; retire une traduction automatique dont le
/// français a changé. Une traduction saisie (même vide) n'est jamais remplacée.
pub fn mettre_en_place(conn: &Connection) -> rusqlite::Result<()> {
    let fr = textes(Langue::Fr);
    let traductions = [(Langue::EnGb, textes(Langue::EnGb)), (Langue::EsEs, textes(Langue::EsEs))];
    // Traductions en place : (table, ligne, champ, langue) → (texte, français standard).
    type Cle = (String, i64, String, String);
    let presentes: HashMap<Cle, (String, Option<String>)> = conn
        .prepare("SELECT table_nom, ligne_id, champ, langue, texte, francais_standard FROM textes_traduits")?
        .query_map([], |r| Ok(((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?), (r.get(4)?, r.get(5)?))))?
        .collect::<rusqlite::Result<_>>()?;
    let tx = conn.unchecked_transaction()?;
    for (table, ligne, champs) in TEXTES {
        let cle = match ligne {
            Ligne::ParCle(c) => *c,
            Ligne::Unique => "id",
        };
        for champ in *champs {
            let candidats: Vec<usize> = (0..fr.len()).filter(|&i| fr[i].table == *table && fr[i].champ == *champ).collect();
            // `table`, `cle` et `champ` viennent de la liste blanche.
            let lignes: Vec<(i64, Option<String>)> = tx
                .prepare(&format!("SELECT {cle}, {champ} FROM {table}"))?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
            for (id, francais) in lignes {
                let francais = francais.unwrap_or_default();
                let standard = candidats.iter().copied().find(|&i| !francais.trim().is_empty() && meme_texte(&fr[i].texte, &francais));
                for (langue, liste) in &traductions {
                    // Sans traduction au catalogue, rien à poser.
                    let voulue = standard.and_then(|i| (liste[i].texte != fr[i].texte).then_some(&liste[i].texte));
                    let presente = presentes.get(&(table.to_string(), id, champ.to_string(), langue.code().to_string()));
                    match (presente, voulue) {
                        (None, Some(texte)) => {
                            tx.execute(
                                "INSERT INTO textes_traduits (table_nom, ligne_id, champ, langue, texte, francais_standard)
                                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                                params![table, id, champ, langue.code(), texte, francais],
                            )?;
                        }
                        // Traduction automatique : elle suit la traduction standard et le français.
                        (Some((actuelle, Some(source))), Some(texte)) if actuelle != texte || *source != francais => {
                            tx.execute(
                                "UPDATE textes_traduits SET texte = ?5, francais_standard = ?6
                                  WHERE table_nom = ?1 AND ligne_id = ?2 AND champ = ?3 AND langue = ?4",
                                params![table, id, champ, langue.code(), texte, francais],
                            )?;
                        }
                        (Some((_, Some(_))), None) => {
                            tx.execute(
                                "DELETE FROM textes_traduits WHERE table_nom = ?1 AND ligne_id = ?2 AND champ = ?3 AND langue = ?4",
                                params![table, id, champ, langue.code()],
                            )?;
                        }
                        // Traduction saisie, ou rien à faire.
                        _ => {}
                    }
                }
            }
        }
    }
    tx.commit()
}

// ---------------------------------------------------------------------------
// Libellés d'une nouvelle société (hors liste blanche)
// ---------------------------------------------------------------------------

/// Désignation d'une ligne posée par les migrations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cle {
    Id(i64),
    Code(&'static str),
}

/// Un libellé par défaut, dans une langue : table, colonne de la clé, clé, colonne, texte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibelleDefaut {
    pub table: &'static str,
    pub colonne_cle: &'static str,
    pub cle: Cle,
    pub colonne: &'static str,
    pub texte: String,
}

fn lib(table: &'static str, colonne_cle: &'static str, cle: Cle, colonne: &'static str, texte: String) -> LibelleDefaut {
    LibelleDefaut { table, colonne_cle, cle, colonne, texte }
}

/// Les libellés par défaut d'une base neuve qui ne sont pas des textes configurables, dans `l`
/// (même ordre dans toutes les langues).
pub fn libelles(l: Langue) -> Vec<LibelleDefaut> {
    use Cle::{Code, Id};
    let unite = |code: &'static str, texte: String| lib("unites", "code", Code(code), "libelle", texte);
    let modele = |id: i64, texte: String| lib("modeles_email", "id", Id(id), "nom", texte);
    let categorie = |id: i64, texte: String| lib("categories_comptables", "id", Id(id), "nom", texte);
    let niveau = |n: i64, texte: String| lib("niveaux_relance", "niveau", Id(n), "libelle", texte);
    let moyen = |code: &'static str, texte: String| lib("moyens_paiement", "code", Code(code), "libelle", texte);
    vec![
        // Unités (migration 0006) : les codes restent des codes.
        unite("u", tr!(l, sens = "nom d'une unité de vente"; "unité")),
        unite("paire", tr!(l, sens = "nom d'une unité de vente"; "paire")),
        // i18n-ignorer : le code de l'unité
        unite("boîte", tr!(l, sens = "nom d'une unité de vente"; "boîte")),
        unite("lot", tr!(l, sens = "nom d'une unité de vente"; "lot")),
        unite("ml", tr!(l, sens = "nom d'une unité de vente"; "mètre linéaire")),
        unite("m²", tr!(l, sens = "nom d'une unité de vente"; "mètre carré")),
        unite("m³", tr!(l, sens = "nom d'une unité de vente"; "mètre cube")),
        unite("kg", tr!(l, sens = "nom d'une unité de vente"; "kilogramme")),
        unite("l", tr!(l, sens = "nom d'une unité de vente"; "litre")),
        unite("h", tr!(l, sens = "nom d'une unité de vente"; "heure")),
        unite("j", tr!(l, sens = "nom d'une unité de vente"; "jour")),
        unite("forfait", tr!(l, sens = "nom d'une unité de vente"; "forfait")),
        // Configurateur (migrations 0017 et 0018).
        unite("mm", tr!(l, sens = "nom d'une unité de vente"; "millimètre")),
        unite("cm", tr!(l, sens = "nom d'une unité de vente"; "centimètre")),
        // Catalogue de l'utilisateur (migration 0012).
        lib("catalogues", "code", Code("MES_ARTICLES"), "nom", tr!(l, sens = "nom du catalogue des articles de l'utilisateur"; "Mes articles")),
        // Modèle d'impression (migration 0042).
        lib("modeles_impression", "id", Id(1), "nom", tr!(l, sens = "nom d'un modèle d'impression"; "Standard")),
        // Modèles d'e-mail (migrations 0011 et 0028).
        modele(1, tr!(l, sens = "nom d'un modèle d'e-mail"; "Envoi du devis")),
        modele(2, tr!(l, sens = "nom d'un modèle d'e-mail"; "Accusé de réception de commande")),
        modele(3, tr!(l, sens = "nom d'un modèle d'e-mail"; "Envoi du bon de livraison")),
        modele(4, tr!(l, sens = "nom d'un modèle d'e-mail"; "Envoi de la facture")),
        modele(5, tr!(l, sens = "nom d'un modèle d'e-mail"; "Envoi de l'avoir")),
        modele(6, tr!(l, sens = "nom d'un modèle d'e-mail"; "Demande de prix")),
        modele(7, tr!(l, sens = "nom d'un modèle d'e-mail"; "Commande fournisseur")),
        // Catégories comptables (migration 0005).
        categorie(1, tr!(l, sens = "nom d'une catégorie comptable"; "Sous-traitance BTP (autoliquidation)")),
        categorie(2, tr!(l, sens = "nom d'une catégorie comptable"; "Union européenne")),
        categorie(3, tr!(l, sens = "nom d'une catégorie comptable"; "Export hors UE")),
        // Niveaux de relance (migration 0026).
        niveau(1, tr!(l, sens = "nom d'un niveau de relance"; "Rappel de paiement")),
        niveau(2, tr!(l, sens = "nom d'un niveau de relance"; "Relance")),
        niveau(3, tr!(l, sens = "nom d'un niveau de relance"; "Mise en demeure")),
        // Moyens de paiement (migration 0004) : liste fixe, les codes restent.
        moyen("virement", tr!(l, sens = "nom d'un moyen de paiement"; "Virement")),
        moyen("cheque", tr!(l, sens = "nom d'un moyen de paiement"; "Chèque")),
        moyen("carte", tr!(l, sens = "nom d'un moyen de paiement"; "Carte bancaire")),
        moyen("especes", tr!(l, sens = "nom d'un moyen de paiement"; "Espèces")),
        moyen("prelevement", tr!(l, sens = "nom d'un moyen de paiement"; "Prélèvement SEPA")),
        moyen("traite", tr!(l, sens = "nom d'un moyen de paiement"; "Traite / LCR")),
    ]
}

/// Nom d'un moyen de paiement dans `langue` (liste fixe, nom non modifiable) : le nom par défaut
/// de son code, si `actuel` est encore le nom français ; sinon `actuel`.
pub fn nom_moyen_paiement(code: &str, actuel: &str, langue: Langue) -> String {
    let rang = libelles(Langue::Fr).iter().position(|l| l.table == "moyens_paiement" && matches!(l.cle, Cle::Code(c) if c == code) && l.texte == actuel);
    match rang {
        Some(i) => libelles(langue).swap_remove(i).texte,
        None => actuel.to_string(),
    }
}

/// Écrit dans `langue` les libellés par défaut d'une société qui vient d'être créée (base neuve,
/// sans copie d'une autre société), s'ils valent encore leur texte par défaut dans l'une des trois
/// langues : la langue choisie dans l'assistant de démarrage peut ainsi changer encore (phase 7),
/// français compris. Un libellé changé par l'utilisateur ne bouge pas. En pseudo-langue de
/// développement, rien ne change.
pub fn localiser_nouvelle_societe(conn: &Connection, langue: Langue) -> rusqlite::Result<()> {
    if langue == Langue::Pseudo {
        return Ok(());
    }
    let langues = [Langue::Fr, Langue::EnGb, Langue::EsEs];
    let defauts: Vec<Vec<LibelleDefaut>> = langues.iter().map(|&l| libelles(l)).collect();
    for (rang, cible) in libelles(langue).into_iter().enumerate() {
        let cle: &dyn ToSql = match &cible.cle {
            Cle::Id(id) => id,
            Cle::Code(code) => code,
        };
        let mut anciens: Vec<&str> = defauts.iter().map(|d| d[rang].texte.as_str()).filter(|t| *t != cible.texte).collect();
        anciens.dedup();
        for ancien in anciens {
            // Table et colonnes : constantes de `libelles`.
            conn.execute(
                &format!("UPDATE {} SET {} = ?1 WHERE {} = ?2 AND {} = ?3", cible.table, cible.colonne, cible.colonne_cle, cible.colonne),
                params![cible.texte, cle, ancien],
            )?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
