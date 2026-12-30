//! Méta-évolution ouverte multi-îlots inspirée de **POET** (*Paired Open-Ended
//! Trailblazer*, Wang et al. 2019) — Étape 14c.
//!
//! Contrairement à la boucle PBT convergente de `meta.rs`, POET fait co-évoluer
//! un **archipel ouvert de paires `(Environnement_i, Population_i)`** :
//! 1. **Génération d'environnements de difficulté et pression variées**
//!    (`ReglesPoet` : prédation, meute, froid, gradient spatial, toxicité,
//!    portée vocale, fertilité) sélectionnés pour leur **nouveauté** (`k`-NN)
//!    et filtrés par un **Critère Minimal de Viabilité** (*Minimal Criterion* :
//!    ni létal ni trivial) ;
//! 2. **Transfert inter-environnements** (*cross-environment transfer*) :
//!    - immigration douce de cohortes diversifiées (`CreatureExportee` : génome,
//!      CTRNN et `DeltaNet`) entre niches distantes via
//!      `Monde::importer_creature_manuelle` (conservation exacte `Energie(i64)`) ;
//!    - remplacement lamarckien si une population issue d'une autre niche
//!      performe mieux dans un environnement cible en difficulté ;
//! 3. **Télémétrie académique complète** (MODES, activité évolutive de Bedau,
//!    information mutuelle `I(S;C)` / `I(R;A)`) et pont optionnel vers le Mode
//!    Grille distribué (14b) via `--relais` ou `--dossier-partage`.
//!
//! Déterminisme strict : à graine égale, exécution parallèle (`rayon`) et
//! `--sequentiel` produisent exactement le même résultat.

use std::collections::{BTreeSet, VecDeque};
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::time::Instant;

use genofauna_core::export::CreatureExportee;
use genofauna_core::genome::Classe;
use genofauna_core::rng::{self, Generateur};
use genofauna_core::{
    ConfigMonde, Genome, Monde, ReglesMeta, ReglesPoet, SEUIL_PERSISTANCE_GEN, SuiviBedau,
    calculer_modes,
};
use rayon::prelude::*;
use serde::Serialize;

use crate::archipel::{charger_config_archipel, ecrire_json_atomique};
use crate::evolution::{ecrire_json, entrees_de_la_population, lire_genome};
use crate::grille::{
    BilanNoeud, MigrantGrille, PaquetMigrants, TransportDossierPartage, TransportGrille,
    TransportHttp, VERSION_PROTOCOLE_GRILLE, deduire_profil_config,
};
use crate::meta::{charger_config_reference, redimensionner_a_densite_constante};

/// Dimension du vecteur environnemental normalisé POET (`11` Meta + `6` POET + `4` V2).
const DIM_ENV_POET: usize = 21;
/// Capacité maximale de l'archive FIFO des environnements explorés.
const CAPACITE_ARCHIVE_ENV: usize = 256;
/// Nombre de plus proches voisins pour la nouveauté environnementale.
const K_VOISINS_ENV: usize = 5;
/// Période d'échantillonnage écologique dans chaque fenêtre (secondes simulées).
const SECONDES_PAR_ECH: f64 = 60.0;

const ENTETE_HISTORIQUE_POET: &str = "iteration,niche_id,nom_niche,age_niche,temps_s,score_poet,\
mc_ok,mc_raison,difficulte,nouveaute_env,pop,herbivores,omnivores,carnivores,\
reensemencements,naissances,morts,nb_especes,entropie_niches,complexite_eff,\
profondeur,facultes,bedau_tot,bedau_moy,bedau_nouv,im_em_bits,im_rec_bits,\
froid_nuit,cout_froid_nord,gradient_ns,bonus_meute,portee_signal,debit_nourriture,\
rendement_pred,force_morsure,part_toxiques,amplitude_saison,\
declin_memoire_rapide,energie_objet_moyen,energie_objet_lourd,debit_objets_lourds,\
part_fast_weights,objets_fractures_periode,objets_fractures_coop_periode,reensemencements_herbivores";

const ENTETE_TRANSFERTS_POET: &str = "iteration,type_transfert,source_niche,cible_niche,distance_env,migrants_injectes,accepte,detail";

/// Options de la commande `genofauna-lab poet`.
pub struct OptionsPoet {
    pub config: PathBuf,
    pub ilot: Option<String>,
    pub niches: usize,
    pub iterations: usize,
    pub horizon: f64,
    pub amorcage: f64,
    pub periode_transfert: usize,
    pub periode_env: usize,
    pub migrants_transfert: usize,
    pub taille: Option<u32>,
    pub graine: u64,
    pub sans_bequilles: bool,
    pub population_depart: Vec<(PathBuf, u32)>,
    pub sortie: PathBuf,
    pub sequentiel: bool,
    pub relais: Option<String>,
    pub dossier_partage: Option<PathBuf>,
    pub noeud_id: String,
}

/// Bornes biologiques sûres pour tous les curseurs d'environnement POET.
#[derive(Debug, Clone)]
pub struct BornesPoet {
    pub rendement_predation: (f32, f32),
    pub cout_machoire: (f32, f32),
    pub force_morsure: (f32, f32),
    pub cout_vol: (f32, f32),
    pub cout_ailes_sol: (f32, f32),
    pub cout_carapace: (f32, f32),
    pub cout_camouflage: (f32, f32),
    pub cout_venin: (f32, f32),
    pub amplitude_saison_debit: (f32, f32),
    pub part_toxiques: (f32, f32),
    pub seuil_speciation: (f32, f32),
    pub froid_nuit: (f32, f32),
    pub cout_froid_nord: (f32, f32),
    pub gradient_nord_sud: (f32, f32),
    pub bonus_meute: (f32, f32),
    pub portee_signal: (f32, f32),
    pub debit_nourriture: (f32, f32),
    // Bornes Substrat V2 (figées à `(0.0, 0.0)` si le module correspondant est inactif).
    pub declin_memoire_rapide: (f32, f32),
    pub energie_objet_moyen: (f32, f32),
    pub energie_objet_lourd: (f32, f32),
    pub debit_objets_lourds: (f32, f32),
}

impl BornesPoet {
    pub fn pour_config(config: &ConfigMonde) -> Self {
        let max_toxiques = (0.90 - config.flore.part_fruits).clamp(0.05, 0.35);
        let debit_base = config.debit_nourriture.max(10.0);
        Self {
            rendement_predation: (0.45, 1.00),
            cout_machoire: (0.02, 0.40),
            force_morsure: (120.0, 600.0),
            cout_vol: (0.40, 4.00),
            cout_ailes_sol: (0.04, 1.00),
            cout_carapace: (0.08, 1.00),
            cout_camouflage: (0.05, 0.80),
            cout_venin: (0.05, 0.80),
            amplitude_saison_debit: (0.05, 0.80),
            part_toxiques: (0.02, max_toxiques),
            seuil_speciation: (0.45, 2.20),
            froid_nuit: (0.00, 0.85),
            cout_froid_nord: (0.00, 2.50),
            gradient_nord_sud: (0.00, 0.92),
            bonus_meute: (0.35, 2.00),
            portee_signal: (25.0, 85.0),
            debit_nourriture: ((debit_base * 0.55).max(5.0), debit_base * 1.35),
            declin_memoire_rapide: if config.memoire_rapide.actif {
                (0.0005, 0.010)
            } else {
                (0.0, 0.0)
            },
            energie_objet_moyen: if config.objets_physiques.actif {
                (45.0, 140.0)
            } else {
                (0.0, 0.0)
            },
            energie_objet_lourd: if config.objets_physiques.actif {
                (140.0, 380.0)
            } else {
                (0.0, 0.0)
            },
            debit_objets_lourds: if config.objets_physiques.actif {
                (0.10, 0.80)
            } else {
                (0.0, 0.0)
            },
        }
    }

    pub fn borner(&self, r: ReglesPoet) -> ReglesPoet {
        ReglesPoet {
            meta: ReglesMeta {
                rendement_predation: r
                    .meta
                    .rendement_predation
                    .clamp(self.rendement_predation.0, self.rendement_predation.1),
                cout_machoire: r
                    .meta
                    .cout_machoire
                    .clamp(self.cout_machoire.0, self.cout_machoire.1),
                force_morsure: r
                    .meta
                    .force_morsure
                    .clamp(self.force_morsure.0, self.force_morsure.1),
                cout_vol: r.meta.cout_vol.clamp(self.cout_vol.0, self.cout_vol.1),
                cout_ailes_sol: r
                    .meta
                    .cout_ailes_sol
                    .clamp(self.cout_ailes_sol.0, self.cout_ailes_sol.1),
                cout_carapace: r
                    .meta
                    .cout_carapace
                    .clamp(self.cout_carapace.0, self.cout_carapace.1),
                cout_camouflage: r
                    .meta
                    .cout_camouflage
                    .clamp(self.cout_camouflage.0, self.cout_camouflage.1),
                cout_venin: r
                    .meta
                    .cout_venin
                    .clamp(self.cout_venin.0, self.cout_venin.1),
                amplitude_saison_debit: r
                    .meta
                    .amplitude_saison_debit
                    .clamp(self.amplitude_saison_debit.0, self.amplitude_saison_debit.1),
                part_toxiques: r
                    .meta
                    .part_toxiques
                    .clamp(self.part_toxiques.0, self.part_toxiques.1),
                seuil_speciation: r
                    .meta
                    .seuil_speciation
                    .clamp(self.seuil_speciation.0, self.seuil_speciation.1),
            },
            froid_nuit: r.froid_nuit.clamp(self.froid_nuit.0, self.froid_nuit.1),
            cout_froid_nord: r
                .cout_froid_nord
                .clamp(self.cout_froid_nord.0, self.cout_froid_nord.1),
            gradient_nord_sud: r
                .gradient_nord_sud
                .clamp(self.gradient_nord_sud.0, self.gradient_nord_sud.1),
            bonus_meute: r.bonus_meute.clamp(self.bonus_meute.0, self.bonus_meute.1),
            portee_signal: r
                .portee_signal
                .clamp(self.portee_signal.0, self.portee_signal.1),
            debit_nourriture: r
                .debit_nourriture
                .clamp(self.debit_nourriture.0, self.debit_nourriture.1),
            declin_memoire_rapide: r
                .declin_memoire_rapide
                .clamp(self.declin_memoire_rapide.0, self.declin_memoire_rapide.1),
            energie_objet_moyen: r
                .energie_objet_moyen
                .clamp(self.energie_objet_moyen.0, self.energie_objet_moyen.1),
            energie_objet_lourd: r
                .energie_objet_lourd
                .clamp(self.energie_objet_lourd.0, self.energie_objet_lourd.1),
            debit_objets_lourds: r
                .debit_objets_lourds
                .clamp(self.debit_objets_lourds.0, self.debit_objets_lourds.1),
        }
    }

    /// Représentation normalisée `[0 ; 1]^21` d'un profil environnemental,
    /// utilisée pour la distance de nouveauté `k`-NN et la sélection de paires
    /// distantes lors des transferts inter-niches.
    pub fn vecteur_normalise(&self, r: &ReglesPoet) -> [f32; DIM_ENV_POET] {
        let norm = |v: f32, b: (f32, f32)| -> f32 {
            let span = (b.1 - b.0).abs();
            if span <= 1e-6 {
                0.0
            } else {
                ((v - b.0) / span).clamp(0.0, 1.0)
            }
        };
        [
            norm(r.meta.rendement_predation, self.rendement_predation),
            norm(r.meta.cout_machoire, self.cout_machoire),
            norm(r.meta.force_morsure, self.force_morsure),
            norm(r.meta.cout_vol, self.cout_vol),
            norm(r.meta.cout_ailes_sol, self.cout_ailes_sol),
            norm(r.meta.cout_carapace, self.cout_carapace),
            norm(r.meta.cout_camouflage, self.cout_camouflage),
            norm(r.meta.cout_venin, self.cout_venin),
            norm(r.meta.amplitude_saison_debit, self.amplitude_saison_debit),
            norm(r.meta.part_toxiques, self.part_toxiques),
            norm(r.meta.seuil_speciation, self.seuil_speciation),
            norm(r.froid_nuit, self.froid_nuit),
            norm(r.cout_froid_nord, self.cout_froid_nord),
            norm(r.gradient_nord_sud, self.gradient_nord_sud),
            norm(r.bonus_meute, self.bonus_meute),
            norm(r.portee_signal, self.portee_signal),
            norm(r.debit_nourriture, self.debit_nourriture),
            norm(r.declin_memoire_rapide, self.declin_memoire_rapide),
            norm(r.energie_objet_moyen, self.energie_objet_moyen),
            norm(r.energie_objet_lourd, self.energie_objet_lourd),
            norm(r.debit_objets_lourds, self.debit_objets_lourds),
        ]
    }

    /// Distance euclidienne normalisée entre deux profils environnementaux.
    pub fn distance(&self, a: &ReglesPoet, b: &ReglesPoet) -> f64 {
        let va = self.vecteur_normalise(a);
        let vb = self.vecteur_normalise(b);
        let s: f64 = va
            .iter()
            .zip(vb.iter())
            .map(|(&x, &y)| {
                let d = f64::from(x) - f64::from(y);
                d * d
            })
            .sum();
        (s / DIM_ENV_POET as f64).sqrt()
    }

    /// Indice synthétique de sévérité écologique dans `[0 ; 1]` (lecture seule,
    /// télémétrie uniquement : froid, saisons, toxicité, gradient, meute,
    /// rareté de la nourriture).
    pub fn indice_difficulte(&self, r: &ReglesPoet) -> f32 {
        let v = self.vecteur_normalise(r);
        let rarete_nourriture = 1.0 - v[16];
        let somme = v[2] // force_morsure
            + v[8] // amplitude_saison
            + v[9] // part_toxiques
            + v[11] // froid_nuit
            + v[12] // cout_froid_nord
            + v[13] // gradient_nord_sud
            + v[14] // bonus_meute
            + rarete_nourriture;
        (somme / 8.0).clamp(0.0, 1.0)
    }
}

/// Mute un profil environnemental POET autour d'un parent viable (avec
/// `intensite` dans `]0 ; 1]`, par ex. `0,25` pour une mutation incrémentale
/// ou `0,55` pour diversifier la population initiale de niches).
pub fn muter_environnement(
    parent: ReglesPoet,
    bornes: &BornesPoet,
    intensite: f32,
    rng: &mut Generateur,
) -> ReglesPoet {
    let proba = (0.30 + 0.40 * intensite).clamp(0.25, 0.85);
    let mut mut_val = |v: f32, b: (f32, f32)| -> f32 {
        if !rng::tirer(rng, proba) {
            return v;
        }
        let span = b.1 - b.0;
        let delta = rng::gaussienne(rng, span * 0.22 * intensite);
        (v + delta).clamp(b.0, b.1)
    };
    bornes.borner(ReglesPoet {
        meta: ReglesMeta {
            rendement_predation: mut_val(
                parent.meta.rendement_predation,
                bornes.rendement_predation,
            ),
            cout_machoire: mut_val(parent.meta.cout_machoire, bornes.cout_machoire),
            force_morsure: mut_val(parent.meta.force_morsure, bornes.force_morsure),
            cout_vol: mut_val(parent.meta.cout_vol, bornes.cout_vol),
            cout_ailes_sol: mut_val(parent.meta.cout_ailes_sol, bornes.cout_ailes_sol),
            cout_carapace: mut_val(parent.meta.cout_carapace, bornes.cout_carapace),
            cout_camouflage: mut_val(parent.meta.cout_camouflage, bornes.cout_camouflage),
            cout_venin: mut_val(parent.meta.cout_venin, bornes.cout_venin),
            amplitude_saison_debit: mut_val(
                parent.meta.amplitude_saison_debit,
                bornes.amplitude_saison_debit,
            ),
            part_toxiques: mut_val(parent.meta.part_toxiques, bornes.part_toxiques),
            seuil_speciation: mut_val(parent.meta.seuil_speciation, bornes.seuil_speciation),
        },
        froid_nuit: mut_val(parent.froid_nuit, bornes.froid_nuit),
        cout_froid_nord: mut_val(parent.cout_froid_nord, bornes.cout_froid_nord),
        gradient_nord_sud: mut_val(parent.gradient_nord_sud, bornes.gradient_nord_sud),
        bonus_meute: mut_val(parent.bonus_meute, bornes.bonus_meute),
        portee_signal: mut_val(parent.portee_signal, bornes.portee_signal),
        debit_nourriture: mut_val(parent.debit_nourriture, bornes.debit_nourriture),
        declin_memoire_rapide: mut_val(parent.declin_memoire_rapide, bornes.declin_memoire_rapide),
        energie_objet_moyen: mut_val(parent.energie_objet_moyen, bornes.energie_objet_moyen),
        energie_objet_lourd: mut_val(parent.energie_objet_lourd, bornes.energie_objet_lourd),
        debit_objets_lourds: mut_val(parent.debit_objets_lourds, bornes.debit_objets_lourds),
    })
}

/// Archive FIFO des environnements explorés pour mesurer la nouveauté `k`-NN.
#[derive(Debug, Clone)]
pub struct ArchiveEnvironnements {
    capacite: usize,
    entrees: VecDeque<ReglesPoet>,
}

impl ArchiveEnvironnements {
    pub fn nouvelle(capacite: usize) -> Self {
        Self {
            capacite: capacite.max(1),
            entrees: VecDeque::with_capacity(capacite.max(1)),
        }
    }

    pub fn ajouter(&mut self, env: ReglesPoet) {
        if self.entrees.len() >= self.capacite {
            self.entrees.pop_front();
        }
        self.entrees.push_back(env);
    }

    pub fn nouveaute(&self, env: &ReglesPoet, bornes: &BornesPoet, k: usize) -> f64 {
        if self.entrees.is_empty() || k == 0 {
            return 1.0;
        }
        let mut dists: Vec<f64> = self
            .entrees
            .iter()
            .map(|e| bornes.distance(env, e))
            .collect();
        dists.sort_by(|a, b| a.total_cmp(b));
        let n = k.min(dists.len());
        dists[..n].iter().sum::<f64>() / n as f64
    }
}

/// Une niche co-évolutive POET : paire `(Environnement, Population)`.
struct NichePoet {
    id: usize,
    nom: String,
    age_iterations: usize,
    monde: Monde,
    bedau: SuiviBedau,
    bedau_nouv_cumul: u64,
    dernier_score: f64,
    dernier_mc_ok: bool,
    prochain_flux_clone: u64,
}

/// Bilan mesuré sur une fenêtre d'évolution d'une niche POET.
#[derive(Debug, Clone)]
pub struct BilanNiche {
    pub niche_id: usize,
    pub nom: String,
    pub age_iterations: usize,
    pub temps_s: f64,
    pub pop_fin: usize,
    pub herbivores_fin: usize,
    pub omnivores_fin: usize,
    pub carnivores_fin: usize,
    pub reensemencements_periode: u64,
    /// Réensemencements d'herbivores (hors béquilles prédateurs `carnivores_min`/`omnivores_min`).
    pub reensemencements_herbivores_periode: u64,
    pub naissances_periode: u64,
    pub morts_periode: u64,
    pub persistance_trophique: f64,
    pub nb_especes: u32,
    pub entropie_niches: f32,
    pub complexite_eff: f32,
    pub profondeur: f32,
    pub facultes: f32,
    pub bedau_tot: u64,
    pub bedau_moy: f32,
    pub bedau_nouv: u32,
    pub im_em_bits: f32,
    pub im_rec_bits: f32,
    /// Part `[0 ; 1]` de la population dotée d'une mémoire rapide V2.2 active.
    pub part_fast_weights: f32,
    /// Objets moyens/lourds fracturés pendant la fenêtre.
    pub objets_fractures_periode: u64,
    /// Objets lourds fracturés en coopération pendant la fenêtre.
    pub objets_fractures_coop_periode: u64,
    /// Vrai si au moins un module Substrat V2 (`memoire_rapide` ou `objets_physiques`) est actif.
    pub v2_actif: bool,
    pub regles: ReglesPoet,
    pub energie_exacte: bool,
}

/// Vérifie le **Critère Minimal de Viabilité** (*Minimal Criterion* de POET) :
/// rejette les environnements létaux (extinction / dépendance au plancher)
/// ainsi que les environnements triviaux (aucun renouvellement générationnel).
pub fn verifier_critere_minimal(bilan: &BilanNiche, pop_min_niche: usize) -> (bool, &'static str) {
    let seuil_pop = pop_min_niche.max(10);
    if bilan.pop_fin < seuil_pop {
        return (false, "letal_extinction");
    }
    // Les béquilles prédateurs (`carnivores_min` / `omnivores_min`) ne traduisent pas
    // l'extinction de l'écosystème ; seul un réensemencement massif d'herbivores
    // (> 15 ET > 25 % des naissances de la période) indique un environnement létal.
    if bilan.reensemencements_herbivores_periode > 15
        && bilan.reensemencements_herbivores_periode.saturating_mul(4) > bilan.naissances_periode
    {
        return (false, "letal_reensemencement");
    }
    if bilan.naissances_periode == 0 || bilan.morts_periode == 0 {
        return (false, "trivial_sans_renouvellement");
    }
    if bilan.herbivores_fin == 0 {
        return (false, "desequilibre_sans_proies");
    }
    (true, "ok")
}

/// Score d'innovation écologique 100 % agnostique (MODES + Bedau + persistance
/// trophique + richesse communicationnelle passive + télémétrie V2 passive).
///
/// Dé-saturé pour le Substrat V2 (étape `19g-2`) : normalisation logarithmique
/// de `complexite_eff` (`ln(1+x)/ln(901)`, ne sature plus à `80`) et échelle
/// étendue pour l'information mutuelle (`IM / 1,20`, ne sature plus à `0,35`).
pub fn calculer_score_poet(bilan: &BilanNiche, nouveaute_env: f64) -> f64 {
    if bilan.pop_fin == 0 {
        return 0.0;
    }
    let taux_re_herb = bilan.reensemencements_herbivores_periode as f64
        / (bilan.naissances_periode.max(1) as f64 + 10.0);
    let penalite_re = 1.0 / (1.0 + 4.0 * taux_re_herb);
    let comp_norm = ((1.0 + f64::from(bilan.complexite_eff.max(0.0))).ln() / (1.0f64 + 900.0).ln())
        .clamp(0.0, 1.25);
    let score_modes = (f64::from(bilan.entropie_niches) / 2.5).min(1.0) * 0.45
        + comp_norm * 0.35
        + (f64::from(bilan.facultes) / 6.0).min(1.0) * 0.20;
    let score_bedau = (f64::from(bilan.bedau_nouv) / 8.0).min(1.0) * 0.50
        + (f64::from(bilan.bedau_moy) / 10.0).min(1.0) * 0.50;
    let score_comm = (f64::from(bilan.im_em_bits + bilan.im_rec_bits) / 1.20).min(1.0);
    let score_nouv = nouveaute_env.min(1.0);

    let brut = if bilan.v2_actif {
        let s_fw = f64::from(bilan.part_fast_weights.clamp(0.0, 1.0));
        let s_obj = ((1.0 + bilan.objets_fractures_periode as f64).ln() / (1.0f64 + 20.0).ln())
            .clamp(0.0, 1.0);
        let s_coop = ((1.0 + bilan.objets_fractures_coop_periode as f64).ln()
            / (1.0f64 + 8.0).ln())
        .clamp(0.0, 1.0);
        let score_v2 = 0.35 * s_fw + 0.35 * s_obj + 0.30 * s_coop;
        0.25 * bilan.persistance_trophique
            + 0.25 * score_modes
            + 0.15 * score_bedau
            + 0.10 * score_comm
            + 0.15 * score_v2
            + 0.10 * score_nouv
    } else {
        0.30 * bilan.persistance_trophique
            + 0.30 * score_modes
            + 0.15 * score_bedau
            + 0.15 * score_comm
            + 0.10 * score_nouv
    };
    brut * penalite_re
}

/// Avance une niche de `horizon_s` secondes simulées et calcule son bilan.
fn evaluer_niche(niche: &mut NichePoet, horizon_s: f64) -> BilanNiche {
    let dt = f64::from(niche.monde.config().pas_de_temps);
    let total_pas = (horizon_s / dt).round().max(1.0) as u64;
    let pas_par_ech = (SECONDES_PAR_ECH / dt).round().max(1.0) as u64;

    let evo_avant = niche.monde.statistiques_evolution();
    let morts_avant = niche.monde.statistiques().morts;
    let proto_avant = niche.monde.stats_proto_langage().clone();
    let fract_avant = niche.monde.objets_fractures();
    let fract_coop_avant = niche.monde.objets_fractures_coop();
    let budget = niche.monde.energie_totale_exacte();

    let mut nb_ech = 0u32;
    let mut ech_coex = 0.0f64;
    let mut pas_fait = 0u64;
    while pas_fait < total_pas {
        let bloc = pas_par_ech.min(total_pas - pas_fait);
        for _ in 0..bloc {
            niche.monde.pas();
        }
        pas_fait += bloc;
        nb_ech += 1;

        let creatures = niche.monde.creatures();
        let mut h = 0usize;
        let mut c = 0usize;
        for cr in creatures {
            match cr.genome.classe() {
                Classe::Herbivore => h += 1,
                Classe::Carnivore | Classe::Omnivore => c += 1,
            }
        }
        if h >= 5 && c >= 2 {
            ech_coex += 1.0;
        } else if h >= 5 {
            ech_coex += 0.35;
        }
    }

    let creatures = niche.monde.creatures();
    let mut herbivores_fin = 0usize;
    let mut omnivores_fin = 0usize;
    let mut carnivores_fin = 0usize;
    for cr in creatures {
        match cr.genome.classe() {
            Classe::Herbivore => herbivores_fin += 1,
            Classe::Omnivore => omnivores_fin += 1,
            Classe::Carnivore => carnivores_fin += 1,
        }
    }

    let evo_apres = niche.monde.statistiques_evolution();
    let proto_apres = niche.monde.stats_proto_langage();
    let modes = calculer_modes(creatures, SEUIL_PERSISTANCE_GEN);
    let bedau = niche.bedau.enregistrer(creatures);
    niche.bedau_nouv_cumul += u64::from(bedau.nouvelle_activite);

    let cfg_niche = niche.monde.config();
    let v2_actif = cfg_niche.memoire_rapide.actif || cfg_niche.objets_physiques.actif;
    let part_fast_weights = if cfg_niche.memoire_rapide.actif && !creatures.is_empty() {
        let nb_fw = creatures
            .iter()
            .filter(|c| c.genome.capacite_memoire_rapide >= 0.05)
            .count();
        nb_fw as f32 / creatures.len() as f32
    } else {
        0.0
    };
    let objets_fractures_periode = niche.monde.objets_fractures().saturating_sub(fract_avant);
    let objets_fractures_coop_periode = niche
        .monde
        .objets_fractures_coop()
        .saturating_sub(fract_coop_avant);

    let energie_exacte = niche.monde.energie_totale_exacte() == budget;

    BilanNiche {
        niche_id: niche.id,
        nom: niche.nom.clone(),
        age_iterations: niche.age_iterations,
        temps_s: niche.monde.temps_simule(),
        pop_fin: creatures.len(),
        herbivores_fin,
        omnivores_fin,
        carnivores_fin,
        reensemencements_periode: evo_apres
            .reensemencements
            .saturating_sub(evo_avant.reensemencements),
        reensemencements_herbivores_periode: evo_apres.reensemencements_par_classe
            [Classe::Herbivore.rang()]
        .saturating_sub(evo_avant.reensemencements_par_classe[Classe::Herbivore.rang()]),
        naissances_periode: evo_apres.naissances.saturating_sub(evo_avant.naissances),
        morts_periode: niche.monde.statistiques().morts.saturating_sub(morts_avant),
        persistance_trophique: if nb_ech > 0 {
            ech_coex / f64::from(nb_ech)
        } else {
            0.0
        },
        nb_especes: modes.nb_especes,
        entropie_niches: modes.entropie_niches,
        complexite_eff: modes.complexite_effective,
        profondeur: modes.profondeur_cerveau_moy,
        facultes: modes.facultes_actives_moy,
        bedau_tot: bedau.activite_totale,
        bedau_moy: bedau.activite_moyenne,
        bedau_nouv: bedau.nouvelle_activite,
        im_em_bits: proto_apres.im_emission_delta_bits(&proto_avant),
        im_rec_bits: proto_apres.im_reception_delta_bits(&proto_avant),
        part_fast_weights,
        objets_fractures_periode,
        objets_fractures_coop_periode,
        v2_actif,
        regles: ReglesPoet::depuis_config(niche.monde.config()),
        energie_exacte,
    }
}

/// Sélectionne jusqu'à `nombre` individus élites/diversifiés d'un monde pour
/// transfert inter-niches (sans altérer le monde émetteur).
fn prelever_cohorte_transfert(
    monde: &Monde,
    nom_source: &str,
    nombre: usize,
    tour: usize,
) -> Vec<CreatureExportee> {
    let creatures = monde.creatures();
    if creatures.is_empty() || nombre == 0 {
        return Vec::new();
    }
    let mut pris: BTreeSet<u64> = BTreeSet::new();
    let mut cohorte = Vec::with_capacity(nombre);

    for k in 0..nombre {
        let candidates: Vec<_> = creatures
            .iter()
            .filter(|c| !c.morte && !pris.contains(&c.id))
            .collect();
        if candidates.is_empty() {
            break;
        }
        let c = match k % 4 {
            0 => candidates
                .iter()
                .max_by(|a, b| {
                    a.descendants
                        .cmp(&b.descendants)
                        .then_with(|| a.energie.cmp(&b.energie))
                        .then_with(|| b.id.cmp(&a.id))
                })
                .copied(),
            1 => candidates
                .iter()
                // Rendement parcimonieux anti-bloat (remplace le sélecteur pro-bloat
                // `cables + 2*caches`) : favorise les cerveaux économes qui collectent
                // réellement de l'énergie.
                .max_by(|a, b| {
                    let score_parc = |cr: &&genofauna_core::Creature| -> f64 {
                        let e = cr.energie_mangee.en_unites();
                        let pen = 1.0 + cr.genome.nombre_cables_actifs() as f64 / 160.0;
                        (1.0 + e) / pen
                    };
                    score_parc(a)
                        .total_cmp(&score_parc(b))
                        .then_with(|| a.descendants.cmp(&b.descendants))
                        .then_with(|| b.id.cmp(&a.id))
                })
                .copied(),
            2 => candidates
                .iter()
                .filter(|c| c.genome.classe() != Classe::Herbivore)
                .max_by_key(|c| (c.proies_tuees, c.descendants, c.energie))
                .or_else(|| candidates.iter().max_by_key(|c| c.age))
                .copied(),
            _ => {
                let idx = (tour.wrapping_mul(17) + k * 5) % candidates.len();
                Some(candidates[idx])
            }
        };
        if let Some(cr) = c {
            pris.insert(cr.id);
            let exp = CreatureExportee::depuis_creature(cr, nom_source.to_string());
            if exp.valider().is_ok() {
                cohorte.push(exp);
            }
        }
    }
    cohorte
}

/// Résumé JSON final de la campagne POET.
#[derive(Debug, Clone, Serialize)]
pub struct ResumePoet {
    pub iterations: usize,
    pub nb_niches: usize,
    pub environnements_crees: usize,
    pub environnements_admis_mc: usize,
    pub transferts_cohorte_reussis: usize,
    pub transferts_remplacement_reussis: usize,
    pub meilleure_niche: String,
    pub meilleur_score: f64,
    pub max_complexite_eff: f32,
    pub max_im_bits: f32,
    pub energie_exacte_partout: bool,
}

/// Construit les configurations de départ des `P` niches POET (en exploitant
/// tous les biomes d'un archipel s'il y en a plusieurs, puis en diversifiant
/// les pressions écologiques autour).
fn construire_configs_initiales(
    opt: &OptionsPoet,
    rng: &mut Generateur,
) -> Result<(Vec<(String, ConfigMonde)>, BornesPoet), String> {
    let mut bases: Vec<(String, ConfigMonde)> = Vec::new();
    if opt.ilot.is_none()
        && let Ok(arch) = charger_config_archipel(&opt.config)
        && !arch.ilots.is_empty()
    {
        for ilot in arch.ilots {
            bases.push((ilot.nom, ilot.config));
        }
    }
    if bases.is_empty() {
        let cfg = charger_config_reference(&opt.config, opt.ilot.as_deref())?;
        bases.push(("base".to_string(), cfg));
    }

    // Redimensionnement optionnel à densité constante pour explorer vite.
    if let Some(taille) = opt.taille {
        for (_, cfg) in &mut bases {
            *cfg = redimensionner_a_densite_constante(cfg, taille);
        }
    }

    let bornes = BornesPoet::pour_config(&bases[0].1);
    let mut resultat = Vec::with_capacity(opt.niches);

    for i in 0..opt.niches {
        let (nom_base, cfg_base) = &bases[i % bases.len()];
        let mut cfg = cfg_base.clone();
        cfg.graine = opt.graine.wrapping_add((i as u64 + 1) * 1009);
        if i >= bases.len() {
            let env_base = ReglesPoet::depuis_config(&cfg);
            let env_mut = muter_environnement(env_base, &bornes, 0.55, rng);
            env_mut.appliquer_a(&mut cfg);
        }
        cfg.valider()
            .map_err(|e| format!("configuration niche {i} invalide : {e}"))?;
        let nom = if i < bases.len() {
            format!("{nom_base}_n{i}")
        } else {
            format!("{nom_base}_v{i}")
        };
        resultat.push((nom, cfg));
    }

    Ok((resultat, bornes))
}

/// Exécute la boucle ouverte POET (`genofauna-lab poet`).
pub fn commande_poet(opt: &OptionsPoet) -> Result<ResumePoet, String> {
    if opt.niches < 2 {
        return Err("POET nécessite au moins 2 niches (--niches >= 2)".to_string());
    }
    if opt.iterations == 0 {
        return Err("--iterations doit être >= 1".to_string());
    }
    if !opt.horizon.is_finite() || opt.horizon <= 0.0 {
        return Err("--horizon doit être > 0".to_string());
    }

    let mut transport_grille: Option<Box<dyn TransportGrille>> =
        match (&opt.relais, &opt.dossier_partage) {
            (Some(url), None) => Some(Box::new(TransportHttp::nouveau(url)?)),
            (None, Some(dir)) => Some(Box::new(TransportDossierPartage::nouveau(
                dir,
                &opt.noeud_id,
            )?)),
            (Some(_), Some(_)) => {
                return Err(
                    "choisir un seul transport Grille : --relais OU --dossier-partage".to_string(),
                );
            }
            (None, None) => None,
        };

    let mut rng_poet = rng::creer(opt.graine);
    let (configs_init, bornes) = construire_configs_initiales(opt, &mut rng_poet)?;

    let pop_depart: Option<Vec<(Genome, u32)>> = if opt.population_depart.is_empty() {
        None
    } else {
        let mut liste = Vec::with_capacity(opt.population_depart.len());
        for (chemin, n) in &opt.population_depart {
            liste.push((lire_genome(chemin)?, *n));
        }
        Some(liste)
    };

    let mut archive_env = ArchiveEnvironnements::nouvelle(CAPACITE_ARCHIVE_ENV);
    let mut niches: Vec<NichePoet> = Vec::with_capacity(opt.niches);
    let mut prochain_id_niche = 0usize;

    for (nom, cfg) in configs_init {
        archive_env.ajouter(ReglesPoet::depuis_config(&cfg));
        let monde = match &pop_depart {
            Some(pop) => {
                let (m, _) = Monde::nouveau_avec_population(cfg, pop.clone())
                    .map_err(|e| format!("création niche « {nom} » : {e}"))?;
                m
            }
            None => Monde::nouveau(cfg).map_err(|e| format!("création niche « {nom} » : {e}"))?,
        };
        niches.push(NichePoet {
            id: prochain_id_niche,
            nom,
            age_iterations: 0,
            monde,
            bedau: SuiviBedau::default(),
            bedau_nouv_cumul: 0,
            dernier_score: 0.0,
            dernier_mc_ok: true,
            prochain_flux_clone: 1,
        });
        prochain_id_niche += 1;
    }

    fs::create_dir_all(&opt.sortie)
        .map_err(|e| format!("impossible de créer « {} » : {e}", opt.sortie.display()))?;

    let mut csv_hist = BufWriter::new(
        File::create(opt.sortie.join("historique-poet.csv"))
            .map_err(|e| format!("impossible de créer historique-poet.csv : {e}"))?,
    );
    writeln!(csv_hist, "{ENTETE_HISTORIQUE_POET}")
        .map_err(|e| format!("écriture historique-poet.csv : {e}"))?;

    let mut csv_trans = BufWriter::new(
        File::create(opt.sortie.join("transferts-poet.csv"))
            .map_err(|e| format!("impossible de créer transferts-poet.csv : {e}"))?,
    );
    writeln!(csv_trans, "{ENTETE_TRANSFERTS_POET}")
        .map_err(|e| format!("écriture transferts-poet.csv : {e}"))?;

    println!(
        "=== POET OUVERT MULTI-ÎLOTS (Étape 14c) : {} niches, {} itérations × {:.0} s, mode = {} ===",
        opt.niches,
        opt.iterations,
        opt.horizon,
        if opt.sequentiel {
            "séquentiel"
        } else {
            "parallèle (rayon)"
        }
    );

    let chrono = Instant::now();

    // Phase d'amorçage optionnelle (stabilisation initiale avant coupure des béquilles).
    if opt.amorcage > 0.0 {
        let amorcage = opt.amorcage;
        if opt.sequentiel {
            for n in &mut niches {
                let _ = evaluer_niche(n, amorcage);
                if opt.sans_bequilles {
                    n.monde.desactiver_bequilles_predateurs();
                }
            }
        } else {
            niches.par_iter_mut().for_each(|n| {
                let _ = evaluer_niche(n, amorcage);
                if opt.sans_bequilles {
                    n.monde.desactiver_bequilles_predateurs();
                }
            });
        }
    } else if opt.sans_bequilles {
        for n in &mut niches {
            n.monde.desactiver_bequilles_predateurs();
        }
    }

    let mut environnements_crees = 0usize;
    let mut environnements_admis_mc = 0usize;
    let mut transferts_cohorte_reussis = 0usize;
    let mut transferts_remplacement_reussis = 0usize;
    let mut max_complexite_eff = 0.0f32;
    let mut max_im_bits = 0.0f32;
    let mut energie_exacte_partout = true;

    let horizon_essai = (opt.horizon * 0.35).max(90.0).min(opt.horizon);

    for iter in 1..=opt.iterations {
        // 1. Étape d'optimisation locale en parallèle sur toutes les niches.
        let bilans: Vec<BilanNiche> = if opt.sequentiel {
            niches
                .iter_mut()
                .map(|n| {
                    n.age_iterations += 1;
                    evaluer_niche(n, opt.horizon)
                })
                .collect()
        } else {
            niches
                .par_iter_mut()
                .map(|n| {
                    n.age_iterations += 1;
                    evaluer_niche(n, opt.horizon)
                })
                .collect()
        };

        let mut scores = Vec::with_capacity(niches.len());
        let mut nb_mc_ok = 0usize;
        for (niche, bilan) in niches.iter_mut().zip(&bilans) {
            if !bilan.energie_exacte {
                energie_exacte_partout = false;
            }
            let pop_min_mc = (niche.monde.config().evolution.population_min as usize / 2).max(12);
            let (mc_ok, mc_raison) = verifier_critere_minimal(bilan, pop_min_mc);
            let nouv = archive_env.nouveaute(&bilan.regles, &bornes, K_VOISINS_ENV);
            let diff = bornes.indice_difficulte(&bilan.regles);
            let score = calculer_score_poet(bilan, nouv);
            niche.dernier_score = score;
            niche.dernier_mc_ok = mc_ok;
            if mc_ok {
                nb_mc_ok += 1;
            }
            max_complexite_eff = max_complexite_eff.max(bilan.complexite_eff);
            max_im_bits = max_im_bits.max(bilan.im_em_bits + bilan.im_rec_bits);
            scores.push((score, mc_ok));

            writeln!(
                csv_hist,
                "{},{},{},{},{:.1},{:.4},{},{},{:.3},{:.3},{},{},{},{},{},{},{},{},{:.3},{:.2},{:.2},{:.2},{},{:.2},{},{:.4},{:.4},{:.3},{:.3},{:.3},{:.3},{:.1},{:.1},{:.3},{:.1},{:.3},{:.3},{:.5},{:.1},{:.1},{:.3},{:.3},{},{},{}",
                iter,
                bilan.niche_id,
                bilan.nom,
                bilan.age_iterations,
                bilan.temps_s,
                score,
                u8::from(mc_ok),
                mc_raison,
                diff,
                nouv,
                bilan.pop_fin,
                bilan.herbivores_fin,
                bilan.omnivores_fin,
                bilan.carnivores_fin,
                bilan.reensemencements_periode,
                bilan.naissances_periode,
                bilan.morts_periode,
                bilan.nb_especes,
                bilan.entropie_niches,
                bilan.complexite_eff,
                bilan.profondeur,
                bilan.facultes,
                bilan.bedau_tot,
                bilan.bedau_moy,
                bilan.bedau_nouv,
                bilan.im_em_bits,
                bilan.im_rec_bits,
                bilan.regles.froid_nuit,
                bilan.regles.cout_froid_nord,
                bilan.regles.gradient_nord_sud,
                bilan.regles.bonus_meute,
                bilan.regles.portee_signal,
                bilan.regles.debit_nourriture,
                bilan.regles.meta.rendement_predation,
                bilan.regles.meta.force_morsure,
                bilan.regles.meta.part_toxiques,
                bilan.regles.meta.amplitude_saison_debit,
                bilan.regles.declin_memoire_rapide,
                bilan.regles.energie_objet_moyen,
                bilan.regles.energie_objet_lourd,
                bilan.regles.debit_objets_lourds,
                bilan.part_fast_weights,
                bilan.objets_fractures_periode,
                bilan.objets_fractures_coop_periode,
                bilan.reensemencements_herbivores_periode,
            )
            .map_err(|e| format!("écriture historique-poet.csv : {e}"))?;
        }

        // 2. Transfert inter-environnements POET (tous les `periode_transfert`).
        if opt.periode_transfert > 0 && iter % opt.periode_transfert == 0 {
            let nb = niches.len();
            // Prépare les cohortes et les paires (source -> cible) avant mutation.
            let mut transferts_cohorte: Vec<(usize, usize, f64, Vec<CreatureExportee>)> =
                Vec::new();
            let mut candidats_remplacement: Vec<(usize, usize, f64)> = Vec::new();

            for cible in 0..nb {
                // Choisit la source la plus pertinente : forte innovation + distance env.
                let env_cible = ReglesPoet::depuis_config(niches[cible].monde.config());
                let mut meilleure_src: Option<(usize, f64, f64)> = None;
                for (src, niche_src) in niches.iter().enumerate() {
                    if src == cible || !niche_src.dernier_mc_ok {
                        continue;
                    }
                    let env_src = ReglesPoet::depuis_config(niche_src.monde.config());
                    let dist = bornes.distance(&env_src, &env_cible);
                    let affinite = niche_src.dernier_score * (0.5 + dist);
                    if meilleure_src.is_none_or(|(_, best, _)| affinite > best) {
                        meilleure_src = Some((src, affinite, dist));
                    }
                }
                if let Some((src, _, dist)) = meilleure_src {
                    if !niches[cible].dernier_mc_ok {
                        candidats_remplacement.push((src, cible, dist));
                    } else if opt.migrants_transfert > 0 {
                        let cohorte = prelever_cohorte_transfert(
                            &niches[src].monde,
                            &niches[src].nom,
                            opt.migrants_transfert,
                            iter + cible,
                        );
                        if !cohorte.is_empty() {
                            transferts_cohorte.push((src, cible, dist, cohorte));
                        }
                    }
                }
            }

            // 2a. Transferts doux par cohorte (conservation exacte de l'énergie).
            for (src, cible, dist, cohorte) in transferts_cohorte {
                let nom_src = niches[src].nom.clone();
                let nom_cible = niches[cible].nom.clone();
                let mut injectes = 0usize;
                for m in &cohorte {
                    if niches[cible].monde.importer_creature_manuelle(m).is_ok() {
                        injectes += 1;
                    }
                }
                if injectes > 0 {
                    transferts_cohorte_reussis += 1;
                }
                let _ = writeln!(
                    csv_trans,
                    "{iter},cohorte,{nom_src},{nom_cible},{dist:.3},{injectes},{},immigration_inter_niche",
                    u8::from(injectes > 0)
                );
            }

            // 2b. Transferts directs (remplacement lamarckien pour niches hors MC).
            for (src, cible, dist) in candidats_remplacement {
                let env_cible = ReglesPoet::depuis_config(niches[cible].monde.config());
                let nom_src = niches[src].nom.clone();
                let nom_cible = niches[cible].nom.clone();
                let mut clone = niches[src].monde.clone();
                niches[src].prochain_flux_clone += 1;
                let flux = niches[src].prochain_flux_clone;
                clone.deriver_pour_clone(
                    opt.graine
                        .wrapping_add((iter as u64) * 7919 + (cible as u64) * 97),
                    flux,
                );
                if clone.appliquer_regles_poet(env_cible).is_ok() {
                    let mut essai = NichePoet {
                        id: niches[cible].id,
                        nom: nom_cible.clone(),
                        age_iterations: niches[cible].age_iterations,
                        monde: clone,
                        bedau: SuiviBedau::default(),
                        bedau_nouv_cumul: 0,
                        dernier_score: 0.0,
                        dernier_mc_ok: false,
                        prochain_flux_clone: 1,
                    };
                    let b_essai = evaluer_niche(&mut essai, horizon_essai);
                    let pop_min_mc =
                        (essai.monde.config().evolution.population_min as usize / 2).max(12);
                    let (ok_mc, raison) = verifier_critere_minimal(&b_essai, pop_min_mc);
                    let score_essai = calculer_score_poet(
                        &b_essai,
                        archive_env.nouveaute(&b_essai.regles, &bornes, K_VOISINS_ENV),
                    );
                    let accepte = ok_mc && score_essai > niches[cible].dernier_score;
                    if accepte {
                        essai.dernier_score = score_essai;
                        essai.dernier_mc_ok = true;
                        niches[cible] = essai;
                        transferts_remplacement_reussis += 1;
                    }
                    let _ = writeln!(
                        csv_trans,
                        "{iter},remplacement,{nom_src},{nom_cible},{dist:.3},0,{},score={score_essai:.3}_{raison}",
                        u8::from(accepte)
                    );
                }
            }
        }

        // 3. Création de nouveaux environnements (curriculum ouvert POET).
        if opt.periode_env > 0 && iter % opt.periode_env == 0 && iter < opt.iterations {
            let parents_viables: Vec<usize> = niches
                .iter()
                .enumerate()
                .filter(|(_, n)| n.dernier_mc_ok)
                .map(|(i, _)| i)
                .collect();

            if !parents_viables.is_empty() {
                let nb_candidats = 3usize.min(parents_viables.len().max(1));
                let mut essais: Vec<(usize, ReglesPoet, f64, Monde)> = Vec::new();

                for c_idx in 0..nb_candidats {
                    let parent_rang = parents_viables[(iter + c_idx) % parents_viables.len()];
                    let env_parent = ReglesPoet::depuis_config(niches[parent_rang].monde.config());
                    let env_enfant = muter_environnement(env_parent, &bornes, 0.35, &mut rng_poet);
                    let nouv = archive_env.nouveaute(&env_enfant, &bornes, K_VOISINS_ENV);
                    let mut clone = niches[parent_rang].monde.clone();
                    niches[parent_rang].prochain_flux_clone += 1;
                    let flux = niches[parent_rang].prochain_flux_clone;
                    clone.deriver_pour_clone(
                        opt.graine
                            .wrapping_add((iter as u64) * 13_337 + (c_idx as u64) * 313),
                        flux,
                    );
                    if clone.appliquer_regles_poet(env_enfant).is_ok() {
                        environnements_crees += 1;
                        essais.push((parent_rang, env_enfant, nouv, clone));
                    }
                }

                // Évalue les candidats en parallèle pour tester le Critère Minimal.
                let resultats_essais: Vec<(f64, bool, f64, NichePoet)> = if opt.sequentiel {
                    essais
                        .into_iter()
                        .enumerate()
                        .map(|(k, (_, _, nouv, monde_e))| {
                            let mut cand = NichePoet {
                                id: prochain_id_niche + k,
                                nom: format!("poet_it{iter}_n{}", prochain_id_niche + k),
                                age_iterations: 0,
                                monde: monde_e,
                                bedau: SuiviBedau::default(),
                                bedau_nouv_cumul: 0,
                                dernier_score: 0.0,
                                dernier_mc_ok: false,
                                prochain_flux_clone: 1,
                            };
                            let b = evaluer_niche(&mut cand, horizon_essai);
                            let pop_min =
                                (cand.monde.config().evolution.population_min as usize / 2).max(12);
                            let (ok, _) = verifier_critere_minimal(&b, pop_min);
                            let sc = calculer_score_poet(&b, nouv);
                            cand.dernier_score = sc;
                            cand.dernier_mc_ok = ok;
                            (nouv, ok, sc, cand)
                        })
                        .collect()
                } else {
                    essais
                        .into_par_iter()
                        .enumerate()
                        .map(|(k, (_, _, nouv, monde_e))| {
                            let mut cand = NichePoet {
                                id: prochain_id_niche + k,
                                nom: format!("poet_it{iter}_n{}", prochain_id_niche + k),
                                age_iterations: 0,
                                monde: monde_e,
                                bedau: SuiviBedau::default(),
                                bedau_nouv_cumul: 0,
                                dernier_score: 0.0,
                                dernier_mc_ok: false,
                                prochain_flux_clone: 1,
                            };
                            let b = evaluer_niche(&mut cand, horizon_essai);
                            let pop_min =
                                (cand.monde.config().evolution.population_min as usize / 2).max(12);
                            let (ok, _) = verifier_critere_minimal(&b, pop_min);
                            let sc = calculer_score_poet(&b, nouv);
                            cand.dernier_score = sc;
                            cand.dernier_mc_ok = ok;
                            (nouv, ok, sc, cand)
                        })
                        .collect()
                };
                prochain_id_niche += resultats_essais.len();

                // Admet le candidat viable le plus nouveau en remplaçant la niche
                // la moins performante (tout en protégeant l'élite).
                let mut admis: Vec<(f64, NichePoet)> = resultats_essais
                    .into_iter()
                    .filter(|(_, ok, _, _)| *ok)
                    .map(|(nouv, _, _, n)| (nouv, n))
                    .collect();
                admis.sort_by(|a, b| b.0.total_cmp(&a.0));

                if let Some((nouv, nouvelle_niche)) = admis.into_iter().next() {
                    environnements_admis_mc += 1;
                    archive_env.ajouter(ReglesPoet::depuis_config(nouvelle_niche.monde.config()));
                    // Trouve la pire niche remplaçable (jamais la n°1 au score).
                    let meilleure = niches
                        .iter()
                        .enumerate()
                        .max_by(|(_, a), (_, b)| a.dernier_score.total_cmp(&b.dernier_score))
                        .map_or(0, |(i, _)| i);
                    if let Some((pire_idx, _)) = niches
                        .iter()
                        .enumerate()
                        .filter(|&(i, _)| i != meilleure)
                        .min_by(|(_, a), (_, b)| {
                            a.dernier_mc_ok
                                .cmp(&b.dernier_mc_ok)
                                .then_with(|| a.dernier_score.total_cmp(&b.dernier_score))
                        })
                    {
                        let ancien_nom = niches[pire_idx].nom.clone();
                        let nouveau_nom = nouvelle_niche.nom.clone();
                        niches[pire_idx] = nouvelle_niche;
                        let _ = writeln!(
                            csv_trans,
                            "{iter},nouvel_env,{ancien_nom},{nouveau_nom},{nouv:.3},0,1,admis_mc"
                        );
                    }
                }
            }
        }

        // 4. Pont optionnel avec le Mode Grille distribué (14b).
        if let Some(ref mut transport) = transport_grille {
            let mut migrants_sortants = Vec::new();
            let meilleure_idx = niches
                .iter()
                .enumerate()
                .max_by(|(_, a), (_, b)| a.dernier_score.total_cmp(&b.dernier_score))
                .map_or(0, |(i, _)| i);
            for exp in prelever_cohorte_transfert(
                &niches[meilleure_idx].monde,
                &niches[meilleure_idx].nom,
                2,
                iter,
            ) {
                migrants_sortants.push(MigrantGrille {
                    noeud_source: opt.noeud_id.clone(),
                    ilot_source: niches[meilleure_idx].nom.clone(),
                    temps_source_s: niches[meilleure_idx].monde.temps_simule(),
                    profil: Some(deduire_profil_config(&opt.config)),
                    creature: exp,
                });
            }
            let pop_tot: u64 = niches
                .iter()
                .map(|n| n.monde.creatures().len() as u64)
                .sum();
            let bilan_grille = BilanNoeud {
                noeud_id: opt.noeud_id.clone(),
                temps_s: niches[0].monde.temps_simule(),
                population: pop_tot,
                nb_ilots: niches.len(),
                especes_moy: bilans.iter().map(|b| b.nb_especes as f32).sum::<f32>()
                    / bilans.len() as f32,
                complexite_moy: bilans.iter().map(|b| b.complexite_eff).sum::<f32>()
                    / bilans.len() as f32,
                bedau_tot: bilans.iter().map(|b| b.bedau_tot).sum(),
                bedau_nouv_cumul: niches.iter().map(|n| n.bedau_nouv_cumul).sum(),
                migrants_envoyes: migrants_sortants.len() as u64,
                migrants_recus: 0,
                migrants_refuses: 0,
                energie_exacte: energie_exacte_partout,
                horodatage_unix_s: 0,
            };
            let paquet = PaquetMigrants {
                version: VERSION_PROTOCOLE_GRILLE,
                profil: Some(deduire_profil_config(&opt.config)),
                noeud_source: opt.noeud_id.clone(),
                temps_s: bilan_grille.temps_s,
                migrants: migrants_sortants,
                bilan: Some(bilan_grille.clone()),
            };
            let _ = transport.pousser(&paquet);
            if let Ok(entrants) = transport.tirer(&opt.noeud_id, 4, Some(&bilan_grille)) {
                for (k, m) in entrants.into_iter().enumerate() {
                    let cible = (iter + k) % niches.len();
                    let _ = niches[cible].monde.importer_creature_manuelle(&m.creature);
                }
            }
        }

        let _ = csv_hist.flush();
        let _ = csv_trans.flush();

        let score_max = scores.iter().map(|(s, _)| *s).fold(0.0f64, f64::max);
        let comp_max_iter = bilans
            .iter()
            .map(|b| b.complexite_eff)
            .fold(0.0f32, f32::max);
        let bedau_nouv_iter: u32 = bilans.iter().map(|b| b.bedau_nouv).sum();
        println!(
            "  POET it {:>2}/{} | MC viable {}/{} | score max {:.3} | comp max {:.1} | Bedau +{} | env admis {} | transferts {}/{}",
            iter,
            opt.iterations,
            nb_mc_ok,
            niches.len(),
            score_max,
            comp_max_iter,
            bedau_nouv_iter,
            environnements_admis_mc,
            transferts_cohorte_reussis,
            transferts_remplacement_reussis
        );
    }

    // Export final de chaque niche (compatible playback / palier1) + champions.
    let dir_niches = opt.sortie.join("niches");
    let dir_champions = opt.sortie.join("champions");
    fs::create_dir_all(&dir_niches)
        .map_err(|e| format!("impossible de créer « {} » : {e}", dir_niches.display()))?;
    fs::create_dir_all(&dir_champions)
        .map_err(|e| format!("impossible de créer « {} » : {e}", dir_champions.display()))?;

    let mut meilleur_herb: Option<(u32, Genome)> = None;
    let mut meilleur_omni: Option<(u32, Genome)> = None;
    let mut meilleur_carn: Option<(u32, Genome)> = None;
    let mut plus_complexe: Option<(usize, Genome)> = None;

    for niche in &niches {
        let dir_n = dir_niches.join(&niche.nom);
        fs::create_dir_all(&dir_n)
            .map_err(|e| format!("impossible de créer « {} » : {e}", dir_n.display()))?;
        let pop = entrees_de_la_population(&niche.monde);
        ecrire_json(&dir_n.join("population-final.json"), &pop)?;
        ecrire_json(&dir_n.join("archive-final.json"), niche.monde.archive())?;
        if let Ok(toml_txt) = toml::to_string_pretty(niche.monde.config()) {
            let _ = fs::write(dir_n.join("config.toml"), toml_txt);
        }

        for c in niche.monde.creatures() {
            let cables = c.genome.nombre_cables_actifs() + 2 * c.genome.neurones_caches.len();
            if plus_complexe
                .as_ref()
                .is_none_or(|(best, _)| cables > *best)
            {
                plus_complexe = Some((cables, c.genome.clone()));
            }
            match c.genome.classe() {
                Classe::Herbivore => {
                    if meilleur_herb
                        .as_ref()
                        .is_none_or(|(d, _)| c.descendants > *d)
                    {
                        meilleur_herb = Some((c.descendants, c.genome.clone()));
                    }
                }
                Classe::Omnivore => {
                    if meilleur_omni
                        .as_ref()
                        .is_none_or(|(d, _)| c.descendants > *d)
                    {
                        meilleur_omni = Some((c.descendants, c.genome.clone()));
                    }
                }
                Classe::Carnivore => {
                    if meilleur_carn
                        .as_ref()
                        .is_none_or(|(d, _)| c.proies_tuees > *d)
                    {
                        meilleur_carn = Some((c.proies_tuees, c.genome.clone()));
                    }
                }
            }
        }
    }

    if let Some((_, g)) = meilleur_herb {
        ecrire_json(&dir_champions.join("herbivore-poet.json"), &g)?;
    }
    if let Some((_, g)) = meilleur_omni {
        ecrire_json(&dir_champions.join("omnivore-poet.json"), &g)?;
    }
    if let Some((_, g)) = meilleur_carn {
        ecrire_json(&dir_champions.join("carnivore-poet.json"), &g)?;
    }
    if let Some((_, g)) = plus_complexe {
        ecrire_json(&dir_champions.join("cerveau-complexe-poet.json"), &g)?;
    }

    let meilleure = niches
        .iter()
        .max_by(|a, b| a.dernier_score.total_cmp(&b.dernier_score))
        .unwrap();
    let resume = ResumePoet {
        iterations: opt.iterations,
        nb_niches: niches.len(),
        environnements_crees,
        environnements_admis_mc,
        transferts_cohorte_reussis,
        transferts_remplacement_reussis,
        meilleure_niche: meilleure.nom.clone(),
        meilleur_score: meilleure.dernier_score,
        max_complexite_eff,
        max_im_bits,
        energie_exacte_partout,
    };
    ecrire_json_atomique(&opt.sortie.join("resume-poet.json"), &resume)?;

    println!(
        "POET terminé en {:.2} s | meilleure niche : {} (score {:.3}) | comp max {:.1} | énergie exacte : {}",
        chrono.elapsed().as_secs_f64(),
        resume.meilleure_niche,
        resume.meilleur_score,
        resume.max_complexite_eff,
        if resume.energie_exacte_partout {
            "OK"
        } else {
            "ERREUR"
        }
    );
    Ok(resume)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dossier_test(nom: &str) -> PathBuf {
        let p =
            std::env::temp_dir().join(format!("genofauna-test-poet-{nom}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn mutation_environnement_poet_reste_dans_les_bornes_et_est_deterministe() {
        let cfg = ConfigMonde::default();
        let bornes = BornesPoet::pour_config(&cfg);
        let base = ReglesPoet::depuis_config(&cfg);

        let mut g1 = rng::creer(143);
        let mut g2 = rng::creer(143);
        let m1 = muter_environnement(base, &bornes, 0.5, &mut g1);
        let m2 = muter_environnement(base, &bornes, 0.5, &mut g2);
        assert_eq!(m1, m2);
        assert!(bornes.distance(&base, &m1) > 0.0);

        let mut cfg_test = cfg.clone();
        m1.appliquer_a(&mut cfg_test);
        cfg_test
            .valider()
            .expect("un environnement POET muté doit toujours être valide");
    }

    #[test]
    fn critere_minimal_filtre_extinction_et_stagnation() {
        let cfg = ConfigMonde::default();
        let base = BilanNiche {
            niche_id: 0,
            nom: "test".to_string(),
            age_iterations: 1,
            temps_s: 300.0,
            pop_fin: 40,
            herbivores_fin: 35,
            omnivores_fin: 2,
            carnivores_fin: 3,
            reensemencements_periode: 0,
            reensemencements_herbivores_periode: 0,
            naissances_periode: 12,
            morts_periode: 8,
            persistance_trophique: 1.0,
            nb_especes: 6,
            entropie_niches: 1.2,
            complexite_eff: 30.0,
            profondeur: 3.0,
            facultes: 4.0,
            bedau_tot: 15,
            bedau_moy: 2.5,
            bedau_nouv: 2,
            im_em_bits: 0.05,
            im_rec_bits: 0.04,
            part_fast_weights: 0.0,
            objets_fractures_periode: 0,
            objets_fractures_coop_periode: 0,
            v2_actif: false,
            regles: ReglesPoet::depuis_config(&cfg),
            energie_exacte: true,
        };
        assert_eq!(verifier_critere_minimal(&base, 12), (true, "ok"));

        let mut letal = base.clone();
        letal.pop_fin = 3;
        assert!(!verifier_critere_minimal(&letal, 12).0);

        let mut trivial = base.clone();
        trivial.naissances_periode = 0;
        assert!(!verifier_critere_minimal(&trivial, 12).0);

        // Les béquilles prédateurs (reensemencements globaux élevés, 0 herbivore réensemencé)
        // ne doivent ni bloquer le critère minimal ni écraser le score POET.
        let mut bequilles = base.clone();
        bequilles.reensemencements_periode = 250;
        bequilles.reensemencements_herbivores_periode = 0;
        assert_eq!(verifier_critere_minimal(&bequilles, 12), (true, "ok"));
        assert!(
            (calculer_score_poet(&bequilles, 0.5) - calculer_score_poet(&base, 0.5)).abs() < 1e-12
        );

        // Un réensemencement massif d'herbivores (> 15 et > 25 % des naissances) est rejeté et pénalisé.
        let mut extinction_herb = base.clone();
        extinction_herb.reensemencements_periode = 20;
        extinction_herb.reensemencements_herbivores_periode = 20;
        assert_eq!(
            verifier_critere_minimal(&extinction_herb, 12),
            (false, "letal_reensemencement")
        );
        assert!(calculer_score_poet(&extinction_herb, 0.5) < calculer_score_poet(&base, 0.5) * 0.5);

        // 20 herbivores réensemencés sur 1 000 naissances (2 %) restent viables.
        let mut faible_part = base;
        faible_part.naissances_periode = 1000;
        faible_part.reensemencements_periode = 20;
        faible_part.reensemencements_herbivores_periode = 20;
        assert_eq!(verifier_critere_minimal(&faible_part, 12), (true, "ok"));
    }

    #[test]
    fn commande_poet_court_deterministe_parallele_vs_sequentiel() {
        let dir_seq = dossier_test("seq");
        let dir_par = dossier_test("par");
        let config =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../config/archipel-2x2.toml");

        let r_seq = commande_poet(&OptionsPoet {
            config: config.clone(),
            ilot: None,
            niches: 2,
            iterations: 2,
            horizon: 30.0,
            amorcage: 0.0,
            periode_transfert: 1,
            periode_env: 1,
            migrants_transfert: 2,
            taille: Some(120),
            graine: 77,
            sans_bequilles: false,
            population_depart: Vec::new(),
            sortie: dir_seq.clone(),
            sequentiel: true,
            relais: None,
            dossier_partage: None,
            noeud_id: "poet-test".to_string(),
        })
        .unwrap();

        let r_par = commande_poet(&OptionsPoet {
            config,
            ilot: None,
            niches: 2,
            iterations: 2,
            horizon: 30.0,
            amorcage: 0.0,
            periode_transfert: 1,
            periode_env: 1,
            migrants_transfert: 2,
            taille: Some(120),
            graine: 77,
            sans_bequilles: false,
            population_depart: Vec::new(),
            sortie: dir_par.clone(),
            sequentiel: false,
            relais: None,
            dossier_partage: None,
            noeud_id: "poet-test".to_string(),
        })
        .unwrap();

        assert!(r_seq.energie_exacte_partout);
        assert!(r_par.energie_exacte_partout);
        assert_eq!(r_seq.meilleure_niche, r_par.meilleure_niche);
        assert!((r_seq.meilleur_score - r_par.meilleur_score).abs() < 1e-6);
        assert_eq!(
            r_seq.transferts_cohorte_reussis,
            r_par.transferts_cohorte_reussis
        );
        assert!(dir_seq.join("historique-poet.csv").exists());
        assert!(dir_seq.join("transferts-poet.csv").exists());
        assert!(dir_seq.join("resume-poet.json").exists());

        let _ = fs::remove_dir_all(&dir_seq);
        let _ = fs::remove_dir_all(&dir_par);
    }

    #[test]
    fn poet_v2_curseurs_score_desature_et_cohorte_anti_bloat() {
        // 1. Les 4 curseurs V2 mutent dans leurs bornes quand les modules sont actifs.
        let mut cfg = ConfigMonde::default();
        cfg.memoire_rapide.actif = true;
        cfg.objets_physiques.actif = true;
        let bornes = BornesPoet::pour_config(&cfg);
        assert!(bornes.declin_memoire_rapide.1 > 0.0);
        assert!(bornes.energie_objet_lourd.1 > bornes.energie_objet_lourd.0);
        let base = ReglesPoet::depuis_config(&cfg);
        let mut g = rng::creer(1974);
        let mut mute = base;
        for _ in 0..10 {
            mute = muter_environnement(mute, &bornes, 0.8, &mut g);
        }
        let mut cfg_ap = cfg.clone();
        mute.appliquer_a(&mut cfg_ap);
        assert!(cfg_ap.valider().is_ok());
        assert_ne!(
            (
                cfg_ap.memoire_rapide.declin_par_s,
                cfg_ap.objets_physiques.energie_objet_moyen,
                cfg_ap.objets_physiques.energie_objet_lourd,
                cfg_ap.objets_physiques.debit_lourds,
            ),
            (
                cfg.memoire_rapide.declin_par_s,
                cfg.objets_physiques.energie_objet_moyen,
                cfg.objets_physiques.energie_objet_lourd,
                cfg.objets_physiques.debit_lourds,
            )
        );

        // 2. calculer_score_poet ne sature plus à complexite_eff = 80 ni à IM = 0.35.
        let b_bas = BilanNiche {
            niche_id: 0,
            nom: "v2".to_string(),
            age_iterations: 1,
            temps_s: 300.0,
            pop_fin: 40,
            herbivores_fin: 35,
            omnivores_fin: 2,
            carnivores_fin: 3,
            reensemencements_periode: 0,
            reensemencements_herbivores_periode: 0,
            naissances_periode: 10,
            morts_periode: 8,
            persistance_trophique: 1.0,
            nb_especes: 4,
            entropie_niches: 1.5,
            complexite_eff: 120.0,
            profondeur: 3.0,
            facultes: 4.0,
            bedau_tot: 20,
            bedau_moy: 3.0,
            bedau_nouv: 3,
            im_em_bits: 0.25,
            im_rec_bits: 0.25,
            part_fast_weights: 0.5,
            objets_fractures_periode: 0,
            objets_fractures_coop_periode: 0,
            v2_actif: true,
            regles: base,
            energie_exacte: true,
        };
        let mut b_haut = b_bas.clone();
        b_haut.complexite_eff = 600.0;
        b_haut.im_em_bits = 0.55;
        b_haut.im_rec_bits = 0.55;
        b_haut.objets_fractures_periode = 6;
        b_haut.objets_fractures_coop_periode = 2;
        assert!(
            calculer_score_poet(&b_haut, 0.5) > calculer_score_poet(&b_bas, 0.5) + 0.08,
            "le score POET V2 ne doit plus saturer au-dessus de 80 / 0,35 bit"
        );

        // 3. prelever_cohorte_transfert (k % 4 == 1) ne préfère plus le bloat pur.
        let mut cfg_m = ConfigMonde {
            largeur: 100.0,
            hauteur: 100.0,
            energie_totale_max: 20_000.0,
            granules_initiales: 120,
            debit_nourriture: 8.0,
            ..ConfigMonde::default()
        };
        cfg_m.creatures.nombre = 0;
        let g_parc = Genome::braitenberg(&cfg_m.creatures);
        let mut g_bloat = Genome::braitenberg(&cfg_m.creatures);
        for _ in 0..80 {
            let id_h = g_bloat.nouvel_identifiant();
            g_bloat
                .neurones_caches
                .push(genofauna_core::genome::NeuroneCache {
                    id: id_h,
                    biais: 0.0,
                    tau: 1.0,
                });
            g_bloat.cables.push(genofauna_core::genome::CableGene {
                source: genofauna_core::genome::RefNeurone::Cache { id: id_h },
                cible: genofauna_core::genome::RefNeurone::Sortie {
                    cote: genofauna_core::genome::Cote::Gauche,
                },
                poids: 0.01,
                actif: true,
            });
        }
        let (mut m, _) =
            Monde::nouveau_avec_population(cfg_m, vec![(g_parc, 1), (g_bloat, 1)]).unwrap();
        for _ in 0..10 {
            m.pas();
        }
        let coh = prelever_cohorte_transfert(&m, "src", 2, 0);
        assert_eq!(coh.len(), 2);
        // Même à énergie égale (0), k=0 prend id 1 (parc) et k=1 prend le seul restant,
        // donc on teste directement avec 3 individus où 2 sont restants pour k=1.
        let mut cfg_m3 = ConfigMonde {
            largeur: 100.0,
            hauteur: 100.0,
            energie_totale_max: 20_000.0,
            granules_initiales: 0,
            debit_nourriture: 0.0,
            ..ConfigMonde::default()
        };
        cfg_m3.creatures.nombre = 0;
        let g_p1 = Genome::braitenberg(&cfg_m3.creatures);
        let mut g_b = Genome::braitenberg(&cfg_m3.creatures);
        for _ in 0..80 {
            let id_h = g_b.nouvel_identifiant();
            g_b.neurones_caches
                .push(genofauna_core::genome::NeuroneCache {
                    id: id_h,
                    biais: 0.0,
                    tau: 1.0,
                });
            g_b.cables.push(genofauna_core::genome::CableGene {
                source: genofauna_core::genome::RefNeurone::Cache { id: id_h },
                cible: genofauna_core::genome::RefNeurone::Sortie {
                    cote: genofauna_core::genome::Cote::Droite,
                },
                poids: 0.01,
                actif: true,
            });
        }
        let g_p2 = Genome::braitenberg(&cfg_m3.creatures);
        let (m3, _) =
            Monde::nouveau_avec_population(cfg_m3, vec![(g_p1, 1), (g_b, 1), (g_p2, 1)]).unwrap();
        let coh3 = prelever_cohorte_transfert(&m3, "src", 2, 0);
        assert_eq!(coh3.len(), 2);
        assert!(
            coh3[1].genome.nombre_cables_actifs() < 10,
            "k=1 doit retenir le génome parcimonieux plutôt que le bloat à 82 câbles (eu {})",
            coh3[1].genome.nombre_cables_actifs()
        );
    }
}
