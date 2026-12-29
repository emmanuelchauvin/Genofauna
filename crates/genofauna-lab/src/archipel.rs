//! Continent `2 × 2` & migrations dans l'atelier (étape 6) :
//! - `genofauna-lab archipel` : fait tourner un archipel d'îlots (en parallèle
//!   via `rayon` entre deux synchronisations de frontières, ou en séquentiel),
//!   vérifie la conservation exacte de l'énergie globale, écrit les `stats.csv`
//!   et `population-final.json` de chaque îlot ainsi que `migrations.csv` ;
//! - `genofauna-lab exporter-creature` / `importer-creature` : import/export
//!   manuel de créatures au format autonome `CreatureExportee` (JSON v1).

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

use genofauna_core::archipel::{
    Archipel, ConfigArchipel, ConfigIlot, ConfigLienFrontiere, EvenementMigration, Ilot,
};
use genofauna_core::export::{CreatureExportee, VERSION_EXPORT};
use genofauna_core::genome::{Classe, EtatInterne, RefNeurone};
use genofauna_core::obstacles::Fourre;
use genofauna_core::{
    ConfigClimat, ConfigCognition, ConfigCulture, ConfigEcologie, ConfigFlore, ConfigMonde,
    ConfigNiche, ConfigReproduction, ConfigSocial, ConfigTerrain, ConfigVieInterieure, ConfigVol,
    Genome, Monde, StatsProtoLangage,
};
use rayon::prelude::*;
use serde::Deserialize;

use crate::charger_config;
use crate::evolution::{ecrire_json, entrees_de_la_population, lire_entrees, lire_genome};

pub(crate) const SECONDES_PAR_RELEVE: f64 = 60.0;
pub(crate) const SECONDES_PAR_BILAN: f64 = 3600.0;
pub(crate) const SECONDES_PAR_CHECKPOINT: f64 = 21_600.0; // 6 h simulées

pub(crate) const ENTETE_STATS_ILOT: &str = "temps_s,pas,population,herbivores,omnivores,carnivores,\
rayon_moyen,rayon_herbivores,rayon_carnivores,cables_actifs_moyens,generation_moyenne,\
migrations_sortantes,migrations_entrantes,natifs,migrants_presents,energie_ilot,reservoir,\
pct_faim,pct_peur,pct_fatigue,faim_moy,peur_moy,fatigue_moy,effort_moy,\
pct_recurrent,cables_rec_moy,tau_moy,\
nb_especes,entropie_especes,nb_niches,entropie_niches,lignees_persistantes,\
complexite_effective,diversite_morphologique,\
neurones_caches_actifs_moy,profondeur_cerveau_moy,facultes_actives_moy,\
morsures_periode,repas_fruits_periode,repas_toxiques_periode,\
morsures_embuscade_periode,morsures_meute_periode,apprentissages_sociaux_periode,\
plasticite_hebb_moy,derive_synaptique_moy,\
nb_nids,energie_nids,depots_caches,pct_porteurs,\
im_emission_bits,im_reception_bits,pct_signal_a,pct_signal_b,imitations_periode,\
bedau_activite_tot,bedau_activite_moy,bedau_nouvelle_activite";

pub(crate) const ENTETE_MIGRATIONS: &str =
    "temps_s,depuis_ilot,vers_ilot,classe,rayon,generation,code_ilot_origine";

#[derive(Debug, Deserialize)]
struct ConfigArchipelToml {
    #[serde(default = "pas_synchro_defaut")]
    pas_synchronisation: u32,
    #[serde(default = "cooldown_defaut")]
    cooldown_migration: f32,
    #[serde(default = "reequilibrage_defaut")]
    taux_reequilibrage_reservoir: f32,
    #[serde(default)]
    vie_interieure: Option<ConfigVieInterieure>,
    #[serde(default)]
    climat: Option<ConfigClimat>,
    #[serde(default)]
    flore: Option<ConfigFlore>,
    #[serde(default)]
    social: Option<ConfigSocial>,
    #[serde(default)]
    vol: Option<ConfigVol>,
    #[serde(default)]
    reproduction: Option<ConfigReproduction>,
    #[serde(default)]
    cognition: Option<ConfigCognition>,
    #[serde(default)]
    ecologie: Option<ConfigEcologie>,
    #[serde(default)]
    niche: Option<ConfigNiche>,
    #[serde(default)]
    culture: Option<ConfigCulture>,
    #[serde(default)]
    memoire_sociale: Option<genofauna_core::ConfigMemoireSociale>,
    #[serde(default)]
    outils: Option<genofauna_core::ConfigOutils>,
    #[serde(default)]
    memoire_rapide: Option<genofauna_core::ConfigMemoireRapide>,
    #[serde(default)]
    objets_physiques: Option<genofauna_core::ConfigObjetsPhysiques>,
    #[serde(default)]
    energie_max_creature: Option<f32>,
    #[serde(default)]
    duree_carcasse: Option<f32>,
    #[serde(default)]
    proba_symetriser_circuit: Option<f32>,
    #[serde(default)]
    proba_dupliquer_module: Option<f32>,
    #[serde(default)]
    config_base: Option<PathBuf>,
    ilots: Vec<ConfigIlotToml>,
}

fn pas_synchro_defaut() -> u32 {
    30
}

fn cooldown_defaut() -> f32 {
    30.0
}

fn reequilibrage_defaut() -> f32 {
    0.005
}

#[derive(Debug, Deserialize)]
struct ConfigIlotToml {
    nom: String,
    #[serde(default)]
    config: Option<PathBuf>,
    #[serde(default)]
    graine: Option<u64>,
    #[serde(default)]
    largeur: Option<f32>,
    #[serde(default)]
    hauteur: Option<f32>,
    #[serde(default)]
    taille_cellule_grille: Option<f32>,
    #[serde(default)]
    energie_totale_max: Option<f32>,
    #[serde(default)]
    debit_nourriture: Option<f32>,
    #[serde(default)]
    granules_initiales: Option<u32>,
    #[serde(default)]
    gradient_nord_sud: Option<f32>,
    #[serde(default)]
    periode_saison_nourriture: Option<f32>,
    #[serde(default)]
    cout_froid_nord: Option<f32>,
    #[serde(default)]
    population_initiale: Option<u32>,
    #[serde(default)]
    population_min: Option<u32>,
    #[serde(default)]
    population_max: Option<u32>,
    #[serde(default)]
    carnivores_min: Option<u32>,
    #[serde(default)]
    omnivores_min: Option<u32>,
    #[serde(default)]
    fourres: Option<Vec<Fourre>>,
    #[serde(default)]
    terrain: Option<ConfigTerrain>,
    #[serde(default)]
    flore: Option<ConfigFlore>,
    #[serde(default)]
    social: Option<ConfigSocial>,
    #[serde(default)]
    vol: Option<ConfigVol>,
    #[serde(default)]
    reproduction: Option<ConfigReproduction>,
    #[serde(default)]
    cognition: Option<ConfigCognition>,
    #[serde(default)]
    ecologie: Option<ConfigEcologie>,
    #[serde(default)]
    niche: Option<ConfigNiche>,
    #[serde(default)]
    culture: Option<ConfigCulture>,
    #[serde(default)]
    memoire_sociale: Option<genofauna_core::ConfigMemoireSociale>,
    #[serde(default)]
    outils: Option<genofauna_core::ConfigOutils>,
    #[serde(default)]
    memoire_rapide: Option<genofauna_core::ConfigMemoireRapide>,
    #[serde(default)]
    objets_physiques: Option<genofauna_core::ConfigObjetsPhysiques>,
    #[serde(default)]
    liens: Vec<ConfigLienFrontiere>,
}

fn resoudre_chemin_config(base_fichier: &Path, cible: &Path) -> PathBuf {
    if cible.is_absolute() || cible.exists() {
        return cible.to_path_buf();
    }
    if let Some(parent) = base_fichier.parent() {
        let relatif = parent.join(cible);
        if relatif.exists() {
            return relatif;
        }
        if let Some(grand_parent) = parent.parent() {
            let depuis_racine = grand_parent.join(cible);
            if depuis_racine.exists() {
                return depuis_racine;
            }
        }
    }
    cible.to_path_buf()
}

/// Charge un fichier TOML d'archipel et résout la configuration de chaque îlot.
pub(crate) fn charger_config_archipel(chemin: &Path) -> Result<ConfigArchipel, String> {
    let texte = std::fs::read_to_string(chemin).map_err(|erreur| {
        format!(
            "impossible de lire le fichier d'archipel « {} » : {erreur}",
            chemin.display()
        )
    })?;
    let brut: ConfigArchipelToml = toml::from_str(&texte).map_err(|erreur| {
        format!(
            "le fichier d'archipel « {} » est invalide :\n{erreur}",
            chemin.display()
        )
    })?;

    let base_commune = match &brut.config_base {
        Some(c) => charger_config(&resoudre_chemin_config(chemin, c))?,
        None => ConfigMonde::default(),
    };

    let mut ilots = Vec::with_capacity(brut.ilots.len());
    for entree in brut.ilots {
        let mut cfg = match &entree.config {
            Some(c) => charger_config(&resoudre_chemin_config(chemin, c))?,
            None => base_commune.clone(),
        };
        if let Some(v) = entree.graine {
            cfg.graine = v;
        }
        if let Some(v) = entree.largeur {
            cfg.largeur = v;
        }
        if let Some(v) = entree.hauteur {
            cfg.hauteur = v;
        }
        if let Some(v) = entree.taille_cellule_grille {
            cfg.taille_cellule_grille = v;
        }
        if let Some(v) = entree.energie_totale_max {
            cfg.energie_totale_max = v;
        }
        if let Some(v) = entree.debit_nourriture {
            cfg.debit_nourriture = v;
        }
        if let Some(v) = entree.granules_initiales {
            cfg.granules_initiales = v;
        }
        if let Some(v) = entree.gradient_nord_sud {
            cfg.gradient_nord_sud = v;
        }
        if let Some(v) = entree.periode_saison_nourriture {
            cfg.periode_saison_nourriture = v;
        }
        if let Some(v) = entree.cout_froid_nord {
            cfg.cout_froid_nord = v;
        }
        if let Some(v) = entree.population_initiale {
            cfg.evolution.population_initiale = v;
        }
        if let Some(v) = entree.population_min {
            cfg.evolution.population_min = v;
        }
        if let Some(v) = entree.population_max {
            cfg.evolution.population_max = v;
        }
        if let Some(v) = entree.carnivores_min {
            cfg.evolution.carnivores_min = v;
        }
        if let Some(v) = entree.omnivores_min {
            cfg.evolution.omnivores_min = v;
        }
        if let Some(v) = entree.fourres {
            cfg.fourres = v;
        }
        if let Some(v) = entree.terrain {
            cfg.terrain = v;
        }
        if let Some(ref vi) = brut.vie_interieure {
            cfg.vie_interieure = vi.clone();
        }
        if let Some(ref cl) = brut.climat {
            cfg.climat = cl.clone();
        }
        if let Some(ref fl) = brut.flore {
            cfg.flore = fl.clone();
        }
        if let Some(fl) = entree.flore {
            cfg.flore = fl;
        }
        if let Some(ref sc) = brut.social {
            cfg.social = sc.clone();
        }
        if let Some(sc) = entree.social {
            cfg.social = sc;
        }
        if let Some(ref vl) = brut.vol {
            cfg.vol = vl.clone();
        }
        if let Some(vl) = entree.vol {
            cfg.vol = vl;
        }
        if let Some(ref rp) = brut.reproduction {
            cfg.reproduction = rp.clone();
        }
        if let Some(rp) = entree.reproduction {
            cfg.reproduction = rp;
        }
        if let Some(ref cg) = brut.cognition {
            cfg.cognition = cg.clone();
        }
        if let Some(cg) = entree.cognition {
            cfg.cognition = cg;
        }
        if let Some(ref ec) = brut.ecologie {
            cfg.ecologie = ec.clone();
        }
        if let Some(ec) = entree.ecologie {
            cfg.ecologie = ec;
        }
        if let Some(ref ni) = brut.niche {
            cfg.niche = ni.clone();
        }
        if let Some(ni) = entree.niche {
            cfg.niche = ni;
        }
        if let Some(ref cu) = brut.culture {
            cfg.culture = cu.clone();
        }
        if let Some(cu) = entree.culture {
            cfg.culture = cu;
        }
        if let Some(ref ms) = brut.memoire_sociale {
            cfg.memoire_sociale = ms.clone();
        }
        if let Some(ms) = entree.memoire_sociale {
            cfg.memoire_sociale = ms;
        }
        if let Some(ref ou) = brut.outils {
            cfg.outils = ou.clone();
        }
        if let Some(ou) = entree.outils {
            cfg.outils = ou;
        }
        if let Some(ref mr) = brut.memoire_rapide {
            cfg.memoire_rapide = mr.clone();
        }
        if let Some(mr) = entree.memoire_rapide {
            cfg.memoire_rapide = mr;
        }
        if let Some(ref op) = brut.objets_physiques {
            cfg.objets_physiques = op.clone();
        }
        if let Some(op) = entree.objets_physiques {
            cfg.objets_physiques = op;
        }
        if let Some(v) = brut.energie_max_creature {
            cfg.creatures.energie_max = v;
        }
        if let Some(v) = brut.duree_carcasse {
            cfg.predation.duree_carcasse = v;
        }
        if let Some(v) = brut.proba_symetriser_circuit {
            cfg.evolution.proba_symetriser_circuit = v;
        }
        if let Some(v) = brut.proba_dupliquer_module {
            cfg.evolution.proba_dupliquer_module = v;
        }
        cfg.valider()
            .map_err(|e| format!("îlot « {} » invalide : {e}", entree.nom))?;
        ilots.push(ConfigIlot {
            nom: entree.nom,
            config: cfg,
            liens: entree.liens,
        });
    }

    Ok(ConfigArchipel {
        pas_synchronisation: brut.pas_synchronisation,
        cooldown_migration: brut.cooldown_migration,
        taux_reequilibrage_reservoir: brut.taux_reequilibrage_reservoir,
        ilots,
    })
}

/// Derniers compteurs cumulés relevés sur un îlot pour calculer les deltas
/// comportementaux sur chaque période de `stats.csv`.
#[derive(Debug, Clone, Default)]
pub(crate) struct SuiviCognitionIlot {
    pub(crate) morsures: u64,
    pub(crate) cognition: genofauna_core::StatistiquesCognition,
    pub(crate) proto_langage: StatsProtoLangage,
    pub(crate) bedau: genofauna_core::SuiviBedau,
}

pub(crate) fn ligne_stats_ilot(ilot: &Ilot, suivi: &mut SuiviCognitionIlot) -> String {
    let creatures = ilot.monde.creatures();
    let n = creatures.len() as u64;
    let mut nb_classe = [0u64; 3];
    let mut sum_rayon_total = 0.0f64;
    let mut sum_rayon_classe = [0.0f64; 3];
    let mut sum_cables = 0.0f64;
    let mut sum_gen = 0.0f64;
    let mut natifs = 0u64;
    let mut migrants_presents = 0u64;
    let mut nb_cable_etat = [0u64; 3];
    let mut sum_faim = 0.0f64;
    let mut sum_peur = 0.0f64;
    let mut sum_fatigue = 0.0f64;
    let mut sum_effort = 0.0f64;
    let mut nb_recurrent = 0u64;
    let mut sum_cables_rec = 0.0f64;
    let mut sum_tau = 0.0f64;
    let mut nb_tau = 0u64;

    for c in creatures {
        let k = c.genome.classe().rang();
        nb_classe[k] += 1;
        sum_rayon_total += f64::from(c.genome.rayon);
        sum_rayon_classe[k] += f64::from(c.genome.rayon);
        let mut a_etat = [false; 3];
        let mut a_rec = false;
        for cb in c.genome.cables.iter().filter(|cb| cb.actif) {
            sum_cables += 1.0;
            if let RefNeurone::Interne { etat } = cb.source
                && etat.rang() < a_etat.len()
            {
                a_etat[etat.rang()] = true;
            }
            if matches!(cb.source, RefNeurone::Cache { .. })
                && matches!(cb.cible, RefNeurone::Cache { .. })
            {
                a_rec = true;
                sum_cables_rec += 1.0;
            }
        }
        if a_rec {
            nb_recurrent += 1;
        }
        for nc in &c.genome.neurones_caches {
            if nc.tau > 0.0 {
                sum_tau += f64::from(nc.tau);
                nb_tau += 1;
            }
        }
        for (i, &present) in a_etat.iter().enumerate() {
            if present {
                nb_cable_etat[i] += 1;
            }
        }
        sum_gen += f64::from(c.generation);
        if c.ilot_origine == ilot.code {
            natifs += 1;
        } else {
            migrants_presents += 1;
        }
        sum_faim += f64::from(c.faim);
        sum_peur += f64::from(c.peur);
        sum_fatigue += f64::from(c.fatigue);
        if !c.commandes.is_empty() {
            sum_effort +=
                c.commandes.iter().map(|&v| f64::from(v)).sum::<f64>() / c.commandes.len() as f64;
        }
    }
    let moy = |s: f64, c: u64| if c > 0 { s / c as f64 } else { 0.0 };
    let pct = |c: u64| {
        if n > 0 {
            100.0 * c as f64 / n as f64
        } else {
            0.0
        }
    };
    let modes = ilot.monde.metriques_modes();
    let pred_now = ilot.monde.statistiques_predation().morsures;
    let cog_now = ilot.monde.statistiques_cognition();
    let d_morsures = pred_now.saturating_sub(suivi.morsures);
    let d_fruits = cog_now
        .repas_fruits_riches
        .saturating_sub(suivi.cognition.repas_fruits_riches);
    let d_toxiques = cog_now
        .repas_baies_toxiques
        .saturating_sub(suivi.cognition.repas_baies_toxiques);
    let d_embuscade = cog_now
        .morsures_embuscade
        .saturating_sub(suivi.cognition.morsures_embuscade);
    let d_meute = cog_now
        .morsures_meute
        .saturating_sub(suivi.cognition.morsures_meute);
    let d_social = cog_now
        .apprentissages_sociaux
        .saturating_sub(suivi.cognition.apprentissages_sociaux);
    suivi.morsures = pred_now;
    suivi.cognition = cog_now;

    let nb_nids = ilot.monde.nids().len();
    let energie_nids: f64 = ilot
        .monde
        .nids()
        .iter()
        .map(|nid| nid.energie_structure.en_unites())
        .sum();
    let depots_caches: u64 = ilot
        .monde
        .nids()
        .iter()
        .map(|nid| u64::from(nid.depots_caches))
        .sum();
    let proto_now = ilot.monde.stats_proto_langage();
    let im_emission = proto_now.im_emission_delta_bits(&suivi.proto_langage);
    let im_reception = proto_now.im_reception_delta_bits(&suivi.proto_langage);
    let d_imitations = proto_now
        .imitations_cumulees
        .saturating_sub(suivi.proto_langage.imitations_cumulees);
    suivi.proto_langage = proto_now.clone();
    let bedau = suivi.bedau.enregistrer(creatures);
    format!(
        "{:.2},{},{},{},{},{},{:.4},{:.4},{:.4},{:.2},{:.2},{},{},{},{},{:.3},{:.3},{:.1},{:.1},{:.1},{:.3},{:.3},{:.3},{:.3},{:.1},{:.2},{:.3},{},{:.3},{},{:.3},{},{:.2},{},{:.2},{:.2},{:.2},{},{},{},{},{},{},{:.3},{:.4},{},{:.1},{},{:.1},{:.4},{:.4},{:.1},{:.1},{},{},{:.2},{}",
        ilot.monde.temps_simule(),
        ilot.monde.nombre_de_pas(),
        n,
        nb_classe[Classe::Herbivore.rang()],
        nb_classe[Classe::Omnivore.rang()],
        nb_classe[Classe::Carnivore.rang()],
        moy(sum_rayon_total, n),
        moy(
            sum_rayon_classe[Classe::Herbivore.rang()],
            nb_classe[Classe::Herbivore.rang()]
        ),
        moy(
            sum_rayon_classe[Classe::Carnivore.rang()],
            nb_classe[Classe::Carnivore.rang()]
        ),
        moy(sum_cables, n),
        moy(sum_gen, n),
        ilot.migrations_sortantes,
        ilot.migrations_entrantes,
        natifs,
        migrants_presents,
        ilot.monde.energie_totale_exacte().en_unites(),
        ilot.monde.reservoir().en_unites(),
        pct(nb_cable_etat[EtatInterne::Faim.rang()]),
        pct(nb_cable_etat[EtatInterne::Peur.rang()]),
        pct(nb_cable_etat[EtatInterne::Fatigue.rang()]),
        moy(sum_faim, n),
        moy(sum_peur, n),
        moy(sum_fatigue, n),
        moy(sum_effort, n),
        pct(nb_recurrent),
        moy(sum_cables_rec, n),
        moy(sum_tau, nb_tau),
        modes.nb_especes,
        modes.entropie_especes,
        modes.nb_niches,
        modes.entropie_niches,
        modes.lignees_persistantes,
        modes.complexite_effective,
        modes.diversite_morphologique,
        modes.neurones_caches_actifs_moy,
        modes.profondeur_cerveau_moy,
        modes.facultes_actives_moy,
        d_morsures,
        d_fruits,
        d_toxiques,
        d_embuscade,
        d_meute,
        d_social,
        modes.plasticite_hebb_moy,
        modes.derive_synaptique_moy,
        nb_nids,
        energie_nids,
        depots_caches,
        modes.pct_porteurs,
        im_emission,
        im_reception,
        modes.pct_signal_a,
        modes.pct_signal_b,
        d_imitations,
        bedau.activite_totale,
        bedau.activite_moyenne,
        bedau.nouvelle_activite,
    )
}

pub(crate) fn ecrire_migration(
    sortie: &mut impl Write,
    ev: &EvenementMigration,
) -> std::io::Result<()> {
    writeln!(
        sortie,
        "{:.2},{},{},{},{:.4},{},{}",
        ev.temps_s,
        ev.depuis_ilot,
        ev.vers_ilot,
        ev.classe.nom(),
        ev.rayon,
        ev.generation,
        ev.code_ilot_origine,
    )
}

pub(crate) fn afficher_resume_archipel(archipel: &Archipel, total_migrations: u64) {
    let t_s = archipel
        .ilots
        .first()
        .map_or(0.0, |i| i.monde.temps_simule());
    println!(
        "--- t = {:.0} s ({:.2} h) | migrations cumulées : {} | énergie globale : {:.1} / {:.1} ---",
        t_s,
        t_s / 3600.0,
        total_migrations,
        archipel.energie_totale_exacte().en_unites(),
        archipel.budget_energie_exact().en_unites(),
    );
    for (rang, ilot) in archipel.ilots.iter().enumerate() {
        let mut herb = 0u64;
        let mut carn = 0u64;
        let mut r_herb = 0.0f64;
        let mut r_carn = 0.0f64;
        let mut migrants = 0u64;
        for c in ilot.monde.creatures() {
            match c.genome.classe() {
                Classe::Herbivore => {
                    herb += 1;
                    r_herb += f64::from(c.genome.rayon);
                }
                Classe::Carnivore => {
                    carn += 1;
                    r_carn += f64::from(c.genome.rayon);
                }
                Classe::Omnivore => {}
            }
            if c.ilot_origine != ilot.code {
                migrants += 1;
            }
        }
        let rh = if herb > 0 { r_herb / herb as f64 } else { 0.0 };
        let rc = if carn > 0 { r_carn / carn as f64 } else { 0.0 };
        println!(
            "  {:10} | pop {:4} (H:{:4} r={:.2}, C:{:3} r={:.2}) | mig +{:4}/-{:<4} (ext:{:3}, file:{:2})",
            ilot.nom,
            ilot.monde.creatures().len(),
            herb,
            rh,
            carn,
            rc,
            ilot.migrations_entrantes,
            ilot.migrations_sortantes,
            migrants,
            archipel.files[rang].len(),
        );
    }
}

pub(crate) fn ecrire_json_atomique<T: serde::Serialize + ?Sized>(
    chemin: &Path,
    valeur: &T,
) -> Result<(), String> {
    let mut tmp = chemin.as_os_str().to_os_string();
    tmp.push(".tmp");
    let chemin_tmp = PathBuf::from(tmp);
    ecrire_json(&chemin_tmp, valeur)?;
    std::fs::rename(&chemin_tmp, chemin).map_err(|e| {
        format!(
            "impossible de remplacer '{}' par le checkpoint : {e}",
            chemin.display()
        )
    })
}

pub(crate) fn sauvegarder_checkpoint_archipel(
    archipel: &Archipel,
    sortie: &Path,
    heure_epoque: Option<u64>,
) -> Result<(), String> {
    for ilot in &archipel.ilots {
        let dir = sortie.join(&ilot.nom);
        let pop = entrees_de_la_population(&ilot.monde);
        ecrire_json_atomique(&dir.join("population-checkpoint.json"), &pop)?;
        ecrire_json_atomique(&dir.join("archive-checkpoint.json"), ilot.monde.archive())?;
        if let Some(h) = heure_epoque
            && h > 0
        {
            ecrire_json_atomique(&dir.join(format!("population-{h}.json")), &pop)?;
        }
    }
    Ok(())
}

/// Exécute la commande `genofauna-lab archipel`.
pub(crate) fn commande_archipel(
    chemin_config: &Path,
    duree_s: f64,
    sortie: &Path,
    population_depart: &[(PathBuf, u32)],
    sequentiel: bool,
) -> Result<(), String> {
    if !duree_s.is_finite() || duree_s <= 0.0 {
        return Err("la durée doit être strictement positive".to_string());
    }
    let mut config = charger_config_archipel(chemin_config)?;
    let nb_ilots = config.ilots.len();

    let populations: Option<Vec<Vec<(Genome, u32)>>> = if population_depart.is_empty() {
        None
    } else {
        for ilot in &mut config.ilots {
            if ilot.config.evolution.plancher_predateurs_jusqu_a == 0.0 {
                ilot.config.evolution.plancher_predateurs_jusqu_a = 28_800.0;
            }
        }
        let mut base = Vec::with_capacity(population_depart.len());
        for (fichier, nombre) in population_depart {
            base.push((lire_genome(fichier)?, *nombre));
        }
        Some(vec![base; nb_ilots])
    };

    let mut archipel = Archipel::nouveau(config, populations)?;
    let budget = archipel.budget_energie_exact();
    let dt = f64::from(archipel.ilots[0].monde.config().pas_de_temps);
    let pas_synchro = u64::from(archipel.pas_synchronisation);
    let total_pas = (duree_s / dt).round() as u64;
    let total_tranches = total_pas.div_ceil(pas_synchro).max(1);

    // Préparer les dossiers et les fichiers CSV.
    std::fs::create_dir_all(sortie).map_err(|e| {
        format!(
            "impossible de créer le dossier « {} » : {e}",
            sortie.display()
        )
    })?;
    let mut csv_ilots = Vec::with_capacity(nb_ilots);
    let mut suivis_cognition = vec![SuiviCognitionIlot::default(); nb_ilots];
    for (ilot, suivi) in archipel.ilots.iter().zip(&mut suivis_cognition) {
        let dir = sortie.join(&ilot.nom);
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("impossible de créer « {} » : {e}", dir.display()))?;
        let chemin_csv = dir.join("stats.csv");
        let mut w = BufWriter::new(
            File::create(&chemin_csv)
                .map_err(|e| format!("impossible de créer « {} » : {e}", chemin_csv.display()))?,
        );
        writeln!(w, "{ENTETE_STATS_ILOT}")
            .and_then(|()| writeln!(w, "{}", ligne_stats_ilot(ilot, suivi)))
            .map_err(|e| format!("erreur d'écriture dans « {} » : {e}", chemin_csv.display()))?;
        csv_ilots.push(w);
    }

    let chemin_mig = sortie.join("migrations.csv");
    let mut csv_mig = BufWriter::new(
        File::create(&chemin_mig)
            .map_err(|e| format!("impossible de créer « {} » : {e}", chemin_mig.display()))?,
    );
    writeln!(csv_mig, "{ENTETE_MIGRATIONS}")
        .map_err(|e| format!("erreur d'écriture dans « {} » : {e}", chemin_mig.display()))?;

    if !sequentiel && std::env::var_os("RAYON_NUM_THREADS").is_none() {
        let logiques = std::thread::available_parallelism().map_or(nb_ilots * 2, |n| n.get());
        // Deux threads par îlot (plafonné à 12) : exploite les P-cores sans
        // saturer les E/LPE-cores des CPU hybrides. Surchargeable via RAYON_NUM_THREADS.
        let cible = (nb_ilots * 2).min(logiques).clamp(1, 12);
        let _ = rayon::ThreadPoolBuilder::new()
            .num_threads(cible)
            .build_global();
    }

    println!(
        "Archipel : {} îlots, durée = {:.0} s ({} tranches de {} pas), mode = {}",
        nb_ilots,
        duree_s,
        total_tranches,
        pas_synchro,
        if sequentiel {
            "séquentiel"
        } else {
            "parallèle (rayon)"
        }
    );
    afficher_resume_archipel(&archipel, 0);

    let chrono = Instant::now();
    let periode_checkpoint = std::env::var("GENOFAUNA_CHECKPOINT_S")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v >= 60.0)
        .unwrap_or(SECONDES_PAR_CHECKPOINT);
    let mut prochain_releve = SECONDES_PAR_RELEVE;
    let mut prochain_bilan = SECONDES_PAR_BILAN;
    let mut prochain_checkpoint = periode_checkpoint;
    let mut total_migrations = 0u64;

    for tranche in 1..=total_tranches {
        let evenements = if sequentiel {
            archipel.avancer_tranche()
        } else {
            let n = archipel.pas_synchronisation;
            archipel.avancer_tranche_avec(|ilots| {
                ilots.par_iter_mut().for_each(|ilot| {
                    for _ in 0..n {
                        ilot.monde.pas();
                    }
                });
            })
        };

        for ev in &evenements {
            ecrire_migration(&mut csv_mig, ev)
                .map_err(|e| format!("erreur d'écriture migrations : {e}"))?;
        }
        total_migrations += evenements.len() as u64;

        let t_s = archipel.ilots[0].monde.temps_simule();
        if t_s + 1e-6 >= prochain_releve || tranche == total_tranches {
            for ((ilot, w), suivi) in archipel
                .ilots
                .iter()
                .zip(&mut csv_ilots)
                .zip(&mut suivis_cognition)
            {
                writeln!(w, "{}", ligne_stats_ilot(ilot, suivi))
                    .map_err(|e| format!("erreur d'écriture stats îlot '{}' : {e}", ilot.nom))?;
            }
            while prochain_releve <= t_s + 1e-6 {
                prochain_releve += SECONDES_PAR_RELEVE;
            }
        }
        if t_s + 1e-6 >= prochain_bilan {
            afficher_resume_archipel(&archipel, total_migrations);
            for w in &mut csv_ilots {
                let _ = w.flush();
            }
            let _ = csv_mig.flush();
            while prochain_bilan <= t_s + 1e-6 {
                prochain_bilan += SECONDES_PAR_BILAN;
            }
        }
        if t_s + 1e-6 >= prochain_checkpoint && tranche < total_tranches {
            let heure = (t_s / 3600.0).round() as u64;
            sauvegarder_checkpoint_archipel(&archipel, sortie, Some(heure))?;
            for w in &mut csv_ilots {
                let _ = w.flush();
            }
            let _ = csv_mig.flush();
            println!(
                "  [checkpoint] population-checkpoint.json + population-{heure}.json sauvegardés à t = {:.1} h simulées",
                t_s / 3600.0
            );
            while prochain_checkpoint <= t_s + 1e-6 {
                prochain_checkpoint += periode_checkpoint;
            }
        }
    }

    for w in &mut csv_ilots {
        w.flush()
            .map_err(|e| format!("erreur de fermeture CSV : {e}"))?;
    }
    csv_mig
        .flush()
        .map_err(|e| format!("erreur de fermeture migrations.csv : {e}"))?;

    // Sauvegarder la population finale et l'archive de chaque îlot.
    for ilot in &archipel.ilots {
        let dir = sortie.join(&ilot.nom);
        ecrire_json(
            &dir.join("population-final.json"),
            &entrees_de_la_population(&ilot.monde),
        )?;
        ecrire_json(&dir.join("archive-final.json"), ilot.monde.archive())?;
    }

    let energie_finale = archipel.energie_totale_exacte();
    if energie_finale != budget {
        return Err(format!(
            "rupture de conservation de l'énergie globale : {} != {}",
            energie_finale, budget
        ));
    }

    afficher_resume_archipel(&archipel, total_migrations);
    println!(
        "Terminé en {:.2} s (empreinte archipel : {:016x}, énergie globale exacte : OK)",
        chrono.elapsed().as_secs_f64(),
        archipel.empreinte(),
    );
    Ok(())
}

/// Exporte manuellement une créature depuis un fichier `population-final.json`
/// (ou `archive-final.json`) vers un fichier JSON autonome `CreatureExportee`.
pub(crate) fn commande_exporter_creature(
    population: &Path,
    sortie: &Path,
    id: Option<u64>,
    ilot: &str,
) -> Result<(), String> {
    let entrees = lire_entrees(population)?;
    if entrees.is_empty() {
        return Err(format!(
            "le fichier « {} » ne contient aucune créature",
            population.display()
        ));
    }
    let choix = match id {
        Some(cible) => entrees
            .iter()
            .find(|e| e.id == cible)
            .ok_or_else(|| format!("aucune créature d'identifiant {cible} dans le fichier"))?,
        None => entrees
            .iter()
            .max_by_key(|e| (e.descendants, e.generation))
            .unwrap(),
    };
    let export = CreatureExportee {
        version: VERSION_EXPORT,
        genome: choix.genome.clone(),
        ilot_origine: ilot.to_string(),
        code_ilot_origine: 0,
        fondateur: choix.fondateur,
        generation: choix.generation,
        age: 0,
        energie_milliemes: 0,
        energie_corps_milliemes: 0,
        energie_transportee_milliemes: 0,
        orientation: 0.0,
        vitesse: genofauna_core::geometrie::Vec2::ZERO,
        cooldown_migration: 0,
        etats_internes: None,
        etats_caches: None,
        memoire_delta: None,
    };
    export.valider()?;
    ecrire_json(sortie, &export)?;
    println!(
        "Créature #{} ({}, rayon {:.2}, gén. {}, fondateur #{}) exportée vers « {} ».",
        choix.id,
        choix.genome.classe().nom(),
        choix.genome.rayon,
        choix.generation,
        choix.fondateur,
        sortie.display(),
    );
    Ok(())
}

/// Importe manuellement une créature JSON autonome (`CreatureExportee`) dans
/// un monde chargé depuis `config`, en prélevant son énergie dans le réservoir
/// tampon, et vérifie la conservation exacte de l'énergie.
pub(crate) fn commande_importer_creature(
    fichier_creature: &Path,
    chemin_config: &Path,
    sortie_population: Option<&Path>,
) -> Result<(), String> {
    let texte = std::fs::read_to_string(fichier_creature).map_err(|e| {
        format!(
            "impossible de lire « {} » : {e}",
            fichier_creature.display()
        )
    })?;
    let export: CreatureExportee = serde_json::from_str(&texte).map_err(|e| {
        format!(
            "le fichier « {} » n'est pas une créature exportée valide : {e}",
            fichier_creature.display()
        )
    })?;
    export.valider()?;

    let config = charger_config(chemin_config)?;
    let mut monde = Monde::nouveau(config).map_err(|e| format!("configuration invalide : {e}"))?;
    let energie_avant = monde.energie_totale_exacte();
    let reservoir_avant = monde.reservoir();

    let nouvel_id = monde.importer_creature_manuelle(&export)?;
    let energie_apres = monde.energie_totale_exacte();
    let preleve = reservoir_avant - monde.reservoir();

    if energie_avant != energie_apres {
        return Err(format!(
            "conservation d'énergie violée à l'import : {energie_avant} != {energie_apres}"
        ));
    }

    if let Some(chemin_pop) = sortie_population {
        ecrire_json(chemin_pop, &entrees_de_la_population(&monde))?;
    }

    println!(
        "Créature importée (#{nouvel_id}, {}, origine '{}', rayon {:.2}) : {:.1} prélevées dans le réservoir tampon (énergie monde intacte : {:.1}).",
        export.genome.classe().nom(),
        if export.ilot_origine.is_empty() {
            "inconnue"
        } else {
            &export.ilot_origine
        },
        export.genome.rayon,
        preleve.en_unites(),
        energie_apres.en_unites(),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use genofauna_core::archipel::{Bord, ModeFrontiere};

    fn config_test(graine: u64) -> ConfigMonde {
        let mut c = ConfigMonde {
            graine,
            largeur: 60.0,
            hauteur: 60.0,
            energie_totale_max: 20_000.0,
            debit_nourriture: 20.0,
            granules_initiales: 150,
            ..ConfigMonde::default()
        };
        c.evolution.actif = true;
        c.evolution.population_initiale = 25;
        c.evolution.population_min = 10;
        c.evolution.population_max = 120;
        c.predation.actif = true;
        c
    }

    fn archipel_test() -> Archipel {
        let lien = |bord_depart, vers: &str, mode| ConfigLienFrontiere {
            bord_depart,
            vers: vers.to_string(),
            bord_arrivee: None,
            inverser: false,
            mode,
        };
        let ouverte = ModeFrontiere::Ouverte {
            debit_max: 2,
            periode_debit: 60.0,
        };
        let cyclique = |phase| ModeFrontiere::PassageCyclique {
            centre: 0.5,
            demi_largeur: 0.25,
            periode: 20.0,
            duree_ouverture: 10.0,
            phase,
            debit_max: 3,
        };
        let cfg = ConfigArchipel {
            pas_synchronisation: 15,
            cooldown_migration: 10.0,
            taux_reequilibrage_reservoir: 0.005,
            ilots: vec![
                ConfigIlot {
                    nom: "savane".into(),
                    config: config_test(1),
                    liens: vec![
                        lien(Bord::Est, "foret", ouverte.clone()),
                        lien(Bord::Nord, "polaire", cyclique(0.0)),
                    ],
                },
                ConfigIlot {
                    nom: "foret".into(),
                    config: config_test(2),
                    liens: vec![
                        lien(Bord::Ouest, "savane", ouverte.clone()),
                        lien(Bord::Nord, "aride", ouverte.clone()),
                    ],
                },
                ConfigIlot {
                    nom: "polaire".into(),
                    config: config_test(3),
                    liens: vec![
                        lien(Bord::Sud, "savane", cyclique(0.0)),
                        lien(Bord::Est, "aride", cyclique(10.0)),
                    ],
                },
                ConfigIlot {
                    nom: "aride".into(),
                    config: config_test(4),
                    liens: vec![
                        lien(Bord::Sud, "foret", ouverte),
                        lien(Bord::Ouest, "polaire", cyclique(10.0)),
                    ],
                },
            ],
        };
        Archipel::nouveau(cfg, None).unwrap()
    }

    #[test]
    fn archipel_parallele_rayon_donne_exactement_la_meme_empreinte_que_sequentiel() {
        let mut seq = archipel_test();
        let mut par = archipel_test();
        let n = par.pas_synchronisation;

        for _ in 0..40 {
            let ev_seq = seq.avancer_tranche();
            let ev_par = par.avancer_tranche_avec(|ilots| {
                ilots.par_iter_mut().for_each(|ilot| {
                    for _ in 0..n {
                        ilot.monde.pas();
                    }
                });
            });
            assert_eq!(ev_seq, ev_par);
        }
        assert_eq!(seq.empreinte(), par.empreinte());
        assert_eq!(par.energie_totale_exacte(), par.budget_energie_exact());
    }

    #[test]
    fn aller_retour_json_creature_exportee() {
        let a = archipel_test();
        let id = a.ilots[0].monde.creatures()[0].id;
        let export = a.exporter_creature("savane", id).unwrap();
        let json = serde_json::to_string_pretty(&export).unwrap();
        let relu: CreatureExportee = serde_json::from_str(&json).unwrap();
        assert_eq!(relu, export);
        relu.valider().unwrap();
    }

    #[test]
    fn chargement_config_archipel_2x2_valide() {
        let racine = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap();
        let chemin = racine.join("config/archipel-2x2.toml");
        let cfg = charger_config_archipel(&chemin).expect("config/archipel-2x2.toml valide");
        assert_eq!(cfg.ilots.len(), 4);
        let archipel = Archipel::nouveau(cfg, None).expect("Archipel 2x2 instanciable");
        assert_eq!(
            archipel.energie_totale_exacte(),
            archipel.budget_energie_exact()
        );

        let chemin_vi = racine.join("config/archipel-2x2-vie-interieure.toml");
        let cfg_vi = charger_config_archipel(&chemin_vi)
            .expect("config/archipel-2x2-vie-interieure.toml valide");
        assert!(cfg_vi.ilots.iter().all(|i| i.config.vie_interieure.actif));
        let a_vi = Archipel::nouveau(cfg_vi, None).expect("Archipel 7a instanciable");
        assert_eq!(a_vi.energie_totale_exacte(), a_vi.budget_energie_exact());

        for fichier in [
            "config/archipel-2x2-7a-saisons.toml",
            "config/archipel-2x2-7b-ctrnn.toml",
        ] {
            let cfg_s = charger_config_archipel(&racine.join(fichier)).expect(fichier);
            let a_s = Archipel::nouveau(cfg_s, None).expect(fichier);
            assert_eq!(a_s.energie_totale_exacte(), a_s.budget_energie_exact());
        }
    }

    #[test]
    #[ignore = "benchmark CPU 19g : lancer en --release -- --ignored --nocapture"]
    fn benchmark_etape19f_cpu() {
        let racine = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap();
        let cfg = charger_config_archipel(&racine.join("config/etape19f-unification-p4.toml"))
            .expect("config/etape19f-unification-p4.toml valide");
        let p2c = lire_genome(&racine.join("genomes/champion-social-palier2-19c.json")).unwrap();
        let p2cc = lire_genome(&racine.join("genomes/champion-social-palier2-19c-c.json")).unwrap();
        let p1 = lire_genome(&racine.join("genomes/champion-palier1-14e.json")).unwrap();
        let pred1 = lire_genome(&racine.join("genomes/predateur-5c.json")).unwrap();
        let pred2 = lire_genome(&racine.join("genomes/carnivore-meute-10.json")).unwrap();
        let pop = vec![(p2c, 70), (p2cc, 55), (p1, 55), (pred1, 12), (pred2, 13)];
        let pops_depart = vec![pop; cfg.ilots.len()];
        let mut archipel = Archipel::nouveau(cfg, Some(pops_depart)).expect("archipel 19f");
        let budget = archipel.budget_energie_exact();
        let tranches = (120.0 * 30.0 / f64::from(archipel.pas_synchronisation)).round() as usize;
        let t0 = Instant::now();
        for _ in 0..tranches {
            archipel.avancer_tranche();
        }
        let duree_s = t0.elapsed().as_secs_f64();
        let pas_totaux = tranches as u64 * u64::from(archipel.pas_synchronisation);
        assert_eq!(archipel.energie_totale_exacte(), budget);
        let pops: Vec<usize> = archipel
            .ilots
            .iter()
            .map(|i| i.monde.creatures().len())
            .collect();
        println!(
            "=== BENCHMARK etape19f (120 s seq, {} tranches, {} pas/ilot) ===",
            tranches, pas_totaux
        );
        println!(
            "  Duree murale : {:.3} s | Vitesse : {:.1} pas-ilot/s | Empreinte : {:016x} | Pops : {:?}",
            duree_s,
            (pas_totaux as f64 * archipel.ilots.len() as f64) / duree_s,
            archipel.empreinte(),
            pops
        );
    }
}
