//! Atelier de Genofauna : exécutable en ligne de commande.
//!
//! Commandes :
//! - `genofauna-lab version` : affiche la version du cœur ;
//! - `genofauna-lab run --config <fichier> --pas <N> [options]` : fait
//!   tourner un monde, affiche des statistiques régulières, la vitesse et
//!   l'empreinte finale ;
//! - `genofauna-lab determinisme --config <fichier> --pas <N> [options]` :
//!   fait tourner deux fois le même monde et compare les empreintes ;
//! - `genofauna-lab comparer --config <fichier> --pas <N> --graines <G>
//!   [--genome <fichier.json>...]` : compare les trois cerveaux
//!   (braitenberg, hasard, immobile), et des clones de génomes, sur les
//!   graines 1 à G ;
//! - `genofauna-lab evoluer --config <fichier> --duree <s> --repliques <N>
//!   --sortie <dossier>` : fait évoluer N répliques (module `evolution`) ;
//! - `genofauna-lab meilleur --dossier <réplique> --sortie <fichier.json>` :
//!   garde le génome d'une réplique qui vit le plus longtemps ;
//! - `genofauna-lab fuite --proie <fichier.json> --predateur <fichier.json>` :
//!   20 proies contre 3 prédateurs figés (module `predation`) ;
//! - `genofauna-lab tournoi --dossier <réplique>` : meilleures proies et
//!   meilleurs prédateurs de plusieurs époques, qui s'affrontent ;
//! - `genofauna-lab run ... --rejeu <fichier.gfrj> [--rejeu-pas k]
//!   [--rejeu-debut P]` : enregistre aussi un fichier de rejeu, une image
//!   tous les k pas, à partir du pas P (fenêtre de rejeu) ;
//! - `genofauna-lab rejeu-info <fichier.gfrj>` : décrit un rejeu ;
//! - `genofauna-lab rejeu-verifier <fichier.gfrj>` : refait la simulation
//!   et vérifie qu'elle redonne les empreintes enregistrées.

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use clap::{Args, Parser, Subcommand};
use genofauna_core::creature::OrigineCreature;
use genofauna_core::evenements::{Evenement, OrigineGranule};
use genofauna_core::rejeu::{self, Enregistreur, Rejeu};
use genofauna_core::{
    BilanCreatures, ConfigMonde, Genome, Monde, RapportDemarrage, Statistiques, TypeCerveau,
};
use rayon::prelude::*;

mod archipel;
mod contribuer;
mod evolution;
mod grille;
mod grille_securite;
mod meta;
mod palier1;
mod palier2;
mod palier3;
mod palier4;
mod playback;
mod poet;
mod predation;
mod score;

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
        /// Enregistre la simulation dans un fichier de rejeu (.gfrj).
        #[arg(long)]
        rejeu: Option<PathBuf>,
        /// Une image de rejeu tous les k pas.
        #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..))]
        rejeu_pas: u32,
        /// Commence le rejeu après ce pas (fenêtre de rejeu) ; 0 : dès le
        /// démarrage.
        #[arg(long, default_value_t = 0)]
        rejeu_debut: u64,
    },
    /// Fait tourner deux fois le même monde et vérifie qu'ils restent identiques.
    Determinisme {
        #[command(flatten)]
        simulation: OptionsSimulation,
    },
    /// Compare les trois cerveaux sur plusieurs graines (simulations en parallèle).
    Comparer {
        /// Fichier de configuration du monde (TOML), avec des créatures.
        #[arg(long, default_value = "config/comparaison.toml")]
        config: PathBuf,
        /// Nombre de pas maximal de chaque simulation.
        #[arg(long, default_value_t = 30_000)]
        pas: u64,
        /// Durée maximale de chaque simulation, en secondes simulées (par
        /// exemple 3600) ; remplace `--pas`.
        #[arg(long, conflicts_with = "pas")]
        duree: Option<f64>,
        /// Nombre de graines : chaque cerveau tourne avec les graines 1 à N.
        #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u64).range(1..))]
        graines: u64,
        /// Ajoute au tableau des clones de ces génomes (fichiers JSON, par
        /// exemple ceux écrits par `meilleur`).
        #[arg(long = "genome", value_name = "FICHIER", num_args = 1..)]
        genomes: Vec<PathBuf>,
    },
    /// Fait évoluer des répliques d'un monde (graines 1 à N, en parallèle).
    Evoluer {
        /// Fichier de configuration du monde (TOML), avec l'évolution active.
        #[arg(long, default_value = "config/evolution.toml")]
        config: PathBuf,
        /// Temps simulé de chaque réplique, en secondes (36 000 = 10 h).
        #[arg(long)]
        duree: f64,
        /// Nombre de répliques : graines 1 à N.
        #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u64).range(1..))]
        repliques: u64,
        /// Dossier de sortie : un sous-dossier `replique-<graine>` par réplique.
        #[arg(long)]
        sortie: PathBuf,
        /// Écrire les fenêtres de rejeu : oui ou non.
        #[arg(long, default_value = "oui", value_parser = ["oui", "non"])]
        fenetres: String,
        /// Population de départ : N clones du génome du fichier
        /// (`fichier.json:N`), à la place des fondateurs au génome de
        /// départ. Répétable : les clones de chaque fichier, dans l'ordre.
        #[arg(long = "population-depart", value_name = "FICHIER:N", value_parser = lire_population_depart)]
        population_depart: Vec<(PathBuf, u32)>,
    },
    /// Juge les génomes d'une réplique (population finale et archive) avec
    /// des clones, sans évolution, et écrit celui qui vit le plus longtemps.
    Meilleur {
        /// Dossier d'une réplique écrit par `evoluer`.
        #[arg(long)]
        dossier: PathBuf,
        /// Monde où juger les génomes, sans évolution.
        #[arg(long, default_value = "config/comparaison.toml")]
        config: PathBuf,
        /// Nombre de graines : chaque génome est jugé avec les graines 1 à N.
        #[arg(long, default_value_t = 3, value_parser = clap::value_parser!(u64).range(1..))]
        graines: u64,
        /// Nombre de pas maximal de chaque simulation.
        #[arg(long, default_value_t = 30_000)]
        pas: u64,
        /// Fichier où écrire le meilleur génome (JSON).
        #[arg(long)]
        sortie: PathBuf,
    },
    /// Mesure la fuite d'une proie face à un prédateur figé : 20 clones de
    /// la proie, 3 du prédateur, sans reproduction, prédation active.
    Fuite {
        /// Monde de la mesure (l'évolution y est inactive, la prédation active).
        #[arg(long, default_value = "config/fuite.toml")]
        config: PathBuf,
        /// Génome de la proie (JSON).
        #[arg(long)]
        proie: PathBuf,
        /// Génome du prédateur (JSON).
        #[arg(long, default_value = "genomes/predateur-amorce.json")]
        predateur: PathBuf,
        /// Nombre de graines : graines 1 à N.
        #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u64).range(1..))]
        graines: u64,
        /// Durée maximale de chaque fuite, en secondes simulées.
        #[arg(long, default_value_t = 1800.0)]
        duree: f64,
    },
    /// Course aux armements : meilleure proie et meilleur prédateur de
    /// plusieurs époques d'une réplique, qui s'affrontent avec `fuite`.
    Tournoi {
        /// Dossier d'une réplique écrit par `evoluer`.
        #[arg(long)]
        dossier: PathBuf,
        /// Monde des fuites (l'évolution y est inactive, la prédation active).
        #[arg(long, default_value = "config/fuite.toml")]
        config: PathBuf,
        /// Époques : fin de ces heures simulées (fichiers population-<heure>.json).
        #[arg(long, value_delimiter = ',', default_value = "4,8,12,16,20")]
        heures: Vec<u64>,
        /// Graines de chaque fuite de la matrice : 1 à N.
        #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u64).range(1..))]
        graines: u64,
        /// Durée maximale de chaque fuite, en secondes simulées.
        #[arg(long, default_value_t = 1800.0)]
        duree: f64,
        /// Par époque et par classe, nombre de génomes (les plus fréquents)
        /// jugés pour choisir la meilleure proie et le meilleur prédateur.
        #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u64).range(1..))]
        candidats: u64,
        /// Graines de chaque fuite de la sélection : 1 à N.
        #[arg(long, default_value_t = 3, value_parser = clap::value_parser!(u64).range(1..))]
        graines_selection: u64,
        /// Proie de référence : celle qui juge les prédateurs, et première ligne.
        #[arg(long, default_value = "genomes/proies-5a.json")]
        proie_reference: PathBuf,
        /// Prédateur de référence : celui qui juge les proies, et première colonne.
        #[arg(long, default_value = "genomes/predateur-amorce.json")]
        predateur_reference: PathBuf,
    },
    /// Décrit un fichier de rejeu (lignes « clé : valeur »).
    RejeuInfo {
        /// Fichier de rejeu (.gfrj).
        fichier: PathBuf,
    },
    /// Refait la simulation d'un rejeu et compare ses empreintes.
    RejeuVerifier {
        /// Fichier de rejeu (.gfrj).
        fichier: PathBuf,
    },
    /// Fait évoluer un continent / archipel de plusieurs îlots avec migrations
    /// locales (étape 6).
    Archipel {
        /// Fichier de configuration de l'archipel (TOML).
        #[arg(long, default_value = "config/archipel-2x2.toml")]
        config: PathBuf,
        /// Temps simulé, en secondes.
        #[arg(long)]
        duree: f64,
        /// Dossier de sortie (un sous-dossier par îlot + migrations.csv).
        #[arg(long)]
        sortie: PathBuf,
        /// Population de départ appliquée à chaque îlot (`fichier.json:N`,
        /// répétable).
        #[arg(long = "population-depart", value_name = "FICHIER:N", value_parser = lire_population_depart)]
        population_depart: Vec<(PathBuf, u32)>,
        /// Exécute les îlots en séquentiel au lieu d'utiliser rayon en parallèle.
        #[arg(long)]
        sequentiel: bool,
    },
    /// Exporte manuellement une créature au format autonome JSON (étape 6).
    ExporterCreature {
        /// Fichier `population-final.json` (ou `archive-final.json`).
        #[arg(long)]
        population: PathBuf,
        /// Fichier JSON de sortie (`CreatureExportee`).
        #[arg(long)]
        sortie: PathBuf,
        /// Identifiant de la créature à exporter (sinon : la plus prolifique).
        #[arg(long)]
        id: Option<u64>,
        /// Nom de l'îlot d'origine inscrit dans le fichier.
        #[arg(long, default_value = "")]
        ilot: String,
    },
    /// Importe manuellement une créature JSON autonome dans un îlot (étape 6).
    ImporterCreature {
        /// Fichier JSON d'une créature exportée (`CreatureExportee`).
        #[arg(long)]
        creature: PathBuf,
        /// Configuration TOML de l'îlot d'accueil.
        #[arg(long)]
        config: PathBuf,
        /// Écrit optionnellement la population résultante dans ce fichier JSON.
        #[arg(long)]
        sortie: Option<PathBuf>,
    },
    /// Méta-évolution PBT + Novelty Search des paramètres écologiques du monde.
    Meta {
        /// Configuration de référence (TOML d'îlot unique ou d'archipel).
        #[arg(long, default_value = "config/run-carnivores-10c-250.toml")]
        config: PathBuf,
        /// Nom de l'îlot de référence si `--config` est un archipel (défaut : premier îlot).
        #[arg(long)]
        ilot: Option<String>,
        /// Nombre de mondes évalués en parallèle (min 4).
        #[arg(long, default_value_t = 16, value_parser = clap::value_parser!(u32).range(4..))]
        population: u32,
        /// Nombre de méta-itérations PBT.
        #[arg(long, default_value_t = 30, value_parser = clap::value_parser!(u32).range(1..))]
        iterations: u32,
        /// Horizon simulé par méta-itération, en secondes (défaut : 1800 = 30 min).
        #[arg(long, default_value_t = 1800.0)]
        horizon: f64,
        /// Phase initiale d'amorçage avant coupure des béquilles, en secondes (défaut : 600 = 10 min).
        #[arg(long, default_value_t = 600.0)]
        amorcage: f64,
        /// Remplace les 25 % pires mondes tous les K méta-itérations.
        #[arg(long, default_value_t = 2, value_parser = clap::value_parser!(u32).range(1..))]
        periode_remplacement: u32,
        /// Redimensionne les mondes de travail en carré `taille × taille` à densité constante.
        #[arg(long, value_parser = clap::value_parser!(u32).range(50..))]
        taille: Option<u32>,
        /// Graine maîtresse déterministe de la méta-évolution.
        #[arg(long, default_value_t = 42)]
        graine: u64,
        /// Population de départ (`fichier.json:N`, répétable).
        #[arg(long = "population-depart", value_name = "FICHIER:N", value_parser = lire_population_depart)]
        population_depart: Vec<(PathBuf, u32)>,
        /// Dossier de sortie (`historique.csv`, `meilleur-config.toml`, `champions/`).
        #[arg(long)]
        sortie: PathBuf,
        /// Exécute les mondes en séquentiel au lieu d'utiliser rayon en parallèle.
        #[arg(long)]
        sequentiel: bool,
    },
    /// Test causal de playback vocal et extraction du dictionnaire des dialectes (étape 13).
    Playback {
        /// Configuration de l'archipel (TOML).
        #[arg(long, default_value = "config/grand-run-nuit-carnivores-10c.toml")]
        config: PathBuf,
        /// Dossier d'un run d'archipel contenant les sous-dossiers d'îlots.
        #[arg(long)]
        dossier: Option<PathBuf>,
        /// Mode contrôle négatif : liste de génomes (ex. champions 12b sans culture).
        #[arg(long = "controle-genomes", num_args = 1..)]
        controle_genomes: Vec<PathBuf>,
        /// Durée d'observation contextuelle en secondes simulées (défaut : 120 s).
        #[arg(long, default_value_t = 120.0)]
        duree: f64,
        /// Fichier JSON de sortie contenant les matrices et mesures causales CIC.
        #[arg(long)]
        sortie: PathBuf,
    },
    /// Épreuve automatisée « Palier 1 » (étape 14a) : compare une population
    /// évoluée (ou des génomes) à l'étalon sur la survie et le playback causal.
    Palier1 {
        /// Configuration de l'archipel (TOML).
        #[arg(long, default_value = "config/grand-run-nuit-carnivores-10c.toml")]
        config: PathBuf,
        /// Dossier d'un run d'archipel contenant les sous-dossiers d'îlots.
        #[arg(long)]
        dossier: Option<PathBuf>,
        /// Mode direct : un ou plusieurs génomes candidats (JSON).
        #[arg(long = "genome", num_args = 1..)]
        genomes: Vec<PathBuf>,
        /// Génome étalon de référence du Palier 1.
        #[arg(long, default_value = "genomes/etalon-palier1.json")]
        etalon: PathBuf,
        /// Prédateur de référence pour l'épreuve de survie (`fuite`).
        #[arg(long, default_value = "genomes/carnivore-meute-10.json")]
        predateur: PathBuf,
        /// Durée d'observation avant le test causal de playback (secondes).
        #[arg(long, default_value_t = 30.0)]
        duree_playback: f64,
        /// Durée de chaque duel de survie (`fuite`, secondes).
        #[arg(long, default_value_t = 600.0)]
        duree_fuite: f64,
        /// Nombre de graines pour l'épreuve de survie (`fuite`).
        #[arg(long, default_value_t = 5, value_parser = clap::value_parser!(u64).range(1..))]
        graines_fuite: u64,
        /// Fichier JSON optionnel où écrire le rapport complet.
        #[arg(long)]
        sortie: Option<PathBuf>,
    },
    /// Épreuve causale « Palier 2 — Mémoire sociale & reconnaissance individuelle » (étape 17b).
    Palier2 {
        /// Configuration de l'archipel (TOML).
        #[arg(long, default_value = "config/etape17b-palier2-social.toml")]
        config: PathBuf,
        /// Génome candidat à évaluer (JSON).
        #[arg(long)]
        genome: PathBuf,
        /// Nombre de graines / orientations déterministes (défaut : 4).
        #[arg(long, default_value_t = 4, value_parser = clap::value_parser!(u64).range(1..))]
        graines: u64,
        /// Fichier JSON optionnel où écrire le rapport complet.
        #[arg(long)]
        sortie: Option<PathBuf>,
    },
    /// Épreuve causale « Palier 3 — Objets manipulables & outils simples » (étape 17c).
    Palier3 {
        /// Configuration de l'archipel (TOML).
        #[arg(long, default_value = "config/etape17c-paliers23.toml")]
        config: PathBuf,
        /// Génome candidat à évaluer (JSON).
        #[arg(long)]
        genome: PathBuf,
        /// Nombre de graines / orientations déterministes (défaut : 4).
        #[arg(long, default_value_t = 4, value_parser = clap::value_parser!(u64).range(1..))]
        graines: u64,
        /// Fichier JSON optionnel où écrire le rapport complet.
        #[arg(long)]
        sortie: Option<PathBuf>,
    },
    /// Épreuve causale « Palier 4 — Coopération à rôles différenciés (OOD) » (étape 18c).
    Palier4 {
        /// Configuration de l'archipel (TOML).
        #[arg(long, default_value = "config/etape18c-v23-physique.toml")]
        config: PathBuf,
        /// Génome candidat à évaluer (JSON).
        #[arg(long)]
        genome: PathBuf,
        /// Nombre de graines / orientations OOD déterministes (défaut : 4).
        #[arg(long, default_value_t = 4, value_parser = clap::value_parser!(u64).range(1..))]
        graines: u64,
        /// Fichier JSON optionnel où écrire le rapport complet.
        #[arg(long)]
        sortie: Option<PathBuf>,
    },
    /// Calcule l'Indice Genofauna officiel `IG (0 → 10 000+)` et le radar 6 axes (étape 15a).
    Score {
        /// Configuration de l'archipel (TOML).
        #[arg(long, default_value = "config/etape14e-stereo.toml")]
        config: PathBuf,
        /// Dossier d'un run d'archipel contenant les sous-dossiers d'îlots.
        #[arg(long)]
        dossier: Option<PathBuf>,
        /// Mode direct : un ou plusieurs génomes candidats (JSON).
        #[arg(long = "genome", num_args = 1..)]
        genomes: Vec<PathBuf>,
        /// Génome étalon de référence du Palier 1.
        #[arg(long, default_value = "genomes/etalon-palier1.json")]
        etalon: PathBuf,
        /// Prédateur de référence pour l'épreuve de survie (`fuite`).
        #[arg(long, default_value = "genomes/carnivore-meute-10.json")]
        predateur: PathBuf,
        /// Durée d'observation avant le test causal de playback (secondes).
        #[arg(long, default_value_t = 45.0)]
        duree_playback: f64,
        /// Durée de chaque duel de survie (`fuite`, secondes).
        #[arg(long, default_value_t = 600.0)]
        duree_fuite: f64,
        /// Nombre de graines pour l'épreuve de survie (`fuite`).
        #[arg(long, default_value_t = 5, value_parser = clap::value_parser!(u64).range(1..))]
        graines_fuite: u64,
        /// Fichier JSON optionnel où écrire le rapport complet `RapportScoreIg`.
        #[arg(long)]
        sortie: Option<PathBuf>,
    },
    /// Démarre le relais HTTP+JSON sécurisé et persistant de la Grande Grille (étape 14b/15b).
    GrilleRelais {
        /// Adresse d'écoute TCP (ex. `0.0.0.0:7878` en LAN ou `127.0.0.1:7878` derrière Caddy HTTPS).
        #[arg(long, default_value = "0.0.0.0:7878")]
        ecoute: String,
        /// Capacité maximale de la file circulaire de migrants en transit.
        #[arg(long, default_value_t = 512, value_parser = clap::value_parser!(u64).range(16..))]
        capacite_file: u64,
        /// Arrêt automatique après N secondes réelles (optionnel).
        #[arg(long)]
        duree_max: Option<u64>,
        /// Active le mode public sécurisé (authentification Bearer + quarantaine).
        #[arg(long)]
        public: bool,
        /// Dossier de persistance atomique (files, parcelles 96, Hall of Fame, jetons).
        #[arg(long)]
        etat_dir: Option<PathBuf>,
        /// Plafond de requêtes par minute et par IP/jeton (anti-spam, défaut : 120).
        #[arg(long, default_value_t = 120, value_parser = clap::value_parser!(u64).range(4..))]
        max_req_par_min: u64,
        /// Jeton administrateur pré-enregistré optionnel.
        #[arg(long)]
        jeton_admin: Option<String>,
        /// Config d'archipel utilisée pour re-vérifier les records soumis.
        #[arg(long, default_value = "config/etape19f-unification-p4.toml")]
        config_verif: PathBuf,
        /// Identifiant explicite de profil Grille (`v2-pur`, `v2-hybride`, `v1-p23`, `v1-stereo`).
        /// Si absent, déduit automatiquement de `--config-verif`.
        #[arg(long)]
        profil: Option<String>,
        /// Origine CORS autorisée par le relais (ex. `https://genofauna.com`, défaut : `*`).
        #[arg(long, default_value = "*")]
        cors_origine: String,
        /// Génome étalon utilisé pour re-vérifier les records soumis.
        #[arg(long, default_value = "genomes/etalon-palier1.json")]
        etalon_verif: PathBuf,
        /// Génome prédateur utilisé pour re-vérifier les records soumis.
        #[arg(long, default_value = "genomes/carnivore-meute-10.json")]
        predateur_verif: PathBuf,
    },
    /// Exécute un nœud worker du Mode Grille distribué (étape 14b/15b), connecté
    /// soit à un relais HTTP/HTTPS (`--relais`) soit à un dossier partagé (`--dossier-partage`).
    GrilleNoeud {
        /// Identifiant unique de ce nœud (`[a-zA-Z0-9_-]`, ex. `pc-salon`).
        #[arg(long)]
        id: String,
        /// Configuration de l'archipel exécuté par ce nœud (TOML).
        #[arg(long, default_value = "config/etape14a-modulaire.toml")]
        config: PathBuf,
        /// Durée simulée, en secondes.
        #[arg(long)]
        duree: f64,
        /// Dossier de sortie local (stats.csv, populations, migrations-grille.csv).
        #[arg(long)]
        sortie: PathBuf,
        /// Adresse du relais HTTP/HTTPS (ex. `https://grid.genofauna.com` ou `http://192.168.1.10:7878`).
        #[arg(long, conflicts_with = "dossier_partage")]
        relais: Option<String>,
        /// Jeton Bearer optionnel pour un relais `--public`.
        #[arg(long)]
        jeton: Option<String>,
        /// Transport de repli sans serveur : dossier partagé (NAS / SMB / Syncthing).
        #[arg(long, conflicts_with = "relais")]
        dossier_partage: Option<PathBuf>,
        /// Période d'échange asynchrone avec la grille, en secondes simulées.
        #[arg(long, default_value_t = 300.0)]
        periode_echange: f64,
        /// Nombre de migrants exportés (et plafond importé) à chaque échange.
        #[arg(long, default_value_t = 4, value_parser = clap::value_parser!(u64).range(1..=64))]
        migrants_par_echange: u64,
        /// Décalage ajouté à la graine de chaque îlot (pratique pour lancer
        /// plusieurs nœuds distincts depuis la même config TOML).
        #[arg(long, default_value_t = 0)]
        graine_decalage: u64,
        /// Population de départ appliquée à chaque îlot (`fichier.json:N`, répétable).
        #[arg(long = "population-depart", value_name = "FICHIER:N", value_parser = lire_population_depart)]
        population_depart: Vec<(PathBuf, u32)>,
        /// Reprise automatique depuis un dossier de run précédent (recharge les
        /// `population-checkpoint.json` / `population-final.json` de chaque îlot
        /// s'ils existent ; sinon utilise `--population-depart`). Utile après
        /// préemption d'une VM Spot.
        #[arg(long)]
        reprendre: Option<PathBuf>,
        /// Exécute les îlots en séquentiel au lieu d'utiliser rayon en parallèle.
        #[arg(long)]
        sequentiel: bool,
    },
    /// Client volontaire 1-commande « Genofauna@Home » (étape 15c) : s'inscrit,
    /// reçoit une parcelle planétaire, calcule en respectant `--cpu` / `--horaires`
    /// et soumet automatiquement les candidats records au Hall of Fame.
    Contribuer {
        /// URL du relais public ou LAN (ex. `https://grid.genofauna.com` ou `http://127.0.0.1:7878`).
        #[arg(long)]
        relais: String,
        /// Pseudo public affiché dans le Hall of Fame et sur la carte des 96 parcelles.
        #[arg(long, default_value = "volontaire")]
        pseudo: String,
        /// Identifiant de nœud personnalisé (sinon généré automatiquement).
        #[arg(long)]
        id: Option<String>,
        /// Jeton Bearer existant (sinon inscription automatique persistée).
        #[arg(long)]
        jeton: Option<String>,
        /// Dossier local persistant du worker (`identite.json`, checkpoints).
        #[arg(long, default_value = "genofauna-worker")]
        dossier: PathBuf,
        /// Configuration d'archipel de référence (TOML).
        #[arg(long, default_value = "config/etape19f-unification-p4.toml")]
        config: PathBuf,
        /// Budget CPU maximal utilisé en pourcentage (`10..=100`, défaut : 50 %).
        #[arg(long, default_value_t = 50, value_parser = clap::value_parser!(u8).range(10..=100))]
        cpu: u8,
        /// Plage horaire optionnelle d'exécution (ex. `23:00-07:00`).
        #[arg(long)]
        horaires: Option<String>,
        /// Décalage horaire par rapport à UTC pour `--horaires` (défaut : +1 Europe/Paris).
        #[arg(long, default_value_t = 1)]
        fuseau: i32,
        /// Durée simulée par session de calcul, en secondes (défaut : 3600 = 1 h).
        #[arg(long, default_value_t = 3600.0)]
        duree: f64,
        /// Nombre de sessions successives à exécuter (défaut : 1).
        #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u64).range(1..))]
        sessions: u64,
        /// Période d'échange avec la Grille, en secondes simulées (défaut : 300 s).
        #[arg(long, default_value_t = 300.0)]
        periode_echange: f64,
        /// Nombre de migrants par cycle d'échange.
        #[arg(long, default_value_t = 4, value_parser = clap::value_parser!(u64).range(1..=64))]
        migrants_par_echange: u64,
        /// Désactive la soumission automatique de candidats records au Hall of Fame.
        #[arg(long)]
        sans_records: bool,
        /// Intervalle minimal (s réelles) entre deux soumissions `POST /soumettre-record`
        /// sur un worker multi-sessions (`0` = à chaque session).
        #[arg(long, default_value_t = 1800)]
        intervalle_record_s: u64,
    },
    /// Méta-évolution ouverte POET multi-îlots (étape 14c) : co-évolution de
    /// niches écologiques variées (Critère Minimal + transfert inter-niches).
    Poet {
        /// Configuration de référence (TOML d'archipel ou de monde).
        #[arg(long, default_value = "config/etape14a-modulaire.toml")]
        config: PathBuf,
        /// Nom de l'îlot à utiliser si la config est un archipel (sinon tous les biomes).
        #[arg(long)]
        ilot: Option<String>,
        /// Nombre de niches co-évolutives maintenues en parallèle.
        #[arg(long, default_value_t = 8, value_parser = clap::value_parser!(u64).range(2..=64))]
        niches: u64,
        /// Nombre de méta-itérations POET.
        #[arg(long, default_value_t = 12, value_parser = clap::value_parser!(u64).range(1..))]
        iterations: u64,
        /// Horizon simulé par niche et par itération (secondes).
        #[arg(long, default_value_t = 600.0)]
        horizon: f64,
        /// Phase d'amorçage initiale avant coupure des béquilles (secondes).
        #[arg(long, default_value_t = 300.0)]
        amorcage: f64,
        /// Fréquence (en itérations) des transferts inter-niches (0 = désactivé).
        #[arg(long, default_value_t = 2)]
        periode_transfert: u64,
        /// Fréquence (en itérations) de génération de nouveaux environnements (0 = désactivé).
        #[arg(long, default_value_t = 3)]
        periode_env: u64,
        /// Nombre de migrants par transfert doux inter-niches.
        #[arg(long, default_value_t = 4, value_parser = clap::value_parser!(u64).range(0..=32))]
        migrants_transfert: u64,
        /// Redimensionnement carré optionnel à densité constante (ex. 160).
        #[arg(long)]
        taille: Option<u32>,
        /// Graine maîtresse déterministe de la campagne POET.
        #[arg(long, default_value_t = 1401)]
        graine: u64,
        /// Coupe les béquilles prédateurs après l'amorçage.
        #[arg(long)]
        sans_bequilles: bool,
        /// Population de départ (`fichier.json:N`, répétable).
        #[arg(long = "population-depart", value_name = "FICHIER:N", value_parser = lire_population_depart)]
        population_depart: Vec<(PathBuf, u32)>,
        /// Dossier de sortie (historique-poet.csv, transferts-poet.csv, niches/, champions/).
        #[arg(long)]
        sortie: PathBuf,
        /// Exécute en séquentiel au lieu d'utiliser rayon en parallèle.
        #[arg(long)]
        sequentiel: bool,
        /// Pont optionnel vers un relais Grille HTTP (14b).
        #[arg(long, conflicts_with = "dossier_partage")]
        relais: Option<String>,
        /// Pont optionnel vers une boîte aux lettres Grille par dossier partagé (14b).
        #[arg(long, conflicts_with = "relais")]
        dossier_partage: Option<PathBuf>,
        /// Identifiant de nœud publié sur la Grille si `--relais` ou `--dossier-partage` est actif.
        #[arg(long, default_value = "poet-noeud")]
        noeud_id: String,
    },
}

/// Lit une valeur de `--population-depart` : `fichier.json:N`, N ≥ 1. Le
/// nombre est après le **dernier** deux-points (un chemin Windows comme
/// `C:\genomes\proie.json:90` en contient un autre).
fn lire_population_depart(texte: &str) -> Result<(PathBuf, u32), String> {
    let (fichier, nombre) = texte.rsplit_once(':').ok_or_else(|| {
        format!("« {texte} » : attendu fichier.json:N (par exemple genomes/proies-5a.json:90)")
    })?;
    let nombre: u32 = nombre
        .parse()
        .map_err(|_| format!("« {texte} » : « {nombre} » n'est pas un nombre de clones"))?;
    if fichier.is_empty() || nombre == 0 {
        return Err(format!(
            "« {texte} » : attendu un fichier et au moins un clone (fichier.json:N, N ≥ 1)"
        ));
    }
    Ok((PathBuf::from(fichier), nombre))
}

/// Où et comment enregistrer un rejeu.
struct OptionsRejeu<'a> {
    chemin: &'a Path,
    pas_par_image: u32,
    /// Pas de la première image (0 : dès le démarrage).
    debut: u64,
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
    /// Remplace le nombre de créatures de la configuration.
    #[arg(long)]
    creatures: Option<u32>,
    /// Remplace le cerveau des créatures : braitenberg, hasard ou immobile.
    #[arg(long)]
    cerveau: Option<TypeCerveau>,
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
    creer_monde(config_des_options(options)?, &options.config)
}

/// Comme `preparer_monde`, mais affiche un avertissement si le réservoir
/// n'a pas permis de créer tout ce qui était demandé.
fn preparer_monde_et_avertir(options: &OptionsSimulation) -> Result<Monde, String> {
    let (monde, rapport) = creer_monde_avec_rapport(config_des_options(options)?, &options.config)?;
    avertir_si_incomplet(&rapport);
    Ok(monde)
}

/// Affiche un avertissement (sur la sortie d'erreur) si le démarrage est
/// incomplet.
fn avertir_si_incomplet(rapport: &RapportDemarrage) {
    if let Some(message) = rapport.avertissement() {
        eprintln!("Avertissement : {message}");
    }
}

/// Configuration du fichier, avec les options qui la remplacent.
fn config_des_options(options: &OptionsSimulation) -> Result<ConfigMonde, String> {
    let mut config = charger_config(&options.config)?;
    if let Some(graine) = options.graine {
        config.graine = graine;
    }
    if let Some(billes) = options.billes {
        config.billes_essai = billes;
    }
    if let Some(creatures) = options.creatures {
        config.creatures.nombre = creatures;
    }
    if let Some(cerveau) = options.cerveau {
        config.creatures.cerveau = cerveau;
    }
    Ok(config)
}

/// Crée le monde, avec un message d'erreur clair si la configuration est
/// refusée.
fn creer_monde(config: ConfigMonde, chemin: &Path) -> Result<Monde, String> {
    creer_monde_avec_rapport(config, chemin).map(|(monde, _)| monde)
}

/// Crée le monde et renvoie aussi son rapport de démarrage.
fn creer_monde_avec_rapport(
    config: ConfigMonde,
    chemin: &Path,
) -> Result<(Monde, RapportDemarrage), String> {
    Monde::nouveau_avec_rapport(config).map_err(|erreur| {
        format!(
            "la configuration « {} » n'est pas utilisable :\n{erreur}",
            chemin.display()
        )
    })
}

/// Toutes les créatures sont-elles mortes (alors qu'il y en avait) ?
fn extinction(monde: &Monde) -> bool {
    monde.bilan_creatures().nees > 0 && monde.creatures().is_empty()
}

/// Faut-il faire un rapport après le pas `numero` (sur `total`) ?
fn est_un_rapport(numero: u64, intervalle: u64, total: u64) -> bool {
    numero.is_multiple_of(intervalle) || numero == total
}

const ENTETE_CSV: &str = "pas,temps_simule,granules,energie_granules,energie_totale,reservoir,\
creatures,energie_creatures,energie_moyenne_vivantes,granules_mangees,morts,granules_de_carcasse,\
duree_de_vie_moyenne_mortes,billes,energie_cinetique_billes";

fn ligne_csv(s: &Statistiques) -> String {
    format!(
        "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
        s.pas,
        s.temps_simule,
        s.nombre_granules,
        s.energie_granules,
        s.energie_totale,
        s.reservoir,
        s.nombre_creatures,
        s.energie_creatures,
        s.energie_moyenne_vivantes,
        s.granules_mangees,
        s.morts,
        s.granules_de_carcasse,
        s.duree_de_vie_moyenne_mortes,
        s.nombre_billes,
        s.energie_cinetique_billes
    )
}

fn entete_console(sortie: &mut dyn Write) -> io::Result<()> {
    writeln!(
        sortie,
        "{:>9} {:>9} {:>8} {:>9} {:>9} {:>9} {:>9} {:>8} {:>6} {:>7} {:>12}",
        "pas",
        "temps (s)",
        "granules",
        "én. gran.",
        "réservoir",
        "créatures",
        "én. créa.",
        "mangées",
        "morts",
        "billes",
        "én. cinét."
    )
}

fn ligne_console(sortie: &mut dyn Write, s: &Statistiques) -> io::Result<()> {
    writeln!(
        sortie,
        "{:>9} {:>9.1} {:>8} {:>9.1} {:>9.1} {:>9} {:>9.1} {:>8} {:>6} {:>7} {:>12.2}",
        s.pas,
        s.temps_simule,
        s.nombre_granules,
        s.energie_granules,
        s.reservoir,
        s.nombre_creatures,
        s.energie_creatures,
        s.granules_mangees,
        s.morts,
        s.nombre_billes,
        s.energie_cinetique_billes
    )
}

/// Fait avancer `monde` de `pas` pas, en écrivant un rapport tous les
/// `intervalle` pas (et au dernier) sur la console et, s'il est fourni,
/// dans le CSV. S'arrête plus tôt si toutes les créatures sont mortes
/// (avec un dernier rapport) ; renvoie alors `true`.
///
/// Si `rejeu` est fourni, le rejeu est écrit au fil des pas (le bloc de
/// fin est écrit par l'appelant).
fn simuler(
    monde: &mut Monde,
    pas: u64,
    intervalle: u64,
    console: &mut dyn Write,
    mut csv: Option<&mut dyn Write>,
    mut rejeu: Option<&mut EcritureRejeu>,
) -> io::Result<bool> {
    entete_console(console)?;
    if let Some(csv) = csv.as_deref_mut() {
        writeln!(csv, "{ENTETE_CSV}")?;
    }
    for numero in 1..=pas {
        // black_box empêche le compilateur de simplifier la boucle : la
        // vitesse mesurée reflète de vrais pas.
        std::hint::black_box(&mut *monde).pas();
        if let Some(rejeu) = rejeu.as_mut() {
            rejeu.apres_pas(monde)?;
        }
        let fin = extinction(monde);
        if fin || est_un_rapport(numero, intervalle, pas) {
            let stats = monde.statistiques();
            ligne_console(console, &stats)?;
            if let Some(csv) = csv.as_deref_mut() {
                writeln!(csv, "{}", ligne_csv(&stats))?;
            }
        }
        if fin {
            return Ok(true);
        }
    }
    Ok(false)
}

fn lancer(
    options: &OptionsSimulation,
    chemin_csv: Option<&Path>,
    options_rejeu: Option<OptionsRejeu>,
) -> Result<(), String> {
    let config = config_des_options(options)?;
    if let Some(o) = &options_rejeu
        && o.debut >= options.pas
    {
        return Err(format!(
            "--rejeu-debut ({}) doit être inférieur à --pas ({})",
            o.debut, options.pas
        ));
    }
    let (mut monde, rapport) = creer_monde_avec_rapport(config, &options.config)?;
    avertir_si_incomplet(&rapport);
    let config = monde.config();
    // Avec l'évolution, les créatures ont le génome de départ, quel que
    // soit le cerveau de la configuration.
    let cerveaux = if config.evolution.actif {
        "évolution".to_string()
    } else {
        config.creatures.cerveau.to_string()
    };
    println!(
        "Monde {} × {}, graine {}, {} granules, {} créatures ({cerveaux}), {} billes",
        config.largeur,
        config.hauteur,
        config.graine,
        monde.granules().len(),
        monde.creatures().len(),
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

    // Rejeu : le fichier est créé tout de suite ; l'en-tête et l'image 0
    // sont écrits au pas de début.
    let mut rejeu = match &options_rejeu {
        Some(o) => Some(EcritureRejeu::ouvrir(&mut monde, o)?),
        None => None,
    };

    let mut console = io::stdout().lock();
    let debut = Instant::now();
    let eteinte = simuler(
        &mut monde,
        options.pas,
        options.rapport,
        &mut console,
        csv.as_mut().map(|c| c as &mut dyn Write),
        rejeu.as_mut(),
    )
    .map_err(|erreur| format!("erreur d'écriture : {erreur}"))?;
    let duree = debut.elapsed().as_secs_f64();
    // Rejeu : dernière image éventuelle et bloc de fin.
    let rejeu_ecrit = match rejeu {
        Some(rejeu) => rejeu.terminer(&mut monde)?,
        None => false,
    };
    if let Some(mut csv) = csv {
        csv.flush()
            .map_err(|erreur| format!("erreur d'écriture du CSV : {erreur}"))?;
    }

    println!();
    if eteinte {
        println!(
            "Toutes les créatures sont mortes au pas {} : simulation arrêtée.",
            monde.nombre_de_pas()
        );
    }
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
    if let Some(o) = options_rejeu {
        if rejeu_ecrit {
            println!(
                "Rejeu écrit      : {} (pas {} à {})",
                o.chemin.display(),
                o.debut,
                monde.nombre_de_pas()
            );
        } else {
            println!(
                "Rejeu non écrit  : la simulation s'est arrêtée avant le pas {}",
                o.debut
            );
        }
    }
    Ok(())
}

/// Fichier de rejeu en cours d'écriture. L'enregistrement commence quand
/// le monde arrive au pas de début : l'en-tête et l'image 0 sont écrits à
/// ce moment-là.
struct EcritureRejeu {
    chemin: PathBuf,
    debut: u64,
    pas_par_image: u32,
    /// Configuration complète du monde (options appliquées), en TOML, pour
    /// l'en-tête.
    config_toml: String,
    fichier: BufWriter<File>,
    /// `None` tant que l'enregistrement n'a pas commencé.
    enregistreur: Option<Enregistreur>,
}

impl EcritureRejeu {
    /// Crée le fichier (une erreur de chemin se voit tout de suite) et
    /// commence l'enregistrement si le monde est déjà au pas de début.
    fn ouvrir(monde: &mut Monde, options: &OptionsRejeu) -> Result<Self, String> {
        let erreur_ecriture = |erreur: io::Error| {
            format!(
                "impossible d'écrire le fichier de rejeu « {} » : {erreur}",
                options.chemin.display()
            )
        };
        let config_toml = toml::to_string(monde.config())
            .map_err(|erreur| format!("configuration impossible à écrire en TOML : {erreur}"))?;
        let fichier = BufWriter::new(File::create(options.chemin).map_err(erreur_ecriture)?);
        let mut ecriture = Self {
            chemin: options.chemin.to_path_buf(),
            debut: options.debut,
            pas_par_image: options.pas_par_image,
            config_toml,
            fichier,
            enregistreur: None,
        };
        ecriture.apres_pas(monde).map_err(erreur_ecriture)?;
        Ok(ecriture)
    }

    /// À appeler après chaque pas : écrit une image si c'est le moment, ou
    /// commence l'enregistrement si le monde arrive au pas de début.
    fn apres_pas(&mut self, monde: &mut Monde) -> io::Result<()> {
        if let Some(enregistreur) = &mut self.enregistreur {
            return self.fichier.write_all(&enregistreur.apres_pas(monde));
        }
        if monde.nombre_de_pas() == self.debut {
            let config_toml = std::mem::take(&mut self.config_toml);
            let (enregistreur, octets) =
                Enregistreur::demarrer(monde, config_toml, self.pas_par_image);
            self.enregistreur = Some(enregistreur);
            self.fichier.write_all(&octets)?;
        }
        Ok(())
    }

    /// Termine le fichier : dernière image éventuelle et bloc de fin.
    /// Renvoie `false` si l'enregistrement n'a jamais commencé (simulation
    /// arrêtée avant le pas de début) : le fichier, vide, est alors
    /// supprimé.
    fn terminer(mut self, monde: &mut Monde) -> Result<bool, String> {
        let erreur_ecriture = |erreur: io::Error| {
            format!(
                "erreur d'écriture du rejeu « {} » : {erreur}",
                self.chemin.display()
            )
        };
        let Some(enregistreur) = self.enregistreur.take() else {
            drop(self.fichier);
            std::fs::remove_file(&self.chemin).map_err(erreur_ecriture)?;
            return Ok(false);
        };
        self.fichier
            .write_all(&enregistreur.terminer(monde))
            .and_then(|()| self.fichier.flush())
            .map_err(erreur_ecriture)?;
        Ok(true)
    }
}

/// Lit et décode un fichier de rejeu.
fn lire_rejeu(chemin: &Path) -> Result<(Rejeu, usize), String> {
    let octets = std::fs::read(chemin).map_err(|erreur| {
        format!(
            "impossible de lire le fichier de rejeu « {} » : {erreur}",
            chemin.display()
        )
    })?;
    let rejeu = rejeu::decoder(&octets)
        .map_err(|erreur| format!("rejeu « {} » illisible : {erreur}", chemin.display()))?;
    Ok((rejeu, octets.len()))
}

/// Description d'un rejeu, en lignes stables « clé : valeur » (les tests
/// de la visionneuse les relisent).
fn info_rejeu(rejeu: &Rejeu, taille: usize) -> String {
    let e = &rejeu.entete;
    let mut compte = [0u64; 5];
    let (mut morsures, mut morts_tuees) = (0u64, 0u64);
    let mut carcasses = 0u64;
    let mut granules_depart = 0u64;
    // Naissances : créatures déjà présentes au début d'une fenêtre, petits,
    // réensemencements ; lignée et cerveaux décrits.
    let (mut presentes_debut, mut reproductions, mut reensemencements) = (0u64, 0u64, 0u64);
    let (mut generation_max, mut neurones_caches, mut cables_inactifs) = (0u32, 0u64, 0u64);
    for evenement in rejeu.evenements() {
        let rang = match evenement {
            Evenement::ApparitionGranule { origine, .. } => {
                match origine {
                    OrigineGranule::Depart => granules_depart += 1,
                    OrigineGranule::Carcasse => carcasses += 1,
                    OrigineGranule::Repousse => {}
                }
                0
            }
            Evenement::RetraitGranule { .. } => 1,
            Evenement::Naissance(d) => {
                if d.debut_fenetre {
                    presentes_debut += 1;
                } else if d.origine == OrigineCreature::Reproduction {
                    reproductions += 1;
                } else if d.origine == OrigineCreature::Reensemencement {
                    reensemencements += 1;
                }
                generation_max = generation_max.max(d.generation);
                neurones_caches += d.cerveau.nombre_caches as u64;
                cables_inactifs += d.cerveau.cables.iter().filter(|c| !c.actif).count() as u64;
                2
            }
            Evenement::Repas { .. } => 3,
            Evenement::Morsure { .. } => {
                morsures += 1;
                continue;
            }
            Evenement::Mort { tuee_par, .. } => {
                morts_tuees += u64::from(tuee_par.is_some());
                4
            }
        };
        compte[rang] += 1;
    }
    let dernier_pas = rejeu.images.last().map_or(e.pas_debut, |i| i.pas);
    let vivantes = rejeu.images.last().map_or(0, |i| i.creatures.len());
    let billes = rejeu.images.first().map_or(0, |i| i.billes.len());
    let mut lignes = vec![
        format!("taille_octets : {taille}"),
        format!("version_format : {}", rejeu.version),
        format!("version_coeur : {}", e.version_coeur),
        format!("graine : {}", e.graine),
        format!("pas_debut : {}", e.pas_debut),
        format!("evolution : {}", if e.evolution { "oui" } else { "non" }),
        format!("predation : {}", if e.predation { "oui" } else { "non" }),
        format!("canaux : {}", e.nombre_canaux),
        format!("largeur : {}", e.largeur),
        format!("hauteur : {}", e.hauteur),
        format!("pas_de_temps : {}", e.pas_de_temps),
        format!("pas_par_image : {}", e.pas_par_image),
        format!("energie_totale_max : {}", e.energie_totale_max),
        format!("images : {}", rejeu.images.len()),
        format!("dernier_pas : {dernier_pas}"),
        format!(
            "duree_simulee_s : {:.1}",
            (dernier_pas - e.pas_debut) as f64 * f64::from(e.pas_de_temps)
        ),
        format!("creatures_nees : {}", compte[2]),
        format!("presentes_debut : {presentes_debut}"),
        format!("creatures_vivantes_fin : {vivantes}"),
        format!("billes : {billes}"),
        format!("granules_depart : {granules_depart}"),
        format!("apparitions_granules : {}", compte[0]),
        format!("retraits_granules : {}", compte[1]),
        format!("naissances : {}", compte[2]),
        format!("repas : {}", compte[3]),
        format!("morts : {}", compte[4]),
        format!("morsures : {morsures}"),
        format!("morts_tuees : {morts_tuees}"),
        format!("granules_de_carcasse : {carcasses}"),
        format!("reproductions : {reproductions}"),
        format!("reensemencements : {reensemencements}"),
        format!("generation_max : {generation_max}"),
        format!("neurones_caches : {neurones_caches}"),
        format!("cables_inactifs : {cables_inactifs}"),
        format!("controles : {}", rejeu.controles.len()),
        format!("fin : {}", if rejeu.fin.is_some() { "oui" } else { "non" }),
    ];
    if let Some(fin) = &rejeu.fin {
        lignes.push(format!("empreinte_finale : {:016x}", fin.empreinte_finale));
    }
    if let Some(message) = &rejeu.avertissement {
        lignes.push(format!("avertissement : {message}"));
    }
    let mut texte = lignes.join("\n");
    texte.push('\n');
    texte
}

fn lancer_rejeu_info(chemin: &Path) -> Result<bool, String> {
    let (rejeu, taille) = lire_rejeu(chemin)?;
    print!("{}", info_rejeu(&rejeu, taille));
    Ok(true)
}

/// Résultat de `rejeu-verifier`.
#[derive(Debug, PartialEq)]
enum VerdictRejeu {
    /// Toutes les empreintes enregistrées ont été retrouvées.
    Conforme { verifications: usize },
    /// Première empreinte différente : image `image` (pas `pas`).
    Divergence { image: u64, pas: u64 },
}

/// Refait la simulation d'un rejeu (configuration TOML et graine de
/// l'en-tête, sans journal) et compare les empreintes aux contrôles
/// enregistrés, puis à l'empreinte finale. Pour une fenêtre de rejeu, la
/// simulation refait d'abord tous les pas d'avant son début (le premier
/// contrôle est celui de l'image 0, au pas de début).
fn verifier_rejeu(rejeu: &Rejeu) -> Result<VerdictRejeu, String> {
    let mut config: ConfigMonde = toml::from_str(&rejeu.entete.config_toml)
        .map_err(|erreur| format!("configuration du rejeu illisible : {erreur}"))?;
    // La graine de l'en-tête fait foi.
    config.graine = rejeu.entete.graine;
    let mut monde = Monde::nouveau(config)
        .map_err(|erreur| format!("configuration du rejeu refusée :\n{erreur}"))?;

    let mut points: Vec<(u64, u64, u64)> = rejeu
        .controles
        .iter()
        .map(|c| (c.image, c.pas, c.empreinte))
        .collect();
    if let Some(fin) = &rejeu.fin {
        points.push((
            fin.nombre_images.saturating_sub(1),
            fin.pas_final,
            fin.empreinte_finale,
        ));
    }
    for &(image, pas, empreinte) in &points {
        if pas < monde.nombre_de_pas() {
            return Err(format!("contrôles du rejeu dans le désordre (pas {pas})"));
        }
        while monde.nombre_de_pas() < pas {
            monde.pas();
        }
        if monde.empreinte() != empreinte {
            return Ok(VerdictRejeu::Divergence { image, pas });
        }
    }
    Ok(VerdictRejeu::Conforme {
        verifications: points.len(),
    })
}

fn lancer_rejeu_verifier(chemin: &Path) -> Result<bool, String> {
    let (rejeu, _) = lire_rejeu(chemin)?;
    if let Some(message) = &rejeu.avertissement {
        eprintln!("Avertissement : {message}");
    }
    let debut = Instant::now();
    let verdict = verifier_rejeu(&rejeu)?;
    println!("Rejeu            : {}", chemin.display());
    println!(
        "Pas enregistrés  : {} à {}",
        rejeu.entete.pas_debut,
        rejeu
            .images
            .last()
            .map_or(rejeu.entete.pas_debut, |i| i.pas)
    );
    println!("Temps réel       : {:.1} s", debut.elapsed().as_secs_f64());
    match verdict {
        VerdictRejeu::Conforme { verifications } => {
            println!("Empreintes comparées : {verifications}");
            println!("Rejeu conforme : oui");
            Ok(true)
        }
        VerdictRejeu::Divergence { image, pas } => {
            println!("Rejeu conforme : non (première divergence à l'image {image}, pas {pas})");
            Ok(false)
        }
    }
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
    let mut a = preparer_monde_et_avertir(options)?;
    let mut b = preparer_monde(options)?;
    println!(
        "Deux mondes identiques (graine {}, {} créatures, {} billes), {} pas, comparaison tous les {} pas…",
        a.config().graine,
        a.creatures().len(),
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

/// Ce qui pilote les créatures d'une ligne de la comparaison.
#[derive(Debug, Clone)]
enum Candidat {
    /// Un des trois cerveaux de l'étape 3.
    Cerveau(TypeCerveau),
    /// Des clones d'un génome, sans reproduction ni mutation.
    Genome(Box<Genome>),
}

impl Candidat {
    /// Le monde de ce candidat : la configuration donnée (graine comprise),
    /// avec ce cerveau, ou peuplée de clones de ce génome.
    fn monde(&self, mut config: ConfigMonde, chemin: &Path) -> Result<Monde, String> {
        match self {
            Candidat::Cerveau(cerveau) => {
                config.creatures.cerveau = *cerveau;
                creer_monde(config, chemin)
            }
            Candidat::Genome(genome) => Monde::nouveau_avec_genome(config, (**genome).clone())
                .map(|(monde, _)| monde)
                .map_err(|erreur| {
                    format!(
                        "impossible de peupler le monde « {} » de clones :\n{erreur}",
                        chemin.display()
                    )
                }),
        }
    }
}

/// Résultat d'un candidat, toutes graines confondues.
#[derive(Debug, Clone, PartialEq)]
struct LigneComparaison {
    /// Nom du candidat : le cerveau, ou le génome.
    nom: String,
    /// Créatures nées, toutes graines confondues.
    nees: u64,
    /// Durée de vie moyenne, en secondes simulées (les vivantes comptent
    /// avec leur âge actuel).
    duree_de_vie_moyenne: f64,
    /// Granules mangées par créature.
    granules_par_creature: f64,
    /// Créatures encore vivantes à la fin, toutes graines confondues.
    survivantes: u64,
}

/// Fait tourner un monde jusqu'à `pas` pas, ou jusqu'à l'extinction.
fn bilan_d_une_simulation(mut monde: Monde, pas: u64) -> BilanCreatures {
    for _ in 0..pas {
        monde.pas();
        if extinction(&monde) {
            break;
        }
    }
    monde.bilan_creatures()
}

/// Pour chaque candidat (nommé) et chaque graine de 1 à `graines`, fait
/// tourner le même monde, puis fait les moyennes par candidat.
///
/// Les simulations sont indépendantes et chacune reste déterministe : elles
/// tournent en parallèle (une simulation par fil, avec `rayon`), et les
/// résultats sont rangés dans l'ordre des travaux, donc identiques d'une
/// exécution à l'autre.
fn comparer_candidats(
    config: &ConfigMonde,
    pas: u64,
    graines: u64,
    chemin: &Path,
    candidats: &[(String, Candidat)],
) -> Result<Vec<LigneComparaison>, String> {
    if config.creatures.nombre == 0 {
        return Err(format!(
            "la configuration « {} » ne contient aucune créature (section [creatures], champ nombre)",
            chemin.display()
        ));
    }
    let travaux: Vec<(usize, u64)> = (0..candidats.len())
        .flat_map(|rang| (1..=graines).map(move |graine| (rang, graine)))
        .collect();
    let bilans: Vec<Result<BilanCreatures, String>> = travaux
        .par_iter()
        .map(|&(rang, graine)| {
            let mut c = config.clone();
            c.graine = graine;
            let monde = candidats[rang].1.monde(c, chemin)?;
            Ok(bilan_d_une_simulation(monde, pas))
        })
        .collect();

    let dt = f64::from(config.pas_de_temps);
    let mut lignes = Vec::new();
    for (rang, (nom, _)) in candidats.iter().enumerate() {
        let mut total = BilanCreatures::default();
        for (&(r, _), bilan) in travaux.iter().zip(&bilans) {
            if r == rang {
                let b = bilan.clone()?;
                total.nees += b.nees;
                total.survivantes += b.survivantes;
                total.somme_des_ages += b.somme_des_ages;
                total.granules_mangees += b.granules_mangees;
            }
        }
        let nees = total.nees.max(1) as f64;
        lignes.push(LigneComparaison {
            nom: nom.clone(),
            nees: total.nees,
            duree_de_vie_moyenne: total.somme_des_ages as f64 * dt / nees,
            granules_par_creature: total.granules_mangees as f64 / nees,
            survivantes: total.survivantes,
        });
    }
    Ok(lignes)
}

/// Les trois cerveaux de l'étape 3, nommés.
fn les_trois_cerveaux() -> Vec<(String, Candidat)> {
    TypeCerveau::TOUS
        .iter()
        .map(|&cerveau| (cerveau.nom().to_string(), Candidat::Cerveau(cerveau)))
        .collect()
}

/// Durée de vie moyenne du candidat `nom` (0 s'il est absent).
fn duree_de_vie(lignes: &[LigneComparaison], nom: &str) -> f64 {
    lignes
        .iter()
        .find(|l| l.nom == nom)
        .map_or(0.0, |l| l.duree_de_vie_moyenne)
}

/// Rapport des durées de vie moyennes braitenberg / hasard.
fn rapport_braitenberg_hasard(lignes: &[LigneComparaison]) -> f64 {
    duree_de_vie(lignes, TypeCerveau::Braitenberg.nom())
        / duree_de_vie(lignes, TypeCerveau::Hasard.nom())
}

/// Nombre de pas qui couvre `duree` secondes simulées avec des pas de `dt`
/// secondes (arrondi au pas le plus proche).
fn pas_pour_duree(duree: f64, dt: f32) -> Result<u64, String> {
    if !duree.is_finite() || duree <= 0.0 {
        return Err(format!(
            "--duree doit être un nombre de secondes strictement positif (valeur : {duree})"
        ));
    }
    Ok(((duree / f64::from(dt)).round() as u64).max(1))
}

fn lancer_comparaison(
    chemin: &Path,
    pas: u64,
    duree: Option<f64>,
    graines: u64,
    fichiers_genomes: &[PathBuf],
) -> Result<bool, String> {
    let config = charger_config(chemin)?;
    let pas = match duree {
        Some(duree) => pas_pour_duree(duree, config.pas_de_temps)?,
        None => pas,
    };
    let mut candidats = les_trois_cerveaux();
    for (numero, fichier) in fichiers_genomes.iter().enumerate() {
        let genome = evolution::lire_genome(fichier)?;
        candidats.push((
            format!("génome {}", numero + 1),
            Candidat::Genome(Box::new(genome)),
        ));
    }
    println!(
        "Comparaison des cerveaux : {} créatures, graines 1 à {graines}, {pas} pas au plus ({:.0} s simulées), {} fils",
        config.creatures.nombre,
        pas as f64 * f64::from(config.pas_de_temps),
        rayon::current_num_threads()
    );
    // Le réservoir ne dépend pas de la graine : un seul contrôle suffit.
    if config.creatures.nombre > 0 {
        let (_, rapport) = creer_monde_avec_rapport(config.clone(), chemin)?;
        avertir_si_incomplet(&rapport);
    }
    let debut = Instant::now();
    let lignes = comparer_candidats(&config, pas, graines, chemin, &candidats)?;
    let duree = debut.elapsed().as_secs_f64();

    println!();
    println!(
        "{:<13} {:>22} {:>28} {:>21} {:>14}",
        "cerveau",
        "durée de vie moy. (s)",
        "granules mangées / créature",
        "survivantes à la fin",
        "÷ braitenberg"
    );
    let reference = duree_de_vie(&lignes, TypeCerveau::Braitenberg.nom());
    for l in &lignes {
        println!(
            "{:<13} {:>22.1} {:>28.2} {:>21} {:>12.0} %",
            l.nom,
            l.duree_de_vie_moyenne,
            l.granules_par_creature,
            format!("{} / {}", l.survivantes, l.nees),
            100.0 * l.duree_de_vie_moyenne / reference
        );
    }
    if !fichiers_genomes.is_empty() {
        println!();
        for (numero, fichier) in fichiers_genomes.iter().enumerate() {
            println!("génome {} : {}", numero + 1, fichier.display());
        }
    }
    let rapport = rapport_braitenberg_hasard(&lignes);
    println!();
    println!(
        "Durée de vie braitenberg / hasard : {rapport:.2} (objectif ≥ 2 : {})",
        if rapport >= 2.0 {
            "atteint"
        } else {
            "NON atteint"
        }
    );
    println!("Temps réel : {duree:.1} s");
    Ok(true)
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let resultat = match cli.commande {
        Commande::Version => {
            println!("genofauna-core {}", genofauna_core::version());
            Ok(true)
        }
        Commande::Run {
            simulation,
            csv,
            rejeu,
            rejeu_pas,
            rejeu_debut,
        } => {
            let options_rejeu = rejeu.as_deref().map(|chemin| OptionsRejeu {
                chemin,
                pas_par_image: rejeu_pas,
                debut: rejeu_debut,
            });
            lancer(&simulation, csv.as_deref(), options_rejeu).map(|()| true)
        }
        Commande::Determinisme { simulation } => verifier_determinisme(&simulation),
        Commande::Comparer {
            config,
            pas,
            duree,
            graines,
            genomes,
        } => lancer_comparaison(&config, pas, duree, graines, &genomes),
        Commande::Evoluer {
            config,
            duree,
            repliques,
            sortie,
            fenetres,
            population_depart,
        } => evolution::lancer_evolution(
            &config,
            duree,
            repliques,
            &sortie,
            fenetres == "oui",
            &population_depart,
        ),
        Commande::Meilleur {
            dossier,
            config,
            graines,
            pas,
            sortie,
        } => evolution::lancer_meilleur(&dossier, &config, graines, pas, &sortie),
        Commande::Fuite {
            config,
            proie,
            predateur,
            graines,
            duree,
        } => predation::lancer_fuite(&config, &proie, &predateur, graines, duree),
        Commande::Tournoi {
            dossier,
            config,
            heures,
            graines,
            duree,
            candidats,
            graines_selection,
            proie_reference,
            predateur_reference,
        } => predation::lancer_tournoi(&predation::OptionsTournoi {
            dossier: &dossier,
            chemin_config: &config,
            heures: &heures,
            graines,
            duree,
            candidats: candidats as usize,
            graines_selection,
            proie_reference: &proie_reference,
            predateur_reference: &predateur_reference,
        }),
        Commande::RejeuInfo { fichier } => lancer_rejeu_info(&fichier),
        Commande::RejeuVerifier { fichier } => lancer_rejeu_verifier(&fichier),
        Commande::Archipel {
            config,
            duree,
            sortie,
            population_depart,
            sequentiel,
        } => archipel::commande_archipel(&config, duree, &sortie, &population_depart, sequentiel)
            .map(|()| true),
        Commande::ExporterCreature {
            population,
            sortie,
            id,
            ilot,
        } => archipel::commande_exporter_creature(&population, &sortie, id, &ilot).map(|()| true),
        Commande::ImporterCreature {
            creature,
            config,
            sortie,
        } => archipel::commande_importer_creature(&creature, &config, sortie.as_deref())
            .map(|()| true),
        Commande::Meta {
            config,
            ilot,
            population,
            iterations,
            horizon,
            amorcage,
            periode_remplacement,
            taille,
            graine,
            population_depart,
            sortie,
            sequentiel,
        } => meta::commande_meta(&meta::OptionsMeta {
            config,
            ilot,
            population: population as usize,
            iterations: iterations as usize,
            horizon,
            amorcage,
            periode_remplacement: periode_remplacement as usize,
            taille,
            graine,
            population_depart,
            sortie,
            sequentiel,
        })
        .map(|()| true),
        Commande::Playback {
            config,
            dossier,
            controle_genomes,
            duree,
            sortie,
        } => playback::commande_playback(&playback::OptionsPlayback {
            config,
            dossier,
            controle_genomes,
            duree,
            sortie,
        })
        .map(|()| true),
        Commande::Palier1 {
            config,
            dossier,
            genomes,
            etalon,
            predateur,
            duree_playback,
            duree_fuite,
            graines_fuite,
            sortie,
        } => palier1::commande_palier1(&palier1::OptionsPalier1 {
            config,
            dossier,
            genomes,
            etalon,
            predateur,
            duree_playback,
            duree_fuite,
            graines_fuite,
            sortie,
        })
        .map(|()| true),
        Commande::Palier2 {
            config,
            genome,
            graines,
            sortie,
        } => palier2::commande_palier2(&palier2::OptionsPalier2 {
            config,
            genome,
            graines,
            sortie,
        })
        .map(|_| true),
        Commande::Palier3 {
            config,
            genome,
            graines,
            sortie,
        } => palier3::commande_palier3(&palier3::OptionsPalier3 {
            config,
            genome,
            graines,
            sortie,
        })
        .map(|_| true),
        Commande::Palier4 {
            config,
            genome,
            graines,
            sortie,
        } => palier4::commande_palier4(&palier4::OptionsPalier4 {
            config,
            genome,
            graines,
            sortie,
        })
        .map(|_| true),
        Commande::Score {
            config,
            dossier,
            genomes,
            etalon,
            predateur,
            duree_playback,
            duree_fuite,
            graines_fuite,
            sortie,
        } => score::commande_score(&score::OptionsScore {
            config,
            dossier,
            genomes,
            etalon,
            predateur,
            duree_playback,
            duree_fuite,
            graines_fuite,
            sortie,
        })
        .map(|()| true),
        Commande::GrilleRelais {
            ecoute,
            capacite_file,
            duree_max,
            public,
            etat_dir,
            max_req_par_min,
            jeton_admin,
            config_verif,
            profil,
            cors_origine,
            etalon_verif,
            predateur_verif,
        } => grille::commande_grille_relais(&grille::OptionsGrilleRelais {
            ecoute,
            capacite_file: capacite_file as usize,
            duree_max_s: duree_max,
            mode_public: public,
            etat_dir,
            max_req_par_min: max_req_par_min as usize,
            jeton_admin,
            config_verif,
            profil_grille: profil,
            cors_origine,
            etalon_verif,
            predateur_verif,
        })
        .map(|()| true),
        Commande::GrilleNoeud {
            id,
            config,
            duree,
            sortie,
            relais,
            jeton,
            dossier_partage,
            periode_echange,
            migrants_par_echange,
            graine_decalage,
            population_depart,
            reprendre,
            sequentiel,
        } => grille::commande_grille_noeud(&grille::OptionsGrilleNoeud {
            id,
            config,
            duree,
            sortie,
            relais,
            jeton,
            dossier_partage,
            periode_echange,
            migrants_par_echange: migrants_par_echange as usize,
            graine_decalage,
            population_depart,
            reprendre,
            sequentiel,
        })
        .map(|_| true),
        Commande::Contribuer {
            relais,
            pseudo,
            id,
            jeton,
            dossier,
            config,
            cpu,
            horaires,
            fuseau,
            duree,
            sessions,
            periode_echange,
            migrants_par_echange,
            sans_records,
            intervalle_record_s,
        } => contribuer::commande_contribuer(&contribuer::OptionsContribuer {
            relais,
            pseudo,
            noeud_id: id,
            jeton,
            dossier,
            config,
            cpu_pct: cpu,
            horaires,
            fuseau_heures: fuseau,
            duree_session_s: duree,
            sessions,
            periode_echange_s: periode_echange,
            migrants_par_echange: migrants_par_echange as usize,
            soumettre_records: !sans_records,
            intervalle_record_s,
        })
        .map(|_| true),
        Commande::Poet {
            config,
            ilot,
            niches,
            iterations,
            horizon,
            amorcage,
            periode_transfert,
            periode_env,
            migrants_transfert,
            taille,
            graine,
            sans_bequilles,
            population_depart,
            sortie,
            sequentiel,
            relais,
            dossier_partage,
            noeud_id,
        } => poet::commande_poet(&poet::OptionsPoet {
            config,
            ilot,
            niches: niches as usize,
            iterations: iterations as usize,
            horizon,
            amorcage,
            periode_transfert: periode_transfert as usize,
            periode_env: periode_env as usize,
            migrants_transfert: migrants_transfert as usize,
            taille,
            graine,
            sans_bequilles,
            population_depart,
            sortie,
            sequentiel,
            relais,
            dossier_partage,
            noeud_id,
        })
        .map(|_| true),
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
            creatures: None,
            cerveau: None,
            rapport: 100,
        }
    }

    fn chemin_comparaison() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/comparaison.toml")
    }

    /// Empreintes de référence de l'étape 3 (docs/DECISIONS.md) : depuis
    /// l'étape 5a, les créatures sont construites depuis un génome, et la
    /// simulation doit rester identique bit à bit. Ignoré par défaut : les
    /// valeurs sont celles de la machine de référence (Windows) ; sous un
    /// autre système (la CI tourne sous Linux), les fonctions mathématiques
    /// (`sin`, `atan2`…) peuvent arrondir autrement. À lancer avec
    /// `cargo test -p genofauna-lab --release -- --ignored empreintes_de_reference`.
    #[test]
    #[ignore]
    fn empreintes_de_reference_de_l_etape_3() {
        let empreinte = |options: OptionsSimulation| {
            let mut monde = preparer_monde(&options).unwrap();
            for _ in 0..options.pas {
                monde.pas();
            }
            format!("{:016x}", monde.empreinte())
        };
        let comparaison = OptionsSimulation {
            config: chemin_comparaison(),
            ..options(100_000)
        };
        assert_eq!(empreinte(comparaison), "2043db9c87ec6b3b");
        assert_eq!(empreinte(options(100_000)), "b06978942a04dfcf");
        let billes = OptionsSimulation {
            billes: Some(500),
            ..options(100_000)
        };
        assert_eq!(empreinte(billes), "b91321a70187c2d4");
        // Étape 5a : monde avec évolution (relevée avant l'étape 5b, qui ne
        // doit pas la changer tant que la prédation est inactive).
        let evolution = OptionsSimulation {
            config: chemin_evolution(),
            ..options(20_000)
        };
        assert_eq!(empreinte(evolution), "84359cb714fda8e8");
    }

    #[test]
    fn la_section_predation_se_lit_avec_ses_valeurs_par_defaut() {
        let config: ConfigMonde = toml::from_str(
            "[predation]
actif = true
force_morsure = 20.0
",
        )
        .unwrap();
        assert!(config.predation.actif);
        assert_eq!(config.predation.nombre_canaux(), 3);
        assert_eq!(config.predation.force_morsure, 20.0);
        assert_eq!(config.predation.rendement_predation, 0.9);
        assert_eq!(config.valider(), Ok(()));
        // Une configuration sans [predation] (étapes 3 à 5a) : inactive.
        let config: ConfigMonde = toml::from_str("graine = 1").unwrap();
        assert!(!config.predation.actif);
        let erreur: Result<ConfigMonde, _> = toml::from_str(
            "[predation]
machoire = 1",
        );
        assert!(erreur.is_err(), "champ inconnu refusé");
    }

    #[test]
    fn population_depart_se_lit_fichier_deux_points_nombre() {
        assert_eq!(
            lire_population_depart("genomes/proies-5a.json:90"),
            Ok((PathBuf::from("genomes/proies-5a.json"), 90))
        );
        // Chemin Windows : le nombre est après le dernier deux-points.
        assert_eq!(
            lire_population_depart(r"C:\genomes\proie.json:3"),
            Ok((PathBuf::from(r"C:\genomes\proie.json"), 3))
        );
        for faux in [
            "proie.json",
            "proie.json:0",
            "proie.json:dix",
            ":4",
            "proie.json:-2",
        ] {
            assert!(lire_population_depart(faux).is_err(), "{faux}");
        }
        // Répétable.
        let cli = Cli::try_parse_from([
            "genofauna-lab",
            "evoluer",
            "--duree",
            "60",
            "--sortie",
            "x",
            "--population-depart",
            "a.json:9",
            "--population-depart",
            "b.json:1",
        ])
        .unwrap();
        match cli.commande {
            Commande::Evoluer {
                population_depart, ..
            } => assert_eq!(
                population_depart,
                [(PathBuf::from("a.json"), 9), (PathBuf::from("b.json"), 1)]
            ),
            _ => panic!("commande evoluer attendue"),
        }
    }

    /// Choix W (2026-12-08) : `predation-grand.toml` est `predation.toml`
    /// en 4 fois plus grand, avec la même densité.
    #[test]
    fn le_grand_monde_de_predation_a_la_meme_densite() {
        let racine = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let petit = charger_config(&racine.join("config/predation.toml")).unwrap();
        let grand = charger_config(&racine.join("config/predation-grand.toml")).unwrap();
        assert_eq!(
            grand.largeur * grand.hauteur,
            4.0 * petit.largeur * petit.hauteur
        );
        assert_eq!(grand.debit_nourriture, 4.0 * petit.debit_nourriture);
        assert_eq!(grand.energie_totale_max, 4.0 * petit.energie_totale_max);
        assert_eq!(grand.granules_initiales, 4 * petit.granules_initiales);
        let (e, f) = (&grand.evolution, &petit.evolution);
        assert_eq!(e.population_initiale, 4 * f.population_initiale);
        assert_eq!(e.population_min, 4 * f.population_min);
        assert_eq!(e.population_max, 4 * f.population_max);
        assert_eq!(e.carnivores_min, 4 * f.carnivores_min);
        // Le reste est identique : créatures et prédation.
        assert_eq!(grand.creatures, petit.creatures);
        assert_eq!(grand.predation, petit.predation);
    }

    /// Etape-5b §7 : invariant exact du cycle fermé à chaque pas, sur
    /// 100 000 pas de `predation.toml` avec la population amorcée :
    /// morsures, morts tuées, carcasses et naissances compris. Long en mode
    /// debug :
    /// `cargo test -p genofauna-lab --release -- --ignored invariant_de_l_energie_tient_avec_la_predation`.
    #[test]
    #[ignore]
    fn l_invariant_de_l_energie_tient_avec_la_predation() {
        let racine = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let config = charger_config(&racine.join("config/predation.toml")).unwrap();
        let genome = |nom: &str| evolution::lire_genome(&racine.join("genomes").join(nom)).unwrap();
        let max = genofauna_core::Energie::depuis_unites(config.energie_totale_max);
        let (mut monde, _) = Monde::nouveau_avec_population(
            config,
            vec![
                (genome("proies-5a.json"), 90),
                (genome("predateur-amorce.json"), 10),
            ],
        )
        .unwrap();
        let mut carcasses = 0;
        monde.activer_journal();
        for _ in 0..100_000 {
            monde.pas();
            assert_eq!(
                monde.energie_totale_exacte(),
                max,
                "pas {}",
                monde.nombre_de_pas()
            );
            carcasses += monde
                .prendre_evenements()
                .iter()
                .filter(|e| {
                    matches!(
                        e,
                        Evenement::ApparitionGranule {
                            origine: OrigineGranule::Carcasse,
                            ..
                        }
                    )
                })
                .count();
        }
        let p = monde.statistiques_predation();
        assert!(p.morsures > 0, "aucune morsure");
        assert!(p.morts_tuees > 0, "aucune mort tuée");
        assert!(carcasses > 0, "aucune carcasse");
        assert!(
            monde.statistiques_evolution().naissances > 0,
            "aucune naissance"
        );
    }

    #[test]
    fn duree_en_secondes_convertie_en_pas() {
        // 3 600 s avec des pas de 1/30 s : 108 000 pas.
        assert_eq!(pas_pour_duree(3600.0, 0.0333333), Ok(108_000));
        assert_eq!(pas_pour_duree(1000.0, 0.0333333), Ok(30_000));
        assert!(pas_pour_duree(0.0, 0.0333333).is_err());
        assert!(pas_pour_duree(f64::NAN, 0.0333333).is_err());
        // --duree et --pas ne vont pas ensemble.
        let erreur =
            Cli::try_parse_from(["genofauna-lab", "comparer", "--pas", "10", "--duree", "5"]);
        assert!(erreur.is_err());
    }

    fn chemin_evolution() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/evolution.toml")
    }

    #[test]
    fn la_configuration_d_evolution_se_lit_et_active_l_evolution() {
        let config = charger_config(&chemin_evolution()).unwrap();
        config.valider().unwrap();
        // [creatures] : valeurs de l'étape 3 ; [evolution] : valeurs par défaut.
        assert_eq!(config.creatures, genofauna_core::ConfigCreatures::default());
        assert_eq!(
            config.evolution,
            genofauna_core::ConfigEvolution {
                actif: true,
                ..Default::default()
            }
        );
        let monde = Monde::nouveau(config).unwrap();
        assert_eq!(monde.creatures().len(), 100, "population_initiale");
    }

    /// Etape-5a §8 : invariant exact du cycle fermé à chaque pas, sur
    /// 100 000 pas d'évolution, naissances, morts et réensemencements
    /// compris. Long en mode debug :
    /// `cargo test -p genofauna-lab --release -- --ignored invariant_de_l_energie_tient_avec_l_evolution`.
    #[test]
    #[ignore]
    fn l_invariant_de_l_energie_tient_avec_l_evolution() {
        let config = charger_config(&chemin_evolution()).unwrap();
        let max = genofauna_core::Energie::depuis_unites(config.energie_totale_max);
        let mut monde = Monde::nouveau(config).unwrap();
        for _ in 0..100_000 {
            monde.pas();
            assert_eq!(
                monde.energie_totale_exacte(),
                max,
                "pas {}",
                monde.nombre_de_pas()
            );
        }
        let e = monde.statistiques_evolution();
        assert!(e.naissances > 0, "aucune naissance");
        assert!(e.reensemencements > 0, "aucun réensemencement");
        assert!(monde.statistiques().morts > 0, "aucune mort");
        assert!(!monde.creatures().is_empty(), "population éteinte");
    }

    #[test]
    fn les_options_creatures_et_cerveau_remplacent_la_configuration() {
        let monde = preparer_monde(&OptionsSimulation {
            creatures: Some(4),
            cerveau: Some(TypeCerveau::Hasard),
            ..options(1)
        })
        .unwrap();
        assert_eq!(monde.creatures().len(), 4);
        assert_eq!(monde.config().creatures.cerveau, TypeCerveau::Hasard);
    }

    #[test]
    fn la_configuration_de_comparaison_se_charge() {
        let config = charger_config(&chemin_comparaison()).expect("configuration valide");
        assert_eq!(config.valider(), Ok(()));
        assert_eq!(config.creatures.nombre, 20);
        assert_eq!(config.energie_totale_max, 3000.0);
    }

    #[test]
    fn l_invariant_de_l_energie_tient_sur_comparaison_toml() {
        // Etape-3.md §5 : 100 000 pas, créatures braitenberg, invariant exact
        // à chaque pas, au moins une mort et une carcasse.
        let config = charger_config(&chemin_comparaison()).unwrap();
        assert_eq!(config.creatures.cerveau, TypeCerveau::Braitenberg);
        let max = genofauna_core::Energie::depuis_unites(config.energie_totale_max);
        let mut monde = Monde::nouveau(config).unwrap();
        for _ in 0..100_000 {
            monde.pas();
            assert_eq!(
                monde.energie_totale_exacte(),
                max,
                "pas {}",
                monde.nombre_de_pas()
            );
        }
        let s = monde.statistiques();
        assert!(s.morts >= 1, "au moins une mort");
        assert!(s.granules_de_carcasse >= 1, "au moins une carcasse");
    }

    #[test]
    fn run_s_arrete_quand_toutes_les_creatures_sont_mortes() {
        let mut monde = preparer_monde(&OptionsSimulation {
            config: chemin_comparaison(),
            cerveau: Some(TypeCerveau::Immobile),
            ..options(1)
        })
        .unwrap();
        let mut console = Vec::new();
        // Les immobiles meurent de faim en 2 500 pas (83 s), un peu plus si
        // une granule repousse dans leur bouche : bien avant 10 000.
        let eteinte = simuler(&mut monde, 10_000, 1000, &mut console, None, None).unwrap();
        assert!(eteinte);
        let fin = monde.nombre_de_pas();
        assert!((2500..10_000).contains(&fin), "arrêt au pas {fin}");
        let sortie = String::from_utf8(console).unwrap();
        assert!(
            sortie
                .lines()
                .last()
                .unwrap()
                .trim_start()
                .starts_with(&format!("{fin} ")),
            "dernier rapport au pas de l'extinction"
        );
    }

    #[test]
    fn comparer_cerveaux_donne_une_ligne_par_cerveau() {
        let config = charger_config(&chemin_comparaison()).unwrap();
        let candidats = les_trois_cerveaux();
        let lignes =
            comparer_candidats(&config, 300, 2, &chemin_comparaison(), &candidats).unwrap();
        let noms: Vec<&str> = lignes.iter().map(|l| l.nom.as_str()).collect();
        assert_eq!(noms, ["braitenberg", "hasard", "immobile"]);
        for l in &lignes {
            assert_eq!(l.nees, 40, "20 créatures × 2 graines");
            assert!(l.duree_de_vie_moyenne > 0.0);
        }
        // Le parallélisme ne change pas le résultat.
        assert_eq!(
            lignes,
            comparer_candidats(&config, 300, 2, &chemin_comparaison(), &candidats).unwrap()
        );
    }

    #[test]
    fn des_clones_du_genome_de_braitenberg_donnent_la_ligne_de_braitenberg() {
        let config = charger_config(&chemin_comparaison()).unwrap();
        let mut candidats = les_trois_cerveaux();
        let genome = Genome::braitenberg(&config.creatures);
        candidats.push(("génome 1".to_string(), Candidat::Genome(Box::new(genome))));
        let lignes =
            comparer_candidats(&config, 2000, 2, &chemin_comparaison(), &candidats).unwrap();
        assert_eq!(lignes.len(), 4);
        assert_eq!(lignes[3].nom, "génome 1");
        assert_eq!(
            LigneComparaison {
                nom: "braitenberg".to_string(),
                ..lignes[3].clone()
            },
            lignes[0]
        );
    }

    #[test]
    fn comparer_refuse_un_monde_sans_creature() {
        let config = ConfigMonde::default();
        let erreur = comparer_candidats(&config, 10, 1, Path::new("x.toml"), &les_trois_cerveaux())
            .unwrap_err();
        assert!(erreur.contains("aucune créature"));
    }

    /// Démo de l'étape 3 (Etape-3.md §5) : sur 10 graines de
    /// `config/comparaison.toml`, la durée de vie moyenne `braitenberg` est
    /// au moins 2 fois celle de `hasard`. Test long, lancé à part :
    /// `cargo test --release -p genofauna-lab -- --ignored`.
    #[test]
    #[ignore]
    fn braitenberg_vit_au_moins_deux_fois_plus_longtemps_que_hasard() {
        let config = charger_config(&chemin_comparaison()).unwrap();
        let lignes = comparer_candidats(
            &config,
            30_000,
            10,
            &chemin_comparaison(),
            &les_trois_cerveaux(),
        )
        .unwrap();
        let rapport = rapport_braitenberg_hasard(&lignes);
        assert!(rapport >= 2.0, "rapport {rapport:.2} : {lignes:?}");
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
        simuler(&mut monde, 250, 100, &mut console, Some(&mut csv), None).unwrap();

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

    #[test]
    fn un_reservoir_insuffisant_donne_un_avertissement() {
        let config = config_des_options(&OptionsSimulation {
            config: chemin_comparaison(),
            creatures: Some(1000),
            ..options(1)
        })
        .unwrap();
        let (monde, rapport) = creer_monde_avec_rapport(config, &chemin_comparaison()).unwrap();
        assert_eq!(monde.creatures().len(), 42);
        let message = rapport.avertissement().expect("un avertissement");
        assert!(message.contains("sur 1000 demandées"), "{message}");
    }

    /// Chemin temporaire propre à un test (dans `target/`).
    fn chemin_temporaire(nom: &str) -> PathBuf {
        let dossier = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tests-atelier");
        std::fs::create_dir_all(&dossier).unwrap();
        dossier.join(nom)
    }

    /// Enregistre un rejeu de `comparaison.toml` (20 créatures) sur `pas`
    /// pas, avec une image tous les `k` pas.
    fn enregistrer_rejeu(nom: &str, pas: u64, k: u32) -> PathBuf {
        let chemin = chemin_temporaire(nom);
        let options = OptionsSimulation {
            config: chemin_comparaison(),
            billes: Some(3),
            rapport: 1000,
            ..options(pas)
        };
        lancer(
            &options,
            None,
            Some(OptionsRejeu {
                chemin: &chemin,
                pas_par_image: k,
                debut: 0,
            }),
        )
        .unwrap();
        chemin
    }

    /// Enregistre avec `lancer`, comme `run --rejeu-debut`, une fenêtre de
    /// rejeu du pas `debut` au pas `pas` (une image par pas).
    fn enregistrer_fenetre(
        nom: &str,
        config: PathBuf,
        debut: u64,
        pas: u64,
    ) -> Result<PathBuf, String> {
        let chemin = chemin_temporaire(nom);
        lancer(
            &OptionsSimulation {
                config,
                rapport: 1000,
                ..options(pas)
            },
            None,
            Some(OptionsRejeu {
                chemin: &chemin,
                pas_par_image: 1,
                debut,
            }),
        )?;
        Ok(chemin)
    }

    fn chemin_rejeu_test() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/rejeu-test.toml")
    }

    #[test]
    fn run_avec_rejeu_ecrit_un_fichier_complet_et_lisible() {
        let chemin = enregistrer_rejeu("complet.gfrj", 700, 2);
        let (rejeu, taille) = lire_rejeu(&chemin).unwrap();
        assert_eq!(rejeu.avertissement, None);
        assert_eq!(rejeu.images.len(), 351); // image 0, puis tous les 2 pas
        assert_eq!(rejeu.fin.unwrap().pas_final, 700);
        // La configuration enregistrée est complète : options appliquées.
        let config: ConfigMonde = toml::from_str(&rejeu.entete.config_toml).unwrap();
        assert_eq!(config.billes_essai, 3);
        assert_eq!(config.creatures.nombre, 20);

        let info = info_rejeu(&rejeu, taille);
        assert!(info.contains("images : 351\n"), "{info}");
        assert!(info.contains("naissances : 20\n"), "{info}");
        assert!(info.contains("billes : 3\n"), "{info}");
        assert!(info.contains("fin : oui\n"), "{info}");
    }

    #[test]
    fn rejeu_verifier_reconnait_un_rejeu_conforme() {
        let chemin = enregistrer_rejeu("conforme.gfrj", 700, 1);
        let (rejeu, _) = lire_rejeu(&chemin).unwrap();
        // Contrôles aux images 0, 300 et 600, puis la fin.
        assert_eq!(
            verifier_rejeu(&rejeu).unwrap(),
            VerdictRejeu::Conforme { verifications: 4 }
        );
    }

    #[test]
    fn rejeu_verifier_detecte_une_graine_modifiee() {
        let chemin = enregistrer_rejeu("graine-modifiee.gfrj", 400, 1);
        let (mut rejeu, _) = lire_rejeu(&chemin).unwrap();
        rejeu.entete.graine += 1;
        // On réécrit le fichier modifié, puis on le relit comme l'atelier.
        let modifie = chemin_temporaire("graine-modifiee-2.gfrj");
        std::fs::write(&modifie, rejeu::encoder(&rejeu)).unwrap();
        let (relu, _) = lire_rejeu(&modifie).unwrap();
        assert_eq!(
            verifier_rejeu(&relu).unwrap(),
            VerdictRejeu::Divergence { image: 0, pas: 0 }
        );
    }

    #[test]
    fn run_avec_rejeu_debut_ecrit_une_fenetre_conforme() {
        let chemin = enregistrer_fenetre("fenetre.gfrj", chemin_comparaison(), 300, 700).unwrap();
        let (rejeu, taille) = lire_rejeu(&chemin).unwrap();
        assert_eq!(rejeu.entete.pas_debut, 300);
        assert_eq!(rejeu.images.len(), 401);
        assert_eq!(rejeu.images[0].pas, 300);
        // Contrôles aux images 0 (pas 300) et 300 (pas 600), puis la fin :
        // la vérification refait d'abord les 300 premiers pas.
        assert_eq!(
            verifier_rejeu(&rejeu).unwrap(),
            VerdictRejeu::Conforme { verifications: 3 }
        );
        let info = info_rejeu(&rejeu, taille);
        assert!(info.contains("pas_debut : 300\n"), "{info}");
        assert!(info.contains("evolution : non\n"), "{info}");
        assert!(info.contains("duree_simulee_s : 13.3\n"), "{info}");
        // Sans évolution, les seules naissances sont celles du début.
        let vivantes = rejeu.images[0].creatures.len();
        assert!(
            info.contains(&format!("presentes_debut : {vivantes}\n")),
            "{info}"
        );
        assert!(
            info.contains(&format!("naissances : {vivantes}\n")),
            "{info}"
        );
    }

    #[test]
    fn une_fenetre_d_un_monde_qui_evolue_est_conforme() {
        // La fenêtre du rejeu de test de la visionneuse.
        let chemin =
            enregistrer_fenetre("fenetre-evolution.gfrj", chemin_rejeu_test(), 900, 1500).unwrap();
        let (rejeu, taille) = lire_rejeu(&chemin).unwrap();
        assert!(rejeu.entete.evolution);
        assert!(matches!(
            verifier_rejeu(&rejeu).unwrap(),
            VerdictRejeu::Conforme { .. }
        ));
        let info = info_rejeu(&rejeu, taille);
        assert!(info.contains("evolution : oui\n"), "{info}");
        assert!(!info.contains("reproductions : 0\n"), "{info}");
    }

    #[test]
    fn un_rejeu_qui_commencerait_a_la_fin_est_refuse() {
        let erreur =
            enregistrer_fenetre("trop-tard.gfrj", chemin_comparaison(), 500, 500).unwrap_err();
        assert!(
            erreur.contains("--rejeu-debut (500) doit être inférieur à --pas (500)"),
            "{erreur}"
        );
    }

    #[test]
    fn un_rejeu_jamais_commence_n_est_pas_ecrit() {
        // Les immobiles meurent tous avant le pas 9 000 (voir
        // run_s_arrete_quand_toutes_les_creatures_sont_mortes).
        let chemin = chemin_temporaire("jamais.gfrj");
        lancer(
            &OptionsSimulation {
                config: chemin_comparaison(),
                cerveau: Some(TypeCerveau::Immobile),
                rapport: 10_000,
                ..options(10_000)
            },
            None,
            Some(OptionsRejeu {
                chemin: &chemin,
                pas_par_image: 1,
                debut: 9000,
            }),
        )
        .unwrap();
        assert!(!chemin.exists());
    }

    #[test]
    fn un_rejeu_absent_ou_invalide_donne_une_erreur_claire() {
        let erreur = lire_rejeu(Path::new("absent.gfrj")).unwrap_err();
        assert!(erreur.contains("impossible de lire"), "{erreur}");
        let chemin = chemin_temporaire("invalide.gfrj");
        std::fs::write(&chemin, "pas un rejeu").unwrap();
        let erreur = lire_rejeu(&chemin).unwrap_err();
        assert!(erreur.contains("signature GFRJ absente"), "{erreur}");
    }

    /// Fabrique `corps-varies.gfrj` pour la visionneuse (étape 5a) : un
    /// rejeu de trois créatures de Braitenberg ordinaires dans le monde de
    /// `config/rejeu-test.toml` (évolution désactivée), dont on modifie à la
    /// main la description :
    /// rayon 2,5 avec 3 paires d'yeux de portées et d'ouvertures
    /// différentes ; rayon 1,0 avec des yeux très écartés ; corps proche de
    /// celui de l'étape 3. Les positions restent celles de la simulation :
    /// seul l'affichage des corps et des cônes de vision est vérifié.
    /// Lancé par `scripts/generer-rejeu-test.ps1`.
    #[test]
    #[ignore]
    fn generer_rejeu_corps_varies() {
        use genofauna_core::cerveau::{Cable, Cerveau};
        use genofauna_core::organes::Organe;
        use genofauna_core::{ConfigCreatures, Vec2};

        let mut config = charger_config(&chemin_rejeu_test()).unwrap();
        config.evolution.actif = false;
        config.creatures = ConfigCreatures {
            nombre: 3,
            ..ConfigCreatures::default()
        };
        let mut monde = Monde::nouveau(config).unwrap();
        let config_toml = toml::to_string(monde.config()).unwrap();
        let (mut enregistreur, mut octets) = Enregistreur::demarrer(&mut monde, config_toml, 1);
        for _ in 0..300 {
            monde.pas();
            octets.extend(enregistreur.apres_pas(&mut monde));
        }
        octets.extend(enregistreur.terminer(&mut monde));
        let mut rejeu = rejeu::decoder(&octets).unwrap();

        // Plan du corps d'après un rayon et des paires d'yeux (angle,
        // portée, demi-angle) : yeux gauche puis droit (ici posés sur le
        // bord du corps), déplaceurs, bouche.
        let plan = |rayon: f32, paires: &[(f32, f32, f32)]| -> Vec<Organe> {
            let mut organes = Vec::new();
            for &(a, portee, demi_angle) in paires {
                for signe in [1.0, -1.0] {
                    organes.push(Organe::oeil(
                        Vec2::new(rayon * a.cos(), signe * rayon * a.sin()),
                        signe * a,
                        portee,
                        demi_angle,
                    ));
                }
            }
            for signe in [1.0, -1.0] {
                organes.push(Organe::deplaceur(Vec2::new(0.0, signe * rayon), 0.0, 1.0));
            }
            organes.push(Organe::bouche(Vec2::new(rayon, 0.0)));
            organes
        };
        // Câblage de Braitenberg branché sur la première paire d'yeux.
        let cerveau = |yeux: usize| {
            let cable = |source: usize, sortie: usize| Cable {
                source,
                cible: yeux + sortie,
                poids: 1.0,
                actif: true,
            };
            Cerveau::nouveau(yeux, 2, 0, vec![cable(0, 1), cable(1, 0)], vec![0.3; 2]).unwrap()
        };
        let mut modifiees = 0;
        for image in &mut rejeu.images {
            for evenement in &mut image.evenements {
                if let Evenement::Naissance(d) = evenement {
                    let (rayon, paires): (f32, Vec<(f32, f32, f32)>) = match modifiees {
                        // Longue et étroite, moyenne, courte et large.
                        0 => (
                            2.5,
                            vec![(0.3, 25.0, 0.2), (0.8, 12.0, 0.6), (1.3, 6.0, 1.2)],
                        ),
                        1 => (1.0, vec![(1.4, 15.0, 0.8)]),
                        _ => (d.rayon, vec![(0.5, 15.0, 0.8)]),
                    };
                    d.rayon = rayon;
                    d.organes = plan(rayon, &paires);
                    d.cerveau = cerveau(2 * paires.len());
                    modifiees += 1;
                }
            }
        }
        assert_eq!(modifiees, 3);
        let sortie = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../unity/GenofaunaViewer/Assets/Tests/Donnees/corps-varies.gfrj");
        std::fs::write(&sortie, rejeu::encoder(&rejeu)).unwrap();
    }
}
