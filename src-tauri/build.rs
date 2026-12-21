fn main() {
    // Attestation de l'éditeur signée (src-tauri/attestation/README.md) : intégrée à l'application
    // quand le fichier de la version majeure compilée existe. Le dossier existe toujours (README),
    // pour que Cargo ne relance ce script que lorsqu'il change.
    let majeure = std::env::var("CARGO_PKG_VERSION_MAJOR").unwrap_or_default();
    let fichier = std::path::Path::new("attestation").join(format!("attestation-signee-v{majeure}.pdf"));
    println!("cargo:rerun-if-changed=attestation");
    println!("cargo::rustc-check-cfg=cfg(attestation_signee)");
    if fichier.is_file() {
        let chemin = std::fs::canonicalize(&fichier).expect("chemin de l'attestation signée");
        println!("cargo:rustc-cfg=attestation_signee");
        println!("cargo:rustc-env=ANVAYA_ATTESTATION_SIGNEE={}", chemin.display());
    }
    tauri_build::build()
}
