//! Génère l'en-tête C `include/genofauna.h` à chaque compilation, avec cbindgen.

use std::path::PathBuf;

fn main() {
    let dossier = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=cbindgen.toml");

    let config = cbindgen::Config::from_file(dossier.join("cbindgen.toml"))
        .expect("lecture de cbindgen.toml");
    cbindgen::Builder::new()
        .with_crate(&dossier)
        .with_config(config)
        .generate()
        .expect("génération de l'en-tête C")
        .write_to_file(dossier.join("include").join("genofauna.h"));
}
