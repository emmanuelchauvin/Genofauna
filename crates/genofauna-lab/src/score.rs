//! Échelle officielle des 10 Paliers cognitifs — Indice Genofauna `IG (0 → 10 000+)` (étape 15a).
//!
//! Calcule un score causal, 100 % déterministe et impossible à manipuler par
//! inflation de neurones (*bloat*) :
//! - **Échelle logarithmique en difficulté (type Richter / Elo)** : chaque
//!   Palier `k` (`0..=9`) occupe la tranche `[1 000 × k ; 1 000 × k + 999]` ;
//! - **Dans chaque tranche** :
//!   - `+0..500 pts` : maîtrise et robustesse du Palier `k` ;
//!   - `+500..999 pts` : pré-émergence mesurable des critères causaux du Palier `k + 1` ;
//! - **Verrou anti-triche absolu** : impossible de franchir `1 000 × (k + 1)`
//!   sans réussir l'épreuve causale officielle `palier(k + 1)`.

use std::fs;
use std::path::{Path, PathBuf};

use genofauna_core::archipel::ConfigArchipel;
use genofauna_core::genome::Classe;
use genofauna_core::{Genome, Monde};
use serde::{Deserialize, Serialize};

use crate::archipel::charger_config_archipel;
use crate::evolution::lire_genome;
use crate::palier1::{
    SEUIL_CIC_PALIER1_BITS, SEUIL_DIFF_PCT_AB, SEUIL_DIFF_VECTEUR_AB, SEUIL_DIRECTIONNEL_CAP,
    evaluer_communication_biome,
};
use crate::palier2::evaluer_memoire_sociale_genome;
use crate::palier3::evaluer_outil_genome;
use crate::palier4::evaluer_cooperation_genome;
use crate::playback::{
    ResultatPlaybackBiome, analyser_biome_playback, charger_population_dossier_ilot,
};
use crate::predation::{config_de_fuite, fuites};

/// Version du barème officiel de l'Indice Genofauna `IG`.
pub const VERSION_SCORE_IG: u32 = 1;

/// Nom lisible des 10 Paliers officiels (`docs/ROADMAP.md` §4).
pub fn nom_palier(palier: u8) -> &'static str {
    match palier {
        0 => "Palier 0 — Organisme réactif",
        1 => "Palier 1 — Communication causale (Oiseau grégaire)",
        2 => "Palier 2 — Mémoire sociale & reconnaissance individuelle",
        3 => "Palier 3 — Manipulation d'objets & outil simple",
        4 => "Palier 4 — Coopération à rôles différenciés",
        5 => "Palier 5 — Culture cumulative (Cliquet culturel)",
        6 => "Palier 6 — Langage compositionnel & référence déplacée",
        7 => "Palier 7 — Outils composites en chaîne & planification",
        8 => "Palier 8 — Théorie de l'esprit, enseignement & normes",
        _ => "Palier 9 — ★ Horizon Proto-Humain",
    }
}

/// Empreinte FNV-1a 64 bits canonique d'un génome (stable, zéro dépendance).
pub fn empreinte_genome_fnv1a(genome: &Genome) -> String {
    let bytes = serde_json::to_vec(genome).unwrap_or_default();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// Options CLI de la commande `genofauna-lab score`.
pub struct OptionsScore {
    pub config: PathBuf,
    pub dossier: Option<PathBuf>,
    pub genomes: Vec<PathBuf>,
    pub etalon: PathBuf,
    pub predateur: PathBuf,
    pub duree_playback: f64,
    pub duree_fuite: f64,
    pub graines_fuite: u64,
    pub sortie: Option<PathBuf>,
}

/// Radar normalisé `[0 ; 100]` sur les 6 axes comportementaux causaux.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct RadarSixAxes {
    pub eco: f32,
    pub adapt: f32,
    pub comm: f32,
    pub soc: f32,
    pub outil: f32,
    pub cult: f32,
}

/// Mesures causales brutes ayant servi au calcul de l'`IG`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DetailEpreuvesIg {
    pub survie_candidat_s: f64,
    pub survie_etalon_s: f64,
    pub ratio_survie: f64,
    pub part_tuee_candidat: f64,
    pub survie_sans_plasticite_s: f64,
    pub gain_plasticite_s: f64,
    pub activite_niche_ratio: f32,
    pub activite_ctrnn_ratio: f32,
    pub biome_retenu: String,
    pub population_observee: usize,
    pub cic_bits: f32,
    pub diff_canaux_vecteur: f32,
    pub diff_canaux_pct: f32,
    pub directionnel_a: f32,
    pub directionnel_b: f32,
    pub relais_vocal_amplitude: f32,
    pub palier1_valide: bool,
    /// Score causal normalisé `[0 ; 1]` de l'épreuve Palier 2 (mémoire sociale, étape 17b).
    #[serde(default)]
    pub score_social_causal: f32,
    /// Écart de distance moyen `dist_tricheur − dist_allie` (u) en épreuve Palier 2.
    #[serde(default)]
    pub delta_distance_social: f32,
    /// Vrai si le verrou causal Palier 2 (volet social + Palier 1) est validé.
    #[serde(default)]
    pub palier2_valide: bool,
    /// Score causal normalisé `[0 ; 1]` de l'épreuve Palier 3 (outils simples, étape 17c).
    #[serde(default)]
    pub score_outil_causal: f32,
    /// Taux de cassage reproductible des coques dures en épreuve Palier 3 (`[0 ; 1]`).
    #[serde(default)]
    pub taux_cassage_outil: f32,
    /// Vrai si le verrou causal Palier 3 (volet outil + Palier 2) est validé.
    #[serde(default)]
    pub palier3_valide: bool,
    /// Score causal normalisé `[0 ; 1]` de l'épreuve Palier 4 (coopération OOD, étape 18c).
    #[serde(default)]
    pub score_coop_causal: f32,
    /// Taux de fracture coopérative en duo en épreuve Palier 4 (`[0 ; 1]`).
    #[serde(default)]
    pub taux_fracture_coop: f32,
    /// Vrai si le verrou causal Palier 4 (volet coopération + Palier 3) est validé.
    #[serde(default)]
    pub palier4_valide: bool,
    /// Télémétrie informative uniquement (0 pt dans le calcul de l'`IG`).
    pub cables_actifs: usize,
    /// Télémétrie informative uniquement (0 pt dans le calcul de l'`IG`).
    pub neurones_caches: usize,
}

/// Suivi parallèle des capacités cognitives validées **isolément** par palier
/// (évolution arborescente du Substrat V2) sans jamais diluer le verrou cumulatif
/// de l'Indice Genofauna (`ig_total`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BadgesPaliers {
    /// Palier 1 (survie + communication causale stéréo) validé isolément.
    pub p1_comm: bool,
    /// Palier 2 (mémoire sociale ou Fast Weights OOD + ablation) validé isolément.
    pub p2_social: bool,
    /// Palier 3 (outils simples V1 ou ObjetPhysique V2.3 OOD + ablation) validé isolément.
    pub p3_outil: bool,
    /// Palier 4 (coopération sur objet lourd V2.3 OOD + double ablation) validé isolément.
    pub p4_coop: bool,
}

impl BadgesPaliers {
    /// Résumé lisible en une ligne pour les journaux CLI (`P1:✓ · P2:· · P3:✓ · P4:·`).
    pub fn resume_court(&self) -> String {
        let m = |ok: bool| if ok { "✓" } else { "·" };
        format!(
            "P1 vocal {} · P2 social {} · P3 outil {} · P4 coop {}",
            m(self.p1_comm),
            m(self.p2_social),
            m(self.p3_outil),
            m(self.p4_coop),
        )
    }
}

/// Rapport officiel sérialisable de l'Indice Genofauna (`IG`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RapportScoreIg {
    pub version_moteur: String,
    pub version_score: u32,
    pub source: String,
    pub empreinte_genome: String,
    pub ig_total: u32,
    pub palier_atteint: u8,
    pub nom_palier: String,
    pub points_maitrise: u32,
    pub points_pre_emergence: u32,
    pub progres_palier_pct: f32,
    pub radar: RadarSixAxes,
    /// Badges de capacités validées isolément en OOD (complémentaire à `ig_total` cumulatif).
    #[serde(default)]
    pub badges_paliers: BadgesPaliers,
    pub epreuves: DetailEpreuvesIg,
}

/// Calcule l'amplitude maximale de relais vocal émergent (écho `SigA`/`SigB`)
/// observée lors du test causal de *playback*.
fn amplitude_relais_vocal(b: &ResultatPlaybackBiome) -> f32 {
    b.stimuli
        .iter()
        .map(|s| s.delta_echo_a_moy.abs().max(s.delta_echo_b_moy.abs()))
        .fold(0.0f32, f32::max)
}

/// Calcule de façon pure et déterministe le score `IG`, le palier atteint,
/// la ventilation maîtrise/pré-émergence et le radar 6 axes depuis les
/// résultats bruts des épreuves causales.
///
/// Aucun point n'est attribué à `cables_actifs` ni à `neurones_caches` (anti-bloat).
pub fn calculer_ig_depuis_epreuves(ep: &DetailEpreuvesIg) -> (u32, u8, u32, u32, RadarSixAxes) {
    let dir_max = ep.directionnel_a.abs().max(ep.directionnel_b.abs());
    let surv_norm_p0 = ((ep.survie_candidat_s - 45.0) / 405.0).clamp(0.0, 1.0) as f32;
    let gain_plast_norm = (ep.gain_plasticite_s.max(0.0) / 35.0).clamp(0.0, 1.0) as f32;
    let adapt_norm =
        (0.55 * gain_plast_norm + 0.45 * ep.activite_ctrnn_ratio.clamp(0.0, 1.0)).clamp(0.0, 1.0);
    let niche_norm = ep.activite_niche_ratio.clamp(0.0, 1.0);
    let relais_norm = (ep.relais_vocal_amplitude / 0.50).clamp(0.0, 1.0);
    let diff_norm = (ep.diff_canaux_vecteur / SEUIL_DIFF_VECTEUR_AB)
        .max(ep.diff_canaux_pct / SEUIL_DIFF_PCT_AB)
        .clamp(0.0, 1.0);

    if !ep.palier1_valide {
        // Tranche Palier 0 : 0..=999 IG (500 maîtrise P0 + 499 pré-émergence P1).
        let s_surv = surv_norm_p0 * 260.0;
        let s_adapt = adapt_norm * 140.0;
        let s_niche = niche_norm * 100.0;
        let maitrise = (s_surv + s_adapt + s_niche).round().clamp(0.0, 500.0) as u32;

        let p1_surv = (ep.ratio_survie.clamp(0.0, 1.0) as f32) * 120.0;
        let p1_cic = (ep.cic_bits / SEUIL_CIC_PALIER1_BITS).clamp(0.0, 1.0) * 160.0;
        let p1_diff = diff_norm * 110.0;
        let p1_dir = (dir_max / SEUIL_DIRECTIONNEL_CAP).clamp(0.0, 1.0) * 109.0;
        let pre_emergence = (p1_surv + p1_cic + p1_diff + p1_dir)
            .round()
            .clamp(0.0, 499.0) as u32;

        let ig = (maitrise + pre_emergence).min(999);
        let radar = RadarSixAxes {
            eco: (surv_norm_p0 * 100.0).clamp(0.0, 100.0),
            adapt: ((0.6 * adapt_norm + 0.4 * niche_norm) * 100.0).clamp(0.0, 100.0),
            comm: (((p1_cic + p1_diff + p1_dir) / 379.0) * 100.0).clamp(0.0, 100.0),
            soc: (relais_norm * 40.0).clamp(0.0, 100.0),
            outil: (ep.score_outil_causal.clamp(0.0, 1.0) * 35.0),
            cult: ((ep.cic_bits / SEUIL_CIC_PALIER1_BITS).clamp(0.0, 1.0) * 35.0),
        };
        (ig, 0, maitrise, pre_emergence, radar)
    } else if !ep.palier2_valide {
        // Tranche Palier 1 : 1 000..=1 999 IG (500 maîtrise P1 + 499 pré-émergence P2).
        let surperf_ratio = ((ep.ratio_survie - 1.0) / 5.0).clamp(0.0, 1.0) as f32;
        let survie_propre = (1.0 - ep.part_tuee_candidat).clamp(0.0, 1.0) as f32;
        let p1_eco = surperf_ratio * 120.0 + survie_propre * 30.0; // 0..150
        let p1_cic = ((ep.cic_bits - SEUIL_CIC_PALIER1_BITS) / 0.90).clamp(0.0, 1.0) * 150.0; // 0..150
        let p1_dir = ((dir_max - SEUIL_DIRECTIONNEL_CAP) / 0.17).clamp(0.0, 1.0) * 100.0; // 0..100
        let p1_relais_adapt = relais_norm * 60.0 + (0.6 * adapt_norm + 0.4 * niche_norm) * 40.0; // 0..100
        let maitrise = (p1_eco + p1_cic + p1_dir + p1_relais_adapt)
            .round()
            .clamp(0.0, 500.0) as u32;

        // Pré-émergence P2 (mémoire sociale / reconnaissance individuelle, étape 17b) :
        // 0 pt si le génome n'a pas de différenciation sociale causale (scores P1 historiques inchangés).
        let pre_emergence = (ep.score_social_causal.clamp(0.0, 1.0) * 499.0)
            .round()
            .clamp(0.0, 499.0) as u32;
        let ig = 1_000 + maitrise + pre_emergence;

        let radar = RadarSixAxes {
            eco: ((p1_eco / 150.0) * 100.0).clamp(0.0, 100.0),
            adapt: ((0.6 * adapt_norm + 0.4 * niche_norm) * 100.0).clamp(0.0, 100.0),
            comm: (((0.6 * (p1_cic / 150.0) + 0.4 * (p1_dir / 100.0)) * 0.7 + 0.3) * 100.0)
                .clamp(0.0, 100.0),
            soc: ((0.35 + 0.65 * relais_norm.max(ep.score_social_causal.clamp(0.0, 1.0))) * 100.0)
                .clamp(0.0, 100.0),
            outil: (ep.score_outil_causal.clamp(0.0, 1.0) * 35.0),
            cult: ((0.25 + 0.50 * relais_norm + 0.25 * (p1_cic / 150.0)) * 100.0).clamp(0.0, 100.0),
        };
        (ig, 1, maitrise, pre_emergence, radar)
    } else if !ep.palier3_valide {
        // Tranche Palier 2 : 2 000..=2 999 IG (500 maîtrise P2 + 499 pré-émergence P3).
        let surperf_ratio = ((ep.ratio_survie - 1.0) / 5.0).clamp(0.0, 1.0) as f32;
        let p2_soc = ep.score_social_causal.clamp(0.0, 1.0) * 260.0;
        let p2_dist = (ep.delta_distance_social.max(0.0) / 5.0).clamp(0.0, 1.0) * 120.0;
        let p2_socle = ((ep.cic_bits / 1.0).clamp(0.0, 1.0) * 0.5 + surperf_ratio * 0.5) * 120.0;
        let maitrise = (p2_soc + p2_dist + p2_socle).round().clamp(0.0, 500.0) as u32;
        let pre_emergence = (ep.score_outil_causal.clamp(0.0, 1.0) * 499.0)
            .round()
            .clamp(0.0, 499.0) as u32;
        let ig = 2_000 + maitrise + pre_emergence;

        let radar = RadarSixAxes {
            eco: ((0.6 + 0.4 * surperf_ratio) * 100.0).clamp(0.0, 100.0),
            adapt: ((0.6 * adapt_norm + 0.4 * niche_norm) * 100.0).clamp(0.0, 100.0),
            comm: ((0.7 + 0.3 * (ep.cic_bits / 1.2).clamp(0.0, 1.0)) * 100.0).clamp(0.0, 100.0),
            soc: ((0.65 + 0.35 * ep.score_social_causal.clamp(0.0, 1.0)) * 100.0).clamp(0.0, 100.0),
            outil: (ep.score_outil_causal.clamp(0.0, 1.0) * 55.0),
            cult: ((0.45 + 0.35 * relais_norm + 0.20 * ep.score_social_causal.clamp(0.0, 1.0))
                * 100.0)
                .clamp(0.0, 100.0),
        };
        (ig, 2, maitrise, pre_emergence, radar)
    } else if !ep.palier4_valide {
        // Tranche Palier 3 : 3 000..=3 999 IG (500 maîtrise P3 + 499 pré-émergence P4).
        let surperf_ratio = ((ep.ratio_survie - 1.0) / 5.0).clamp(0.0, 1.0) as f32;
        let p3_outil = ep.score_outil_causal.clamp(0.0, 1.0) * 240.0;
        let p3_cassage = ep.taux_cassage_outil.clamp(0.0, 1.0) * 120.0;
        let p3_socle = (ep.score_social_causal.clamp(0.0, 1.0) * 0.5 + surperf_ratio * 0.5) * 140.0;
        let maitrise = (p3_outil + p3_cassage + p3_socle).round().clamp(0.0, 500.0) as u32;
        let pre_emergence = (ep.score_coop_causal.clamp(0.0, 1.0) * 499.0)
            .round()
            .clamp(0.0, 499.0) as u32;
        let ig = 3_000 + maitrise + pre_emergence;

        let radar = RadarSixAxes {
            eco: ((0.65 + 0.35 * surperf_ratio) * 100.0).clamp(0.0, 100.0),
            adapt: ((0.6 * adapt_norm + 0.4 * niche_norm) * 100.0).clamp(0.0, 100.0),
            comm: ((0.75 + 0.25 * (ep.cic_bits / 1.2).clamp(0.0, 1.0)) * 100.0).clamp(0.0, 100.0),
            soc: ((0.70
                + 0.30
                    * ep.score_social_causal
                        .max(ep.score_coop_causal)
                        .clamp(0.0, 1.0))
                * 100.0)
                .clamp(0.0, 100.0),
            outil: ((0.65 + 0.35 * ep.score_outil_causal.clamp(0.0, 1.0)) * 100.0)
                .clamp(0.0, 100.0),
            cult: ((0.55 + 0.25 * relais_norm + 0.20 * ep.score_outil_causal.clamp(0.0, 1.0))
                * 100.0)
                .clamp(0.0, 100.0),
        };
        (ig, 3, maitrise, pre_emergence, radar)
    } else {
        // Tranche Palier 4 : 4 000..=4 999 IG (500 maîtrise P4 + 499 pré-émergence P5).
        let surperf_ratio = ((ep.ratio_survie - 1.0) / 5.0).clamp(0.0, 1.0) as f32;
        let p4_coop = ep.score_coop_causal.clamp(0.0, 1.0) * 260.0;
        let p4_fract = ep.taux_fracture_coop.clamp(0.0, 1.0) * 120.0;
        let p4_socle = (ep.score_outil_causal.clamp(0.0, 1.0) * 0.5 + surperf_ratio * 0.5) * 120.0;
        let maitrise = (p4_coop + p4_fract + p4_socle).round().clamp(0.0, 500.0) as u32;
        let pre_emergence = 0u32; // Pré-émergence P5 (cliquet culturel, étape 19).
        let ig = 4_000 + maitrise + pre_emergence;

        let radar = RadarSixAxes {
            eco: ((0.70 + 0.30 * surperf_ratio) * 100.0).clamp(0.0, 100.0),
            adapt: ((0.65 + 0.35 * adapt_norm) * 100.0).clamp(0.0, 100.0),
            comm: ((0.80 + 0.20 * (ep.cic_bits / 1.2).clamp(0.0, 1.0)) * 100.0).clamp(0.0, 100.0),
            soc: ((0.80 + 0.20 * ep.score_coop_causal.clamp(0.0, 1.0)) * 100.0).clamp(0.0, 100.0),
            outil: ((0.75 + 0.25 * ep.score_outil_causal.clamp(0.0, 1.0)) * 100.0)
                .clamp(0.0, 100.0),
            cult: ((0.60 + 0.25 * relais_norm + 0.15 * ep.score_coop_causal.clamp(0.0, 1.0))
                * 100.0)
                .clamp(0.0, 100.0),
        };
        (ig, 4, maitrise, pre_emergence, radar)
    }
}

/// Mesure rapide de l'activité fonctionnelle CTRNN et construction de niche
/// d'un génome sur une courte fenêtre simulée déterministe (sans coût supplémentaire
/// significatif).
fn mesurer_activite_niche_et_ctrnn(
    cfg_base: &genofauna_core::ConfigMonde,
    genome: &Genome,
    duree_s: f64,
) -> (f32, f32) {
    let mut cfg = config_de_fuite(cfg_base.clone());
    cfg.graine = 915;
    let Ok((mut monde, _)) = Monde::nouveau_avec_population(cfg, vec![(genome.clone(), 12)]) else {
        return (0.0, 0.0);
    };
    let pas = (duree_s / f64::from(monde.config().pas_de_temps))
        .round()
        .max(30.0) as u64;
    let mut sommes_niche = 0.0f64;
    let mut sommes_ctrnn = 0.0f64;
    let mut echantillons = 0u64;
    for p in 1..=pas {
        monde.pas();
        if p % 15 == 0 {
            let vivantes = monde.creatures();
            if vivantes.is_empty() {
                break;
            }
            let nb_nids = monde.nids().len();
            let moy_action_niche = vivantes
                .iter()
                .map(|c| {
                    let act = f64::from(c.action_niche.abs());
                    let transp = if c.energie_transportee.en_unites() > 0.01 {
                        0.5
                    } else {
                        0.0
                    };
                    (act + transp).min(1.0)
                })
                .sum::<f64>()
                / vivantes.len() as f64;
            let bonus_nid = if nb_nids > 0 { 0.35 } else { 0.0 };
            sommes_niche += (moy_action_niche + bonus_nid).min(1.0);

            let moy_ctrnn = vivantes
                .iter()
                .map(|c| {
                    if c.etats_caches.is_empty() {
                        0.0
                    } else {
                        let a = c
                            .etats_caches
                            .iter()
                            .map(|v| f64::from(v.abs()))
                            .sum::<f64>()
                            / c.etats_caches.len() as f64;
                        (a * 1.5).min(1.0)
                    }
                })
                .sum::<f64>()
                / vivantes.len() as f64;
            sommes_ctrnn += moy_ctrnn;
            echantillons += 1;
        }
    }
    if echantillons == 0 {
        return (0.0, 0.0);
    }
    (
        (sommes_niche / echantillons as f64) as f32,
        (sommes_ctrnn / echantillons as f64) as f32,
    )
}

/// Sélectionne le meilleur représentant proie d'un dossier multi-biomes :
/// - si `[memoire_sociale]` est actif, teste rapidement (2 graines) les meilleurs
///   candidats sociaux par biome en plus du génome le plus câblé afin de ne pas
///   manquer une lignée ayant développé la reconnaissance individuelle (étape 17b-bis) ;
/// - sinon, conserve le choix historique (`choisir_proie_representante`).
fn choisir_meilleure_proie_dossier(
    populations: &[Vec<(Genome, u32)>],
    cfg_ref: &genofauna_core::ConfigMonde,
) -> Option<Genome> {
    let base = choisir_proie_representante(populations)?;
    if !cfg_ref.memoire_sociale.actif && !cfg_ref.memoire_rapide.actif && !cfg_ref.outils.actif {
        return Some(base);
    }

    // Collecte déterministe (sans HashMap) des candidats herbivores notables :
    // représentant historique + top 4 `memoire_sociale` / top 4 `outils` distincts
    // par biome (priorité aux câblages stéréo, dédupliqués avant troncature).
    let mut candidats: Vec<(String, Genome)> = Vec::new();
    let mut inserer_unique = |g: &Genome| -> bool {
        let emp = empreinte_genome_fnv1a(g);
        if !candidats.iter().any(|(e, _)| e == &emp) {
            candidats.push((emp, g.clone()));
            true
        } else {
            false
        }
    };
    inserer_unique(&base);

    for pop in populations {
        if cfg_ref.memoire_sociale.actif {
            let mut sociaux: Vec<(usize, usize, &Genome)> = pop
                .iter()
                .map(|(g, _)| g)
                .filter(|g| g.classe() == Classe::Herbivore && g.memoire_sociale >= 0.05)
                .map(|g| {
                    let nb_stereo = g
                        .cables
                        .iter()
                        .filter(|c| {
                            c.actif
                                && matches!(
                                    c.source,
                                    genofauna_core::genome::RefNeurone::Interne {
                                        etat: genofauna_core::genome::EtatInterne::ReputationGauche
                                            | genofauna_core::genome::EtatInterne::ReputationDroite
                                    }
                                )
                        })
                        .count();
                    let nb_rep = nb_stereo
                        + g.cables
                            .iter()
                            .filter(|c| {
                                c.actif
                                    && matches!(
                                        c.source,
                                        genofauna_core::genome::RefNeurone::Interne {
                                            etat: genofauna_core::genome::EtatInterne::ReputationProche
                                        }
                                    )
                            })
                            .count();
                    (nb_stereo, nb_rep, g)
                })
                .collect();
            sociaux.sort_by(|(sa, na, a), (sb, nb, b)| {
                sb.cmp(sa)
                    .then_with(|| nb.cmp(na))
                    .then_with(|| b.memoire_sociale.total_cmp(&a.memoire_sociale))
                    .then_with(|| b.nombre_cables_actifs().cmp(&a.nombre_cables_actifs()))
            });
            let mut ajoutes = 0usize;
            for (_, _, g) in sociaux {
                if inserer_unique(g) {
                    ajoutes += 1;
                    if ajoutes >= 4 {
                        break;
                    }
                }
            }
        }
        if cfg_ref.memoire_rapide.actif {
            let mut rapides: Vec<(usize, &Genome)> = pop
                .iter()
                .map(|(g, _)| g)
                .filter(|g| g.classe() == Classe::Herbivore && g.capacite_memoire_rapide >= 0.05)
                .map(|g| {
                    let nb_mem = g
                        .cables
                        .iter()
                        .filter(|c| {
                            c.actif
                                && (matches!(
                                    c.cible,
                                    genofauna_core::genome::RefNeurone::MemoirePorte
                                        | genofauna_core::genome::RefNeurone::MemoireValEcrire0
                                        | genofauna_core::genome::RefNeurone::MemoireValEcrire1
                                ) || matches!(
                                    c.source,
                                    genofauna_core::genome::RefNeurone::Interne {
                                        etat: genofauna_core::genome::EtatInterne::MemoireVal0
                                            | genofauna_core::genome::EtatInterne::MemoireVal1
                                            | genofauna_core::genome::EtatInterne::MemoireConfiance
                                            | genofauna_core::genome::EtatInterne::SignatureProche0
                                            | genofauna_core::genome::EtatInterne::SignatureProche1
                                            | genofauna_core::genome::EtatInterne::SignatureProche2
                                    }
                                ))
                        })
                        .count();
                    (nb_mem, g)
                })
                .collect();
            rapides.sort_by(|(na, a), (nb, b)| {
                nb.cmp(na)
                    .then_with(|| {
                        b.capacite_memoire_rapide
                            .total_cmp(&a.capacite_memoire_rapide)
                    })
                    .then_with(|| b.nombre_cables_actifs().cmp(&a.nombre_cables_actifs()))
            });
            let mut ajoutes = 0usize;
            for (_, g) in rapides {
                if inserer_unique(g) {
                    ajoutes += 1;
                    if ajoutes >= 4 {
                        break;
                    }
                }
            }
        }
        if cfg_ref.outils.actif {
            let mut outil_cands: Vec<(usize, usize, &Genome)> = pop
                .iter()
                .map(|(g, _)| g)
                .filter(|g| g.classe() == Classe::Herbivore)
                .map(|g| {
                    let nb_stereo = g
                        .cables
                        .iter()
                        .filter(|c| {
                            c.actif
                                && matches!(
                                    c.source,
                                    genofauna_core::genome::RefNeurone::Interne {
                                        etat: genofauna_core::genome::EtatInterne::OutilGauche
                                            | genofauna_core::genome::EtatInterne::OutilDroite
                                            | genofauna_core::genome::EtatInterne::CoqueGauche
                                            | genofauna_core::genome::EtatInterne::CoqueDroite
                                    }
                                )
                        })
                        .count();
                    let nb_out = nb_stereo
                        + g.cables
                            .iter()
                            .filter(|c| {
                                c.actif
                                    && (matches!(
                                        c.cible,
                                        genofauna_core::genome::RefNeurone::ActionOutil
                                    ) || matches!(
                                        c.source,
                                        genofauna_core::genome::RefNeurone::Interne {
                                            etat: genofauna_core::genome::EtatInterne::PorteOutil
                                                | genofauna_core::genome::EtatInterne::CapOutil
                                                | genofauna_core::genome::EtatInterne::CapCoque
                                        }
                                    ))
                            })
                            .count();
                    (nb_stereo, nb_out, g)
                })
                .filter(|(_, n, g)| *n > 0 || g.biais_outil >= cfg_ref.outils.seuil_saisir)
                .collect();
            outil_cands.sort_by(|(sa, na, a), (sb, nb, b)| {
                sb.cmp(sa)
                    .then_with(|| nb.cmp(na))
                    .then_with(|| b.biais_outil.total_cmp(&a.biais_outil))
                    .then_with(|| b.nombre_cables_actifs().cmp(&a.nombre_cables_actifs()))
            });
            let mut ajoutes = 0usize;
            for (_, _, g) in outil_cands {
                if inserer_unique(g) {
                    ajoutes += 1;
                    if ajoutes >= 4 {
                        break;
                    }
                }
            }
        }
    }

    let mut meilleur = base;
    let mut meilleur_rang = (false, false, -1.0f32, 0usize);

    for (_, cand) in candidats {
        let (p2_ok, p2_sc) = if (cfg_ref.memoire_sociale.actif && cand.memoire_sociale >= 0.05)
            || (cfg_ref.memoire_rapide.actif && cand.capacite_memoire_rapide >= 0.05)
        {
            let r = evaluer_memoire_sociale_genome(cfg_ref, &cand, "scan", 2);
            (r.palier2_social_valide, r.score_social_causal)
        } else {
            (false, 0.0)
        };
        let (p3_ok, p3_sc) = if cfg_ref.outils.actif {
            let r = evaluer_outil_genome(cfg_ref, &cand, "scan", 2);
            (r.palier3_outil_valide, r.score_outil_causal)
        } else {
            (false, 0.0)
        };
        let rang = (
            p2_ok && p3_ok,
            p2_ok || p3_ok,
            p2_sc + p3_sc,
            cand.nombre_cables_actifs(),
        );
        let mieux = (rang.0 && !meilleur_rang.0)
            || (rang.0 == meilleur_rang.0
                && ((rang.1 && !meilleur_rang.1)
                    || (rang.1 == meilleur_rang.1
                        && (rang.2 > meilleur_rang.2 + 1e-4
                            || ((rang.2 - meilleur_rang.2).abs() <= 1e-4
                                && rang.3 > meilleur_rang.3)))));
        if mieux {
            meilleur = cand;
            meilleur_rang = rang;
        }
    }
    Some(meilleur)
}

/// Sélectionne un représentant proie (herbivore le plus câblé, ou premier génome).
fn choisir_proie_representante(populations: &[Vec<(Genome, u32)>]) -> Option<Genome> {
    let mut meilleur_herb: Option<&Genome> = None;
    let mut meilleur_tout: Option<&Genome> = None;
    for pop in populations {
        for (g, _) in pop {
            if meilleur_tout.is_none() {
                meilleur_tout = Some(g);
            }
            if g.classe() == Classe::Herbivore {
                let score = g.nombre_cables_actifs();
                if meilleur_herb.is_none_or(|prev| score > prev.nombre_cables_actifs()) {
                    meilleur_herb = Some(g);
                }
            }
        }
    }
    meilleur_herb.or(meilleur_tout).cloned()
}

/// Évalue officiellement le score `IG` d'un génome unique (utilisé aussi par
/// le vérificateur anti-triche côté relais 15b et par `contribuer` 15c).
#[allow(clippy::too_many_arguments)]
pub fn evaluer_score_genome(
    genome: &Genome,
    archipel_cfg: &ConfigArchipel,
    chemin_cfg: &Path,
    genome_etalon: &Genome,
    genome_predateur: &Genome,
    duree_playback: f64,
    duree_fuite: f64,
    graines_fuite: u64,
    source: &str,
) -> Result<RapportScoreIg, String> {
    let premier = archipel_cfg
        .ilots
        .first()
        .ok_or_else(|| "l'archipel ne contient aucun îlot".to_string())?;
    let pop = vec![(genome.clone(), 25)];
    let pb = analyser_biome_playback("candidat", premier.config.clone(), pop, duree_playback)?;
    evaluer_score_depuis_playbacks(
        genome,
        &[pb],
        premier,
        chemin_cfg,
        genome_etalon,
        genome_predateur,
        duree_fuite,
        graines_fuite,
        source,
    )
}

#[allow(clippy::too_many_arguments)]
fn evaluer_score_depuis_playbacks(
    proie_candidat: &Genome,
    playbacks: &[ResultatPlaybackBiome],
    premier: &genofauna_core::archipel::ConfigIlot,
    chemin_cfg: &Path,
    genome_etalon: &Genome,
    genome_predateur: &Genome,
    duree_fuite: f64,
    graines_fuite: u64,
    source: &str,
) -> Result<RapportScoreIg, String> {
    let mut clone_fige = proie_candidat.clone();
    clone_fige.plasticite_delta = 0.0;
    clone_fige.plasticite_hebb = 0.0;
    clone_fige.regles_plasticite.clear();

    let cfg_fuite = config_de_fuite(premier.config.clone());
    let pas_fuite = (duree_fuite / f64::from(cfg_fuite.pas_de_temps))
        .round()
        .max(30.0) as u64;
    let duels = [
        (proie_candidat, genome_predateur),
        (genome_etalon, genome_predateur),
        (&clone_fige, genome_predateur),
    ];
    let res_fuites = fuites(&cfg_fuite, chemin_cfg, &duels, graines_fuite, pas_fuite)?;

    let survie_cand = res_fuites[0].duree_de_vie_moyenne();
    let survie_etal = res_fuites[1].duree_de_vie_moyenne();
    let survie_fige = res_fuites[2].duree_de_vie_moyenne();
    let ratio = if survie_etal > 0.0 {
        survie_cand / survie_etal
    } else {
        1.0
    };
    let survie_validee = survie_cand >= survie_etal;

    let (activite_niche, activite_ctrnn) =
        mesurer_activite_niche_et_ctrnn(&premier.config, proie_candidat, 20.0);

    // Retient le meilleur biome (priorité à un biome validant Palier 1, sinon meilleur CIC).
    let mut meilleur_pb = &playbacks[0];
    let mut meilleur_ev = evaluer_communication_biome(meilleur_pb);
    for pb in &playbacks[1..] {
        let ev = evaluer_communication_biome(pb);
        let mieux = match (ev.palier1_comm_valide, meilleur_ev.palier1_comm_valide) {
            (true, false) => true,
            (false, true) => false,
            _ => ev.cic_bits > meilleur_ev.cic_bits,
        };
        if mieux {
            meilleur_pb = pb;
            meilleur_ev = ev;
        }
    }

    let relais_amp = amplitude_relais_vocal(meilleur_pb);
    let palier1_valide = survie_validee && meilleur_ev.palier1_comm_valide;
    let p2 = if proie_candidat.memoire_sociale >= 0.05
        || proie_candidat.capacite_memoire_rapide >= 0.05
    {
        evaluer_memoire_sociale_genome(&premier.config, proie_candidat, source, 4)
    } else {
        crate::palier2::RapportPalier2::default()
    };
    let palier2_valide = palier1_valide && p2.palier2_social_valide;
    let p3 = if premier.config.outils.actif || premier.config.objets_physiques.actif {
        evaluer_outil_genome(&premier.config, proie_candidat, source, 4)
    } else {
        crate::palier3::RapportPalier3::default()
    };
    let palier3_valide = palier2_valide && p3.palier3_outil_valide;
    let p4 = if premier.config.objets_physiques.actif {
        evaluer_cooperation_genome(&premier.config, proie_candidat, source, 4)
    } else {
        crate::palier4::RapportPalier4::default()
    };
    let palier4_valide = palier3_valide && p4.palier4_coop_valide;
    let badges_paliers = BadgesPaliers {
        p1_comm: palier1_valide,
        p2_social: p2.palier2_social_valide,
        p3_outil: p3.palier3_outil_valide,
        p4_coop: p4.palier4_coop_valide,
    };

    let epreuves = DetailEpreuvesIg {
        survie_candidat_s: survie_cand,
        survie_etalon_s: survie_etal,
        ratio_survie: ratio,
        part_tuee_candidat: res_fuites[0].part_tuee(),
        survie_sans_plasticite_s: survie_fige,
        gain_plasticite_s: (survie_cand - survie_fige).max(0.0),
        activite_niche_ratio: activite_niche,
        activite_ctrnn_ratio: activite_ctrnn,
        biome_retenu: meilleur_ev.nom.clone(),
        population_observee: meilleur_ev.population_observee,
        cic_bits: meilleur_ev.cic_bits,
        diff_canaux_vecteur: meilleur_ev.diff_canaux_vecteur,
        diff_canaux_pct: meilleur_ev.diff_canaux_pct,
        directionnel_a: meilleur_ev.directionnel_a,
        directionnel_b: meilleur_ev.directionnel_b,
        relais_vocal_amplitude: relais_amp,
        palier1_valide,
        score_social_causal: p2.score_social_causal,
        delta_distance_social: p2.delta_distance,
        palier2_valide,
        score_outil_causal: p3.score_outil_causal,
        taux_cassage_outil: p3.taux_cassage,
        palier3_valide,
        score_coop_causal: p4.score_coop_causal,
        taux_fracture_coop: p4.taux_fracture_duo,
        palier4_valide,
        cables_actifs: proie_candidat.nombre_cables_actifs(),
        neurones_caches: proie_candidat.neurones_caches.len(),
    };

    let (ig_total, palier_atteint, points_maitrise, points_pre_emergence, radar) =
        calculer_ig_depuis_epreuves(&epreuves);
    let progres_palier_pct = ((ig_total % 1_000) as f32 / 10.0).clamp(0.0, 99.9);

    Ok(RapportScoreIg {
        version_moteur: env!("CARGO_PKG_VERSION").to_string(),
        version_score: VERSION_SCORE_IG,
        source: source.to_string(),
        empreinte_genome: empreinte_genome_fnv1a(proie_candidat),
        ig_total,
        palier_atteint,
        nom_palier: nom_palier(palier_atteint).to_string(),
        points_maitrise,
        points_pre_emergence,
        progres_palier_pct,
        radar,
        badges_paliers,
        epreuves,
    })
}

/// Point d'entrée CLI de `genofauna-lab score`.
pub fn commande_score(opt: &OptionsScore) -> Result<(), String> {
    let archipel_cfg = charger_config_archipel(&opt.config)?;
    let premier = archipel_cfg
        .ilots
        .first()
        .ok_or_else(|| "l'archipel ne contient aucun îlot".to_string())?;
    let genome_etalon = lire_genome(&opt.etalon)?;
    let genome_predateur = lire_genome(&opt.predateur)?;

    let rapport = if !opt.genomes.is_empty() {
        let source = opt
            .genomes
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join(", ");
        let mut pop = Vec::new();
        for chemin in &opt.genomes {
            pop.push((lire_genome(chemin)?, 25));
        }
        let proie = choisir_proie_representante(std::slice::from_ref(&pop))
            .ok_or_else(|| "aucun génome disponible".to_string())?;
        let pb =
            analyser_biome_playback("candidat", premier.config.clone(), pop, opt.duree_playback)?;
        evaluer_score_depuis_playbacks(
            &proie,
            &[pb],
            premier,
            &opt.config,
            &genome_etalon,
            &genome_predateur,
            opt.duree_fuite,
            opt.graines_fuite,
            &source,
        )?
    } else {
        let dossier = opt.dossier.as_ref().ok_or_else(|| {
            "fournir --dossier <run_dir> ou --genome <fichier.json>...".to_string()
        })?;
        let mut playbacks = Vec::new();
        let mut populations = Vec::new();
        for ilot in &archipel_cfg.ilots {
            let dir_ilot = dossier.join(&ilot.nom);
            if !dir_ilot.exists() {
                continue;
            }
            let pop = charger_population_dossier_ilot(&dir_ilot)?;
            let pb = analyser_biome_playback(
                &ilot.nom,
                ilot.config.clone(),
                pop.clone(),
                opt.duree_playback,
            )?;
            playbacks.push(pb);
            populations.push(pop);
        }
        if playbacks.is_empty() {
            return Err(format!(
                "aucun sous-dossier d'îlot trouvé dans {}",
                dossier.display()
            ));
        }
        let proie = choisir_meilleure_proie_dossier(&populations, &premier.config)
            .ok_or_else(|| "aucun génome disponible".to_string())?;
        // Ajoute aussi le playback clonal du représentant retenu : dans un biome
        // multi-espèces, des lignées de signes opposés peuvent s'annuler en moyenne
        // alors qu'une lignée dominante conserve une vraie directionnalité stéréo.
        if let Ok(pb_clone) = analyser_biome_playback(
            "champion_dossier",
            premier.config.clone(),
            vec![(proie.clone(), 25)],
            opt.duree_playback,
        ) {
            playbacks.push(pb_clone);
        }
        evaluer_score_depuis_playbacks(
            &proie,
            &playbacks,
            premier,
            &opt.config,
            &genome_etalon,
            &genome_predateur,
            opt.duree_fuite,
            opt.graines_fuite,
            &dossier.display().to_string(),
        )?
    };

    if let Some(sortie) = &opt.sortie {
        if let Some(parent) = sortie.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)
                .map_err(|e| format!("impossible de créer {} : {e}", parent.display()))?;
        }
        let json = serde_json::to_string_pretty(&rapport)
            .map_err(|e| format!("erreur sérialisation JSON : {e}"))?;
        fs::write(sortie, json)
            .map_err(|e| format!("impossible d'écrire {} : {e}", sortie.display()))?;
    }

    println!("=== INDICE GENOFAUNA (IG) — {} ===", rapport.source);
    println!(
        "  Score officiel : {:>5} IG  |  {} ({:.1} % de la tranche)",
        rapport.ig_total, rapport.nom_palier, rapport.progres_palier_pct
    );
    println!(
        "  Ventilation    : maîtrise {}/500  +  pré-émergence {}/499  |  empreinte {}",
        rapport.points_maitrise, rapport.points_pre_emergence, rapport.empreinte_genome
    );
    println!(
        "  Radar 6 axes   : Éco {:>4.0}% · Adapt {:>4.0}% · Comm {:>4.0}% · Soc {:>4.0}% · Outil {:>4.0}% · Cult {:>4.0}%",
        rapport.radar.eco,
        rapport.radar.adapt,
        rapport.radar.comm,
        rapport.radar.soc,
        rapport.radar.outil,
        rapport.radar.cult,
    );
    println!(
        "  Badges isolés  : {}  |  P4 coop {:.2} (frac. {:.0}%)",
        rapport.badges_paliers.resume_court(),
        rapport.epreuves.score_coop_causal,
        rapport.epreuves.taux_fracture_coop * 100.0,
    );
    println!(
        "  Épreuves       : survie {:.1} s (×{:.2}, tuées {:.1} %, ablation plast. {:+.1} s) | CIC {:.3} b | diff {:.1} pts | dir A={:+.3} B={:+.3} | relais {:.3} | P2 soc {:.2} (Δd {:+.2}u) | P3 outil {:.2} (cass. {:.0}%)",
        rapport.epreuves.survie_candidat_s,
        rapport.epreuves.ratio_survie,
        rapport.epreuves.part_tuee_candidat * 100.0,
        rapport.epreuves.gain_plasticite_s,
        rapport.epreuves.cic_bits,
        rapport.epreuves.diff_canaux_pct,
        rapport.epreuves.directionnel_a,
        rapport.epreuves.directionnel_b,
        rapport.epreuves.relais_vocal_amplitude,
        rapport.epreuves.score_social_causal,
        rapport.epreuves.delta_distance_social,
        rapport.epreuves.score_outil_causal,
        rapport.epreuves.taux_cassage_outil * 100.0,
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ig_respecte_verrou_palier1_et_anti_bloat() {
        let base_p0 = DetailEpreuvesIg {
            survie_candidat_s: 450.0,
            survie_etalon_s: 100.0,
            ratio_survie: 4.5,
            part_tuee_candidat: 0.0,
            gain_plasticite_s: 40.0,
            activite_niche_ratio: 1.0,
            activite_ctrnn_ratio: 1.0,
            cic_bits: 0.29,
            diff_canaux_vecteur: 0.5,
            diff_canaux_pct: 50.0,
            directionnel_a: 0.0,
            directionnel_b: 0.02,
            relais_vocal_amplitude: 0.4,
            palier1_valide: false,
            cables_actifs: 10,
            neurones_caches: 2,
            ..Default::default()
        };
        let mut bloated_p0 = base_p0.clone();
        bloated_p0.cables_actifs = 5000;
        bloated_p0.neurones_caches = 200;

        let (ig_base, pal_base, _, _, _) = calculer_ig_depuis_epreuves(&base_p0);
        let (ig_bloat, _pal_bloat, _, _, _) = calculer_ig_depuis_epreuves(&bloated_p0);
        assert_eq!(pal_base, 0);
        assert_eq!(ig_base, ig_bloat, "le bloat neuronal doit valoir 0 pt");
        assert!(ig_base <= 999, "impossible de franchir 1000 sans Palier 1");

        let champion_p1 = DetailEpreuvesIg {
            survie_candidat_s: 543.5,
            survie_etalon_s: 91.8,
            ratio_survie: 5.92,
            part_tuee_candidat: 0.0,
            gain_plasticite_s: 12.0,
            activite_niche_ratio: 0.6,
            activite_ctrnn_ratio: 0.8,
            cic_bits: 1.006,
            diff_canaux_vecteur: 0.392,
            diff_canaux_pct: 98.8,
            directionnel_a: 0.0,
            directionnel_b: -0.093,
            relais_vocal_amplitude: 0.615,
            palier1_valide: true,
            ..Default::default()
        };
        let (ig_p1, pal_p1, maitrise, pre, radar) = calculer_ig_depuis_epreuves(&champion_p1);
        assert_eq!(pal_p1, 1);
        assert!(
            (1_300..=1_500).contains(&ig_p1),
            "ig_p1 attendu ~1400, obtenu {ig_p1}"
        );
        assert_eq!(pre, 0);
        assert!(maitrise >= 300);
        assert!(radar.eco > 90.0 && radar.comm > 60.0 && radar.soc > 90.0);
    }

    #[test]
    fn ig_monotone_sur_jalons_theoriques() {
        let hasard = DetailEpreuvesIg {
            survie_candidat_s: 50.0,
            survie_etalon_s: 100.0,
            ratio_survie: 0.5,
            ..Default::default()
        };
        let proie5a = DetailEpreuvesIg {
            survie_candidat_s: 380.0,
            survie_etalon_s: 100.0,
            ratio_survie: 3.8,
            ..Default::default()
        };
        let run13b = DetailEpreuvesIg {
            survie_candidat_s: 440.0,
            survie_etalon_s: 100.0,
            ratio_survie: 4.4,
            activite_niche_ratio: 0.5,
            activite_ctrnn_ratio: 0.7,
            cic_bits: 0.21,
            diff_canaux_vecteur: 0.12,
            diff_canaux_pct: 25.0,
            ..Default::default()
        };
        let etalon = DetailEpreuvesIg {
            survie_candidat_s: 92.0,
            survie_etalon_s: 92.0,
            ratio_survie: 1.0,
            part_tuee_candidat: 0.025,
            activite_niche_ratio: 0.4,
            activite_ctrnn_ratio: 0.5,
            cic_bits: 0.677,
            diff_canaux_vecteur: 0.414,
            diff_canaux_pct: 40.0,
            directionnel_a: -0.131,
            directionnel_b: 0.175,
            palier1_valide: true,
            ..Default::default()
        };
        let champion = DetailEpreuvesIg {
            survie_candidat_s: 543.5,
            survie_etalon_s: 91.8,
            ratio_survie: 5.92,
            part_tuee_candidat: 0.0,
            activite_niche_ratio: 0.5,
            activite_ctrnn_ratio: 0.8,
            cic_bits: 1.006,
            diff_canaux_vecteur: 0.392,
            diff_canaux_pct: 98.8,
            directionnel_b: -0.093,
            relais_vocal_amplitude: 0.615,
            palier1_valide: true,
            ..Default::default()
        };
        let scores: Vec<u32> = [&hasard, &proie5a, &run13b, &etalon, &champion]
            .iter()
            .map(|e| calculer_ig_depuis_epreuves(e).0)
            .collect();
        for w in scores.windows(2) {
            assert!(
                w[0] < w[1],
                "l'échelle IG doit être strictement croissante : {:?}",
                scores
            );
        }

        let palier2 = DetailEpreuvesIg {
            palier2_valide: true,
            score_social_causal: 0.80,
            delta_distance_social: 3.0,
            score_outil_causal: 0.25,
            ..champion.clone()
        };
        let palier3 = DetailEpreuvesIg {
            palier3_valide: true,
            score_outil_causal: 0.88,
            taux_cassage_outil: 0.75,
            ..palier2.clone()
        };
        let (ig_p2, p2, _, pre_p2, r2) = calculer_ig_depuis_epreuves(&palier2);
        let (ig_p3, p3, _, _, r3) = calculer_ig_depuis_epreuves(&palier3);
        assert_eq!(p2, 2);
        assert!((2_000..=2_999).contains(&ig_p2));
        assert!(pre_p2 > 0, "pré-émergence P3 attendue dans Palier 2");
        assert!(r2.outil > 0.0);
        assert_eq!(p3, 3);
        assert!((3_000..=3_999).contains(&ig_p3));
        assert!(r3.outil >= 85.0);
    }

    #[test]
    fn badges_isoles_ne_diluent_pas_verrou_cumulatif_ig() {
        let specialiste_p3_p4 = DetailEpreuvesIg {
            survie_candidat_s: 520.0,
            survie_etalon_s: 100.0,
            ratio_survie: 5.2,
            palier1_valide: false,
            palier2_valide: false,
            palier3_valide: false,
            palier4_valide: false,
            score_outil_causal: 1.0,
            taux_cassage_outil: 1.0,
            score_coop_causal: 0.83,
            taux_fracture_coop: 1.0,
            ..Default::default()
        };
        let (ig, palier, _, _, _) = calculer_ig_depuis_epreuves(&specialiste_p3_p4);
        assert_eq!(palier, 0);
        assert!(
            ig <= 999,
            "un spécialiste P3/P4 sans P1 ne doit pas franchir 1 000 IG cumulatif ({ig})"
        );
        let badges = BadgesPaliers {
            p1_comm: false,
            p2_social: false,
            p3_outil: true,
            p4_coop: true,
        };
        assert_eq!(
            badges.resume_court(),
            "P1 vocal · · P2 social · · P3 outil ✓ · P4 coop ✓"
        );
    }
}
