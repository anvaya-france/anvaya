//! Fiche de l'entreprise : identité, mentions légales, métiers, assurance, qualifications, logo.

use base64::Engine;
use rusqlite::{named_params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tauri::{AppHandle, State};

use super::metiers::metier_de;
use super::{erreur, texte};
use crate::commun::audit::{self, ActionAudit};
use crate::commun::fichiers::type_image;
use crate::commun::identifiants::{ape_valide, compacter, email_valide, ics_valide, siret_valide, verifier_tva};
use crate::db::Db;
use crate::error::{AppError, Resultat};
use crate::ventes::validation::date_valide;
use crate::tr;

pub const FORMES_JURIDIQUES: [&str; 11] =
    ["EI", "micro", "EIRL", "EURL", "SARL", "SASU", "SAS", "SA", "SNC", "SCOP", "autre"];
/// Formes de société avec un capital social à mentionner.
const FORMES_AVEC_CAPITAL: [&str; 7] = ["EURL", "SARL", "SASU", "SAS", "SA", "SNC", "SCOP"];
const TAILLE_MAX_LOGO: u64 = 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Societe {
    pub forme_juridique: String,
    pub raison_sociale: String,
    pub nom_commercial: Option<String>,
    pub siret: Option<String>,
    pub tva_intracom: Option<String>,
    pub code_ape: Option<String>,
    pub immatriculation: Option<String>,
    /// En centimes.
    pub capital: Option<i64>,
    pub adresse_ligne1: Option<String>,
    pub adresse_ligne2: Option<String>,
    pub code_postal: Option<String>,
    pub ville: Option<String>,
    pub pays: Option<String>,
    pub telephone: Option<String>,
    pub email: Option<String>,
    pub site_web: Option<String>,
    /// `normal` ou `franchise` (franchise en base de TVA).
    pub regime_tva: String,
    /// `travaux` (bâtiment), `fabrication_vente` ou `services` : décide des mentions des
    /// travaux et du vocabulaire (étape G2, docs/activite.md).
    #[serde(default = "activite_par_defaut")]
    pub activite: String,
    /// Métier principal d'une entreprise de travaux (étape G3, parametres/metiers.rs) ; `None`
    /// tant qu'il n'est pas choisi et hors travaux.
    #[serde(default)]
    pub metier: Option<String>,
    /// Autres métiers exercés, sans le principal.
    #[serde(default)]
    pub autres_metiers: Vec<String>,
    pub tva_sur_debits: bool,
    pub assurance_nom: Option<String>,
    pub assurance_adresse: Option<String>,
    pub assurance_police: Option<String>,
    pub assurance_zone: Option<String>,
    pub mediateur_nom: Option<String>,
    pub mediateur_site: Option<String>,
    /// Qualifications imprimées au pied des devis et des factures (RGE, Qualibat…), dans l'ordre.
    #[serde(default)]
    pub qualifications: Vec<Qualification>,
    pub ics: Option<String>,
    #[serde(default, skip_deserializing)]
    pub configuree: bool,
    #[serde(default, skip_deserializing)]
    pub a_un_logo: bool,
}

fn activite_par_defaut() -> String {
    "travaux".into()
}

/// Qualification professionnelle (étape G3) : « RGE Qualibat » n° 12345, domaine « isolation »,
/// valable jusqu'au 2027-12-31. Échue à la date d'un document, elle n'y est pas imprimée.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Qualification {
    pub nom: String,
    #[serde(default)]
    pub numero: Option<String>,
    #[serde(default)]
    pub domaine: Option<String>,
    /// Date ISO de fin de validité.
    #[serde(default)]
    pub valide_jusqu_au: Option<String>,
}

/// Activités de l'entreprise (étape G2).
pub const ACTIVITES: [&str; 3] = ["travaux", "fabrication_vente", "services"];

impl Societe {
    /// Travaux du bâtiment : mentions des devis de travaux, garantie décennale, TVA réduite
    /// attestée, retenue de garantie.
    pub fn travaux(&self) -> bool {
        self.activite == "travaux"
    }
}

impl Default for Societe {
    fn default() -> Self {
        Self {
            forme_juridique: "EI".into(),
            raison_sociale: String::new(),
            nom_commercial: None,
            siret: None,
            tva_intracom: None,
            code_ape: None,
            immatriculation: None,
            capital: None,
            adresse_ligne1: None,
            adresse_ligne2: None,
            code_postal: None,
            ville: None,
            pays: None,
            telephone: None,
            email: None,
            site_web: None,
            regime_tva: "normal".into(),
            activite: activite_par_defaut(),
            metier: None,
            autres_metiers: Vec::new(),
            tva_sur_debits: false,
            assurance_nom: None,
            assurance_adresse: None,
            assurance_police: None,
            assurance_zone: None,
            mediateur_nom: None,
            mediateur_site: None,
            qualifications: Vec::new(),
            ics: None,
            configuree: false,
            a_un_logo: false,
        }
    }
}

/// Mention obligatoire absente de la fiche (affichée dans la liste de contrôle).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MentionManquante {
    pub champ: &'static str,
    pub libelle: String,
}

pub fn lire(conn: &Connection) -> Resultat<Societe> {
    let mut societe = conn.query_row(
        "SELECT forme_juridique, raison_sociale, nom_commercial, siret, tva_intracom, code_ape,
                immatriculation, capital, adresse_ligne1, adresse_ligne2, code_postal, ville, pays,
                telephone, email, site_web, regime_tva, tva_sur_debits, assurance_nom,
                assurance_adresse, assurance_police, assurance_zone, mediateur_nom, mediateur_site,
                ics, configuree, logo IS NOT NULL, activite, metier, autres_metiers
           FROM societe WHERE id = 1",
        [],
        |r| {
            Ok(Societe {
                forme_juridique: r.get(0)?,
                raison_sociale: r.get(1)?,
                nom_commercial: r.get(2)?,
                siret: r.get(3)?,
                tva_intracom: r.get(4)?,
                code_ape: r.get(5)?,
                immatriculation: r.get(6)?,
                capital: r.get(7)?,
                adresse_ligne1: r.get(8)?,
                adresse_ligne2: r.get(9)?,
                code_postal: r.get(10)?,
                ville: r.get(11)?,
                pays: r.get(12)?,
                telephone: r.get(13)?,
                email: r.get(14)?,
                site_web: r.get(15)?,
                regime_tva: r.get(16)?,
                activite: r.get(27)?,
                metier: r.get(28)?,
                autres_metiers: serde_json::from_str(&r.get::<_, String>(29)?).unwrap_or_default(),
                tva_sur_debits: r.get(17)?,
                assurance_nom: r.get(18)?,
                assurance_adresse: r.get(19)?,
                assurance_police: r.get(20)?,
                assurance_zone: r.get(21)?,
                mediateur_nom: r.get(22)?,
                mediateur_site: r.get(23)?,
                qualifications: Vec::new(),
                ics: r.get(24)?,
                configuree: r.get(25)?,
                a_un_logo: r.get(26)?,
            })
        },
    )?;
    let mut requete =
        conn.prepare("SELECT nom, numero, domaine, valide_jusqu_au FROM societe_qualifications ORDER BY ordre, id")?;
    societe.qualifications = requete
        .query_map([], |r| Ok(Qualification { nom: r.get(0)?, numero: r.get(1)?, domaine: r.get(2)?, valide_jusqu_au: r.get(3)? }))?
        .collect::<Result<_, _>>()?;
    Ok(societe)
}

/// Nom à faire figurer sur les documents : « EI » est ajouté pour un entrepreneur individuel
/// (obligatoire depuis le 15 mai 2022).
pub fn nom_legal(s: &Societe) -> String {
    let nom = s.raison_sociale.trim();
    let individuel = matches!(s.forme_juridique.as_str(), "EI" | "micro");
    let deja = nom.split_whitespace().any(|mot| mot == "EI") || nom.contains("entrepreneur individuel");
    if individuel && !nom.is_empty() && !deja {
        format!("{nom} EI")
    } else {
        nom.to_string()
    }
}

fn nettoyer(mut s: Societe) -> Societe {
    let compact = |v: Option<String>| texte(v).map(|t| compacter(&t)).filter(|t| !t.is_empty());
    s.raison_sociale = s.raison_sociale.trim().to_string();
    s.nom_commercial = texte(s.nom_commercial);
    s.siret = compact(s.siret);
    s.tva_intracom = compact(s.tva_intracom);
    s.code_ape = compact(s.code_ape);
    s.immatriculation = texte(s.immatriculation);
    s.adresse_ligne1 = texte(s.adresse_ligne1);
    s.adresse_ligne2 = texte(s.adresse_ligne2);
    s.code_postal = texte(s.code_postal).map(|cp| cp.replace(' ', ""));
    s.ville = texte(s.ville);
    s.pays = Some(texte(s.pays).unwrap_or_else(|| "France".into())); // i18n-ignorer : donnée
    s.telephone = texte(s.telephone);
    s.email = texte(s.email).map(|e| e.to_lowercase());
    s.site_web = texte(s.site_web);
    s.assurance_nom = texte(s.assurance_nom);
    s.assurance_adresse = texte(s.assurance_adresse);
    s.assurance_police = texte(s.assurance_police);
    s.assurance_zone = texte(s.assurance_zone);
    s.mediateur_nom = texte(s.mediateur_nom);
    s.mediateur_site = texte(s.mediateur_site);
    s.ics = compact(s.ics);
    if !FORMES_AVEC_CAPITAL.contains(&s.forme_juridique.as_str()) {
        s.capital = None;
    }
    // Métiers : ceux du bâtiment seulement ; le principal n'est pas répété dans les autres.
    let travaux = s.travaux();
    s.metier = texte(s.metier).filter(|_| travaux);
    let mut autres: Vec<String> = Vec::new();
    for code in std::mem::take(&mut s.autres_metiers).into_iter().filter_map(|c| texte(Some(c))) {
        if travaux && s.metier.as_deref() != Some(code.as_str()) && !autres.contains(&code) {
            autres.push(code);
        }
    }
    s.autres_metiers = autres;
    // Qualifications : une ligne laissée vide est retirée.
    s.qualifications = s
        .qualifications
        .into_iter()
        .map(|q| Qualification {
            nom: q.nom.trim().to_string(),
            numero: texte(q.numero),
            domaine: texte(q.domaine),
            valide_jusqu_au: texte(q.valide_jusqu_au),
        })
        .filter(|q| !q.nom.is_empty() || q.numero.is_some() || q.domaine.is_some() || q.valide_jusqu_au.is_some())
        .collect();
    s
}

fn valider(s: &Societe) -> Resultat<()> {
    if !FORMES_JURIDIQUES.contains(&s.forme_juridique.as_str()) {
        return erreur("formeJuridique", tr!("Forme juridique inconnue."));
    }
    if s.raison_sociale.is_empty() {
        return erreur("raisonSociale", tr!("Le nom de l'entreprise est obligatoire."));
    }
    if let Some(siret) = &s.siret {
        if siret.len() != 14 || !siret.bytes().all(|b| b.is_ascii_digit()) {
            return erreur("siret", tr!("Le SIRET doit comporter 14 chiffres."));
        }
        if !siret_valide(siret) {
            return erreur("siret", tr!("Ce numéro SIRET n'est pas valide (clé de contrôle incorrecte)."));
        }
    }
    if let Some(tva) = &s.tva_intracom {
        if let Err(message) = verifier_tva(tva, s.siret.as_deref()) {
            return erreur("tvaIntracom", message);
        }
    }
    if let Some(ape) = &s.code_ape {
        if !ape_valide(ape) {
            return erreur("codeApe", tr!("Le code APE comporte 4 chiffres et une lettre (ex. 16.23Z)."));
        }
    }
    if s.capital.is_some_and(|c| c < 0) {
        return erreur("capital", tr!("Le capital ne peut pas être négatif."));
    }
    let en_france = s.pays.as_deref().is_none_or(|p| p.eq_ignore_ascii_case("france"));
    if let Some(cp) = &s.code_postal {
        if en_france && (cp.len() != 5 || !cp.bytes().all(|b| b.is_ascii_digit())) {
            return erreur("codePostal", tr!("Le code postal doit comporter 5 chiffres."));
        }
    }
    if let Some(email) = &s.email {
        if !email_valide(email) {
            return erreur("email", tr!("Adresse email invalide."));
        }
    }
    if !matches!(s.regime_tva.as_str(), "normal" | "franchise") {
        return erreur("regimeTva", tr!("Régime de TVA inconnu."));
    }
    if !ACTIVITES.contains(&s.activite.as_str()) {
        return erreur("activite", tr!("Activité inconnue."));
    }
    if s.metier.as_deref().is_some_and(|m| metier_de(m).is_none()) {
        return erreur("metier", tr!("Métier inconnu."));
    }
    if let Some(code) = s.autres_metiers.iter().find(|m| metier_de(m).is_none()) {
        return erreur("autresMetiers", tr!("Métier inconnu : {code}.", code = code));
    }
    for q in &s.qualifications {
        if q.nom.is_empty() {
            return erreur("qualifications", tr!("Chaque qualification a un nom (ex. RGE Qualibat)."));
        }
        if q.valide_jusqu_au.as_deref().is_some_and(|d| !date_valide(d)) {
            return erreur("qualifications", tr!("Date de validité invalide pour la qualification « {qualification} ».", qualification = q.nom));
        }
    }
    if let Some(ics) = &s.ics {
        if !ics_valide(ics) {
            return erreur("ics", tr!("L'identifiant créancier SEPA a la forme FR12ZZZ123456."));
        }
    }
    Ok(())
}

/// Mentions obligatoires sur les devis et factures encore absentes de la fiche.
pub fn mentions_manquantes(s: &Societe) -> Vec<MentionManquante> {
    let mut manquantes = Vec::new();
    let mut manque = |absent: bool, champ: &'static str, libelle: String| {
        if absent {
            manquantes.push(MentionManquante { champ, libelle });
        }
    };
    manque(s.raison_sociale.trim().is_empty(), "raisonSociale", tr!("Nom de l'entreprise"));
    manque(
        s.adresse_ligne1.is_none() || s.code_postal.is_none() || s.ville.is_none(),
        "adresseLigne1",
        tr!("Adresse du siège"),
    );
    manque(s.siret.is_none(), "siret", tr!("Numéro SIRET"));
    manque(s.immatriculation.is_none(), "immatriculation", tr!("Immatriculation (RCS ou RM)"));
    manque(
        s.regime_tva == "normal" && s.tva_intracom.is_none(),
        "tvaIntracom",
        tr!("Numéro de TVA intracommunautaire"),
    );
    manque(
        FORMES_AVEC_CAPITAL.contains(&s.forme_juridique.as_str()) && s.capital.is_none(),
        "capital",
        tr!("Capital social"),
    );
    // Travaux du bâtiment : l'assurance décennale figure sur les devis et factures.
    manque(
        s.travaux() && (s.assurance_nom.is_none() || s.assurance_police.is_none()),
        "assuranceNom",
        tr!("Assurance professionnelle (décennale)"),
    );
    manque(s.mediateur_nom.is_none(), "mediateurNom", tr!("Médiateur de la consommation"));
    manquantes
}

/// Valide et enregistre la fiche dans la transaction `tx`.
pub(crate) fn enregistrer_dans(tx: &Transaction<'_>, saisie: Societe, configuree: Option<bool>) -> Resultat<()> {
    let s = nettoyer(saisie);
    valider(&s)?;
    let avant = serde_json::to_value(lire(tx)?).ok();
    tx.execute(
        "UPDATE societe SET
            forme_juridique = :forme_juridique, raison_sociale = :raison_sociale,
            nom_commercial = :nom_commercial, siret = :siret, tva_intracom = :tva_intracom,
            code_ape = :code_ape, immatriculation = :immatriculation, capital = :capital,
            adresse_ligne1 = :adresse_ligne1, adresse_ligne2 = :adresse_ligne2,
            code_postal = :code_postal, ville = :ville, pays = :pays, telephone = :telephone,
            email = :email, site_web = :site_web, regime_tva = :regime_tva, activite = :activite,
            metier = :metier, autres_metiers = :autres_metiers,
            tva_sur_debits = :tva_sur_debits, assurance_nom = :assurance_nom,
            assurance_adresse = :assurance_adresse, assurance_police = :assurance_police,
            assurance_zone = :assurance_zone, mediateur_nom = :mediateur_nom,
            mediateur_site = :mediateur_site, ics = :ics,
            configuree = coalesce(:configuree, configuree),
            modifie_le = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
          WHERE id = 1",
        named_params! {
            ":forme_juridique": s.forme_juridique,
            ":raison_sociale": s.raison_sociale,
            ":nom_commercial": s.nom_commercial,
            ":siret": s.siret,
            ":tva_intracom": s.tva_intracom,
            ":code_ape": s.code_ape,
            ":immatriculation": s.immatriculation,
            ":capital": s.capital,
            ":adresse_ligne1": s.adresse_ligne1,
            ":adresse_ligne2": s.adresse_ligne2,
            ":code_postal": s.code_postal,
            ":ville": s.ville,
            ":pays": s.pays,
            ":telephone": s.telephone,
            ":email": s.email,
            ":site_web": s.site_web,
            ":regime_tva": s.regime_tva,
            ":activite": s.activite,
            ":metier": s.metier,
            ":autres_metiers": json!(s.autres_metiers).to_string(),
            ":tva_sur_debits": s.tva_sur_debits,
            ":assurance_nom": s.assurance_nom,
            ":assurance_adresse": s.assurance_adresse,
            ":assurance_police": s.assurance_police,
            ":assurance_zone": s.assurance_zone,
            ":mediateur_nom": s.mediateur_nom,
            ":mediateur_site": s.mediateur_site,
            ":ics": s.ics,
            ":configuree": configuree,
        },
    )?;
    tx.execute("DELETE FROM societe_qualifications", [])?;
    for (ordre, q) in s.qualifications.iter().enumerate() {
        tx.execute(
            "INSERT INTO societe_qualifications (ordre, nom, numero, domaine, valide_jusqu_au) VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![ordre as i64, q.nom, q.numero, q.domaine, q.valide_jusqu_au],
        )?;
    }
    audit::tracer(tx, "societe", 1, ActionAudit::Modification, Some(&json!({ "nom": s.raison_sociale })))?;
    // L'identité de la société figure sur chaque facture : un changement est scellé.
    let apres = serde_json::to_value(lire(tx)?).ok();
    if avant != apres {
        let empreinte = apres.as_ref().map(|v| crate::impression::fichiers::empreinte(crate::conformite::scellement::canonique(v).as_bytes()));
        crate::conformite::sceller_reglage(
            tx,
            "societe",
            json!({ "raisonSociale": s.raison_sociale, "siret": s.siret, "tvaIntracom": s.tva_intracom, "regimeTva": s.regime_tva, "empreinte": empreinte }),
        )?;
    }
    Ok(())
}

pub fn enregistrer(conn: &mut Connection, saisie: Societe) -> Resultat<Societe> {
    let tx = conn.transaction()?;
    enregistrer_dans(&tx, saisie, None)?;
    tx.commit()?;
    lire(conn)
}

pub fn definir_logo(conn: &Connection, chemin: &std::path::Path) -> Resultat<()> {
    let taille = std::fs::metadata(chemin)
        .map_err(|e| AppError::validation("logo", tr!("Fichier illisible : {e}", e = e)))?
        .len();
    if taille > TAILLE_MAX_LOGO {
        return erreur("logo", tr!("Le logo ne doit pas dépasser 1 Mo."));
    }
    let octets = std::fs::read(chemin).map_err(|e| AppError::validation("logo", tr!("Fichier illisible : {e}", e = e)))?;
    let Some(mime) = type_image(&octets) else {
        return erreur("logo", tr!("Le logo doit être une image PNG, JPEG ou WebP."));
    };
    conn.execute("UPDATE societe SET logo = ?1, logo_type = ?2 WHERE id = 1", rusqlite::params![octets, mime])?;
    Ok(())
}

/// Logo sous forme d'URL `data:` affichable directement, ou `None`.
pub fn logo(conn: &Connection) -> Resultat<Option<String>> {
    let ligne: Option<(Option<Vec<u8>>, Option<String>)> = conn
        .query_row("SELECT logo, logo_type FROM societe WHERE id = 1", [], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    Ok(match ligne {
        Some((Some(octets), Some(mime))) => Some(format!(
            "data:{mime};base64,{}",
            base64::engine::general_purpose::STANDARD.encode(octets)
        )),
        _ => None,
    })
}

// --- Commandes ---------------------------------------------------------------

#[tauri::command]
pub async fn lire_societe(db: State<'_, Db>) -> Resultat<Societe> {
    lire(&*db.connexion()?)
}

#[tauri::command]
pub async fn enregistrer_societe(app: AppHandle, db: State<'_, Db>, societe: Societe) -> Resultat<Societe> {
    let enregistree = enregistrer(&mut *db.connexion()?, societe)?;
    // La liste des sociétés et le titre de la fenêtre suivent le nom.
    crate::societes::commands::apres_fiche(&app);
    Ok(enregistree)
}

#[tauri::command]
pub async fn definir_logo_societe(db: State<'_, Db>, chemin: String) -> Resultat<()> {
    definir_logo(&*db.connexion()?, std::path::Path::new(&chemin))
}

#[tauri::command]
pub async fn supprimer_logo_societe(db: State<'_, Db>) -> Resultat<()> {
    db.connexion()?.execute("UPDATE societe SET logo = NULL, logo_type = NULL WHERE id = 1", [])?;
    Ok(())
}

#[tauri::command]
pub async fn logo_societe(db: State<'_, Db>) -> Resultat<Option<String>> {
    logo(&*db.connexion()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::ouvrir_en_memoire;

    fn s(v: &str) -> Option<String> {
        Some(v.into())
    }

    fn atelier() -> Societe {
        Societe {
            forme_juridique: "SARL".into(),
            raison_sociale: "Atelier du Chêne".into(),
            siret: s("732 829 320 00074"),
            tva_intracom: s("fr44732829320"),
            code_ape: s("16.23z"),
            ..Default::default()
        }
    }

    fn champ(r: Resultat<Societe>) -> String {
        match r {
            Err(AppError::Validation { champ, .. }) => champ,
            autre => panic!("erreur de validation attendue, obtenu {autre:?}"),
        }
    }

    #[test]
    fn enregistrer_et_relire() {
        let mut conn = ouvrir_en_memoire();
        let lu = enregistrer(&mut conn, atelier()).unwrap();
        assert_eq!(lu.siret.as_deref(), Some("73282932000074"));
        assert_eq!(lu.tva_intracom.as_deref(), Some("FR44732829320"));
        assert_eq!(lu.code_ape.as_deref(), Some("16.23Z"));
        assert_eq!(lu.pays.as_deref(), Some("France"));
        assert!(!lu.configuree);
        assert_eq!(audit::historique(&conn, "societe", 1).unwrap().len(), 1);
    }

    #[test]
    fn validation() {
        let mut conn = ouvrir_en_memoire();
        assert_eq!(champ(enregistrer(&mut conn, Societe::default())), "raisonSociale");
        assert_eq!(champ(enregistrer(&mut conn, Societe { siret: s("73282932000075"), ..atelier() })), "siret");
        assert_eq!(champ(enregistrer(&mut conn, Societe { tva_intracom: s("FR64443061841"), ..atelier() })), "tvaIntracom");
        assert_eq!(champ(enregistrer(&mut conn, Societe { code_ape: s("1623"), ..atelier() })), "codeApe");
        assert_eq!(champ(enregistrer(&mut conn, Societe { ics: s("FR12"), ..atelier() })), "ics");
        assert_eq!(champ(enregistrer(&mut conn, Societe { forme_juridique: "GIE".into(), ..atelier() })), "formeJuridique");
        assert_eq!(champ(enregistrer(&mut conn, Societe { activite: "commerce".into(), ..atelier() })), "activite");
        // Une entreprise existante ou neuve : travaux du bâtiment (étape G2).
        assert_eq!(lire(&conn).unwrap().activite, "travaux");
        let vente = enregistrer(&mut conn, Societe { activite: "fabrication_vente".into(), assurance_nom: None, ..atelier() }).unwrap();
        assert_eq!(lire(&conn).unwrap().activite, "fabrication_vente");
        assert!(!mentions_manquantes(&vente).iter().any(|m| m.champ == "assuranceNom"), "assurance facultative hors travaux");
        assert!(mentions_manquantes(&Societe { activite: "travaux".into(), ..vente }).iter().any(|m| m.champ == "assuranceNom"));
    }

    #[test]
    fn metiers_et_qualifications() {
        let mut conn = ouvrir_en_memoire();
        let saisie = Societe {
            metier: s("electricite"),
            autres_metiers: vec!["plomberie".into(), " electricite ".into(), "plomberie".into(), " ".into()],
            qualifications: vec![
                Qualification { nom: " RGE Qualifelec ".into(), numero: s("E12345"), domaine: s("photovoltaïque"), valide_jusqu_au: s("2027-12-31") },
                Qualification::default(),
                Qualification { nom: "Handibat".into(), ..Default::default() },
            ],
            ..atelier()
        };
        let lu = enregistrer(&mut conn, saisie.clone()).unwrap();
        assert_eq!(lu.metier.as_deref(), Some("electricite"));
        assert_eq!(lu.autres_metiers, ["plomberie"], "sans doublon ni le métier principal");
        assert_eq!(lu.qualifications.iter().map(|q| q.nom.as_str()).collect::<Vec<_>>(), ["RGE Qualifelec", "Handibat"]);
        assert_eq!(lu.qualifications[0].valide_jusqu_au.as_deref(), Some("2027-12-31"));

        let refus = |modif: Societe| champ(enregistrer(&mut ouvrir_en_memoire(), modif));
        assert_eq!(refus(Societe { metier: s("boulangerie"), ..saisie.clone() }), "metier");
        assert_eq!(refus(Societe { autres_metiers: vec!["inconnu".into()], ..saisie.clone() }), "autresMetiers");
        let sans_nom = Qualification { numero: s("123"), ..Default::default() };
        assert_eq!(refus(Societe { qualifications: vec![sans_nom], ..saisie.clone() }), "qualifications");
        let date_fr = Qualification { nom: "Qualibat".into(), valide_jusqu_au: s("31/12/2027"), ..Default::default() };
        assert_eq!(refus(Societe { qualifications: vec![date_fr], ..saisie.clone() }), "qualifications");

        // Hors travaux : plus de métier ; les qualifications restent.
        let vente = enregistrer(&mut conn, Societe { activite: "services".into(), ..saisie }).unwrap();
        assert_eq!((vente.metier.as_deref(), vente.autres_metiers.len(), vente.qualifications.len()), (None, 0, 2));
        // Une liste vide efface les qualifications.
        let vide = enregistrer(&mut conn, Societe { qualifications: Vec::new(), ..vente }).unwrap();
        assert!(vide.qualifications.is_empty());
    }

    #[test]
    fn capital_seulement_pour_les_societes() {
        let mut conn = ouvrir_en_memoire();
        let ei = enregistrer(&mut conn, Societe { forme_juridique: "EI".into(), capital: Some(100_000), ..atelier() }).unwrap();
        assert_eq!(ei.capital, None);
    }

    #[test]
    fn mentions_et_nom_legal() {
        let ei = Societe { forme_juridique: "EI".into(), raison_sociale: "Jean Martin".into(), ..Default::default() };
        assert_eq!(nom_legal(&ei), "Jean Martin EI");
        assert_eq!(nom_legal(&Societe { raison_sociale: "Jean Martin EI".into(), ..ei.clone() }), "Jean Martin EI");
        assert_eq!(nom_legal(&atelier()), "Atelier du Chêne");

        let champs = |s: &Societe| mentions_manquantes(s).into_iter().map(|m| m.champ).collect::<Vec<_>>();
        assert!(champs(&atelier()).contains(&"capital"));
        assert!(champs(&atelier()).contains(&"assuranceNom"));
        let franchise = Societe { regime_tva: "franchise".into(), tva_intracom: None, ..ei };
        assert!(!champs(&franchise).contains(&"tvaIntracom"), "pas de n° de TVA en franchise");
        assert!(!champs(&franchise).contains(&"capital"));
    }

    #[test]
    fn logo_verifie_et_rendu() {
        let conn = ouvrir_en_memoire();
        let dossier = std::env::temp_dir().join(format!("anvaya-logo-{}", std::process::id()));
        std::fs::create_dir_all(&dossier).unwrap();
        let png = dossier.join("logo.png");
        std::fs::write(&png, [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0]).unwrap();
        definir_logo(&conn, &png).unwrap();
        assert!(logo(&conn).unwrap().unwrap().starts_with("data:image/png;base64,iVBORw0KGgo"));

        let faux = dossier.join("logo.txt");
        std::fs::write(&faux, "pas une image").unwrap();
        assert!(definir_logo(&conn, &faux).is_err());
        let gros = dossier.join("gros.png");
        std::fs::write(&gros, vec![0u8; (TAILLE_MAX_LOGO + 1) as usize]).unwrap();
        assert!(definir_logo(&conn, &gros).is_err());
        std::fs::remove_dir_all(&dossier).ok();
    }
}
