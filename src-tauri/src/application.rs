//! Nom affiché de l'application (étape G2) : un seul endroit. « anvaya », en minuscules
//! (décision de l'utilisateur, 2026-12-12). Les identifiants internes portent le même nom
//! (`com.anvaya.app`, `anvaya.db`, clés `anvaya.` des préférences, service « anvaya » du coffre
//! des mots de passe, format `anvaya-configurateur`) mais n'en dépendent pas : ils ne changent
//! plus. Le nom d'avant (Carpentrius) est repris au premier lancement : voir `ancien_nom`.
//!
//! Pour renommer l'affichage : changer `NOM` ; le test ci-dessous liste les autres endroits à suivre.

/// Nom affiché : fenêtre, menu, titres, À propos, PDF, emails.
pub const NOM: &str = "anvaya";
/// Sous le nom, dans le menu (lu par le front ; le test vérifie qu'il est le même).
#[cfg_attr(not(test), allow(dead_code))]
pub const SLOGAN: &str = "Devis et gestion commerciale"; // i18n-ignorer : traduit par le front (application.ts)

#[cfg(test)]
mod tests {
    use super::{NOM, SLOGAN};

    fn lire(chemin: &str) -> String {
        std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(chemin)).unwrap()
    }

    /// Le nom affiché est le même partout où il ne peut pas venir de cette constante.
    #[test]
    fn nom_affiche_au_meme_endroit() {
        let conf: serde_json::Value = serde_json::from_str(&lire("tauri.conf.json")).unwrap();
        // La barre de titre de Windows n'affiche rien : ni le nom, ni la société (le nom est dans l'application).
        assert_eq!(conf["app"]["windows"][0]["title"], "", "titre de la fenêtre vide (tauri.conf.json)");
        assert_eq!(conf["productName"], NOM, "nom de l'installateur et du menu Démarrer (tauri.conf.json)");
        assert!(lire("../src/index.html").contains(&format!("<title>{NOM}</title>")), "src/index.html");
        let ts = lire("../src/app/core/application.ts");
        assert!(ts.contains(&format!("NOM_APPLICATION = \"{NOM}\"")), "src/app/core/application.ts : NOM_APPLICATION");
        // Le slogan est traduit à l'écran : la source française reste la même qu'ici.
        assert!(ts.contains(&format!("SLOGAN = $localize`:Slogan sous le logo:{SLOGAN}`")), "src/app/core/application.ts : SLOGAN");
        // Identifiant interne (dossier des données) : ne suit plus le nom affiché.
        assert_eq!(conf["identifier"], "com.anvaya.app");
    }
}
