//! Atelier de Genofauna : exécutable en ligne de commande.
//!
//! Commandes :
//! - `genofauna-lab version` : affiche la version du cœur ;
//! - `genofauna-lab run --config <fichier> --pas <N> [options]` : fait
//!   tourner un monde, affiche des statistiques régulières, la vitesse et
//!   l'empreinte finale ;
//! - `genofauna-lab determinisme --config <fichier> --pas <N> [options]` :
//!   fait tourner deux fois le même monde et compare les empreintes.

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use clap::{Args, Parser, Subcommand};
use genofauna_core::{ConfigMonde, Monde, Statistiques};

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
    /// Fait tourner un monde et affiche ses statistiques.
    Run {
        #[command(flatten)]
        simulation: OptionsSimulation,
        /// Écrit les statistiques dans un fichier CSV (une ligne par rapport).
        #[arg(long)]
        csv: Option<PathBuf>,
    },
    /// Fait tourner deux fois le même monde et vérifie qu'ils restent identiques.
    Determinisme {
        #[command(flatten)]
        simulation: OptionsSimulation,
    },
}

/// Options communes à `run` et `determinisme`.
#[derive(Args, Clone)]
struct OptionsSimulation {
    /// Fichier de configuration du monde (TOML).
    #[arg(long, default_value = "config/monde-defaut.toml")]
    config: PathBuf,
    /// Nombre de pas à exécuter.
    #[arg(long, default_value_t = 1000)]
    pas: u64,
    /// Remplace la graine de la configuration.
    #[arg(long)]
    graine: Option<u64>,
    /// Remplace le nombre de billes d'essai de la configuration.
    #[arg(long)]
    billes: Option<u32>,
    /// Intervalle entre deux rapports, en pas.
    #[arg(long, default_value_t = 10_000, value_parser = clap::value_parser!(u64).range(1..))]
    rapport: u64,
}

/// Lit un fichier de configuration du monde (sans le valider).
///
/// Renvoie un message d'erreur clair en français si le fichier est absent
/// ou illisible.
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

/// Charge la configuration, applique les options qui la remplacent, puis
/// crée le monde (ce qui valide la configuration).
fn preparer_monde(options: &OptionsSimulation) -> Result<Monde, String> {
    let mut config = charger_config(&options.config)?;
    if let Some(graine) = options.graine {
        config.graine = graine;
    }
    if let Some(billes) = options.billes {
        config.billes_essai = billes;
    }
    Monde::nouveau(config).map_err(|erreur| {
        format!(
            "la configuration « {} » n'est pas utilisable :\n{erreur}",
            options.config.display()
        )
    })
}

/// Faut-il faire un rapport après le pas `numero` (sur `total`) ?
fn est_un_rapport(numero: u64, intervalle: u64, total: u64) -> bool {
    numero.is_multiple_of(intervalle) || numero == total
}

const ENTETE_CSV: &str = "pas,temps_simule,granules,energie_granules,energie_totale,budget_restant,billes,energie_cinetique_billes";

fn ligne_csv(s: &Statistiques) -> String {
    format!(
        "{},{},{},{},{},{},{},{}",
        s.pas,
        s.temps_simule,
        s.nombre_granules,
        s.energie_granules,
        s.energie_totale,
        s.budget_restant,
        s.nombre_billes,
        s.energie_cinetique_billes
    )
}

fn entete_console(sortie: &mut dyn Write) -> io::Result<()> {
    writeln!(
        sortie,
        "{:>10} {:>10} {:>9} {:>12} {:>12} {:>7} {:>14}",
        "pas", "temps (s)", "granules", "énergie", "budget rest.", "billes", "én. cinétique"
    )
}

fn ligne_console(sortie: &mut dyn Write, s: &Statistiques) -> io::Result<()> {
    writeln!(
        sortie,
        "{:>10} {:>10.1} {:>9} {:>12.1} {:>12.1} {:>7} {:>14.2}",
        s.pas,
        s.temps_simule,
        s.nombre_granules,
        s.energie_granules,
        s.budget_restant,
        s.nombre_billes,
        s.energie_cinetique_billes
    )
}

/// Fait avancer `monde` de `pas` pas, en écrivant un rapport tous les
/// `intervalle` pas (et au dernier) sur la console et, s'il est fourni,
/// dans le CSV.
fn simuler(
    monde: &mut Monde,
    pas: u64,
    intervalle: u64,
    console: &mut dyn Write,
    mut csv: Option<&mut dyn Write>,
) -> io::Result<()> {
    entete_console(console)?;
    if let Some(csv) = csv.as_deref_mut() {
        writeln!(csv, "{ENTETE_CSV}")?;
    }
    for numero in 1..=pas {
        // black_box empêche le compilateur de simplifier la boucle : la
        // vitesse mesurée reflète de vrais pas.
        std::hint::black_box(&mut *monde).pas();
        if est_un_rapport(numero, intervalle, pas) {
            let stats = monde.statistiques();
            ligne_console(console, &stats)?;
            if let Some(csv) = csv.as_deref_mut() {
                writeln!(csv, "{}", ligne_csv(&stats))?;
            }
        }
    }
    Ok(())
}

fn lancer(options: &OptionsSimulation, chemin_csv: Option<&Path>) -> Result<(), String> {
    let mut monde = preparer_monde(options)?;
    let config = monde.config();
    println!(
        "Monde {} × {}, graine {}, {} granules, {} billes",
        config.largeur,
        config.hauteur,
        config.graine,
        monde.granules().len(),
        monde.billes().len()
    );

    let mut csv = match chemin_csv {
        Some(chemin) => Some(BufWriter::new(File::create(chemin).map_err(|erreur| {
            format!(
                "impossible de créer le fichier CSV « {} » : {erreur}",
                chemin.display()
            )
        })?)),
        None => None,
    };

    let mut console = io::stdout().lock();
    let debut = Instant::now();
    simuler(
        &mut monde,
        options.pas,
        options.rapport,
        &mut console,
        csv.as_mut().map(|c| c as &mut dyn Write),
    )
    .map_err(|erreur| format!("erreur d'écriture : {erreur}"))?;
    let duree = debut.elapsed().as_secs_f64();
    if let Some(mut csv) = csv {
        csv.flush()
            .map_err(|erreur| format!("erreur d'écriture du CSV : {erreur}"))?;
    }

    println!();
    println!("Pas effectués    : {}", monde.nombre_de_pas());
    println!("Temps réel       : {duree:.3} s");
    if duree > 0.0 {
        let vitesse = monde.nombre_de_pas() as f64 / duree;
        println!("Vitesse          : {vitesse:.0} pas/s");
    }
    println!("Empreinte finale : {:016x}", monde.empreinte());
    if let Some(chemin) = chemin_csv {
        println!("CSV écrit        : {}", chemin.display());
    }
    Ok(())
}

/// Résultat de la comparaison de deux mondes.
#[derive(Debug, PartialEq)]
enum Verdict {
    /// Les empreintes sont restées identiques ; contient l'empreinte finale.
    Deterministe(u64),
    /// Première divergence constatée au pas `pas` (la précédente
    /// comparaison, identique, avait eu lieu au pas `dernier_identique`).
    Divergence { pas: u64, dernier_identique: u64 },
}

/// Fait avancer deux mondes ensemble et compare leurs empreintes à chaque
/// rapport.
fn comparer(a: &mut Monde, b: &mut Monde, pas: u64, intervalle: u64) -> Verdict {
    let mut dernier_identique = 0;
    for numero in 1..=pas {
        a.pas();
        b.pas();
        if est_un_rapport(numero, intervalle, pas) {
            if a.empreinte() != b.empreinte() {
                return Verdict::Divergence {
                    pas: numero,
                    dernier_identique,
                };
            }
            dernier_identique = numero;
        }
    }
    Verdict::Deterministe(a.empreinte())
}

fn verifier_determinisme(options: &OptionsSimulation) -> Result<bool, String> {
    let mut a = preparer_monde(options)?;
    let mut b = preparer_monde(options)?;
    println!(
        "Deux mondes identiques (graine {}, {} billes), {} pas, comparaison tous les {} pas…",
        a.config().graine,
        a.billes().len(),
        options.pas,
        options.rapport
    );
    match comparer(&mut a, &mut b, options.pas, options.rapport) {
        Verdict::Deterministe(empreinte) => {
            println!("Déterministe : oui (empreinte finale {empreinte:016x})");
            Ok(true)
        }
        Verdict::Divergence {
            pas,
            dernier_identique,
        } => {
            println!(
                "Déterministe : NON — empreintes différentes au pas {pas} \
                 (encore identiques au pas {dernier_identique})"
            );
            Ok(false)
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let resultat = match cli.commande {
        Commande::Version => {
            println!("genofauna-core {}", genofauna_core::version());
            Ok(true)
        }
        Commande::Run { simulation, csv } => lancer(&simulation, csv.as_deref()).map(|()| true),
        Commande::Determinisme { simulation } => verifier_determinisme(&simulation),
    };
    match resultat {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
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

    fn options(pas: u64) -> OptionsSimulation {
        OptionsSimulation {
            config: chemin_config_defaut(),
            pas,
            graine: None,
            billes: None,
            rapport: 100,
        }
    }

    #[test]
    fn la_configuration_par_defaut_se_charge() {
        let config = charger_config(&chemin_config_defaut()).expect("configuration valide");
        assert_eq!(config, ConfigMonde::default());
        assert_eq!(config.valider(), Ok(()));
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
        let erreur: Result<ConfigMonde, _> = toml::from_str("champ_inconnu = 1");
        assert!(erreur.is_err(), "un champ inconnu est refusé");
    }

    #[test]
    fn les_options_remplacent_la_configuration() {
        let monde = preparer_monde(&OptionsSimulation {
            graine: Some(7),
            billes: Some(12),
            ..options(1)
        })
        .unwrap();
        assert_eq!(monde.config().graine, 7);
        assert_eq!(monde.billes().len(), 12);
    }

    #[test]
    fn une_configuration_invalide_est_refusee_avec_un_message_clair() {
        let chemin = std::env::temp_dir().join("genofauna-test-config-invalide.toml");
        std::fs::write(&chemin, "largeur = -5.0\n").unwrap();
        let erreur = preparer_monde(&OptionsSimulation {
            config: chemin.clone(),
            ..options(1)
        })
        .unwrap_err();
        std::fs::remove_file(&chemin).unwrap();
        assert!(erreur.contains("n'est pas utilisable"), "{erreur}");
        assert!(erreur.contains("largeur"), "{erreur}");
    }

    #[test]
    fn simuler_ecrit_un_rapport_par_intervalle_dans_le_csv() {
        let mut monde = preparer_monde(&options(1)).unwrap();
        let mut console = Vec::new();
        let mut csv = Vec::new();
        simuler(&mut monde, 250, 100, &mut console, Some(&mut csv)).unwrap();

        let csv = String::from_utf8(csv).unwrap();
        let lignes: Vec<&str> = csv.lines().collect();
        assert_eq!(lignes[0], ENTETE_CSV);
        // Rapports aux pas 100, 200 et 250 (le dernier).
        assert_eq!(lignes.len(), 4);
        assert!(lignes[1].starts_with("100,"));
        assert!(lignes[2].starts_with("200,"));
        assert!(lignes[3].starts_with("250,"));
        assert_eq!(lignes[3].split(',').count(), ENTETE_CSV.split(',').count());
        assert_eq!(String::from_utf8(console).unwrap().lines().count(), 4);
    }

    #[test]
    fn comparer_detecte_le_determinisme_et_la_divergence() {
        let opts = OptionsSimulation {
            billes: Some(50),
            ..options(500)
        };
        let mut a = preparer_monde(&opts).unwrap();
        let mut b = preparer_monde(&opts).unwrap();
        assert!(matches!(
            comparer(&mut a, &mut b, 500, 100),
            Verdict::Deterministe(_)
        ));

        // Une graine différente diverge dès la première comparaison.
        let mut a = preparer_monde(&opts).unwrap();
        let mut c = preparer_monde(&OptionsSimulation {
            graine: Some(99),
            ..opts
        })
        .unwrap();
        assert_eq!(
            comparer(&mut a, &mut c, 500, 100),
            Verdict::Divergence {
                pas: 100,
                dernier_identique: 0
            }
        );
    }
}
