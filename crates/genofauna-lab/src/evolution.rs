//! Évolution dans l'atelier (étape 5a) : les commandes `evoluer` et
//! `meilleur`, et la lecture et l'écriture des génomes en JSON.
//!
//! - `evoluer` fait tourner N **répliques** du même monde (graines 1 à N)
//!   en parallèle, une par fil. Chacune reste mono-fil et déterministe : une
//!   réplique donne les mêmes fichiers qu'on en lance 1 ou 8. Chaque
//!   réplique écrit dans son dossier `replique-<graine>/` :
//!   - `stats.csv` : une ligne au départ, puis toutes les 60 s simulées, et
//!     une dernière à la fin (ou à l'extinction) ;
//!   - `archive-final.json` et `population-final.json` : les génomes de
//!     l'archive et ceux des créatures vivantes, à la fin ;
//!   - `population-<heure>.json` : les génomes des créatures vivantes à la
//!     fin de chaque heure simulée (pour juger les progrès heure par heure) ;
//!   - `bilans-carnivores.csv` : le bilan d'énergie de chaque carnivore,
//!     une ligne à sa mort, puis une ligne par carnivore encore vivant à la
//!     fin (étape 5c, diagnostic des prédateurs) ;
//!   - des **fenêtres de rejeu** : `fenetre-<heure>.gfrj`, les 2 premières
//!     minutes de chaque heure simulée, et `fenetre-fin.gfrj`, les 5
//!     dernières minutes.
//!
//!   Avec `--population-depart fichier.json:N` (répétable), la population de
//!   départ est faite de N clones de chaque génome (protocole amorcé de
//!   l'étape 5b) ; les prédateurs ne sont alors réensemencés que pendant les
//!   8 premières heures simulées.
//! - `meilleur` juge chaque génome distinct d'une réplique avec des clones,
//!   sans évolution, dans un monde de comparaison, et écrit celui dont la
//!   durée de vie moyenne est la plus longue.

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

use genofauna_core::bilan::BilanFinal;
use genofauna_core::genome::{Classe, VERSIONS_GENOME_LISIBLES};
use genofauna_core::{ConfigMonde, EntreeArchive, Genome, Monde, RapportDemarrage};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::{
    Candidat, EcritureRejeu, LigneComparaison, OptionsRejeu, avertir_si_incomplet, charger_config,
    comparer_candidats, creer_monde_avec_rapport,
};

/// Une ligne de `stats.csv` toutes les 60 s simulées.
const SECONDES_PAR_RELEVE: f64 = 60.0;
/// Une heure simulée : une ligne de progression et une fenêtre de rejeu.
const SECONDES_PAR_HEURE: f64 = 3600.0;
/// Durée de la fenêtre de rejeu du début de chaque heure.
const DUREE_FENETRE_HEURE: f64 = 120.0;
/// Durée de la fenêtre de rejeu de la fin.
const DUREE_FENETRE_FIN: f64 = 300.0;
/// Dans les fenêtres, une image de rejeu tous les 3 pas (10 images par
/// seconde simulée) : des fichiers trois fois plus petits qu'avec une image
/// par pas, assez fins pour suivre les créatures dans la visionneuse.
const PAS_PAR_IMAGE_FENETRE: u32 = 3;

const FICHIER_STATS: &str = "stats.csv";
const FICHIER_ARCHIVE: &str = "archive-final.json";
const FICHIER_POPULATION: &str = "population-final.json";
const FICHIER_BILANS: &str = "bilans-carnivores.csv";

/// En-tête de `bilans-carnivores.csv` (étape 5c, diagnostic). Temps en
/// secondes simulées ; énergies en unités. `fin` : faim, tuee ou vivante.
/// Les repas de proie absents (jamais mordu avec profit) sont vides.
/// `juvenile` (étape 5c, croissance) : 1 si la créature grandissait encore
/// au moment du relevé, 0 sinon. `tueur_classe`, `tueur_rayon` et
/// `tueur_juvenile` (étape 5c, qui tue les jeunes carnivores) : le mordeur
/// d'un carnivore tué, à ce pas ; vides pour les autres fins.
/// `tueur_meme_lignee` (étape 5c, reconnaître les siens) : 1 si ce mordeur
/// a le même fondateur que sa victime, 0 sinon ; vide pour les autres fins.
const ENTETE_BILANS: &str = "temps_s,id,fin,generation,rayon,machoire,regime,age_s,naissance_s,proies_tuees,descendants,proies_a_portee,reserve,energie_naissance,gagne_proies,gagne_carcasses,gagne_plantes,perdu_morsures,depense_totale,depense_corps,depense_yeux,depense_cerveau,depense_machoire,depense_deplaceurs,donne_aux_petits,premier_repas_proie_s,dernier_repas_proie_s,juvenile,tueur_classe,tueur_rayon,tueur_juvenile,tueur_meme_lignee";

/// Une ligne de `bilans-carnivores.csv`, pour un pas de temps `dt`.
fn ligne_bilan(r: &BilanFinal, dt: f64) -> String {
    let b = &r.bilan;
    let s = |pas: u64| pas as f64 * dt;
    let instant = |pas: Option<u64>| pas.map(|p| format!("{:.2}", s(p))).unwrap_or_default();
    let e = |energie: genofauna_core::Energie| format!("{:.3}", energie.en_unites());
    format!(
        "{:.2},{},{},{},{:.4},{:.4},{:.4},{:.2},{:.2},{},{},{},{},{},{},{},{},{},{},{:.3},{:.3},{:.3},{:.3},{:.3},{},{},{},{},{}",
        s(r.pas),
        r.id,
        r.fin.nom(),
        r.generation,
        r.rayon,
        r.machoire,
        r.regime,
        s(r.age),
        s(b.pas_naissance),
        r.proies_tuees,
        r.descendants,
        r.proies_a_portee,
        e(r.reserve),
        e(b.energie_naissance),
        e(b.gagne_proies),
        e(b.gagne_carcasses),
        e(b.gagne_plantes),
        e(b.perdu_morsures),
        e(b.depense_totale),
        b.depense_corps,
        b.depense_yeux,
        b.depense_cerveau,
        b.depense_machoire,
        b.depense_deplaceurs,
        e(b.donne_aux_petits),
        instant(b.pas_premier_repas_proie),
        instant(b.pas_dernier_repas_proie),
        u8::from(r.juvenile),
        colonnes_tueur(r),
    )
}

/// Les quatre colonnes du tueur (classe, rayon, juvénile, même lignée), séparées par des
/// virgules ; vides si la créature n'a pas été tuée.
fn colonnes_tueur(r: &BilanFinal) -> String {
    match r.tueur {
        Some(t) => format!(
            "{},{:.4},{},{}",
            t.classe.nom(),
            t.rayon,
            u8::from(t.juvenile),
            u8::from(t.meme_lignee)
        ),
        None => ",,,".to_string(),
    }
}

/// Écrit les relevés des carnivores parmi `releves`.
fn ecrire_bilans_carnivores(
    sortie: &mut impl Write,
    releves: &[BilanFinal],
    dt: f64,
) -> io::Result<()> {
    for r in releves.iter().filter(|r| r.classe == Classe::Carnivore) {
        writeln!(sortie, "{}", ligne_bilan(r, dt))?;
    }
    Ok(())
}

/// Protocole amorcé (Etape-5b §5.3) : les prédateurs peuvent être
/// réensemencés par le plancher pendant les 8 premières heures simulées,
/// plus ensuite (1 h à l'origine, 4 h après le choix K, 8 h depuis le choix
/// U du 2026-12-08).
const PLANCHER_PREDATEURS_AMORCE: f32 = 28_800.0;

/// Fichier de la population à la fin de l'heure simulée `heure` (1 : la
/// première).
pub(crate) fn fichier_population_heure(heure: u64) -> String {
    format!("population-{heure}.json")
}

/// Colonnes de `stats.csv`. Les trois colonnes « période » comptent ce qui
/// s'est passé depuis la ligne précédente : granules mangées, minutes vécues
/// par l'ensemble des créatures, et leur rapport (granules mangées par
/// créature et par minute de vie). Naissances, morts et réensemencements
/// sont cumulés depuis le début ; les moyennes portent sur les créatures
/// vivantes.
///
/// Étape 5b (§5.4), pour chaque classe (herbivore, omnivore, carnivore) :
/// population, rayon moyen et taille moyenne de mâchoire (0 pour une
/// créature sans mâchoire) ; pour tout le monde : régime moyen, nombre de
/// créatures par tranche de régime (`regime_0` : de 0 à 0,1 ; …
/// `regime_9` : de 0,9 à 1), puis, cumulés : morsures, morts de faim,
/// morts tuées et énergie assimilée par les mordeurs. Sans prédation, ces
/// colonnes restent à 0 (tout le monde est herbivore au régime 0).
///
/// Étape 5c (§3.2), pour chaque bande (nord, milieu, sud : tiers de la
/// hauteur, le nord en haut) et pour les herbivores puis les carnivores
/// (les omnivores sont rares et ne sont pas détaillés) : population, rayon
/// moyen, nombre moyen de paires d'yeux, régime moyen ; puis le nombre de
/// granules présentes dans chaque bande. Toujours écrites, même sans
/// gradient, pour garder un seul format de fichier.
///
/// Étape 5c, deuxième passage (refuges) : herbivores, carnivores et
/// granules dont le centre est à l'intérieur d'un fourré (0 sans fourré).
///
/// Étape 5c, croissance des petits : herbivores et carnivores juvéniles
/// (qui grandissent encore), puis, cumulées, les créatures tuées alors
/// qu'elles étaient juvéniles (0 sans croissance).
const ENTETE_STATS: &str = "temps_s,pas,population,naissances,morts,reensemencements,\
generation_moyenne,generation_max,cables_actifs_moyens,neurones_caches_moyens,\
paires_yeux_moyennes,rayon_moyen,granules_mangees_periode,minutes_vecues_periode,\
granules_par_minute_de_vie,energie_granules,energie_creatures,reservoir,reensemencements_herbivores,reensemencements_omnivores,reensemencements_carnivores,\
population_herbivores,rayon_moyen_herbivores,machoire_moyenne_herbivores,\
population_omnivores,rayon_moyen_omnivores,machoire_moyenne_omnivores,\
population_carnivores,rayon_moyen_carnivores,machoire_moyenne_carnivores,\
regime_moyen,regime_0,regime_1,regime_2,regime_3,regime_4,regime_5,regime_6,regime_7,regime_8,regime_9,\
morsures,morts_famine,morts_tuees,energie_predation,\
nord_population_herbivores,nord_rayon_moyen_herbivores,nord_paires_yeux_herbivores,nord_regime_moyen_herbivores,\
nord_population_carnivores,nord_rayon_moyen_carnivores,nord_paires_yeux_carnivores,nord_regime_moyen_carnivores,\
milieu_population_herbivores,milieu_rayon_moyen_herbivores,milieu_paires_yeux_herbivores,milieu_regime_moyen_herbivores,\
milieu_population_carnivores,milieu_rayon_moyen_carnivores,milieu_paires_yeux_carnivores,milieu_regime_moyen_carnivores,\
sud_population_herbivores,sud_rayon_moyen_herbivores,sud_paires_yeux_herbivores,sud_regime_moyen_herbivores,\
sud_population_carnivores,sud_rayon_moyen_carnivores,sud_paires_yeux_carnivores,sud_regime_moyen_carnivores,\
granules_nord,granules_milieu,granules_sud,herbivores_dans_fourres,carnivores_dans_fourres,granules_dans_fourres,\
juveniles_herbivores,juveniles_carnivores,tuees_juveniles";

/// Les colonnes de l'étape 5b d'une ligne de `stats.csv` (classes, régime,
/// prédation), virgule de tête comprise.
fn colonnes_predation(monde: &Monde) -> String {
    let mut nombre = [0u64; 3];
    let mut rayons = [0f64; 3];
    let mut machoires = [0f64; 3];
    let mut tranches = [0u64; 10];
    let mut regimes = 0f64;
    for c in monde.creatures() {
        let g = &c.genome;
        let k = g.classe().rang();
        nombre[k] += 1;
        rayons[k] += f64::from(g.rayon);
        machoires[k] += g.machoire.map_or(0.0, |m| f64::from(m.taille));
        regimes += f64::from(g.regime);
        // Régime 1 : dans la dernière tranche. La petite marge range 0,7
        // (0,699 999 99 en f32) dans la tranche 7, comme on l'écrit.
        tranches[((g.regime * 10.0 + 1e-4) as usize).min(9)] += 1;
    }
    let moyenne = |somme: f64, n: u64| if n > 0 { somme / n as f64 } else { 0.0 };
    let mut ligne = String::new();
    for classe in Classe::TOUTES {
        let k = classe.rang();
        ligne += &format!(
            ",{},{:.4},{:.4}",
            nombre[k],
            moyenne(rayons[k], nombre[k]),
            moyenne(machoires[k], nombre[k])
        );
    }
    ligne += &format!(",{:.4}", moyenne(regimes, monde.creatures().len() as u64));
    for t in tranches {
        ligne += &format!(",{t}");
    }
    let p = monde.statistiques_predation();
    ligne += &format!(
        ",{},{},{},{:.3}",
        p.morsures, p.morts_famine, p.morts_tuees, p.energie_predation
    );
    ligne
}

/// Bandes de l'étape 5c, dans l'ordre des colonnes de `stats.csv`.
const BANDES: [Bande; 3] = [Bande::Nord, Bande::Milieu, Bande::Sud];

/// Bande de mesure de l'étape 5c : un tiers de la hauteur du monde.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bande {
    /// Tiers du haut (`y` grand) : le nord, où la nourriture est rare
    /// avec un gradient.
    Nord,
    /// Tiers du milieu.
    Milieu,
    /// Tiers du bas (`y` petit) : le sud, où la nourriture abonde.
    Sud,
}

impl Bande {
    /// Bande d'une position `y` dans un monde de hauteur `hauteur`. Les
    /// limites appartiennent à la bande du dessus ; `y = hauteur` est au nord.
    fn de(y: f32, hauteur: f32) -> Bande {
        let tiers = (y / hauteur * 3.0).floor();
        if tiers >= 2.0 {
            Bande::Nord
        } else if tiers >= 1.0 {
            Bande::Milieu
        } else {
            Bande::Sud
        }
    }

    /// Rang de la bande dans `BANDES`.
    fn rang(self) -> usize {
        match self {
            Bande::Nord => 0,
            Bande::Milieu => 1,
            Bande::Sud => 2,
        }
    }
}

/// Les colonnes de l'étape 5c d'une ligne de `stats.csv` (mesures par
/// bande), virgule de tête comprise. Mesure seulement : rien ne change dans
/// la simulation.
fn colonnes_bandes(monde: &Monde) -> String {
    // Indices : [bande][0 = herbivores, 1 = carnivores].
    let mut nombre = [[0u64; 2]; 3];
    let mut rayons = [[0f64; 2]; 3];
    let mut yeux = [[0f64; 2]; 3];
    let mut regimes = [[0f64; 2]; 3];
    let hauteur = monde.config().hauteur;
    for c in monde.creatures() {
        let g = &c.genome;
        let k = match g.classe() {
            Classe::Herbivore => 0,
            Classe::Carnivore => 1,
            Classe::Omnivore => continue,
        };
        let b = Bande::de(c.corps.position.y, hauteur).rang();
        nombre[b][k] += 1;
        rayons[b][k] += f64::from(g.rayon);
        yeux[b][k] += g.paires_yeux.len() as f64;
        regimes[b][k] += f64::from(g.regime);
    }
    let mut granules = [0u64; 3];
    for granule in monde.granules() {
        granules[Bande::de(granule.position.y, hauteur).rang()] += 1;
    }
    let moyenne = |somme: f64, n: u64| if n > 0 { somme / n as f64 } else { 0.0 };
    let mut ligne = String::new();
    for bande in BANDES {
        let b = bande.rang();
        for k in 0..2 {
            let n = nombre[b][k];
            ligne += &format!(
                ",{n},{:.4},{:.4},{:.4}",
                moyenne(rayons[b][k], n),
                moyenne(yeux[b][k], n),
                moyenne(regimes[b][k], n)
            );
        }
    }
    for g in granules {
        ligne += &format!(",{g}");
    }
    ligne
}

/// Les colonnes des fourrés (étape 5c, deuxième passage) d'une ligne de
/// `stats.csv`, virgule de tête comprise : herbivores, carnivores et
/// granules dont le centre est à l'intérieur d'un fourré. Mesure seulement.
fn colonnes_fourres(monde: &Monde) -> String {
    let fourres = &monde.config().fourres;
    let dedans = |p| fourres.iter().any(|f| f.contient(p));
    let (mut herbivores, mut carnivores) = (0u64, 0u64);
    for c in monde.creatures() {
        if dedans(c.corps.position) {
            match c.genome.classe() {
                Classe::Herbivore => herbivores += 1,
                Classe::Carnivore => carnivores += 1,
                Classe::Omnivore => {}
            }
        }
    }
    let granules = monde
        .granules()
        .iter()
        .filter(|g| dedans(g.position))
        .count();
    format!(",{herbivores},{carnivores},{granules}")
}

/// Les colonnes de la croissance (étape 5c, choix C) d'une ligne de
/// `stats.csv`, virgule de tête comprise : herbivores et carnivores
/// juvéniles vivants, puis le cumul des créatures tuées juvéniles. Mesure
/// seulement.
fn colonnes_croissance(monde: &Monde) -> String {
    let (mut herbivores, mut carnivores) = (0u64, 0u64);
    for c in monde.creatures().iter().filter(|c| c.en_croissance) {
        match c.genome.classe() {
            Classe::Herbivore => herbivores += 1,
            Classe::Carnivore => carnivores += 1,
            Classe::Omnivore => {}
        }
    }
    let tuees = monde.statistiques_predation().morts_tuees_juveniles;
    format!(",{herbivores},{carnivores},{tuees}")
}

// ---------------------------------------------------------------------------
// Génomes en JSON
// ---------------------------------------------------------------------------

/// La version seule, lue avant le reste : un génome d'une autre version est
/// refusé avec un message clair, même si ses champs ont changé.
#[derive(Deserialize)]
struct VersionSeule {
    version: u32,
}

/// Une entrée d'archive réduite à la version de son génome.
#[derive(Deserialize)]
struct EntreeVersionSeule {
    genome: VersionSeule,
}

/// Lit un fichier texte, avec un message clair en cas d'échec.
fn lire_texte(chemin: &Path) -> Result<String, String> {
    std::fs::read_to_string(chemin)
        .map_err(|erreur| format!("impossible de lire « {} » : {erreur}", chemin.display()))
}

/// Refuse une version de génome que cet atelier ne sait pas lire.
fn verifier_version(version: u32, chemin: &Path) -> Result<(), String> {
    if VERSIONS_GENOME_LISIBLES.contains(&version) {
        Ok(())
    } else {
        Err(format!(
            "« {} » contient un génome en version {version} : cet atelier ne lit que les versions {} à {}",
            chemin.display(),
            VERSIONS_GENOME_LISIBLES.start(),
            VERSIONS_GENOME_LISIBLES.end()
        ))
    }
}

/// Message d'erreur d'un fichier JSON illisible.
fn illisible(chemin: &Path, erreur: serde_json::Error) -> String {
    format!("« {} » est illisible : {erreur}", chemin.display())
}

/// Lit un génome écrit en JSON (`texte`, venu du fichier `chemin`) : la
/// version d'abord, puis le génome, qui doit être valide.
fn genome_depuis_json(texte: &str, chemin: &Path) -> Result<Genome, String> {
    let VersionSeule { version } =
        serde_json::from_str(texte).map_err(|erreur| illisible(chemin, erreur))?;
    verifier_version(version, chemin)?;
    let mut genome: Genome =
        serde_json::from_str(texte).map_err(|erreur| illisible(chemin, erreur))?;
    genome.mettre_a_jour();
    genome.valider().map_err(|erreur| {
        format!(
            "« {} » contient un génome invalide : {erreur}",
            chemin.display()
        )
    })?;
    Ok(genome)
}

/// Lit un fichier de génome (JSON), par exemple celui écrit par `meilleur`.
pub fn lire_genome(chemin: &Path) -> Result<Genome, String> {
    genome_depuis_json(&lire_texte(chemin)?, chemin)
}

/// Lit une liste d'entrées (`archive-final.json` ou `population-final.json`) :
/// les versions des génomes d'abord, puis les entrées, dont les génomes
/// doivent être valides.
pub(crate) fn lire_entrees(chemin: &Path) -> Result<Vec<EntreeArchive>, String> {
    let texte = lire_texte(chemin)?;
    let versions: Vec<EntreeVersionSeule> =
        serde_json::from_str(&texte).map_err(|erreur| illisible(chemin, erreur))?;
    for entree in &versions {
        verifier_version(entree.genome.version, chemin)?;
    }
    let mut entrees: Vec<EntreeArchive> =
        serde_json::from_str(&texte).map_err(|erreur| illisible(chemin, erreur))?;
    for entree in &mut entrees {
        entree.genome.mettre_a_jour();
        entree.genome.valider().map_err(|erreur| {
            format!(
                "« {} » : le génome de la créature {} est invalide : {erreur}",
                chemin.display(),
                entree.id
            )
        })?;
    }
    Ok(entrees)
}

/// Écrit une valeur en JSON indenté (lisible dans un éditeur de texte).
pub(crate) fn ecrire_json<T: Serialize + ?Sized>(chemin: &Path, valeur: &T) -> Result<(), String> {
    let mut texte = serde_json::to_string_pretty(valeur)
        .map_err(|erreur| format!("impossible d'écrire « {} » : {erreur}", chemin.display()))?;
    texte.push('\n');
    std::fs::write(chemin, texte)
        .map_err(|erreur| format!("impossible d'écrire « {} » : {erreur}", chemin.display()))
}

/// Les créatures vivantes, au format de l'archive (pour
/// `population-final.json`), par identifiant croissant.
pub(crate) fn entrees_de_la_population(monde: &Monde) -> Vec<EntreeArchive> {
    monde
        .creatures()
        .iter()
        .map(|c| EntreeArchive {
            id: c.id,
            descendants: c.descendants,
            generation: c.generation,
            fondateur: c.fondateur,
            genome: c.genome.clone(),
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Calendrier d'une réplique
// ---------------------------------------------------------------------------

/// Nombre de pas pour `secondes` simulées : au plus proche, au moins 1.
fn pas_pour(secondes: f64, pas_de_temps: f32) -> u64 {
    ((secondes / f64::from(pas_de_temps)).round() as u64).max(1)
}

/// Une fenêtre de rejeu : du pas `debut` au pas `fin`.
#[derive(Debug, Clone, PartialEq)]
struct Fenetre {
    /// Nom du fichier, dans le dossier de la réplique.
    nom: String,
    debut: u64,
    fin: u64,
}

/// Les fenêtres de rejeu d'une simulation de `total` pas : une de
/// `duree_heure` pas au début de chaque heure (si elle se termine avant la
/// fenêtre de fin), puis celle de fin, sur les `duree_fin` derniers pas (ou
/// toute la simulation si elle est plus courte). Dans l'ordre, sans
/// chevauchement : deux fenêtres peuvent seulement se toucher.
fn plan_des_fenetres(
    total: u64,
    pas_par_heure: u64,
    duree_heure: u64,
    duree_fin: u64,
) -> Vec<Fenetre> {
    let debut_fin = total.saturating_sub(duree_fin);
    let mut fenetres = Vec::new();
    let mut heure = 0;
    while heure * pas_par_heure + duree_heure <= debut_fin {
        fenetres.push(Fenetre {
            nom: format!("fenetre-{heure}.gfrj"),
            debut: heure * pas_par_heure,
            fin: heure * pas_par_heure + duree_heure,
        });
        heure += 1;
    }
    fenetres.push(Fenetre {
        nom: "fenetre-fin.gfrj".to_string(),
        debut: debut_fin,
        fin: total,
    });
    fenetres
}

/// Ce qu'une réplique fait, et quand, en pas.
#[derive(Debug, Clone, PartialEq)]
struct Calendrier {
    /// Pas à simuler.
    pas_total: u64,
    /// Une ligne de `stats.csv` tous les `pas_par_releve` pas.
    pas_par_releve: u64,
    /// Une ligne de progression tous les `pas_par_heure` pas.
    pas_par_heure: u64,
    /// Fenêtres de rejeu, dans l'ordre, sans chevauchement.
    fenetres: Vec<Fenetre>,
}

impl Calendrier {
    /// Calendrier d'une évolution de `duree` secondes simulées.
    fn pour(duree: f64, pas_de_temps: f32, avec_fenetres: bool) -> Self {
        let pas_total = pas_pour(duree, pas_de_temps);
        let pas_par_heure = pas_pour(SECONDES_PAR_HEURE, pas_de_temps);
        let fenetres = if avec_fenetres {
            plan_des_fenetres(
                pas_total,
                pas_par_heure,
                pas_pour(DUREE_FENETRE_HEURE, pas_de_temps),
                pas_pour(DUREE_FENETRE_FIN, pas_de_temps),
            )
        } else {
            Vec::new()
        };
        Self {
            pas_total,
            pas_par_releve: pas_pour(SECONDES_PAR_RELEVE, pas_de_temps),
            pas_par_heure,
            fenetres,
        }
    }
}

// ---------------------------------------------------------------------------
// Une réplique
// ---------------------------------------------------------------------------

/// Les compteurs du relevé précédent de `stats.csv`.
#[derive(Debug, Default)]
struct Releve {
    granules_mangees: u64,
    pas_vecus: u64,
}

impl Releve {
    /// La ligne de `stats.csv` de l'état présent du monde ; les colonnes
    /// « période » comptent depuis le relevé précédent.
    fn ligne(&mut self, monde: &Monde) -> String {
        let s = monde.statistiques();
        let e = monde.statistiques_evolution();
        let dt = f64::from(monde.config().pas_de_temps);
        let granules = s.granules_mangees - self.granules_mangees;
        let minutes = (e.pas_vecus - self.pas_vecus) as f64 * dt / 60.0;
        let par_minute = if minutes > 0.0 {
            granules as f64 / minutes
        } else {
            0.0
        };
        self.granules_mangees = s.granules_mangees;
        self.pas_vecus = e.pas_vecus;
        format!(
            "{:.2},{},{},{},{},{},{:.4},{},{:.4},{:.4},{:.4},{:.4},{},{:.4},{:.4},{},{},{},{},{},{}",
            s.temps_simule,
            s.pas,
            s.nombre_creatures,
            e.naissances,
            s.morts,
            e.reensemencements,
            e.generation_moyenne,
            e.generation_max,
            e.cables_actifs_moyens,
            e.neurones_caches_moyens,
            e.paires_yeux_moyennes,
            e.rayon_moyen,
            granules,
            minutes,
            par_minute,
            s.energie_granules,
            s.energie_creatures,
            s.reservoir,
            e.reensemencements_par_classe[0],
            e.reensemencements_par_classe[1],
            e.reensemencements_par_classe[2]
        ) + &colonnes_predation(monde)
            + &colonnes_bandes(monde)
            + &colonnes_fourres(monde)
            + &colonnes_croissance(monde)
    }
}

/// Les fenêtres de rejeu d'une réplique, écrites au fil des pas, une seule
/// à la fois.
struct Fenetres<'a> {
    dossier: &'a Path,
    plan: &'a [Fenetre],
    /// Rang, dans le plan, de la prochaine fenêtre à commencer.
    suivante: usize,
    /// Fenêtre en cours : son écriture et son dernier pas.
    en_cours: Option<(EcritureRejeu, u64)>,
    /// Fenêtres terminées.
    ecrites: usize,
}

impl<'a> Fenetres<'a> {
    fn nouvelles(dossier: &'a Path, plan: &'a [Fenetre]) -> Self {
        Self {
            dossier,
            plan,
            suivante: 0,
            en_cours: None,
            ecrites: 0,
        }
    }

    /// À appeler au départ, puis après chaque pas : écrit la fenêtre en
    /// cours et la termine à son dernier pas ; commence la suivante quand
    /// le monde arrive à son début (au même pas si elles se touchent).
    fn apres_pas(&mut self, monde: &mut Monde) -> Result<(), String> {
        let pas = monde.nombre_de_pas();
        let a_terminer = match &mut self.en_cours {
            Some((ecriture, fin)) => {
                ecriture.apres_pas(monde).map_err(|erreur| {
                    format!(
                        "erreur d'écriture du rejeu « {} » : {erreur}",
                        ecriture.chemin.display()
                    )
                })?;
                pas == *fin
            }
            None => false,
        };
        if a_terminer {
            self.terminer_en_cours(monde)?;
        }
        if self.en_cours.is_none()
            && let Some(fenetre) = self.plan.get(self.suivante)
            && fenetre.debut == pas
        {
            let chemin = self.dossier.join(&fenetre.nom);
            let ecriture = EcritureRejeu::ouvrir(
                monde,
                &OptionsRejeu {
                    chemin: &chemin,
                    pas_par_image: PAS_PAR_IMAGE_FENETRE,
                    debut: pas,
                },
            )?;
            self.en_cours = Some((ecriture, fenetre.fin));
            self.suivante += 1;
        }
        Ok(())
    }

    /// Termine la fenêtre en cours, s'il y en a une (à sa fin, ou à
    /// l'extinction : elle s'arrête alors plus tôt que prévu).
    fn terminer_en_cours(&mut self, monde: &mut Monde) -> Result<(), String> {
        if let Some((ecriture, _)) = self.en_cours.take() {
            ecriture.terminer(monde)?;
            self.ecrites += 1;
        }
        Ok(())
    }
}

/// Résumé d'une réplique, pour la console.
#[derive(Debug, Clone, PartialEq)]
struct ResumeReplique {
    graine: u64,
    /// Pas effectués : moins que prévu si la population s'est éteinte.
    pas: u64,
    eteinte: bool,
    population: usize,
    generation_max: u32,
    naissances: u64,
    reensemencements: u64,
    cables_actifs_moyens: f64,
    neurones_caches_moyens: f64,
    /// Fenêtres de rejeu écrites.
    fenetres: usize,
    /// Temps réel, en secondes.
    duree_reelle: f64,
}

/// Affiche une ligne de progression (une par heure simulée et par réplique).
fn afficher_progression(graine: u64, heures: u64, monde: &Monde, temps_reel: f64) {
    let e = monde.statistiques_evolution();
    // Avec la prédation : la population par classe.
    let classes = if monde.config().predation.actif {
        let mut n = [0usize; 3];
        for c in monde.creatures() {
            n[c.genome.classe().rang()] += 1;
        }
        format!(
            " ({} herbivores, {} omnivores, {} carnivores)",
            n[0], n[1], n[2]
        )
    } else {
        String::new()
    };
    println!(
        "réplique {graine} : {heures} h simulée{} — {} créatures{classes}, génération max {}, \
         {:.2} câbles actifs et {:.2} neurones cachés en moyenne ({temps_reel:.0} s de temps réel)",
        if heures > 1 { "s" } else { "" },
        monde.creatures().len(),
        e.generation_max,
        e.cables_actifs_moyens,
        e.neurones_caches_moyens
    );
}

/// Crée le monde d'une réplique : avec la population de départ donnée
/// (clones), ou avec les fondateurs au génome de départ si elle est vide.
fn creer_monde_d_evolution(
    config: ConfigMonde,
    chemin_config: &Path,
    population: &[(Genome, u32)],
) -> Result<(Monde, RapportDemarrage), String> {
    if population.is_empty() {
        return creer_monde_avec_rapport(config, chemin_config);
    }
    Monde::nouveau_avec_population(config, population.to_vec()).map_err(|erreur| {
        format!(
            "la population de départ n'est pas utilisable dans le monde « {} » :\n{erreur}",
            chemin_config.display()
        )
    })
}

/// Fait évoluer une réplique : le monde `config` avec la graine `graine`,
/// selon le calendrier, et écrit ses fichiers dans `dossier`.
///
/// La réplique s'arrête plus tôt si la population s'éteint : après un pas
/// complet (plancher compris), une population vide ne revient plus, car le
/// réservoir n'avait pas de quoi réensemencer et, sans créature, il ne fait
/// que se vider en granules.
fn faire_evoluer(
    config: &ConfigMonde,
    chemin_config: &Path,
    population: &[(Genome, u32)],
    graine: u64,
    calendrier: &Calendrier,
    dossier: &Path,
) -> Result<ResumeReplique, String> {
    let debut = Instant::now();
    std::fs::create_dir_all(dossier).map_err(|erreur| {
        format!(
            "impossible de créer le dossier « {} » : {erreur}",
            dossier.display()
        )
    })?;
    let mut config = config.clone();
    config.graine = graine;
    let (mut monde, _) = creer_monde_d_evolution(config, chemin_config, population)?;

    let chemin_stats = dossier.join(FICHIER_STATS);
    let erreur_stats = |erreur: io::Error| {
        format!(
            "erreur d'écriture de « {} » : {erreur}",
            chemin_stats.display()
        )
    };
    let mut stats = BufWriter::new(File::create(&chemin_stats).map_err(erreur_stats)?);
    let mut releve = Releve::default();
    writeln!(stats, "{ENTETE_STATS}").map_err(erreur_stats)?;
    writeln!(stats, "{}", releve.ligne(&monde)).map_err(erreur_stats)?;

    // Bilans des carnivores (étape 5c, diagnostic) : relevés pris à chaque
    // ligne de `stats.csv`, puis les vivants à la fin.
    let chemin_bilans = dossier.join(FICHIER_BILANS);
    let erreur_bilans = |erreur: io::Error| {
        format!(
            "erreur d'écriture de « {} » : {erreur}",
            chemin_bilans.display()
        )
    };
    let mut bilans = BufWriter::new(File::create(&chemin_bilans).map_err(erreur_bilans)?);
    writeln!(bilans, "{ENTETE_BILANS}").map_err(erreur_bilans)?;
    monde.activer_bilans_morts();
    let dt = f64::from(monde.config().pas_de_temps);

    let mut fenetres = Fenetres::nouvelles(dossier, &calendrier.fenetres);
    fenetres.apres_pas(&mut monde)?;

    let mut eteinte = false;
    while monde.nombre_de_pas() < calendrier.pas_total {
        monde.pas();
        let pas = monde.nombre_de_pas();
        eteinte = monde.creatures().is_empty();
        if eteinte {
            fenetres.terminer_en_cours(&mut monde)?;
        } else {
            fenetres.apres_pas(&mut monde)?;
        }
        if eteinte || pas == calendrier.pas_total || pas.is_multiple_of(calendrier.pas_par_releve) {
            writeln!(stats, "{}", releve.ligne(&monde)).map_err(erreur_stats)?;
            ecrire_bilans_carnivores(&mut bilans, &monde.prendre_bilans_morts(), dt)
                .map_err(erreur_bilans)?;
        }
        if pas.is_multiple_of(calendrier.pas_par_heure) {
            let heures = pas / calendrier.pas_par_heure;
            ecrire_json(
                &dossier.join(fichier_population_heure(heures)),
                &entrees_de_la_population(&monde),
            )?;
            afficher_progression(graine, heures, &monde, debut.elapsed().as_secs_f64());
        }
        if eteinte {
            break;
        }
    }
    fenetres.terminer_en_cours(&mut monde)?;
    stats.flush().map_err(erreur_stats)?;
    ecrire_bilans_carnivores(&mut bilans, &monde.prendre_bilans_morts(), dt)
        .map_err(erreur_bilans)?;
    ecrire_bilans_carnivores(&mut bilans, &monde.bilans_vivantes(), dt).map_err(erreur_bilans)?;
    bilans.flush().map_err(erreur_bilans)?;
    ecrire_json(&dossier.join(FICHIER_ARCHIVE), monde.archive())?;
    ecrire_json(
        &dossier.join(FICHIER_POPULATION),
        &entrees_de_la_population(&monde),
    )?;

    let e = monde.statistiques_evolution();
    Ok(ResumeReplique {
        graine,
        pas: monde.nombre_de_pas(),
        eteinte,
        population: monde.creatures().len(),
        generation_max: e.generation_max,
        naissances: e.naissances,
        reensemencements: e.reensemencements,
        cables_actifs_moyens: e.cables_actifs_moyens,
        neurones_caches_moyens: e.neurones_caches_moyens,
        fenetres: fenetres.ecrites,
        duree_reelle: debut.elapsed().as_secs_f64(),
    })
}

/// Dossier d'une réplique.
fn dossier_replique(sortie: &Path, graine: u64) -> PathBuf {
    sortie.join(format!("replique-{graine}"))
}

/// Le dossier existe-t-il, avec au moins un fichier ou un sous-dossier ?
fn dossier_utilise(dossier: &Path) -> bool {
    std::fs::read_dir(dossier).is_ok_and(|mut entrees| entrees.next().is_some())
}

/// Commande `evoluer`.
pub fn lancer_evolution(
    chemin_config: &Path,
    duree: f64,
    repliques: u64,
    sortie: &Path,
    avec_fenetres: bool,
    population_depart: &[(PathBuf, u32)],
) -> Result<bool, String> {
    let mut config = charger_config(chemin_config)?;
    if !config.evolution.actif {
        return Err(format!(
            "la configuration « {} » n'a pas l'évolution active (section [evolution], actif = true)",
            chemin_config.display()
        ));
    }
    let mut population = Vec::new();
    for (fichier, nombre) in population_depart {
        population.push((lire_genome(fichier)?, *nombre));
    }
    // Protocole amorcé : réensemencement des prédateurs pendant les
    // 8 premières heures seulement (sauf si la configuration en dit plus).
    if !population.is_empty() && config.evolution.plancher_predateurs_jusqu_a == 0.0 {
        config.evolution.plancher_predateurs_jusqu_a = PLANCHER_PREDATEURS_AMORCE;
    }
    // Configuration validée (et réservoir contrôlé) avant tout : le
    // réservoir ne dépend pas de la graine, un seul contrôle suffit.
    let mut premiere = config.clone();
    premiere.graine = 1;
    let (_, rapport) = creer_monde_d_evolution(premiere, chemin_config, &population)?;
    let dt = config.pas_de_temps;
    if !(duree.is_finite() && duree > 0.0) {
        return Err(format!(
            "--duree doit être un nombre de secondes positif (lu : {duree})"
        ));
    }
    if (duree / f64::from(dt)).round() < 1.0 {
        return Err(format!(
            "--duree ({duree} s) est plus courte qu'un pas de temps ({dt} s)"
        ));
    }
    // Les fichiers d'une évolution précédente ne doivent pas se mélanger
    // aux nouveaux (une ancienne fenêtre resterait à côté des nouvelles).
    for graine in 1..=repliques {
        let dossier = dossier_replique(sortie, graine);
        if dossier_utilise(&dossier) {
            return Err(format!(
                "le dossier « {} » existe déjà et n'est pas vide : choisissez un autre --sortie, ou supprimez-le",
                dossier.display()
            ));
        }
    }
    avertir_si_incomplet(&rapport);

    let calendrier = Calendrier::pour(duree, dt, avec_fenetres);
    let e = &config.evolution;
    println!(
        "Évolution : {repliques} réplique{} (graines 1 à {repliques}), {duree} s simulées chacune ({} pas), {} fils",
        if repliques > 1 { "s" } else { "" },
        calendrier.pas_total,
        rayon::current_num_threads()
    );
    println!(
        "Monde : {}, {} × {}, population initiale {}, plancher {}, maximum {}{}",
        chemin_config.display(),
        config.largeur,
        config.hauteur,
        if population.is_empty() {
            e.population_initiale.to_string()
        } else {
            population.iter().map(|(_, n)| n).sum::<u32>().to_string()
        },
        e.population_min,
        e.population_max,
        if config.predation.actif {
            ", prédation active"
        } else {
            ""
        }
    );
    for (fichier, nombre) in population_depart {
        println!(
            "Population de départ : {nombre} clones de {}",
            fichier.display()
        );
    }
    if e.plancher_predateurs_jusqu_a > 0.0 {
        println!(
            "Plancher : omnivores et carnivores réensemencés jusqu'à {} s simulées, herbivores seulement ensuite",
            e.plancher_predateurs_jusqu_a
        );
    }
    if avec_fenetres {
        println!(
            "Fenêtres de rejeu : {} par réplique ({DUREE_FENETRE_HEURE} s au début de chaque heure, \
             les {DUREE_FENETRE_FIN} dernières secondes), une image tous les {PAS_PAR_IMAGE_FENETRE} pas",
            calendrier.fenetres.len()
        );
    } else {
        println!("Fenêtres de rejeu : aucune (--fenetres non)");
    }
    println!("Sortie : {}", sortie.display());
    println!();

    let debut = Instant::now();
    let graines: Vec<u64> = (1..=repliques).collect();
    let resumes = graines
        .par_iter()
        .map(|&graine| {
            faire_evoluer(
                &config,
                chemin_config,
                &population,
                graine,
                &calendrier,
                &dossier_replique(sortie, graine),
            )
        })
        .collect::<Vec<_>>()
        .into_iter()
        .collect::<Result<Vec<_>, String>>()?;
    let duree_reelle = debut.elapsed().as_secs_f64();

    println!();
    println!("Résumé, dans l'ordre des graines :");
    println!(
        "{:>8} {:>18} {:>10} {:>14} {:>10} {:>16} {:>13} {:>15} {:>8} {:>14}",
        "réplique",
        "fin",
        "population",
        "génération max",
        "naissances",
        "réensemencements",
        "câbles actifs",
        "neurones cachés",
        "fenêtres",
        "temps réel (s)"
    );
    for r in &resumes {
        let fin = if r.eteinte {
            format!("éteinte à {:.0} s", r.pas as f64 * f64::from(dt))
        } else {
            "complète".to_string()
        };
        println!(
            "{:>8} {:>18} {:>10} {:>14} {:>10} {:>16} {:>13.2} {:>15.2} {:>8} {:>14.1}",
            r.graine,
            fin,
            r.population,
            r.generation_max,
            r.naissances,
            r.reensemencements,
            r.cables_actifs_moyens,
            r.neurones_caches_moyens,
            r.fenetres,
            r.duree_reelle
        );
    }
    println!();
    println!("Fichiers : {}", sortie.join("replique-<graine>").display());
    println!("Temps réel : {duree_reelle:.1} s");
    Ok(true)
}

// ---------------------------------------------------------------------------
// Commande `meilleur`
// ---------------------------------------------------------------------------

/// Un génome jugé par `meilleur`.
#[derive(Debug, Clone)]
struct GenomeJuge {
    /// D'où vient le génome : population ou archive, et quelle créature.
    provenance: String,
    genome: Genome,
    ligne: LigneComparaison,
}

/// Résultat du jugement des génomes d'une réplique.
#[derive(Debug, Clone)]
struct Jugement {
    /// Génomes distincts, dans l'ordre de lecture : population, puis archive.
    genomes: Vec<GenomeJuge>,
    /// Génomes lus en tout, doublons compris.
    lus: usize,
    /// Génomes distincts venus de la population.
    de_la_population: usize,
}

impl Jugement {
    /// Les génomes, du plus long au plus court en durée de vie moyenne ; en
    /// cas d'égalité, dans l'ordre de lecture.
    fn classement(&self) -> Vec<&GenomeJuge> {
        let mut classement: Vec<&GenomeJuge> = self.genomes.iter().collect();
        classement.sort_by(|a, b| {
            b.ligne
                .duree_de_vie_moyenne
                .total_cmp(&a.ligne.duree_de_vie_moyenne)
        });
        classement
    }
}

/// Lit la population et l'archive d'une réplique, écarte les génomes en
/// double, et juge les autres avec des clones (comme `comparer --genome`).
fn juger(
    dossier: &Path,
    config: &ConfigMonde,
    chemin_config: &Path,
    graines: u64,
    pas: u64,
) -> Result<Jugement, String> {
    let population = lire_entrees(&dossier.join(FICHIER_POPULATION))?;
    let archive = lire_entrees(&dossier.join(FICHIER_ARCHIVE))?;
    let mut distincts: Vec<(String, Genome)> = Vec::new();
    let mut de_la_population = 0;
    for (source, entrees) in [("population", &population), ("archive", &archive)] {
        for entree in entrees {
            if distincts.iter().all(|(_, genome)| *genome != entree.genome) {
                distincts.push((
                    format!("{source}, créature {}", entree.id),
                    entree.genome.clone(),
                ));
                if source == "population" {
                    de_la_population += 1;
                }
            }
        }
    }
    if distincts.is_empty() {
        return Err(format!(
            "aucun génome à juger dans « {} » (population et archive vides)",
            dossier.display()
        ));
    }
    let candidats: Vec<(String, Candidat)> = distincts
        .iter()
        .map(|(provenance, genome)| {
            (
                provenance.clone(),
                Candidat::Genome(Box::new(genome.clone())),
            )
        })
        .collect();
    let lignes = comparer_candidats(config, pas, graines, chemin_config, &candidats)?;
    Ok(Jugement {
        genomes: distincts
            .into_iter()
            .zip(lignes)
            .map(|((provenance, genome), ligne)| GenomeJuge {
                provenance,
                genome,
                ligne,
            })
            .collect(),
        lus: population.len() + archive.len(),
        de_la_population,
    })
}

/// Commande `meilleur`.
pub fn lancer_meilleur(
    dossier: &Path,
    chemin_config: &Path,
    graines: u64,
    pas: u64,
    sortie: &Path,
) -> Result<bool, String> {
    let config = charger_config(chemin_config)?;
    let debut = Instant::now();
    let jugement = juger(dossier, &config, chemin_config, graines, pas)?;
    let duree = debut.elapsed().as_secs_f64();
    let classement = jugement.classement();
    let meilleur = classement[0];
    if let Some(parent) = sortie.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|erreur| {
            format!(
                "impossible de créer le dossier « {} » : {erreur}",
                parent.display()
            )
        })?;
    }
    ecrire_json(sortie, &meilleur.genome)?;

    println!(
        "Génomes jugés : {} distincts ({} de la population, {} de l'archive ; {} doublons écartés)",
        jugement.genomes.len(),
        jugement.de_la_population,
        jugement.genomes.len() - jugement.de_la_population,
        jugement.lus - jugement.genomes.len()
    );
    println!(
        "Monde de jugement : {}, {} clones, graines 1 à {graines}, {pas} pas au plus ({:.0} s simulées)",
        chemin_config.display(),
        config.creatures.nombre,
        pas as f64 * f64::from(config.pas_de_temps)
    );
    println!();
    println!(
        "{:>4} {:<30} {:>22} {:>20} {:>12} {:>13} {:>15} {:>13}",
        "rang",
        "génome",
        "durée de vie moy. (s)",
        "granules / créature",
        "survivantes",
        "câbles actifs",
        "neurones cachés",
        "paires d'yeux"
    );
    for (rang, g) in classement.iter().take(5).enumerate() {
        println!(
            "{:>4} {:<30} {:>22.1} {:>20.2} {:>12} {:>13} {:>15} {:>13}",
            rang + 1,
            g.provenance,
            g.ligne.duree_de_vie_moyenne,
            g.ligne.granules_par_creature,
            format!("{} / {}", g.ligne.survivantes, g.ligne.nees),
            g.genome.nombre_cables_actifs(),
            g.genome.neurones_caches.len(),
            g.genome.paires_yeux.len()
        );
    }
    println!();
    println!(
        "Meilleur génome ({}) écrit : {}",
        meilleur.provenance,
        sortie.display()
    );
    println!("Temps réel : {duree:.1} s");
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::OnceLock;

    use crate::{VerdictRejeu, lire_rejeu, verifier_rejeu};
    use genofauna_core::mutation::muter;
    use genofauna_core::{ConfigCreatures, ConfigEvolution, rng};

    fn chemin_config(nom: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../config")
            .join(nom)
    }

    /// Dossier propre à un test (dans `target/`), vidé s'il existait.
    fn dossier_vide(nom: &str) -> PathBuf {
        let dossier = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/tests-atelier")
            .join(nom);
        if dossier.exists() {
            std::fs::remove_dir_all(&dossier).unwrap();
        }
        dossier
    }

    /// Durée des évolutions de test : 90 s simulées, soit 2700 pas.
    const DUREE_TEST: f64 = 90.0;
    const PAS_TEST: u64 = 2700;

    /// Une évolution de `rejeu-test.toml` (une réplique, 90 s simulées),
    /// faite une seule fois pour tous les tests qui la lisent ; renvoie le
    /// dossier de la réplique.
    /// Champs de la dernière ligne d'un fichier CSV.
    fn texte_derniere_ligne(chemin: &Path) -> Vec<String> {
        let texte = std::fs::read_to_string(chemin).unwrap();
        texte
            .lines()
            .last()
            .unwrap()
            .split(',')
            .map(str::to_owned)
            .collect()
    }

    fn replique_de_test() -> &'static Path {
        static DOSSIER: OnceLock<PathBuf> = OnceLock::new();
        DOSSIER.get_or_init(|| {
            let sortie = dossier_vide("evolution-1");
            let config = chemin_config("rejeu-test.toml");
            assert!(lancer_evolution(&config, DUREE_TEST, 1, &sortie, true, &[]).unwrap());
            sortie.join("replique-1")
        })
    }

    #[test]
    fn le_calendrier_place_une_fenetre_au_debut_de_chaque_heure_et_une_a_la_fin() {
        let dt = ConfigMonde::default().pas_de_temps;
        // 10 h simulées : fenêtres des heures 0 à 9, puis celle de fin. Le
        // pas de temps (0,0333333 s) est un peu plus court que 1/30 s :
        // 10 h font 1 080 001 pas.
        let c = Calendrier::pour(36_000.0, dt, true);
        assert_eq!(c.pas_total, 1_080_001);
        assert_eq!(c.pas_par_releve, 1800);
        assert_eq!(c.pas_par_heure, 108_000);
        assert_eq!(c.fenetres.len(), 11);
        for (heure, f) in c.fenetres[..10].iter().enumerate() {
            let debut = heure as u64 * 108_000;
            let attendue = Fenetre {
                nom: format!("fenetre-{heure}.gfrj"),
                debut,
                fin: debut + 3600,
            };
            assert_eq!(*f, attendue);
        }
        let fin = Fenetre {
            nom: "fenetre-fin.gfrj".to_string(),
            debut: 1_080_001 - 9000,
            fin: 1_080_001,
        };
        assert_eq!(c.fenetres[10], fin);

        // 10 min : la fenêtre de l'heure 0, puis les 5 dernières minutes.
        let noms_et_pas = |duree: f64| -> Vec<(String, u64, u64)> {
            Calendrier::pour(duree, dt, true)
                .fenetres
                .into_iter()
                .map(|f| (f.nom, f.debut, f.fin))
                .collect()
        };
        assert_eq!(
            noms_et_pas(600.0),
            [
                ("fenetre-0.gfrj".to_string(), 0, 3600),
                ("fenetre-fin.gfrj".to_string(), 9000, 18_000)
            ]
        );
        // 7 min : les deux fenêtres se touchent (pas 3600).
        assert_eq!(
            noms_et_pas(420.0),
            [
                ("fenetre-0.gfrj".to_string(), 0, 3600),
                ("fenetre-fin.gfrj".to_string(), 3600, 12_600)
            ]
        );
        // 5 min ou moins : une seule fenêtre, toute la simulation.
        assert_eq!(
            noms_et_pas(300.0),
            [("fenetre-fin.gfrj".to_string(), 0, 9000)]
        );
        assert_eq!(
            noms_et_pas(DUREE_TEST),
            [("fenetre-fin.gfrj".to_string(), 0, PAS_TEST)]
        );
        // Sans fenêtre.
        assert!(Calendrier::pour(600.0, dt, false).fenetres.is_empty());
    }

    #[test]
    fn evoluer_donne_les_memes_fichiers_avec_une_ou_trois_repliques() {
        let une = replique_de_test();
        let sortie = dossier_vide("evolution-3");
        let config = chemin_config("rejeu-test.toml");
        assert!(lancer_evolution(&config, DUREE_TEST, 3, &sortie, true, &[]).unwrap());
        let lire = |dossier: &Path, nom: &str| std::fs::read(dossier.join(nom)).unwrap();
        let fichiers = [
            FICHIER_STATS,
            FICHIER_ARCHIVE,
            FICHIER_POPULATION,
            "fenetre-fin.gfrj",
        ];
        for nom in fichiers {
            assert_eq!(
                lire(une, nom),
                lire(&sortie.join("replique-1"), nom),
                "{nom}"
            );
            for graine in 2..=3 {
                assert!(dossier_replique(&sortie, graine).join(nom).is_file());
            }
        }
        // Une autre graine, une autre histoire.
        assert_ne!(
            lire(&sortie.join("replique-1"), FICHIER_STATS),
            lire(&sortie.join("replique-2"), FICHIER_STATS)
        );
    }

    fn chemin_genome(nom: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../genomes")
            .join(nom)
    }

    /// Etape-5b §7 : `evoluer` avec la prédation (et une population de
    /// départ amorcée) donne les mêmes fichiers avec 1 ou 8 répliques.
    #[test]
    fn evoluer_avec_une_population_de_depart_donne_les_memes_fichiers_avec_une_ou_huit_repliques() {
        let config = chemin_config("rejeu-test.toml");
        let population = [
            (chemin_genome("proies-5a.json"), 6),
            (chemin_genome("predateur-amorce.json"), 2),
        ];
        let une = dossier_vide("amorce-1");
        let huit = dossier_vide("amorce-8");
        assert!(lancer_evolution(&config, DUREE_TEST, 1, &une, false, &population).unwrap());
        assert!(lancer_evolution(&config, DUREE_TEST, 8, &huit, false, &population).unwrap());
        let lire = |dossier: &Path, nom: &str| std::fs::read(dossier.join(nom)).unwrap();
        for nom in [
            FICHIER_STATS,
            FICHIER_ARCHIVE,
            FICHIER_POPULATION,
            FICHIER_BILANS,
        ] {
            assert_eq!(
                lire(&une.join("replique-1"), nom),
                lire(&huit.join("replique-1"), nom),
                "{nom}"
            );
        }
        // Bilans : colonnes complètes, fin connue, et une ligne « vivante »
        // par carnivore encore en vie à la fin.
        let bilans = std::fs::read_to_string(une.join("replique-1").join(FICHIER_BILANS)).unwrap();
        let mut lignes = bilans.lines();
        assert_eq!(lignes.next(), Some(ENTETE_BILANS));
        let colonnes = ENTETE_BILANS.split(',').count();
        let mut vivants = 0;
        for ligne in lignes {
            let champs: Vec<&str> = ligne.split(',').collect();
            assert_eq!(champs.len(), colonnes, "{ligne}");
            assert!(["faim", "tuee", "vivante"].contains(&champs[2]), "{ligne}");
            // Sans croissance (rejeu-test.toml), personne n'est juvénile.
            let n = champs.len();
            assert_eq!(champs[n - 5], "0", "{ligne}");
            // Tueur : noté pour une créature tuée seulement.
            if champs[2] == "tuee" {
                assert!(
                    Classe::TOUTES.iter().any(|c| c.nom() == champs[n - 4]),
                    "{ligne}"
                );
                assert!(["0", "1"].contains(&champs[n - 1]), "{ligne}");
            } else {
                assert_eq!(&champs[n - 4..], ["", "", "", ""], "{ligne}");
            }
            vivants += usize::from(champs[2] == "vivante");
        }
        let derniere = texte_derniere_ligne(&une.join("replique-1").join(FICHIER_STATS));
        let entete_stats: Vec<&str> = ENTETE_STATS.split(',').collect();
        let carnivores_fin: usize = derniere[entete_stats
            .iter()
            .position(|c| *c == "population_carnivores")
            .unwrap()]
        .parse()
        .unwrap();
        assert_eq!(
            vivants, carnivores_fin,
            "un relevé par carnivore vivant à la fin"
        );
        // Au départ : 6 herbivores et 2 carnivores, régime 0 ou 0,7.
        let texte = std::fs::read_to_string(une.join("replique-1").join(FICHIER_STATS)).unwrap();
        let entete: Vec<&str> = ENTETE_STATS.split(',').collect();
        let depart: Vec<&str> = texte.lines().nth(1).unwrap().split(',').collect();
        let colonne = |nom: &str| depart[entete.iter().position(|c| *c == nom).unwrap()];
        assert_eq!(colonne("population"), "8");
        assert_eq!(colonne("population_herbivores"), "6");
        assert_eq!(colonne("population_carnivores"), "2");
        assert_eq!(colonne("machoire_moyenne_carnivores"), "0.6000");
        assert_eq!(colonne("regime_0"), "6");
        assert_eq!(colonne("regime_7"), "2", "régime 0,7");
        // Un fichier absent est refusé avant de commencer.
        let absent = [(chemin_genome("absent.json"), 3)];
        let erreur = lancer_evolution(
            &config,
            DUREE_TEST,
            1,
            &dossier_vide("amorce-absent"),
            false,
            &absent,
        )
        .unwrap_err();
        assert!(erreur.contains("absent.json"), "{erreur}");
    }

    #[test]
    fn une_ligne_de_stats_range_chaque_creature_dans_une_classe_et_une_tranche_de_regime() {
        let config = charger_config(&chemin_config("rejeu-test.toml")).unwrap();
        let mut monde = Monde::nouveau(config).unwrap();
        let entete: Vec<&str> = ENTETE_STATS.split(',').collect();
        let mut releve = Releve::default();
        for _ in 0..4 {
            for _ in 0..600 {
                monde.pas();
            }
            let ligne = releve.ligne(&monde);
            let valeurs: Vec<&str> = ligne.split(',').collect();
            assert_eq!(valeurs.len(), entete.len());
            let entier = |nom: &str| -> u64 {
                valeurs[entete.iter().position(|c| *c == nom).unwrap()]
                    .parse()
                    .unwrap()
            };
            let population = entier("population");
            let classes: u64 = ["herbivores", "omnivores", "carnivores"]
                .iter()
                .map(|c| entier(&format!("population_{c}")))
                .sum();
            let tranches: u64 = (0..10).map(|t| entier(&format!("regime_{t}"))).sum();
            assert_eq!(classes, population);
            assert_eq!(tranches, population);
            // Étape 5c : chaque herbivore et chaque carnivore est dans une
            // bande, et chaque granule aussi.
            for classe in ["herbivores", "carnivores"] {
                let par_bande: u64 = ["nord", "milieu", "sud"]
                    .iter()
                    .map(|b| entier(&format!("{b}_population_{classe}")))
                    .sum();
                assert_eq!(par_bande, entier(&format!("population_{classe}")));
            }
            let granules: u64 = ["nord", "milieu", "sud"]
                .iter()
                .map(|b| entier(&format!("granules_{b}")))
                .sum();
            assert_eq!(granules, monde.granules().len() as u64);
            let p = monde.statistiques_predation();
            assert_eq!(entier("morsures"), p.morsures);
            assert_eq!(entier("morts_tuees"), p.morts_tuees);
            assert_eq!(entier("morts_famine"), p.morts_famine);
        }
    }

    #[test]
    fn une_bande_est_un_tiers_de_la_hauteur_avec_le_nord_en_haut() {
        assert_eq!(Bande::de(0.0, 90.0), Bande::Sud);
        assert_eq!(Bande::de(29.9, 90.0), Bande::Sud);
        assert_eq!(Bande::de(30.0, 90.0), Bande::Milieu);
        assert_eq!(Bande::de(59.9, 90.0), Bande::Milieu);
        assert_eq!(Bande::de(60.0, 90.0), Bande::Nord);
        assert_eq!(Bande::de(90.0, 90.0), Bande::Nord);
    }

    #[test]
    fn avec_un_gradient_la_bande_sud_a_plus_de_granules_que_le_nord() {
        let mut config = charger_config(&chemin_config("climat.toml")).unwrap();
        config.evolution.actif = false;
        let monde = Monde::nouveau(config).unwrap();
        let entete: Vec<&str> = ENTETE_STATS.split(',').collect();
        let ligne = Releve::default().ligne(&monde);
        let valeurs: Vec<&str> = ligne.split(',').collect();
        let entier = |nom: &str| -> u64 {
            valeurs[entete.iter().position(|c| *c == nom).unwrap()]
                .parse()
                .unwrap()
        };
        // 500 granules de départ, g = 0,8 : environ 255 au sud, 80 au nord.
        assert!(
            entier("granules_sud") > 2 * entier("granules_nord"),
            "{ligne}"
        );
    }

    #[test]
    fn avec_la_croissance_les_juveniles_sont_comptes() {
        let config = charger_config(&chemin_config("climat-croissance.toml")).unwrap();
        assert_eq!(config.croissance.fraction_naissance, 0.5);
        assert_eq!(config.croissance.duree, 30.0);
        // La configuration écrite dans l'en-tête des rejeux garde la
        // croissance.
        let texte = toml::to_string(&config).unwrap();
        let relue: genofauna_core::ConfigMonde = toml::from_str(&texte).unwrap();
        assert_eq!(relue, config);
        let proie = lire_genome(&chemin_genome("proies-5a.json")).unwrap();
        let predateur = lire_genome(&chemin_genome("predateur-amorce.json")).unwrap();
        let (mut monde, _) =
            Monde::nouveau_avec_population(config, vec![(proie, 95), (predateur, 5)]).unwrap();
        let entete: Vec<&str> = ENTETE_STATS.split(',').collect();
        let mut juveniles_vus = 0;
        for _ in 0..60 {
            for _ in 0..30 {
                monde.pas();
            }
            let ligne = Releve::default().ligne(&monde);
            let valeurs: Vec<&str> = ligne.split(',').collect();
            assert_eq!(valeurs.len(), entete.len());
            let entier = |nom: &str| -> u64 {
                valeurs[entete.iter().position(|c| *c == nom).unwrap()]
                    .parse()
                    .unwrap()
            };
            assert!(entier("juveniles_herbivores") <= entier("population_herbivores"));
            assert!(entier("juveniles_carnivores") <= entier("population_carnivores"));
            assert!(entier("tuees_juveniles") <= entier("morts_tuees"));
            juveniles_vus += entier("juveniles_herbivores") + entier("juveniles_carnivores");
        }
        assert!(juveniles_vus > 0, "des petits naissent juvéniles en 60 s");
    }

    #[test]
    fn avec_des_fourres_les_comptes_dedans_sont_coherents() {
        let config = charger_config(&chemin_config("climat-refuges.toml")).unwrap();
        assert_eq!(config.fourres.len(), 4);
        // La configuration écrite dans l'en-tête des rejeux garde les fourrés.
        let texte = toml::to_string(&config).unwrap();
        let relue: genofauna_core::ConfigMonde = toml::from_str(&texte).unwrap();
        assert_eq!(relue, config);
        let proie = lire_genome(&chemin_genome("proies-5a.json")).unwrap();
        let (mut monde, _) = Monde::nouveau_avec_population(config, vec![(proie, 300)]).unwrap();
        for _ in 0..300 {
            monde.pas();
        }
        let entete: Vec<&str> = ENTETE_STATS.split(',').collect();
        let ligne = Releve::default().ligne(&monde);
        let valeurs: Vec<&str> = ligne.split(',').collect();
        assert_eq!(valeurs.len(), entete.len());
        let entier = |nom: &str| -> u64 {
            valeurs[entete.iter().position(|c| *c == nom).unwrap()]
                .parse()
                .unwrap()
        };
        // Intérieurs : 4 × 10 × 10 = 4 % du monde, plus riches au sud.
        let granules = entier("granules_dans_fourres");
        let total = monde.granules().len() as u64;
        assert!(
            granules > 0 && granules < total / 10,
            "{granules} sur {total}"
        );
        let herbivores = entier("herbivores_dans_fourres");
        assert!(herbivores <= entier("population_herbivores"));
        assert_eq!(entier("carnivores_dans_fourres"), 0);
    }

    #[test]
    fn stats_csv_a_une_ligne_au_depart_toutes_les_minutes_et_a_la_fin() {
        let texte = std::fs::read_to_string(replique_de_test().join(FICHIER_STATS)).unwrap();
        let lignes: Vec<&str> = texte.lines().collect();
        assert_eq!(lignes[0], ENTETE_STATS);
        let pas: Vec<&str> = lignes[1..]
            .iter()
            .map(|l| l.split(',').nth(1).unwrap())
            .collect();
        assert_eq!(pas, ["0", "1800", "2700"]);
        for ligne in &lignes[1..] {
            assert_eq!(ligne.split(',').count(), ENTETE_STATS.split(',').count());
        }
    }

    #[test]
    fn une_ligne_de_stats_compte_les_repas_et_le_temps_vecu_de_la_periode() {
        let config = charger_config(&chemin_config("rejeu-test.toml")).unwrap();
        let dt = f64::from(config.pas_de_temps);
        let mut monde = Monde::nouveau(config).unwrap();
        let mut releve = Releve::default();
        let entete: Vec<&str> = ENTETE_STATS.split(',').collect();
        let colonne = |ligne: &str, nom: &str| -> String {
            let rang = entete.iter().position(|c| *c == nom).unwrap();
            ligne.split(',').nth(rang).unwrap().to_string()
        };

        let depart = releve.ligne(&monde);
        assert_eq!(colonne(&depart, "pas"), "0");
        assert_eq!(colonne(&depart, "population"), "8");
        assert_eq!(colonne(&depart, "granules_mangees_periode"), "0");
        assert_eq!(colonne(&depart, "granules_par_minute_de_vie"), "0.0000");

        for _ in 0..300 {
            monde.pas();
        }
        releve.ligne(&monde);
        let granules_avant = monde.statistiques().granules_mangees;
        let pas_vecus_avant = monde.statistiques_evolution().pas_vecus;
        for _ in 0..300 {
            monde.pas();
        }
        let ligne = releve.ligne(&monde);
        let s = monde.statistiques();
        let e = monde.statistiques_evolution();
        let granules = s.granules_mangees - granules_avant;
        let minutes = (e.pas_vecus - pas_vecus_avant) as f64 * dt / 60.0;
        assert!(granules > 0, "des granules mangées en 10 s");
        assert_eq!(colonne(&ligne, "pas"), "600");
        assert_eq!(colonne(&ligne, "temps_s"), "20.00");
        assert_eq!(
            colonne(&ligne, "population"),
            s.nombre_creatures.to_string()
        );
        assert_eq!(colonne(&ligne, "morts"), s.morts.to_string());
        assert_eq!(
            colonne(&ligne, "granules_mangees_periode"),
            granules.to_string()
        );
        assert_eq!(
            colonne(&ligne, "minutes_vecues_periode"),
            format!("{minutes:.4}")
        );
        assert_eq!(
            colonne(&ligne, "granules_par_minute_de_vie"),
            format!("{:.4}", granules as f64 / minutes)
        );
        assert_eq!(colonne(&ligne, "reservoir"), s.reservoir.to_string());
    }

    #[test]
    fn la_population_et_l_archive_finales_se_relisent_et_sont_celles_du_monde() {
        let dossier = replique_de_test();
        let population = lire_entrees(&dossier.join(FICHIER_POPULATION)).unwrap();
        let archive = lire_entrees(&dossier.join(FICHIER_ARCHIVE)).unwrap();
        // Le même monde, refait ici, a les mêmes génomes à la fin.
        let mut config = charger_config(&chemin_config("rejeu-test.toml")).unwrap();
        config.graine = 1;
        let mut monde = Monde::nouveau(config).unwrap();
        for _ in 0..PAS_TEST {
            monde.pas();
            if monde.creatures().is_empty() {
                break;
            }
        }
        assert_eq!(population, entrees_de_la_population(&monde));
        assert_eq!(archive, monde.archive());
        assert!(!archive.is_empty(), "des créatures sont mortes en 90 s");
    }

    #[test]
    fn la_fenetre_de_fin_est_un_rejeu_conforme() {
        let (rejeu, _) = lire_rejeu(&replique_de_test().join("fenetre-fin.gfrj")).unwrap();
        assert_eq!(rejeu.avertissement, None);
        assert_eq!(rejeu.entete.graine, 1);
        assert!(rejeu.entete.evolution);
        assert_eq!(rejeu.entete.pas_par_image, PAS_PAR_IMAGE_FENETRE);
        // 90 s, moins que 5 min : la fenêtre de fin couvre tout.
        assert_eq!(rejeu.entete.pas_debut, 0);
        assert_eq!(rejeu.fin.as_ref().unwrap().pas_final, PAS_TEST);
        assert!(matches!(
            verifier_rejeu(&rejeu).unwrap(),
            VerdictRejeu::Conforme { .. }
        ));
    }

    #[test]
    fn deux_fenetres_qui_se_touchent_sont_deux_rejeux_conformes() {
        let chemin = chemin_config("rejeu-test.toml");
        let config = charger_config(&chemin).unwrap();
        // Une première fenêtre en cours de simulation, de longueur non
        // multiple de 3 (dernière image supplémentaire), puis une seconde
        // qui commence au pas où la première finit.
        let calendrier = Calendrier {
            pas_total: 400,
            pas_par_releve: 100,
            pas_par_heure: 200,
            fenetres: vec![
                Fenetre {
                    nom: "a.gfrj".to_string(),
                    debut: 100,
                    fin: 251,
                },
                Fenetre {
                    nom: "b.gfrj".to_string(),
                    debut: 251,
                    fin: 400,
                },
            ],
        };
        let dossier = dossier_vide("fenetres-adjacentes");
        let resume = faire_evoluer(&config, &chemin, &[], 5, &calendrier, &dossier).unwrap();
        assert!(!resume.eteinte);
        assert_eq!(resume.pas, 400);
        assert_eq!(resume.fenetres, 2);
        for (nom, debut, fin, images) in [("a.gfrj", 100, 251, 52), ("b.gfrj", 251, 400, 51)] {
            let (rejeu, _) = lire_rejeu(&dossier.join(nom)).unwrap();
            assert_eq!(rejeu.entete.graine, 5);
            assert_eq!(rejeu.entete.pas_debut, debut, "{nom}");
            assert_eq!(rejeu.images.len(), images, "{nom}");
            assert_eq!(rejeu.images.last().unwrap().pas, fin, "{nom}");
            assert_eq!(rejeu.fin.as_ref().unwrap().pas_final, fin, "{nom}");
            assert!(
                matches!(
                    verifier_rejeu(&rejeu).unwrap(),
                    VerdictRejeu::Conforme { .. }
                ),
                "{nom}"
            );
        }
        let stats = std::fs::read_to_string(dossier.join(FICHIER_STATS)).unwrap();
        assert_eq!(stats.lines().count(), 1 + 5, "en-tête, pas 0, 100, … 400");
        // Une population par heure (ici, une « heure » de 200 pas) ; la
        // dernière heure finit avec la simulation.
        assert!(dossier.join(fichier_population_heure(1)).is_file());
        assert!(!dossier.join(fichier_population_heure(3)).exists());
        assert_eq!(
            std::fs::read(dossier.join(fichier_population_heure(2))).unwrap(),
            std::fs::read(dossier.join(FICHIER_POPULATION)).unwrap()
        );
    }

    #[test]
    fn meilleur_ecrit_le_genome_qui_vit_le_plus_longtemps() {
        let dossier = replique_de_test();
        // Les génomes de rejeu-test.toml (prédation active) peuvent câbler
        // les canaux « petite créature » et « danger » : on les juge dans le
        // monde de comparaison, prédation active.
        let sorties = dossier_vide("meilleur");
        std::fs::create_dir_all(&sorties).unwrap();
        let comparaison = sorties.join("comparaison-predation.toml");
        let texte = std::fs::read_to_string(chemin_config("comparaison.toml")).unwrap();
        std::fs::write(
            &comparaison,
            texte
                + "
[predation]
actif = true
",
        )
        .unwrap();
        let config = charger_config(&comparaison).unwrap();
        let jugement = juger(dossier, &config, &comparaison, 1, 200).unwrap();
        // Génomes distincts, lus dans la population puis l'archive.
        let population = lire_entrees(&dossier.join(FICHIER_POPULATION)).unwrap();
        let archive = lire_entrees(&dossier.join(FICHIER_ARCHIVE)).unwrap();
        assert_eq!(jugement.lus, population.len() + archive.len());
        for (rang, g) in jugement.genomes.iter().enumerate() {
            assert!(
                jugement.genomes[..rang]
                    .iter()
                    .all(|h| h.genome != g.genome)
            );
            assert_eq!(g.ligne.nees, 20, "20 clones, une graine");
        }
        for e in population.iter().chain(&archive) {
            assert!(jugement.genomes.iter().any(|g| g.genome == e.genome));
        }
        let classement = jugement.classement();
        assert!(classement.windows(2).all(|paire| {
            paire[0].ligne.duree_de_vie_moyenne >= paire[1].ligne.duree_de_vie_moyenne
        }));

        let sortie = sorties.join("meilleur.json");
        assert!(lancer_meilleur(dossier, &comparaison, 1, 200, &sortie).unwrap());
        assert_eq!(lire_genome(&sortie).unwrap(), classement[0].genome);
    }

    #[test]
    fn un_genome_fait_l_aller_retour_en_json() {
        // Un génome riche : neurones cachés, câbles inactifs, plusieurs
        // paires d'yeux.
        let mut genome = Genome::braitenberg(&ConfigCreatures::default());
        let evolution = ConfigEvolution {
            proba_inserer_neurone: 1.0,
            proba_desactiver_cable: 0.5,
            proba_ajouter_yeux: 0.5,
            ..Default::default()
        };
        let mut generateur = rng::creer(3);
        for _ in 0..50 {
            muter(
                &mut genome,
                &evolution,
                &genofauna_core::config::ConfigPredation::default(),
                &mut generateur,
            );
        }
        assert!(!genome.neurones_caches.is_empty());
        assert!(genome.cables.iter().any(|c| !c.actif));

        let dossier = dossier_vide("json");
        std::fs::create_dir_all(&dossier).unwrap();
        let chemin = dossier.join("genome.json");
        ecrire_json(&chemin, &genome).unwrap();
        assert_eq!(lire_genome(&chemin).unwrap(), genome);
    }

    #[test]
    fn un_genome_de_l_etape_5a_en_version_1_se_lit_sans_machoire_et_herbivore() {
        // Un génome écrit à l'étape 5a : version 1, sans mâchoire ni régime.
        let attendu = Genome::braitenberg(&ConfigCreatures::default());
        let mut valeur = serde_json::to_value(&attendu).unwrap();
        let objet = valeur.as_object_mut().unwrap();
        objet.remove("machoire");
        objet.remove("regime");
        objet.insert("version".to_string(), serde_json::json!(1));
        let lu = genome_depuis_json(&valeur.to_string(), Path::new("g.json")).unwrap();
        // Il est mis à la version courante, et sinon identique.
        assert_eq!(lu, attendu);
        assert_eq!(lu.machoire, None);
        assert_eq!(lu.regime, 0.0);
        assert_eq!(lu.classe(), genofauna_core::genome::Classe::Herbivore);
    }

    #[test]
    fn un_genome_d_une_autre_version_ou_invalide_est_refuse_avec_un_message_clair() {
        let chemin = Path::new("g.json");
        // Une autre version est refusée avant de lire le reste, même si les
        // champs ont changé.
        let erreur =
            genome_depuis_json(r#"{"version": 9, "forme": "inconnue"}"#, chemin).unwrap_err();
        assert!(erreur.contains("version 9"), "{erreur}");
        let braitenberg = Genome::braitenberg(&ConfigCreatures::default());
        let texte = serde_json::to_string(&braitenberg)
            .unwrap()
            .replace("\"version\":2", "\"version\":3");
        let erreur = genome_depuis_json(&texte, chemin).unwrap_err();
        assert!(erreur.contains("version 3"), "{erreur}");
        // Un génome hors bornes.
        let mut genome = braitenberg;
        genome.rayon = 10.0;
        let texte = serde_json::to_string(&genome).unwrap();
        let erreur = genome_depuis_json(&texte, chemin).unwrap_err();
        assert!(
            erreur.contains("invalide") && erreur.contains("rayon"),
            "{erreur}"
        );
        // Pas du JSON.
        let erreur = genome_depuis_json("pas du json", chemin).unwrap_err();
        assert!(erreur.contains("illisible"), "{erreur}");
    }

    #[test]
    fn evoluer_refuse_un_monde_sans_evolution_une_duree_invalide_ou_un_dossier_utilise() {
        let sortie = dossier_vide("evolution-refusee");
        let comparaison = chemin_config("comparaison.toml");
        let erreur = lancer_evolution(&comparaison, 60.0, 1, &sortie, false, &[]).unwrap_err();
        assert!(erreur.contains("évolution active"), "{erreur}");
        let test = chemin_config("rejeu-test.toml");
        for duree in [0.0, -5.0, f64::NAN, 0.001] {
            let erreur = lancer_evolution(&test, duree, 1, &sortie, false, &[]).unwrap_err();
            assert!(erreur.contains("--duree"), "{duree} : {erreur}");
        }
        assert!(!sortie.exists(), "rien n'est écrit");
        let utilise = replique_de_test().parent().unwrap();
        let erreur = lancer_evolution(&test, 60.0, 1, utilise, false, &[]).unwrap_err();
        assert!(erreur.contains("existe déjà"), "{erreur}");
    }

    /// Colonnes de `stats.csv`, lues en nombres.
    struct TableStats {
        entete: Vec<String>,
        lignes: Vec<Vec<f64>>,
    }

    impl TableStats {
        fn lire(chemin: &Path) -> Self {
            let texte = std::fs::read_to_string(chemin).unwrap();
            let mut lignes = texte.lines();
            let entete = lignes
                .next()
                .unwrap()
                .split(',')
                .map(String::from)
                .collect();
            let lignes = lignes
                .map(|l| l.split(',').map(|v| v.parse().unwrap()).collect())
                .collect();
            Self { entete, lignes }
        }

        fn colonne(&self, nom: &str) -> Vec<f64> {
            let rang = self.entete.iter().position(|c| c == nom).unwrap();
            self.lignes.iter().map(|l| l[rang]).collect()
        }
    }

    /// Granules mangées par minute de vie des génomes de la population à
    /// la fin de l'heure `heure`, jugés dans un monde fixe : des clones de
    /// chaque génome dans `comparaison.toml`, sans évolution (3 graines,
    /// 30 000 pas), toutes leurs créatures ensemble. Ni l'abondance de
    /// nourriture ni la taille de la population de la réplique n'entrent
    /// dans la mesure : seul le comportement compte.
    ///
    /// Renvoie aussi la durée de vie moyenne de ces clones, en secondes.
    fn efficacite_en_clones(dossier: &Path, heure: u64) -> (f64, f64) {
        let chemin = chemin_config("comparaison.toml");
        let config = charger_config(&chemin).unwrap();
        let entrees = lire_entrees(&dossier.join(fichier_population_heure(heure))).unwrap();
        let candidats: Vec<(String, Candidat)> = entrees
            .iter()
            .map(|e| {
                (
                    e.id.to_string(),
                    Candidat::Genome(Box::new(e.genome.clone())),
                )
            })
            .collect();
        let lignes = comparer_candidats(&config, 30_000, 3, &chemin, &candidats).unwrap();
        // Chaque ligne compte le même nombre de créatures (20 clones × 3
        // graines) : granules et durées de vie s'additionnent directement.
        let granules: f64 = lignes.iter().map(|l| l.granules_par_creature).sum();
        let secondes: f64 = lignes.iter().map(|l| l.duree_de_vie_moyenne).sum();
        (granules / (secondes / 60.0), secondes / lignes.len() as f64)
    }

    /// Etape-5a §8 : sanité de l'évolution. Sur 3 répliques de 2 h
    /// simulées de `evolution.toml`, le nombre moyen de câbles actifs est
    /// supérieur à 0 et, dans un monde fixe (`efficacite_en_clones`), la
    /// durée de vie des clones augmente entre la première et la dernière
    /// heure (moyennes des répliques). Décisions du porteur du projet
    /// (docs/DECISIONS.md, 2026-12-07 et 2026-12-08) : la spécification
    /// demandait que les granules mangées par minute de vie augmentent ;
    /// elles baissent, car les créatures deviennent plus petites et plus
    /// économes. Elles restent affichées.
    /// Long : `cargo test -p genofauna-lab --release -- --ignored sanite_de_l_evolution`.
    #[test]
    #[ignore]
    fn sanite_de_l_evolution() {
        let sortie = dossier_vide("evolution-sanite");
        let chemin = chemin_config("evolution.toml");
        assert!(lancer_evolution(&chemin, 7200.0, 3, &sortie, false, &[]).unwrap());
        let dt = charger_config(&chemin).unwrap().pas_de_temps;
        let (mut cables, mut premiere, mut derniere) = (0.0, 0.0, 0.0);
        let (mut vie_premiere, mut vie_derniere) = (0.0, 0.0);
        for graine in 1..=3 {
            let table = TableStats::lire(&dossier_replique(&sortie, graine).join(FICHIER_STATS));
            let pas = table.colonne("pas");
            assert_eq!(
                *pas.last().unwrap() as u64,
                pas_pour(7200.0, dt),
                "réplique {graine} éteinte"
            );
            cables += table.colonne("cables_actifs_moyens").last().unwrap() / 3.0;
            let dossier = dossier_replique(&sortie, graine);
            let (efficacite_1, vie_1) = efficacite_en_clones(&dossier, 1);
            let (efficacite_2, vie_2) = efficacite_en_clones(&dossier, 2);
            println!(
                "réplique {graine}, clones : {efficacite_1:.3} puis {efficacite_2:.3} granules par minute de vie, {vie_1:.0} puis {vie_2:.0} s de vie moyenne"
            );
            premiere += efficacite_1 / 3.0;
            derniere += efficacite_2 / 3.0;
            vie_premiere += vie_1 / 3.0;
            vie_derniere += vie_2 / 3.0;
        }
        println!(
            "câbles actifs à la fin : {cables:.2} ; clones : {vie_premiere:.0} puis {vie_derniere:.0} s de vie, {premiere:.3} puis {derniere:.3} granules par minute de vie"
        );
        assert!(cables > 0.0, "aucun câble actif");
        assert!(
            vie_derniere > vie_premiere,
            "durée de vie des clones : {vie_premiere:.0} s la première heure, {vie_derniere:.0} s la dernière"
        );
    }
}
