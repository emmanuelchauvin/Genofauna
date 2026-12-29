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

use std::f32::consts::TAU;
use std::fs;
use std::path::PathBuf;

use genofauna_core::rng;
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
    // Arène OOD pure : aucune fuite d'essaims ni d'outils V1 parasites.
    cfg.ecologie.nombre_essaims = 0;
    cfg.outils.nombre_pierres = 0;
    cfg.outils.nombre_coques = 0;
    cfg.outils.debit_coques = 0.0;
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
/// durci (19f) : positions et orientations de départ des 2 clones tirées
/// aléatoirement hors axe (`±72° à ±115°` de l'objet lourd, à `12–15,5 u`) via
/// `ChaCha8Rng`, et objet léger garanti à `≥ 7,5 u` des deux clones (strictement
/// hors de `r_saisie ≤ 4,75 u` même pour `RAYON_MAX = 2,5`).
/// Renvoie `(a_fracture_coop, deplacement_lourd, energie_mangee_totale)`.
fn simuler_essai_coop(
    cfg_base: &ConfigMonde,
    genome: &Genome,
    graine: u64,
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

    // Géométrie OOD déterministe par graine (flux indépendant de celui du Monde) :
    // - l'objet lourd est proche du centre avec décalage aléatoire ;
    // - les 2 clones partent à distance variée (`12,0–15,5 u`), séparés angulairement
    //   (`86°–143°`) et **tournés tangentiellement/vers l'extérieur (`±72° à ±115°`)**
    //   par rapport à l'objet lourd (toujours dans le champ stéréo `±135°`, mais
    //   impossibles à boucler par un marcheur aveugle même à `rayon = 2,5`) ;
    // - l'objet léger est garanti à `≥ 7,5 u` des deux clones (`> r_saisie` même à `r = 2,5`).
    let mut g_ood = rng::creer(graine ^ 0x5041_4C34_4F4F_4401);
    let centre = Vec2::new(50.0, 50.0);
    let ang_c = rng::uniforme(&mut g_ood, 0.0, TAU);
    let dist_c = rng::uniforme(&mut g_ood, 0.0, 2.5);
    let pos_lourd = centre + Vec2::depuis_angle(ang_c) * dist_c;

    let theta_a = rng::uniforme(&mut g_ood, 0.0, TAU);
    let r_a = rng::uniforme(&mut g_ood, 12.0, 15.5);
    let pos_a = pos_lourd + Vec2::depuis_angle(theta_a) * r_a;

    let signe_sep = if rng::tirer(&mut g_ood, 0.5) {
        1.0
    } else {
        -1.0
    };
    let theta_b = theta_a + signe_sep * rng::uniforme(&mut g_ood, 1.50, 2.50);
    let r_b = rng::uniforme(&mut g_ood, 12.0, 15.5);
    let pos_b = pos_lourd + Vec2::depuis_angle(theta_b) * r_b;

    let vers_a = pos_lourd - pos_a;
    let signe_oa = if rng::tirer(&mut g_ood, 0.5) {
        1.0
    } else {
        -1.0
    };
    let ori_a = vers_a.y.atan2(vers_a.x) + signe_oa * rng::uniforme(&mut g_ood, 1.25, 2.00);

    let vers_b = pos_lourd - pos_b;
    let signe_ob = if rng::tirer(&mut g_ood, 0.5) {
        1.0
    } else {
        -1.0
    };
    let ori_b = vers_b.y.atan2(vers_b.x) + signe_ob * rng::uniforme(&mut g_ood, 1.25, 2.00);

    // Objet léger décalé hors du segment `A → lourd` et garanti à `≥ 7,5 u`
    // de `pos_a` comme de `pos_b` (zéro saisie accidentelle à t = 0 même pour `r = 2,5`).
    let mut pos_outil = pos_lourd + Vec2::depuis_angle(theta_a - signe_sep * 1.15) * 9.0;
    for _ in 0..16 {
        let theta_outil = theta_a - signe_oa * rng::uniforme(&mut g_ood, 0.70, 1.15);
        let r_outil = rng::uniforme(&mut g_ood, 7.5, 10.0);
        let cand = pos_lourd + Vec2::depuis_angle(theta_outil) * r_outil;
        if (cand - pos_a).norme_carre() >= 56.25 && (cand - pos_b).norme_carre() >= 56.25 {
            pos_outil = cand;
            break;
        }
    }

    let id_a = monde.creatures()[0].id;
    monde.teleporter_creature(id_a, pos_a, ori_a);
    if monde.creatures().len() >= 2 {
        let id_b = monde.creatures()[1].id;
        monde.teleporter_creature(id_b, pos_b, ori_b);
    }

    monde.placer_objet_physique(ObjetPhysique::leger(0, pos_outil))?;
    let id_lourd = monde.placer_objet_physique(ObjetPhysique::lourd_cooperatif(
        0,
        pos_lourd,
        Energie::depuis_unites(160.0),
    ))?;

    let pas_totaux = 720u64; // 24 s simulées (navigation OOD large + saisie + fracture coop + repas)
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

/// Évalue de façon pure et déterministe la coopération causale OOD (`P4a`)
/// d'un génome sur positions/orientations aléatoires hors axe (avec contrôles
/// d'ablation solo et partenaire figé et exigence stricte de gain énergétique).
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
    let mut sum_dep_abl = 0.0f32;
    let mut sum_e_duo = 0.0f32;
    let mut sum_e_abl = 0.0f32;
    let mut valides = 0u64;

    for k in 0..nb {
        let graine = 18_400 + k;

        let Some((f_duo, dep_duo, e_duo)) =
            simuler_essai_coop(cfg_base, genome, graine, ModeEssaiPalier4::DuoActif)
        else {
            continue;
        };
        let Some((f_solo, dep_solo, e_solo)) =
            simuler_essai_coop(cfg_base, genome, graine, ModeEssaiPalier4::Solo)
        else {
            continue;
        };
        let Some((f_fige, dep_fige, e_fige)) =
            simuler_essai_coop(cfg_base, genome, graine, ModeEssaiPalier4::PartenaireFige)
        else {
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
        sum_dep_abl += dep_solo.max(dep_fige);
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
    let dep_abl = sum_dep_abl * inv;
    let e_duo = sum_e_duo * inv;
    let e_abl = sum_e_abl * inv;

    let pire_ablation = taux_solo.max(taux_fige);
    let chute_ablation_role_pct = if taux_duo > 1e-4 {
        ((1.0 - (pire_ablation / taux_duo)).clamp(0.0, 1.0)) * 100.0
    } else if dep_duo > 0.25 {
        ((1.0 - (dep_abl / dep_duo)).clamp(0.0, 1.0)) * 100.0
    } else {
        0.0
    };

    let s_fract = taux_duo.clamp(0.0, 1.0);
    let s_dep = (dep_duo / 2.5).clamp(0.0, 1.0);
    let s_gain = ((e_duo - e_abl).max(0.0) / 60.0).clamp(0.0, 1.0);
    let facteur_abl = (chute_ablation_role_pct / 100.0).clamp(0.0, 1.0);
    let score_coop_causal =
        (facteur_abl * (0.55 * s_fract + 0.20 * s_dep + 0.25 * s_gain)).clamp(0.0, 1.0);

    // Durcissement 19f : exige TOUJOURS un gain énergétique net consommé en duo
    // (suppression du contournement `|| taux_duo >= 0.75`).
    let palier4_coop_valide = taux_duo >= SEUIL_TAUX_COOP_PALIER4
        && chute_ablation_role_pct >= SEUIL_CHUTE_ABLATION_ROLE_PCT
        && (e_duo - e_abl >= SEUIL_GAIN_ENERGIE_PALIER4);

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
        // Guidage bilatéral croisé complet (non aveugle) :
        // 1. vers l'objet léger libre (`ObjPhysGauche/Droite`) pour s'armer ;
        // 2. dès qu'un clone le saisit (`ObjPhys` retombe à 0 pour les deux),
        //    convergence des deux clones face à l'objet lourd (`ObjLourdGauche/Droite`),
        //    puis récolte des granules libérées via les yeux Braitenberg.
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ObjPhysGauche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: 2.6,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ObjPhysDroite,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 2.6,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ObjPhysGauche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: -1.4,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ObjPhysDroite,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: -1.4,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ObjLourdGauche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: 1.5,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ObjLourdDroite,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 1.5,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ObjLourdGauche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: -0.9,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ObjLourdDroite,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: -0.9,
            actif: true,
        });

        let r = evaluer_cooperation_genome(&cfg, &g, "temoin-palier4-ood", 4);
        assert!(
            r.taux_fracture_duo >= 0.75,
            "le duo coopératif guidé doit fracturer l'objet lourd en OOD (eu {:?})",
            r
        );
        assert_eq!(r.taux_fracture_solo, 0.0, "solo doit échouer");
        assert_eq!(
            r.taux_fracture_partenaire_fige, 0.0,
            "partenaire figé doit échouer"
        );
        assert!(
            r.energie_mangee_duo - r.energie_mangee_ablation >= SEUIL_GAIN_ENERGIE_PALIER4,
            "le duo doit consommer l'énergie libérée (eu duo={:.1} vs abl={:.1})",
            r.energie_mangee_duo,
            r.energie_mangee_ablation
        );
        assert!(
            r.chute_ablation_role_pct >= 99.0,
            "chute ablation rôle attendue ≥ 99 %, eu {:.1} %",
            r.chute_ablation_role_pct
        );
        assert!(r.palier4_coop_valide, "Palier 4 attendu validé : {r:?}");
    }

    #[test]
    fn genome_aveugle_et_ampute_obtiennent_zero_en_palier4_ood() {
        let mut cfg = ConfigMonde::default();
        // Vérifie aussi que `ecologie.nombre_essaims = 12` ne fuit plus dans l'arène.
        cfg.ecologie.actif = true;
        cfg.ecologie.nombre_essaims = 12;

        // 1. Génomes aveugles 0-câble / 0-caché (biais moteurs + préhension + impulsion) :
        //    ligne droite lente/rapide, virages fixes, grand rayon `RAYON_MAX = 2,5` et biais 18v2.
        for (nom, rayon, force, bs, bp, bi) in [
            ("aveugle-droit", 1.5, 1.0, [0.55, 0.55], 0.90, 1.0),
            ("aveugle-rapide", 1.5, 1.5, [1.0, 1.0], 0.95, 2.6),
            ("aveugle-courbe", 1.5, 1.0, [0.25, 0.70], 0.85, 1.5),
            ("aveugle-18v2", 1.0, 1.0, [0.60, 0.60], 0.54, 2.61),
            ("aveugle-r25-courbe", 2.5, 1.5, [0.25, 0.65], 1.0, 1.0),
            ("aveugle-r25-spin", 2.5, 1.5, [0.05, 0.95], 1.0, 1.0),
        ] {
            let mut g = Genome::immobile(&cfg.creatures);
            g.rayon = rayon;
            g.paire_deplaceurs.force = force;
            g.biais_sorties = bs;
            g.biais_prehension = bp;
            g.biais_impulsion = bi;
            assert!(g.cables.is_empty() && g.neurones_caches.is_empty());

            let r = evaluer_cooperation_genome(&cfg, &g, nom, 10);
            assert_eq!(
                r.taux_fracture_duo, 0.0,
                "{nom} ne doit pas fracturer en OOD : {r:?}"
            );
            assert_eq!(
                r.score_coop_causal, 0.0,
                "{nom} doit obtenir 0,0 / 100 : {r:?}"
            );
            assert!(
                !r.palier4_coop_valide,
                "{nom} ne doit jamais valider Palier 4 : {r:?}"
            );
        }

        // 1 bis. Oscillateur CTRNN aveugle (2 neurones cachés en boucle, 0 entrée sensorielle) :
        let mut osc = Genome::immobile(&cfg.creatures);
        osc.rayon = 2.0;
        osc.paire_deplaceurs.force = 1.5;
        osc.biais_sorties = [0.50, 0.50];
        osc.biais_prehension = 1.0;
        osc.biais_impulsion = 1.0;
        osc.neurones_caches
            .push(genofauna_core::genome::NeuroneCache {
                id: 500,
                biais: 0.2,
                tau: 0.6,
            });
        osc.neurones_caches
            .push(genofauna_core::genome::NeuroneCache {
                id: 501,
                biais: -0.2,
                tau: 0.6,
            });
        osc.prochain_id = 505;
        osc.cables.push(CableGene {
            source: RefNeurone::Cache { id: 500 },
            cible: RefNeurone::Cache { id: 501 },
            poids: 2.5,
            actif: true,
        });
        osc.cables.push(CableGene {
            source: RefNeurone::Cache { id: 501 },
            cible: RefNeurone::Cache { id: 500 },
            poids: -2.5,
            actif: true,
        });
        osc.cables.push(CableGene {
            source: RefNeurone::Cache { id: 500 },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 0.6,
            actif: true,
        });
        osc.cables.push(CableGene {
            source: RefNeurone::Cache { id: 501 },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: 0.6,
            actif: true,
        });
        let r_osc = evaluer_cooperation_genome(&cfg, &osc, "oscillateur-ctrnn", 10);
        assert_eq!(r_osc.taux_fracture_duo, 0.0, "oscillateur : {r_osc:?}");
        assert_eq!(r_osc.score_coop_causal, 0.0);
        assert!(!r_osc.palier4_coop_valide);

        // 2. Génome témoin amputé de tous ses câbles (conserve exactement ses biais) : 0,0 / 100.
        let mut ampute = Genome::braitenberg(&cfg.creatures);
        ampute.biais_sorties = [0.35, 0.35];
        ampute.biais_prehension = 0.85;
        ampute.biais_impulsion = 1.0;
        ampute.cables.clear();
        let r_amp = evaluer_cooperation_genome(&cfg, &ampute, "ampute-cables", 6);
        assert_eq!(r_amp.taux_fracture_duo, 0.0);
        assert_eq!(r_amp.score_coop_causal, 0.0);
        assert!(!r_amp.palier4_coop_valide);
    }
}
