//! SFTP (transfert sur SSH), crates `russh` et `russh-sftp`. La clé d'hôte du serveur est épinglée
//! (empreinte `SHA256:…`, comme `ssh-keygen -lf`) : une autre est refusée. Authentification par
//! mot de passe ou par clé privée OpenSSH (avec sa phrase). L'interface `Session` est synchrone :
//! chaque session a son propre petit runtime tokio (appelée depuis un fil hors du verrou).

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use russh::client::{self, AuthResult, Handle};
use russh::keys::{load_secret_key, HashAlg, PrivateKeyWithHashAlg, PublicKeyOrCertificate};
use russh_sftp::client::SftpSession;
use tokio::io::AsyncWriteExt;
use tokio::runtime::Runtime;

use super::model::{Destination, SauvegardeDistante, Secrets};
use super::transport::{Epinglage, Session};
use crate::error::{AppError, Resultat};
use crate::tr;

fn erreur(e: impl std::fmt::Display) -> AppError {
    AppError::base(tr!("SFTP : {erreur}", erreur = e.to_string()))
}

struct Client {
    epinglage: Epinglage,
    vue: Arc<Mutex<Option<String>>>,
}

impl client::Handler for Client {
    type Error = russh::Error;

    async fn check_server_key(&mut self, cle: &PublicKeyOrCertificate) -> Result<bool, Self::Error> {
        let empreinte = cle.public_key().fingerprint(HashAlg::Sha256).to_string();
        *self.vue.lock().unwrap_or_else(|e| e.into_inner()) = Some(empreinte.clone());
        Ok(match &self.epinglage {
            Epinglage::Decouvrir => true,
            Epinglage::Verifier(attendue) => *attendue == empreinte,
        })
    }
}

pub struct SessionSftp {
    rt: Runtime,
    _ssh: Handle<Client>,
    sftp: SftpSession,
    empreinte: Option<String>,
    delai: Duration,
}

async fn dans<T, E: std::fmt::Display>(delai: Duration, f: impl std::future::Future<Output = Result<T, E>>) -> Resultat<T> {
    match tokio::time::timeout(delai, f).await {
        Ok(r) => r.map_err(erreur),
        Err(_) => Err(AppError::base(tr!("SFTP : le serveur ne répond pas (délai dépassé)."))),
    }
}

pub fn connecter(d: &Destination, s: &Secrets, e: &Epinglage, delai: Duration) -> Resultat<SessionSftp> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(erreur)?;
    let vue = Arc::new(Mutex::new(None));
    let handler = Client { epinglage: e.clone(), vue: vue.clone() };
    let config = Arc::new(client::Config { inactivity_timeout: Some(delai * 4), ..Default::default() });
    let cle = match &d.cle_privee {
        Some(chemin) => Some(load_secret_key(chemin, s.phrase_cle.as_deref()).map_err(|err| {
            AppError::validation("clePrivee", tr!("Clé privée illisible (phrase de la clé incorrecte, ou format non OpenSSH) : {erreur}", erreur = err.to_string()))
        })?),
        None => None,
    };
    let resultat = rt.block_on(async {
        let mut ssh = dans(delai, client::connect(config, (d.hote.as_str(), d.port), handler)).await?;
        let auth = match cle {
            Some(cle) => {
                let hash = dans(delai, ssh.best_supported_rsa_hash()).await?.flatten();
                dans(delai, ssh.authenticate_publickey(d.utilisateur.clone(), PrivateKeyWithHashAlg::new(Arc::new(cle), hash))).await?
            }
            None => dans(delai, ssh.authenticate_password(d.utilisateur.clone(), s.mot_de_passe.clone().unwrap_or_default())).await?,
        };
        if !matches!(auth, AuthResult::Success) {
            return Err(AppError::validation("motDePasse", tr!("Identifiant, mot de passe ou clé refusés par le serveur.")));
        }
        let canal = dans(delai, ssh.channel_open_session()).await?;
        dans(delai, canal.request_subsystem(true, "sftp")).await?;
        let sftp = dans(delai, SftpSession::new(canal.into_stream())).await?;
        Ok((ssh, sftp))
    });
    let empreinte = vue.lock().unwrap_or_else(|e| e.into_inner()).clone();
    match resultat {
        Ok((ssh, sftp)) => Ok(SessionSftp { rt, _ssh: ssh, sftp, empreinte, delai }),
        Err(err) => {
            if let (Epinglage::Verifier(attendue), Some(vue)) = (e, &empreinte)
                && attendue != vue
            {
                return Err(super::empreinte_differente(attendue, vue));
            }
            Err(err)
        }
    }
}

impl Session for SessionSftp {
    fn empreinte(&self) -> (Option<String>, bool) {
        (self.empreinte.clone(), false)
    }

    fn creer_dossier(&mut self, chemin: &str) -> Resultat<()> {
        let (sftp, delai) = (&self.sftp, self.delai);
        self.rt.block_on(async {
            let mut courant = String::new();
            for partie in chemin.split('/').filter(|p| !p.is_empty()) {
                courant.push('/');
                courant.push_str(partie);
                if !dans(delai, sftp.try_exists(courant.clone())).await? {
                    dans(delai, sftp.create_dir(courant.clone())).await?;
                }
            }
            Ok(())
        })
    }

    fn envoyer(&mut self, local: &Path, distant: &str) -> Resultat<()> {
        let (sftp, delai) = (&self.sftp, self.delai);
        self.rt.block_on(async {
            let mut source = tokio::fs::File::open(local).await.map_err(erreur)?;
            let mut cible = dans(delai, sftp.create(distant.to_string())).await?;
            tokio::io::copy(&mut source, &mut cible).await.map_err(erreur)?;
            cible.shutdown().await.map_err(erreur)
        })
    }

    fn renommer(&mut self, de: &str, vers: &str) -> Resultat<()> {
        let (sftp, delai) = (&self.sftp, self.delai);
        self.rt.block_on(async {
            // Certains serveurs refusent de renommer par-dessus un fichier existant.
            if dans(delai, sftp.try_exists(vers.to_string())).await? {
                dans(delai, sftp.remove_file(vers.to_string())).await?;
            }
            dans(delai, sftp.rename(de.to_string(), vers.to_string())).await
        })
    }

    fn lister(&mut self, dossier: &str) -> Resultat<Vec<SauvegardeDistante>> {
        let (sftp, delai) = (&self.sftp, self.delai);
        self.rt.block_on(async {
            if !dans(delai, sftp.try_exists(dossier.to_string())).await? {
                return Ok(Vec::new());
            }
            let entrees = dans(delai, sftp.read_dir(dossier.to_string())).await?;
            Ok(entrees
                .filter(|e| !e.metadata().is_dir())
                .map(|e| {
                    let nom = e.file_name();
                    let m = e.metadata();
                    let date = m
                        .mtime
                        .and_then(|t| chrono::DateTime::from_timestamp(i64::from(t), 0))
                        .map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%dT%H:%M:%S").to_string());
                    SauvegardeDistante { chiffree: crate::sauvegarde::chiffrement::est_nom_chiffre(&nom), nom, taille: m.size.unwrap_or(0), date }
                })
                .filter(|s| !s.nom.starts_with('.'))
                .collect())
        })
    }

    fn telecharger(&mut self, distant: &str, local: &Path) -> Resultat<()> {
        let (sftp, delai) = (&self.sftp, self.delai);
        self.rt.block_on(async {
            let mut source = dans(delai, sftp.open(distant.to_string())).await?;
            let mut cible = tokio::fs::File::create(local).await.map_err(erreur)?;
            tokio::io::copy(&mut source, &mut cible).await.map_err(erreur)?;
            cible.flush().await.map_err(erreur)
        })
    }

    fn supprimer(&mut self, distant: &str) -> Resultat<()> {
        let (sftp, delai) = (&self.sftp, self.delai);
        self.rt.block_on(async { dans(delai, sftp.remove_file(distant.to_string())).await })
    }
}

impl Drop for SessionSftp {
    fn drop(&mut self) {
        let sftp = &self.sftp;
        let _ = self.rt.block_on(async { tokio::time::timeout(Duration::from_secs(2), sftp.close()).await });
    }
}
