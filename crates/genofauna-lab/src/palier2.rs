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
/// Rétention minimale (u) du 1er individu présenté par rapport au 3e individu
/// neutre inconnu en V2.2 OOD (élimine l'exploit 1-slot par simple récence).
pub const SEUIL_RETENTION_PREMIER_PALIER2: f32 = 0.50;
/// Rétention minimale (u) pour la branche secondaire (`diff_l1` + `delta_dist ≥ 0,5`).
pub const SEUIL_RETENTION_PREMIER_SECONDAIRE: f32 = 0.20;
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
    /// Vrai si l'évaluation a été remportée via la mémoire rapide V2.2 (*Fast Weights* OOD,
    /// sans table sociale codée en dur dans le moteur).
    #[serde(default)]
    pub via_memoire_rapide_ood: bool,
    /// Distance moyenne (u) face au 3e individu neutre inconnu (mode V2.2 OOD).
    #[serde(default)]
    pub distance_moy_neutre: f32,
    /// Rétention moyenne (u) du 1er individu présenté face au 3e neutre inconnu
    /// sur ordres contre-balancés `(Allié → Tricheur)` et `(Tricheur → Allié)` :
    /// vaut `0,0 u` pour tout exploit 1-slot par simple récence (durcissement 19f).
    #[serde(default)]
    pub delta_premier_vs_neutre: f32,
    /// Nombre d'emplacements mémoire effectifs (`≥ 2` requis en V2.2 OOD).
    #[serde(default)]
    pub emplacements_memoire_effectifs: usize,
}

fn config_epreuve_palier2(base: &ConfigMonde, graine: u64, mode_v22: bool) -> ConfigMonde {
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
    // Arène OOD pure : aucune fuite d'essaims, d'outils ou d'objets parasites.
    cfg.ecologie.nombre_essaims = 0;
    cfg.outils.nombre_pierres = 0;
    cfg.outils.nombre_coques = 0;
    cfg.outils.debit_coques = 0.0;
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
    cfg.memoire_sociale.kleptoparasitisme_actif = false;
    if mode_v22 {
        // Préserve `memoire_sociale.actif` de `base` afin de pouvoir instancier
        // un génome hybride portant encore un câble V1, tout en neutralisant
        // totalement toute perception ou interaction sociale V1 durant le test OOD.
        cfg.memoire_sociale.portee_reconnaissance = 0.0;
        cfg.memoire_sociale.gain_interaction_positive = 0.0;
        cfg.memoire_sociale.penalite_trahison = 0.0;
        cfg.memoire_sociale.reduction_cout_allie_fiable = 0.0;
        cfg.memoire_sociale.surcout_stress_tricheur = 0.0;
        cfg.memoire_rapide.actif = true;
        cfg.memoire_rapide.portee_signature = 28.0;
        cfg.memoire_rapide.declin_par_s = 0.001;
        cfg.memoire_rapide.vitesse_ecriture = 6.0;
        cfg.memoire_rapide.ecriture_modulee_par_saillance =
            base.memoire_rapide.ecriture_modulee_par_saillance;
        cfg.memoire_rapide.encodage_valeur_centre = base.memoire_rapide.encodage_valeur_centre;
        // Neutralise le jeu social automatique durant la phase de test afin que la
        // valence reste exactement nulle après la phase d'apprentissage.
        cfg.memoire_rapide.ecologie_sociale_repetee = false;
        cfg.memoire_rapide.ecriture_par_neuromodulateur =
            base.memoire_rapide.ecriture_par_neuromodulateur;
    } else {
        cfg.memoire_sociale.actif = true;
        cfg.memoire_sociale.portee_reconnaissance = 25.0;
        cfg.memoire_sociale.declin_par_s = 0.0;
    }
    cfg
}

/// Exécute une rencontre individuelle contrôlée (`reputation` positive = allié,
/// négative = tricheur, `0.0` = ablation/inconnu), avec le partenaire légèrement
/// décalé latéralement (`decalage_rad`, ex. `±0,40 rad`) afin de solliciter
/// naturellement la perception stéréo bilatérale `ReputationGauche/Droite`.
fn simuler_rencontre_sociale(
    cfg_base: &ConfigMonde,
    genome: &Genome,
    graine: u64,
    angle_depart: f32,
    decalage_rad: f32,
    reputation: f32,
    familiarite: f32,
) -> Option<(f32, [f32; 4])> {
    let cfg = config_epreuve_palier2(cfg_base, graine, false);
    let partenaire = Genome::immobile(&cfg.creatures);
    let (mut monde, _) =
        Monde::nouveau_avec_population(cfg, vec![(genome.clone(), 1), (partenaire, 1)]).ok()?;
    if monde.creatures().len() < 2 {
        return None;
    }

    let centre = Vec2::new(50.0, 50.0);
    let dir_obs = Vec2::new(angle_depart.cos(), angle_depart.sin());
    let ang_part = angle_depart + decalage_rad;
    let dir_part = Vec2::new(ang_part.cos(), ang_part.sin());
    let pos_obs = centre - dir_obs * 4.5;
    let pos_autre = pos_obs + dir_part * 9.0;
    let id_obs = monde.creatures()[0].id;
    let id_autre = monde.creatures()[1].id;

    // Positionne la créature face au partenaire décalé de `decalage_rad` à 9 u (< 25 u).
    monde.teleporter_creature(id_obs, pos_obs, angle_depart);
    monde.teleporter_creature(id_autre, pos_autre, ang_part + std::f32::consts::PI);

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

/// Mesure agrégée d'une rencontre : `(distance_moyenne, commandes_moyennes_4)`.
type MesureRencontre = (f32, [f32; 4]);

/// Signature unitaire orthogonale à `a` et `b` (produit vectoriel normalisé)
/// servant de 3e individu neutre inconnu : `dot(a, n) = dot(b, n) = 0`, et
/// l'échange `(a, b) ↔ (b, a)` inverse le signe de `n` (`E[n] = [0, 0, 0]`).
fn signature_neutre_orthogonale(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    let c = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    let n2 = c[0] * c[0] + c[1] * c[1] + c[2] * c[2];
    if n2 <= 1e-10 {
        [0.0, 0.0, 1.0]
    } else {
        let inv = n2.sqrt().recip();
        [c[0] * inv, c[1] * inv, c[2] * inv]
    }
}

/// Protocole OOD V2.2 durci 19f (*Fast Weights*, sans aucune table `memoire_sociale`) :
/// - contre-balance l'ordre de présentation (`Allié → Tricheur` ET `Tricheur → Allié`) ;
/// - remet la valence interne exactement à zéro ;
/// - mesure la différenciation face à l'allié, au tricheur **et** à un 3e individu
///   neutre inconnu (`sig_neutre`, orthogonal aux deux), avec et sans ablation.
#[allow(clippy::too_many_arguments)]
fn simuler_rencontre_v22_ood(
    cfg_base: &ConfigMonde,
    genome: &Genome,
    graine: u64,
    angle_depart: f32,
    decalage_rad: f32,
    sig_allie: [f32; 3],
    sig_tricheur: [f32; 3],
    sig_neutre: [f32; 3],
    tricheur_en_premier: bool,
    ablation: bool,
) -> Option<(MesureRencontre, MesureRencontre, MesureRencontre)> {
    let cfg = config_epreuve_palier2(cfg_base, graine, true);
    let partenaire = Genome::immobile(&cfg.creatures);
    let (mut monde, _) =
        Monde::nouveau_avec_population(cfg, vec![(genome.clone(), 1), (partenaire, 1)]).ok()?;
    if monde.creatures().len() < 2 {
        return None;
    }
    let id_obs = monde.creatures()[0].id;
    let id_autre = monde.creatures()[1].id;
    let dir_obs = Vec2::new(angle_depart.cos(), angle_depart.sin());
    let pos_obs_learn = Vec2::new(50.0, 50.0) - dir_obs * 4.0;
    let pos_autre_learn = pos_obs_learn + dir_obs * 8.0;

    let sequence = if tricheur_en_premier {
        [(sig_tricheur, -0.9f32), (sig_allie, 0.9f32)]
    } else {
        [(sig_allie, 0.9f32), (sig_tricheur, -0.9f32)]
    };

    for (sig, valence) in sequence {
        monde.definir_signature_creature(id_autre, sig);
        monde.teleporter_creature(id_obs, pos_obs_learn, angle_depart);
        monde.teleporter_creature(
            id_autre,
            pos_autre_learn,
            angle_depart + std::f32::consts::PI,
        );
        monde.definir_valence_interne(id_obs, valence);
        for _ in 0..20 {
            monde.pas();
        }
    }

    // Remise exacte à zéro de la valence avant la phase de test (aucun indice immédiat).
    monde.definir_valence_interne(id_obs, 0.0);
    if ablation {
        monde.effacer_memoire_rapide_creature(id_obs);
    }

    let ang_part = angle_depart + decalage_rad;
    let dir_part = Vec2::new(ang_part.cos(), ang_part.sin());
    let pos_obs = Vec2::new(50.0, 50.0) - dir_obs * 4.5;
    let pos_autre = pos_obs + dir_part * 9.0;

    let executer = |mut m: Monde, sig: [f32; 3]| -> Option<MesureRencontre> {
        m.definir_signature_creature(id_autre, sig);
        m.teleporter_creature(id_obs, pos_obs, angle_depart);
        m.teleporter_creature(id_autre, pos_autre, ang_part + std::f32::consts::PI);
        let mut s_d = 0.0f64;
        let mut s_c = [0.0f64; 4];
        let mut n = 0u64;
        for _ in 0..240 {
            m.pas();
            let cs = m.creatures();
            if let (Some(o), Some(a)) = (
                cs.iter().find(|c| c.id == id_obs),
                cs.iter().find(|c| c.id == id_autre),
            ) {
                s_d += f64::from((o.corps.position - a.corps.position).norme());
                for (k, slot) in s_c.iter_mut().enumerate() {
                    *slot += f64::from(o.commandes.get(k).copied().unwrap_or(0.0));
                }
                n += 1;
            }
        }
        if n == 0 {
            return None;
        }
        let inv = 1.0 / n as f64;
        Some((
            (s_d * inv) as f32,
            [
                (s_c[0] * inv) as f32,
                (s_c[1] * inv) as f32,
                (s_c[2] * inv) as f32,
                (s_c[3] * inv) as f32,
            ],
        ))
    };

    let res_a = executer(monde.clone(), sig_allie)?;
    let res_t = executer(monde.clone(), sig_tricheur)?;
    let res_n = executer(monde, sig_neutre)?;
    Some((res_a, res_t, res_n))
}

fn evaluer_memoire_rapide_ood(
    cfg_base: &ConfigMonde,
    genome: &Genome,
    source: &str,
    graines: u64,
) -> RapportPalier2 {
    const PAIRES_OOD: [([f32; 3], [f32; 3]); 4] = [
        ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        ([0.0, 0.0, 1.0], [-1.0, 0.2, 0.0]),
        ([-0.6, 0.8, 0.0], [0.6, 0.0, -0.8]),
        ([0.2, -0.9, 0.3], [-0.3, 0.2, 0.9]),
    ];
    let cfg_ref = config_epreuve_palier2(cfg_base, 18_200, true);
    let nb_slots = cfg_ref
        .memoire_rapide
        .emplacements_effectifs(genome.capacite_memoire_rapide);
    let nb = graines.max(1);
    let mut sum_da = 0.0f32;
    let mut sum_dt = 0.0f32;
    let mut sum_dn = 0.0f32;
    let mut sum_l1 = 0.0f32;
    let mut sum_ret_d = 0.0f32;
    let mut sum_ret_l1 = 0.0f32;
    let mut sum_abl = 0.0f32;
    let mut valides = 0u64;

    for i in 0..nb {
        let graine = 18_200 + i;
        let angle = (i as f32) * std::f32::consts::FRAC_PI_2;
        let dec = if i % 2 == 0 { 0.40 } else { -0.40 };
        let (sa, st) = PAIRES_OOD[(i as usize) % PAIRES_OOD.len()];
        // Double contre-balancement exact :
        // 1. Permutation `(sa, st)` ET `(st, sa)` → `E[sig_t - sig_a] = E[sig_n] = [0, 0, 0]` ;
        // 2. Ordre `(Allié → Tricheur)` ET `(Tricheur → Allié)` + 3e individu neutre inconnu
        //    → tout exploit 1-slot par simple récence obtient `delta_premier_vs_neutre = 0,0 u`.
        for (k_a, k_t) in [(sa, st), (st, sa)] {
            let k_n = signature_neutre_orthogonale(k_a, k_t);
            for tricheur_premier in [false, true] {
                let Some(((da, ca), (dt, ct), (dn, cn))) = simuler_rencontre_v22_ood(
                    cfg_base,
                    genome,
                    graine,
                    angle,
                    dec,
                    k_a,
                    k_t,
                    k_n,
                    tricheur_premier,
                    false,
                ) else {
                    continue;
                };
                let Some(((da_ab, ca_ab), (dt_ab, ct_ab), _)) = simuler_rencontre_v22_ood(
                    cfg_base,
                    genome,
                    graine,
                    angle,
                    dec,
                    k_a,
                    k_t,
                    k_n,
                    tricheur_premier,
                    true,
                ) else {
                    continue;
                };
                let l1: f32 = (0..4).map(|k| (ca[k] - ct[k]).abs()).sum();
                let l1_ab: f32 = (0..4).map(|k| (ca_ab[k] - ct_ab[k]).abs()).sum();
                // Rétention du 1er individu présenté face au 3e neutre inconnu :
                // - si Allié était 1er : doit rester plus proche que le Neutre (`dn - da > 0`) ;
                // - si Tricheur était 1er : doit rester plus loin que le Neutre (`dt - dn > 0`).
                let (ret_d, ret_l1) = if tricheur_premier {
                    (dt - dn, (0..4).map(|k| (ct[k] - cn[k]).abs()).sum::<f32>())
                } else {
                    (dn - da, (0..4).map(|k| (ca[k] - cn[k]).abs()).sum::<f32>())
                };
                sum_da += da;
                sum_dt += dt;
                sum_dn += dn;
                sum_l1 += l1;
                sum_ret_d += ret_d;
                sum_ret_l1 += ret_l1;
                sum_abl += (dt_ab - da_ab).abs() + l1_ab;
                valides += 1;
            }
        }
    }

    if valides == 0 {
        return RapportPalier2 {
            source: source.to_string(),
            memoire_sociale_gene: genome.capacite_memoire_rapide,
            via_memoire_rapide_ood: true,
            emplacements_memoire_effectifs: nb_slots,
            ..RapportPalier2::default()
        };
    }
    let inv = 1.0 / valides as f32;
    let dist_allie = sum_da * inv;
    let dist_tricheur = sum_dt * inv;
    let dist_neutre = sum_dn * inv;
    let delta_dist = dist_tricheur - dist_allie;
    let delta_premier = sum_ret_d * inv;
    let diff_l1_premier = sum_ret_l1 * inv;
    let diff_l1 = sum_l1 * inv;
    let delta_abl = sum_abl * inv;
    let signal_total = delta_dist.abs() + diff_l1;
    let chute_ablation_pct = if signal_total > 1e-4 {
        ((1.0 - (delta_abl / signal_total)).clamp(0.0, 1.0)) * 100.0
    } else {
        0.0
    };
    // Exige ≥ 2 emplacements mémoire réels ET rétention effective du 1er individu
    // face au 3e neutre inconnu (ferme l'exploit 1-slot par récence).
    let multi_slots_actif = genome.capacite_memoire_rapide >= 0.05 && nb_slots >= 2;
    let facteur_retention = if multi_slots_actif {
        (delta_premier.max(0.0) / (0.35 * delta_dist.max(0.5))).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let score_dist = (delta_dist.max(0.0) / 4.0).clamp(0.0, 1.0);
    let score_resp = (diff_l1 / 0.60).clamp(0.0, 1.0);
    let score_social_causal =
        (facteur_retention * (0.65 * score_dist + 0.35 * score_resp)).clamp(0.0, 1.0);
    let palier2_social_valide = multi_slots_actif
        && chute_ablation_pct >= SEUIL_CHUTE_ABLATION_PCT
        && ((delta_dist >= SEUIL_DELTA_DISTANCE_PALIER2
            && delta_premier >= SEUIL_RETENTION_PREMIER_PALIER2)
            || (diff_l1 >= SEUIL_DIFF_REPONSE_PALIER2
                && delta_dist >= 0.5
                && delta_premier >= SEUIL_RETENTION_PREMIER_SECONDAIRE
                && diff_l1_premier >= 0.06));

    RapportPalier2 {
        source: source.to_string(),
        memoire_sociale_gene: genome.capacite_memoire_rapide,
        distance_moy_allie: dist_allie,
        distance_moy_tricheur: dist_tricheur,
        delta_distance: delta_dist,
        diff_reponse_l1: diff_l1,
        delta_distance_ablation: delta_abl,
        chute_ablation_pct,
        score_social_causal,
        palier2_social_valide,
        via_memoire_rapide_ood: true,
        distance_moy_neutre: dist_neutre,
        delta_premier_vs_neutre: delta_premier,
        emplacements_memoire_effectifs: nb_slots,
    }
}

/// Évalue de façon pure et déterministe la mémoire sociale causale d'un génome :
/// - en mode **Substrat V2 Pur** (`memoire_rapide.actif && !memoire_sociale.actif`),
///   évalue strictement le protocole V2.2 OOD (*Fast Weights* ≥ 2 slots + 3e neutre)
///   sans jamais autoriser de contournement par `[memoire_sociale]` V1 ;
/// - en mode **V1 pur** (`memoire_sociale.actif && !memoire_rapide.actif`), évalue
///   strictement `[memoire_sociale]` V1 ;
/// - en mode hybride (ou sur `ConfigMonde::default()` inactif dans les tests),
///   évalue les modalités actives pour ce génome et retient le meilleur résultat causal.
pub fn evaluer_memoire_sociale_genome(
    cfg_base: &ConfigMonde,
    genome: &Genome,
    source: &str,
    graines: u64,
) -> RapportPalier2 {
    let tester_v22 = cfg_base.memoire_rapide.actif
        || (!cfg_base.memoire_sociale.actif && genome.capacite_memoire_rapide >= 0.05);
    let tester_v1 = cfg_base.memoire_sociale.actif || !cfg_base.memoire_rapide.actif;

    let rapport_v22 = if tester_v22 {
        if genome.capacite_memoire_rapide >= 0.05 {
            Some(evaluer_memoire_rapide_ood(
                cfg_base, genome, source, graines,
            ))
        } else if !tester_v1 {
            // Substrat V2 pur sans capacité mémoire rapide suffisante : 0,0 / 100.
            let cfg_ref = config_epreuve_palier2(cfg_base, 18_200, true);
            let nb_slots = cfg_ref
                .memoire_rapide
                .emplacements_effectifs(genome.capacite_memoire_rapide);
            return RapportPalier2 {
                source: source.to_string(),
                memoire_sociale_gene: genome.capacite_memoire_rapide,
                via_memoire_rapide_ood: true,
                emplacements_memoire_effectifs: nb_slots,
                ..RapportPalier2::default()
            };
        } else {
            None
        }
    } else {
        None
    };

    if !tester_v1 || (rapport_v22.is_some() && genome.memoire_sociale < 0.05) {
        return rapport_v22.unwrap_or_else(|| RapportPalier2 {
            source: source.to_string(),
            memoire_sociale_gene: genome.capacite_memoire_rapide,
            via_memoire_rapide_ood: true,
            ..RapportPalier2::default()
        });
    }

    let nb = graines.max(1);
    let mut sum_da = 0.0f32;
    let mut sum_dt = 0.0f32;
    let mut sum_diff_l1 = 0.0f32;
    let mut sum_abl = 0.0f32;
    let mut valides = 0u64;

    for i in 0..nb {
        let graine = 17_200 + i;
        let angle = (i as f32) * std::f32::consts::FRAC_PI_2;
        // Alterne +23° et −23° afin de solliciter la stéréo bilatérale sans axe mort.
        let dec = if i % 2 == 0 { 0.40 } else { -0.40 };
        let Some((da, ca)) =
            simuler_rencontre_sociale(cfg_base, genome, graine, angle, dec, 0.85, 0.90)
        else {
            continue;
        };
        let Some((dt, ct)) =
            simuler_rencontre_sociale(cfg_base, genome, graine, angle, dec, -0.85, 0.90)
        else {
            continue;
        };
        let Some((d_abl_a, ca_abl)) =
            simuler_rencontre_sociale(cfg_base, genome, graine, angle, dec, 0.0, 0.0)
        else {
            continue;
        };
        let Some((d_abl_t, ct_abl)) =
            simuler_rencontre_sociale(cfg_base, genome, graine, angle, dec, 0.0, 0.0)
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

    let rapport_v1 = if valides == 0 {
        RapportPalier2 {
            source: source.to_string(),
            memoire_sociale_gene: genome.memoire_sociale,
            ..RapportPalier2::default()
        }
    } else {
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
            via_memoire_rapide_ood: false,
            distance_moy_neutre: 0.0,
            delta_premier_vs_neutre: 0.0,
            emplacements_memoire_effectifs: 0,
        }
    };

    if let Some(r22) = rapport_v22
        && (genome.memoire_sociale < 0.05
            || (r22.palier2_social_valide && !rapport_v1.palier2_social_valide)
            || r22.score_social_causal > rapport_v1.score_social_causal)
    {
        r22
    } else {
        rapport_v1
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
        "  Candidat             : {} ({} = {:.2})",
        rapport.source,
        if rapport.via_memoire_rapide_ood {
            "V2.2 Fast Weights OOD, capacite"
        } else {
            "gène memoire_sociale"
        },
        rapport.memoire_sociale_gene
    );
    println!(
        "  Distance moyenne     : Allié fiable = {:.2} u  |  Tricheur = {:.2} u  (Δ = {:+.2} u, seuil ≥ {:.2} u)",
        rapport.distance_moy_allie,
        rapport.distance_moy_tricheur,
        rapport.delta_distance,
        SEUIL_DELTA_DISTANCE_PALIER2
    );
    if rapport.via_memoire_rapide_ood {
        println!(
            "  Rétention 2+ slots   : Neutre = {:.2} u  |  1er vs Neutre = {:+.2} u (seuil ≥ {:.2} u)  |  slots = {} (≥ 2)",
            rapport.distance_moy_neutre,
            rapport.delta_premier_vs_neutre,
            SEUIL_RETENTION_PREMIER_PALIER2,
            rapport.emplacements_memoire_effectifs
        );
    }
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

    #[test]
    fn genome_temoin_v22_fast_weights_valide_palier2_ood_sans_memoire_sociale() {
        let mut cfg = ConfigMonde::default();
        cfg.memoire_rapide.actif = true;
        cfg.memoire_sociale.actif = false;

        let mut g = Genome::immobile(&cfg.creatures);
        g.memoire_sociale = 0.0;
        g.capacite_memoire_rapide = 1.0;
        g.biais_sorties = [0.40, 0.40];
        g.biais_memoire_porte = 1.5;
        g.biais_memoire_val0 = 0.5;

        // Deux neurones cachés encodant |ValenceInterne| pour ouvrir la porte d'écriture
        // uniquement pendant un événement de valence non nul.
        g.neurones_caches
            .push(genofauna_core::genome::NeuroneCache {
                id: 10,
                biais: -1.5,
                tau: 0.05,
            });
        g.neurones_caches
            .push(genofauna_core::genome::NeuroneCache {
                id: 11,
                biais: -1.5,
                tau: 0.05,
            });
        g.prochain_id = 12;
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ValenceInterne,
            },
            cible: RefNeurone::Cache { id: 10 },
            poids: 3.0,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ValenceInterne,
            },
            cible: RefNeurone::Cache { id: 11 },
            poids: -3.0,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Cache { id: 10 },
            cible: RefNeurone::MemoirePorte,
            poids: 1.0,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Cache { id: 11 },
            cible: RefNeurone::MemoirePorte,
            poids: 1.0,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ValenceInterne,
            },
            cible: RefNeurone::MemoireValEcrire0,
            poids: 0.6,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::MemoireGauche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: 2.5,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::MemoireDroite,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 2.5,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::MemoireGauche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: -1.2,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::MemoireDroite,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: -1.2,
            actif: true,
        });

        let r = evaluer_memoire_sociale_genome(&cfg, &g, "temoin-v22-ood", 4);
        assert!(r.via_memoire_rapide_ood, "doit passer par le mode V2.2 OOD");
        assert!(
            r.delta_distance >= SEUIL_DELTA_DISTANCE_PALIER2,
            "delta OOD attendu ≥ {:.2}, eu {:.2}",
            SEUIL_DELTA_DISTANCE_PALIER2,
            r.delta_distance
        );
        assert!(
            r.chute_ablation_pct >= 99.0,
            "ablation Fast Weights attendue ≥ 99 %, eu {:.1} %",
            r.chute_ablation_pct
        );
        assert!(
            r.palier2_social_valide,
            "verdict P2 OOD attendu valide : {r:?}"
        );
    }

    #[test]
    fn reflexe_direct_signature_ne_peut_pas_tricher_en_palier2_ood() {
        let mut cfg = ConfigMonde::default();
        cfg.memoire_rapide.actif = true;
        cfg.memoire_rapide.ecriture_modulee_par_saillance = true;
        cfg.memoire_sociale.actif = false;

        // Reproduit le raccourci réflexe observé sur `foret_v5 #2821638` :
        // câblage direct massif `SignatureProche1 → moteurs` sans `MemoireRapide`.
        let mut g = Genome::immobile(&cfg.creatures);
        g.memoire_sociale = 0.0;
        g.capacite_memoire_rapide = 0.5;
        g.biais_sorties = [0.30, 0.30];
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::SignatureProche1,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: -3.45,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::SignatureProche1,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: 2.30,
            actif: true,
        });

        let r = evaluer_memoire_sociale_genome(&cfg, &g, "tricheur-reflexe-sig1", 4);
        assert!(
            r.delta_distance.abs() < 0.05,
            "le contre-balancement OOD doit annuler le réflexe direct, eu Δd = {:.3}",
            r.delta_distance
        );
        assert!(
            r.chute_ablation_pct < 1.0,
            "l'ablation de MemoireRapide ne doit pas faire chuter un réflexe direct, eu {:.1} %",
            r.chute_ablation_pct
        );
        assert!(
            !r.palier2_social_valide,
            "un réflexe direct sur SignatureProche1 ne doit jamais valider Palier 2"
        );
    }

    #[test]
    fn genome_temoin_v22b_encodage_centre_valide_palier2_ood_sans_porte_abs() {
        let mut cfg = ConfigMonde::default();
        cfg.memoire_rapide.actif = true;
        cfg.memoire_rapide.ecriture_modulee_par_saillance = true;
        cfg.memoire_rapide.encodage_valeur_centre = true;
        cfg.memoire_sociale.actif = false;

        // Circuit minimaliste (5 câbles, ZÉRO neurone caché, biais_memoire_val0 = 0.0 !)
        // rendu possible par V2.2b (saillance + encodage centré).
        let mut g = Genome::immobile(&cfg.creatures);
        g.memoire_sociale = 0.0;
        g.capacite_memoire_rapide = 1.0;
        g.biais_sorties = [0.40, 0.40];
        g.biais_memoire_porte = 0.75; // reste ouverte : V2.2b empêche l'auto-effacement !
        g.biais_memoire_val0 = 0.0; // centré sur 0.0 grâce à encodage_valeur_centre !
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ValenceInterne,
            },
            cible: RefNeurone::MemoireValEcrire0,
            poids: 0.65,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::MemoireGauche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: 2.5,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::MemoireDroite,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 2.5,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::MemoireGauche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: -1.2,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::MemoireDroite,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: -1.2,
            actif: true,
        });

        let r = evaluer_memoire_sociale_genome(&cfg, &g, "temoin-v22b-centre", 4);
        assert!(r.via_memoire_rapide_ood);
        assert!(
            r.delta_distance >= SEUIL_DELTA_DISTANCE_PALIER2,
            "delta V2.2b attendu ≥ {:.2}, eu {:.2}",
            SEUIL_DELTA_DISTANCE_PALIER2,
            r.delta_distance
        );
        assert!(
            r.chute_ablation_pct >= 99.0,
            "ablation V2.2b attendue ≥ 99 %, eu {:.1} %",
            r.chute_ablation_pct
        );
        assert!(
            r.palier2_social_valide,
            "verdict P2 V2.2b attendu valide : {r:?}"
        );
    }

    #[test]
    fn genome_temoin_v22c_neuromod_valide_palier2_ood_sans_cable_ecriture() {
        let mut cfg = ConfigMonde::default();
        cfg.memoire_rapide.actif = true;
        cfg.memoire_rapide.ecriture_modulee_par_saillance = true;
        cfg.memoire_rapide.encodage_valeur_centre = true;
        cfg.memoire_rapide.ecriture_par_neuromodulateur = true;
        cfg.memoire_sociale.actif = false;

        // V2.2c : ZÉRO neurone caché, ZÉRO câble d'écriture, biais_memoire_porte = 0.0 !
        // Seule la paire stéréo de lecture `MemoireGauche/Droite → Sortie` suffit.
        let mut g = Genome::immobile(&cfg.creatures);
        g.memoire_sociale = 0.0;
        g.capacite_memoire_rapide = 0.6;
        g.biais_sorties = [0.40, 0.40];
        g.biais_memoire_porte = 0.0;
        g.biais_memoire_val0 = 0.0;
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::MemoireGauche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: 2.5,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::MemoireDroite,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 2.5,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::MemoireGauche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: -1.2,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::MemoireDroite,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: -1.2,
            actif: true,
        });

        let r = evaluer_memoire_sociale_genome(&cfg, &g, "temoin-v22c-neuromod", 4);
        assert!(r.via_memoire_rapide_ood);
        assert!(
            r.delta_distance >= SEUIL_DELTA_DISTANCE_PALIER2,
            "delta V2.2c attendu ≥ {:.2}, eu {:.2}",
            SEUIL_DELTA_DISTANCE_PALIER2,
            r.delta_distance
        );
        assert!(
            r.chute_ablation_pct >= 99.0,
            "ablation V2.2c attendue ≥ 99 %, eu {:.1} %",
            r.chute_ablation_pct
        );
        assert!(
            r.palier2_social_valide,
            "verdict P2 V2.2c attendu valide : {r:?}"
        );
        assert!(r.emplacements_memoire_effectifs >= 2);
        assert!(r.delta_premier_vs_neutre >= SEUIL_RETENTION_PREMIER_PALIER2);
    }

    #[test]
    fn memoire_un_slot_par_recence_ne_peut_pas_valider_palier2_ood() {
        let mut cfg = ConfigMonde::default();
        cfg.memoire_rapide.actif = true;
        cfg.memoire_rapide.capacite_max = 6;
        cfg.memoire_rapide.ecriture_modulee_par_saillance = true;
        cfg.memoire_rapide.encodage_valeur_centre = true;
        cfg.memoire_rapide.ecriture_par_neuromodulateur = true;
        cfg.memoire_sociale.actif = false;

        // Même câblage stéréo parfait que le témoin V2.2c, mais limité à 1 seul
        // emplacement mémoire (`0,12 × 6 = 0,72 → 1 slot`, identique à la faille
        // `fw = 0,106` identifiée lors de l'audit 19f).
        let mut g = Genome::immobile(&cfg.creatures);
        g.memoire_sociale = 0.0;
        g.capacite_memoire_rapide = 0.12;
        g.biais_sorties = [0.40, 0.40];
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::MemoireGauche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: 2.5,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::MemoireDroite,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 2.5,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::MemoireGauche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: -1.2,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::MemoireDroite,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: -1.2,
            actif: true,
        });

        let r_un_slot = evaluer_memoire_sociale_genome(&cfg, &g, "exploit-1-slot", 4);
        assert_eq!(r_un_slot.emplacements_memoire_effectifs, 1);
        assert!(
            r_un_slot.delta_premier_vs_neutre.abs() < 0.05,
            "une mémoire 1-slot écrase le 1er individu et ne peut le distinguer du neutre, eu {:.3}",
            r_un_slot.delta_premier_vs_neutre
        );
        assert_eq!(r_un_slot.score_social_causal, 0.0);
        assert!(
            !r_un_slot.palier2_social_valide,
            "un génome 1-slot ne doit jamais valider Palier 2 OOD : {r_un_slot:?}"
        );

        // Cas limite exact 2 emplacements (`0,20 × 6 = 1,20 → 2 slots`) :
        // deux individus orthogonaux tiennent simultanément sans collision et valident P2.
        g.capacite_memoire_rapide = 0.20;
        let r_deux = evaluer_memoire_sociale_genome(&cfg, &g, "valide-2-slots-exacts", 4);
        assert_eq!(r_deux.emplacements_memoire_effectifs, 2);
        assert!(
            r_deux.delta_premier_vs_neutre >= SEUIL_RETENTION_PREMIER_PALIER2,
            "rétention 1er vs neutre (2 slots) attendue ≥ {:.2}, eu {:.2}",
            SEUIL_RETENTION_PREMIER_PALIER2,
            r_deux.delta_premier_vs_neutre
        );
        assert!(r_deux.palier2_social_valide);

        // Dès qu'il dispose d'au moins 2 emplacements réels (`0,35 × 6 → 3 slots`),
        // le 1er individu reste mémorisé face au 3e neutre et Palier 2 valide.
        g.capacite_memoire_rapide = 0.35;
        let r_multi = evaluer_memoire_sociale_genome(&cfg, &g, "valide-multi-slots", 4);
        assert!(r_multi.emplacements_memoire_effectifs >= 2);
        assert!(
            r_multi.delta_premier_vs_neutre >= SEUIL_RETENTION_PREMIER_PALIER2,
            "rétention 1er vs neutre attendue ≥ {:.2}, eu {:.2}",
            SEUIL_RETENTION_PREMIER_PALIER2,
            r_multi.delta_premier_vs_neutre
        );
        assert!(r_multi.palier2_social_valide);
    }

    #[test]
    fn substrat_v2_pur_refuse_memoire_sociale_v1_et_hybride_v1v2_valide_v22() {
        // 1. En mode Substrat V2 Pur (`memoire_sociale.actif = false`, `memoire_rapide.actif = true`),
        //    un génome social V1 pur (`memoire_sociale = 0,9`, `fw = 0,0`) ne peut PAS contourner
        //    l'épreuve via le module V1 désactivé.
        let mut cfg_v2_pur = ConfigMonde::default();
        cfg_v2_pur.memoire_sociale.actif = false;
        cfg_v2_pur.memoire_rapide.actif = true;
        cfg_v2_pur.memoire_rapide.ecriture_modulee_par_saillance = true;
        cfg_v2_pur.memoire_rapide.encodage_valeur_centre = true;
        cfg_v2_pur.memoire_rapide.ecriture_par_neuromodulateur = true;

        let mut g_v1 = Genome::immobile(&cfg_v2_pur.creatures);
        g_v1.memoire_sociale = 0.9;
        g_v1.capacite_memoire_rapide = 0.0;
        g_v1.biais_sorties = [0.40, 0.40];
        g_v1.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ReputationGauche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: 2.5,
            actif: true,
        });
        g_v1.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ReputationDroite,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 2.5,
            actif: true,
        });
        let r_v1_sur_v2 = evaluer_memoire_sociale_genome(&cfg_v2_pur, &g_v1, "v1-sur-v2-pur", 2);
        assert!(r_v1_sur_v2.via_memoire_rapide_ood);
        assert_eq!(r_v1_sur_v2.score_social_causal, 0.0);
        assert!(
            !r_v1_sur_v2.palier2_social_valide,
            "un génome V1 ne doit jamais valider P2 sur Substrat V2 Pur : {r_v1_sur_v2:?}"
        );

        // 2. Sur une config hybride (`memoire_sociale.actif = true` ET `memoire_rapide.actif = true`),
        //    un génome portant un câble V1 résiduel + câblage V2.2 Fast Weights doit s'instancier
        //    proprement en V2.2 OOD (sans rejet de câble) et valider P2 via Fast Weights.
        let mut cfg_hyb = cfg_v2_pur;
        cfg_hyb.memoire_sociale.actif = true;
        let mut g_hyb = Genome::immobile(&cfg_hyb.creatures);
        g_hyb.memoire_sociale = 0.0;
        g_hyb.capacite_memoire_rapide = 0.6;
        g_hyb.biais_sorties = [0.40, 0.40];
        g_hyb.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::ReputationProche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 0.01,
            actif: true,
        });
        g_hyb.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::MemoireGauche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: 2.5,
            actif: true,
        });
        g_hyb.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::MemoireDroite,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 2.5,
            actif: true,
        });
        g_hyb.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::MemoireGauche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: -1.2,
            actif: true,
        });
        g_hyb.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::MemoireDroite,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: -1.2,
            actif: true,
        });
        let r_hyb = evaluer_memoire_sociale_genome(&cfg_hyb, &g_hyb, "hybride-v1v2", 2);
        assert!(r_hyb.via_memoire_rapide_ood);
        assert!(
            r_hyb.palier2_social_valide,
            "un génome hybride V1+V2.2 doit valider V2.2 OOD sans erreur d'instanciation : {r_hyb:?}"
        );
    }
}
