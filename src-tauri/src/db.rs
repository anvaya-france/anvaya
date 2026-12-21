use std::ops::{Deref, DerefMut};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension};

use crate::error::{AppError, Resultat};
use crate::societes::{Courante, SocieteOuverte};

/// Migrations appliquées dans l'ordre. `PRAGMA user_version` mémorise la
/// dernière appliquée : ne jamais modifier une migration publiée, en ajouter une.
const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_clients.sql"),
    include_str!("../migrations/0002_socle.sql"),
    concat!(
        include_str!("../migrations/0003_plan_comptable.sql"),
        include_str!("../migrations/0003_plan_comptable_donnees.sql"),
    ),
    include_str!("../migrations/0004_parametres.sql"),
    include_str!("../migrations/0005_tiers.sql"),
    include_str!("../migrations/0006_catalogue.sql"),
    include_str!("../migrations/0007_ventes.sql"),
    include_str!("../migrations/0008_facturation.sql"),
    include_str!("../migrations/0009_impression.sql"),
    include_str!("../migrations/0010_facturx.sql"),
    include_str!("../migrations/0011_email.sql"),
    include_str!("../migrations/0012_catalogue_v2.sql"),
    include_str!("../migrations/0013_baremes.sql"),
    include_str!("../migrations/0014_donnees_articles.sql"),
    include_str!("../migrations/0015_sous_lignes.sql"),
    include_str!("../migrations/0016_catalogues_fournisseurs.sql"),
    include_str!("../migrations/0017_configurateur.sql"),
    include_str!("../migrations/0018_produits_generiques.sql"),
    include_str!("../migrations/0019_activite.sql"),
    include_str!("../migrations/0020_lignes_configurees.sql"),
    include_str!("../migrations/0021_c7b.sql"),
    include_str!("../migrations/0022_metiers.sql"),
    include_str!("../migrations/0023_pdp.sql"),
    include_str!("../migrations/0024_reglements.sql"),
    include_str!("../migrations/0025_remises.sql"),
    include_str!("../migrations/0026_relances.sql"),
    include_str!("../migrations/0027_facture_electronique.sql"),
    include_str!("../migrations/0028_achats.sql"),
    include_str!("../migrations/0029_factures_fournisseurs.sql"),
    include_str!("../migrations/0030_paiements_fournisseurs.sql"),
    include_str!("../migrations/0031_factures_recues.sql"),
    include_str!("../migrations/0032_comptabilite.sql"),
    include_str!("../migrations/0033_comptabilite_achats.sql"),
    include_str!("../migrations/0034_lettrage_validation.sql"),
    include_str!("../migrations/0035_releves_bancaires.sql"),
    include_str!("../migrations/0036_echanges_comptables.sql"),
    include_str!("../migrations/0037_publication_modeles.sql"),
    include_str!("../migrations/0038_majorations.sql"),
    include_str!("../migrations/0039_codes_configuration.sql"),
    include_str!("../migrations/0040_operations_prix.sql"),
    include_str!("../migrations/0041_operations_prix_cles.sql"),
    include_str!("../migrations/0042_modeles_impression.sql"),
    include_str!("../migrations/0043_langues.sql"),
    include_str!("../migrations/0044_textes_traduits.sql"),
    include_str!("../migrations/0045_textes_standard.sql"),
    include_str!("../migrations/0046_bon_pour_accord.sql"),
    include_str!("../migrations/0047_encaissements_inalterables.sql"),
    include_str!("../migrations/0048_journal_scelle.sql"),
    include_str!("../migrations/0049_restaurations.sql"),
    include_str!("../migrations/0050_archives_fiscales.sql"),
    include_str!("../migrations/0051_societe_essai.sql"),
    include_str!("../migrations/0052_horodatages.sql"),
    include_str!("../migrations/0053_pays_des_tiers.sql"),
];

/// Base de la société ouverte, partagée entre les commandes Tauri (phase 14 : une base par
/// société, une seule ouverte à la fois).
///
/// - `connexion()` donne la connexion sous verrou ; le garde se lit comme une `Connection`.
/// - `societe()` donne les emplacements de la société ouverte (chemin de la base, dossiers par
///   défaut) : un verrou à part, que l'on peut prendre en tenant la connexion.
/// - Une commande qui relâche la connexion pendant un appel réseau (`commun::hors_verrou`) puis la
///   reprend se déclare avec `operation()` : on ne change pas de société tant qu'elle n'a pas fini,
///   sinon sa suite s'écrirait dans une autre base.
pub struct Db {
    ouverte: Mutex<Ouverte>,
    courante: Courante,
    operations: AtomicUsize,
}

struct Ouverte {
    conn: Connection,
    /// Nombre de modifications à l'ouverture : s'il a augmenté, on sauvegarde à la fermeture.
    changements_initiaux: u64,
    /// Base de la société, et ce que son témoin hors de la base a déjà noté (conformité :
    /// `conformite::temoin`) : nombre de modifications vu, tête du journal scellé.
    chemin_base: std::path::PathBuf,
    changements_temoin: u64,
    tete_temoin: i64,
}

impl Ouverte {
    fn nouvelle(conn: Connection, chemin_base: std::path::PathBuf) -> Self {
        let changements = conn.total_changes();
        let tete = crate::conformite::temoin::tete(&conn).ok().flatten().map_or(0, |t| t.numero);
        Self { conn, changements_initiaux: changements, chemin_base, changements_temoin: changements, tete_temoin: tete }
    }
}

/// La connexion de la société ouverte, sous verrou.
pub struct Connexion<'a>(MutexGuard<'a, Ouverte>);

impl Deref for Connexion<'_> {
    type Target = Connection;
    fn deref(&self) -> &Connection {
        &self.0.conn
    }
}

impl DerefMut for Connexion<'_> {
    fn deref_mut(&mut self) -> &mut Connection {
        &mut self.0.conn
    }
}

/// Après chaque commande : si le journal scellé a avancé, son témoin hors de la base le note.
impl Drop for Connexion<'_> {
    fn drop(&mut self) {
        let o = &mut *self.0;
        let changements = o.conn.total_changes();
        if changements == o.changements_temoin || !o.conn.is_autocommit() {
            return;
        }
        o.changements_temoin = changements;
        match crate::conformite::temoin::tete(&o.conn) {
            Ok(Some(t)) if t.numero != o.tete_temoin => match crate::conformite::temoin::noter(&o.conn, &o.chemin_base) {
                Ok(_) => o.tete_temoin = t.numero,
                Err(e) => eprintln!("Témoin du journal scellé : {e}"),
            },
            Ok(_) => {}
            Err(e) => eprintln!("Témoin du journal scellé : {e}"),
        }
    }
}

impl Connexion<'_> {
    /// Des données ont-elles changé depuis l'ouverture de la société ?
    pub fn modifiee(&self) -> bool {
        self.0.conn.total_changes() > self.0.changements_initiaux
    }
}

/// Une opération en cours hors du verrou (envoi, appel réseau) : voir `Db::operation`.
pub struct Operation<'a>(&'a AtomicUsize);

impl Drop for Operation<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Db {
    pub fn new(conn: Connection, courante: Courante) -> Self {
        let chemin_base = courante.lire().chemin_base.clone();
        Self { ouverte: Mutex::new(Ouverte::nouvelle(conn, chemin_base)), courante, operations: AtomicUsize::new(0) }
    }

    pub fn connexion(&self) -> Resultat<Connexion<'_>> {
        self.ouverte
            .lock()
            .map(Connexion)
            .map_err(|_| AppError::base(crate::tr!("La base de données est indisponible.")))
    }

    /// La société ouverte (emplacements, nom).
    pub fn societe(&self) -> Arc<SocieteOuverte> {
        self.courante.lire()
    }

    /// Poignée sur la société ouverte, pour les états qui en lisent les emplacements.
    pub fn courante(&self) -> Courante {
        self.courante.clone()
    }

    /// Déclare une opération qui relâche la connexion puis la reprend : tant que le garde vit,
    /// la société ne change pas.
    pub fn operation(&self) -> Operation<'_> {
        self.operations.fetch_add(1, Ordering::SeqCst);
        Operation(&self.operations)
    }

    /// Change de société, sous verrou : la base cible est ouverte d'abord (si elle ne s'ouvre pas,
    /// rien ne change), puis `fermer` reçoit l'ancienne (sauvegarde de fermeture), puis l'échange.
    pub fn changer(
        &self,
        societe: SocieteOuverte,
        ouvrir: impl FnOnce(&SocieteOuverte) -> Resultat<Connection>,
        fermer: impl FnOnce(&Connexion<'_>, &SocieteOuverte),
    ) -> Resultat<()> {
        let mut garde = self.connexion()?;
        if self.operations.load(Ordering::SeqCst) > 0 {
            return Err(AppError::validation(
                "societe",
                crate::tr!("Une opération est en cours (envoi, échange avec un service en ligne) : réessayez dans un instant."),
            ));
        }
        let conn = ouvrir(&societe)?;
        fermer(&garde, &self.societe());
        // L'ancienne connexion est fermée ici (le journal WAL est reporté dans la base).
        drop(std::mem::replace(&mut *garde.0, Ouverte::nouvelle(conn, societe.chemin_base.clone())));
        self.courante.remplacer(societe);
        Ok(())
    }
}

/// Ouvre (ou crée) la base au chemin donné, sans la mettre à jour : l'appelant peut
/// ainsi la sauvegarder avant `migrer` (voir `migration_en_attente`).
pub fn connecter(chemin: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(chemin)?;
    conn.pragma_update_and_check(None, "journal_mode", "WAL", |r| r.get::<_, String>(0))?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.busy_timeout(Duration::from_secs(5))?;
    Ok(conn)
}

/// Ouvre (ou crée) la base au chemin donné et la met à jour.
#[cfg(test)]
pub fn ouvrir(chemin: &Path) -> rusqlite::Result<Connection> {
    let mut conn = connecter(chemin)?;
    migrer(&mut conn)?;
    Ok(conn)
}

#[cfg(test)]
pub fn ouvrir_en_memoire() -> Connection {
    let mut conn = Connection::open_in_memory().expect("base en mémoire");
    conn.pragma_update(None, "foreign_keys", "ON").expect("clés étrangères");
    migrer(&mut conn).expect("migrations");
    conn
}

/// Repose les déclencheurs et les vues tels que les migrations de cette version les créent :
/// ceux d'une base venue d'ailleurs (restaurée) sont retirés (audit : une base modifiée pouvait
/// retirer la protection des factures émises, ou en ajouter un qui réécrit les montants).
pub fn reposer_declencheurs(conn: &mut Connection) -> rusqlite::Result<()> {
    let attendus: Vec<String> = declencheurs_attendus()?.iter().map(|(_, _, sql)| sql.clone()).collect();
    let presents: Vec<(String, String)> = conn
        .prepare("SELECT type, name FROM sqlite_master WHERE type IN ('view', 'trigger') ORDER BY type = 'view'")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let tx = conn.transaction()?;
    for (genre, nom) in presents {
        let genre = if genre == "view" { "VIEW" } else { "TRIGGER" };
        tx.execute_batch(&format!("DROP {genre} IF EXISTS \"{}\"", nom.replace('"', "\"\"")))?; // i18n-ignorer : SQL
    }
    for sql in attendus {
        tx.execute_batch(&sql)?;
    }
    tx.commit()
}

/// Déclencheurs et vues tels que les migrations de cette version les créent : (type, nom, SQL),
/// les vues d'abord. Calculés une fois par lancement, sur une base neuve en mémoire.
fn declencheurs_attendus() -> rusqlite::Result<&'static Vec<(String, String, String)>> {
    static ATTENDUS: std::sync::OnceLock<Vec<(String, String, String)>> = std::sync::OnceLock::new();
    if let Some(a) = ATTENDUS.get() {
        return Ok(a);
    }
    let mut neuve = Connection::open_in_memory()?;
    migrer(&mut neuve)?;
    let liste: Vec<(String, String, String)> = neuve
        .prepare("SELECT type, name, sql FROM sqlite_master WHERE type IN ('view', 'trigger') AND sql IS NOT NULL ORDER BY type = 'trigger', rowid")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(ATTENDUS.get_or_init(|| liste))
}

/// Déclencheurs et vues qui diffèrent de ceux de cette version (conformité anti-fraude : un
/// déclencheur retiré ôterait une protection) : `manquant:<nom>`, `modifie:<nom>`, `ajoute:<nom>`.
pub fn ecarts_declencheurs(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    let attendus = declencheurs_attendus()?;
    let presents: Vec<(String, String)> = conn
        .prepare("SELECT name, coalesce(sql, '') FROM sqlite_master WHERE type IN ('view', 'trigger')")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut ecarts = Vec::new();
    for (_, nom, sql) in attendus {
        match presents.iter().find(|(n, _)| n == nom) {
            None => ecarts.push(format!("manquant:{nom}")),
            Some((_, s)) if s != sql => ecarts.push(format!("modifie:{nom}")),
            Some(_) => {}
        }
    }
    for (nom, _) in &presents {
        if !attendus.iter().any(|(_, n, _)| n == nom) {
            ecarts.push(format!("ajoute:{nom}"));
        }
    }
    Ok(ecarts)
}

/// Version du schéma attendue par cette version de l'application.
pub fn version_schema() -> i64 {
    MIGRATIONS.len() as i64
}

/// La base doit-elle être mise à jour par `migrer` ?
pub fn migration_en_attente(conn: &Connection) -> rusqlite::Result<bool> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    Ok(version < version_schema())
}

/// Fonctions Rust appelées par les migrations : `anvaya_pays_iso(texte)` donne le code ISO d'un
/// pays saisi (`commun::pays::code_iso`), ou NULL s'il n'est pas reconnu (0053).
fn declarer_fonctions(conn: &Connection) -> rusqlite::Result<()> {
    use rusqlite::functions::FunctionFlags;
    conn.create_scalar_function("anvaya_pays_iso", 1, FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC, |ctx| {
        let texte: Option<String> = ctx.get(0)?;
        Ok(texte.filter(|t| !t.trim().is_empty()).and_then(|t| crate::commun::pays::code_iso(Some(&t))))
    })
}

/// Applique les migrations manquantes (aussi après la restauration d'une ancienne sauvegarde).
///
/// Les clés étrangères sont désactivées pendant les migrations (une table peut être
/// reconstruite sans déclencher de suppression en cascade), puis entièrement vérifiées
/// avant validation : c'est la procédure recommandée par SQLite.
pub fn migrer(conn: &mut Connection) -> rusqlite::Result<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version as usize >= MIGRATIONS.len() {
        return Ok(());
    }
    declarer_fonctions(conn)?;
    conn.pragma_update(None, "foreign_keys", "OFF")?;
    let resultat = (|| {
        let tx = conn.transaction()?;
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(version as usize) {
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        }
        let violation: Option<String> = tx
            .query_row("SELECT \"table\" FROM pragma_foreign_key_check LIMIT 1", [], |r| r.get(0))
            .optional()?;
        if let Some(table) = violation {
            return Err(rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CONSTRAINT_FOREIGNKEY),
                Some(crate::tr!("Migration : clé étrangère invalide dans la table {table}", table = table)),
            ));
        }
        tx.commit()
    })();
    conn.pragma_update(None, "foreign_keys", "ON")?;
    resultat
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Base arrêtée à la version `version`, prête à recevoir des données de test.
    fn base_en_version(version: usize) -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        for sql in &MIGRATIONS[..version] {
            conn.execute_batch(sql).unwrap();
        }
        conn.pragma_update(None, "user_version", version as i64).unwrap();
        conn
    }

    fn compter(conn: &Connection, sql: &str) -> i64 {
        conn.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn mise_a_jour_d_une_base_de_la_phase_4() {
        // Base en version 8 (phase 4) avec une facture émise, sans PDF archivé.
        let mut conn = base_en_version(8);
        conn.execute_batch(
            "UPDATE societe SET raison_sociale = 'Atelier du Chêne', siret = '73282932000074';
             INSERT INTO clients (id, code, type, nom, prenom, compte_collectif) VALUES (1, 'CLI00001', 'particulier', 'Dupont', 'Jean', '411');
             INSERT INTO documents_vente (id, type, numero, date, etat, client_id, client_code, client_nom, client_type,
                                          adresse_facturation, total_ht, total_tva, total_ttc, net_a_payer, emis_le)
             VALUES (50, 'facture', 'F2026-00001', '2026-12-10', 'emis', 1, 'CLI00001', 'Jean Dupont', 'particulier',
                     '12 rue des Lilas\n69007 Lyon', 10000, 2000, 12000, 12000, '2026-12-10T10:00:00Z');",
        )
        .unwrap();
        migrer(&mut conn).unwrap();
        assert_eq!(compter(&conn, "PRAGMA user_version"), MIGRATIONS.len() as i64);
        assert_eq!(compter(&conn, "SELECT count(*) FROM documents_fichiers"), 0, "rien n'est produit pendant la migration");
        // À la première demande, le PDF est rendu depuis les données figées, archivé, puis servi tel quel.
        let premier = crate::impression::pdf_du_document(&conn, 50).unwrap();
        assert!(premier.fige && premier.octets.starts_with(b"%PDF-"));
        let second = crate::impression::pdf_du_document(&conn, 50).unwrap();
        assert_eq!(premier.octets, second.octets);
        assert_eq!(compter(&conn, "SELECT count(*) FROM documents_fichiers WHERE document_id = 50 AND origine = 'reconstitution'"), 1);
        assert!(conn.execute("DELETE FROM documents_fichiers", []).is_err(), "conservé");
    }

    #[test]
    fn mise_a_jour_reprend_les_echeances_et_les_avoirs() {
        // Base en version 23 (avant la phase 6) : une facture avec retenue de garantie annulée par
        // deux avoirs partiels successifs, une facture sans retenue, un brouillon.
        let mut conn = base_en_version(23);
        conn.execute_batch(
            "INSERT INTO clients (id, code, type, nom, compte_collectif) VALUES (1, 'CLI00001', 'particulier', 'Dupont', '411');
             INSERT INTO documents_vente (id, type, numero, date, etat, client_id, client_code, client_nom, client_type,
                                          total_ttc, retenue_garantie, net_a_payer, date_echeance, date_echeance_retenue,
                                          condition_paiement_id, emis_le)
             VALUES (10, 'facture', 'F2026-00001', '2026-03-10', 'emis', 1, 'CLI00001', 'Dupont', 'particulier',
                     100000, 5000, 95000, '2026-04-09', NULL, 2, '2026-03-10T10:00:00Z'),
                    (11, 'facture', 'F2026-00002', '2026-03-11', 'emis', 1, 'CLI00001', 'Dupont', 'particulier',
                     12000, 0, 12000, NULL, NULL, NULL, '2026-03-11T10:00:00Z'),
                    (12, 'facture', NULL, '2026-03-12', 'brouillon', 1, 'CLI00001', 'Dupont', 'particulier',
                     5000, 0, 5000, NULL, NULL, NULL, NULL);
             INSERT INTO documents_vente (id, type, numero, date, etat, client_id, client_code, client_nom, client_type,
                                          total_ttc, net_a_payer, facture_origine_id, nature_avoir, emis_le)
             VALUES (20, 'avoir', 'AV2026-0001', '2026-03-20', 'emis', 1, 'CLI00001', 'Dupont', 'particulier',
                     90000, 90000, 10, 'partiel', '2026-03-20T10:00:00Z'),
                    (21, 'avoir', 'AV2026-0002', '2026-03-21', 'emis', 1, 'CLI00001', 'Dupont', 'particulier',
                     8000, 8000, 10, 'partiel', '2026-03-21T10:00:00Z');",
        )
        .unwrap();
        migrer(&mut conn).unwrap();
        let echeances: Vec<(i64, String, String, i64, Option<String>)> = conn
            .prepare("SELECT document_id, nature, date_echeance, montant, moyen_prevu FROM echeances_clients ORDER BY document_id, nature")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(
            echeances,
            [
                (10, "net".into(), "2026-04-09".into(), 95000, Some("virement".into())),
                (10, "retenue".into(), "2027-03-10".into(), 5000, Some("virement".into())),
                (11, "net".into(), "2026-03-11".into(), 12000, None),
            ],
            "retenue libérée un an après la facture ; sans échéance enregistrée : date de la facture"
        );
        // Avoirs : 900 € sur le net (950 €) ; le second : 50 € pour finir le net, 30 € sur la retenue.
        let affectations: Vec<(i64, String, i64)> = conn
            .prepare("SELECT a.avoir_id, e.nature, a.montant FROM affectations a JOIN echeances_clients e ON e.id = a.echeance_id ORDER BY a.avoir_id, e.nature")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(affectations, [(20, "net".into(), 90000), (21, "net".into(), 5000), (21, "retenue".into(), 3000)]);
        assert_eq!(compter(&conn, "SELECT sum(reste) FROM echeances_restes WHERE document_id = 10"), 2000);
        assert_eq!(compter(&conn, "SELECT count(*) FROM credits_clients WHERE libre > 0"), 0);
    }

    #[test]
    fn mise_a_jour_d_une_base_de_la_phase_0() {
        // Base en version 2 (phase 0) contenant un client et son contact.
        let mut conn = base_en_version(2);
        conn.execute(
            "INSERT INTO clients (type, raison_sociale, siret, taux_tva_defaut, ville, code_postal)
             VALUES ('entreprise', 'Hôtel du Lac', '73282932000074', 5.5, 'Évian-les-Bains', '74500')",
            [],
        )
        .unwrap();
        conn.execute("INSERT INTO contacts (client_id, nom, principal) VALUES (1, 'Roux', 1)", []).unwrap();

        migrer(&mut conn).unwrap();

        let version: i64 = compter(&conn, "PRAGMA user_version");
        assert_eq!(version, MIGRATIONS.len() as i64);
        let (nom, code, taux): (String, String, i64) = conn
            .query_row(
                "SELECT c.raison_sociale, c.code, t.taux FROM clients c JOIN taux_tva t ON t.id = c.taux_tva_id WHERE c.id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!((nom.as_str(), code.as_str(), taux), ("Hôtel du Lac", "CLI00001", 550));
        let fk: bool = compter(&conn, "PRAGMA foreign_keys") == 1;
        assert!(fk, "clés étrangères réactivées après migration");
        // Le contact et l'adresse suivent le client reconstruit, y compris pour la cascade.
        assert_eq!(compter(&conn, "SELECT count(*) FROM adresses WHERE client_id = 1 AND ville = 'Évian-les-Bains'"), 1);
        conn.execute("DELETE FROM clients WHERE id = 1", []).unwrap();
        assert_eq!(compter(&conn, "SELECT count(*) FROM contacts"), 0);
        assert_eq!(compter(&conn, "SELECT count(*) FROM adresses"), 0);
    }

    #[test]
    fn mise_a_jour_d_une_base_de_la_phase_1() {
        let mut conn = base_en_version(4);
        // Le compteur des clients a été changé dans Préférences › Numérotation.
        conn.execute("UPDATE sequences SET format = 'C-{N:3}', prochain = 7 WHERE cle = 'client'", []).unwrap();
        let clients = [
            // (type, nom, raison sociale, taux, délai, autoliquidation, ville)
            ("particulier", Some("Dupont"), None, Some(10.0), None, 0, Some("Lyon")),
            ("entreprise", None, Some("Hôtel du Lac"), Some(0.0), Some(30), 1, None),
            ("entreprise", None, Some("Bois & Co"), Some(0.0), Some(45), 0, None),
            ("collectivite", None, Some("Mairie"), None, Some(60), 0, Some("Saint-Genis")),
        ];
        for (t, nom, rs, taux, delai, auto, ville) in clients {
            conn.execute(
                "INSERT INTO clients (type, nom, raison_sociale, taux_tva_defaut, delai_paiement_jours, autoliquidation, ville)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                rusqlite::params![t, nom, rs, taux, delai, auto, ville],
            )
            .unwrap();
        }
        // Deux contacts « principaux » pour l'hôtel (rien ne l'empêchait en base).
        conn.execute_batch(
            "INSERT INTO contacts (client_id, nom, principal) VALUES (2, 'Roux', 1), (2, 'Martin', 1), (2, 'Petit', 0);",
        )
        .unwrap();

        migrer(&mut conn).unwrap();

        let codes: Vec<String> = conn
            .prepare("SELECT code FROM clients ORDER BY id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(codes, ["C-007", "C-008", "C-009", "C-010"]);
        assert_eq!(compter(&conn, "SELECT prochain FROM sequences WHERE cle = 'client'"), 11);
        assert_eq!(compter(&conn, "SELECT count(*) FROM sequences WHERE cle = 'fournisseur' AND format = 'FRS{N:5}'"), 1);

        // Conditions : vide → à réception, 30 → « 30 jours », 45 jours créée, 60 → « 60 jours ».
        let condition = |id: i64| -> (String, i64, bool) {
            conn.query_row(
                "SELECT cp.libelle, cp.jours, cp.fin_de_mois FROM clients c
                   JOIN conditions_paiement cp ON cp.id = c.condition_paiement_id WHERE c.id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap()
        };
        assert_eq!(condition(1), ("À réception".to_string(), 0, false));
        assert_eq!(condition(2), ("30 jours".to_string(), 30, false));
        assert_eq!(condition(3), ("45 jours".to_string(), 45, false));
        assert_eq!(condition(4), ("60 jours".to_string(), 60, false));

        // Autoliquidation → catégorie « Sous-traitance BTP » et taux 0 % d'autoliquidation ;
        // un autre client à 0 % reçoit le taux « Exonérée ».
        let (categorie, mention): (Option<String>, Option<String>) = conn
            .query_row(
                "SELECT cc.nom, t.mention FROM clients c
                   LEFT JOIN categories_comptables cc ON cc.id = c.categorie_comptable_id
                   JOIN taux_tva t ON t.id = c.taux_tva_id WHERE c.id = 2",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(categorie.as_deref(), Some("Sous-traitance BTP (autoliquidation)"));
        assert!(mention.unwrap().contains("283-2 nonies"));
        let libelle: String = conn
            .query_row("SELECT t.libelle FROM clients c JOIN taux_tva t ON t.id = c.taux_tva_id WHERE c.id = 3", [], |r| r.get(0))
            .unwrap();
        assert_eq!(libelle, "Exonérée");
        assert_eq!(compter(&conn, "SELECT count(*) FROM clients WHERE id = 4 AND taux_tva_id IS NULL"), 1);
        assert_eq!(compter(&conn, "SELECT count(*) FROM clients WHERE compte_collectif = '411'"), 4);

        // Adresses principales et contact principal unique.
        assert_eq!(compter(&conn, "SELECT count(*) FROM adresses WHERE type = 'principale'"), 2);
        let principal: String = conn
            .query_row("SELECT nom FROM contacts WHERE client_id = 2 AND principal = 1", [], |r| r.get(0))
            .unwrap();
        assert_eq!(principal, "Roux");
        assert_eq!(compter(&conn, "SELECT count(*) FROM categories_comptables"), 3);
    }

    #[test]
    fn mise_a_jour_d_une_base_de_la_phase_2() {
        let mut conn = base_en_version(5);
        conn.execute(
            "INSERT INTO clients (code, type, nom, compte_collectif) VALUES ('CLI00001', 'particulier', 'Dupont', '411')",
            [],
        )
        .unwrap();
        migrer(&mut conn).unwrap();
        assert_eq!(compter(&conn, "PRAGMA user_version"), MIGRATIONS.len() as i64);
        assert_eq!(compter(&conn, "SELECT count(*) FROM unites"), 14, "unités de vente préinstallées (mm depuis C6, cm depuis G1)");
        assert_eq!(compter(&conn, "SELECT count(*) FROM articles"), 0, "pas d'exemple dans une base existante");
        assert_eq!(compter(&conn, "SELECT count(*) FROM clients"), 1);
        // Les remises suivent le client (suppression en cascade).
        conn.execute("INSERT INTO familles_articles (catalogue_id, code, nom) VALUES (1, 'BOIS', 'Bois')", []).unwrap();
        conn.execute("INSERT INTO remises_clients (client_id, famille_id, remise) VALUES (1, 1, 1000)", []).unwrap();
        conn.execute("DELETE FROM clients", []).unwrap();
        assert_eq!(compter(&conn, "SELECT count(*) FROM remises_clients"), 0);
    }

    /// Base v11 (fin de la phase 5) gelée par le code d'avant la migration 0012, avec les
    /// prix et le devis qu'elle donnait (fixtures/catalogue/*-v11.*) : après la migration,
    /// le nouveau code doit donner exactement la même chose.
    #[test]
    fn mise_a_jour_d_une_base_de_la_phase_5() {
        use crate::catalogue::evaluation::Catalogue;
        use crate::catalogue::prix::{self, ContextePrix};

        const TABLES: [&str; 4] = ["familles_articles", "articles", "articles_composants", "remises_clients"];
        let mut conn = base_en_version(11);
        conn.execute_batch(include_str!("../../fixtures/catalogue/base-v11.sql")).unwrap();
        let avant: Vec<i64> = TABLES.iter().map(|t| compter(&conn, &format!("SELECT count(*) FROM {t}"))).collect();
        let sans_tarif = compter(&conn, "SELECT count(*) FROM prix_particuliers WHERE tarif_id IS NULL");
        let avec_tarif = compter(&conn, "SELECT count(*) FROM prix_particuliers WHERE tarif_id IS NOT NULL");
        migrer(&mut conn).unwrap();
        assert_eq!(compter(&conn, "PRAGMA user_version"), MIGRATIONS.len() as i64);
        assert_eq!(compter(&conn, "SELECT count(*) FROM societe WHERE activite = 'travaux'"), 1, "une base existante reste « travaux » (G2)");
        let apres: Vec<i64> = TABLES.iter().map(|t| compter(&conn, &format!("SELECT count(*) FROM {t}"))).collect();
        assert_eq!(avant, apres);
        // 0013 : les prix pour tous les clients deviennent des barèmes ; les listes de prix restent.
        assert!(sans_tarif > 0 && avec_tarif > 0);
        assert_eq!(compter(&conn, "SELECT count(*) FROM prix_particuliers"), avec_tarif);
        assert_eq!(compter(&conn, "SELECT count(*) FROM baremes b JOIN articles_baremes ab ON ab.bareme_id = b.id"), sans_tarif);

        // Tout est dans le catalogue propre ; statut, type et prix composé convertis.
        assert_eq!(compter(&conn, "SELECT count(*) FROM catalogues WHERE type = 'propre' AND code = 'MES_ARTICLES'"), 1);
        assert_eq!(compter(&conn, "SELECT count(*) FROM articles WHERE catalogue_id <> 1"), 0);
        assert_eq!(compter(&conn, "SELECT count(*) FROM familles_articles WHERE catalogue_id <> 1 OR code <> 'FAM' || id"), 0);
        let statut: String = conn.query_row("SELECT statut FROM articles WHERE code = 'HUI-BOI-83'", [], |r| r.get(0)).unwrap();
        assert_eq!(statut, "archive");
        assert_eq!(compter(&conn, "SELECT count(*) FROM articles WHERE statut = 'actif'"), avant[1] - 1);
        assert_eq!(compter(&conn, "SELECT count(*) FROM articles WHERE (nature = 'ouvrage') <> (type = 'compose')"), 0);
        let mode = |code: &str| -> (Option<String>, String) {
            conn.query_row("SELECT mode_prix, prix_compose FROM articles WHERE code = ?1", [code], |r| Ok((r.get(0)?, r.get(1)?)))
                .unwrap()
        };
        assert_eq!(mode("KIT-PORTE"), (None, "somme_composants".into()));
        assert_eq!(mode("OUV-PLIN"), (Some("coefficient".into()), "propre".into()));
        assert_eq!(mode("MO-POSE"), (Some("fixe".into()), "propre".into()));

        // Mêmes coûts, mêmes prix, mêmes propositions de prix.
        let attendu: serde_json::Value = serde_json::from_str(include_str!("../../fixtures/catalogue/attendu-v11.json")).unwrap();
        let id_article = |code: &str| -> i64 { conn.query_row("SELECT id FROM articles WHERE code = ?1", [code], |r| r.get(0)).unwrap() };
        let evaluations = Catalogue::charger(&conn).unwrap().evaluer_tout().unwrap();
        let attendues = attendu["evaluations"].as_object().unwrap();
        assert_eq!(attendues.len() as i64, avant[1]);
        for (code, e) in attendues {
            assert_eq!(&serde_json::to_value(&evaluations[&id_article(code)]).unwrap(), e, "évaluation de {code}");
        }
        let propositions = attendu["propositions"].as_array().unwrap();
        assert!(propositions.len() > 800);
        for p in propositions {
            let code = p["code"].as_str().unwrap();
            let client = attendu["clients"].get(p["client"].as_str().unwrap()).and_then(|c| c.as_i64());
            let contexte = ContextePrix { client_id: client, tarif_id: None, date: p["date"].as_str().map(Into::into) };
            let prix = prix::proposer(&conn, id_article(code), &contexte, p["quantite"].as_i64().unwrap()).unwrap();
            assert_eq!(serde_json::to_value(&prix).unwrap(), p["prix"], "{code}, client {}, {}", p["client"], p["quantite"]);
        }

        // Le devis existant se relit à l'identique (lignes, TVA, totaux).
        let devis = &attendu["devis"];
        let lu = serde_json::to_value(crate::ventes::repo::lire(&conn, devis["id"].as_i64().unwrap()).unwrap()).unwrap();
        for champ in ["numero", "lignes", "tva", "totaux"] {
            assert_eq!(lu[champ], devis[champ], "devis : {champ}");
        }
    }

    /// Règles du schéma du catalogue v2 (migration 0012).
    #[test]
    fn schema_du_catalogue_v2() {
        let conn = ouvrir_en_memoire();
        let refuse = |sql: &str| assert!(conn.execute(sql, []).is_err(), "devrait être refusé : {sql}");
        let accepte = |sql: &str| {
            conn.execute(sql, []).unwrap_or_else(|e| panic!("{sql} : {e}"));
        };

        // Un seul catalogue propre ; un catalogue fournisseur a son fournisseur.
        refuse("INSERT INTO catalogues (code, nom, type) VALUES ('AUTRE', 'Autre', 'propre')");
        refuse("INSERT INTO catalogues (code, nom, type) VALUES ('BOSCH', 'Bosch', 'fournisseur')");
        accepte("INSERT INTO fournisseurs (code, raison_sociale, compte_collectif) VALUES ('FRS00001', 'Bosch', '401')");
        accepte("INSERT INTO catalogues (code, nom, type, fournisseur_id) VALUES ('BOSCH', 'Bosch', 'fournisseur', 1)");

        // Article : (catalogue, code, nature, type, prix d'achat, colonne et valeur en plus)
        let article = |catalogue: i64, code: &str, nature: &str, type_article: &str, achat: &str, plus: Option<(&str, &str)>| {
            let (colonne, valeur) = plus.map_or((String::new(), String::new()), |(c, v)| (format!(", {c}"), format!(", {v}")));
            format!(
                "INSERT INTO articles (catalogue_id, code, designation, nature, type, unite_id, prix_achat{colonne})
                 VALUES ({catalogue}, '{code}', 'Essai', '{nature}', '{type_article}', 1, {achat}{valeur})"
            )
        };
        accepte(&article(1, "abc", "fourniture", "simple", "100", None));
        refuse(&article(1, "ABC", "fourniture", "simple", "100", None)); // code unique dans le catalogue, sans la casse
        accepte(&article(2, "ABC", "fourniture", "simple", "100", None)); // le même code dans un autre catalogue
        refuse(&article(1, "OUV", "ouvrage", "simple", "NULL", None)); // un ouvrage est composé
        refuse(&article(1, "S1", "fourniture", "simple", "100", Some(("prix_compose", "'somme_composants'"))));
        refuse(&article(1, "S2", "fourniture", "simple", "100", Some(("statut", "'perime'"))));
        refuse(&article(1, "S3", "fourniture", "simple", "100", Some(("mode_prix", "'composants'"))));
        accepte(&article(1, "K1", "produit", "compose", "NULL", Some(("prix_compose", "'somme_composants'"))));
        refuse(&article(1, "K2", "ouvrage", "compose", "100", None)); // un article composé n'a pas de prix d'achat
        let k1: i64 = conn.query_row("SELECT id FROM articles WHERE code = 'K1'", [], |r| r.get(0)).unwrap();

        // Un même composant peut figurer deux fois (conditions différentes).
        accepte(&format!("INSERT INTO articles_composants (ouvrage_id, article_id, quantite, inclure_si) VALUES ({k1}, 1, 4000, 'option = 1')"));
        accepte(&format!("INSERT INTO articles_composants (ouvrage_id, article_id, quantite, inclure_si) VALUES ({k1}, 1, 6000, 'option = 2')"));

        // Codes d'expression : minuscules, chiffres et _.
        refuse("INSERT INTO questions (catalogue_id, code, type, libelle) VALUES (1, 'Largeur', 'nombre', 'Largeur')");
        accepte("INSERT INTO questions (catalogue_id, code, type, libelle) VALUES (1, 'largeur_2', 'nombre', 'Largeur')");
        refuse("INSERT INTO proprietes (catalogue_id, code, nom, type_donnee) VALUES (1, 'essence-bois', 'Essence', 'texte')");
        // Barème : un prix ou une grille ; prix_pour en millièmes.
        refuse("INSERT INTO baremes (catalogue_id, code, nom) VALUES (1, 'B1', 'Public')");
        accepte("INSERT INTO baremes (catalogue_id, code, nom, prix_base) VALUES (1, 'B1', 'Public', 125000)");
        assert_eq!(compter(&conn, "SELECT prix_pour FROM baremes WHERE code = 'B1'"), 1000);
        // Lignes de documents : colonnes ajoutées.
        assert_eq!(
            compter(
                &conn,
                "SELECT count(*) FROM pragma_table_info('documents_vente_lignes') WHERE name IN ('configuration', 'ligne_rattachee_id')"
            ),
            2
        );
    }

    #[test]
    fn schema_des_donnees_d_articles() {
        let conn = ouvrir_en_memoire();
        let refuse = |sql: &str| assert!(conn.execute(sql, []).is_err(), "devrait être refusé : {sql}");
        let accepte = |sql: &str| {
            conn.execute(sql, []).unwrap_or_else(|e| panic!("{sql} : {e}"));
        };
        accepte(
            "INSERT INTO articles (catalogue_id, code, designation, nature, type, unite_id, prix_achat)
             VALUES (1, 'A1', 'Essai', 'fourniture', 'simple', 1, 100)",
        );
        // Barème d'éco-contribution : filière en code, montant positif, code unique par filière.
        refuse("INSERT INTO eco_contributions (catalogue_id, filiere, code, libelle, montant) VALUES (1, 'Ameublement', 'X', 'X', 5000)");
        refuse("INSERT INTO eco_contributions (catalogue_id, filiere, code, libelle, montant) VALUES (1, 'ameublement', 'X', 'X', -1)");
        accepte("INSERT INTO eco_contributions (catalogue_id, filiere, code, libelle, montant) VALUES (1, 'ameublement', 'EA-1', 'Étagère', 5000)");
        refuse("INSERT INTO eco_contributions (catalogue_id, filiere, code, libelle, montant) VALUES (1, 'ameublement', 'ea-1', 'Autre', 5000)");
        accepte("INSERT INTO eco_contributions (catalogue_id, filiere, code, libelle, montant) VALUES (1, 'pmcb', 'EA-1', 'Bloc-porte', 12000)");
        // Article : une seule source par filière ; la ligne du barème doit être de la même filière.
        refuse("INSERT INTO articles_eco_contributions (article_id, filiere) VALUES (1, 'ameublement')");
        refuse("INSERT INTO articles_eco_contributions (article_id, filiere, eco_contribution_id, montant) VALUES (1, 'ameublement', 1, 100)");
        refuse("INSERT INTO articles_eco_contributions (article_id, filiere, eco_contribution_id) VALUES (1, 'deee', 1)");
        accepte("INSERT INTO articles_eco_contributions (article_id, filiere, eco_contribution_id) VALUES (1, 'ameublement', 1)");
        accepte("INSERT INTO articles_eco_contributions (article_id, filiere, expression_montant) VALUES (1, 'deee', 'article.poids * 0.1')");
        refuse("DELETE FROM eco_contributions WHERE id = 1");
        // Média : un contenu (avec son empreinte) ou une adresse, pas les deux.
        let empreinte = "a".repeat(64);
        refuse("INSERT INTO medias (catalogue_id, code, type, nom_fichier, type_mime) VALUES (1, 'M1', 'image', 'a.png', 'image/png')");
        refuse(&format!(
            "INSERT INTO medias (catalogue_id, code, type, nom_fichier, type_mime, chemin, contenu, sha256)
             VALUES (1, 'M1', 'image', 'a.png', 'image/png', 'https://x', x'00', '{empreinte}')"
        ));
        refuse("INSERT INTO medias (catalogue_id, code, type, nom_fichier, type_mime, contenu) VALUES (1, 'M1', 'image', 'a.png', 'image/png', x'00')");
        accepte(&format!(
            "INSERT INTO medias (catalogue_id, code, type, nom_fichier, type_mime, contenu, sha256, taille)
             VALUES (1, 'M1', 'image', 'a.png', 'image/png', x'00', '{empreinte}', 1)"
        ));
        refuse(&format!(
            "INSERT INTO medias (catalogue_id, code, type, nom_fichier, type_mime, contenu, sha256) VALUES (1, 'M2', 'image', 'b.png', 'image/png', x'00', '{empreinte}')"
        ));
        accepte("INSERT INTO medias (catalogue_id, code, type, nom_fichier, type_mime, chemin) VALUES (1, 'M3', 'document', 'Notice', 'text/html', 'https://exemple.fr/notice')");
        let cree_le: String = conn.query_row("SELECT cree_le FROM medias WHERE code = 'M1'", [], |r| r.get(0)).unwrap();
        assert!(cree_le.ends_with('Z'), "{cree_le}");
        // Liens article ↔ média : une seule image principale ; supprimer le média retire le lien.
        accepte("INSERT INTO articles_medias (article_id, media_id, role) VALUES (1, 1, 'principal')");
        refuse("INSERT INTO articles_medias (article_id, media_id, role) VALUES (1, 2, 'principal')");
        accepte("DELETE FROM medias WHERE code = 'M1'");
        assert_eq!(compter(&conn, "SELECT count(*) FROM articles_medias"), 0);
    }

    #[test]
    fn schema_du_dessin_des_modeles() {
        let conn = ouvrir_en_memoire();
        conn.execute("INSERT INTO modeles_configuration (id, catalogue_id, code, nom) VALUES (1, 1, 'FEN', 'Fenêtre')", []).unwrap();
        let dessin: String = conn.query_row("SELECT dessin FROM modeles_configuration WHERE id = 1", [], |r| r.get(0)).unwrap();
        assert_eq!(dessin, "aucun");
        conn.execute("UPDATE modeles_configuration SET dessin = 'menuiserie' WHERE id = 1", []).unwrap();
        assert!(conn.execute("UPDATE modeles_configuration SET dessin = 'escalier' WHERE id = 1", []).is_err());
    }

    #[test]
    fn schema_des_catalogues_fournisseurs() {
        let conn = ouvrir_en_memoire();
        let refuse = |sql: &str| assert!(conn.execute(sql, []).is_err(), "devrait être refusé : {sql}");
        let accepte = |sql: &str| {
            conn.execute(sql, []).unwrap_or_else(|e| panic!("{sql} : {e}"));
        };
        accepte("INSERT INTO fournisseurs (code, raison_sociale, compte_collectif) VALUES ('FRS1', 'Bosch', '401')");
        accepte("INSERT INTO catalogues (id, code, nom, type, fournisseur_id) VALUES (2, 'BOSCH', 'Bosch', 'fournisseur', 1)");
        accepte("INSERT INTO familles_articles (id, catalogue_id, code, nom) VALUES (50, 1, 'CHAUFFAGE', 'Chauffage')");
        accepte("UPDATE catalogues SET famille_liee_id = 50, reglages_import = '{}' WHERE id = 2");
        accepte("INSERT INTO catalogues_imports (catalogue_id, fichier, format, lignes, crees) VALUES (2, 'bosch.xlsx', 'xlsx', 3, 3)");
        refuse("INSERT INTO catalogues_imports (catalogue_id, fichier, format) VALUES (2, 'x.ods', 'ods')");
        refuse("INSERT INTO catalogues_imports (catalogue_id, fichier, format) VALUES (2, '  ', 'csv')");
        let unite: i64 = conn.query_row("SELECT id FROM unites ORDER BY id LIMIT 1", [], |r| r.get(0)).unwrap();
        accepte(&format!("INSERT INTO articles (id, catalogue_id, code, designation, nature, unite_id, prix_vente) VALUES (500, 2, 'GC2300', 'Chaudière', 'fourniture', {unite}, 30000000)"));
        let empreinte = "a".repeat(64);
        accepte(&format!("INSERT INTO articles_importes (article_id, recherche, empreinte, quantite_prix) VALUES (500, 'gc2300 chaudiere', '{empreinte}', 1000)"));
        refuse(&format!("INSERT INTO articles_importes (article_id, recherche, empreinte, etat) VALUES (500, 'x', '{empreinte}', 'perdu')"));
        refuse("UPDATE articles_importes SET empreinte = 'court' WHERE article_id = 500");
        refuse("UPDATE articles_importes SET quantite_prix = 0 WHERE article_id = 500");
        // Supprimer l'article emporte ses données importées ; supprimer le catalogue, son historique.
        accepte("DELETE FROM articles WHERE id = 500");
        assert_eq!(conn.query_row("SELECT count(*) FROM articles_importes", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
        accepte("UPDATE catalogues SET famille_liee_id = NULL WHERE id = 2");
        accepte("DELETE FROM catalogues WHERE id = 2");
        assert_eq!(conn.query_row("SELECT count(*) FROM catalogues_imports", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    }

    #[test]
    fn schema_des_sous_lignes() {
        let conn = ouvrir_en_memoire();
        let refuse = |sql: &str| assert!(conn.execute(sql, []).is_err(), "devrait être refusé : {sql}");
        let accepte = |sql: &str| {
            conn.execute(sql, []).unwrap_or_else(|e| panic!("{sql} : {e}"));
        };
        accepte("INSERT INTO clients (code, type, nom, compte_collectif) VALUES ('CLI1', 'particulier', 'Essai', '411')");
        let document = |id: i64| {
            format!(
                "INSERT INTO documents_vente (id, type, numero, client_id, client_code, client_type, client_nom, date, etat)
                 VALUES ({id}, 'devis', 'D-{id}', 1, 'CLI1', 'particulier', 'Essai', '2026-12-11', 'en_cours')"
            )
        };
        accepte(&document(1));
        accepte(&document(2));
        let ligne = |id: i64, doc: i64, plus: &str| {
            format!("INSERT INTO documents_vente_lignes (id, document_id, ordre, type, designation{}) VALUES ({id}, {doc}, {id}, 'libre', 'L'{})",
                if plus.is_empty() { String::new() } else { ", rattachement, ligne_rattachee_id".into() },
                plus)
        };
        accepte(&ligne(1, 1, ""));
        accepte(&ligne(2, 1, ", 'eco_contribution', 1"));
        refuse(&ligne(3, 1, ", 'inconnu', 1"));
        refuse(&ligne(4, 2, ", 'eco_contribution', 1")); // une ligne d'un autre document
        refuse(&format!("INSERT INTO documents_vente_lignes (id, document_id, ordre, type, designation, rattachement) VALUES (5, 1, 5, 'libre', 'L', 'obligatoire')"));
        // La suppression d'une ligne emporte ses sous-lignes.
        accepte("DELETE FROM documents_vente_lignes WHERE id = 1");
        assert_eq!(compter(&conn, "SELECT count(*) FROM documents_vente_lignes WHERE document_id = 1"), 0);
    }

    #[test]
    fn langues_des_tiers_et_des_documents() {
        // Base en version 42 avec une facture émise et une relance faite : tout passe en français.
        let mut conn = base_en_version(42);
        conn.execute_batch(
            "INSERT INTO clients (id, code, type, nom, compte_collectif) VALUES (1, 'CLI00001', 'particulier', 'Dupont', '411');
             INSERT INTO documents_vente (id, type, numero, date, etat, client_id, client_code, client_nom, client_type,
                                          adresse_facturation, total_ht, total_tva, total_ttc, net_a_payer, emis_le)
             VALUES (50, 'facture', 'F2026-00001', '2026-12-10', 'emis', 1, 'CLI00001', 'Dupont', 'particulier',
                     '12 rue des Lilas', 10000, 2000, 12000, 12000, '2026-12-10T10:00:00Z');
             INSERT INTO relances (id, numero, client_id, niveau, date, canal, objet, corps, total_du)
             VALUES (1, 'R2026-00001', 1, 1, '2026-12-15', 'lettre', 'Relance', 'Corps', 12000);",
        )
        .unwrap();
        migrer(&mut conn).unwrap();
        for table in ["clients", "documents_vente", "relances"] {
            assert_eq!(compter(&conn, &format!("SELECT count(*) FROM {table} WHERE langue = 'fr'")), 1, "{table}");
        }
        // Un document émis et une relance faite gardent leur langue.
        assert!(conn.execute("UPDATE documents_vente SET langue = 'en-GB' WHERE id = 50", []).is_err());
        assert!(conn.execute("UPDATE relances SET langue = 'es-ES' WHERE id = 1", []).is_err());
        // Seules les trois langues sont admises (pas la pseudo-langue de développement).
        conn.execute("UPDATE clients SET langue = 'en-GB' WHERE id = 1", []).unwrap();
        assert!(conn.execute("UPDATE clients SET langue = 'qps' WHERE id = 1", []).is_err());
        assert!(conn.execute("UPDATE clients SET langue = 'en' WHERE id = 1", []).is_err());
        // Une traduction de texte : jamais en français, qui reste dans la colonne d'origine.
        conn.execute("INSERT INTO textes_traduits (table_nom, ligne_id, champ, langue, texte) VALUES ('modeles_email', 1, 'objet', 'en-GB', 'Your invoice')", []).unwrap();
        assert!(conn.execute("INSERT INTO textes_traduits (table_nom, ligne_id, champ, langue, texte) VALUES ('modeles_email', 1, 'objet', 'fr', 'Votre facture')", []).is_err());
        assert!(conn.execute("INSERT INTO textes_traduits (table_nom, ligne_id, champ, langue, texte) VALUES ('modeles_email', 1, 'objet', 'en-GB', 'Invoice')", []).is_err());
    }

    #[test]
    fn pays_des_tiers_en_codes() {
        // Base en version 52 : pays des adresses en toutes lettres, une facture émise.
        let mut conn = base_en_version(52);
        conn.execute_batch(
            "INSERT INTO clients (id, code, type, raison_sociale, nom, compte_collectif) VALUES
                 (1, 'CLI00001', 'entreprise', 'Brasserie', NULL, '411'), (2, 'CLI00002', 'entreprise', 'Tehnic SRL', NULL, '411'),
                 (3, 'CLI00003', 'entreprise', 'Atlantis', NULL, '411'), (4, 'CLI00004', 'particulier', NULL, 'Martin', '411');
             INSERT INTO fournisseurs (id, code, raison_sociale, compte_collectif) VALUES (1, 'FOU00001', 'Bois du Nord', '401');
             INSERT INTO adresses (client_id, type, ville, pays) VALUES (1, 'principale', 'Bruxelles', 'Belgique'),
                 (2, 'principale', 'București', 'România'), (3, 'principale', 'Poséidonia', 'Atlantide'),
                 (2, 'livraison', 'Lyon', 'france');
             INSERT INTO adresses (fournisseur_id, type, ville, pays) VALUES (1, 'principale', 'Hambourg', 'Allemagne');
             INSERT INTO documents_vente (id, type, numero, date, etat, client_id, client_code, client_nom, client_type,
                                          adresse_facturation, total_ht, total_tva, total_ttc, net_a_payer, emis_le)
             VALUES (50, 'facture', 'F2026-00001', '2026-12-10', 'emis', 1, 'CLI00001', 'Brasserie', 'entreprise',
                     'Bruxelles', 10000, 2000, 12000, 12000, '2026-12-10T10:00:00Z');",
        )
        .unwrap();
        migrer(&mut conn).unwrap();
        let pays = |sql: &str| -> String { conn.query_row(sql, [], |r| r.get(0)).unwrap() };
        assert_eq!(pays("SELECT pays FROM adresses WHERE ville = 'Bruxelles'"), "BE");
        assert_eq!(pays("SELECT pays FROM adresses WHERE ville = 'Lyon'"), "FR");
        assert_eq!(pays("SELECT pays FROM adresses WHERE ville = 'Poséidonia'"), "Atlantide", "nom inconnu gardé");
        assert_eq!(pays("SELECT group_concat(pays, ',') FROM (SELECT pays FROM clients ORDER BY id)"), "BE,RO,Atlantide,FR");
        assert_eq!(pays("SELECT pays FROM fournisseurs WHERE id = 1"), "DE");
        // La facture émise n'est pas touchée : ses nouvelles colonnes restent vides.
        assert_eq!(compter(&conn, "SELECT count(*) FROM documents_vente WHERE id = 50 AND client_pays IS NULL AND client_identifiant IS NULL"), 1);
    }

    #[test]
    fn migrations_appliquees_une_seule_fois() {
        let mut conn = ouvrir_en_memoire();
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(version, MIGRATIONS.len() as i64);
        // Relancer ne doit rien réappliquer (sinon CREATE TABLE échouerait).
        migrer(&mut conn).unwrap();
    }
}
