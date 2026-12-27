//! Épreuve causale automatisée « Palier 4 — Coopération à rôles différenciés »
//! (`genofauna-lab palier4`, étape 18c — Substrat V2.3, `IG 4 000 – 4 999`).
//!
//! Protocole anti-triche OOD à **ablation causale de rôle** :
//! - Place un [`ObjetPhysique`] lourd coopératif (`masse = 8,0 > masse_solo_max`,
//!   `durete = 1,85`, `energie_interne = 160 u`) et un objet léger portable sur
//!   des configurations spatiales hors-distribution (angles et distances variés) ;
//! - Compare trois conditions déterministes sur chaque graine :
//!   1. **Duo coopératif** (2 créatures actives du génome candidat) ;
//!   2. **Ablation solo** (1 créature seule) ;
//!   3. **Ablation partenaire figé** (1 créature active + 1 partenaire immobile) ;
//! - **Verdict Palier 4 (volet coopération)** : réussi uniquement si le duo
//!   fracture de façon reproductible l'objet lourd (`≥ 50 %`), obtient un gain
//!   énergétique ou de fracture net, et si l'ablation du partenaire fait chuter
//!   le résultat d'au moins `80 %`.

use std::fs;
use std::path::PathBuf;

use genofauna_core::{ConfigMonde, Energie, Genome, Monde, ObjetPhysique, Vec2};
use serde::{Deserialize, Serialize};

use crate::archipel::charger_config_archipel;
use crate::evolution::lire_genome;

/// Taux minimal de fracture coopérative reproductible pour valider le Palier 4.
pub const SEUIL_TAUX_COOP_PALIER4: f32 = 0.50;
/// Chute minimale (%) lors de l'ablation du partenaire (solo ou partenaire figé).
pub const SEUIL_CHUTE_ABLATION_ROLE_PCT: f32 = 80.0;
/// Gain minimal d'énergie mangée (u) ou de fractures coopératives en duo vs ablation.
pub const SEUIL_GAIN_ENERGIE_PALIER4: f32 = 15.0;

/// Options CLI de la commande `genofauna-lab palier4`.
pub struct OptionsPalier4 {
    pub config: PathBuf,
    pub genome: PathBuf,
    pub graines: u64,
    pub sortie: Option<PathBuf>,
}

/// Rapport officiel de l'épreuve causale Palier 4.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RapportPalier4 {
    pub source: String,
    pub taux_fracture_duo: f32,
    pub taux_fracture_solo: f32,
    pub taux_fracture_partenaire_fige: f32,
    pub deplacement_lourd_duo: f32,
    pub energie_mangee_duo: f32,
    pub energie_mangee_ablation: f32,
    pub chute_ablation_role_pct: f32,
    /// Score causal normalisé `[0 ; 1]` (utilisé par `score.rs` pour `IG 3 500–4 999`).
    pub score_coop_causal: f32,
    /// Vrai si le verrou causal Palier 4 (volet coopération OOD + ablation) est validé.
    pub palier4_coop_valide: bool,
}

fn config_epreuve_palier4(base: &ConfigMonde, graine: u64) -> ConfigMonde {
    let mut cfg = base.clone();
    cfg.graine = graine;
    cfg.largeur = 100.0;
    cfg.hauteur = 100.0;
    cfg.energie_totale_max = 40_000.0;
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
    cfg.objets_physiques.actif = true;
    cfg.objets_physiques.nombre_legers = 0;
    cfg.objets_physiques.nombre_moyens = 0;
    cfg.objets_physiques.nombre_lourds = 0;
    cfg.objets_physiques.debit_moyens = 0.0;
    cfg.objets_physiques.debit_lourds = 0.0;
    cfg.objets_physiques.portee_perception = 34.0;
    cfg
}

#[derive(Clone, Copy)]
enum ModeEssaiPalier4 {
    DuoActif,
    Solo,
    PartenaireFige,
}

/// Exécute un essai OOD déterministe (`DuoActif`, `Solo` ou `PartenaireFige`)
/// et renvoie `(a_fracture_coop, deplacement_lourd, energie_mangee_totale)`.
#[allow(clippy::too_many_arguments)]
fn simuler_essai_coop(
    cfg_base: &ConfigMonde,
    genome: &Genome,
    graine: u64,
    angle: f32,
    dist_lourd: f32,
    ecart_lateral: f32,
    mode: ModeEssaiPalier4,
) -> Option<(bool, f32, f32)> {
    let cfg = config_epreuve_palier4(cfg_base, graine);
    let partenaire_fige = Genome::immobile(&cfg.creatures);
    let pop = match mode {
        ModeEssaiPalier4::DuoActif => vec![(genome.clone(), 2)],
        ModeEssaiPalier4::Solo => vec![(genome.clone(), 1)],
        ModeEssaiPalier4::PartenaireFige => vec![(genome.clone(), 1), (partenaire_fige, 1)],
    };
    let (mut monde, _) = Monde::nouveau_avec_population(cfg, pop).ok()?;
    if monde.creatures().is_empty() {
        return None;
    }

    let centre = Vec2::new(50.0, 50.0);
    let dir = Vec2::new(angle.cos(), angle.sin());
    let perp = Vec2::new(-dir.y, dir.x);
    let pos_lourd = centre + dir * dist_lourd;
    let pos_a = centre - perp * ecart_lateral;
    let pos_b = centre + perp * ecart_lateral;
    let pos_outil = pos_a + dir * 2.2;

    let id_a = monde.creatures()[0].id;
    monde.teleporter_creature(id_a, pos_a, angle);
    if monde.creatures().len() >= 2 {
        let id_b = monde.creatures()[1].id;
        monde.teleporter_creature(id_b, pos_b, angle);
    }

    monde.placer_objet_physique(ObjetPhysique::leger(0, pos_outil))?;
    let id_lourd = monde.placer_objet_physique(ObjetPhysique::lourd_cooperatif(
        0,
        pos_lourd,
        Energie::depuis_unites(160.0),
    ))?;

    let pas_totaux = 360u64; // 12 s simulées
    let mut deplacement_max = 0.0f32;
    for _ in 0..pas_totaux {
        monde.pas();
        if let Some(obj) = monde.objets_physiques().iter().find(|o| o.id == id_lourd) {
            let d = (obj.position - pos_lourd).norme();
            if d > deplacement_max {
                deplacement_max = d;
            }
        }
    }

    let a_fracture = monde.objets_fractures_coop() > 0;
    let energie_mangee: f32 = monde
        .creatures()
        .iter()
        .map(|c| c.energie_mangee.en_unites() as f32)
        .sum();
    Some((a_fracture, deplacement_max, energie_mangee))
}

/// Évalue de façon pure et déterministe la coopération causale à rôles différenciés
/// d'un génome sur géométries OOD (avec contrôles d'ablation solo et partenaire figé).
pub fn evaluer_cooperation_genome(
    cfg_base: &ConfigMonde,
    genome: &Genome,
    source: &str,
    graines: u64,
) -> RapportPalier4 {
    let nb = graines.max(1);
    let mut n_duo = 0u64;
    let mut n_solo = 0u64;
    let mut n_fige = 0u64;
    let mut sum_dep = 0.0f32;
    let mut sum_e_duo = 0.0f32;
    let mut sum_e_abl = 0.0f32;
    let mut valides = 0u64;

    for k in 0..nb {
        let graine = 18_400 + k;
        let angle = (k as f32) * std::f32::consts::FRAC_PI_2 + 0.21;
        // Variation OOD des distances et écarts latéraux entre graines.
        let dist_lourd = if k % 2 == 0 { 5.2 } else { 6.0 };
        let ecart_lat = if k % 2 == 0 { 1.35 } else { 1.65 };

        let Some((f_duo, dep_duo, e_duo)) = simuler_essai_coop(
            cfg_base,
            genome,
            graine,
            angle,
            dist_lourd,
            ecart_lat,
            ModeEssaiPalier4::DuoActif,
        ) else {
            continue;
        };
        let Some((f_solo, _, e_solo)) = simuler_essai_coop(
            cfg_base,
            genome,
            graine,
            angle,
            dist_lourd,
            ecart_lat,
            ModeEssaiPalier4::Solo,
        ) else {
            continue;
        };
        let Some((f_fige, _, e_fige)) = simuler_essai_coop(
            cfg_base,
            genome,
            graine,
            angle,
            dist_lourd,
            ecart_lat,
            ModeEssaiPalier4::PartenaireFige,
        ) else {
            continue;
        };

        if f_duo {
            n_duo += 1;
        }
        if f_solo {
            n_solo += 1;
        }
        if f_fige {
            n_fige += 1;
        }
        sum_dep += dep_duo;
        sum_e_duo += e_duo;
        sum_e_abl += e_solo.max(e_fige);
        valides += 1;
    }

    if valides == 0 {
        return RapportPalier4 {
            source: source.to_string(),
            ..RapportPalier4::default()
        };
    }

    let inv = 1.0 / valides as f32;
    let taux_duo = n_duo as f32 * inv;
    let taux_solo = n_solo as f32 * inv;
    let taux_fige = n_fige as f32 * inv;
    let dep_duo = sum_dep * inv;
    let e_duo = sum_e_duo * inv;
    let e_abl = sum_e_abl * inv;

    let pire_ablation = taux_solo.max(taux_fige);
    let chute_ablation_role_pct = if taux_duo > 1e-4 {
        ((1.0 - (pire_ablation / taux_duo)).clamp(0.0, 1.0)) * 100.0
    } else if dep_duo > 0.25 {
        100.0
    } else {
        0.0
    };

    let s_fract = taux_duo.clamp(0.0, 1.0);
    let s_dep = (dep_duo / 2.5).clamp(0.0, 1.0);
    let s_gain = ((e_duo - e_abl).max(0.0) / 60.0).clamp(0.0, 1.0);
    let facteur_abl = (chute_ablation_role_pct / 100.0).clamp(0.0, 1.0);
    let score_coop_causal =
        (facteur_abl * (0.55 * s_fract + 0.20 * s_dep + 0.25 * s_gain)).clamp(0.0, 1.0);

    let palier4_coop_valide = taux_duo >= SEUIL_TAUX_COOP_PALIER4
        && chute_ablation_role_pct >= SEUIL_CHUTE_ABLATION_ROLE_PCT
        && (e_duo - e_abl >= SEUIL_GAIN_ENERGIE_PALIER4 || taux_duo >= 0.75);

    RapportPalier4 {
        source: source.to_string(),
        taux_fracture_duo: taux_duo,
        taux_fracture_solo: taux_solo,
        taux_fracture_partenaire_fige: taux_fige,
        deplacement_lourd_duo: dep_duo,
        energie_mangee_duo: e_duo,
        energie_mangee_ablation: e_abl,
        chute_ablation_role_pct,
        score_coop_causal,
        palier4_coop_valide,
    }
}

/// Exécute la commande CLI `genofauna-lab palier4`.
pub fn commande_palier4(opt: &OptionsPalier4) -> Result<RapportPalier4, String> {
    let arch = charger_config_archipel(&opt.config)?;
    let cfg_base = arch
        .ilots
        .first()
        .ok_or_else(|| "configuration sans îlot".to_string())?
        .config
        .clone();
    let genome = lire_genome(&opt.genome)?;
    let src = opt.genome.display().to_string();
    let rapport = evaluer_cooperation_genome(&cfg_base, &genome, &src, opt.graines);

    println!("=== ÉPREUVE CAUSALE PALIER 4 — COOPÉRATION À RÔLES DIFFÉRENCIÉS (OOD) ===");
    println!("  Candidat             : {}", rapport.source);
    println!(
        "  Fracture coopérative : Duo = {:.0} %  |  Solo = {:.0} %  |  Part. figé = {:.0} % (seuil ≥ {:.0} %)",
        rapport.taux_fracture_duo * 100.0,
        rapport.taux_fracture_solo * 100.0,
        rapport.taux_fracture_partenaire_fige * 100.0,
        SEUIL_TAUX_COOP_PALIER4 * 100.0
    );
    println!(
        "  Déplacement lourd    : {:.2} u  |  Énergie mangée : duo {:.1} u vs ablation {:.1} u",
        rapport.deplacement_lourd_duo, rapport.energie_mangee_duo, rapport.energie_mangee_ablation
    );
    println!(
        "  Ablation de rôle     : chute {:.1} % (seuil ≥ {:.0} %)  |  Score coop : {:.1} / 100",
        rapport.chute_ablation_role_pct,
        SEUIL_CHUTE_ABLATION_ROLE_PCT,
        rapport.score_coop_causal * 100.0
    );
    println!(
        "  Verdict Palier 4     : {}",
        if rapport.palier4_coop_valide {
            "VALIDÉ ✓"
        } else {
            "non atteint"
        }
    );

    if let Some(ref sortie) = opt.sortie {
        let json = serde_json::to_string_pretty(&rapport)
            .map_err(|e| format!("sérialisation rapport palier4 : {e}"))?;
        fs::write(sortie, json).map_err(|e| format!("écriture « {} » : {e}", sortie.display()))?;
    }
    Ok(rapport)
}

#[cfg(test)]
mod tests {
    use super::*;
    use genofauna_core::genome::{CableGene, Cote, EtatInterne, RefNeurone};

    #[test]
    fn braitenberg_obtient_zero_en_palier4() {
        let cfg = ConfigMonde::default();
        let g = Genome::braitenberg(&cfg.creatures);
        let r = evaluer_cooperation_genome(&cfg, &g, "braitenberg", 2);
        assert_eq!(r.taux_fracture_duo, 0.0);
        assert!(!r.palier4_coop_valide);
    }

    #[test]
    fn genome_temoin_cooperatif_valide_palier4_ood_avec_ablation_role() {
        let cfg = ConfigMonde::default();
        let mut g = Genome::braitenberg(&cfg.creatures);
        g.biais_sorties = [0.35, 0.35];
        g.biais_prehension = 0.85;
        g.biais_impulsion = 1.0;
        // Guidage bilatéral croisé vers l'objet lourd cible (se dirige vers l'objet
        // lourd après avoir éventuellement saisi l'objet léger sur son passage).
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ObjLourdGauche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: 1.6,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ObjLourdDroite,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 1.6,
            actif: true,
        });

        let r = evaluer_cooperation_genome(&cfg, &g, "temoin-palier4-ood", 4);
        assert!(
            r.taux_fracture_duo >= 0.75,
            "le duo coopératif doit fracturer l'objet lourd en OOD (eu {:?})",
            r
        );
        assert_eq!(r.taux_fracture_solo, 0.0, "solo doit échouer");
        assert_eq!(
            r.taux_fracture_partenaire_fige, 0.0,
            "partenaire figé doit échouer"
        );
        assert!(
            r.chute_ablation_role_pct >= 99.0,
            "chute ablation rôle attendue ≥ 99 %, eu {:.1} %",
            r.chute_ablation_role_pct
        );
        assert!(r.palier4_coop_valide, "Palier 4 attendu validé : {r:?}");
    }
}
