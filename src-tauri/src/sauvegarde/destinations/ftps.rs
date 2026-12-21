//! FTPS (FTP sur TLS, explicite `AUTH TLS` ou implicite), crate `suppaftp` avec rustls. Jamais de
//! FTP en clair. Le certificat est accepté s'il est reconnu par une autorité (racines Mozilla,
//! `webpki-roots`) ; sinon (certificat auto-signé d'un NAS), seulement s'il porte l'empreinte
//! épinglée, ou à la première connexion (« Tester la connexion », que l'utilisateur confirme).

use std::fs::File;
use std::io::{self, Read};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sha2::{Digest, Sha256};
use suppaftp::rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use suppaftp::rustls::client::WebPkiServerVerifier;
use suppaftp::rustls::crypto::{verify_tls12_signature, verify_tls13_signature, CryptoProvider};
use suppaftp::rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use suppaftp::rustls::{ClientConfig, DigitallySignedStruct, RootCertStore, SignatureScheme};
use suppaftp::types::FileType;
use suppaftp::{FtpError, RustlsConnector, RustlsFtpStream, Status};

use super::model::{Destination, SauvegardeDistante, Secrets};
use super::transport::{Epinglage, Session};
use crate::error::{AppError, Resultat};
use crate::tr;

/// `AA:BB:…` (SHA-256 du certificat), comme `openssl x509 -fingerprint -sha256`.
fn empreinte_certificat(der: &[u8]) -> String {
    Sha256::digest(der).iter().map(|o| format!("{o:02X}")).collect::<Vec<_>>().join(":")
}

/// Ce que le vérificateur a vu : empreinte, et si l'autorité reconnaît le certificat.
type Vu = Arc<Mutex<Option<(String, bool)>>>;

#[derive(Debug)]
struct Verificateur {
    webpki: Arc<WebPkiServerVerifier>,
    fournisseur: Arc<CryptoProvider>,
    epinglage: Epinglage,
    vu: Vu,
}

impl ServerCertVerifier for Verificateur {
    fn verify_server_cert(
        &self,
        certificat: &CertificateDer<'_>,
        intermediaires: &[CertificateDer<'_>],
        nom: &ServerName<'_>,
        ocsp: &[u8],
        maintenant: UnixTime,
    ) -> Result<ServerCertVerified, suppaftp::rustls::Error> {
        let empreinte = empreinte_certificat(certificat.as_ref());
        let reconnu = self.webpki.verify_server_cert(certificat, intermediaires, nom, ocsp, maintenant).is_ok();
        *self.vu.lock().unwrap_or_else(|e| e.into_inner()) = Some((empreinte.clone(), reconnu));
        match &self.epinglage {
            _ if reconnu => Ok(ServerCertVerified::assertion()),
            Epinglage::Decouvrir => Ok(ServerCertVerified::assertion()),
            Epinglage::Verifier(attendue) if *attendue == empreinte => Ok(ServerCertVerified::assertion()),
            Epinglage::Verifier(_) => Err(suppaftp::rustls::Error::General("empreinte du certificat différente".into())), // i18n-ignorer : détail technique
        }
    }

    fn verify_tls12_signature(&self, message: &[u8], cert: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, suppaftp::rustls::Error> {
        verify_tls12_signature(message, cert, dss, &self.fournisseur.signature_verification_algorithms)
    }

    fn verify_tls13_signature(&self, message: &[u8], cert: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, suppaftp::rustls::Error> {
        verify_tls13_signature(message, cert, dss, &self.fournisseur.signature_verification_algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.fournisseur.signature_verification_algorithms.supported_schemes()
    }
}

fn erreur(e: impl std::fmt::Display) -> AppError {
    AppError::base(tr!("FTPS : {erreur}", erreur = e.to_string()))
}

pub struct SessionFtps {
    ftp: RustlsFtpStream,
    vu: Option<(String, bool)>,
}

pub fn connecter(d: &Destination, s: &Secrets, e: &Epinglage, delai: Duration) -> Resultat<SessionFtps> {
    let fournisseur = Arc::new(suppaftp::rustls::crypto::aws_lc_rs::default_provider());
    let racines = Arc::new(RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned()));
    let webpki = WebPkiServerVerifier::builder_with_provider(racines, fournisseur.clone()).build().map_err(erreur)?;
    let vu: Vu = Arc::new(Mutex::new(None));
    let verificateur = Verificateur { webpki, fournisseur: fournisseur.clone(), epinglage: e.clone(), vu: vu.clone() };
    let config = ClientConfig::builder_with_provider(fournisseur)
        .with_safe_default_protocol_versions()
        .map_err(erreur)?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verificateur))
        .with_no_client_auth();
    let connecteur = RustlsConnector::from(Arc::new(config));

    let adresse = (d.hote.as_str(), d.port).to_socket_addrs().map_err(erreur)?.next().ok_or_else(|| erreur(&d.hote))?;
    let tcp = TcpStream::connect_timeout(&adresse, delai).map_err(erreur)?;
    tcp.set_read_timeout(Some(delai)).map_err(erreur)?;
    tcp.set_write_timeout(Some(delai)).map_err(erreur)?;
    let resultat = if d.ftps_implicite {
        RustlsFtpStream::connect_secure_implicit_with_stream(tcp, connecteur, &d.hote)
    } else {
        RustlsFtpStream::connect_with_stream(tcp).and_then(|f| f.into_secure(connecteur, &d.hote))
    };
    let vu = vu.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let mut ftp = match resultat {
        Ok(f) => f,
        Err(err) => {
            if let (Epinglage::Verifier(attendue), Some((vue, false))) = (e, &vu)
                && attendue != vue
            {
                return Err(super::empreinte_differente(attendue, vue));
            }
            return Err(erreur(err));
        }
    };
    ftp.login(d.utilisateur.as_str(), s.mot_de_passe.as_deref().unwrap_or("")).map_err(|err| match err {
        FtpError::UnexpectedResponse(_) => AppError::validation("motDePasse", tr!("Identifiant ou mot de passe refusé par le serveur.")),
        autre => erreur(autre),
    })?;
    if d.ftps_implicite {
        // En implicite, suppaftp ne demande pas la protection du canal de données : sans elle, le
        // serveur attend des transferts en clair (refusés de part et d'autre).
        ftp.custom_command("PBSZ 0", &[Status::CommandOk]).map_err(erreur)?;
        ftp.custom_command("PROT P", &[Status::CommandOk]).map_err(erreur)?;
    }
    ftp.transfer_type(FileType::Binary).map_err(erreur)?;
    Ok(SessionFtps { ftp, vu })
}

impl Session for SessionFtps {
    fn empreinte(&self) -> (Option<String>, bool) {
        match &self.vu {
            Some((e, reconnu)) => (Some(e.clone()), *reconnu),
            None => (None, false),
        }
    }

    fn creer_dossier(&mut self, chemin: &str) -> Resultat<()> {
        let mut courant = String::new();
        for partie in chemin.split('/').filter(|p| !p.is_empty()) {
            courant.push('/');
            courant.push_str(partie);
            // Déjà là : le serveur refuse, ce n'est pas une erreur.
            let _ = self.ftp.mkdir(&courant);
        }
        // Le dossier doit exister au bout du compte.
        self.ftp.cwd(chemin).map_err(erreur)?;
        self.ftp.cwd("/").map_err(erreur)
    }

    fn envoyer(&mut self, local: &Path, distant: &str) -> Resultat<()> {
        let mut f = File::open(local).map_err(erreur)?;
        self.ftp.put_file(distant, &mut f).map_err(erreur)?;
        Ok(())
    }

    fn renommer(&mut self, de: &str, vers: &str) -> Resultat<()> {
        let _ = self.ftp.rm(vers);
        self.ftp.rename(de, vers).map_err(erreur)
    }

    fn lister(&mut self, dossier: &str) -> Resultat<Vec<SauvegardeDistante>> {
        let noms = match self.ftp.nlst(Some(dossier)) {
            Ok(n) => n,
            Err(FtpError::UnexpectedResponse(_)) => return Ok(Vec::new()), // dossier absent ou vide
            Err(err) => return Err(erreur(err)),
        };
        let mut liste = Vec::new();
        for n in noms {
            let nom = n.rsplit('/').next().unwrap_or(&n).to_string();
            if nom.is_empty() || nom.starts_with('.') {
                continue;
            }
            let chemin = format!("{}/{nom}", dossier.trim_end_matches('/'));
            let Ok(taille) = self.ftp.size(&chemin) else { continue }; // un dossier n'a pas de taille
            // MDTM donne l'heure UTC du serveur : affichée en heure locale.
            let date = self.ftp.mdtm(&chemin).ok().and_then(|d| {
                let utc = chrono::NaiveDateTime::parse_from_str(&d.strftime("%Y-%m-%dT%H:%M:%S").to_string(), "%Y-%m-%dT%H:%M:%S").ok()?;
                Some(utc.and_utc().with_timezone(&chrono::Local).format("%Y-%m-%dT%H:%M:%S").to_string())
            });
            liste.push(SauvegardeDistante { chiffree: crate::sauvegarde::chiffrement::est_nom_chiffre(&nom), nom, taille: taille as u64, date });
        }
        Ok(liste)
    }

    fn telecharger(&mut self, distant: &str, local: &Path) -> Resultat<()> {
        let mut f = File::create(local).map_err(erreur)?;
        self.ftp
            .retr(distant, |flux: &mut dyn Read| io::copy(flux, &mut f).map_err(FtpError::ConnectionError))
            .map(|_| ())
            .map_err(erreur)
    }

    fn supprimer(&mut self, distant: &str) -> Resultat<()> {
        self.ftp.rm(distant).map_err(erreur)
    }
}

impl Drop for SessionFtps {
    fn drop(&mut self) {
        let _ = self.ftp.quit();
    }
}
