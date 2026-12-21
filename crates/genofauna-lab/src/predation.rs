//! Prédation dans l'atelier (étape 5b) : les commandes `fuite` et `tournoi`.
//!
//! - `fuite` mesure la capacité d'une proie à échapper à un prédateur
//!   **figé** : 20 clones de la proie et 3 clones du prédateur, sans
//!   reproduction ni mutation, sur plusieurs graines. Elle donne la durée de
//!   vie moyenne des proies et la part tuée par les prédateurs.
//! - `tournoi` prend, dans une réplique d'`evoluer`, la meilleure proie et le
//!   meilleur prédateur de plusieurs époques (par défaut, la fin des heures
//!   4, 8, 12, 16 et 20), puis fait affronter chaque proie à chaque
//!   prédateur avec `fuite` : une course aux armements se voit dans la
//!   matrice.
//!
//! Le monde de ces mesures est celui de la configuration donnée, avec
//! l'évolution inactive et la **prédation active** (sinon personne ne mord).

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Instant;

use genofauna_core::evenements::Evenement;
use genofauna_core::genome::Classe;
use genofauna_core::{ConfigMonde, Genome, Identifiant, Monde};
use rayon::prelude::*;

use crate::archipel::charger_config_archipel;
use crate::evolution::{ecrire_json, fichier_population_heure, lire_entrees, lire_genome};
use crate::{charger_config, pas_pour_duree};

/// Charge une configuration d'arène pour `fuite` ou `tournoi` : accepte aussi
/// bien un `ConfigMonde` autonome qu'un fichier d'archipel TOML (premier îlot).
fn charger_config_arene(chemin: &Path) -> Result<ConfigMonde, String> {
    if let Ok(archipel) = charger_config_archipel(chemin)
        && let Some(premier) = archipel.ilots.first()
    {
        return Ok(premier.config.clone());
    }
    charger_config(chemin)
}

/// Clones de la proie dans une fuite (Etape-5b §5.5).
pub const PROIES_PAR_FUITE: u32 = 20;
/// Clones du prédateur dans une fuite.
pub const PREDATEURS_PAR_FUITE: u32 = 3;

/// Résultat de fuites, toutes graines confondues.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ResultatFuite {
    /// Proies placées en tout (20 par graine).
    pub proies: u64,
    /// Somme des âges des proies, en pas : âge à la mort pour les mortes,
    /// âge à la fin pour les vivantes.
    pub somme_ages: u64,
    /// Proies tuées par un prédateur.
    pub tuees: u64,
    /// Proies mortes de faim.
    pub mortes_de_faim: u64,
    /// Durée d'un pas, en secondes.
    pub pas_de_temps: f64,
}

impl ResultatFuite {
    /// Durée de vie moyenne d'une proie, en secondes simulées.
    pub fn duree_de_vie_moyenne(&self) -> f64 {
        self.somme_ages as f64 * self.pas_de_temps / self.proies.max(1) as f64
    }

    /// Part des proies tuées par les prédateurs (de 0 à 1).
    pub fn part_tuee(&self) -> f64 {
        self.tuees as f64 / self.proies.max(1) as f64
    }

    /// Part des proies mortes de faim (de 0 à 1).
    pub fn part_famine(&self) -> f64 {
        self.mortes_de_faim as f64 / self.proies.max(1) as f64
    }

    /// Part des proies encore vivantes à la fin (de 0 à 1).
    pub fn part_vivante(&self) -> f64 {
        1.0 - self.part_tuee() - self.part_famine()
    }

    fn ajouter(&mut self, autre: &ResultatFuite) {
        self.proies += autre.proies;
        self.somme_ages += autre.somme_ages;
        self.tuees += autre.tuees;
        self.mortes_de_faim += autre.mortes_de_faim;
    }
}

/// La configuration d'une fuite : celle du fichier, sans évolution, avec la
/// prédation active (ses réglages sont ceux de la section `[predation]` du
/// fichier, ou les valeurs par défaut).
pub fn config_de_fuite(mut config: ConfigMonde) -> ConfigMonde {
    config.evolution.actif = false;
    config.predation.actif = true;
    config
}

/// Une fuite, avec la graine `graine` : `pas` pas au plus, ou jusqu'à ce
/// que toutes les proies soient mortes.
fn une_fuite(
    config: &ConfigMonde,
    chemin: &Path,
    proie: &Genome,
    predateur: &Genome,
    graine: u64,
    pas: u64,
) -> Result<ResultatFuite, String> {
    let mut config = config.clone();
    config.graine = graine;
    let pas_de_temps = f64::from(config.pas_de_temps);
    let (mut monde, rapport) = Monde::nouveau_avec_population(
        config,
        vec![
            (proie.clone(), PROIES_PAR_FUITE),
            (predateur.clone(), PREDATEURS_PAR_FUITE),
        ],
    )
    .map_err(|erreur| {
        format!(
            "impossible de préparer une fuite dans le monde « {} » :\n{erreur}",
            chemin.display()
        )
    })?;
    if rapport.creatures_creees < rapport.creatures_demandees {
        return Err(format!(
            "le réservoir du monde « {} » ne suffit pas pour {} proies et {} prédateurs (energie_totale_max)",
            chemin.display(),
            PROIES_PAR_FUITE,
            PREDATEURS_PAR_FUITE
        ));
    }
    // Les clones de la proie sont les 20 premières créatures (identifiants
    // dans l'ordre de la population), les prédateurs les 3 suivantes.
    let ids: Vec<Identifiant> = monde.creatures().iter().map(|c| c.id).collect();
    let (ids_proies, ids_predateurs) = ids.split_at(PROIES_PAR_FUITE as usize);
    let proies: BTreeSet<Identifiant> = ids_proies.iter().copied().collect();
    let predateurs: BTreeSet<Identifiant> = ids_predateurs.iter().copied().collect();

    // Le journal donne l'âge et la cause de chaque mort ; il n'influence
    // pas la simulation.
    monde.activer_journal();
    let mut resultat = ResultatFuite {
        proies: u64::from(PROIES_PAR_FUITE),
        pas_de_temps,
        ..ResultatFuite::default()
    };
    let mut vivantes = proies.len();
    for _ in 0..pas {
        monde.pas();
        for evenement in monde.prendre_evenements() {
            if let Evenement::Mort {
                id, age, tuee_par, ..
            } = evenement
                && proies.contains(&id)
            {
                vivantes -= 1;
                resultat.somme_ages += age;
                match tuee_par {
                    Some(mordeur) if predateurs.contains(&mordeur) => resultat.tuees += 1,
                    Some(_) => {} // tuée par une autre proie (si elle a une mâchoire)
                    None => resultat.mortes_de_faim += 1,
                }
            }
        }
        if vivantes == 0 {
            break;
        }
    }
    resultat.somme_ages += monde
        .creatures()
        .iter()
        .filter(|c| proies.contains(&c.id))
        .map(|c| c.age)
        .sum::<u64>();
    Ok(resultat)
}

/// Fait toutes les fuites demandées : chaque duel (proie, prédateur) sur
/// les graines 1 à `graines`. Les simulations, indépendantes, tournent en
/// parallèle ; les résultats sont rangés dans l'ordre des duels.
pub fn fuites(
    config: &ConfigMonde,
    chemin: &Path,
    duels: &[(&Genome, &Genome)],
    graines: u64,
    pas: u64,
) -> Result<Vec<ResultatFuite>, String> {
    let travaux: Vec<(usize, u64)> = (0..duels.len())
        .flat_map(|rang| (1..=graines).map(move |graine| (rang, graine)))
        .collect();
    let resultats: Vec<Result<ResultatFuite, String>> = travaux
        .par_iter()
        .map(|&(rang, graine)| une_fuite(config, chemin, duels[rang].0, duels[rang].1, graine, pas))
        .collect();
    let mut totaux = vec![
        ResultatFuite {
            pas_de_temps: f64::from(config.pas_de_temps),
            ..ResultatFuite::default()
        };
        duels.len()
    ];
    for (&(rang, _), resultat) in travaux.iter().zip(resultats) {
        totaux[rang].ajouter(&resultat?);
    }
    Ok(totaux)
}

/// Commande `fuite`.
pub fn lancer_fuite(
    chemin_config: &Path,
    fichier_proie: &Path,
    fichier_predateur: &Path,
    graines: u64,
    duree: f64,
) -> Result<bool, String> {
    let config = config_de_fuite(charger_config_arene(chemin_config)?);
    let pas = pas_pour_duree(duree, config.pas_de_temps)?;
    let proie = lire_genome(fichier_proie)?;
    let predateur = lire_genome(fichier_predateur)?;
    println!(
        "Fuite : {PROIES_PAR_FUITE} proies ({}) contre {PREDATEURS_PAR_FUITE} prédateurs figés ({}), sans reproduction",
        fichier_proie.display(),
        fichier_predateur.display()
    );
    println!(
        "Monde : {} (prédation active), graines 1 à {graines}, {pas} pas au plus ({:.0} s simulées), {} fils",
        chemin_config.display(),
        pas as f64 * f64::from(config.pas_de_temps),
        rayon::current_num_threads()
    );
    let debut = Instant::now();
    let r = fuites(
        &config,
        chemin_config,
        &[(&proie, &predateur)],
        graines,
        pas,
    )?[0];
    println!();
    println!(
        "Durée de vie moyenne des proies : {:.1} s",
        r.duree_de_vie_moyenne()
    );
    println!(
        "Proies tuées par les prédateurs : {:.1} % ({} sur {})",
        100.0 * r.part_tuee(),
        r.tuees,
        r.proies
    );
    println!(
        "Proies mortes de faim : {:.1} % ; vivantes à la fin : {:.1} %",
        100.0 * r.part_famine(),
        100.0 * r.part_vivante()
    );
    println!("Temps réel : {:.1} s", debut.elapsed().as_secs_f64());
    Ok(true)
}

// ---------------------------------------------------------------------------
// Commande `tournoi`
// ---------------------------------------------------------------------------

/// Les génomes distincts d'une classe dans une population, du plus
/// fréquent au moins fréquent (à égalité, dans l'ordre de la population) ;
/// au plus `nombre`.
fn genomes_frequents(entrees: &[Genome], classe: Classe, nombre: usize) -> Vec<Genome> {
    let mut distincts: Vec<(Genome, usize)> = Vec::new();
    for genome in entrees.iter().filter(|g| g.classe() == classe) {
        match distincts.iter_mut().find(|(g, _)| g == genome) {
            Some((_, copies)) => *copies += 1,
            None => distincts.push((genome.clone(), 1)),
        }
    }
    // Tri stable : l'ordre de la population départage les égalités.
    distincts.sort_by_key(|a| std::cmp::Reverse(a.1));
    distincts
        .into_iter()
        .take(nombre)
        .map(|(genome, _)| genome)
        .collect()
}

/// Rang du meilleur résultat selon `meilleur_que` (le premier à égalité).
fn rang_du_meilleur(
    resultats: &[ResultatFuite],
    meilleur_que: impl Fn(&ResultatFuite, &ResultatFuite) -> bool,
) -> Option<usize> {
    let mut meilleur: Option<usize> = None;
    for (rang, r) in resultats.iter().enumerate() {
        if meilleur.is_none_or(|m| meilleur_que(r, &resultats[m])) {
            meilleur = Some(rang);
        }
    }
    meilleur
}

/// Ce que le tournoi garde d'une époque.
struct Epoque {
    heure: u64,
    /// Meilleure proie (herbivore) : celle qui vit le plus longtemps face
    /// au prédateur de référence.
    proie: Option<Genome>,
    /// Meilleur prédateur (carnivore) : celui qui tue la plus grande part
    /// des proies de référence.
    predateur: Option<Genome>,
}

/// Options de la commande `tournoi`.
pub struct OptionsTournoi<'a> {
    pub dossier: &'a Path,
    pub chemin_config: &'a Path,
    pub heures: &'a [u64],
    pub graines: u64,
    pub duree: f64,
    pub candidats: usize,
    pub graines_selection: u64,
    pub proie_reference: &'a Path,
    pub predateur_reference: &'a Path,
}

/// Commande `tournoi`.
pub fn lancer_tournoi(o: &OptionsTournoi) -> Result<bool, String> {
    let config = config_de_fuite(charger_config_arene(o.chemin_config)?);
    let pas = pas_pour_duree(o.duree, config.pas_de_temps)?;
    let proie_ref = lire_genome(o.proie_reference)?;
    let predateur_ref = lire_genome(o.predateur_reference)?;
    let debut = Instant::now();

    // Époques : les populations des heures demandées qui existent.
    let mut populations: Vec<(u64, Vec<Genome>)> = Vec::new();
    for &heure in o.heures {
        let chemin = o.dossier.join(fichier_population_heure(heure));
        if chemin.exists() {
            let entrees = lire_entrees(&chemin)?;
            populations.push((heure, entrees.into_iter().map(|e| e.genome).collect()));
        } else {
            println!(
                "Heure {heure} : « {} » absent, époque ignorée",
                chemin.display()
            );
        }
    }
    if populations.is_empty() {
        return Err(format!(
            "aucune population à départager dans « {} » (fichiers population-<heure>.json)",
            o.dossier.display()
        ));
    }
    println!(
        "Tournoi : {} époque{} de « {} », monde {} (prédation active), {:.0} s par fuite",
        populations.len(),
        if populations.len() > 1 { "s" } else { "" },
        o.dossier.display(),
        o.chemin_config.display(),
        pas as f64 * f64::from(config.pas_de_temps)
    );
    println!(
        "Sélection : par époque, les {} génomes les plus fréquents de chaque classe, jugés sur {} graine{}",
        o.candidats,
        o.graines_selection,
        if o.graines_selection > 1 { "s" } else { "" }
    );

    // Sélection : toutes les fuites des candidats en une fois (parallèle).
    let mut candidats_proies = Vec::new();
    let mut candidats_predateurs = Vec::new();
    for (_, genomes) in &populations {
        candidats_proies.push(genomes_frequents(genomes, Classe::Herbivore, o.candidats));
        candidats_predateurs.push(genomes_frequents(genomes, Classe::Carnivore, o.candidats));
    }
    let mut duels: Vec<(&Genome, &Genome)> = Vec::new();
    for (proies, predateurs) in candidats_proies.iter().zip(&candidats_predateurs) {
        duels.extend(proies.iter().map(|p| (p, &predateur_ref)));
        duels.extend(predateurs.iter().map(|q| (&proie_ref, q)));
    }
    let resultats = fuites(&config, o.chemin_config, &duels, o.graines_selection, pas)?;
    let mut epoques = Vec::new();
    let mut reste = resultats.as_slice();
    for (rang, (heure, _)) in populations.iter().enumerate() {
        let (des_proies, suite) = reste.split_at(candidats_proies[rang].len());
        let (des_predateurs, suite) = suite.split_at(candidats_predateurs[rang].len());
        reste = suite;
        // La proie qui vit le plus longtemps ; le prédateur qui tue le plus
        // (à égalité, celui dont les proies vivent le moins longtemps).
        let proie = rang_du_meilleur(des_proies, |a, b| {
            a.duree_de_vie_moyenne() > b.duree_de_vie_moyenne()
        })
        .map(|i| candidats_proies[rang][i].clone());
        let predateur = rang_du_meilleur(des_predateurs, |a, b| {
            a.tuees > b.tuees || (a.tuees == b.tuees && a.somme_ages < b.somme_ages)
        })
        .map(|i| candidats_predateurs[rang][i].clone());
        epoques.push(Epoque {
            heure: *heure,
            proie,
            predateur,
        });
    }

    // Les génomes retenus, pour les revoir (visionneuse, `fuite`).
    let dossier_tournoi = o.dossier.join("tournoi");
    std::fs::create_dir_all(&dossier_tournoi).map_err(|erreur| {
        format!(
            "impossible de créer le dossier « {} » : {erreur}",
            dossier_tournoi.display()
        )
    })?;
    for e in &epoques {
        if let Some(proie) = &e.proie {
            ecrire_json(
                &dossier_tournoi.join(format!("proie-{}.json", e.heure)),
                proie,
            )?;
        }
        if let Some(predateur) = &e.predateur {
            ecrire_json(
                &dossier_tournoi.join(format!("predateur-{}.json", e.heure)),
                predateur,
            )?;
        }
    }

    // Matrice : la proie de référence et les proies des époques, contre le
    // prédateur de référence et les prédateurs des époques.
    let mut lignes: Vec<(String, &Genome)> = vec![("proie 5a".to_string(), &proie_ref)];
    let mut colonnes: Vec<(String, &Genome)> = vec![("amorce".to_string(), &predateur_ref)];
    for e in &epoques {
        if let Some(proie) = &e.proie {
            lignes.push((format!("proie {} h", e.heure), proie));
        }
        if let Some(predateur) = &e.predateur {
            colonnes.push((format!("préd. {} h", e.heure), predateur));
        }
    }
    let duels: Vec<(&Genome, &Genome)> = lignes
        .iter()
        .flat_map(|(_, p)| colonnes.iter().map(move |(_, q)| (*p, *q)))
        .collect();
    let matrice = fuites(&config, o.chemin_config, &duels, o.graines, pas)?;

    println!();
    for e in &epoques {
        println!(
            "Heure {:>2} : {} ; {}",
            e.heure,
            if e.proie.is_some() {
                "meilleure proie retenue"
            } else {
                "aucune proie (herbivore)"
            },
            if e.predateur.is_some() {
                "meilleur prédateur retenu"
            } else {
                "aucun prédateur (carnivore)"
            }
        );
    }
    println!();
    println!(
        "Part des proies tuées (en ligne les proies, en colonne les prédateurs ; graines 1 à {}) :",
        o.graines
    );
    print!("{:<12}", "");
    for (nom, _) in &colonnes {
        print!(" {nom:>12}");
    }
    println!();
    for (i, (nom, _)) in lignes.iter().enumerate() {
        print!("{nom:<12}");
        for j in 0..colonnes.len() {
            print!(
                " {:>10.0} %",
                100.0 * matrice[i * colonnes.len() + j].part_tuee()
            );
        }
        println!();
    }

    // Critère 2 de l'étape 5b : durée de vie face au prédateur de
    // référence, comparée à celle de la proie de l'étape 5a.
    println!();
    println!("Face au prédateur de référence (première colonne) :");
    let reference = matrice[0].duree_de_vie_moyenne();
    for (i, (nom, _)) in lignes.iter().enumerate() {
        let r = matrice[i * colonnes.len()];
        println!(
            "{nom:<12} durée de vie moyenne {:>7.1} s, soit {:>5.2} × la proie 5a",
            r.duree_de_vie_moyenne(),
            r.duree_de_vie_moyenne() / reference.max(f64::MIN_POSITIVE)
        );
    }
    println!();
    println!("Génomes retenus : {}", dossier_tournoi.display());
    println!("Temps réel : {:.1} s", debut.elapsed().as_secs_f64());
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use genofauna_core::EntreeArchive;
    use std::path::PathBuf;

    fn chemin(dossier: &str, nom: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(dossier)
            .join(nom)
    }

    fn config_dure() -> (ConfigMonde, PathBuf) {
        let chemin = chemin("config", "fuite.toml");
        (config_de_fuite(charger_config(&chemin).unwrap()), chemin)
    }

    fn proie() -> Genome {
        lire_genome(&chemin("genomes", "proies-5a.json")).unwrap()
    }

    fn predateur() -> Genome {
        lire_genome(&chemin("genomes", "predateur-amorce.json")).unwrap()
    }

    #[test]
    fn les_genomes_de_reference_sont_une_proie_et_un_predateur() {
        let proie = proie();
        assert_eq!(proie.classe(), Classe::Herbivore);
        assert_eq!(proie.machoire, None);
        assert_eq!(proie.regime, 0.0);
        let predateur = predateur();
        assert_eq!(predateur.classe(), Classe::Carnivore);
        // Rayon 1,5 (1,3 après le choix L, de nouveau 1,5 depuis le choix N
        // du 2026-12-08).
        assert_eq!(predateur.rayon, 1.5);
        assert_eq!(predateur.machoire.map(|m| m.taille), Some(0.6));
        assert_eq!(predateur.regime, 0.7);
        assert!(predateur.rayon > proie.rayon, "plus gros que la proie");
        // Assez gros pour mordre la proie au rapport de taille par défaut.
        let rapport = genofauna_core::config::ConfigPredation::default().rapport_taille_max;
        assert!(proie.rayon <= predateur.rayon * rapport, "peut la mordre");
        // Câblage croisé sur le canal petite créature (1).
        assert_eq!(predateur.nombre_cables_actifs(), 2);
        for cable in &predateur.cables {
            assert!(matches!(
                cable.source,
                genofauna_core::genome::RefNeurone::Entree { canal: 1, .. }
            ));
        }
    }

    #[test]
    fn une_fuite_compte_chaque_proie_une_fois_et_reste_deterministe() {
        let (config, chemin) = config_dure();
        let pas = pas_pour_duree(300.0, config.pas_de_temps).unwrap();
        let (proie, predateur) = (proie(), predateur());
        let mut sans_machoire = predateur.clone();
        sans_machoire.machoire = None;
        let duels = [(&proie, &predateur), (&proie, &sans_machoire)];
        let a = fuites(&config, &chemin, &duels, 2, pas).unwrap();
        let b = fuites(&config, &chemin, &duels, 2, pas).unwrap();
        assert_eq!(a, b, "même résultat d'une fois à l'autre");
        for r in &a {
            assert_eq!(r.proies, 2 * u64::from(PROIES_PAR_FUITE));
            assert!(r.tuees + r.mortes_de_faim <= r.proies);
            assert!(r.duree_de_vie_moyenne() <= 300.0 + 1e-6);
            assert!(r.duree_de_vie_moyenne() > 0.0);
        }
        // Sans mâchoire, personne n'est tué.
        assert_eq!(a[1].tuees, 0);
        // Une graine à la fois donne la même somme.
        let g1 = une_fuite(&config, &chemin, &proie, &predateur, 1, pas).unwrap();
        let g2 = une_fuite(&config, &chemin, &proie, &predateur, 2, pas).unwrap();
        assert_eq!(g1.tuees + g2.tuees, a[0].tuees);
        assert_eq!(g1.somme_ages + g2.somme_ages, a[0].somme_ages);
    }

    #[test]
    fn les_genomes_frequents_d_une_classe_viennent_dans_l_ordre_des_copies() {
        let (proie, predateur) = (proie(), predateur());
        let mut autre = proie.clone();
        autre.rayon = 1.2;
        let population = vec![
            proie.clone(),
            autre.clone(),
            predateur.clone(),
            autre.clone(),
            proie.clone(),
            autre.clone(),
        ];
        assert_eq!(
            genomes_frequents(&population, Classe::Herbivore, 5),
            [autre.clone(), proie.clone()]
        );
        assert_eq!(
            genomes_frequents(&population, Classe::Herbivore, 1),
            [autre]
        );
        assert_eq!(
            genomes_frequents(&population, Classe::Carnivore, 5),
            [predateur]
        );
        assert!(genomes_frequents(&population, Classe::Omnivore, 5).is_empty());
    }

    #[test]
    fn le_tournoi_ecrit_la_meilleure_proie_et_le_meilleur_predateur_de_chaque_epoque() {
        let dossier = chemin("target", "tests-atelier/tournoi");
        if dossier.exists() {
            std::fs::remove_dir_all(&dossier).unwrap();
        }
        std::fs::create_dir_all(&dossier).unwrap();
        let (proie, predateur) = (proie(), predateur());
        let entree = |id, genome: &Genome| EntreeArchive {
            id,
            descendants: 0,
            generation: 0,
            fondateur: id,
            genome: genome.clone(),
        };
        let population = vec![entree(1, &proie), entree(2, &predateur), entree(3, &proie)];
        ecrire_json(&dossier.join(fichier_population_heure(4)), &population).unwrap();
        let o = OptionsTournoi {
            dossier: &dossier,
            chemin_config: &chemin("config", "fuite.toml"),
            heures: &[4, 8],
            graines: 1,
            duree: 30.0,
            candidats: 3,
            graines_selection: 1,
            proie_reference: &chemin("genomes", "proies-5a.json"),
            predateur_reference: &chemin("genomes", "predateur-amorce.json"),
        };
        assert!(lancer_tournoi(&o).unwrap());
        // L'heure 8 est absente : ignorée. L'heure 4 : un seul génome par classe.
        assert_eq!(
            lire_genome(&dossier.join("tournoi/proie-4.json")).unwrap(),
            proie
        );
        assert_eq!(
            lire_genome(&dossier.join("tournoi/predateur-4.json")).unwrap(),
            predateur
        );
        assert!(!dossier.join("tournoi/proie-8.json").exists());
        // Sans aucune population : refusé.
        let o = OptionsTournoi { heures: &[12], ..o };
        assert!(
            lancer_tournoi(&o)
                .unwrap_err()
                .contains("aucune population")
        );
    }
}
