//! Épreuve automatisée « Palier 1 » (étape 14a).
//!
//! Évalue objectivement une population évoluée (ou un génome candidat) face à
//! l'étalon conçu à la main (`genomes/etalon-palier1.json`) sur les deux volets
//! fixés dans `docs/ROADMAP.md` :
//! 1. **Survie écologique** : duel indirect `fuite` face au prédateur de
//!    référence (`survie_candidat ≥ survie_etalon`).
//! 2. **Communication causale (playback)** dans au moins un biome :
//!    - `CIC causal ≥ 0,30 bit` ;
//!    - différenciation causale prouvée entre `SigA` et `SigB` ;
//!    - effet directionnel bilatéral cohérent via `CapSignal` (`≥ 0,03`).

use std::fs;
use std::path::PathBuf;

use genofauna_core::Genome;
use genofauna_core::genome::Classe;
use serde::Serialize;

use crate::archipel::charger_config_archipel;
use crate::evolution::lire_genome;
use crate::playback::{
    ResultatPlaybackBiome, analyser_biome_playback, charger_population_dossier_ilot,
};
use crate::predation::{config_de_fuite, fuites};

/// Seuil minimal d'Influence Causale de la Communication (en bits) pour le Palier 1.
pub const SEUIL_CIC_PALIER1_BITS: f32 = 0.30;
/// Seuil minimal de divergence vectorielle L1 entre les réponses moyennes à `SigA` et `SigB`.
pub const SEUIL_DIFF_VECTEUR_AB: f32 = 0.05;
/// Seuil minimal d'écart de taux de répondants (%) entre `SigA` et `SigB`.
pub const SEUIL_DIFF_PCT_AB: f32 = 10.0;
/// Seuil minimal d'effet directionnel bilatéral cohérent (`Δatt`) via `CapSignal`.
pub const SEUIL_DIRECTIONNEL_CAP: f32 = 0.03;

/// Options de la commande `genofauna-lab palier1`.
pub struct OptionsPalier1 {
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

/// Bilan communicationnel causal d'un biome au regard des critères du Palier 1.
#[derive(Debug, Clone, Serialize)]
pub struct EvaluationCommunicationBiome {
    pub nom: String,
    pub population_observee: usize,
    pub cic_bits: f32,
    pub cic_valide: bool,
    pub diff_canaux_vecteur: f32,
    pub diff_canaux_pct: f32,
    pub canaux_differencies: bool,
    /// Attraction directionnelle cohérente sur `SigA` (`+` = attraction, `-` = fuite, `0` si incohérent).
    pub directionnel_a: f32,
    /// Attraction directionnelle cohérente sur `SigB` (`+` = attraction, `-` = fuite, `0` si incohérent).
    pub directionnel_b: f32,
    pub effet_directionnel_net: bool,
    pub palier1_comm_valide: bool,
}

/// Bilan de survie écologique (`fuite`) du candidat contre l'étalon.
#[derive(Debug, Clone, Serialize)]
pub struct EvaluationSurvie {
    pub survie_candidat_s: f64,
    pub survie_etalon_s: f64,
    pub ratio_survie: f64,
    pub part_tuee_candidat: f64,
    pub part_tuee_etalon: f64,
    pub survie_validee: bool,
}

/// Rapport complet de l'épreuve Palier 1.
#[derive(Debug, Clone, Serialize)]
pub struct RapportPalier1 {
    pub source: String,
    pub etalon: String,
    pub predateur: String,
    pub survie: EvaluationSurvie,
    pub biomes: Vec<EvaluationCommunicationBiome>,
    pub communication_validee: bool,
    pub palier1_atteint: bool,
}

/// Effet directionnel bilatéral cohérent : si gauche et droite ont le même
/// signe d'attraction (tous deux positifs = ralliement, ou tous deux négatifs
/// = évitement), renvoie leur moyenne signée ; sinon `0.0` (biais latéral
/// unidirectionnel, non directionnel).
fn effet_directionnel_coherent(att_gauche: f32, att_droite: f32) -> f32 {
    if att_gauche * att_droite > 0.0 {
        0.5 * (att_gauche + att_droite)
    } else {
        0.0
    }
}

/// Évalue les trois critères communicationnels du Palier 1 sur le résultat
/// d'un test causal de *playback*.
pub fn evaluer_communication_biome(b: &ResultatPlaybackBiome) -> EvaluationCommunicationBiome {
    let chercher = |nom: &str| b.stimuli.iter().find(|s| s.nom == nom);
    let (ag, ad, bg, bd) = (
        chercher("A_gauche"),
        chercher("A_droite"),
        chercher("B_gauche"),
        chercher("B_droite"),
    );

    let (dir_a, dir_b, diff_vecteur, diff_pct) =
        if let (Some(ag), Some(ad), Some(bg), Some(bd)) = (ag, ad, bg, bd) {
            let da = effet_directionnel_coherent(ag.delta_attraction_moy, ad.delta_attraction_moy);
            let db = effet_directionnel_coherent(bg.delta_attraction_moy, bd.delta_attraction_moy);

            let moy_a = [
                0.5 * (ag.delta_vitesse_moy + ad.delta_vitesse_moy),
                0.5 * (ag.delta_attraction_moy + ad.delta_attraction_moy),
                0.5 * (ag.delta_niche_moy + ad.delta_niche_moy),
                0.5 * (ag.delta_echo_a_moy + ad.delta_echo_a_moy),
                0.5 * (ag.delta_echo_b_moy + ad.delta_echo_b_moy),
            ];
            let moy_b = [
                0.5 * (bg.delta_vitesse_moy + bd.delta_vitesse_moy),
                0.5 * (bg.delta_attraction_moy + bd.delta_attraction_moy),
                0.5 * (bg.delta_niche_moy + bd.delta_niche_moy),
                0.5 * (bg.delta_echo_a_moy + bd.delta_echo_a_moy),
                0.5 * (bg.delta_echo_b_moy + bd.delta_echo_b_moy),
            ];
            let dv: f32 = moy_a
                .iter()
                .zip(moy_b.iter())
                .map(|(x, y)| (x - y).abs())
                .sum();
            let pct_a = 0.5 * (ag.pct_repondants_total + ad.pct_repondants_total);
            let pct_b = 0.5 * (bg.pct_repondants_total + bd.pct_repondants_total);
            (da, db, dv, (pct_a - pct_b).abs())
        } else {
            (0.0, 0.0, 0.0, 0.0)
        };

    let cic_valide = b.cic_bits >= SEUIL_CIC_PALIER1_BITS;
    let canaux_differencies =
        diff_vecteur >= SEUIL_DIFF_VECTEUR_AB || diff_pct >= SEUIL_DIFF_PCT_AB;
    let effet_directionnel_net =
        dir_a.abs() >= SEUIL_DIRECTIONNEL_CAP || dir_b.abs() >= SEUIL_DIRECTIONNEL_CAP;
    let palier1_comm_valide = cic_valide && canaux_differencies && effet_directionnel_net;

    EvaluationCommunicationBiome {
        nom: b.nom.clone(),
        population_observee: b.population_observee,
        cic_bits: b.cic_bits,
        cic_valide,
        diff_canaux_vecteur: diff_vecteur,
        diff_canaux_pct: diff_pct,
        canaux_differencies,
        directionnel_a: dir_a,
        directionnel_b: dir_b,
        effet_directionnel_net,
        palier1_comm_valide,
    }
}

/// Sélectionne un représentant proie (herbivore le plus câblé, ou à défaut le
/// premier génome) parmi les populations chargées pour l'épreuve de survie.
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
                let remplace = match meilleur_herb {
                    None => true,
                    Some(prev) => score > prev.nombre_cables_actifs(),
                };
                if remplace {
                    meilleur_herb = Some(g);
                }
            }
        }
    }
    meilleur_herb.or(meilleur_tout).cloned()
}

/// Point d'entrée CLI de `genofauna-lab palier1`.
pub fn commande_palier1(opt: &OptionsPalier1) -> Result<(), String> {
    let archipel_cfg = charger_config_archipel(&opt.config)?;
    let premier = archipel_cfg
        .ilots
        .first()
        .ok_or_else(|| "l'archipel ne contient aucun îlot".to_string())?;
    let genome_etalon = lire_genome(&opt.etalon)?;
    let genome_predateur = lire_genome(&opt.predateur)?;

    let mut biomes_eval = Vec::new();
    let mut populations_pour_survie: Vec<Vec<(Genome, u32)>> = Vec::new();
    let source_label: String;

    if !opt.genomes.is_empty() {
        source_label = opt
            .genomes
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join(", ");
        let mut pop = Vec::new();
        for chemin in &opt.genomes {
            pop.push((lire_genome(chemin)?, 25));
        }
        let res = analyser_biome_playback(
            "candidat",
            premier.config.clone(),
            pop.clone(),
            opt.duree_playback,
        )?;
        biomes_eval.push(evaluer_communication_biome(&res));
        populations_pour_survie.push(pop);
    } else {
        let dossier = opt.dossier.as_ref().ok_or_else(|| {
            "fournir --dossier <run_dir> ou --genome <fichier.json>...".to_string()
        })?;
        source_label = dossier.display().to_string();
        for ilot in &archipel_cfg.ilots {
            let dir_ilot = dossier.join(&ilot.nom);
            if !dir_ilot.exists() {
                continue;
            }
            let pop = charger_population_dossier_ilot(&dir_ilot)?;
            let res = analyser_biome_playback(
                &ilot.nom,
                ilot.config.clone(),
                pop.clone(),
                opt.duree_playback,
            )?;
            biomes_eval.push(evaluer_communication_biome(&res));
            populations_pour_survie.push(pop);
        }
        if biomes_eval.is_empty() {
            return Err(format!(
                "aucun sous-dossier d'îlot trouvé dans {}",
                dossier.display()
            ));
        }
    }

    let proie_candidat = choisir_proie_representante(&populations_pour_survie)
        .ok_or_else(|| "aucun génome disponible pour l'épreuve de survie".to_string())?;

    let cfg_fuite = config_de_fuite(premier.config.clone());
    let pas_fuite = (opt.duree_fuite / f64::from(cfg_fuite.pas_de_temps))
        .round()
        .max(30.0) as u64;
    let duels = [
        (&proie_candidat, &genome_predateur),
        (&genome_etalon, &genome_predateur),
    ];
    let res_fuites = fuites(
        &cfg_fuite,
        &opt.config,
        &duels,
        opt.graines_fuite,
        pas_fuite,
    )?;

    let survie_cand = res_fuites[0].duree_de_vie_moyenne();
    let survie_etal = res_fuites[1].duree_de_vie_moyenne();
    let ratio = if survie_etal > 0.0 {
        survie_cand / survie_etal
    } else {
        1.0
    };
    let survie = EvaluationSurvie {
        survie_candidat_s: survie_cand,
        survie_etalon_s: survie_etal,
        ratio_survie: ratio,
        part_tuee_candidat: res_fuites[0].part_tuee(),
        part_tuee_etalon: res_fuites[1].part_tuee(),
        survie_validee: survie_cand >= survie_etal,
    };

    let communication_validee = biomes_eval.iter().any(|b| b.palier1_comm_valide);
    let palier1_atteint = survie.survie_validee && communication_validee;

    let rapport = RapportPalier1 {
        source: source_label,
        etalon: opt.etalon.display().to_string(),
        predateur: opt.predateur.display().to_string(),
        survie,
        biomes: biomes_eval,
        communication_validee,
        palier1_atteint,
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

    println!("=== ÉPREUVE PALIER 1 ({}) ===", rapport.source);
    println!(
        "  Survie fuite ({} graines, {:.0} s) : candidat {:.1} s (tuées {:.1} %) vs étalon {:.1} s (tuées {:.1} %) → ×{:.2} [{}]",
        opt.graines_fuite,
        opt.duree_fuite,
        rapport.survie.survie_candidat_s,
        rapport.survie.part_tuee_candidat * 100.0,
        rapport.survie.survie_etalon_s,
        rapport.survie.part_tuee_etalon * 100.0,
        rapport.survie.ratio_survie,
        if rapport.survie.survie_validee {
            "OK"
        } else {
            "NON"
        }
    );
    for b in &rapport.biomes {
        println!(
            "  Biome {:<10} (n={:>3}) : CIC={:.3} b [{}] | diff A/B={:.3} ({:.1} pts) [{}] | dir A={:+.3} B={:+.3} [{}] → {}",
            b.nom,
            b.population_observee,
            b.cic_bits,
            if b.cic_valide { "OK" } else { "NON" },
            b.diff_canaux_vecteur,
            b.diff_canaux_pct,
            if b.canaux_differencies { "OK" } else { "NON" },
            b.directionnel_a,
            b.directionnel_b,
            if b.effet_directionnel_net {
                "OK"
            } else {
                "NON"
            },
            if b.palier1_comm_valide {
                "VALIDE"
            } else {
                "en cours"
            }
        );
    }
    println!(
        "Verdict global : {}",
        if rapport.palier1_atteint {
            "PALIER 1 ATTEINT"
        } else {
            "EN COURS"
        }
    );

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::playback::ResultatStimulus;

    fn stimulus(nom: &str, pct: f32, d_att: f32) -> ResultatStimulus {
        ResultatStimulus {
            nom: nom.to_string(),
            ecoute_a: 0.0,
            ecoute_b: 0.0,
            cap_signal: 0.0,
            pct_repondants_total: pct,
            pct_repondants_moteur: pct,
            pct_repondants_niche: 0.0,
            pct_repondants_echo: 0.0,
            delta_vitesse_moy: 0.0,
            delta_attraction_moy: d_att,
            delta_niche_moy: 0.0,
            delta_echo_a_moy: 0.0,
            delta_echo_b_moy: 0.0,
            amplitude_l1_moy: d_att.abs(),
        }
    }

    #[test]
    fn evaluation_communication_valide_palier1_et_rejette_biais_lateral() {
        let valide = ResultatPlaybackBiome {
            nom: "savane".to_string(),
            population_observee: 100,
            pct_emetteurs: 90.0,
            pct_recepteurs: 90.0,
            pct_dialogue: 85.0,
            matrice_emission_contexte: [[0; 5]; 4],
            matrice_reception_action: [[0; 4]; 4],
            im_emission_bits: 0.25,
            im_reception_bits: 0.20,
            cic_bits: 0.34,
            stimuli: vec![
                stimulus("A_gauche", 60.0, -0.06),
                stimulus("A_droite", 60.0, -0.05),
                stimulus("B_gauche", 55.0, 0.07),
                stimulus("B_droite", 55.0, 0.08),
                stimulus("AB_centre", 40.0, 0.0),
            ],
        };
        let ev = evaluer_communication_biome(&valide);
        assert!(ev.cic_valide);
        assert!(ev.canaux_differencies);
        assert!(ev.effet_directionnel_net);
        assert!(ev.palier1_comm_valide);

        // Si gauche et droite ont des signes opposés, c'est un biais latéral non directionnel.
        let mut biaise = valide;
        biaise.stimuli[0].delta_attraction_moy = 0.06;
        biaise.stimuli[1].delta_attraction_moy = -0.06;
        biaise.stimuli[2].delta_attraction_moy = 0.05;
        biaise.stimuli[3].delta_attraction_moy = -0.05;
        let ev_b = evaluer_communication_biome(&biaise);
        assert!(!ev_b.effet_directionnel_net);
        assert!(!ev_b.palier1_comm_valide);
    }
}
