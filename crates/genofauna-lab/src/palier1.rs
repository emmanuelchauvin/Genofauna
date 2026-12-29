//! Épreuve automatisée « Palier 1 » (étape 14a).
//!
//! Évalue objectivement une population évoluée (ou un génome candidat) face à
//! l'étalon conçu à la main (`genomes/etalon-palier1.json`) sur les deux volets
//! fixés dans `docs/ROADMAP.md` :
//! 1. **Survie écologique** : duel indirect `fuite` face au prédateur de
//!    référence (`survie_candidat ≥ survie_etalon`).
//! 2. **Communication causale (playback)** dans au moins un biome :
//!    - émetteur actif (`pct_emetteurs > 0`, interdit les génomes 100 % muets) ;
//!    - `CIC causal ≥ 0,30 bit` ;
//!    - différenciation causale prouvée entre `SigA` et `SigB` (`P1a` mono-canal
//!      stéréo vs `P1b` vrai 2-canaux où `SigA` et `SigB` provoquent chacun une
//!      réponse causale active distincte) ;
//!    - effet directionnel bilatéral cohérent via `CapSignal` (`≥ 0,03`).

use std::fs;
use std::path::PathBuf;

use genofauna_core::Genome;
use genofauna_core::genome::Classe;
use serde::{Deserialize, Serialize};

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
/// Taux minimal de répondants causaux (%) sur un canal pour le considérer actif (`P1b`).
pub const SEUIL_REPONSE_CANAL_ACTIF_PCT: f32 = 10.0;
/// Amplitude L1 moyenne minimale sur un canal pour le considérer actif (`P1b`).
pub const SEUIL_AMPLITUDE_CANAL_ACTIF: f32 = 0.03;

/// Distinction fine entre communication mono-canal stéréo (`P1a`) et vrai
/// protocole bi-canal (`P1b`, où `SigA` et `SigB` déclenchent chacun une réponse
/// causale active distincte), exigée par le durcissement 19f.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NiveauPalier1 {
    #[default]
    Aucun,
    /// Communication causale stéréo avec émetteur actif (`pct_emetteurs > 0`),
    /// mais un seul des deux canaux (`SigA` ou `SigB`) provoque une réponse active.
    P1a,
    /// Vrai protocole 2-canaux (`SigA ≠ SigB`) : émetteur actif ET réponses
    /// causales actives distinctes sur `SigA` comme sur `SigB`.
    P1b,
}

impl NiveauPalier1 {
    /// Étiquette courte pour les journaux CLI.
    pub fn etiquette(self) -> &'static str {
        match self {
            Self::Aucun => "non",
            Self::P1a => "P1a",
            Self::P1b => "P1b",
        }
    }
}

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
    /// Part (%) de la population dotée d'au moins un câble actif vers `SignalA` ou `SignalB`.
    pub pct_emetteurs: f32,
    /// Vrai si au moins une créature observée est émettrice (`pct_emetteurs > 0`).
    pub emetteur_actif: bool,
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
    /// Vrai si `SigA` ET `SigB` provoquent chacun une réponse causale active distincte (`P1b`).
    pub deux_canaux_actifs: bool,
    /// Sous-niveau atteint : `Aucun`, `P1a` (mono-canal stéréo) ou `P1b` (vrai 2-canaux).
    pub niveau_p1: NiveauPalier1,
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

    let (dir_a, dir_b, diff_vecteur, diff_pct, canal_a_actif, canal_b_actif) =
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
            let amp_a = 0.5 * (ag.amplitude_l1_moy + ad.amplitude_l1_moy);
            let amp_b = 0.5 * (bg.amplitude_l1_moy + bd.amplitude_l1_moy);
            let a_ok =
                pct_a >= SEUIL_REPONSE_CANAL_ACTIF_PCT && amp_a >= SEUIL_AMPLITUDE_CANAL_ACTIF;
            let b_ok =
                pct_b >= SEUIL_REPONSE_CANAL_ACTIF_PCT && amp_b >= SEUIL_AMPLITUDE_CANAL_ACTIF;
            (da, db, dv, (pct_a - pct_b).abs(), a_ok, b_ok)
        } else {
            (0.0, 0.0, 0.0, 0.0, false, false)
        };

    // Un génome 100 % muet (`pct_emetteurs <= 0`) ne peut pas valider la communication
    // du Palier 1 (durcissement 19f : il faut émettre ET réagir causalement).
    let emetteur_actif = b.pct_emetteurs > 0.0;
    let cic_valide = b.cic_bits >= SEUIL_CIC_PALIER1_BITS;
    let canaux_differencies =
        diff_vecteur >= SEUIL_DIFF_VECTEUR_AB || diff_pct >= SEUIL_DIFF_PCT_AB;
    let effet_directionnel_net =
        dir_a.abs() >= SEUIL_DIRECTIONNEL_CAP || dir_b.abs() >= SEUIL_DIRECTIONNEL_CAP;
    let deux_canaux_actifs =
        canal_a_actif && canal_b_actif && diff_vecteur >= SEUIL_DIFF_VECTEUR_AB;
    let palier1_comm_valide =
        emetteur_actif && cic_valide && canaux_differencies && effet_directionnel_net;
    let niveau_p1 = if !palier1_comm_valide {
        NiveauPalier1::Aucun
    } else if deux_canaux_actifs {
        NiveauPalier1::P1b
    } else {
        NiveauPalier1::P1a
    };

    EvaluationCommunicationBiome {
        nom: b.nom.clone(),
        population_observee: b.population_observee,
        pct_emetteurs: b.pct_emetteurs,
        emetteur_actif,
        cic_bits: b.cic_bits,
        cic_valide,
        diff_canaux_vecteur: diff_vecteur,
        diff_canaux_pct: diff_pct,
        canaux_differencies,
        directionnel_a: dir_a,
        directionnel_b: dir_b,
        effet_directionnel_net,
        deux_canaux_actifs,
        niveau_p1,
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
            "  Biome {:<10} (n={:>3}, ém={:>4.0}% [{}]) : CIC={:.3} b [{}] | diff A/B={:.3} ({:.1} pts) [{}] | dir A={:+.3} B={:+.3} [{}] → {}",
            b.nom,
            b.population_observee,
            b.pct_emetteurs,
            if b.emetteur_actif { "OK" } else { "MUET" },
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
                format!("VALIDE ({})", b.niveau_p1.etiquette())
            } else {
                "en cours".to_string()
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
        assert!(ev.emetteur_actif);
        assert!(ev.cic_valide);
        assert!(ev.canaux_differencies);
        assert!(ev.effet_directionnel_net);
        assert!(ev.deux_canaux_actifs);
        assert_eq!(ev.niveau_p1, NiveauPalier1::P1b);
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
        assert_eq!(ev_b.niveau_p1, NiveauPalier1::Aucun);
    }

    #[test]
    fn evaluation_communication_rejette_muet_et_distingue_p1a_vs_p1b() {
        // 1. Génome 100 % muet (`pct_emetteurs = 0`) : ne peut jamais valider Palier 1.
        let muet = ResultatPlaybackBiome {
            nom: "savane".to_string(),
            population_observee: 25,
            pct_emetteurs: 0.0,
            pct_recepteurs: 100.0,
            pct_dialogue: 0.0,
            matrice_emission_contexte: [[0; 5]; 4],
            matrice_reception_action: [[0; 4]; 4],
            im_emission_bits: 0.0,
            im_reception_bits: 0.0,
            cic_bits: 0.90,
            stimuli: vec![
                stimulus("A_gauche", 60.0, -0.08),
                stimulus("A_droite", 60.0, -0.08),
                stimulus("B_gauche", 60.0, 0.09),
                stimulus("B_droite", 60.0, 0.09),
                stimulus("AB_centre", 40.0, 0.0),
            ],
        };
        let ev_muet = evaluer_communication_biome(&muet);
        assert!(!ev_muet.emetteur_actif);
        assert!(!ev_muet.palier1_comm_valide);
        assert_eq!(ev_muet.niveau_p1, NiveauPalier1::Aucun);

        // 2. Mono-canal stéréo (`P1a`) : émetteur actif, mais seul SigB provoque une réponse.
        let mono = ResultatPlaybackBiome {
            pct_emetteurs: 100.0,
            stimuli: vec![
                stimulus("A_gauche", 0.0, 0.0),
                stimulus("A_droite", 0.0, 0.0),
                stimulus("B_gauche", 95.0, -0.09),
                stimulus("B_droite", 95.0, -0.09),
                stimulus("AB_centre", 95.0, 0.0),
            ],
            ..muet
        };
        let ev_mono = evaluer_communication_biome(&mono);
        assert!(ev_mono.emetteur_actif);
        assert!(ev_mono.palier1_comm_valide);
        assert!(!ev_mono.deux_canaux_actifs);
        assert_eq!(ev_mono.niveau_p1, NiveauPalier1::P1a);
    }
}
