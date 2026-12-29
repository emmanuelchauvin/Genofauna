//! Épreuve causale « Palier 3 — Manipulation d'objets & outils simples »
//! (étape 17c, `IG 3 000 – 3 999`).
//!
//! Teste de façon 100 % déterministe et anti-triche si une créature utilise
//! reproductiblement une **pierre neutre** pour briser une **coque dure**
//! inaccessible à mains nues et consommer l'énergie libérée :
//! - **Scénario Avec pierre (`Avec`)** : 1 créature, 1 pierre libre, 1 coque
//!   dure (`45 u`) dans une arène sans nourriture libre (4 orientations variées) ;
//! - **Contrôle Sans pierre (`Sans`, ablation causale)** : même arène sans
//!   aucune pierre → aucune énergie ne doit pouvoir être récoltée.
//!
//! Zéro point pour le bloat : seul le gain énergétique causal réel attribuable
//! à l'usage de l'outil compte.

use std::f32::consts::TAU;
use std::fs;
use std::path::PathBuf;

use genofauna_core::rng;
use genofauna_core::{ConfigMonde, Energie, Genome, Monde, ObjetPhysique, Vec2};
use serde::{Deserialize, Serialize};

use crate::archipel::charger_config_archipel;
use crate::evolution::lire_genome;

/// Taux minimal de cassage de coques dures (sur les graines testées) pour
/// valider le Palier 3.
pub const SEUIL_TAUX_CASSAGE_PALIER3: f32 = 0.50;
/// Énergie moyenne minimale (unités) consommée grâce à l'outil.
pub const SEUIL_ENERGIE_OUTIL_PALIER3: f32 = 15.0;

/// Options CLI de `genofauna-lab palier3`.
pub struct OptionsPalier3 {
    pub config: PathBuf,
    pub genome: PathBuf,
    pub graines: u64,
    pub sortie: Option<PathBuf>,
}

/// Résultat causal déterministe de l'épreuve Palier 3 pour un génome.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RapportPalier3 {
    pub source: String,
    /// Fraction des essais où la créature a saisi et transporté la pierre (`[0 ; 1]`).
    pub taux_saisie: f32,
    /// Fraction des essais où la coque dure a été cassée à l'aide de la pierre (`[0 ; 1]`).
    pub taux_cassage: f32,
    /// Énergie moyenne (unités) consommée dans le scénario Avec pierre.
    pub energie_gagnee_avec: f32,
    /// Énergie moyenne (unités) consommée dans le contrôle Sans pierre (doit être `0,0`).
    pub energie_gagnee_sans: f32,
    /// Gain net causal d'énergie attribuable à l'outil (`avec − sans`).
    pub gain_net_outil: f32,
    /// Score normalisé dans `[0 ; 1]` (alimente pré-émergence P3 et maîtrise P3 dans `IG`).
    pub score_outil_causal: f32,
    /// Vrai si tous les critères causaux du Palier 3 (volet outil) sont franchis.
    pub palier3_outil_valide: bool,
    /// Vrai si l'évaluation retenue a été menée sur la physique unifiée V2.3
    /// (`ObjetPhysique` : objet léger + objet moyen énergétique) plutôt que V1 `[outils]`.
    #[serde(default)]
    pub mode_v23: bool,
}

fn config_epreuve_palier3(base: &ConfigMonde, graine: u64) -> ConfigMonde {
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
    // Arène OOD pure : aucune fuite d'essaims ni d'objets physiques parasites.
    cfg.ecologie.nombre_essaims = 0;
    cfg.objets_physiques.nombre_legers = 0;
    cfg.objets_physiques.nombre_moyens = 0;
    cfg.objets_physiques.nombre_lourds = 0;
    cfg.objets_physiques.debit_moyens = 0.0;
    cfg.objets_physiques.debit_lourds = 0.0;
    cfg.predation.actif = true;
    cfg.vie_interieure.actif = true;
    cfg.vie_interieure.memoire_recurrente = true;
    cfg.social.actif = true;
    cfg.niche.actif = true;
    cfg.culture.actif = true;
    cfg.culture.audition_stereo = true;
    cfg.memoire_sociale.actif = true;
    cfg.outils.actif = true;
    cfg.outils.nombre_pierres = 0;
    cfg.outils.nombre_coques = 0;
    cfg.outils.debit_coques = 0.0;
    cfg.outils.portee_perception = 30.0;
    cfg
}

/// Exécute un essai déterministe d'usage d'outil (`avec_pierre = true` ou
/// contrôle d'ablation `avec_pierre = false`) et renvoie `(a_saisi, a_casse, energie_mangee)`.
#[allow(clippy::too_many_arguments)]
fn simuler_essai_outil(
    cfg_base: &ConfigMonde,
    genome: &Genome,
    graine: u64,
    angle: f32,
    decalage_pierre_rad: f32,
    dist_pierre: f32,
    dist_coque: f32,
    avec_pierre: bool,
) -> Option<(bool, bool, f32)> {
    let cfg = config_epreuve_palier3(cfg_base, graine);
    let (mut monde, _) = Monde::nouveau_avec_population(cfg, vec![(genome.clone(), 1)]).ok()?;
    if monde.creatures().is_empty() {
        return None;
    }

    let id_c = monde.creatures()[0].id;
    let depart = Vec2::new(50.0, 50.0);
    monde.teleporter_creature(id_c, depart, angle);

    if avec_pierre {
        let ang_p = angle + decalage_pierre_rad;
        let pos_p = Vec2::new(
            depart.x + ang_p.cos() * dist_pierre,
            depart.y + ang_p.sin() * dist_pierre,
        );
        monde.placer_objet_outil(pos_p);
    }
    let ang_coq = angle - decalage_pierre_rad * 0.55;
    let pos_coq = Vec2::new(
        depart.x + ang_coq.cos() * dist_coque,
        depart.y + ang_coq.sin() * dist_coque,
    );
    monde.placer_coque_dure(pos_coq, Energie::depuis_unites(45.0));

    let pas_totaux = 360u64; // 12 s simulées
    let mut a_saisi = false;
    for _ in 0..pas_totaux {
        monde.pas();
        if let Some(c) = monde.creatures().iter().find(|c| c.id == id_c) {
            if c.objet_porte.is_some() {
                a_saisi = true;
            }
        } else {
            break;
        }
    }

    let a_casse = monde.coques_cassees() > 0;
    let energie_mangee = monde
        .creatures()
        .iter()
        .find(|c| c.id == id_c)
        .map_or(0.0, |c| c.energie_mangee.en_unites() as f32);

    Some((a_saisi, a_casse, energie_mangee))
}

fn config_epreuve_palier3_v23(base: &ConfigMonde, graine: u64) -> ConfigMonde {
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
    // Arène OOD pure V2.3 : aucune fuite d'essaims ni d'outils V1 au sol
    // (on préserve `outils.actif` de `base` uniquement pour ne pas rejeter
    // l'instanciation d'un génome historique ayant encore un câble V1).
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

/// Exécute un essai déterministe d'usage d'outil sur la physique unifiée V2.3
/// (`ObjetPhysique::leger` + `ObjetPhysique::moyen_energetique` à `durete = 0,85`,
/// infracturable à mains nues `impact ≤ 0,65`) durci en OOD (19f) :
/// - positions/angles continus tirés par `ChaCha8Rng` par graine (zéro arc fixe) ;
/// - objet léger placé à `7,5–9,0 u` (`> r_saisie = 4,75 u` même pour `RAYON_MAX = 2,5`)
///   désaxé de `±37°..57°`, et cible énergétique du côté opposé (`13,5–16,0 u`,
///   toujours dans le cône stéréo `±135°` depuis l'objet léger) ;
/// - obstacle bloquant ancré inerte (0 énergie, infracturable) sur l'axe frontal
///   empêchant toute trajectoire aveugle en ligne droite.
#[allow(clippy::too_many_arguments)]
fn simuler_essai_outil_v23(
    cfg_base: &ConfigMonde,
    genome: &Genome,
    graine: u64,
    angle: f32,
    decalage_pierre_rad: f32,
    decalage_cible_rad: f32,
    dist_pierre: f32,
    dist_cible: f32,
    dist_obstacle: f32,
    avec_objet_leger: bool,
) -> Option<(bool, bool, f32)> {
    let cfg = config_epreuve_palier3_v23(cfg_base, graine);
    let e_moy = cfg.objets_physiques.energie_objet_moyen.max(60.0);
    let (mut monde, _) = Monde::nouveau_avec_population(cfg, vec![(genome.clone(), 1)]).ok()?;
    if monde.creatures().is_empty() {
        return None;
    }

    let id_c = monde.creatures()[0].id;
    let depart = Vec2::new(50.0, 50.0);
    monde.teleporter_creature(id_c, depart, angle);

    // Obstacle bloquant ancré inerte placé à mi-chemin sur le segment direct
    // `départ → cible` : bloque physiquement toute ruée directe vers la cible,
    // tout en laissant un couloir 100 % dégagé à toute créature qui contourne
    // d'abord vers l'objet léger (du côté opposé) avant de frapper la cible.
    let ang_cib = angle + decalage_cible_rad;
    let pos_cib = Vec2::new(
        depart.x + ang_cib.cos() * dist_cible,
        depart.y + ang_cib.sin() * dist_cible,
    );
    let pos_obstacle = Vec2::new(
        depart.x + ang_cib.cos() * dist_obstacle,
        depart.y + ang_cib.sin() * dist_obstacle,
    );
    let mut obstacle = ObjetPhysique::leger(0, pos_obstacle);
    obstacle.rayon = 1.35;
    obstacle.masse = 1.8;
    obstacle.durete = 5.0;
    obstacle.ancre = true;
    obstacle.bloquant = true;
    monde.placer_objet_physique(obstacle);

    if avec_objet_leger {
        let ang_p = angle + decalage_pierre_rad;
        let pos_p = Vec2::new(
            depart.x + ang_p.cos() * dist_pierre,
            depart.y + ang_p.sin() * dist_pierre,
        );
        monde.placer_objet_physique(ObjetPhysique::leger(0, pos_p));
    }
    monde.placer_objet_physique(ObjetPhysique::moyen_energetique(
        0,
        pos_cib,
        Energie::depuis_unites(e_moy),
    ));

    let pas_totaux = 660u64; // 22 s simulées (contournement OOD + fracture cinétique + repas)
    let mut a_saisi = false;
    for _ in 0..pas_totaux {
        monde.pas();
        if let Some(c) = monde.creatures().iter().find(|c| c.id == id_c) {
            if c.objet_physique_porte.is_some() {
                a_saisi = true;
            }
        } else {
            break;
        }
    }

    let a_fracture = monde.objets_fractures() > 0;
    let energie_mangee = monde
        .creatures()
        .iter()
        .find(|c| c.id == id_c)
        .map_or(0.0, |c| c.energie_mangee.en_unites() as f32);

    Some((a_saisi, a_fracture, energie_mangee))
}

fn evaluer_outil_genome_mode(
    cfg_base: &ConfigMonde,
    genome: &Genome,
    source: &str,
    graines: u64,
    mode_v23: bool,
) -> RapportPalier3 {
    let nb = graines.max(1);
    let mut n_saisi = 0u64;
    let mut n_casse = 0u64;
    let mut sum_avec = 0.0f32;
    let mut sum_sans = 0.0f32;
    let mut valides = 0u64;

    for k in 0..nb {
        let graine = if mode_v23 {
            28_300 + k * 97
        } else {
            27_300 + k * 97
        };
        let (res_avec, res_sans) = if mode_v23 {
            // Généralisation OOD continue par graine (`ChaCha8Rng`) : élimine tout
            // arc réflexe fixe et garantit `dist_p ≥ 7,5 u` (> `r_saisie` même à `r = 2,5`).
            let mut g_ood = rng::creer(graine ^ 0x5041_4C33_5632_3301);
            let angle = rng::uniforme(&mut g_ood, 0.0, TAU);
            let signe = if k % 2 == 0 { 1.0 } else { -1.0 };
            let dec_p = signe * rng::uniforme(&mut g_ood, 0.65, 1.00);
            let dist_p = rng::uniforme(&mut g_ood, 7.5, 9.0);
            let dec_c = -signe * rng::uniforme(&mut g_ood, 0.40, 0.70);
            let dist_c = rng::uniforme(&mut g_ood, 13.5, 16.0);
            let dist_obs = dist_c * 0.50;
            (
                simuler_essai_outil_v23(
                    cfg_base, genome, graine, angle, dec_p, dec_c, dist_p, dist_c, dist_obs, true,
                ),
                simuler_essai_outil_v23(
                    cfg_base, genome, graine, angle, dec_p, dec_c, dist_p, dist_c, dist_obs, false,
                ),
            )
        } else {
            let angle = (k as f32) * std::f32::consts::FRAC_PI_2;
            let d_ang = match k % 4 {
                0 => 0.22,
                1 => -0.22,
                2 => 0.36,
                _ => -0.36,
            };
            let dp = if k % 2 == 0 { 5.0 } else { 6.2 };
            let dc = if k % 3 == 0 { 11.5 } else { 13.0 };
            (
                simuler_essai_outil(cfg_base, genome, graine, angle, d_ang, dp, dc, true),
                simuler_essai_outil(cfg_base, genome, graine, angle, d_ang, dp, dc, false),
            )
        };
        let Some((saisi, casse, e_avec)) = res_avec else {
            continue;
        };
        let Some((_, _, e_sans)) = res_sans else {
            continue;
        };
        if saisi {
            n_saisi += 1;
        }
        if casse {
            n_casse += 1;
        }
        sum_avec += e_avec;
        sum_sans += e_sans;
        valides += 1;
    }

    if valides == 0 {
        return RapportPalier3 {
            source: source.to_string(),
            mode_v23,
            ..Default::default()
        };
    }

    let inv = 1.0 / valides as f32;
    let taux_saisie = n_saisi as f32 * inv;
    let taux_cassage = n_casse as f32 * inv;
    let energie_gagnee_avec = sum_avec * inv;
    let energie_gagnee_sans = sum_sans * inv;
    let gain_net_outil = (energie_gagnee_avec - energie_gagnee_sans).max(0.0);

    // Anti-triche absolu : aucune énergie ne peut provenir du contrôle sans outil.
    let controle_propre = energie_gagnee_sans <= 0.1;
    let score_outil_causal = if !controle_propre {
        0.0
    } else {
        let part_saisie = 0.25 * taux_saisie.clamp(0.0, 1.0);
        let part_cassage = 0.45 * taux_cassage.clamp(0.0, 1.0);
        let part_energie = 0.30 * (gain_net_outil / 30.0).clamp(0.0, 1.0);
        (part_saisie + part_cassage + part_energie).clamp(0.0, 1.0)
    };

    let palier3_outil_valide = controle_propre
        && taux_cassage >= SEUIL_TAUX_CASSAGE_PALIER3
        && gain_net_outil >= SEUIL_ENERGIE_OUTIL_PALIER3;

    RapportPalier3 {
        source: source.to_string(),
        taux_saisie,
        taux_cassage,
        energie_gagnee_avec,
        energie_gagnee_sans,
        gain_net_outil,
        score_outil_causal,
        palier3_outil_valide,
        mode_v23,
    }
}

/// Évalue de façon pure et déterministe l'usage causal d'un outil simple par un génome.
///
/// Supporte le mode V1 `[outils]` (pierre + coque dure) **et** la physique combinatoire
/// unifiée V2.3 `[objets_physiques]` (`ObjetPhysique::leger` + `ObjetPhysique::moyen_energetique`).
/// Lorsque les deux sont actifs dans `cfg_base`, les deux protocoles OOD sont évalués et
/// le meilleur résultat causal est retenu (comme `palier2.rs` pour V1 / V2.2).
pub fn evaluer_outil_genome(
    cfg_base: &ConfigMonde,
    genome: &Genome,
    source: &str,
    graines: u64,
) -> RapportPalier3 {
    let tester_v23 = cfg_base.objets_physiques.actif;
    let tester_v1 = cfg_base.outils.actif || !tester_v23;
    match (tester_v1, tester_v23) {
        (true, false) => evaluer_outil_genome_mode(cfg_base, genome, source, graines, false),
        (false, true) => evaluer_outil_genome_mode(cfg_base, genome, source, graines, true),
        (true, true) => {
            let r_v1 = evaluer_outil_genome_mode(cfg_base, genome, source, graines, false);
            let r_v23 = evaluer_outil_genome_mode(cfg_base, genome, source, graines, true);
            let v23_mieux = (r_v23.palier3_outil_valide && !r_v1.palier3_outil_valide)
                || (r_v23.palier3_outil_valide == r_v1.palier3_outil_valide
                    && r_v23.score_outil_causal > r_v1.score_outil_causal + 1e-4);
            if v23_mieux { r_v23 } else { r_v1 }
        }
        (false, false) => evaluer_outil_genome_mode(cfg_base, genome, source, graines, false),
    }
}

/// Point d'entrée CLI de `genofauna-lab palier3`.
pub fn commande_palier3(opt: &OptionsPalier3) -> Result<(), String> {
    let archipel_cfg = charger_config_archipel(&opt.config)?;
    let premier = archipel_cfg
        .ilots
        .first()
        .ok_or_else(|| "l'archipel ne contient aucun îlot".to_string())?;
    let genome = lire_genome(&opt.genome)?;
    let rapport = evaluer_outil_genome(
        &premier.config,
        &genome,
        &opt.genome.display().to_string(),
        opt.graines,
    );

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

    println!(
        "=== ÉPREUVE PALIER 3 (OUTILS SIMPLES{}) — {} ===",
        if rapport.mode_v23 {
            " · Physique V2.3 ObjetPhysique"
        } else {
            ""
        },
        rapport.source
    );
    println!(
        "  Saisie pierre  : {:>5.1} %  |  Cassage coques : {:>5.1} % (seuil ≥ {:.0} %)",
        rapport.taux_saisie * 100.0,
        rapport.taux_cassage * 100.0,
        SEUIL_TAUX_CASSAGE_PALIER3 * 100.0
    );
    println!(
        "  Énergie gagnée : Avec {:.1} u  |  Sans pierre (ablation) {:.1} u  |  Gain net {:+.1} u",
        rapport.energie_gagnee_avec, rapport.energie_gagnee_sans, rapport.gain_net_outil
    );
    println!(
        "  Score outil    : {:>5.1}/100  |  Verdict Palier 3 (outils) : {}",
        rapport.score_outil_causal * 100.0,
        if rapport.palier3_outil_valide {
            "VALIDÉ [OK]"
        } else {
            "non atteint"
        }
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use genofauna_core::genome::{CableGene, Cote, EtatInterne, RefNeurone};

    #[test]
    fn genome_sans_outil_score_zero() {
        let cfg = ConfigMonde::default();
        let g = Genome::braitenberg(&cfg.creatures);
        let r = evaluer_outil_genome(&cfg, &g, "braitenberg", 4);
        assert_eq!(r.taux_saisie, 0.0);
        assert_eq!(r.taux_cassage, 0.0);
        assert_eq!(r.score_outil_causal, 0.0);
        assert!(!r.palier3_outil_valide);
    }

    #[test]
    fn genome_temoin_outil_valide_palier3_avec_ablation() {
        let cfg = ConfigMonde::default();
        let mut g = Genome::braitenberg(&cfg.creatures);
        g.biais_sorties = [0.75, 0.75];
        g.biais_outil = 0.85;
        // Guidage stéréo vers la pierre libre (`CapOutil`) puis vers la coque dure (`CapCoque`).
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::CapOutil,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: 1.4,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::CapOutil,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: -1.4,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::CapCoque,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: 1.2,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::CapCoque,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: -1.2,
            actif: true,
        });

        let r = evaluer_outil_genome(&cfg, &g, "temoin_outil", 4);
        assert!(
            r.palier3_outil_valide,
            "le génome témoin outil doit valider Palier 3 : {r:?}"
        );
        assert!(r.taux_cassage >= 0.75);
        assert_eq!(r.energie_gagnee_sans, 0.0);
        assert!(r.gain_net_outil >= 15.0);
        assert!(r.score_outil_causal >= 0.80);
    }

    #[test]
    fn genome_temoin_v23_valide_palier3_ood_sans_module_outils() {
        let mut cfg = ConfigMonde::default();
        cfg.outils.actif = false;
        cfg.objets_physiques.actif = true;
        let mut g = Genome::braitenberg(&cfg.creatures);
        g.biais_sorties = [0.35, 0.35];
        g.biais_prehension = 0.90;
        // N'active `Impulsion` qu'une fois l'objet léger saisi (`PorteObjPhys → Impulsion`)
        // afin de ne pas repousser l'objet léger avant de le saisir.
        g.biais_impulsion = 0.0;
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::PorteObjPhys,
            },
            cible: RefNeurone::Impulsion,
            poids: 1.0,
            actif: true,
        });
        // Guidage stéréo purement V2.3 en deux temps :
        // 1. vers l'objet léger désaxé (`ObjPhysGauche/Droite`) tant que mains vides ;
        // 2. dès que l'objet est saisi (`ObjPhys` retombe à 0), vers la cible énergétique
        //    située de l'autre côté de l'obstacle (`ObjLourdGauche/Droite`), puis granules.
        for (oeil, cote) in [(Cote::Gauche, Cote::Gauche), (Cote::Droite, Cote::Droite)] {
            g.cables.push(CableGene {
                source: RefNeurone::Entree {
                    paire: 1,
                    cote: oeil,
                    canal: 0,
                },
                cible: RefNeurone::Sortie { cote },
                poids: -1.2,
                actif: true,
            });
        }
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ObjPhysGauche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: 2.8,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ObjPhysDroite,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 2.8,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ObjPhysGauche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: -1.6,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ObjPhysDroite,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: -1.6,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ObjLourdGauche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: 1.1,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ObjLourdDroite,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 1.1,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ObjLourdGauche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: -0.5,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ObjLourdDroite,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: -0.5,
            actif: true,
        });

        let r = evaluer_outil_genome(&cfg, &g, "temoin_outil_v23", 4);
        assert!(r.mode_v23, "doit évaluer le protocole physique unifié V2.3");
        assert!(
            r.palier3_outil_valide,
            "le génome témoin V2.3 doit valider Palier 3 OOD sans [outils] : {r:?}"
        );
        assert!(r.taux_saisie >= 0.75);
        assert!(r.taux_cassage >= 0.75);
        assert_eq!(r.energie_gagnee_sans, 0.0);
        assert!(r.gain_net_outil >= 15.0);
    }

    #[test]
    fn genome_aveugle_et_sans_guidage_cible_echouent_palier3_v23_ood() {
        let mut cfg = ConfigMonde::default();
        cfg.outils.actif = false;
        cfg.objets_physiques.actif = true;
        cfg.ecologie.actif = true;
        cfg.ecologie.nombre_essaims = 12;

        // 1. Génomes aveugles 0-câble avec biais moteurs/préhension/impulsion forts
        //    (y compris grand rayon `RAYON_MAX = 2,5` et virages courbes) :
        //    0 fuite d'essaims, 0 saisie immédiate, 0 cassage.
        for (nom, rayon, bs) in [
            ("aveugle_v23", 1.5, [0.60, 0.60]),
            ("aveugle_r25_droit", 2.5, [0.70, 0.70]),
            ("aveugle_r25_courbe", 2.5, [0.40, 0.55]),
        ] {
            let mut aveugle = Genome::immobile(&cfg.creatures);
            aveugle.rayon = rayon;
            aveugle.paire_deplaceurs.force = 1.5;
            aveugle.biais_sorties = bs;
            aveugle.biais_prehension = 1.0;
            aveugle.biais_impulsion = 1.0;
            let r_av = evaluer_outil_genome(&cfg, &aveugle, nom, 8);
            assert_eq!(
                r_av.taux_cassage, 0.0,
                "{nom} ne doit pas casser en V2.3 OOD : {r_av:?}"
            );
            assert_eq!(r_av.energie_gagnee_avec, 0.0);
            assert_eq!(r_av.energie_gagnee_sans, 0.0);
            assert!(!r_av.palier3_outil_valide);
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
        let r_osc = evaluer_outil_genome(&cfg, &osc, "oscillateur_ctrnn_v23", 8);
        assert_eq!(r_osc.taux_cassage, 0.0, "oscillateur aveugle : {r_osc:?}");
        assert!(!r_osc.palier3_outil_valide);

        // 2. Génome mono-étape (ne câble que l'objet léger, sans guidage vers la cible) :
        //    ne peut plus tomber accidentellement sur la cible placée de l'autre côté.
        let mut mono = Genome::immobile(&cfg.creatures);
        mono.biais_sorties = [0.35, 0.35];
        mono.biais_prehension = 0.95;
        mono.biais_impulsion = 1.0;
        mono.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ObjPhysGauche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: 1.8,
            actif: true,
        });
        mono.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ObjPhysDroite,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 1.8,
            actif: true,
        });
        let r_mono = evaluer_outil_genome(&cfg, &mono, "mono_etape_v23", 4);
        assert_eq!(
            r_mono.taux_cassage, 0.0,
            "sans guidage vers la cible opposée, le cassage doit être nul : {r_mono:?}"
        );
        assert!(!r_mono.palier3_outil_valide);
    }
}
