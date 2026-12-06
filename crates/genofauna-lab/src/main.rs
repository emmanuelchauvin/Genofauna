//! Atelier de Genofauna : exécutable en ligne de commande.
//!
//! Commandes :
//! - `genofauna-lab version` : affiche la version du cœur ;
//! - `genofauna-lab run --config <fichier> --pas <N>` : charge la
//!   configuration, crée le monde, exécute N pas et affiche la vitesse.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use clap::{Parser, Subcommand};
use genofauna_core::{ConfigMonde, Monde};

#[derive(Parser)]
#[command(name = "genofauna-lab", about = "Atelier d'évolution de Genofauna")]
struct Cli {
    #[command(subcommand)]
    commande: Commande,
}

#[derive(Subcommand)]
enum Commande {
    /// Affiche la version du cœur.
    Version,
    /// Crée un monde à partir d'une configuration et exécute des pas.
    Run {
        /// Fichier de configuration du monde (TOML).
        #[arg(long, default_value = "config/monde-defaut.toml")]
        config: PathBuf,
        /// Nombre de pas à exécuter.
        #[arg(long, default_value_t = 1000)]
        pas: u64,
    },
}

/// Lit et vérifie un fichier de configuration du monde.
///
/// Renvoie un message d'erreur clair en français si le fichier est absent
/// ou invalide.
fn charger_config(chemin: &Path) -> Result<ConfigMonde, String> {
    let texte = std::fs::read_to_string(chemin).map_err(|erreur| {
        format!(
            "impossible de lire le fichier de configuration « {} » : {erreur}",
            chemin.display()
        )
    })?;
    toml::from_str(&texte).map_err(|erreur| {
        format!(
            "le fichier de configuration « {} » est invalide :\n{erreur}",
            chemin.display()
        )
    })
}

fn lancer(chemin_config: &Path, nombre_de_pas: u64) -> Result<(), String> {
    let config = charger_config(chemin_config)?;
    let mut monde = Monde::nouveau(config);

    let debut = Instant::now();
    for _ in 0..nombre_de_pas {
        // black_box empêche le compilateur de fusionner la boucle en une seule
        // opération : la vitesse mesurée reflète de vrais pas.
        std::hint::black_box(&mut monde).pas();
    }
    let duree = debut.elapsed().as_secs_f64();

    println!("Pas effectués : {}", monde.nombre_de_pas());
    println!("Temps écoulé  : {duree:.3} s");
    if duree > 0.0 {
        let vitesse = monde.nombre_de_pas() as f64 / duree;
        println!("Vitesse       : {vitesse:.0} pas/s");
    } else {
        println!("Vitesse       : trop rapide pour être mesurée");
    }
    Ok(())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let resultat = match cli.commande {
        Commande::Version => {
            println!("genofauna-core {}", genofauna_core::version());
            Ok(())
        }
        Commande::Run { config, pas } => lancer(&config, pas),
    };
    match resultat {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("Erreur : {message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chemin_config_defaut() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/monde-defaut.toml")
    }

    #[test]
    fn la_configuration_par_defaut_se_charge() {
        let config = charger_config(&chemin_config_defaut()).expect("configuration valide");
        assert_eq!(config, ConfigMonde::default());
    }

    #[test]
    fn un_fichier_absent_donne_une_erreur_claire() {
        let erreur = charger_config(Path::new("n-existe-pas.toml")).unwrap_err();
        assert!(erreur.contains("impossible de lire"));
    }

    #[test]
    fn un_fichier_invalide_donne_une_erreur_claire() {
        let erreur: Result<ConfigMonde, _> = toml::from_str("graine = \"pas un nombre\"");
        assert!(erreur.is_err());
    }
}
