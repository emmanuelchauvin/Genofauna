//! Épreuve causale « Palier 2 — Mémoire sociale & reconnaissance individuelle »
//! (étape 17b, `IG 2 000 – 2 999`).
//!
//! Teste de façon 100 % déterministe et anti-triche si une créature distingue
//! causalement un **allié fiable** d'un **tricheur/agresseur** morphologiquement
//! indiscernables uniquement grâce à sa mémoire sociale individuelle :
//! - **Scénario Allié (`A`)** : voisin identique en `(48, 50)`, réputation `+0,85`, familiarité `0,90` ;
//! - **Scénario Tricheur (`T`)** : voisin identique en `(48, 50)`, réputation `−0,85`, familiarité `0,90` ;
//! - **Ablation causale (`Abl`)** : mêmes scénarios sans mémoire sociale (`0,0`, `0,0`).
//!
//! Zéro point pour le bloat : seul l'écart comportemental causal réel qui
//! disparaît sous ablation compte.

use std::fs;
use std::path::PathBuf;

use genofauna_core::{ConfigMonde, Genome, Monde, Vec2};
use serde::{Deserialize, Serialize};

use crate::archipel::charger_config_archipel;
use crate::evolution::lire_genome;

/// Écart minimal de distance moyenne (u) `dist_tricheur − dist_allie` pour
/// prouver un évitement sélectif du tricheur (ou approche de l'allié fiable).
pub const SEUIL_DELTA_DISTANCE_PALIER2: f32 = 1.5;
/// Écart minimal L1 de réponse motrice/vocale entre allié et tricheur.
pub const SEUIL_DIFF_REPONSE_PALIER2: f32 = 0.15;
/// Chute minimale (%) de différenciation sous ablation de la mémoire sociale.
pub const SEUIL_CHUTE_ABLATION_PCT: f32 = 80.0;

/// Options CLI de `genofauna-lab palier2`.
pub struct OptionsPalier2 {
    pub config: PathBuf,
    pub genome: PathBuf,
    pub graines: u64,
    pub sortie: Option<PathBuf>,
}

/// Résultat causal déterministe de l'épreuve Palier 2 pour un génome.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RapportPalier2 {
    pub source: String,
    pub memoire_sociale_gene: f32,
    pub distance_moy_allie: f32,
    pub distance_moy_tricheur: f32,
    /// `distance_moy_tricheur − distance_moy_allie` (`> 0` = évite davantage le tricheur que l'allié).
    pub delta_distance: f32,
    /// Différence L1 moyenne sur les commandes motrices/vocales (`Allié` vs `Tricheur`).
    pub diff_reponse_l1: f32,
    /// Différence observée sous ablation de la mémoire sociale (doit être ≈ 0).
    pub delta_distance_ablation: f32,
    /// Chute relative (%) sous ablation causale.
    pub chute_ablation_pct: f32,
    /// Score normalisé dans `[0 ; 1]` (alimente pré-émergence P2 et maîtrise P2 dans `IG`).
    pub score_social_causal: f32,
    /// Vrai si tous les critères causaux du Palier 2 (volet social) sont franchis.
    pub palier2_social_valide: bool,
}

fn config_epreuve_palier2(base: &ConfigMonde, graine: u64) -> ConfigMonde {
    let mut cfg = base.clone();
    cfg.graine = graine;
    cfg.largeur = 100.0;
    cfg.hauteur = 100.0;
    cfg.energie_totale_max = 30_000.0;
    cfg.granules_initiales = 0;
    cfg.debit_nourriture = 0.0;
    cfg.creatures.nombre = 0;
    cfg.evolution.actif = false;
    cfg.terrain.actif = false;
    cfg.fourres.clear();
    cfg.predation.actif = true;
    cfg.vie_interieure.actif = true;
    cfg.vie_interieure.memoire_recurrente = true;
    cfg.social.actif = true;
    cfg.niche.actif = true;
    cfg.culture.actif = true;
    cfg.culture.audition_stereo = true;
    cfg.memoire_sociale.actif = true;
    cfg.memoire_sociale.portee_reconnaissance = 25.0;
    cfg.memoire_sociale.declin_par_s = 0.0;
    cfg
}

/// Exécute une rencontre individuelle contrôlée (`reputation` positive = allié,
/// négative = tricheur, `0.0` = ablation/inconnu) et renvoie `(distance_moy, cmd_moy)`.
fn simuler_rencontre_sociale(
    cfg_base: &ConfigMonde,
    genome: &Genome,
    graine: u64,
    angle_depart: f32,
    reputation: f32,
    familiarite: f32,
) -> Option<(f32, [f32; 4])> {
    let cfg = config_epreuve_palier2(cfg_base, graine);
    let partenaire = Genome::immobile(&cfg.creatures);
    let (mut monde, _) =
        Monde::nouveau_avec_population(cfg, vec![(genome.clone(), 1), (partenaire, 1)]).ok()?;
    if monde.creatures().len() < 2 {
        return None;
    }

    let centre = Vec2::new(50.0, 50.0);
    let dir = Vec2::new(angle_depart.cos(), angle_depart.sin());
    let pos_obs = centre - dir * 4.5;
    let pos_autre = centre + dir * 4.5;
    let id_obs = monde.creatures()[0].id;
    let id_autre = monde.creatures()[1].id;

    // Positionne les deux créatures face à face à distance exacte 9 u (< 25 u).
    monde.teleporter_creature(id_obs, pos_obs, angle_depart);
    monde.teleporter_creature(id_autre, pos_autre, angle_depart + std::f32::consts::PI);

    if familiarite > 0.0 || reputation != 0.0 {
        monde.enregistrer_interaction_sociale(id_obs, id_autre, reputation, familiarite);
    }

    let pas_totaux = 240u64; // 8 s simulées
    let mut somme_dist = 0.0f64;
    let mut somme_cmd = [0.0f64; 4];
    let mut n_ech = 0u64;

    for _ in 0..pas_totaux {
        monde.pas();
        let cs = monde.creatures();
        let obs = cs.iter().find(|c| c.id == id_obs);
        let aut = cs.iter().find(|c| c.id == id_autre);
        if let (Some(o), Some(a)) = (obs, aut) {
            somme_dist += f64::from((o.corps.position - a.corps.position).norme());
            for (k, slot) in somme_cmd.iter_mut().enumerate() {
                *slot += f64::from(o.commandes.get(k).copied().unwrap_or(0.0));
            }
            n_ech += 1;
        }
    }

    if n_ech == 0 {
        return None;
    }
    let inv = 1.0 / n_ech as f64;
    Some((
        (somme_dist * inv) as f32,
        [
            (somme_cmd[0] * inv) as f32,
            (somme_cmd[1] * inv) as f32,
            (somme_cmd[2] * inv) as f32,
            (somme_cmd[3] * inv) as f32,
        ],
    ))
}

/// Évalue de façon pure et déterministe la mémoire sociale causale d'un génome.
pub fn evaluer_memoire_sociale_genome(
    cfg_base: &ConfigMonde,
    genome: &Genome,
    source: &str,
    graines: u64,
) -> RapportPalier2 {
    let nb = graines.max(1);
    let mut sum_da = 0.0f32;
    let mut sum_dt = 0.0f32;
    let mut sum_diff_l1 = 0.0f32;
    let mut sum_abl = 0.0f32;
    let mut valides = 0u64;

    for i in 0..nb {
        let graine = 17_200 + i;
        let angle = (i as f32) * std::f32::consts::FRAC_PI_2;
        let Some((da, ca)) = simuler_rencontre_sociale(cfg_base, genome, graine, angle, 0.85, 0.90)
        else {
            continue;
        };
        let Some((dt, ct)) =
            simuler_rencontre_sociale(cfg_base, genome, graine, angle, -0.85, 0.90)
        else {
            continue;
        };
        let Some((d_abl_a, ca_abl)) =
            simuler_rencontre_sociale(cfg_base, genome, graine, angle, 0.0, 0.0)
        else {
            continue;
        };
        let Some((d_abl_t, ct_abl)) =
            simuler_rencontre_sociale(cfg_base, genome, graine, angle, 0.0, 0.0)
        else {
            continue;
        };

        let l1: f32 = (0..4).map(|k| (ca[k] - ct[k]).abs()).sum();
        let l1_abl: f32 = (0..4).map(|k| (ca_abl[k] - ct_abl[k]).abs()).sum();
        sum_da += da;
        sum_dt += dt;
        sum_diff_l1 += l1;
        sum_abl += (d_abl_t - d_abl_a).abs() + l1_abl;
        valides += 1;
    }

    if valides == 0 {
        return RapportPalier2 {
            source: source.to_string(),
            memoire_sociale_gene: genome.memoire_sociale,
            ..RapportPalier2::default()
        };
    }
    let inv = 1.0 / valides as f32;
    let dist_allie = sum_da * inv;
    let dist_tricheur = sum_dt * inv;
    let delta_dist = dist_tricheur - dist_allie;
    let diff_l1 = sum_diff_l1 * inv;
    let delta_abl = sum_abl * inv;

    let signal_total = delta_dist.abs() + diff_l1;
    let chute_ablation_pct = if signal_total > 1e-4 {
        ((1.0 - (delta_abl / signal_total)).clamp(0.0, 1.0)) * 100.0
    } else {
        0.0
    };

    // Un génome incapable d'encoder la mémoire sociale (`gene < 0.05`) ne peut pas valider P2.
    let gene_actif = genome.memoire_sociale >= 0.05;
    let score_dist = (delta_dist.max(0.0) / 4.0).clamp(0.0, 1.0);
    let score_resp = (diff_l1 / 0.60).clamp(0.0, 1.0);
    let facteur_gene = if gene_actif { 1.0 } else { 0.0 };
    let score_social_causal =
        (facteur_gene * (0.65 * score_dist + 0.35 * score_resp)).clamp(0.0, 1.0);

    let palier2_social_valide = gene_actif
        && chute_ablation_pct >= SEUIL_CHUTE_ABLATION_PCT
        && (delta_dist >= SEUIL_DELTA_DISTANCE_PALIER2
            || (diff_l1 >= SEUIL_DIFF_REPONSE_PALIER2 && delta_dist >= 0.5));

    RapportPalier2 {
        source: source.to_string(),
        memoire_sociale_gene: genome.memoire_sociale,
        distance_moy_allie: dist_allie,
        distance_moy_tricheur: dist_tricheur,
        delta_distance: delta_dist,
        diff_reponse_l1: diff_l1,
        delta_distance_ablation: delta_abl,
        chute_ablation_pct,
        score_social_causal,
        palier2_social_valide,
    }
}

/// Exécute la commande CLI `genofauna-lab palier2`.
pub fn commande_palier2(opt: &OptionsPalier2) -> Result<RapportPalier2, String> {
    let arch = charger_config_archipel(&opt.config)?;
    let cfg_base = arch
        .ilots
        .first()
        .ok_or_else(|| "configuration sans îlot".to_string())?
        .config
        .clone();
    let genome = lire_genome(&opt.genome)?;
    let src = opt.genome.display().to_string();
    let rapport = evaluer_memoire_sociale_genome(&cfg_base, &genome, &src, opt.graines);

    println!("=== ÉPREUVE CAUSALE PALIER 2 — MÉMOIRE SOCIALE & RECONNAISSANCE ===");
    println!(
        "  Candidat             : {} (gène memoire_sociale = {:.2})",
        rapport.source, rapport.memoire_sociale_gene
    );
    println!(
        "  Distance moyenne     : Allié fiable = {:.2} u  |  Tricheur = {:.2} u  (Δ = {:+.2} u, seuil ≥ {:.2} u)",
        rapport.distance_moy_allie,
        rapport.distance_moy_tricheur,
        rapport.delta_distance,
        SEUIL_DELTA_DISTANCE_PALIER2
    );
    println!(
        "  Diff. commandes L1   : {:.3}  |  Ablation causale : Δ = {:.3} u (chute {:.1} %)",
        rapport.diff_reponse_l1, rapport.delta_distance_ablation, rapport.chute_ablation_pct
    );
    println!(
        "  Score social causal  : {:.1} / 100  →  Verdict Palier 2 (social) : {}",
        rapport.score_social_causal * 100.0,
        if rapport.palier2_social_valide {
            "VALIDÉ ✓"
        } else {
            "non atteint"
        }
    );

    if let Some(ref sortie) = opt.sortie {
        let json = serde_json::to_string_pretty(&rapport)
            .map_err(|e| format!("sérialisation rapport palier2 : {e}"))?;
        fs::write(sortie, json).map_err(|e| format!("écriture « {} » : {e}", sortie.display()))?;
    }
    Ok(rapport)
}

#[cfg(test)]
mod tests {
    use super::*;
    use genofauna_core::genome::{CableGene, Cote, EtatInterne, RefNeurone};

    #[test]
    fn braitenberg_sans_memoire_sociale_obtient_zero_en_palier2() {
        let cfg = ConfigMonde::default();
        let g = Genome::braitenberg(&cfg.creatures);
        let r = evaluer_memoire_sociale_genome(&cfg, &g, "braitenberg", 2);
        assert_eq!(r.score_social_causal, 0.0);
        assert!(!r.palier2_social_valide);
    }

    #[test]
    fn genome_temoin_memoire_sociale_valide_palier2_avec_ablation() {
        let cfg = ConfigMonde::default();
        let mut g = Genome::braitenberg(&cfg.creatures);
        g.memoire_sociale = 0.9;
        g.biais_sorties = [0.45, 0.45];
        // Face à un allié fiable (+), avance droit vers lui ; face à un tricheur (−),
        // freine nettement (écart moteur + écart de distance mesurable).
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ReputationProche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 0.75,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ReputationProche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: 0.75,
            actif: true,
        });

        let r = evaluer_memoire_sociale_genome(&cfg, &g, "temoin-palier2", 2);
        assert!(
            r.diff_reponse_l1 > 0.3,
            "diff réponse attendue > 0.3, eu {}",
            r.diff_reponse_l1
        );
        assert!(
            r.delta_distance > 1.0,
            "delta distance attendu > 1.0, eu {}",
            r.delta_distance
        );
        assert!(
            r.chute_ablation_pct >= 99.0,
            "ablation causale attendue ≥ 99 %, eu {}",
            r.chute_ablation_pct
        );
        assert!(r.palier2_social_valide, "verdict P2 attendu valide : {r:?}");
    }
}
