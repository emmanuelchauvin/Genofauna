//! Test causal de *playback* vocal et extraction du dictionnaire des dialectes
//! (étape 13 — éthologie expérimentale inspirée de Cheney & Seyfarth / CIC).
//!
//! Deux volets sur une population évoluée (`population-final.json`) :
//! 1. **Observation contextuelle en écologie réelle** (`duree` secondes simulées) :
//!    enregistre la matrice `P(Signal | Contexte)` (`4 × 5`), `P(Action | Écoute)`
//!    (`4 × 4`) et l'information mutuelle de Shannon `I(S;C)` / `I(R;A)`.
//! 2. **Expérience causale de *playback* contrôlé** : sur chaque créature vivante,
//!    on gèle strictement ses entrées sensorielles et ses états cachés CTRNN, puis
//!    on compare un appel soutenu de `0,5 s` (`15` pas) sous 6 stimuli injectés
//!    (`Silence`, `SigA gauche`, `SigA droite`, `SigB gauche`, `SigB droite`,
//!    `A+B centre`). Toute différence de sortie motrice, de cap (attraction vs
//!    répulsion), d'action niche ou d'écho vocal est **100 % causale** (zéro
//!    confusion par contexte partagé ; contrôle négatif garanti à `0,0 %`).

use std::fs;
use std::path::{Path, PathBuf};

use genofauna_core::creature::Pilote;
use genofauna_core::genome::{EtatInterne, RefNeurone};
use genofauna_core::{ConfigMonde, Genome, Monde};
use serde::Serialize;

use crate::archipel::charger_config_archipel;
use crate::evolution::{lire_entrees, lire_genome};

/// Nombre de pas d'intégration CTRNN d'un appel soutenu lors du playback (`15` pas = `0,5 s`).
const PAS_PLAYBACK: usize = 15;
/// Seuil minimal de variation d'une sortie (`[0 ; 1]`) pour compter un individu comme répondant causal.
const SEUIL_REPONSE_CAUSALE: f32 = 0.03;

/// Options de la commande `genofauna-lab playback`.
pub struct OptionsPlayback {
    pub config: PathBuf,
    pub dossier: Option<PathBuf>,
    pub controle_genomes: Vec<PathBuf>,
    pub duree: f64,
    pub sortie: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResultatStimulus {
    pub nom: String,
    pub ecoute_a: f32,
    pub ecoute_b: f32,
    pub cap_signal: f32,
    pub pct_repondants_total: f32,
    pub pct_repondants_moteur: f32,
    pub pct_repondants_niche: f32,
    pub pct_repondants_echo: f32,
    pub delta_vitesse_moy: f32,
    pub delta_attraction_moy: f32,
    pub delta_niche_moy: f32,
    pub delta_echo_a_moy: f32,
    pub delta_echo_b_moy: f32,
    pub amplitude_l1_moy: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResultatPlaybackBiome {
    pub nom: String,
    pub population_observee: usize,
    pub pct_emetteurs: f32,
    pub pct_recepteurs: f32,
    pub pct_dialogue: f32,
    pub matrice_emission_contexte: [[u64; 5]; 4],
    pub matrice_reception_action: [[u64; 4]; 4],
    pub im_emission_bits: f32,
    pub im_reception_bits: f32,
    pub cic_bits: f32,
    pub stimuli: Vec<ResultatStimulus>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ResultatPlaybackArchipel {
    pub source: String,
    pub duree_observation_s: f64,
    pub pas_playback: usize,
    pub biomes: Vec<ResultatPlaybackBiome>,
}

/// Évalue un cerveau CTRNN (ou feed-forward) pendant `PAS_PLAYBACK` pas avec les
/// entrées sensorielles gelées sauf `(ecoute_a, ecoute_b, cap_signal)`.
fn simuler_cerveau_playback(
    creature: &genofauna_core::Creature,
    cfg: &ConfigMonde,
    base_culture: usize,
    ea: f32,
    eb: f32,
    cap: f32,
) -> Vec<f32> {
    let mut entrees = creature.entrees.clone();
    if base_culture + 2 < entrees.len() {
        entrees[base_culture] = ea;
        entrees[base_culture + 1] = eb;
        entrees[base_culture + 2] = cap;
    }
    if cfg.culture.audition_stereo && base_culture + 6 < entrees.len() {
        let sin_rel = cap.clamp(-1.0, 1.0);
        let gain_g = 0.5 * (1.0 + sin_rel);
        let gain_d = 0.5 * (1.0 - sin_rel);
        entrees[base_culture + 3] = ea * gain_g;
        entrees[base_culture + 4] = ea * gain_d;
        entrees[base_culture + 5] = eb * gain_g;
        entrees[base_culture + 6] = eb * gain_d;
    }
    let mut sorties = vec![0.0f32; creature.commandes.len()];
    let mut caches = creature.etats_caches.clone();
    let mut tampon = Vec::new();
    match &creature.pilote {
        Pilote::Cerveau(cerveau) => {
            if cerveau.est_recurrent() {
                let gain =
                    cfg.cognition
                        .gain_emotionnel(creature.peur, creature.faim, creature.fatigue);
                let dt = cfg.pas_de_temps;
                let alphas: Vec<f32> = creature
                    .genome
                    .neurones_caches
                    .iter()
                    .map(|nc| {
                        if nc.tau > 0.0 {
                            1.0 - (-dt / nc.tau).exp()
                        } else {
                            1.0
                        }
                    })
                    .collect();
                for _ in 0..PAS_PLAYBACK {
                    cerveau.evaluer_ctrnn_module_avec(
                        &entrees,
                        &mut sorties,
                        &mut caches,
                        &alphas,
                        gain,
                        &mut tampon,
                    );
                }
            } else {
                cerveau.evaluer_avec(&entrees, &mut sorties, &mut tampon);
            }
        }
        Pilote::Hasard => {}
    }
    sorties
}

/// Information mutuelle de Shannon (en bits) sur une table de contingence `R × C`.
fn im_bits<const R: usize, const C: usize>(table: &[[u64; C]; R]) -> f32 {
    let mut total = 0u64;
    let mut sr = [0u64; R];
    let mut sc = [0u64; C];
    for r in 0..R {
        for c in 0..C {
            let v = table[r][c];
            total += v;
            sr[r] += v;
            sc[c] += v;
        }
    }
    if total == 0 {
        return 0.0;
    }
    let inv = 1.0 / total as f64;
    let mut im = 0.0f64;
    for r in 0..R {
        if sr[r] == 0 {
            continue;
        }
        let pr = sr[r] as f64 * inv;
        for c in 0..C {
            let v = table[r][c];
            if v == 0 || sc[c] == 0 {
                continue;
            }
            let prc = v as f64 * inv;
            let pc = sc[c] as f64 * inv;
            im += prc * (prc / (pr * pc)).log2();
        }
    }
    im.max(0.0) as f32
}

/// Classe de réponse causale discrète (`0..7`) par rapport au contrôle `Silence`.
fn classe_reponse_causale(d_vit: f32, d_tourne: f32, d_niche: f32, d_echo: f32) -> usize {
    let a_vit = d_vit.abs();
    let a_trn = d_tourne.abs();
    let a_nic = d_niche.abs();
    let a_ech = d_echo.abs();
    let max_d = a_vit.max(a_trn).max(a_nic).max(a_ech);
    if max_d < SEUIL_REPONSE_CAUSALE {
        return 0; // Neutre
    }
    if a_ech >= a_vit && a_ech >= a_trn && a_ech >= a_nic {
        6 // Écho vocal
    } else if a_nic >= a_vit && a_nic >= a_trn {
        5 // Action niche
    } else if a_trn >= a_vit {
        if d_tourne > 0.0 { 3 } else { 4 } // Tourne gauche / droite
    } else if d_vit > 0.0 {
        1 // Accélère / sprint
    } else {
        2 // Freine / gel
    }
}

/// Exécute l'observation contextuelle + le test causal de playback sur un biome.
pub fn analyser_biome_playback(
    nom: &str,
    mut cfg: ConfigMonde,
    population: Vec<(Genome, u32)>,
    duree_s: f64,
) -> Result<ResultatPlaybackBiome, String> {
    cfg.culture.actif = true;
    // Désactive le plancher de réensemencement pour ne juger que la population réelle.
    cfg.evolution.population_min = 0;
    cfg.evolution.carnivores_min = 0;
    cfg.evolution.omnivores_min = 0;

    let (mut monde, _) = Monde::nouveau_avec_population(cfg.clone(), population)
        .map_err(|e| format!("biome « {nom} » : {e}"))?;

    let nb_pas = (duree_s / f64::from(cfg.pas_de_temps)).round().max(30.0) as u64;
    for _ in 0..nb_pas {
        monde.pas();
        if monde.creatures().is_empty() {
            break;
        }
    }

    let stats_proto = monde.stats_proto_langage().clone();
    let creatures = monde.creatures();
    let n = creatures.len();

    let mut nb_em = 0usize;
    let mut nb_rec = 0usize;
    let mut nb_dial = 0usize;
    for c in creatures {
        let em =
            c.genome.cables.iter().any(|cb| {
                cb.actif && matches!(cb.cible, RefNeurone::SignalA | RefNeurone::SignalB)
            });
        let rec = c.genome.cables.iter().any(|cb| {
            cb.actif
                && matches!(
                    cb.source,
                    RefNeurone::Interne {
                        etat: EtatInterne::EcouteA
                            | EtatInterne::EcouteB
                            | EtatInterne::CapSignal
                            | EtatInterne::EcouteAGauche
                            | EtatInterne::EcouteADroite
                            | EtatInterne::EcouteBGauche
                            | EtatInterne::EcouteBDroite,
                    }
                )
        });
        if em {
            nb_em += 1;
        }
        if rec {
            nb_rec += 1;
        }
        if em && rec {
            nb_dial += 1;
        }
    }

    let idx_niche = if cfg.niche.actif {
        Some(2 + usize::from(cfg.social.actif))
    } else {
        None
    };
    let idx_sig_a = 2 + usize::from(cfg.social.actif) + usize::from(cfg.niche.actif);
    let idx_sig_b = idx_sig_a + 1;

    let defs_stimuli: [(&str, f32, f32, f32); 5] = [
        ("A_gauche", 0.85, 0.0, 0.80),
        ("A_droite", 0.85, 0.0, -0.80),
        ("B_gauche", 0.0, 0.85, 0.80),
        ("B_droite", 0.0, 0.85, -0.80),
        ("AB_centre", 0.85, 0.85, 0.0),
    ];

    // Table de contingence CIC : 6 conditions (Silence + 5 stimuli) × 7 classes de réponse.
    let mut table_cic = [[0u64; 7]; 6];
    let mut acc_rep_tot = [0usize; 5];
    let mut acc_rep_mot = [0usize; 5];
    let mut acc_rep_nic = [0usize; 5];
    let mut acc_rep_ech = [0usize; 5];
    let mut sum_vit = [0.0f64; 5];
    let mut sum_att = [0.0f64; 5];
    let mut sum_nic = [0.0f64; 5];
    let mut sum_ea = [0.0f64; 5];
    let mut sum_eb = [0.0f64; 5];
    let mut sum_l1 = [0.0f64; 5];

    let nb_culture_in = cfg.culture.entrees_supplementaires();
    let nb_apres_culture = cfg.memoire_sociale.entrees_supplementaires()
        + cfg.outils.entrees_supplementaires()
        + cfg.memoire_rapide.entrees_supplementaires()
        + cfg.objets_physiques.entrees_supplementaires();
    for c in creatures {
        if c.morte {
            continue;
        }
        let base_culture = c
            .entrees
            .len()
            .saturating_sub(nb_culture_in + nb_apres_culture);
        let base_out = simuler_cerveau_playback(c, &cfg, base_culture, 0.0, 0.0, 0.0);
        // Condition 0 = Silence : par définition delta nul → classe 0 (Neutre).
        table_cic[0][0] += 1;

        let b_g = base_out.first().copied().unwrap_or(0.0);
        let b_d = base_out.get(1).copied().unwrap_or(0.0);
        let b_vit = 0.5 * (b_g + b_d);
        let b_tourne = b_d - b_g; // > 0 : tourne à gauche (CCW, vers CapSignal > 0)
        let b_nic = idx_niche
            .and_then(|k| base_out.get(k).copied())
            .unwrap_or(0.0);
        let b_sa = base_out.get(idx_sig_a).copied().unwrap_or(0.0);
        let b_sb = base_out.get(idx_sig_b).copied().unwrap_or(0.0);

        for (s_idx, &(_, ea, eb, cap)) in defs_stimuli.iter().enumerate() {
            let out = simuler_cerveau_playback(c, &cfg, base_culture, ea, eb, cap);
            let o_g = out.first().copied().unwrap_or(0.0);
            let o_d = out.get(1).copied().unwrap_or(0.0);
            let d_g = o_g - b_g;
            let d_d = o_d - b_d;
            let d_vit = 0.5 * (o_g + o_d) - b_vit;
            let d_tourne = (o_d - o_g) - b_tourne;
            let d_att = if cap > 0.0 {
                d_tourne
            } else if cap < 0.0 {
                -d_tourne
            } else {
                0.0
            };
            let d_nic = idx_niche.and_then(|k| out.get(k).copied()).unwrap_or(0.0) - b_nic;
            let d_sa = out.get(idx_sig_a).copied().unwrap_or(0.0) - b_sa;
            let d_sb = out.get(idx_sig_b).copied().unwrap_or(0.0) - b_sb;
            let l1: f32 = out
                .iter()
                .zip(base_out.iter())
                .map(|(a, b)| (a - b).abs())
                .sum();

            let rep_mot = d_g.abs() >= SEUIL_REPONSE_CAUSALE || d_d.abs() >= SEUIL_REPONSE_CAUSALE;
            let rep_nic = d_nic.abs() >= SEUIL_REPONSE_CAUSALE;
            let rep_ech =
                d_sa.abs() >= SEUIL_REPONSE_CAUSALE || d_sb.abs() >= SEUIL_REPONSE_CAUSALE;
            if rep_mot || rep_nic || rep_ech {
                acc_rep_tot[s_idx] += 1;
            }
            if rep_mot {
                acc_rep_mot[s_idx] += 1;
            }
            if rep_nic {
                acc_rep_nic[s_idx] += 1;
            }
            if rep_ech {
                acc_rep_ech[s_idx] += 1;
            }
            sum_vit[s_idx] += f64::from(d_vit);
            sum_att[s_idx] += f64::from(d_att);
            sum_nic[s_idx] += f64::from(d_nic);
            sum_ea[s_idx] += f64::from(d_sa);
            sum_eb[s_idx] += f64::from(d_sb);
            sum_l1[s_idx] += f64::from(l1);

            let cls = classe_reponse_causale(d_vit, d_tourne, d_nic, d_sa.abs().max(d_sb.abs()));
            table_cic[s_idx + 1][cls] += 1;
        }
    }

    let inv_n = if n > 0 { 1.0 / n as f64 } else { 0.0 };
    let pct = |k: usize| (100.0 * k as f64 * inv_n) as f32;
    let stimuli = defs_stimuli
        .iter()
        .enumerate()
        .map(|(i, &(snom, ea, eb, cap))| ResultatStimulus {
            nom: snom.to_string(),
            ecoute_a: ea,
            ecoute_b: eb,
            cap_signal: cap,
            pct_repondants_total: pct(acc_rep_tot[i]),
            pct_repondants_moteur: pct(acc_rep_mot[i]),
            pct_repondants_niche: pct(acc_rep_nic[i]),
            pct_repondants_echo: pct(acc_rep_ech[i]),
            delta_vitesse_moy: (sum_vit[i] * inv_n) as f32,
            delta_attraction_moy: (sum_att[i] * inv_n) as f32,
            delta_niche_moy: (sum_nic[i] * inv_n) as f32,
            delta_echo_a_moy: (sum_ea[i] * inv_n) as f32,
            delta_echo_b_moy: (sum_eb[i] * inv_n) as f32,
            amplitude_l1_moy: (sum_l1[i] * inv_n) as f32,
        })
        .collect();

    Ok(ResultatPlaybackBiome {
        nom: nom.to_string(),
        population_observee: n,
        pct_emetteurs: pct(nb_em),
        pct_recepteurs: pct(nb_rec),
        pct_dialogue: pct(nb_dial),
        matrice_emission_contexte: stats_proto.emission_contexte,
        matrice_reception_action: stats_proto.reception_action,
        im_emission_bits: stats_proto.information_mutuelle_emission_bits(),
        im_reception_bits: stats_proto.information_mutuelle_reception_bits(),
        cic_bits: im_bits(&table_cic),
        stimuli,
    })
}

pub(crate) fn charger_population_dossier_ilot(
    dir_ilot: &Path,
) -> Result<Vec<(Genome, u32)>, String> {
    for nom in ["population-final.json", "population-checkpoint.json"] {
        let p = dir_ilot.join(nom);
        if p.exists() {
            let entrees = lire_entrees(&p)?;
            if entrees.is_empty() {
                return Err(format!("{} est vide", p.display()));
            }
            return Ok(entrees.into_iter().map(|e| (e.genome, 1)).collect());
        }
    }
    Err(format!(
        "aucun population-final.json ni population-checkpoint.json dans {}",
        dir_ilot.display()
    ))
}

/// Point d'entrée CLI de `genofauna-lab playback`.
pub fn commande_playback(opt: &OptionsPlayback) -> Result<(), String> {
    let archipel_cfg = charger_config_archipel(&opt.config)?;
    let mut biomes = Vec::new();
    let source_label: String;

    if !opt.controle_genomes.is_empty() {
        source_label = format!("controle_negatif ({} génomes)", opt.controle_genomes.len());
        let mut pop = Vec::new();
        for chemin in &opt.controle_genomes {
            let g = lire_genome(chemin)?;
            pop.push((g, 25));
        }
        let premier = archipel_cfg
            .ilots
            .first()
            .ok_or_else(|| "l'archipel ne contient aucun îlot".to_string())?;
        let res = analyser_biome_playback("controle_12b", premier.config.clone(), pop, opt.duree)?;
        biomes.push(res);
    } else {
        let dossier = opt.dossier.as_ref().ok_or_else(|| {
            "fournir --dossier <run_dir> ou --controle-genomes <g1.json>...".to_string()
        })?;
        source_label = dossier.display().to_string();
        for ilot in &archipel_cfg.ilots {
            let dir_ilot = dossier.join(&ilot.nom);
            if !dir_ilot.exists() {
                continue;
            }
            let pop = charger_population_dossier_ilot(&dir_ilot)?;
            let res = analyser_biome_playback(&ilot.nom, ilot.config.clone(), pop, opt.duree)?;
            biomes.push(res);
        }
        if biomes.is_empty() {
            return Err(format!(
                "aucun sous-dossier d'îlot trouvé dans {}",
                dossier.display()
            ));
        }
    }

    let resultat = ResultatPlaybackArchipel {
        source: source_label,
        duree_observation_s: opt.duree,
        pas_playback: PAS_PLAYBACK,
        biomes,
    };

    if let Some(parent) = opt.sortie.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|e| format!("impossible de créer {} : {e}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(&resultat)
        .map_err(|e| format!("erreur sérialisation JSON : {e}"))?;
    fs::write(&opt.sortie, json)
        .map_err(|e| format!("impossible d'écrire {} : {e}", opt.sortie.display()))?;

    println!(
        "=== TEST CAUSAL DE PLAYBACK VOCAL ({}, obs={:.0}s, appel={} pas) ===",
        resultat.source, resultat.duree_observation_s, resultat.pas_playback
    );
    for b in &resultat.biomes {
        println!(
            "\n[{}] n={} | ém={:.1}% réc={:.1}% dial={:.1}% | I(S;C)={:.3} b | I(R;A)={:.3} b | CIC causal={:.3} b",
            b.nom,
            b.population_observee,
            b.pct_emetteurs,
            b.pct_recepteurs,
            b.pct_dialogue,
            b.im_emission_bits,
            b.im_reception_bits,
            b.cic_bits
        );
        for s in &b.stimuli {
            println!(
                "  {:9} | rép={:5.1}% (mot={:4.1}% nic={:4.1}% écho={:4.1}%) | Δvit={:+.3} | Δatt={:+.3} | Δnic={:+.3} | ΔA={:+.3} ΔB={:+.3} | L1={:.3}",
                s.nom,
                s.pct_repondants_total,
                s.pct_repondants_moteur,
                s.pct_repondants_niche,
                s.pct_repondants_echo,
                s.delta_vitesse_moy,
                s.delta_attraction_moy,
                s.delta_niche_moy,
                s.delta_echo_a_moy,
                s.delta_echo_b_moy,
                s.amplitude_l1_moy
            );
        }
    }
    println!("\nRésultats écrits dans : {}", opt.sortie.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use genofauna_core::genome::{CableGene, Cote};

    #[test]
    fn playback_controle_negatif_donne_zero_et_cable_vocal_donne_effet_causal() {
        let mut cfg = ConfigMonde {
            graine: 13_999,
            largeur: 80.0,
            hauteur: 80.0,
            energie_totale_max: 20_000.0,
            debit_nourriture: 0.0,
            granules_initiales: 0,
            ..Default::default()
        };
        cfg.predation.actif = true;
        cfg.vie_interieure.actif = true;
        cfg.social.actif = true;
        cfg.niche.actif = true;
        cfg.culture.actif = true;

        // 1. Contrôle négatif : génome sans aucun câble d'écoute → 0 % et 0 bit CIC.
        let g_sourd = Genome::immobile(&cfg.creatures);
        let res_sourd =
            analyser_biome_playback("sourd", cfg.clone(), vec![(g_sourd, 5)], 1.0).unwrap();
        assert_eq!(res_sourd.cic_bits, 0.0);
        assert!(
            res_sourd
                .stimuli
                .iter()
                .all(|s| s.pct_repondants_total == 0.0)
        );

        // 2. Génome avec câble EcouteA -> MotD (tourne à gauche / accélère sur SignalA).
        let mut g_ecoute = Genome::immobile(&cfg.creatures);
        g_ecoute.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::EcouteA,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: 1.2,
            actif: true,
        });
        let res_ec = analyser_biome_playback("ecoute", cfg, vec![(g_ecoute, 5)], 1.0).unwrap();
        assert!(
            res_ec.cic_bits > 0.1,
            "CIC doit être > 0 (eu {})",
            res_ec.cic_bits
        );
        let stim_a = res_ec.stimuli.iter().find(|s| s.nom == "A_gauche").unwrap();
        assert!(
            stim_a.pct_repondants_moteur > 99.0 && stim_a.delta_vitesse_moy > 0.1,
            "SignalA doit déclencher une réaction motrice causale ({stim_a:?})"
        );
        let stim_b = res_ec.stimuli.iter().find(|s| s.nom == "B_gauche").unwrap();
        assert_eq!(
            stim_b.pct_repondants_total, 0.0,
            "SignalB ne doit pas activer un circuit câblé uniquement sur EcouteA"
        );
    }

    #[test]
    fn playback_stereo_permet_fuite_a_et_ralliement_b_sans_neurone_cache() {
        use crate::palier1::{NiveauPalier1, evaluer_communication_biome};
        use genofauna_core::genome::{CableGene, Cote};

        let mut cfg = ConfigMonde::default();
        cfg.culture.actif = true;
        cfg.culture.audition_stereo = true;
        cfg.vie_interieure.actif = true;
        cfg.vie_interieure.memoire_recurrente = true;

        // 4 câbles directs (2 paires bilatérales) sans aucun neurone caché :
        // SigA = fuite (oreille -> moteur du même côté) ; SigB = ralliement (croisé).
        let mut g = Genome::immobile(&cfg.creatures);
        g.biais_sorties = [0.2, 0.2];
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::EcouteAGauche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 1.0,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::EcouteADroite,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: 1.0,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::EcouteBGauche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: 1.0,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::EcouteBDroite,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 1.0,
            actif: true,
        });

        // Sans câble d'émission (100 % muet), la réception stéréo fonctionne mais
        // ne peut plus valider Palier 1 (durcissement 19f : pct_emetteurs > 0).
        let res_muet =
            analyser_biome_playback("stereo_muet", cfg.clone(), vec![(g.clone(), 8)], 1.0).unwrap();
        let ev_muet = evaluer_communication_biome(&res_muet);
        assert!(
            ev_muet.directionnel_a < -0.10,
            "A doit repousser ({ev_muet:?})"
        );
        assert!(
            ev_muet.directionnel_b > 0.10,
            "B doit attirer ({ev_muet:?})"
        );
        assert!(!ev_muet.emetteur_actif);
        assert!(
            !ev_muet.palier1_comm_valide,
            "un génome 100 % muet ne doit plus valider Palier 1 ({ev_muet:?})"
        );

        // Avec un câble d'émission actif (Peur -> SignalA), le vrai 2-canaux P1b valide.
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::Peur,
            },
            cible: RefNeurone::SignalA,
            poids: 1.5,
            actif: true,
        });
        let res = analyser_biome_playback("stereo", cfg, vec![(g, 8)], 1.0).unwrap();
        let ev = evaluer_communication_biome(&res);
        assert!(ev.emetteur_actif);
        assert!(
            ev.palier1_comm_valide,
            "un câblage stéréo direct A=fuite / B=ralliement émetteur doit valider Palier 1 ({ev:?})"
        );
        assert_eq!(ev.niveau_p1, NiveauPalier1::P1b);
        assert!(ev.directionnel_a < -0.10, "A doit repousser ({ev:?})");
        assert!(ev.directionnel_b > 0.10, "B doit attirer ({ev:?})");
    }

    #[test]
    fn playback_localise_culture_exactement_avec_substrat_v2_actif() {
        use genofauna_core::genome::{CableGene, Cote, EtatInterne, RefNeurone};
        let mut cfg = ConfigMonde {
            largeur: 80.0,
            hauteur: 80.0,
            ..Default::default()
        };
        cfg.creatures.nombre = 0;
        cfg.culture.actif = true;
        cfg.culture.audition_stereo = true;
        cfg.culture.spectre_vocal_actif = true;
        cfg.culture.observation_comportementale = true;
        // Active les modules situés APRÈS `culture` dans `creature.entrees`.
        cfg.memoire_rapide.actif = true;
        cfg.outils.actif = true;
        cfg.objets_physiques.actif = true;

        let mut g = Genome::immobile(&cfg.creatures);
        g.biais_sorties = [0.2, 0.2];
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::EcouteBGauche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: 1.5,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::EcouteBDroite,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 1.5,
            actif: true,
        });

        let b = analyser_biome_playback("v2_culture", cfg, vec![(g, 8)], 2.0)
            .expect("playback V2 doit réussir");
        assert!(
            b.cic_bits > 0.20,
            "avec V2 actif, l'audition stéréo doit encore recevoir le stimulus, obtenu CIC={:.3}",
            b.cic_bits
        );
    }
}
