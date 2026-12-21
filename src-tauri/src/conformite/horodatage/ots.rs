//! Preuves OpenTimestamps : lecture, écriture et parcours du format binaire (`.ots`), sans
//! dépendance. Une preuve est un arbre : à partir d'un message (ici l'empreinte de la tête du
//! journal), des opérations (ajout d'octets avant ou après, SHA-256…) mènent à des attestations :
//! « en attente » chez un calendrier, ou « bloc Bitcoin n° h » (le message obtenu est alors la
//! racine de Merkle du bloc, octets inversés par rapport à l'affichage des explorateurs).
//! Format : https://github.com/opentimestamps/python-opentimestamps (core/timestamp.py, op.py).

use sha2::{Digest, Sha256};

/// En-tête d'un fichier de preuve.
pub const MAGIE: &[u8] = b"\x00OpenTimestamps\x00\x00Proof\x00\xbf\x89\xe2\xe8\x84\xe8\x92\x94";
const VERSION: u8 = 1;
const OP_SHA256: u8 = 0x08;
const ATTESTATION_EN_ATTENTE: [u8; 8] = [0x83, 0xdf, 0xe3, 0x0d, 0x2e, 0xf9, 0x0c, 0x8e];
const ATTESTATION_BITCOIN: [u8; 8] = [0x05, 0x88, 0x96, 0x0d, 0x73, 0xd7, 0x19, 0x01];
/// Garde-fous contre une preuve piégée.
const PROFONDEUR_MAX: usize = 256;
const MESSAGE_MAX: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    Sha256,
    Ajout(Vec<u8>),
    Prefixe(Vec<u8>),
    Inverse,
    Hexa,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Attestation {
    /// Chez ce calendrier, en attente du bloc Bitcoin.
    EnAttente(String),
    /// Racine de Merkle du bloc Bitcoin de cette hauteur.
    Bitcoin(u64),
    /// Une autre attestation (autre chaîne) : gardée telle quelle.
    Autre([u8; 8], Vec<u8>),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Preuve {
    pub attestations: Vec<Attestation>,
    pub ops: Vec<(Op, Preuve)>,
}

impl Op {
    pub fn appliquer(&self, msg: &[u8]) -> Result<Vec<u8>, String> {
        let r = match self {
            Op::Sha256 => Sha256::digest(msg).to_vec(),
            Op::Ajout(a) => [msg, a].concat(),
            Op::Prefixe(p) => [p.as_slice(), msg].concat(),
            Op::Inverse => msg.iter().rev().copied().collect(),
            Op::Hexa => crate::conformite::cles::hex(msg).into_bytes(),
        };
        if r.len() > MESSAGE_MAX {
            return Err("message trop long".into()); // i18n-ignorer : détail technique
        }
        Ok(r)
    }
}

// --- Lecture -----------------------------------------------------------------------------------

struct Lecteur<'a> {
    o: &'a [u8],
    i: usize,
}

impl<'a> Lecteur<'a> {
    fn octet(&mut self) -> Result<u8, String> {
        let b = *self.o.get(self.i).ok_or("preuve tronquée")?; // i18n-ignorer : détail technique
        self.i += 1;
        Ok(b)
    }
    fn octets(&mut self, n: usize) -> Result<&'a [u8], String> {
        let fin = self.i.checked_add(n).ok_or("preuve illisible")?; // i18n-ignorer : détail technique
        let r = self.o.get(self.i..fin).ok_or("preuve tronquée")?; // i18n-ignorer : détail technique
        self.i = fin;
        Ok(r)
    }
    fn varuint(&mut self) -> Result<u64, String> {
        let mut v = 0u64;
        for decalage in (0..64).step_by(7) {
            let b = self.octet()?;
            v |= u64::from(b & 0x7f) << decalage;
            if b & 0x80 == 0 {
                return Ok(v);
            }
        }
        Err("entier trop long".into()) // i18n-ignorer : détail technique
    }
    fn varbytes(&mut self, max: usize) -> Result<&'a [u8], String> {
        let n = self.varuint()? as usize;
        if n > max {
            return Err("champ trop long".into()); // i18n-ignorer : détail technique
        }
        self.octets(n)
    }
}

fn lire_element(l: &mut Lecteur<'_>, etiquette: u8, msg: &[u8], p: &mut Preuve, profondeur: usize) -> Result<(), String> {
    if etiquette == 0x00 {
        let t: [u8; 8] = l.octets(8)?.try_into().map_err(|_| "attestation tronquée".to_string())?; // i18n-ignorer : détail technique
        let charge = l.varbytes(8192)?;
        let mut c = Lecteur { o: charge, i: 0 };
        p.attestations.push(match t {
            ATTESTATION_EN_ATTENTE => Attestation::EnAttente(String::from_utf8_lossy(c.varbytes(1000)?).into_owned()),
            ATTESTATION_BITCOIN => Attestation::Bitcoin(c.varuint()?),
            _ => Attestation::Autre(t, charge.to_vec()),
        });
        return Ok(());
    }
    let op = match etiquette {
        OP_SHA256 => Op::Sha256,
        0xf0 => Op::Ajout(l.varbytes(MESSAGE_MAX)?.to_vec()),
        0xf1 => Op::Prefixe(l.varbytes(MESSAGE_MAX)?.to_vec()),
        0xf2 => Op::Inverse,
        0xf3 => Op::Hexa,
        autre => return Err(format!("opération 0x{autre:02x} non prise en charge")), // i18n-ignorer : détail technique
    };
    let suite = op.appliquer(msg)?;
    let sous = lire_preuve(l, &suite, profondeur + 1)?;
    p.ops.push((op, sous));
    Ok(())
}

fn lire_preuve(l: &mut Lecteur<'_>, msg: &[u8], profondeur: usize) -> Result<Preuve, String> {
    if profondeur > PROFONDEUR_MAX {
        return Err("preuve trop profonde".into()); // i18n-ignorer : détail technique
    }
    let mut p = Preuve::default();
    let mut etiquette = l.octet()?;
    while etiquette == 0xff {
        let e = l.octet()?;
        lire_element(l, e, msg, &mut p, profondeur)?;
        etiquette = l.octet()?;
    }
    lire_element(l, etiquette, msg, &mut p, profondeur)?;
    Ok(p)
}

/// Une preuve envoyée par un calendrier, pour le message `msg`.
pub fn lire(octets: &[u8], msg: &[u8]) -> Result<Preuve, String> {
    let mut l = Lecteur { o: octets, i: 0 };
    let p = lire_preuve(&mut l, msg, 0)?;
    if l.i != octets.len() {
        return Err("octets en trop après la preuve".into()); // i18n-ignorer : détail technique
    }
    Ok(p)
}

/// Un fichier `.ots` : l'empreinte horodatée et sa preuve.
pub fn lire_fichier(octets: &[u8]) -> Result<([u8; 32], Preuve), String> {
    let mut l = Lecteur { o: octets, i: 0 };
    if l.octets(MAGIE.len())? != MAGIE {
        return Err("ce n'est pas une preuve OpenTimestamps".into()); // i18n-ignorer : détail technique
    }
    if l.varuint()? != u64::from(VERSION) || l.octet()? != OP_SHA256 {
        return Err("version ou empreinte de preuve non prise en charge".into()); // i18n-ignorer : détail technique
    }
    let empreinte: [u8; 32] = l.octets(32)?.try_into().map_err(|_| "empreinte tronquée".to_string())?; // i18n-ignorer : détail technique
    let p = lire_preuve(&mut l, &empreinte, 0)?;
    if l.i != octets.len() {
        return Err("octets en trop après la preuve".into()); // i18n-ignorer : détail technique
    }
    Ok((empreinte, p))
}

// --- Écriture ----------------------------------------------------------------------------------

fn varuint(mut v: u64, o: &mut Vec<u8>) {
    loop {
        let b = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            o.push(b);
            return;
        }
        o.push(b | 0x80);
    }
}

fn varbytes(b: &[u8], o: &mut Vec<u8>) {
    varuint(b.len() as u64, o);
    o.extend_from_slice(b);
}

fn ecrire_preuve(p: &Preuve, o: &mut Vec<u8>) {
    let total = p.attestations.len() + p.ops.len();
    let mut n = 0;
    let mut separateur = |o: &mut Vec<u8>| {
        n += 1;
        if n < total {
            o.push(0xff);
        }
    };
    for a in &p.attestations {
        separateur(o);
        o.push(0x00);
        let mut charge = Vec::new();
        let etiquette = match a {
            Attestation::EnAttente(uri) => {
                varbytes(uri.as_bytes(), &mut charge);
                ATTESTATION_EN_ATTENTE
            }
            Attestation::Bitcoin(h) => {
                varuint(*h, &mut charge);
                ATTESTATION_BITCOIN
            }
            Attestation::Autre(t, c) => {
                charge = c.clone();
                *t
            }
        };
        o.extend_from_slice(&etiquette);
        varbytes(&charge, o);
    }
    for (op, sous) in &p.ops {
        separateur(o);
        match op {
            Op::Sha256 => o.push(OP_SHA256),
            Op::Ajout(a) => {
                o.push(0xf0);
                varbytes(a, o);
            }
            Op::Prefixe(a) => {
                o.push(0xf1);
                varbytes(a, o);
            }
            Op::Inverse => o.push(0xf2),
            Op::Hexa => o.push(0xf3),
        }
        ecrire_preuve(sous, o);
    }
}

/// Une preuve seule, comme la renvoie un calendrier.
#[cfg(test)]
pub fn serialiser(p: &Preuve) -> Vec<u8> {
    let mut o = Vec::new();
    ecrire_preuve(p, &mut o);
    o
}

/// Le fichier `.ots` de l'empreinte et de sa preuve.
pub fn fichier(empreinte: &[u8; 32], p: &Preuve) -> Vec<u8> {
    let mut o = MAGIE.to_vec();
    o.push(VERSION);
    o.push(OP_SHA256);
    o.extend_from_slice(empreinte);
    ecrire_preuve(p, &mut o);
    o
}

// --- Parcours ----------------------------------------------------------------------------------

/// Ajoute à `p` les branches et attestations de `autre` (même message).
pub fn fusionner(p: &mut Preuve, autre: Preuve) {
    for a in autre.attestations {
        if !p.attestations.contains(&a) {
            p.attestations.push(a);
        }
    }
    for (op, sous) in autre.ops {
        match p.ops.iter_mut().find(|(o, _)| *o == op) {
            Some((_, existant)) => fusionner(existant, sous),
            None => p.ops.push((op, sous)),
        }
    }
}

/// Les attestations en attente : (message à ce point, calendrier).
pub fn en_attente(p: &Preuve, msg: &[u8]) -> Vec<(Vec<u8>, String)> {
    let mut r = Vec::new();
    parcourir(p, msg, &mut |m, a| {
        if let Attestation::EnAttente(uri) = a {
            r.push((m.to_vec(), uri.clone()));
        }
    });
    r
}

/// Les attestations Bitcoin : (hauteur du bloc, racine de Merkle attendue telle que la preuve la
/// calcule, octets dans l'ordre interne de Bitcoin).
pub fn bitcoin(p: &Preuve, msg: &[u8]) -> Vec<(u64, Vec<u8>)> {
    let mut r = Vec::new();
    parcourir(p, msg, &mut |m, a| {
        if let Attestation::Bitcoin(h) = a {
            r.push((*h, m.to_vec()));
        }
    });
    r
}

fn parcourir(p: &Preuve, msg: &[u8], f: &mut dyn FnMut(&[u8], &Attestation)) {
    for a in &p.attestations {
        f(msg, a);
    }
    for (op, sous) in &p.ops {
        if let Ok(m) = op.appliquer(msg) {
            parcourir(sous, &m, f);
        }
    }
}

/// Remplace l'attestation en attente de `uri`, au point dont le message est `cible`, par la
/// preuve complétée que le calendrier a renvoyée. Vrai si elle a été trouvée.
pub fn completer(p: &mut Preuve, msg: &[u8], cible: &[u8], uri: &str, complement: Preuve) -> bool {
    let mut complement = Some(complement);
    completer_dans(p, msg, cible, uri, &mut complement)
}

fn completer_dans(p: &mut Preuve, msg: &[u8], cible: &[u8], uri: &str, complement: &mut Option<Preuve>) -> bool {
    if msg == cible {
        if let Some(i) = p.attestations.iter().position(|a| matches!(a, Attestation::EnAttente(u) if u == uri)) {
            p.attestations.remove(i);
            if let Some(c) = complement.take() {
                fusionner(p, c);
            }
            return true;
        }
    }
    for (op, sous) in &mut p.ops {
        if let Ok(m) = op.appliquer(msg)
            && completer_dans(sous, &m, cible, uri, complement)
        {
            return true;
        }
    }
    false
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Une preuve comme celle d'un calendrier : ajout, préfixe, SHA-256, attestation en attente.
    pub(crate) fn preuve_calendrier(uri: &str) -> Preuve {
        Preuve {
            attestations: vec![],
            ops: vec![(
                Op::Ajout(vec![1, 2, 3]),
                Preuve { attestations: vec![], ops: vec![(Op::Sha256, Preuve { attestations: vec![Attestation::EnAttente(uri.into())], ops: vec![] })] },
            )],
        }
    }

    #[test]
    fn aller_retour_et_parcours() {
        let e = [7u8; 32];
        let mut p = preuve_calendrier("https://alice.example");
        fusionner(&mut p, preuve_calendrier("https://bob.example"));
        fusionner(&mut p, Preuve { attestations: vec![], ops: vec![(Op::Prefixe(vec![9]), Preuve { attestations: vec![Attestation::Bitcoin(800_000)], ops: vec![] })] });
        let f = fichier(&e, &p);
        assert!(f.starts_with(MAGIE));
        let (lue, relue) = lire_fichier(&f).unwrap();
        assert_eq!(lue, e);
        assert_eq!(relue, p);
        let attente = en_attente(&relue, &e);
        assert_eq!(attente.len(), 2);
        let attendu = Sha256::digest([e.as_slice(), &[1, 2, 3]].concat()).to_vec();
        assert_eq!(attente[0], (attendu.clone(), "https://alice.example".into()));
        assert_eq!(bitcoin(&relue, &e), vec![(800_000, [&[9u8][..], &e].concat())]);
        assert!(lire_fichier(&f[..f.len() - 1]).is_err(), "preuve tronquée");
        assert!(lire(&[0xf0, 0xff, 0xff, 0xff, 0xff, 0x7f], &e).is_err(), "champ démesuré");
    }

    #[test]
    fn vraie_reponse_d_un_calendrier() {
        // Réponse de b.pool.opentimestamps.org du 21/12/2026 pour le SHA-256 de « anvaya fixture
        // horodatage ».
        let e: Vec<u8> = (0..64).step_by(2).map(|i| u8::from_str_radix(&"51539184b11c7e4c901595bab2426e0e45e4b2c357d9310cc6346e8c2d7ef4d5"[i..i + 2], 16).unwrap()).collect();
        let octets = include_bytes!("fixtures/calendrier-b.bin");
        let p = lire(octets, &e).unwrap();
        let attente = en_attente(&p, &e);
        assert_eq!(attente.len(), 1);
        assert!(attente[0].1.starts_with("https://") && attente[0].1.contains("calendar"), "{:?}", attente[0].1);
        assert_eq!(serialiser(&p), octets.to_vec(), "relue puis réécrite à l'identique");
    }

    #[test]
    fn completer_une_attente() {
        let e = [5u8; 32];
        let mut p = preuve_calendrier("https://alice.example");
        let (cible, uri) = en_attente(&p, &e).remove(0);
        let complement = Preuve { attestations: vec![], ops: vec![(Op::Sha256, Preuve { attestations: vec![Attestation::Bitcoin(42)], ops: vec![] })] };
        assert!(completer(&mut p, &e, &cible, &uri, complement));
        assert!(en_attente(&p, &e).is_empty());
        assert_eq!(bitcoin(&p, &e), vec![(42, Sha256::digest(&cible).to_vec())]);
        assert!(!completer(&mut p, &e, &cible, &uri, Preuve::default()), "plus rien à compléter");
    }
}
