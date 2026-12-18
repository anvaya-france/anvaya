//! Évaluation d'une configuration (étape C6), nœud par nœud (le produit, puis chaque
//! sous-produit) : valeurs par défaut et de série, règles « fixer la réponse » et
//! « visibilité », disponibilité des réponses, variables, sous-produits, validation.
//! Ordre et règles : docs/configurateur.md.

use std::collections::{BTreeMap, HashMap, HashSet};

use rust_decimal::prelude::{FromPrimitive, ToPrimitive};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use super::modele::{ActionConfiguration, ModeleCharge, Question, RegleConfiguration, Reponse, TypeQuestion};
use super::texte;
use crate::tr;
use crate::catalogue::evaluation::Catalogue;
use crate::catalogue::tarification::ContexteTarif;
use crate::expression::evaluation::{verite, Contexte, ContexteSimple, Valeur};
use crate::expression::{Etendue, Expression};

/// Passes au plus pour que les règles et la visibilité se stabilisent.
pub const PASSES_MAX: usize = 10;

/// Sous-produits au plus par emplacement (et rang le plus grand d'un chemin).
pub const INSTANCES_MAX: usize = 50;

/// Une réponse nombre au-delà ne se lit pas (« Nombre trop grand ») : les calculs de bornes,
/// de pas et de propositions restent loin des limites de `Decimal` (audit de l'assistant).
pub fn nombre_max() -> Decimal {
    Decimal::from(1_000_000_000_000_000_i64)
}

/// Le nombre s'il reste dans les limites d'une réponse.
fn dans_les_limites(d: Decimal) -> Result<Decimal, String> {
    if d.abs() >= nombre_max() {
        Err(tr!("Nombre trop grand (moins d'un million de milliards)."))
    } else {
        Ok(d)
    }
}

/// `(n - depart) / pas` sans débordement ; `None` : trop grand pour le calcul.
pub(crate) fn pas_depuis(n: Decimal, depart: Decimal, pas: Decimal) -> Option<Decimal> {
    n.checked_sub(depart)?.checked_div(pas)
}

/// Réponses saisies, par code de question ; sous-produits par emplacement, dans l'ordre.
/// Une question absente prend sa valeur par défaut ; `null` la laisse vide.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaisieConfiguration {
    #[serde(default)]
    pub reponses: BTreeMap<String, Json>,
    #[serde(default)]
    pub sous_produits: BTreeMap<String, Vec<SaisieConfiguration>>,
    /// Variantes proposées au client (étape U4) : d'autres réponses, chiffrées à part, jamais
    /// comptées dans le prix retenu. Seulement sur la saisie du produit.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variantes: Vec<VarianteSaisie>,
}

/// Une variante : un nom et les réponses qui changent, par chemin de question (« vitrage »,
/// « vantaux[2].ouverture »), de tout type.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VarianteSaisie {
    pub nom: String,
    #[serde(default)]
    pub reponses: BTreeMap<String, Json>,
}

/// « vantaux[2] » → (« vantaux », 1) ; un rang au-delà de `INSTANCES_MAX` n'existe jamais.
pub(crate) fn emplacement(segment: &str) -> Option<(&str, usize)> {
    let (code, reste) = segment.split_once('[')?;
    let n: usize = reste.strip_suffix(']')?.parse().ok()?;
    (1..=INSTANCES_MAX).contains(&n).then_some((code, n - 1))
}

impl SaisieConfiguration {
    /// La saisie d'un nœud (« » : le produit ; « vantaux[2] »), créée au besoin.
    pub fn noeud_mut(&mut self, chemin_noeud: &str) -> &mut SaisieConfiguration {
        let mut s = self;
        for segment in chemin_noeud.split('.').filter(|x| !x.is_empty()) {
            let Some((code, rang)) = emplacement(segment) else { break };
            let liste = s.sous_produits.entry(code.to_string()).or_default();
            while liste.len() <= rang {
                liste.push(SaisieConfiguration::default());
            }
            s = &mut liste[rang];
        }
        s
    }

    /// Copie avec la réponse donnée à la question du chemin (« largeur », « vantaux[2].ouverture »).
    pub fn avec_reponse(&self, chemin: &str, valeur: Json) -> SaisieConfiguration {
        let (noeud, code) = chemin.rsplit_once('.').unwrap_or(("", chemin));
        let mut s = self.clone();
        s.noeud_mut(noeud).reponses.insert(code.to_string(), valeur);
        s
    }
}

/// Un produit ou un sous-produit en cours d'évaluation.
pub struct Noeud<'m> {
    pub modele: &'m ModeleCharge,
    pub catalogue: &'m Catalogue,
    /// "" pour le produit ; « vantaux[2] » pour un sous-produit (numéroté depuis 1).
    pub chemin: String,
    /// « Vantail 2 » ; vide pour le produit.
    pub libelle: String,
    /// Article dont le prix s'ajoute : l'article configuré, ou celui de l'emplacement.
    pub article_prix: Option<i64>,
    saisie: SaisieConfiguration,
    /// Contexte de l'article : article.*, client.*, quantite, date.
    pub base: ContexteTarif,
    pub valeurs: HashMap<String, Valeur>,
    pub libelles: HashMap<String, String>,
    pub variables: HashMap<String, Valeur>,
    /// Propriétés des articles choisis par les réponses (`poignee.couleur`).
    pub proprietes: HashMap<String, Valeur>,
    pub visibles: HashSet<String>,
    /// Questions fixées par une règle : nom de la règle.
    pub verrous: HashMap<String, String>,
    /// Réponses grisées (disponible_si faux), par question.
    pub indisponibles: HashMap<String, HashSet<String>>,
    /// Valeurs saisies illisibles, par question : le message.
    pub illisibles: HashMap<String, String>,
    /// Réponses retirées parce qu'elles ne sont plus possibles.
    pub notices: Vec<String>,
    /// Formules qui ne s'évaluent pas (au lieu d'une erreur, la condition est fausse).
    pub anomalies: Vec<String>,
    /// Sous-produits, par emplacement (ordre de `modele.sous_produits`).
    pub enfants: Vec<Vec<Noeud<'m>>>,
    parent: Option<Box<ContexteSimple>>,
    /// Règles qui ne se stabilisent pas : le message.
    pub boucle: Option<String>,
    /// Formules du nombre de sous-produits qui ne s'évaluent pas : gardées à part (audit : la
    /// passe suivante effaçait `anomalies`, l'erreur ne se voyait jamais).
    anomalies_nombre: Vec<String>,
    /// Règles « fixer la réponse » qui visent une réponse impossible : la configuration ne se
    /// valide pas (audit : la question restait verrouillée sur une autre réponse, en silence).
    fixations_impossibles: Vec<String>,
}

impl Contexte for Noeud<'_> {
    fn valeur(&self, cle: &str) -> Valeur {
        if let Some(v) = self.valeurs.get(cle) {
            return v.clone();
        }
        // Une question cachée ou sans réponse est vide, même si une variable porte son nom.
        if self.modele.question(cle).is_some() {
            return Valeur::Null;
        }
        if let Some(v) = self.variables.get(cle).or_else(|| self.proprietes.get(cle)) {
            return v.clone();
        }
        self.base.valeur(cle)
    }
    fn libelle(&self, question: &str) -> Option<String> {
        self.libelles.get(question).cloned()
    }
    fn sous_produits(&self, code: &str) -> Option<Vec<&dyn Contexte>> {
        let i = self.modele.sous_produits.iter().position(|s| s.code == code)?;
        Some(self.enfants.get(i).map(|l| l.iter().map(|n| n as &dyn Contexte).collect()).unwrap_or_default())
    }
    fn parent(&self) -> Option<&dyn Contexte> {
        self.parent.as_deref().map(|p| p as &dyn Contexte)
    }
    fn standards(&self, question: &str) -> Vec<Decimal> {
        self.modele.question(question).map(|q| q.standards.iter().map(|x| decimal_de(*x)).collect()).unwrap_or_default()
    }
}

/// Contexte d'une réponse examinée (« Réponses proposées si », « disponible si ») :
/// `reponse.code`, `reponse.designation` et `reponse.<propriété>` de son article ; le reste
/// vient du nœud (étape G1).
pub(crate) struct ContexteReponse<'a> {
    noeud: &'a dyn Contexte,
    code: &'a str,
    designation: Option<String>,
    proprietes: Option<&'a HashMap<String, Valeur>>,
}

impl Contexte for ContexteReponse<'_> {
    fn valeur(&self, cle: &str) -> Valeur {
        match cle.strip_prefix("reponse.") {
            Some("code") => Valeur::Texte(self.code.to_string()),
            Some("designation") => self.designation.clone().map_or(Valeur::Null, Valeur::Texte),
            Some(p) => self.proprietes.and_then(|m| m.get(p)).cloned().unwrap_or(Valeur::Null),
            None => self.noeud.valeur(cle),
        }
    }
    fn libelle(&self, question: &str) -> Option<String> {
        self.noeud.libelle(question)
    }
    fn sous_produits(&self, code: &str) -> Option<Vec<&dyn Contexte>> {
        self.noeud.sous_produits(code)
    }
    fn parent(&self) -> Option<&dyn Contexte> {
        self.noeud.parent()
    }
    fn standards(&self, question: &str) -> Vec<Decimal> {
        self.noeud.standards(question)
    }
}

/// Nombre écrit à la française ou non (« 1 200,5 », « 1200.5 »).
pub fn decimal(texte: &str) -> Option<Decimal> {
    let espace = |c: char| c.is_whitespace() || c == '\u{a0}' || c == '\u{202f}';
    // Le signe peut être suivi d'espaces (« - 1200 ») ; plusieurs espaces comptent pour une.
    let t = texte.trim();
    let (signe, corps) = match t.strip_prefix('-') {
        Some(reste) => ("-", reste.trim_start_matches(espace)),
        None => ("", t),
    };
    let groupes: Vec<&str> = corps.split(espace).filter(|g| !g.is_empty()).collect();
    // Espaces : seulement des milliers (« 1 200 », « 1 200 000 ») ; « 500 600 700 » ressemble à
    // une liste et n'est pas lu 500 600 700 (audit).
    if groupes.len() > 1 {
        let premier = groupes[0];
        let chiffres = |g: &str| !g.is_empty() && g.bytes().all(|b| b.is_ascii_digit());
        let dernier = groupes[groupes.len() - 1];
        let entier_du_dernier = dernier.split([',', '.']).next().unwrap_or_default();
        let milieu_ok = groupes[1..groupes.len() - 1].iter().all(|g| g.len() == 3 && chiffres(g));
        let premier_max = if groupes.len() > 2 { 2 } else { 3 };
        if !(chiffres(premier) && premier.len() <= premier_max && milieu_ok && entier_du_dernier.len() == 3 && chiffres(entier_du_dernier)) {
            return None;
        }
    }
    let t = format!("{signe}{}", groupes.concat());
    crate::commun::saisie::point_decimal(&t).parse::<Decimal>().ok()
}

fn vrai(texte: &str) -> Option<bool> {
    match texte.trim().to_lowercase().as_str() {
        // Oui / non dans les trois langues de l'interface (docs/i18n.md).
        "1" | "true" | "vrai" | "oui" | "yes" | "sí" | "si" | "verdadero" => Some(true), // i18n-ignorer : code
        "0" | "false" | "faux" | "non" | "no" | "falso" => Some(false),
        _ => None,
    }
}

/// Valeur d'une variable écrite en texte, selon son type.
pub fn valeur_typee(type_donnee: &str, texte: &str) -> Valeur {
    match type_donnee {
        "nombre" => decimal(texte).map_or(Valeur::Null, Valeur::Nombre),
        "booleen" => vrai(texte).map_or(Valeur::Null, Valeur::Booleen),
        _ if texte.trim().is_empty() => Valeur::Null,
        _ => Valeur::Texte(texte.to_string()),
    }
}

/// Valeur d'une réponse saisie (ou par défaut, écrite en texte) selon le type de la question.
fn depuis_json(q: &Question, v: &Json) -> Result<Valeur, String> {
    match (q.type_question, v) {
        (_, Json::Null) => Ok(Valeur::Null),
        (TypeQuestion::ChoixMultiple, Json::Array(l)) => Ok(Valeur::Liste(
            l.iter().filter_map(|x| x.as_str().map(String::from).or_else(|| x.as_i64().map(|n| n.to_string()))).collect(),
        )),
        (_, Json::String(t)) => depuis_texte(q, t),
        (TypeQuestion::Nombre, Json::Number(n)) => {
            n.to_string().parse::<Decimal>().map_err(|_| tr!("Nombre attendu.")).and_then(dans_les_limites).map(Valeur::Nombre)
        }
        (TypeQuestion::Booleen, Json::Bool(b)) => Ok(Valeur::Booleen(*b)),
        (TypeQuestion::ChoixUnique | TypeQuestion::Texte, Json::Number(n)) => Ok(Valeur::Texte(n.to_string())),
        // Fichier joint (étape C7b) : {"fichier": id, "nom": "plan.pdf"} ; les formules et le
        // texte du devis lisent son nom.
        (TypeQuestion::Fichier, Json::Object(o)) => match (o.get("fichier").and_then(Json::as_i64), o.get("nom").and_then(Json::as_str)) {
            (Some(_), Some(nom)) if !nom.trim().is_empty() => Ok(Valeur::Texte(nom.trim().to_string())),
            _ => Err(tr!("Fichier joint illisible : joignez-le à nouveau.")),
        },
        _ => Err(tr!("Valeur inattendue pour cette question.")),
    }
}

fn depuis_texte(q: &Question, t: &str) -> Result<Valeur, String> {
    if t.trim().is_empty() {
        return Ok(Valeur::Null);
    }
    match q.type_question {
        TypeQuestion::Nombre => decimal(t).ok_or_else(|| tr!("Nombre attendu.")).and_then(dans_les_limites).map(Valeur::Nombre),
        TypeQuestion::Booleen => vrai(t).map(Valeur::Booleen).ok_or_else(|| tr!("Oui ou non attendu.")),
        TypeQuestion::ChoixMultiple => Ok(Valeur::Liste(t.split(';').map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect())),
        _ => Ok(Valeur::Texte(t.trim().to_string())),
    }
}

fn analyser(texte: &str) -> Result<Expression, String> {
    Expression::analyser(texte).map_err(|e| e.message)
}

/// Une formule renseignée (non vide).
pub(crate) fn renseignee(t: &Option<String>) -> Option<&str> {
    t.as_deref().filter(|t| !t.trim().is_empty())
}

impl<'m> Noeud<'m> {
    pub fn nouveau(
        modele: &'m ModeleCharge,
        catalogue: &'m Catalogue,
        chemin: String,
        libelle: String,
        article_prix: Option<i64>,
        saisie: SaisieConfiguration,
        base: ContexteTarif,
    ) -> Self {
        Self {
            modele,
            catalogue,
            chemin,
            libelle,
            article_prix,
            saisie,
            base,
            valeurs: HashMap::new(),
            libelles: HashMap::new(),
            variables: HashMap::new(),
            proprietes: HashMap::new(),
            visibles: HashSet::new(),
            verrous: HashMap::new(),
            indisponibles: HashMap::new(),
            illisibles: HashMap::new(),
            notices: Vec::new(),
            anomalies: Vec::new(),
            enfants: Vec::new(),
            parent: None,
            boucle: None,
            anomalies_nombre: Vec::new(),
            fixations_impossibles: Vec::new(),
        }
    }

    /// Fichiers joints aux réponses « Fichier » visibles, sous-produits compris : (chemin de la
    /// question, libellé, identifiant du fichier, nom), dans l'ordre des questions (étape C7b).
    pub fn fichiers_joints(&self) -> Vec<(String, String, i64, String)> {
        let mut liste = Vec::new();
        for q in self.modele.questions.iter().filter(|q| q.type_question == TypeQuestion::Fichier && self.visibles.contains(&q.code)) {
            if let Some(Json::Object(o)) = self.saisie.reponses.get(&q.code) {
                if let (Some(id), Some(nom)) = (o.get("fichier").and_then(Json::as_i64), o.get("nom").and_then(Json::as_str)) {
                    liste.push((self.chemin_de(&q.code), q.libelle.clone(), id, nom.to_string()));
                }
            }
        }
        for enfants in &self.enfants {
            for e in enfants {
                liste.extend(e.fichiers_joints());
            }
        }
        liste
    }

    /// Chemin d'une question de ce nœud (« largeur », « vantaux[2].ouverture »).
    pub fn chemin_de(&self, code: &str) -> String {
        if self.chemin.is_empty() {
            code.to_string()
        } else {
            format!("{}.{code}", self.chemin)
        }
    }

    pub fn evaluer_formule(&self, texte: &str) -> Result<Valeur, String> {
        analyser(texte)?.evaluer(self).map_err(|e| e.message)
    }

    pub fn tester(&self, texte: &str) -> Result<bool, String> {
        let v = self.evaluer_formule(texte)?;
        verite(&v, Etendue::default()).map_err(|e| e.message)
    }

    /// Contexte où se lisent les conditions d'une réponse (`reponse.<propriété>`).
    pub(crate) fn contexte_reponse<'a>(&'a self, r: &'a Reponse) -> ContexteReponse<'a> {
        ContexteReponse {
            noeud: self,
            code: &r.code,
            designation: r.article_id.and_then(|a| self.catalogue.infos(a)).map(|i| i.1),
            proprietes: r.article_id.and_then(|a| self.catalogue.proprietes_de(a)),
        }
    }

    /// Condition lue pour une réponse : `reponse.<propriété>` est celle de son article.
    pub fn tester_reponse(&self, texte: &str, r: &Reponse) -> Result<bool, String> {
        let ctx = self.contexte_reponse(r);
        let v = analyser(texte)?.evaluer(&ctx).map_err(|e| e.message)?;
        verite(&v, Etendue::default()).map_err(|e| e.message)
    }

    /// Condition d'une règle : vide = toujours vraie ; une formule qui ne s'évalue pas est
    /// fausse et notée.
    pub fn condition_regle(&self, r: &RegleConfiguration, anomalies: &mut Vec<String>) -> bool {
        match renseignee(&r.condition) {
            None => true,
            Some(t) => self.tester(t).unwrap_or_else(|e| {
                anomalies.push(tr!("Règle « {regle} » : {erreur}", regle = r.nom, erreur = e));
                false
            }),
        }
    }

    fn signature(&self) -> (HashMap<String, Valeur>, Vec<String>, HashMap<String, Valeur>) {
        let mut visibles: Vec<String> = self.visibles.iter().cloned().collect();
        visibles.sort();
        (self.valeurs.clone(), visibles, self.variables.clone())
    }

    /// Évalue le nœud et ses sous-produits jusqu'à stabilité.
    pub fn evaluer(&mut self) {
        self.stabiliser();
        if self.modele.sous_produits.is_empty() {
            return;
        }
        for _ in 0..3 {
            self.construire_enfants();
            if !self.stabiliser() {
                break;
            }
        }
    }

    /// Passes jusqu'à ce que rien ne change ; vrai si quelque chose a changé.
    fn stabiliser(&mut self) -> bool {
        // Une boucle vue à un tour précédent ne vaut plus si ce tour se stabilise (audit).
        self.boucle = None;
        let mut change = false;
        let mut avant = self.signature();
        // Une chaîne de règles (A fixe B, qui fixe C…) demande une passe par maillon : la
        // limite suit la taille du modèle (audit : au-delà de 9 maillons, « se contredisent »).
        let passes = (self.modele.questions.len() + self.modele.regles.len() + 2).clamp(PASSES_MAX, 200);
        // États déjà vus : une chaîne n'y revient jamais, une contradiction tourne en rond ; dès
        // qu'un état revient, inutile d'attendre la limite (audit : jusqu'à 200 passes par nœud).
        let mut vues = Vec::new();
        for _ in 0..passes {
            self.passe();
            let apres = self.signature();
            if apres == avant {
                return change;
            }
            change = true;
            if vues.contains(&apres) {
                break;
            }
            vues.push(std::mem::replace(&mut avant, apres));
        }
        // Les dernières passes changent encore : les questions concernées sont citées.
        let fige = self.signature();
        self.passe();
        let mut codes: Vec<&str> = self
            .modele
            .questions
            .iter()
            .filter(|q| fige.0.get(&q.code) != self.valeurs.get(&q.code))
            .map(|q| q.libelle.as_str())
            .collect();
        // Les variables qui changent encore aussi (audit : seules les questions étaient citées,
        // et une boucle de variables donnait un message vide).
        let mut variables: Vec<&str> = self.variables.iter().filter(|(k, v)| fige.2.get(*k) != Some(*v)).map(|(k, _)| k.as_str()).collect();
        variables.sort_unstable();
        codes.extend(variables);
        codes.dedup();
        self.boucle = Some(if codes.is_empty() {
            tr!("Les règles de configuration se contredisent : vérifiez les règles « fixer la réponse » et « visibilité ».")
        } else {
            tr!(
                "Les règles de configuration se contredisent ({codes}) : vérifiez les règles « fixer la réponse » et « visibilité ».",
                codes = codes.join(", ")
            )
        });
        true
    }

    /// Une réponse du modèle (son code exact) n'est pas grisée : sans chercher la réponse
    /// (audit : sur 20 000 réponses, la recherche rendait la réponse par défaut quadratique).
    fn disponible(&self, q: &Question, code_du_modele: &str) -> bool {
        !self.indisponibles.get(&q.code).is_some_and(|s| s.contains(code_du_modele))
    }

    fn reponse_disponible(&self, q: &Question, code: &str) -> bool {
        // Le code tel qu'il est dans le modèle (audit : « Chene » passait pour disponible quand
        // « chene » était grisée).
        q.reponse(code).is_some_and(|r| !self.indisponibles.get(&q.code).is_some_and(|s| s.contains(&r.code)))
    }

    /// Valeur par défaut : réglage de l'article ou de la question, sinon réponse par défaut,
    /// sinon réponse de série (parmi les réponses disponibles).
    fn defaut(&self, q: &Question) -> Valeur {
        // Un fichier se joint sur chaque devis : une ancienne valeur par défaut (d'un article)
        // ne le remplace pas (sixième audit : elle répondait à la question sans fichier).
        if let Some(t) = q.valeur_defaut.as_deref().filter(|_| q.type_question != TypeQuestion::Fichier) {
            if let Ok(v) = depuis_texte(q, t) {
                match (&v, q.type_question) {
                    (Valeur::Texte(c), TypeQuestion::ChoixUnique) if !self.reponse_disponible(q, c) => {}
                    (Valeur::Texte(c), TypeQuestion::ChoixUnique) => return q.reponse(c).map_or(v.clone(), |r| Valeur::Texte(r.code.clone())),
                    (Valeur::Liste(l), _) => {
                        return Valeur::Liste(
                            l.iter().filter(|c| self.reponse_disponible(q, c)).filter_map(|c| q.reponse(c).map(|r| r.code.clone())).collect(),
                        );
                    }
                    _ => return v,
                }
            }
        }
        match q.type_question {
            TypeQuestion::ChoixUnique => q
                .reponses
                .iter()
                .filter(|r| self.disponible(q, &r.code))
                .find(|r| r.par_defaut)
                .or_else(|| q.reponses.iter().filter(|r| self.disponible(q, &r.code)).find(|r| r.de_serie))
                .map_or(Valeur::Null, |r| Valeur::Texte(r.code.clone())),
            TypeQuestion::ChoixMultiple => {
                let l: Vec<String> = q
                    .reponses
                    .iter()
                    .filter(|r| (r.par_defaut || r.de_serie) && self.disponible(q, &r.code))
                    .map(|r| r.code.clone())
                    .collect();
                if l.is_empty() {
                    Valeur::Null
                } else {
                    Valeur::Liste(l)
                }
            }
            _ => Valeur::Null,
        }
    }

    /// Une passe : visibilité, règles « fixer la réponse », disponibilité, valeurs, libellés
    /// et propriétés des articles choisis, variables.
    fn passe(&mut self) {
        let modele = self.modele;
        let mut anomalies = Vec::new();
        let mut notices = Vec::new();

        // 1. Visibilité : visible_si, puis la première règle « visibilité » qui s'applique.
        let mut visibles = HashSet::new();
        for q in &modele.questions {
            let mut visible = match renseignee(&q.visible_si) {
                None => true,
                Some(t) => self.tester(t).unwrap_or_else(|e| {
                    anomalies.push(tr!("« {question} », condition d'affichage : {erreur}", question = q.libelle, erreur = e));
                    false
                }),
            };
            let regle = modele
                .regles
                .iter()
                .filter(|r| r.action == ActionConfiguration::Visibilite && r.cible.as_deref() == Some(q.code.as_str()))
                .find(|r| self.condition_regle(r, &mut anomalies));
            if let Some(r) = regle {
                visible = match renseignee(&r.expression) {
                    None => false,
                    Some(t) => self.tester(t).unwrap_or_else(|e| {
                        anomalies.push(tr!("Règle « {regle} » : {erreur}", regle = r.nom, erreur = e));
                        false
                    }),
                };
            }
            if visible {
                visibles.insert(q.code.clone());
            }
        }

        // 2. Réponses fixées par une règle (la première qui s'applique, par priorité).
        let mut fixees: HashMap<String, (String, Valeur)> = HashMap::new();
        for r in modele.regles.iter().filter(|r| r.action == ActionConfiguration::FixerReponse) {
            let Some(cible) = r.cible.as_deref() else { continue };
            let Some(q) = modele.question(cible) else { continue };
            if fixees.contains_key(cible) || !self.condition_regle(r, &mut anomalies) {
                continue;
            }
            let v = match renseignee(&r.expression) {
                None => Valeur::Null,
                Some(t) => self.evaluer_formule(t).unwrap_or_else(|e| {
                    anomalies.push(tr!("Règle « {regle} » : {erreur}", regle = r.nom, erreur = e));
                    Valeur::Null
                }),
            };
            let v = match (q.type_question, v) {
                (TypeQuestion::ChoixUnique, Valeur::Nombre(n)) => Valeur::Texte(n.normalize().to_string()),
                (TypeQuestion::ChoixMultiple, Valeur::Texte(t)) => Valeur::Liste(vec![t]),
                (_, v) => v,
            };
            fixees.insert(cible.to_string(), (r.nom.clone(), v));
        }

        // 3. Réponses grisées : « Réponses proposées si » de la question (une erreur laisse la
        //    réponse proposée), puis « disponible si » de la réponse.
        let mut indisponibles: HashMap<String, HashSet<String>> = HashMap::new();
        for q in modele.questions.iter().filter(|q| q.type_question.est_choix()) {
            let mut filtre_signale = false;
            for r in &q.reponses {
                let mut ok = true;
                if let Some(t) = renseignee(&q.reponses_si) {
                    match self.tester_reponse(t, r) {
                        Ok(b) => ok = b,
                        Err(e) if !filtre_signale => {
                            filtre_signale = true;
                            anomalies.push(tr!("« {question} », réponses proposées si : {erreur}", question = q.libelle, erreur = e));
                        }
                        Err(_) => {}
                    }
                }
                if let (true, Some(t)) = (ok, renseignee(&r.disponible_si)) {
                    ok = self.tester_reponse(t, r).unwrap_or_else(|e| {
                        anomalies.push(tr!("« {question} », réponse « {reponse} » : {erreur}", question = q.libelle, reponse = r.libelle, erreur = e));
                        false
                    });
                }
                if !ok {
                    indisponibles.entry(q.code.clone()).or_default().insert(r.code.clone());
                }
            }
        }
        self.indisponibles = indisponibles;

        // 4. Valeurs : fixée, saisie, ou par défaut ; une réponse qui n'est plus possible est retirée.
        let mut valeurs = HashMap::new();
        let mut illisibles = HashMap::new();
        let mut verrous = HashMap::new();
        let mut impossibles = Vec::new();
        for q in modele.questions.iter().filter(|q| visibles.contains(&q.code)) {
            let regle_fixe = fixees.get(&q.code).map(|(r, _)| r.clone());
            let mut v = if let Some((regle, v)) = fixees.get(&q.code) {
                verrous.insert(q.code.clone(), regle.clone());
                v.clone()
            } else if let Some(j) = self.saisie.reponses.get(&q.code) {
                match depuis_json(q, j) {
                    Ok(v) => v,
                    Err(m) => {
                        illisibles.insert(q.code.clone(), m);
                        Valeur::Null
                    }
                }
            } else {
                self.defaut(q)
            };
            match (&v, q.type_question) {
                (Valeur::Texte(code), TypeQuestion::ChoixUnique) => match q.reponse(code) {
                    None => {
                        if let Some(regle) = &regle_fixe {
                            impossibles.push(tr!(
                                "Règle « {regle} » : « {code} » n'est pas une réponse de « {question} » (corrigez les règles du modèle).",
                                regle = regle,
                                code = code,
                                question = q.libelle
                            ));
                        }
                        notices.push(tr!("« {code} » n'est pas une réponse de « {question} » : la réponse par défaut est reprise.", code = code, question = q.libelle));
                        v = self.defaut(q);
                    }
                    Some(r) if !self.reponse_disponible(q, &r.code) => {
                        if let Some(regle) = &regle_fixe {
                            impossibles.push(tr!(
                                "Règle « {regle} » : « {reponse} » n'est pas possible pour « {question} » avec ces choix (corrigez les règles du modèle).",
                                regle = regle,
                                reponse = r.libelle,
                                question = q.libelle
                            ));
                        }
                        notices.push(tr!("« {reponse} » n'est plus possible pour « {question} » avec ces choix.", reponse = r.libelle, question = q.libelle));
                        v = self.defaut(q);
                    }
                    Some(r) => v = Valeur::Texte(r.code.clone()),
                },
                (Valeur::Liste(l), TypeQuestion::ChoixMultiple) => {
                    let gardes: Vec<String> = l
                        .iter()
                        .filter_map(|c| match q.reponse(c) {
                            Some(r) if self.reponse_disponible(q, &r.code) => Some(r.code.clone()),
                            Some(r) => {
                                notices.push(tr!("« {reponse} » n'est plus possible pour « {question} » avec ces choix.", reponse = r.libelle, question = q.libelle));
                                None
                            }
                            None => None,
                        })
                        .collect();
                    v = if gardes.is_empty() { Valeur::Null } else { Valeur::Liste(gardes) };
                }
                _ => {}
            }
            // Un oui/non posé sans réponse vaut « non », comme l'écran l'affiche : formules,
            // codes et impression le lisent pareil (décision du 2026-12-15, audit).
            if q.type_question == TypeQuestion::Booleen && v == Valeur::Null {
                v = Valeur::Booleen(false);
            }
            if v != Valeur::Null {
                valeurs.insert(q.code.clone(), v);
            }
        }

        // 5. Libellés des réponses choisies, propriétés de leurs articles.
        let mut libelles = HashMap::new();
        let mut proprietes = HashMap::new();
        for q in modele.questions.iter().filter(|q| q.type_question.est_choix()) {
            let codes: Vec<&str> = match valeurs.get(&q.code) {
                Some(Valeur::Texte(c)) => vec![c.as_str()],
                Some(Valeur::Liste(l)) => l.iter().map(String::as_str).collect(),
                _ => continue,
            };
            let choisies: Vec<_> = codes.iter().filter_map(|c| q.reponse(c)).collect();
            libelles.insert(q.code.clone(), choisies.iter().map(|r| r.libelle.as_str()).collect::<Vec<_>>().join(", "));
            if let (TypeQuestion::ChoixUnique, Some(article)) = (q.type_question, choisies.first().and_then(|r| r.article_id)) {
                for (p, v) in self.catalogue.contexte(article, self.base.quantite).article_proprietes {
                    proprietes.insert(format!("{}.{p}", q.code), v);
                }
            }
        }

        self.visibles = visibles;
        self.valeurs = valeurs;
        self.illisibles = illisibles;
        self.verrous = verrous;
        self.fixations_impossibles = impossibles;
        self.libelles = libelles;
        self.proprietes = proprietes;

        // 6. Variables : réponse choisie (article, puis général), valeur de l'article,
        //    formule, valeur par défaut.
        let mut variables = HashMap::new();
        for var in &modele.variables {
            let mut valeur = None;
            'questions: for q in modele.questions.iter().filter(|q| q.type_question.est_choix()) {
                let codes: Vec<&str> = match self.valeurs.get(&q.code) {
                    Some(Valeur::Texte(c)) => vec![c.as_str()],
                    Some(Valeur::Liste(l)) => l.iter().map(String::as_str).collect(),
                    _ => continue,
                };
                for r in codes.iter().filter_map(|c| q.reponse(c)) {
                    if let Some((_, t)) = r.variables.iter().find(|(c, _)| *c == var.code) {
                        valeur = Some(valeur_typee(&var.type_donnee, t));
                        break 'questions;
                    }
                }
            }
            let valeur = match valeur {
                Some(v) => v,
                None => match (&var.valeur_article, renseignee(&var.expression), &var.valeur_defaut) {
                    (Some(t), _, _) => valeur_typee(&var.type_donnee, t),
                    (None, Some(f), _) => self.evaluer_formule(f).unwrap_or_else(|e| {
                        anomalies.push(tr!("Variable « {variable} » : {erreur}", variable = var.code, erreur = e));
                        Valeur::Null
                    }),
                    (None, None, Some(t)) => valeur_typee(&var.type_donnee, t),
                    _ => Valeur::Null,
                },
            };
            if valeur != Valeur::Null {
                variables.insert(var.code.clone(), valeur.clone());
                // Les formules des variables suivantes la lisent déjà.
                self.variables.insert(var.code.clone(), valeur);
            } else {
                self.variables.remove(&var.code);
            }
        }
        self.variables = variables;
        self.anomalies = anomalies;
        self.notices = notices;
    }

    /// Instantané lu par les sous-produits (`parent.x`).
    fn instantane(&self) -> ContexteSimple {
        let mut valeurs = self.variables.clone();
        valeurs.extend(self.proprietes.clone());
        valeurs.extend(self.valeurs.clone());
        ContexteSimple { valeurs, libelles: self.libelles.clone(), ..Default::default() }
    }

    /// Nombre de sous-produits d'un emplacement : sa formule, bornée par le minimum et le maximum.
    fn nombre_de(&mut self, rang: usize) -> usize {
        let modele = self.modele;
        let sp = &modele.sous_produits[rang];
        let n = match renseignee(&sp.expression_nombre) {
            None => sp.nombre_min,
            Some(f) => match self.evaluer_formule(f) {
                Ok(Valeur::Nombre(n)) => n.floor().to_i64().unwrap_or(sp.nombre_min),
                Ok(Valeur::Texte(t)) => decimal(&t).and_then(|d| d.floor().to_i64()).unwrap_or(sp.nombre_min),
                Ok(_) => sp.nombre_min,
                Err(e) => {
                    self.anomalies_nombre.push(tr!("Nombre de « {sous_produit} » : {erreur}", sous_produit = sp.libelle, erreur = e));
                    sp.nombre_min
                }
            },
        };
        let n = n.max(sp.nombre_min);
        let n = sp.nombre_max.map_or(n, |m| n.min(m));
        // Garde-fou : pas plus de 50 sous-produits par emplacement.
        n.clamp(0, INSTANCES_MAX as i64) as usize
    }

    fn construire_enfants(&mut self) {
        self.anomalies_nombre.clear();
        let modele = self.modele;
        let instantane = self.instantane();
        let mut enfants = Vec::new();
        for (rang, sp) in modele.sous_produits.iter().enumerate() {
            let n = self.nombre_de(rang);
            let saisies = self.saisie.sous_produits.get(&sp.code).cloned().unwrap_or_default();
            let mut liste = Vec::new();
            for i in 0..n {
                let mut base = match sp.article_id {
                    Some(a) => self.catalogue.contexte(a, self.base.quantite),
                    None => ContexteTarif { date: self.base.date.clone(), quantite: self.base.quantite, ..Default::default() },
                };
                base.client_code = self.base.client_code.clone();
                base.tarif = self.base.tarif.clone();
                let mut enfant = Noeud::nouveau(
                    &sp.modele,
                    self.catalogue,
                    format!("{}{}[{}]", if self.chemin.is_empty() { String::new() } else { format!("{}.", self.chemin) }, sp.code, i + 1),
                    format!("{} {}", sp.modele.nom, i + 1),
                    sp.article_id,
                    saisies.get(i).cloned().unwrap_or_default(),
                    base,
                );
                enfant.parent = Some(Box::new(instantane.clone()));
                enfant.evaluer();
                liste.push(enfant);
            }
            enfants.push(liste);
        }
        self.enfants = enfants;
    }

    /// Réponses, variables et propriétés à plat : lues par les grilles de prix et les règles
    /// de prix (`ContexteTarif::reponses`).
    pub fn a_plat(&self) -> HashMap<String, Valeur> {
        self.instantane().valeurs
    }

    /// Contexte des barèmes de ce nœud : l'article, plus les réponses.
    pub fn contexte_tarif(&self) -> ContexteTarif {
        let mut ctx = self.base.clone();
        ctx.reponses = self.a_plat();
        ctx.libelles = self.libelles.clone();
        ctx
    }

    /// Erreurs de saisie du nœud et de ses sous-produits, par chemin de question.
    pub fn valider(&self, erreurs: &mut Vec<(String, String)>, anomalies: &mut Vec<String>) {
        for q in self.modele.questions.iter().filter(|q| self.visibles.contains(&q.code)) {
            let chemin = self.chemin_de(&q.code);
            if let Some(m) = self.illisibles.get(&q.code) {
                erreurs.push((chemin, m.clone()));
                continue;
            }
            let Some(v) = self.valeurs.get(&q.code) else {
                let obligatoire = q.obligatoire
                    || renseignee(&q.obligatoire_si).is_some_and(|t| {
                        self.tester(t).unwrap_or_else(|e| {
                            anomalies.push(tr!("« {question} », condition d'obligation : {erreur}", question = q.libelle, erreur = e));
                            false
                        })
                    });
                if obligatoire {
                    erreurs.push((chemin, tr!("Réponse obligatoire.")));
                } else if let (TypeQuestion::ChoixMultiple, Some(min)) = (q.type_question, q.choix_min.filter(|m| *m > 0)) {
                    // Aucune réponse : le minimum de choix vaut aussi (audit).
                    erreurs.push((chemin, message_choix_min(min)));
                }
                continue;
            };
            if let Some(m) = message_invalide(q, v) {
                erreurs.push((chemin, m));
                continue;
            }
            if let Some(t) = renseignee(&q.validation) {
                match self.tester(t) {
                    Ok(true) => {}
                    Ok(false) => erreurs.push((chemin, tr!("Valeur non valide."))),
                    Err(e) => anomalies.push(tr!("« {question} », validation : {erreur}", question = q.libelle, erreur = e)),
                }
            }
        }
        for liste in &self.enfants {
            for e in liste {
                e.valider(erreurs, anomalies);
            }
        }
    }

    /// Messages des règles « bloquer » et « avertir » du nœud et de ses sous-produits.
    pub fn messages(&self, blocages: &mut Vec<String>, avertissements: &mut Vec<String>, anomalies: &mut Vec<String>) {
        for r in &self.modele.regles {
            let liste = match r.action {
                ActionConfiguration::Bloquer => &mut *blocages,
                ActionConfiguration::Avertir => &mut *avertissements,
                _ => continue,
            };
            if !self.condition_regle(r, anomalies) {
                continue;
            }
            let message = texte::rendre(r.message.as_deref().unwrap_or(&r.nom), self).unwrap_or_else(|e| {
                anomalies.push(tr!("Règle « {regle} », message : {erreur}", regle = r.nom, erreur = e));
                r.message.clone().unwrap_or_default()
            });
            liste.push(if self.libelle.is_empty() { message } else { tr!("{produit} : {message}", produit = self.libelle, message = message) });
        }
        for liste in &self.enfants {
            for e in liste {
                e.messages(blocages, avertissements, anomalies);
            }
        }
    }

    /// Notices, anomalies et boucles du nœud et de ses sous-produits.
    pub fn remarques(&self, notices: &mut Vec<String>, anomalies: &mut Vec<String>, blocages: &mut Vec<String>) {
        let prefixe = |m: &String| if self.libelle.is_empty() { m.clone() } else { tr!("{produit} : {message}", produit = self.libelle, message = m) };
        notices.extend(self.notices.iter().map(prefixe));
        anomalies.extend(self.anomalies.iter().chain(&self.anomalies_nombre).map(prefixe));
        if let Some(b) = &self.boucle {
            blocages.push(prefixe(b));
        }
        blocages.extend(self.fixations_impossibles.iter().map(prefixe));
        for liste in &self.enfants {
            for e in liste {
                e.remarques(notices, anomalies, blocages);
            }
        }
    }
}

/// Nombre écrit pour un message (« 2 400 », « 2,5 »).
pub fn nombre_lisible(d: Decimal) -> String {
    texte::nombre_fr(d)
}

/// Borne ou pas d'une question, en décimal exact (« 0,1 » reste 0,1).
pub(crate) fn decimal_de(x: f64) -> Decimal {
    Decimal::from_f64(x).map(|d| d.round_dp(6).normalize()).unwrap_or_default()
}

/// Valeurs acceptées les plus proches d'un nombre refusé par ses bornes ou son pas
/// (étape U1) : le minimum, le maximum ramené sur le pas, ou les deux valeurs du pas qui
/// l'encadrent (96 par pas de 64 : 64 et 128). Vide si les bornes et le pas sont respectés.
pub fn valeurs_proches(q: &Question, n: Decimal) -> Vec<Decimal> {
    // Valeurs exactes (étape U3) : la valeur standard juste en dessous et juste au-dessus.
    if q.exactes {
        let standards: Vec<Decimal> = q.standards.iter().map(|x| decimal_de(*x)).collect();
        if standards.contains(&n) {
            return Vec::new();
        }
        let dessous = standards.iter().filter(|s| **s < n).max().copied();
        let dessus = standards.iter().filter(|s| **s > n).min().copied();
        return dessous.into_iter().chain(dessus).map(|x| x.normalize()).collect();
    }
    let min = q.valeur_min.map(decimal_de);
    let max = q.valeur_max.map(decimal_de);
    let pas = q.pas.map(decimal_de).filter(|p| *p > Decimal::ZERO);
    // Le pas compte depuis le minimum, sinon depuis 0 (comme le contrôle).
    let depart = min.unwrap_or_default();
    // Calculs contrôlés : un nombre hors limites (fixé par une règle…) n'a pas de proposition.
    let sur_pas = |x: Decimal, arrondi: fn(&Decimal) -> Decimal| match pas {
        None => Some(x),
        Some(p) => pas_depuis(x, depart, p).and_then(|k| arrondi(&k).checked_mul(p)).and_then(|y| depart.checked_add(y)),
    };
    let bas = |x: Decimal| sur_pas(x, Decimal::floor);
    let haut = |x: Decimal| sur_pas(x, Decimal::ceil);
    let accepte = |x: &Decimal| min.is_none_or(|m| *x >= m) && max.is_none_or(|m| *x <= m);
    let candidats: Vec<Option<Decimal>> = match (min, max, pas) {
        (Some(m), _, _) if n < m => vec![haut(m)],
        (_, Some(m), _) if n > m => vec![bas(m)],
        (_, _, Some(p)) if pas_depuis(n, depart, p).is_some_and(|k| !k.fract().is_zero()) => vec![bas(n), haut(n)],
        _ => Vec::new(),
    };
    let mut liste: Vec<Decimal> = candidats.into_iter().flatten().filter(accepte).map(|x| x.normalize()).collect();
    liste.dedup();
    liste
}

/// « Choisissez au moins N réponse(s). » (singulier jusqu'à 1, comme en français).
fn message_choix_min(min: i64) -> String {
    if min > 1 {
        tr!("Choisissez au moins {nombre} réponses.", nombre = min)
    } else {
        tr!("Choisissez au moins {nombre} réponse.", nombre = min)
    }
}

/// Bornes, pas, nombre de choix, couleur, date : le message, si la valeur ne convient pas.
fn message_invalide(q: &Question, v: &Valeur) -> Option<String> {
    let unite = q.unite.as_deref().map(|u| format!(" {u}")).unwrap_or_default();
    let d = decimal_de;
    match (q.type_question, v) {
        (TypeQuestion::Nombre, Valeur::Nombre(n)) => {
            if let Some(min) = q.valeur_min.map(d) {
                if *n < min {
                    return Some(tr!("Au moins {valeur}.", valeur = format!("{}{unite}", nombre_lisible(min))));
                }
            }
            if let Some(max) = q.valeur_max.map(d) {
                if *n > max {
                    return Some(tr!("Au plus {valeur}.", valeur = format!("{}{unite}", nombre_lisible(max))));
                }
            }
            // Valeurs exactes (étape U3) : la liste remplace le pas.
            if q.exactes {
                let standards: Vec<Decimal> = q.standards.iter().map(|x| d(*x)).collect();
                if !standards.contains(n) {
                    let textes: Vec<String> = standards.iter().map(|x| nombre_lisible(*x)).collect();
                    let liste = match textes.len() {
                        0 => String::new(),
                        1 => textes[0].clone(),
                        k if k > 8 => tr!("{debut}, … ou {dernier}", debut = textes[..6].join(", "), dernier = textes[k - 1]),
                        k => tr!("{debut} ou {dernier}", debut = textes[..k - 1].join(", "), dernier = textes[k - 1]),
                    };
                    return Some(tr!("Valeurs standard : {liste}.", liste = format!("{liste}{unite}")));
                }
                return None;
            }
            if let Some(pas) = q.pas.map(d).filter(|p| !p.is_zero()) {
                let depart = q.valeur_min.map(d).unwrap_or_default();
                match pas_depuis(*n, depart, pas) {
                    Some(k) if k.fract().is_zero() => {}
                    Some(_) => return Some(tr!("Par pas de {valeur}.", valeur = format!("{}{unite}", nombre_lisible(pas)))),
                    None => return Some(tr!("Nombre trop grand (moins d'un million de milliards).")),
                }
            }
            None
        }
        (TypeQuestion::ChoixMultiple, Valeur::Liste(l)) => {
            let n = l.len() as i64;
            match (q.choix_min, q.choix_max) {
                (Some(min), _) if n < min => Some(message_choix_min(min)),
                (_, Some(max)) if n > max => Some(if max > 1 {
                    tr!("Choisissez au plus {nombre} réponses.", nombre = max)
                } else {
                    tr!("Choisissez au plus {nombre} réponse.", nombre = max)
                }),
                _ => None,
            }
        }
        (TypeQuestion::Couleur, Valeur::Texte(t)) => {
            let ok = t.len() == 7 && t.starts_with('#') && t[1..].chars().all(|c| c.is_ascii_hexdigit());
            (!ok).then(|| tr!("Couleur attendue, au format #RRVVBB."))
        }
        (TypeQuestion::Date, Valeur::Texte(t)) => {
            // AAAA-MM-JJ exactement (audit : « 2026-1-5 » passait et se comparait mal).
            let ok = t.len() == 10 && chrono::NaiveDate::parse_from_str(t, "%Y-%m-%d").is_ok();
            (!ok).then(|| tr!("Date attendue (AAAA-MM-JJ)."))
        }
        _ => None,
    }
}
