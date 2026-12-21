//! Horodatage RFC 3161 : la requête (`TimeStampReq`) et la lecture de la réponse
//! (`TimeStampResp`), en DER, sans dépendance : la requête fait 69 octets, et la réponse n'est
//! lue que pour son statut, l'empreinte horodatée, la date, le nonce, le nom de l'autorité et
//! l'empreinte de son certificat. La signature CMS du jeton se vérifie avec OpenSSL
//! (`openssl ts -verify`, notice de l'archive fiscale).

use sha2::{Digest, Sha256};

/// Identifiant d'algorithme SHA-256 (OID 2.16.840.1.101.3.4.2.1, paramètres NULL).
const ALGO_SHA256: [u8; 15] = [0x30, 0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01, 0x05, 0x00];

/// `TimeStampReq` : version 1, empreinte SHA-256, nonce (8 octets, positif), `certReq` vrai.
pub fn requete(empreinte: &[u8; 32], nonce: &[u8; 8]) -> Vec<u8> {
    let mut imprint = vec![0x30, 0x31];
    imprint.extend_from_slice(&ALGO_SHA256);
    imprint.extend_from_slice(&[0x04, 0x20]);
    imprint.extend_from_slice(empreinte);
    let mut contenu = vec![0x02, 0x01, 0x01];
    contenu.extend_from_slice(&imprint);
    contenu.extend_from_slice(&[0x02, 0x08]);
    contenu.extend_from_slice(nonce);
    contenu.extend_from_slice(&[0x01, 0x01, 0xff]);
    let mut req = vec![0x30, contenu.len() as u8];
    req.extend_from_slice(&contenu);
    req
}

/// Un nonce DER positif et sans zéro de tête : premier octet entre 0x01 et 0x7f.
pub fn nonce(aleatoire: [u8; 8]) -> [u8; 8] {
    let mut n = aleatoire;
    n[0] = (n[0] & 0x7f) | 0x01;
    n
}

/// Ce qu'anvaya lit d'un jeton RFC 3161.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Jeton {
    /// `genTime`, au format `AAAA-MM-JJTHH:MM:SSZ`.
    pub date: String,
    /// Empreinte horodatée (`messageImprint.hashedMessage`).
    pub empreinte: Vec<u8>,
    pub nonce: Option<Vec<u8>>,
    /// Nom de l'autorité (champ `tsa`), s'il est donné.
    pub autorite: Option<String>,
    /// SHA-256 (hexadécimal) du premier certificat du jeton : celui de l'autorité.
    pub certificat: Option<String>,
}

/// Un élément DER : son étiquette, son contenu et l'élément entier.
#[derive(Debug, Clone, Copy)]
struct Tlv<'a> {
    etiquette: u8,
    contenu: &'a [u8],
    tout: &'a [u8],
}

fn lire_tlv(o: &[u8]) -> Result<(Tlv<'_>, &[u8]), String> {
    let illisible = || "réponse DER illisible".to_string(); // i18n-ignorer : détail technique
    let etiquette = *o.first().ok_or_else(illisible)?;
    if etiquette & 0x1f == 0x1f {
        return Err(illisible());
    }
    let premier = *o.get(1).ok_or_else(illisible)?;
    let (longueur, entete) = if premier < 0x80 {
        (premier as usize, 2)
    } else {
        let n = (premier & 0x7f) as usize;
        if n == 0 || n > 4 {
            return Err(illisible());
        }
        let octets = o.get(2..2 + n).ok_or_else(illisible)?;
        (octets.iter().fold(0usize, |l, b| (l << 8) | *b as usize), 2 + n)
    };
    let fin = entete.checked_add(longueur).ok_or_else(illisible)?;
    let tout = o.get(..fin).ok_or_else(illisible)?;
    Ok((Tlv { etiquette, contenu: &tout[entete..], tout }, &o[fin..]))
}

fn enfants(o: &[u8]) -> Result<Vec<Tlv<'_>>, String> {
    let mut reste = o;
    let mut liste = Vec::new();
    while !reste.is_empty() {
        let (t, suite) = lire_tlv(reste)?;
        liste.push(t);
        reste = suite;
    }
    Ok(liste)
}

fn attendre<'a>(liste: &[Tlv<'a>], i: usize, etiquette: u8, quoi: &str) -> Result<Tlv<'a>, String> {
    liste.get(i).copied().filter(|t| t.etiquette == etiquette).ok_or_else(|| format!("{quoi} absent")) // i18n-ignorer : détail technique
}

/// Les attributs d'un nom X.500 : (OID, texte), dans l'ordre.
fn attributs(t: &Tlv<'_>, sortie: &mut Vec<(Vec<u8>, String)>) {
    if t.etiquette & 0x20 == 0 {
        return;
    }
    let liste = enfants(t.contenu).unwrap_or_default();
    if let [oid, valeur] = liste.as_slice()
        && oid.etiquette == 0x06
        && matches!(valeur.etiquette, 0x0c | 0x13 | 0x16 | 0x1e)
    {
        sortie.push((oid.contenu.to_vec(), String::from_utf8_lossy(valeur.contenu).into_owned()));
        return;
    }
    for e in &liste {
        attributs(e, sortie);
    }
}

/// Le nom de l'autorité : son CN, sinon son organisation, sinon tout.
fn nom_autorite(t: &Tlv<'_>) -> Option<String> {
    let mut a = Vec::new();
    attributs(t, &mut a);
    let cherche = |oid: &[u8]| a.iter().find(|(o, _)| o == oid).map(|(_, v)| v.clone());
    cherche(&[0x55, 0x04, 0x03])
        .or_else(|| cherche(&[0x55, 0x04, 0x0a]))
        .or_else(|| (!a.is_empty()).then(|| a.iter().map(|(_, v)| v.as_str()).collect::<Vec<_>>().join(", ")))
}

/// `AAAAMMJJHHMMSS[.fff]Z` → `AAAA-MM-JJTHH:MM:SSZ`.
fn date_iso(g: &[u8]) -> Result<String, String> {
    let t = std::str::from_utf8(g).map_err(|_| "genTime illisible".to_string())?; // i18n-ignorer : détail technique
    if t.len() < 15 || !t.ends_with('Z') || !t[..14].bytes().all(|c| c.is_ascii_digit()) {
        return Err(format!("genTime illisible : {t}")); // i18n-ignorer : détail technique
    }
    Ok(format!("{}-{}-{}T{}:{}:{}Z", &t[0..4], &t[4..6], &t[6..8], &t[8..10], &t[10..12], &t[12..14]))
}

/// Lit une `TimeStampResp`. Une réponse refusée par l'autorité, ou mal formée, est une erreur.
pub fn lire_reponse(der: &[u8]) -> Result<Jeton, String> {
    let (resp, _) = lire_tlv(der)?;
    let parties = enfants(resp.contenu)?;
    let statut = attendre(&parties, 0, 0x30, "PKIStatusInfo")?; // i18n-ignorer : nom technique
    let code = attendre(&enfants(statut.contenu)?, 0, 0x02, "statut")?; // i18n-ignorer : nom technique
    if !matches!(code.contenu, [0] | [1]) {
        return Err(format!("demande refusée par l'autorité (statut {:?})", code.contenu)); // i18n-ignorer : détail technique
    }
    let jeton = attendre(&parties, 1, 0x30, "timeStampToken")?; // i18n-ignorer : nom technique
    let ci = enfants(jeton.contenu)?;
    let signed = attendre(&enfants(attendre(&ci, 1, 0xa0, "SignedData")?.contenu)?, 0, 0x30, "SignedData")?; // i18n-ignorer : nom technique
    let sd = enfants(signed.contenu)?;
    let encap = attendre(&sd, 2, 0x30, "encapContentInfo")?; // i18n-ignorer : nom technique
    let ec = enfants(encap.contenu)?;
    let econtent = attendre(&enfants(attendre(&ec, 1, 0xa0, "eContent")?.contenu)?, 0, 0x04, "eContent")?; // i18n-ignorer : nom technique
    let certificat = sd
        .iter()
        .skip(3)
        .find(|t| t.etiquette == 0xa0)
        .and_then(|c| enfants(c.contenu).ok()?.first().map(|cert| crate::conformite::cles::hex(&Sha256::digest(cert.tout))));

    let (tst, _) = lire_tlv(econtent.contenu)?;
    let champs = enfants(tst.contenu)?;
    let imprint = enfants(attendre(&champs, 2, 0x30, "messageImprint")?.contenu)?; // i18n-ignorer : nom technique
    let empreinte = attendre(&imprint, 1, 0x04, "hashedMessage")?.contenu.to_vec(); // i18n-ignorer : nom technique
    let date = date_iso(attendre(&champs, 4, 0x18, "genTime")?.contenu)?; // i18n-ignorer : nom technique
    let mut nonce = None;
    let mut autorite = None;
    for c in &champs[5..] {
        match c.etiquette {
            0x02 => nonce = Some(c.contenu.to_vec()),
            0xa0 => autorite = nom_autorite(c),
            _ => {}
        }
    }
    Ok(Jeton { date, empreinte, nonce, autorite, certificat })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Encode un élément DER (longueur courte ou longue).
    fn tlv(etiquette: u8, contenu: &[u8]) -> Vec<u8> {
        let mut o = vec![etiquette];
        let n = contenu.len();
        if n < 0x80 {
            o.push(n as u8);
        } else if n < 0x100 {
            o.extend_from_slice(&[0x81, n as u8]);
        } else {
            o.extend_from_slice(&[0x82, (n >> 8) as u8, n as u8]);
        }
        o.extend_from_slice(contenu);
        o
    }

    /// Une réponse comme celle d'une autorité, avec les champs qu'anvaya lit.
    pub(crate) fn reponse(statut: u8, empreinte: &[u8; 32], nonce: &[u8], date: &str) -> Vec<u8> {
        let mut imprint = ALGO_SHA256.to_vec();
        imprint.extend(tlv(0x04, empreinte));
        let nom = tlv(0x30, &tlv(0x31, &tlv(0x30, &[tlv(0x06, &[0x55, 0x04, 0x03]), tlv(0x0c, b"Autorite de test")].concat())));
        let tst = tlv(
            0x30,
            &[
                tlv(0x02, &[1]),
                tlv(0x06, &[0x2b, 0x06, 0x01, 0x04, 0x01]),
                tlv(0x30, &imprint),
                tlv(0x02, &[0x2a]),
                tlv(0x18, date.as_bytes()),
                tlv(0x02, nonce),
                tlv(0xa0, &tlv(0xa4, &nom)),
            ]
            .concat(),
        );
        let encap = tlv(0x30, &[tlv(0x06, &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x10, 0x01, 0x04]), tlv(0xa0, &tlv(0x04, &tst))].concat());
        let certificat = tlv(0x30, b"certificat de test");
        let signed = tlv(0x30, &[tlv(0x02, &[3]), tlv(0x31, &[]), encap, tlv(0xa0, &certificat), tlv(0x31, &[])].concat());
        let jeton = tlv(0x30, &[tlv(0x06, &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x02]), tlv(0xa0, &signed)].concat());
        let info = tlv(0x30, &tlv(0x02, &[statut]));
        tlv(0x30, &[info, if statut <= 1 { jeton } else { Vec::new() }].concat())
    }

    #[test]
    fn requete_conforme() {
        let e = [0xab; 32];
        let n = nonce([0xff; 8]);
        assert_eq!(n[0], 0x7f);
        let r = requete(&e, &n);
        assert_eq!(r.len(), 69);
        assert_eq!(&r[..2], &[0x30, 0x43]);
        assert_eq!(&r[2..5], &[0x02, 0x01, 0x01], "version 1");
        assert_eq!(&r[7..22], &ALGO_SHA256);
        assert_eq!(&r[24..56], &e);
        assert_eq!(&r[56..58], &[0x02, 0x08]);
        assert_eq!(&r[66..], &[0x01, 0x01, 0xff], "certReq");
        let (t, reste) = lire_tlv(&r).unwrap();
        assert!(reste.is_empty() && t.contenu.len() == 67);
    }

    #[test]
    fn vraie_reponse_de_freetsa() {
        // Obtenue le 21/12/2026 pour le SHA-256 de « anvaya fixture horodatage » ; vérifiée par
        // `openssl ts -verify -digest … -sha256 -in freetsa.tsr -CAfile cacert.pem`.
        let j = lire_reponse(include_bytes!("fixtures/freetsa.tsr")).unwrap();
        assert_eq!(j.date, "2026-12-21T14:48:15Z");
        assert_eq!(crate::conformite::cles::hex(&j.empreinte), "51539184b11c7e4c901595bab2426e0e45e4b2c357d9310cc6346e8c2d7ef4d5");
        assert_eq!(j.nonce.as_deref().map(crate::conformite::cles::hex).as_deref(), Some("11d6adb13074cb5b"));
        assert_eq!(j.autorite.as_deref(), Some("www.freetsa.org"));
        assert_eq!(j.certificat.as_ref().map(String::len), Some(64));
    }

    #[test]
    fn reponse_lue() {
        let e = [0x11; 32];
        let j = lire_reponse(&reponse(0, &e, &[0x12, 0x34], "20261221153000Z")).unwrap();
        assert_eq!(j.date, "2026-12-21T15:30:00Z");
        assert_eq!(j.empreinte, e.to_vec());
        assert_eq!(j.nonce, Some(vec![0x12, 0x34]));
        assert_eq!(j.autorite.as_deref(), Some("Autorite de test"));
        assert_eq!(j.certificat.as_ref().map(String::len), Some(64));
        assert!(lire_reponse(&reponse(2, &e, &[1], "20261221153000Z")).is_err(), "statut refusé");
        assert!(lire_reponse(b"\x30\x05\x01").is_err(), "réponse tronquée");
    }
}
