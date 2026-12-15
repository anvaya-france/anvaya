//! Pourquoi une réponse est grisée (étape U1) : la condition qui la retire (« Réponses
//! proposées si » de la question, puis « disponible si » de la réponse) est relue morceau par
//! morceau, et chaque morceau faux devient une phrase (« Largeur : au moins 700 mm
//! (actuellement 600 mm) »). Ce qui ne se traduit pas est cité tel quel et marqué technique
//! (masqué en mode client). Règles : docs/configurateur.md.

use std::collections::HashMap;

use rusqlite::Connection;
use serde::Serialize;

use super::etat::{renseignee, Noeud};
use super::modele::{Question, Reponse, TypeQuestion};
use super::texte;
use crate::error::Resultat;
use crate::expression::evaluation::{evaluer, verite, Contexte, Valeur};
use crate::expression::syntaxe::{CibleDans, Genre, Noeud as Terme, OpBinaire, OpUnaire, Reference};
use crate::expression::{Etendue, Expression};

/// Une raison, en français.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Motif {
    pub texte: String,
    /// La formule est citée telle quelle : utile au paramétreur, masquée en mode client.
    pub technique: bool,
}

/// Pourquoi une réponse est grisée.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Indisponibilite {
    pub motifs: Vec<Motif>,
}

struct ProprieteLexique {
    nom: String,
    unite: Option<String>,
    /// Libellés des valeurs d'une propriété « liste », par code.
    valeurs: HashMap<String, String>,
}

/// Noms lisibles des propriétés et des variables du catalogue.
#[derive(Default)]
pub struct Lexique {
    proprietes: HashMap<String, ProprieteLexique>,
    variables: HashMap<String, String>,
}

impl Lexique {
    pub fn charger(conn: &Connection) -> Resultat<Self> {
        let mut proprietes: HashMap<String, ProprieteLexique> = HashMap::new();
        let mut stmt = conn.prepare(
            "SELECT p.code, p.nom, u.code FROM proprietes p LEFT JOIN unites u ON u.id = p.unite_id
              WHERE p.catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre')",
        )?;
        for l in stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?)))? {
            let (code, nom, unite) = l?;
            proprietes.insert(code, ProprieteLexique { nom, unite, valeurs: HashMap::new() });
        }
        let mut stmt = conn.prepare("SELECT p.code, v.code, v.libelle FROM proprietes_valeurs v JOIN proprietes p ON p.id = v.propriete_id")?;
        for l in stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))? {
            let (p, code, libelle) = l?;
            if let Some(def) = proprietes.get_mut(&p) {
                def.valeurs.insert(code.to_lowercase(), libelle);
            }
        }
        let variables = conn
            .prepare(
                "SELECT code, description FROM variables
                  WHERE catalogue_id = (SELECT id FROM catalogues WHERE type = 'propre') AND trim(coalesce(description, '')) <> ''",
            )?
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Self { proprietes, variables })
    }
}

/// « Sans motif connu » : rien ne s'explique mieux.
const SANS_MOTIF: &str = "Indisponible avec ces choix.";

/// Pourquoi la réponse `r` de la question `q` est grisée dans ce nœud (la configuration est
/// déjà évaluée). Les conditions sont relues dans le même ordre que le moteur.
pub fn indisponibilite(n: &Noeud, q: &Question, r: &Reponse, lexique: &Lexique) -> Indisponibilite {
    let ctx = n.contexte_reponse(r);
    let mut motifs = Vec::new();
    // Une « Réponses proposées si » qui ne s'évalue pas laisse la réponse proposée ; un
    // « disponible si » qui ne s'évalue pas la grise.
    for (texte, filtre) in [(renseignee(&q.reponses_si), true), (renseignee(&r.disponible_si), false)] {
        let Some(texte) = texte else { continue };
        let expression = match Expression::analyser(texte) {
            Ok(e) => e,
            Err(e) if !filtre => {
                motifs.push(Motif { texte: format!("Condition à revoir dans le modèle : {}", e.message), technique: true });
                break;
            }
            Err(_) => continue,
        };
        match expression.condition(&ctx) {
            Ok(true) => continue,
            Ok(false) => {
                let lecteur = Lecteur { ctx: &ctx, noeud: n, lexique, texte };
                motifs = lecteur.faux(&expression.racine);
                break;
            }
            Err(e) if !filtre => {
                motifs.push(Motif { texte: format!("Condition à revoir dans le modèle : {}", e.message), technique: true });
                break;
            }
            Err(_) => continue,
        }
    }
    if motifs.is_empty() {
        motifs.push(Motif { texte: SANS_MOTIF.into(), technique: false });
    }
    Indisponibilite { motifs }
}

/// À qui se rapporte la valeur citée : la réponse examinée, une autre question, ou ce produit.
#[derive(Debug, Clone, PartialEq)]
enum Porteur {
    /// La réponse grisée elle-même (`reponse.puissance`).
    Reponse,
    /// La réponse choisie à une autre question (`processeur.socket`) : son libellé.
    Question(String),
    Produit,
}

/// Ce que désigne une référence, pour l'écrire.
struct Sujet<'a> {
    nom: String,
    unite: Option<String>,
    /// Question à choix : les codes s'écrivent avec le libellé de leur réponse.
    question: Option<&'a Question>,
    propriete: Option<&'a ProprieteLexique>,
    porteur: Porteur,
}

/// « dessin_couleur » → « Dessin couleur ».
fn humain(code: &str) -> String {
    let t = code.replace('_', " ");
    let mut c = t.chars();
    c.next().map(|p| p.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// Partie d'une formule, telle qu'écrite (étendue en caractères).
fn extrait(texte: &str, e: Etendue) -> String {
    texte.chars().skip(e.debut).take(e.fin.saturating_sub(e.debut)).collect::<String>().trim().to_string()
}

fn est_comparaison(op: OpBinaire) -> bool {
    matches!(op, OpBinaire::Egal | OpBinaire::Different | OpBinaire::Inf | OpBinaire::InfEgal | OpBinaire::Sup | OpBinaire::SupEgal)
}

/// `a op b` ⇔ `b miroir(op) a`.
fn miroir(op: OpBinaire) -> OpBinaire {
    match op {
        OpBinaire::Inf => OpBinaire::Sup,
        OpBinaire::InfEgal => OpBinaire::SupEgal,
        OpBinaire::Sup => OpBinaire::Inf,
        OpBinaire::SupEgal => OpBinaire::InfEgal,
        autre => autre,
    }
}

/// `NOT (a op b)` ⇔ `a contraire(op) b`.
fn contraire(op: OpBinaire) -> OpBinaire {
    match op {
        OpBinaire::Egal => OpBinaire::Different,
        OpBinaire::Different => OpBinaire::Egal,
        OpBinaire::Inf => OpBinaire::SupEgal,
        OpBinaire::InfEgal => OpBinaire::Sup,
        OpBinaire::Sup => OpBinaire::InfEgal,
        OpBinaire::SupEgal => OpBinaire::Inf,
        autre => autre,
    }
}

/// Ce qu'il faut, devant la valeur attendue.
fn attente(op: OpBinaire) -> &'static str {
    match op {
        OpBinaire::SupEgal => "au moins ",
        OpBinaire::Sup => "plus de ",
        OpBinaire::InfEgal => "au plus ",
        OpBinaire::Inf => "moins de ",
        OpBinaire::Different => "autre que ",
        _ => "",
    }
}

fn reference(t: &Terme) -> Option<&Reference> {
    match &t.genre {
        Genre::Reference(r) => Some(r),
        _ => None,
    }
}

/// Relit une condition fausse dans le contexte de la réponse examinée.
struct Lecteur<'a, 'm> {
    ctx: &'a dyn Contexte,
    noeud: &'a Noeud<'m>,
    lexique: &'a Lexique,
    texte: &'a str,
}

impl<'a, 'm> Lecteur<'a, 'm> {
    fn valeur(&self, t: &Terme) -> Option<Valeur> {
        evaluer(t, self.ctx).ok()
    }

    fn vrai(&self, t: &Terme) -> Option<bool> {
        self.valeur(t).and_then(|v| verite(&v, t.etendue).ok())
    }

    /// Le terme cité tel quel (repli, technique).
    fn brut(&self, t: &Terme) -> Vec<Motif> {
        vec![Motif { texte: format!("Condition non remplie : {}", extrait(self.texte, t.etendue)), technique: true }]
    }

    /// Phrases pour un terme faux.
    fn faux(&self, t: &Terme) -> Vec<Motif> {
        match &t.genre {
            Genre::Binaire(OpBinaire::Et, g, d) => {
                let mut motifs = Vec::new();
                for x in [g, d] {
                    if self.vrai(x) != Some(true) {
                        motifs.extend(self.faux(x));
                    }
                }
                if motifs.is_empty() {
                    self.brut(t)
                } else {
                    motifs
                }
            }
            Genre::Binaire(OpBinaire::Ou, g, d) => {
                let a = self.faux(g);
                let b = self.faux(d);
                let technique = a.iter().chain(&b).any(|m| m.technique);
                let joindre = |l: &[Motif]| l.iter().map(|m| m.texte.as_str()).collect::<Vec<_>>().join(" ; ");
                vec![Motif { texte: format!("{} ; ou {}", joindre(&a), joindre(&b)), technique }]
            }
            Genre::Binaire(op, g, d) if est_comparaison(*op) => self.comparaison(*op, g, d, t),
            Genre::Unaire(OpUnaire::Non, x) => match &x.genre {
                Genre::Binaire(op, g, d) if est_comparaison(*op) => self.comparaison(contraire(*op), g, d, t),
                Genre::Dans(g, cible) => self.dans(g, cible, true, t),
                Genre::Reference(_) => self.oui_non(x, false, t),
                _ => self.brut(t),
            },
            Genre::Dans(g, cible) => self.dans(g, cible, false, t),
            Genre::Reference(_) => self.oui_non(t, true, t),
            _ => self.brut(t),
        }
    }

    /// Ce que désigne une référence ; `None` pour un sous-produit numéroté.
    fn sujet(&self, r: &Reference) -> Option<Sujet<'a>> {
        if r.index.is_some() {
            return None;
        }
        let modele: &'a super::modele::ModeleCharge = self.noeud.modele;
        let lexique: &'a Lexique = self.lexique;
        let par_propriete = |p: &str, porteur: Porteur| {
            let def = lexique.proprietes.get(p);
            Sujet { nom: def.map_or_else(|| humain(p), |d| d.nom.clone()), unite: def.and_then(|d| d.unite.clone()), question: None, propriete: def, porteur }
        };
        Some(match (r.racine.as_str(), r.champ.as_ref().map(|(c, _)| c.as_str())) {
            ("reponse", Some("code")) => Sujet { nom: "Code".into(), unite: None, question: None, propriete: None, porteur: Porteur::Reponse },
            ("reponse", Some("designation")) => Sujet { nom: "Désignation".into(), unite: None, question: None, propriete: None, porteur: Porteur::Reponse },
            ("reponse", Some(p)) => par_propriete(p, Porteur::Reponse),
            ("article", Some(p)) => par_propriete(p, Porteur::Produit),
            ("parent", Some(c)) => Sujet { nom: humain(c), unite: None, question: None, propriete: None, porteur: Porteur::Produit },
            ("client", Some("tarif")) => Sujet { nom: "Liste de prix".into(), unite: None, question: None, propriete: None, porteur: Porteur::Produit },
            ("client", Some(_)) => Sujet { nom: "Client".into(), unite: None, question: None, propriete: None, porteur: Porteur::Produit },
            (q, Some(p)) if modele.question(q).is_some() => {
                let libelle = modele.question(q).map(|q| q.libelle.clone()).unwrap_or_default();
                par_propriete(p, Porteur::Question(libelle))
            }
            ("quantite", None) => Sujet { nom: "Quantité".into(), unite: None, question: None, propriete: None, porteur: Porteur::Produit },
            (code, None) => match modele.question(code) {
                Some(q) => Sujet { nom: q.libelle.clone(), unite: q.unite.clone(), question: Some(q), propriete: None, porteur: Porteur::Produit },
                None => Sujet {
                    nom: lexique.variables.get(code).cloned().unwrap_or_else(|| humain(code)),
                    unite: None,
                    question: None,
                    propriete: lexique.proprietes.get(code),
                    porteur: Porteur::Produit,
                },
            },
            (autre, Some(c)) => Sujet { nom: humain(&format!("{autre} {c}")), unite: None, question: None, propriete: None, porteur: Porteur::Produit },
        })
    }

    /// Une valeur écrite pour ce sujet : libellé de la réponse, de la valeur de liste, unité.
    fn ecrire(&self, v: &Valeur, s: &Sujet) -> String {
        let code = |c: &str| -> String {
            if let Some(r) = s.question.filter(|q| q.type_question.est_choix()).and_then(|q| q.reponse(c)) {
                return r.libelle.clone();
            }
            if let Some(l) = s.propriete.and_then(|p| p.valeurs.get(&c.to_lowercase())) {
                return l.clone();
            }
            c.to_string()
        };
        match v {
            Valeur::Null => "non renseigné".into(),
            Valeur::Nombre(n) => format!("{}{}", texte::nombre_fr(*n), s.unite.as_deref().map(|u| format!(" {u}")).unwrap_or_default()),
            Valeur::Texte(t) => code(t),
            Valeur::Booleen(b) => if *b { "oui" } else { "non" }.into(),
            Valeur::Liste(l) if l.is_empty() => "aucune".into(),
            Valeur::Liste(l) => l.iter().map(|c| code(c)).collect::<Vec<_>>().join(", "),
        }
    }

    /// « actuellement 600 mm », « cette réponse : 550 », « « Processeur » : AM5 ».
    fn etat(&self, s: &Sujet, v: &Valeur) -> String {
        let valeur = self.ecrire(v, s);
        match &s.porteur {
            Porteur::Reponse => format!("cette réponse : {valeur}"),
            Porteur::Question(q) => format!("« {q} » : {valeur}"),
            Porteur::Produit if *v == Valeur::Null => valeur,
            Porteur::Produit => format!("actuellement {valeur}"),
        }
    }

    /// `gauche op droite` est faux : ce qu'il faudrait, et ce qu'il y a.
    fn comparaison(&self, op: OpBinaire, g: &Terme, d: &Terme, t: &Terme) -> Vec<Motif> {
        // La référence d'abord : « 700 <= largeur » se lit « largeur >= 700 ».
        let (op, g, d) = if reference(g).is_none() && reference(d).is_some() { (miroir(op), d, g) } else { (op, g, d) };
        let (Some(attendu), Some(actuel)) = (self.valeur(d), self.valeur(g)) else { return self.brut(t) };
        let Some(sujet) = reference(g).and_then(|r| self.sujet(r)) else {
            // Un calcul à gauche (« largeur * hauteur ») : cité tel quel.
            let neutre = Sujet { nom: String::new(), unite: None, question: None, propriete: None, porteur: Porteur::Produit };
            return vec![Motif {
                texte: format!(
                    "« {} » : {}{} (actuellement {})",
                    extrait(self.texte, g.etendue),
                    attente(op),
                    self.ecrire(&attendu, &neutre),
                    self.ecrire(&actuel, &neutre)
                ),
                technique: true,
            }];
        };
        // La valeur attendue s'écrit avec son propre sujet quand c'est une référence (le
        // socket du processeur), sinon avec celui de gauche (unité, libellés).
        let sujet_droit = reference(d).and_then(|r| self.sujet(r));
        let ecrite = self.ecrire(&attendu, sujet_droit.as_ref().filter(|s| s.question.is_some() || s.propriete.is_some()).unwrap_or(&sujet));
        let source = match sujet_droit.as_ref().map(|s| (&s.porteur, s.question)) {
            Some((Porteur::Question(q), _)) => format!(", {} « {q} »", if op == OpBinaire::Egal { "comme" } else { "selon" }),
            Some((Porteur::Produit, Some(q))) => format!(", {} « {} »", if op == OpBinaire::Egal { "comme" } else { "selon" }, q.libelle),
            Some((Porteur::Reponse, _)) => ", selon cette réponse".into(),
            _ => String::new(),
        };
        vec![Motif { texte: format!("{} : {}{ecrite}{source} ({})", sujet.nom, attente(op), self.etat(&sujet, &actuel)), technique: false }]
    }

    /// `x IN (…)` ou `'code' IN question_multiple` est faux (ou vrai, sous un NOT).
    fn dans(&self, g: &Terme, cible: &CibleDans, negation: bool, t: &Terme) -> Vec<Motif> {
        match (reference(g).and_then(|r| self.sujet(r)), cible) {
            // usage IN ('route', 'gravel')
            (Some(sujet), CibleDans::Liste(elements)) => {
                let Some(actuel) = self.valeur(g) else { return self.brut(t) };
                let mut valeurs = Vec::new();
                for e in elements {
                    let Some(v) = self.valeur(e) else { return self.brut(t) };
                    valeurs.push(self.ecrire(&v, &sujet));
                }
                let attendu = if negation { format!("autre que {}", valeurs.join(", ")) } else { valeurs.join(" ou ") };
                vec![Motif { texte: format!("{} : {attendu} ({})", sujet.nom, self.etat(&sujet, &actuel)), technique: false }]
            }
            // 'acc-porte' IN accessoires
            (None, CibleDans::Valeur(v)) => {
                let (Some(sujet), Some(code), Some(actuel)) = (reference(v).and_then(|r| self.sujet(r)), self.valeur(g), self.valeur(v)) else {
                    return self.brut(t);
                };
                let element = self.ecrire(&code, &sujet);
                let attendu = if negation { format!("sans {element}") } else { format!("avec {element}") };
                vec![Motif { texte: format!("{} : {attendu} ({})", sujet.nom, self.etat(&sujet, &actuel)), technique: false }]
            }
            _ => self.brut(t),
        }
    }

    /// Une référence oui/non seule (`reponse.accepte_atx`, ou sous un NOT) qui devrait valoir
    /// `attendu` ; `t` est le terme entier, cité en repli.
    fn oui_non(&self, x: &Terme, attendu: bool, t: &Terme) -> Vec<Motif> {
        let (Some(sujet), Some(actuel)) = (reference(x).and_then(|r| self.sujet(r)), self.valeur(x)) else { return self.brut(t) };
        let attendu = if attendu { "oui" } else { "non" };
        vec![Motif { texte: format!("{} : {attendu} ({})", sujet.nom, self.etat(&sujet, &actuel)), technique: false }]
    }
}

/// Réponses grisées d'une question visible, par code (la configuration est évaluée).
pub fn indisponibilites(n: &Noeud, q: &Question, lexique: &Lexique) -> HashMap<String, Indisponibilite> {
    let Some(codes) = n.indisponibles.get(&q.code) else { return HashMap::new() };
    if !matches!(q.type_question, TypeQuestion::ChoixUnique | TypeQuestion::ChoixMultiple) {
        return HashMap::new();
    }
    q.reponses.iter().filter(|r| codes.contains(&r.code)).map(|r| (r.code.clone(), indisponibilite(n, q, r, lexique))).collect()
}

/// Vrai si une réponse est grisée quelque part dans la configuration (sous-produits compris) :
/// le lexique n'est chargé qu'alors.
pub fn a_des_grisees(n: &Noeud) -> bool {
    n.indisponibles.values().any(|s| !s.is_empty()) || n.enfants.iter().flatten().any(a_des_grisees)
}
