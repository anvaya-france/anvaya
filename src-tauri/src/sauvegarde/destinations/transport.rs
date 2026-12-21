//! Le transport d'une destination : FTPS ou SFTP (et un faux en mémoire pour les tests).

use std::path::Path;
use std::time::Duration;

use super::model::{Destination, Protocole, SauvegardeDistante, Secrets};
use crate::error::Resultat;

/// Ce que l'on attend du serveur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Epinglage {
    /// Première connexion : l'empreinte vue est renvoyée, l'utilisateur la confirme.
    Decouvrir,
    /// L'empreinte enregistrée : une autre est refusée (sauf, en FTPS, un certificat reconnu par
    /// une autorité).
    Verifier(String),
}

impl Epinglage {
    pub fn de(d: &Destination) -> Self {
        d.empreinte_serveur.clone().map_or(Epinglage::Decouvrir, Epinglage::Verifier)
    }
}

/// Une connexion ouverte. Les chemins sont absolus, séparés par `/`.
pub trait Session {
    /// Empreinte du serveur vue à la connexion, et si elle est sûre sans épinglage (certificat
    /// TLS reconnu par une autorité).
    fn empreinte(&self) -> (Option<String>, bool);
    /// Crée le dossier et ses parents (sans erreur s'ils existent).
    fn creer_dossier(&mut self, chemin: &str) -> Resultat<()>;
    fn envoyer(&mut self, local: &Path, distant: &str) -> Resultat<()>;
    fn renommer(&mut self, de: &str, vers: &str) -> Resultat<()>;
    /// Les fichiers du dossier (pas les sous-dossiers).
    fn lister(&mut self, dossier: &str) -> Resultat<Vec<SauvegardeDistante>>;
    fn telecharger(&mut self, distant: &str, local: &Path) -> Resultat<()>;
    fn supprimer(&mut self, distant: &str) -> Resultat<()>;
}

pub trait Transport: Send + Sync {
    fn connecter(&self, d: &Destination, s: &Secrets, e: &Epinglage, delai: Duration) -> Resultat<Box<dyn Session>>;
}

/// Le vrai réseau.
pub struct Reseau;

impl Transport for Reseau {
    fn connecter(&self, d: &Destination, s: &Secrets, e: &Epinglage, delai: Duration) -> Resultat<Box<dyn Session>> {
        match d.protocole {
            Protocole::Ftps => Ok(Box::new(super::ftps::connecter(d, s, e, delai)?)),
            Protocole::Sftp => Ok(Box::new(super::sftp::connecter(d, s, e, delai)?)),
        }
    }
}

#[cfg(test)]
pub(crate) mod faux {
    //! Un serveur en mémoire : fichiers, empreinte, panne.

    use std::collections::BTreeMap;
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::error::AppError;

    #[derive(Default)]
    pub struct Serveur {
        pub fichiers: BTreeMap<String, Vec<u8>>,
        pub dossiers: Vec<String>,
        pub empreinte: String,
        pub panne: bool,
        pub connexions: usize,
    }

    #[derive(Clone, Default)]
    pub struct Faux(pub Arc<Mutex<Serveur>>);

    impl Faux {
        pub fn nouveau(empreinte: &str) -> Self {
            Faux(Arc::new(Mutex::new(Serveur { empreinte: empreinte.into(), ..Default::default() })))
        }
        pub fn noms(&self, prefixe: &str) -> Vec<String> {
            self.0.lock().unwrap().fichiers.keys().filter(|k| k.starts_with(prefixe)).cloned().collect()
        }
    }

    struct SessionFausse(Arc<Mutex<Serveur>>);

    impl Transport for Faux {
        fn connecter(&self, _: &Destination, _: &Secrets, e: &Epinglage, _: Duration) -> Resultat<Box<dyn Session>> {
            let mut s = self.0.lock().unwrap();
            if s.panne {
                return Err(AppError::base("connexion refusée (test)".to_string()));
            }
            if let Epinglage::Verifier(attendue) = e
                && *attendue != s.empreinte
            {
                return Err(super::super::empreinte_differente(attendue, &s.empreinte));
            }
            s.connexions += 1;
            Ok(Box::new(SessionFausse(self.0.clone())))
        }
    }

    impl Session for SessionFausse {
        fn empreinte(&self) -> (Option<String>, bool) {
            (Some(self.0.lock().unwrap().empreinte.clone()), false)
        }
        fn creer_dossier(&mut self, chemin: &str) -> Resultat<()> {
            self.0.lock().unwrap().dossiers.push(chemin.into());
            Ok(())
        }
        fn envoyer(&mut self, local: &Path, distant: &str) -> Resultat<()> {
            let o = std::fs::read(local).map_err(|e| AppError::base(e.to_string()))?;
            self.0.lock().unwrap().fichiers.insert(distant.into(), o);
            Ok(())
        }
        fn renommer(&mut self, de: &str, vers: &str) -> Resultat<()> {
            let mut s = self.0.lock().unwrap();
            let o = s.fichiers.remove(de).ok_or_else(|| AppError::base(format!("{de} introuvable")))?;
            s.fichiers.insert(vers.into(), o);
            Ok(())
        }
        fn lister(&mut self, dossier: &str) -> Resultat<Vec<SauvegardeDistante>> {
            let prefixe = format!("{}/", dossier.trim_end_matches('/'));
            Ok(self
                .0
                .lock()
                .unwrap()
                .fichiers
                .iter()
                .filter_map(|(k, v)| {
                    let nom = k.strip_prefix(&prefixe)?;
                    (!nom.contains('/')).then(|| SauvegardeDistante {
                        nom: nom.into(),
                        taille: v.len() as u64,
                        date: None,
                        chiffree: crate::sauvegarde::chiffrement::est_nom_chiffre(nom),
                    })
                })
                .collect())
        }
        fn telecharger(&mut self, distant: &str, local: &Path) -> Resultat<()> {
            let o = self.0.lock().unwrap().fichiers.get(distant).cloned().ok_or_else(|| AppError::base(format!("{distant} introuvable")))?;
            std::fs::write(local, o).map_err(|e| AppError::base(e.to_string()))
        }
        fn supprimer(&mut self, distant: &str) -> Resultat<()> {
            self.0.lock().unwrap().fichiers.remove(distant);
            Ok(())
        }
    }
}
