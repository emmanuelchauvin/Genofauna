//! Méta-évolution pragmatique de type PBT (*Population-Based Training*) +
//! *Novelty Search* dans l'atelier (`genofauna-lab meta`).
//!
//! Principe à deux niveaux :
//! - **Niveau bas** : `P` mondes complets (par défaut 16) font évoluer leurs
//!   populations d'agents en parallèle via `rayon`.
//! - **Niveau haut** : à chaque méta-itération, chaque monde avance sur un
//!   horizon court, on calcule son descripteur comportemental et un score
//!   d'innovation écologique (persistance multi-trophique sans béquille,
//!   diversité des niches MODES, renouvellement d'espèces persistantes et
//!   nouveauté par rapport à une archive FIFO). Tous les `K` itérations, les
//!   ~25 % pires mondes sont remplacés par des copies lamarckiennes (état
//!   vivant conservé) des meilleurs, avec croisement et mutation bornée de
//!   11 paramètres écologiques (`ReglesMeta`).
//!
//! Garde-fous propres à Genofauna :
//! - Les lois physiques, le budget d'énergie et les taux/coûts de mutation du
//!   cerveau restent figés (évite le *reward hacking* et le *bloat*).
//! - Si `--taille` réduit les mondes pour accélérer l'exploration, les
//!   densités d'énergie, de nourriture et de population par surface sont
//!   conservées, et `meilleur-config.toml` est réécrit à l'échelle d'origine.

use std::collections::{BTreeSet, VecDeque};
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

use genofauna_core::genome::Classe;
use genofauna_core::rng::{self, Generateur};
use genofauna_core::{
    ConfigMonde, Creature, Genome, Monde, ReglesMeta, SEUIL_PERSISTANCE_GEN, calculer_modes,
};
use rayon::prelude::*;

use crate::archipel::charger_config_archipel;
use crate::charger_config;
use crate::evolution::{ecrire_json, lire_genome};

/// Taille maximale de l'archive FIFO de nouveauté comportementale.
const CAPACITE_ARCHIVE: usize = 200;
/// Nombre de plus proches voisins (`k`-NN) pour le score de nouveauté.
const K_VOISINS: usize = 5;
/// Période d'échantillonnage écologique dans chaque fenêtre (secondes simulées).
const SECONDES_PAR_ECHANTILLON: f64 = 60.0;
/// Probabilité de muter chaque paramètre écologique lors d'un remplacement PBT.
const PROBA_MUTATION_PARAM: f32 = 0.35;
/// Facteurs multiplicatifs de mutation PBT (`×0,8` ou `×1,2`).
const FACTEUR_MUTATION_BAS: f32 = 0.8;
const FACTEUR_MUTATION_HAUT: f32 = 1.2;

/// Dimension du vecteur descripteur comportemental.
const DIM_DESCRIPTEUR: usize = 12;

/// En-tête de `historique.csv`.
const ENTETE_HISTORIQUE: &str = "iteration,monde,temps_s,score,persistance_trophique,nouveaute,\
diversite_pop,pop,herbivores,omnivores,carnivores,reensemencements_periode,nb_especes,\
entropie_niches,lignees_persistantes,complexite_eff,pct_vol,pct_aquatique,moy_camouflage,\
moy_venin,moy_carapace,rendement_predation,cout_machoire,force_morsure,cout_vol,cout_ailes_sol,\
cout_carapace,cout_camouflage,cout_venin,amplitude_saison_debit,part_toxiques,seuil_speciation";

/// Options de la commande `genofauna-lab meta`.
pub struct OptionsMeta {
    pub config: PathBuf,
    pub ilot: Option<String>,
    pub population: usize,
    pub iterations: usize,
    pub horizon: f64,
    pub amorcage: f64,
    pub periode_remplacement: usize,
    pub taille: Option<u32>,
    pub graine: u64,
    pub population_depart: Vec<(PathBuf, u32)>,
    pub sortie: PathBuf,
    pub sequentiel: bool,
}

/// Descripteur comportemental normalisé dans `[0 ; 1]^12` d'un monde sur une
/// fenêtre de méta-itération.
#[derive(Debug, Clone, Copy, Default)]
pub struct DescripteurComportement {
    pub valeurs: [f32; DIM_DESCRIPTEUR],
}

impl DescripteurComportement {
    /// Distance euclidienne entre deux descripteurs.
    pub fn distance(&self, autre: &Self) -> f64 {
        let somme: f64 = self
            .valeurs
            .iter()
            .zip(autre.valeurs.iter())
            .map(|(&a, &b)| {
                let d = f64::from(a) - f64::from(b);
                d * d
            })
            .sum();
        somme.sqrt()
    }
}

/// Archive FIFO des descripteurs comportementaux passés (*novelty search*).
#[derive(Debug, Clone)]
pub struct ArchiveNouveaute {
    capacite: usize,
    entrees: VecDeque<DescripteurComportement>,
}

impl ArchiveNouveaute {
    pub fn nouvelle(capacite: usize) -> Self {
        Self {
            capacite: capacite.max(1),
            entrees: VecDeque::with_capacity(capacite.max(1)),
        }
    }

    /// Ajoute un descripteur en FIFO (éjecte le plus ancien si pleine).
    pub fn ajouter(&mut self, desc: DescripteurComportement) {
        if self.entrees.len() >= self.capacite {
            self.entrees.pop_front();
        }
        self.entrees.push_back(desc);
    }

    /// Distance moyenne aux `k` plus proches voisins dans l'archive (`0` si vide).
    pub fn score_nouveaute(&self, desc: &DescripteurComportement, k: usize) -> f64 {
        if self.entrees.is_empty() || k == 0 {
            return 0.0;
        }
        let mut dists: Vec<f64> = self.entrees.iter().map(|e| desc.distance(e)).collect();
        dists.sort_by(|a, b| a.total_cmp(b));
        let n = k.min(dists.len());
        dists[..n].iter().sum::<f64>() / n as f64
    }

    pub fn len(&self) -> usize {
        self.entrees.len()
    }
}

/// Bornes biologiques sûres pour les 11 paramètres de `ReglesMeta`.
struct BornesMeta {
    rendement_predation: (f32, f32),
    cout_machoire: (f32, f32),
    force_morsure: (f32, f32),
    cout_vol: (f32, f32),
    cout_ailes_sol: (f32, f32),
    cout_carapace: (f32, f32),
    cout_camouflage: (f32, f32),
    cout_venin: (f32, f32),
    amplitude_saison_debit: (f32, f32),
    part_toxiques: (f32, f32),
    seuil_speciation: (f32, f32),
}

impl BornesMeta {
    fn pour_config(config: &ConfigMonde) -> Self {
        // Garantit que `part_fruits + part_toxiques <= 0.90`.
        let max_toxiques = (0.90 - config.flore.part_fruits).clamp(0.05, 0.35);
        Self {
            rendement_predation: (0.40, 1.00),
            cout_machoire: (0.02, 0.50),
            force_morsure: (80.0, 600.0),
            cout_vol: (0.30, 4.00),
            cout_ailes_sol: (0.04, 1.20),
            cout_carapace: (0.08, 1.20),
            cout_camouflage: (0.05, 1.00),
            cout_venin: (0.05, 1.00),
            amplitude_saison_debit: (0.00, 0.65),
            part_toxiques: (0.02, max_toxiques),
            seuil_speciation: (0.40, 2.50),
        }
    }

    fn borner(&self, r: ReglesMeta) -> ReglesMeta {
        ReglesMeta {
            rendement_predation: r
                .rendement_predation
                .clamp(self.rendement_predation.0, self.rendement_predation.1),
            cout_machoire: r
                .cout_machoire
                .clamp(self.cout_machoire.0, self.cout_machoire.1),
            force_morsure: r
                .force_morsure
                .clamp(self.force_morsure.0, self.force_morsure.1),
            cout_vol: r.cout_vol.clamp(self.cout_vol.0, self.cout_vol.1),
            cout_ailes_sol: r
                .cout_ailes_sol
                .clamp(self.cout_ailes_sol.0, self.cout_ailes_sol.1),
            cout_carapace: r
                .cout_carapace
                .clamp(self.cout_carapace.0, self.cout_carapace.1),
            cout_camouflage: r
                .cout_camouflage
                .clamp(self.cout_camouflage.0, self.cout_camouflage.1),
            cout_venin: r.cout_venin.clamp(self.cout_venin.0, self.cout_venin.1),
            amplitude_saison_debit: r
                .amplitude_saison_debit
                .clamp(self.amplitude_saison_debit.0, self.amplitude_saison_debit.1),
            part_toxiques: r
                .part_toxiques
                .clamp(self.part_toxiques.0, self.part_toxiques.1),
            seuil_speciation: r
                .seuil_speciation
                .clamp(self.seuil_speciation.0, self.seuil_speciation.1),
        }
    }
}

/// Perturbation initiale large (`×0,60` à `×1,60`) pour couvrir rapidement
/// des régimes écologiques variés autour de la configuration de référence.
fn perturber_initial(base: ReglesMeta, bornes: &BornesMeta, rng: &mut Generateur) -> ReglesMeta {
    let mut j = |v: f32, b: (f32, f32)| -> f32 {
        let f = rng::uniforme(rng, 0.60, 1.60);
        let nv = if v == 0.0 && b.1 > 0.0 {
            rng::uniforme(rng, b.0, (b.1 * 0.35).max(0.05))
        } else {
            v * f
        };
        nv.clamp(b.0, b.1)
    };
    bornes.borner(ReglesMeta {
        rendement_predation: j(base.rendement_predation, bornes.rendement_predation),
        cout_machoire: j(base.cout_machoire, bornes.cout_machoire),
        force_morsure: j(base.force_morsure, bornes.force_morsure),
        cout_vol: j(base.cout_vol, bornes.cout_vol),
        cout_ailes_sol: j(base.cout_ailes_sol, bornes.cout_ailes_sol),
        cout_carapace: j(base.cout_carapace, bornes.cout_carapace),
        cout_camouflage: j(base.cout_camouflage, bornes.cout_camouflage),
        cout_venin: j(base.cout_venin, bornes.cout_venin),
        amplitude_saison_debit: j(base.amplitude_saison_debit, bornes.amplitude_saison_debit),
        part_toxiques: j(base.part_toxiques, bornes.part_toxiques),
        seuil_speciation: j(base.seuil_speciation, bornes.seuil_speciation),
    })
}

/// Croisement uniforme entre `parent_a` et `parent_b` + mutation multiplicative
/// (`×0,8` ou `×1,2`) bornée sur chaque curseur écologique.
pub fn croiser_et_muter(
    parent_a: ReglesMeta,
    parent_b: ReglesMeta,
    config_ref: &ConfigMonde,
    rng: &mut Generateur,
) -> ReglesMeta {
    let bornes = BornesMeta::pour_config(config_ref);
    let mut cm = |a: f32, b: f32, lim: (f32, f32)| -> f32 {
        let mut v = if rng::tirer(rng, 0.5) { a } else { b };
        if rng::tirer(rng, PROBA_MUTATION_PARAM) {
            if v <= 1e-6 && lim.1 > 0.0 {
                v = (lim.1 * 0.1).min(0.05);
            } else {
                let facteur = if rng::tirer(rng, 0.5) {
                    FACTEUR_MUTATION_BAS
                } else {
                    FACTEUR_MUTATION_HAUT
                };
                v *= facteur;
            }
        }
        v.clamp(lim.0, lim.1)
    };
    bornes.borner(ReglesMeta {
        rendement_predation: cm(
            parent_a.rendement_predation,
            parent_b.rendement_predation,
            bornes.rendement_predation,
        ),
        cout_machoire: cm(
            parent_a.cout_machoire,
            parent_b.cout_machoire,
            bornes.cout_machoire,
        ),
        force_morsure: cm(
            parent_a.force_morsure,
            parent_b.force_morsure,
            bornes.force_morsure,
        ),
        cout_vol: cm(parent_a.cout_vol, parent_b.cout_vol, bornes.cout_vol),
        cout_ailes_sol: cm(
            parent_a.cout_ailes_sol,
            parent_b.cout_ailes_sol,
            bornes.cout_ailes_sol,
        ),
        cout_carapace: cm(
            parent_a.cout_carapace,
            parent_b.cout_carapace,
            bornes.cout_carapace,
        ),
        cout_camouflage: cm(
            parent_a.cout_camouflage,
            parent_b.cout_camouflage,
            bornes.cout_camouflage,
        ),
        cout_venin: cm(parent_a.cout_venin, parent_b.cout_venin, bornes.cout_venin),
        amplitude_saison_debit: cm(
            parent_a.amplitude_saison_debit,
            parent_b.amplitude_saison_debit,
            bornes.amplitude_saison_debit,
        ),
        part_toxiques: cm(
            parent_a.part_toxiques,
            parent_b.part_toxiques,
            bornes.part_toxiques,
        ),
        seuil_speciation: cm(
            parent_a.seuil_speciation,
            parent_b.seuil_speciation,
            bornes.seuil_speciation,
        ),
    })
}

/// État d'un membre de la population de mondes dans la boucle PBT.
struct MembreMeta {
    id: usize,
    monde: Monde,
    especes_precedentes: BTreeSet<u32>,
}

/// Résultat d'une fenêtre d'évaluation d'un monde.
struct BilanFenetre {
    id: usize,
    temps_s: f64,
    descripteur: DescripteurComportement,
    persistance_trophique: f64,
    diversite_ecologique: f64,
    reensemencements_periode: u64,
    pop_fin: usize,
    herbivores_fin: usize,
    omnivores_fin: usize,
    carnivores_fin: usize,
    nb_especes: u32,
    entropie_niches: f32,
    lignees_persistantes: u32,
    complexite_eff: f32,
    pct_vol: f32,
    pct_aquatique: f32,
    moy_camouflage: f32,
    moy_venin: f32,
    moy_carapace: f32,
    regles: ReglesMeta,
    nouvelles_especes_actives: BTreeSet<u32>,
}

/// Évalue un monde sur `horizon_s` secondes simulées et calcule son descripteur
/// comportemental et ses métriques écologiques.
fn evaluer_fenetre(membre: &mut MembreMeta, horizon_s: f64) -> BilanFenetre {
    let dt = f64::from(membre.monde.config().pas_de_temps);
    let total_pas = (horizon_s / dt).round().max(1.0) as u64;
    let pas_par_ech = (SECONDES_PAR_ECHANTILLON / dt).round().max(1.0) as u64;

    let evo_avant = membre.monde.statistiques_evolution();
    let pred_avant = membre.monde.statistiques_predation();

    let mut nb_ech = 0u32;
    let mut ech_coexistence = 0.0f64;
    let mut somme_pop = 0.0f64;
    let mut somme_h = 0.0f64;
    let mut somme_o = 0.0f64;
    let mut somme_c = 0.0f64;
    let mut somme_aq = 0.0f64;
    let mut somme_vol = 0.0f64;
    let mut somme_cam = 0.0f64;
    let mut somme_ven = 0.0f64;
    let mut somme_car = 0.0f64;
    let mut somme_delta = 0.0f64;
    let mut somme_entropie_niches = 0.0f64;

    let mut pas_fait = 0u64;
    while pas_fait < total_pas {
        let bloc = pas_par_ech.min(total_pas - pas_fait);
        for _ in 0..bloc {
            membre.monde.pas();
        }
        pas_fait += bloc;

        let creatures = membre.monde.creatures();
        let n = creatures.len();
        nb_ech += 1;
        if n > 0 {
            let mut h = 0usize;
            let mut o = 0usize;
            let mut c = 0usize;
            let mut aq = 0usize;
            let mut vol = 0usize;
            let mut cam = 0.0f64;
            let mut ven = 0.0f64;
            let mut car = 0.0f64;
            let mut delta = 0.0f64;
            for cr in creatures {
                match cr.genome.classe() {
                    Classe::Herbivore => h += 1,
                    Classe::Omnivore => o += 1,
                    Classe::Carnivore => c += 1,
                }
                if cr.genome.aquatique >= 0.50 {
                    aq += 1;
                }
                if cr.genome.vol >= 0.30 {
                    vol += 1;
                }
                cam += f64::from(cr.genome.camouflage);
                ven += f64::from(cr.genome.venin);
                car += f64::from(cr.genome.carapace);
                delta += f64::from(cr.genome.plasticite_delta);
            }
            if h >= 5 && c >= 3 {
                ech_coexistence += if o >= 2 { 1.0 } else { 0.85 };
            }
            let nf = n as f64;
            somme_pop += nf;
            somme_h += h as f64 / nf;
            somme_o += o as f64 / nf;
            somme_c += c as f64 / nf;
            somme_aq += aq as f64 / nf;
            somme_vol += vol as f64 / nf;
            somme_cam += cam / nf;
            somme_ven += ven / nf;
            somme_car += car / nf;
            somme_delta += delta / nf;
            let modes = calculer_modes(creatures, SEUIL_PERSISTANCE_GEN);
            somme_entropie_niches += f64::from(modes.entropie_niches);
        } else {
            // Extinction définitive : inutile de continuer la fenêtre.
            break;
        }
    }

    let evo_apres = membre.monde.statistiques_evolution();
    let pred_apres = membre.monde.statistiques_predation();
    let reensemencements_periode = evo_apres
        .reensemencements
        .saturating_sub(evo_avant.reensemencements);
    let morsures_periode = pred_apres.morsures.saturating_sub(pred_avant.morsures);

    let creatures_fin = membre.monde.creatures();
    let pop_fin = creatures_fin.len();
    let modes_fin = calculer_modes(creatures_fin, SEUIL_PERSISTANCE_GEN);

    let mut herbivores_fin = 0usize;
    let mut omnivores_fin = 0usize;
    let mut carnivores_fin = 0usize;
    let mut especes_actives = BTreeSet::new();
    for cr in creatures_fin {
        match cr.genome.classe() {
            Classe::Herbivore => herbivores_fin += 1,
            Classe::Omnivore => omnivores_fin += 1,
            Classe::Carnivore => carnivores_fin += 1,
        }
        if cr.espece_id > 0 {
            especes_actives.insert(cr.espece_id);
        }
    }

    // Renouvellement d'espèces actives par rapport à la fenêtre précédente.
    let renouvellement = if especes_actives.is_empty() {
        0.0
    } else if membre.especes_precedentes.is_empty() {
        0.5
    } else {
        let nouvelles = especes_actives
            .difference(&membre.especes_precedentes)
            .count();
        (nouvelles as f64 / especes_actives.len() as f64).clamp(0.0, 1.0)
    };

    let denom = f64::from(nb_ech.max(1));
    let persistance_trophique = (ech_coexistence / denom).clamp(0.0, 1.0);
    let pop_moy = somme_pop / denom;
    let horizon_min = (horizon_s / 60.0).max(1.0);
    let taux_predation = if pop_moy > 1.0 {
        (morsures_periode as f64 / pop_moy / horizon_min / 2.0).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let entropie_niches_moy = somme_entropie_niches / denom;
    let entropie_niches_norm = (entropie_niches_moy / 3.5).clamp(0.0, 1.0);

    let descripteur = DescripteurComportement {
        valeurs: [
            (somme_h / denom) as f32,
            (somme_o / denom) as f32,
            (somme_c / denom) as f32,
            (somme_aq / denom) as f32,
            (somme_vol / denom) as f32,
            (somme_cam / denom) as f32,
            (somme_ven / denom) as f32,
            (somme_car / denom) as f32,
            (somme_delta / denom) as f32,
            entropie_niches_norm as f32,
            taux_predation as f32,
            renouvellement as f32,
        ],
    };

    let lignees_norm = (f64::from(modes_fin.lignees_persistantes) / 10.0).min(1.0);
    let morphos_norm = (f64::from(modes_fin.diversite_morphologique) / 12.0).min(1.0);
    let diversite_ecologique =
        0.50 * entropie_niches_norm + 0.30 * lignees_norm + 0.20 * morphos_norm;

    BilanFenetre {
        id: membre.id,
        temps_s: membre.monde.temps_simule(),
        descripteur,
        persistance_trophique,
        diversite_ecologique,
        reensemencements_periode,
        pop_fin,
        herbivores_fin,
        omnivores_fin,
        carnivores_fin,
        nb_especes: modes_fin.nb_especes,
        entropie_niches: modes_fin.entropie_niches,
        lignees_persistantes: modes_fin.lignees_persistantes,
        complexite_eff: modes_fin.complexite_effective,
        pct_vol: (100.0 * somme_vol / denom) as f32,
        pct_aquatique: (100.0 * somme_aq / denom) as f32,
        moy_camouflage: (somme_cam / denom) as f32,
        moy_venin: (somme_ven / denom) as f32,
        moy_carapace: (somme_car / denom) as f32,
        regles: membre.monde.regles_meta(),
        nouvelles_especes_actives: especes_actives,
    }
}

/// Calcule la diversité d'un membre par rapport aux autres membres de la
/// population courante (distance moyenne aux `k` plus proches voisins).
fn diversite_dans_population(
    indice: usize,
    descripteurs: &[DescripteurComportement],
    k: usize,
) -> f64 {
    if descripteurs.len() <= 1 || k == 0 {
        return 0.0;
    }
    let mut dists: Vec<f64> = descripteurs
        .iter()
        .enumerate()
        .filter(|&(j, _)| j != indice)
        .map(|(_, d)| descripteurs[indice].distance(d))
        .collect();
    dists.sort_by(|a, b| a.total_cmp(b));
    let n = k.min(dists.len());
    dists[..n].iter().sum::<f64>() / n as f64
}

/// Calcule le score méta-évolutif composite d'un monde sur sa fenêtre.
///
/// Pénalise fortement les extinctions, les monocultures sans prédation et les
/// réensemencements ; récompense la coexistence multi-trophique autonome, la
/// diversité des niches MODES et la nouveauté comportementale.
pub fn calculer_score_meta(
    persistance_trophique: f64,
    diversite_ecologique: f64,
    nouveaute_archive: f64,
    diversite_pop: f64,
    reensemencements_periode: u64,
    pop_fin: usize,
) -> f64 {
    if pop_fin == 0 {
        return 0.0;
    }
    let penalite_reensemencement = 1.0 / (1.0 + 0.15 * reensemencements_periode as f64);
    if persistance_trophique <= 0.0 {
        return 0.15 * diversite_ecologique * penalite_reensemencement;
    }
    let nouveaute_totale = (0.60 * nouveaute_archive + 0.40 * diversite_pop).min(1.5);
    (0.45 * persistance_trophique + 0.30 * diversite_ecologique + 0.25 * nouveaute_totale)
        * penalite_reensemencement
}

/// Charge une configuration de monde de référence : accepte aussi bien un
/// fichier `ConfigMonde` autonome qu'un fichier d'archipel TOML (en prenant
/// l'îlot nommé `ilot`, ou le premier par défaut).
pub(crate) fn charger_config_reference(
    chemin: &Path,
    ilot: Option<&str>,
) -> Result<ConfigMonde, String> {
    if let Ok(archipel) = charger_config_archipel(chemin) {
        if archipel.ilots.is_empty() {
            return Err(format!(
                "le fichier d'archipel « {} » ne contient aucun îlot",
                chemin.display()
            ));
        }
        let choisi = match ilot {
            Some(nom) => archipel
                .ilots
                .iter()
                .find(|i| i.nom == nom)
                .ok_or_else(|| {
                    let disponibles: Vec<&str> =
                        archipel.ilots.iter().map(|i| i.nom.as_str()).collect();
                    format!(
                        "îlot « {nom} » introuvable dans « {} » (disponibles : {})",
                        chemin.display(),
                        disponibles.join(", ")
                    )
                })?,
            None => &archipel.ilots[0],
        };
        return Ok(choisi.config.clone());
    }
    charger_config(chemin)
}

/// Redimensionne un `ConfigMonde` en carré `taille × taille` en conservant
/// exactement les densités d'énergie, de débit de nourriture et de population
/// par unité de surface.
pub fn redimensionner_a_densite_constante(base: &ConfigMonde, taille: u32) -> ConfigMonde {
    let mut cfg = base.clone();
    let nouvelle = taille as f32;
    let surface_base = (base.largeur * base.hauteur).max(1.0);
    let ratio = (nouvelle * nouvelle) / surface_base;

    cfg.largeur = nouvelle;
    cfg.hauteur = nouvelle;
    cfg.energie_totale_max = (base.energie_totale_max * ratio).max(20_000.0);
    cfg.debit_nourriture = (base.debit_nourriture * ratio).max(5.0);
    cfg.granules_initiales = ((base.granules_initiales as f32 * ratio).round() as u32).max(50);
    cfg.evolution.population_initiale =
        ((base.evolution.population_initiale as f32 * ratio).round() as u32).max(20);
    cfg.evolution.population_min = ((base.evolution.population_min as f32 * ratio).round() as u32)
        .clamp(5, cfg.evolution.population_initiale);
    cfg.evolution.population_max = ((base.evolution.population_max as f32 * ratio).round() as u32)
        .max(cfg.evolution.population_initiale * 2);
    if base.evolution.carnivores_min > 0 {
        cfg.evolution.carnivores_min =
            ((base.evolution.carnivores_min as f32 * ratio).round() as u32).max(2);
    }
    if base.evolution.omnivores_min > 0 {
        cfg.evolution.omnivores_min =
            ((base.evolution.omnivores_min as f32 * ratio).round() as u32).max(2);
    }
    if base.ecologie.nombre_essaims > 0 {
        cfg.ecologie.nombre_essaims =
            ((base.ecologie.nombre_essaims as f32 * ratio).round() as u32).max(2);
    }
    cfg
}

/// Charge la population de départ (`--population-depart`) et ajuste les
/// effectifs proportionnellement au ratio de surface si `--taille` est actif.
fn charger_population_depart_meta(
    specs: &[(PathBuf, u32)],
    ratio_surface: f32,
) -> Result<Vec<(Genome, u32)>, String> {
    let mut resultat = Vec::with_capacity(specs.len());
    for (chemin, nombre) in specs {
        let genome = lire_genome(chemin)?;
        let n = ((*nombre as f32 * ratio_surface).round() as u32).max(1);
        resultat.push((genome, n));
    }
    Ok(resultat)
}

/// Écrit atomiquement `meilleur-config.toml` (à l'échelle de la config
/// d'origine, avec les meilleures `ReglesMeta` appliquées).
fn ecrire_meilleur_config(
    dossier: &Path,
    config_origine: &ConfigMonde,
    regles: ReglesMeta,
) -> Result<(), String> {
    let mut finale = config_origine.clone();
    regles.appliquer_a(&mut finale);
    finale.evolution.carnivores_min = 0;
    finale.evolution.omnivores_min = 0;
    finale.evolution.plancher_predateurs_jusqu_a = 0.0;
    let toml_txt = toml::to_string_pretty(&finale)
        .map_err(|e| format!("impossible de sérialiser meilleur-config.toml : {e}"))?;
    let cible = dossier.join("meilleur-config.toml");
    let tmp = dossier.join("meilleur-config.toml.tmp");
    fs::write(&tmp, toml_txt)
        .map_err(|e| format!("impossible d'écrire « {} » : {e}", tmp.display()))?;
    fs::rename(&tmp, &cible)
        .map_err(|e| format!("impossible de renommer « {} » : {e}", cible.display()))?;
    Ok(())
}

/// Score simple d'un champion vivant (identique à `scripts/analyser_run_10.py`).
fn score_champion(c: &Creature) -> f64 {
    f64::from(c.descendants) * 4.0
        + c.genome.nombre_cables_actifs() as f64 * 0.6
        + c.genome.neurones_caches.len() as f64 * 1.2
        + f64::from(c.generation.min(5000)) * 0.01
}

/// Extrait les meilleurs champions vivants par niche du meilleur monde dans
/// `<sortie>/champions/`.
fn extraire_champions(dossier_sortie: &Path, creatures: &[Creature]) -> Result<usize, String> {
    let dossier = dossier_sortie.join("champions");
    fs::create_dir_all(&dossier)
        .map_err(|e| format!("impossible de créer « {} » : {e}", dossier.display()))?;

    type Predicat = fn(&Creature) -> bool;
    let categories: [(&str, Predicat); 8] = [
        ("herbivore-terrestre.json", |c| {
            c.genome.classe() == Classe::Herbivore
                && c.genome.vol < 0.30
                && c.genome.aquatique < 0.50
        }),
        ("omnivore.json", |c| c.genome.classe() == Classe::Omnivore),
        ("carnivore.json", |c| {
            c.genome.classe() == Classe::Carnivore && c.genome.aquatique < 0.50
        }),
        ("oiseau.json", |c| c.genome.vol >= 0.30),
        ("poisson.json", |c| {
            c.genome.classe() == Classe::Herbivore && c.genome.aquatique >= 0.50
        }),
        ("requin.json", |c| {
            c.genome.classe() == Classe::Carnivore && c.genome.aquatique >= 0.50
        }),
        ("camoufle.json", |c| c.genome.camouflage >= 0.35),
        ("venimeux.json", |c| c.genome.venin >= 0.35),
    ];

    let mut nb = 0usize;
    for (nom, pred) in categories {
        if let Some(meilleur) = creatures
            .iter()
            .filter(|c| !c.morte && pred(c))
            .max_by(|a, b| score_champion(a).total_cmp(&score_champion(b)))
        {
            ecrire_json(&dossier.join(nom), &meilleur.genome)?;
            nb += 1;
        }
    }
    Ok(nb)
}

/// Point d'entrée de la commande `genofauna-lab meta`.
pub fn commande_meta(options: &OptionsMeta) -> Result<(), String> {
    if options.population < 4 {
        return Err("--population doit être au moins 4".to_string());
    }
    if options.iterations == 0 {
        return Err("--iterations doit être au moins 1".to_string());
    }
    if !options.horizon.is_finite() || options.horizon <= 0.0 {
        return Err("--horizon doit être strictement positif".to_string());
    }
    if !options.amorcage.is_finite() || options.amorcage < 0.0 {
        return Err("--amorcage doit être positif ou nul".to_string());
    }
    if options.periode_remplacement == 0 {
        return Err("--periode-remplacement doit être au moins 1".to_string());
    }

    let config_origine = charger_config_reference(&options.config, options.ilot.as_deref())?;
    if !config_origine.evolution.actif {
        return Err(format!(
            "la configuration « {} » doit avoir [evolution] actif = true",
            options.config.display()
        ));
    }

    let (config_eval, ratio_surface) = match options.taille {
        Some(t) => {
            let scaled = redimensionner_a_densite_constante(&config_origine, t);
            let r = (scaled.largeur * scaled.hauteur)
                / (config_origine.largeur * config_origine.hauteur).max(1.0);
            (scaled, r)
        }
        None => (config_origine.clone(), 1.0),
    };
    config_eval
        .valider()
        .map_err(|e| format!("la configuration de travail n'est pas valide :\n{e}"))?;

    let pop_depart = charger_population_depart_meta(&options.population_depart, ratio_surface)?;

    fs::create_dir_all(&options.sortie)
        .map_err(|e| format!("impossible de créer « {} » : {e}", options.sortie.display()))?;

    let mut rng_meta = rng::creer(options.graine);
    let bornes = BornesMeta::pour_config(&config_eval);
    let regles_base = ReglesMeta::depuis_config(&config_eval);

    println!(
        "Méta-évolution PBT : {} mondes ({:.0} × {:.0}), {} itérations × {:.0} s (+ {:.0} s amorçage), graine {}",
        options.population,
        config_eval.largeur,
        config_eval.hauteur,
        options.iterations,
        options.horizon,
        options.amorcage,
        options.graine
    );

    // 1. Création de la population initiale de P mondes.
    let mut membres: Vec<MembreMeta> = Vec::with_capacity(options.population);
    for id in 0..options.population {
        let mut cfg = config_eval.clone();
        cfg.graine = options.graine.wrapping_add(1 + id as u64);
        let regles = if id == 0 {
            // Le monde 0 conserve toujours exactement les réglages de référence.
            regles_base
        } else {
            perturber_initial(regles_base, &bornes, &mut rng_meta)
        };
        regles.appliquer_a(&mut cfg);
        if options.amorcage <= 0.0 {
            cfg.evolution.carnivores_min = 0;
            cfg.evolution.omnivores_min = 0;
            cfg.evolution.plancher_predateurs_jusqu_a = 0.0;
        }
        let monde = if pop_depart.is_empty() {
            Monde::nouveau(cfg).map_err(|e| format!("impossible de créer le monde {id} :\n{e}"))?
        } else {
            Monde::nouveau_avec_population(cfg, pop_depart.clone())
                .map_err(|e| format!("impossible de créer le monde {id} :\n{e}"))?
                .0
        };
        membres.push(MembreMeta {
            id,
            monde,
            especes_precedentes: BTreeSet::new(),
        });
    }

    let depart_chrono = Instant::now();

    // 2. Phase d'amorçage facultative (en parallèle), puis coupure des béquilles.
    if options.amorcage > 0.0 {
        let pas_amorcage = (options.amorcage / f64::from(config_eval.pas_de_temps))
            .round()
            .max(1.0) as u64;
        let exec_amorcage = |m: &mut MembreMeta| {
            for _ in 0..pas_amorcage {
                m.monde.pas();
            }
            m.monde.desactiver_bequilles_predateurs();
            m.especes_precedentes = m
                .monde
                .creatures()
                .iter()
                .filter(|c| c.espece_id > 0)
                .map(|c| c.espece_id)
                .collect();
        };
        if options.sequentiel {
            membres.iter_mut().for_each(exec_amorcage);
        } else {
            membres.par_iter_mut().for_each(exec_amorcage);
        }
        println!(
            "  Amorçage terminé ({:.1} s réelles) — béquilles carnivores/omnivores coupées.",
            depart_chrono.elapsed().as_secs_f64()
        );
    }

    // 3. Fichier historique.csv.
    let chemin_csv = options.sortie.join("historique.csv");
    let fichier_csv = File::create(&chemin_csv)
        .map_err(|e| format!("impossible de créer « {} » : {e}", chemin_csv.display()))?;
    let mut csv = BufWriter::new(fichier_csv);
    writeln!(csv, "{ENTETE_HISTORIQUE}").map_err(|e| format!("erreur d'écriture CSV : {e}"))?;

    let mut archive = ArchiveNouveaute::nouvelle(CAPACITE_ARCHIVE);
    let mut meilleur_score_global = -1.0f64;
    let mut nb_champions_pic = 0usize;
    let mut dernier_monde_coexistant: Option<(Monde, BTreeSet<u32>, ReglesMeta)> = None;
    let mut compteur_clones = 0u64;

    // 4. Boucle principale PBT.
    for iter in 1..=options.iterations {
        let t_iter = Instant::now();
        let horizon = options.horizon;
        let bilans: Vec<BilanFenetre> = if options.sequentiel {
            membres
                .iter_mut()
                .map(|m| evaluer_fenetre(m, horizon))
                .collect()
        } else {
            membres
                .par_iter_mut()
                .map(|m| evaluer_fenetre(m, horizon))
                .collect()
        };

        // Met à jour la mémoire d'espèces de chaque monde.
        for (m, b) in membres.iter_mut().zip(bilans.iter()) {
            m.especes_precedentes = b.nouvelles_especes_actives.clone();
        }

        let descripteurs: Vec<DescripteurComportement> =
            bilans.iter().map(|b| b.descripteur).collect();

        // Calcule nouveauté, diversité et score pour chaque monde.
        let mut scores: Vec<(usize, f64, f64, f64)> = Vec::with_capacity(bilans.len());
        for (i, b) in bilans.iter().enumerate() {
            let nouv = archive.score_nouveaute(&b.descripteur, K_VOISINS);
            let div_pop = diversite_dans_population(i, &descripteurs, K_VOISINS);
            let score = calculer_score_meta(
                b.persistance_trophique,
                b.diversite_ecologique,
                nouv,
                div_pop,
                b.reensemencements_periode,
                b.pop_fin,
            );
            scores.push((i, score, nouv, div_pop));

            let r = &b.regles;
            writeln!(
                csv,
                "{iter},{},{:.1},{:.5},{:.4},{:.4},{:.4},{},{},{},{},{},{},{:.4},{},{:.2},{:.1},{:.1},{:.3},{:.3},{:.3},{:.4},{:.4},{:.2},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4}",
                b.id,
                b.temps_s,
                score,
                b.persistance_trophique,
                nouv,
                div_pop,
                b.pop_fin,
                b.herbivores_fin,
                b.omnivores_fin,
                b.carnivores_fin,
                b.reensemencements_periode,
                b.nb_especes,
                b.entropie_niches,
                b.lignees_persistantes,
                b.complexite_eff,
                b.pct_vol,
                b.pct_aquatique,
                b.moy_camouflage,
                b.moy_venin,
                b.moy_carapace,
                r.rendement_predation,
                r.cout_machoire,
                r.force_morsure,
                r.cout_vol,
                r.cout_ailes_sol,
                r.cout_carapace,
                r.cout_camouflage,
                r.cout_venin,
                r.amplitude_saison_debit,
                r.part_toxiques,
                r.seuil_speciation,
            )
            .map_err(|e| format!("erreur d'écriture CSV : {e}"))?;
        }
        csv.flush()
            .map_err(|e| format!("erreur de flush CSV : {e}"))?;

        // Classement déterministe (score décroissant, puis id croissant).
        scores.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

        let n_elites = (options.population / 4).max(1);
        for &(idx, _, _, _) in &scores[..n_elites] {
            archive.ajouter(bilans[idx].descripteur);
        }

        let (idx_best, score_best, nouv_best, _) = scores[0];
        let b_best = &bilans[idx_best];
        if b_best.persistance_trophique >= 0.5 {
            dernier_monde_coexistant = Some((
                membres[idx_best].monde.clone(),
                membres[idx_best].especes_precedentes.clone(),
                b_best.regles,
            ));
        }
        if score_best > meilleur_score_global {
            meilleur_score_global = score_best;
            ecrire_meilleur_config(&options.sortie, &config_origine, b_best.regles)?;
            nb_champions_pic =
                extraire_champions(&options.sortie, membres[idx_best].monde.creatures())?;
        }

        let nb_coexistants = bilans
            .iter()
            .filter(|b| b.persistance_trophique >= 0.5)
            .count();
        println!(
            "  Itér. {:>3}/{} ({:.1} s) | best #{} score={:.3} (pers={:.2}, nouv={:.3}, pop={} H/O/C={}/{}/{}, esp={}, niches={:.2}b) | coexist={}/{} | archive={}",
            iter,
            options.iterations,
            t_iter.elapsed().as_secs_f64(),
            b_best.id,
            score_best,
            b_best.persistance_trophique,
            nouv_best,
            b_best.pop_fin,
            b_best.herbivores_fin,
            b_best.omnivores_fin,
            b_best.carnivores_fin,
            b_best.nb_especes,
            b_best.entropie_niches,
            nb_coexistants,
            options.population,
            archive.len(),
        );

        // 5. Remplacement PBT lamarckien tous les K itérations, ou filet
        // anti-extinction collective si 0 monde ne maintient de coexistence.
        let sauvetage_collectif =
            nb_coexistants == 0 && dernier_monde_coexistant.is_some() && iter < options.iterations;
        if sauvetage_collectif {
            let (ref monde_ref, ref especes_ref, regles_ref) =
                *dernier_monde_coexistant.as_ref().unwrap();
            let pires: Vec<usize> = scores[options.population - n_elites..]
                .iter()
                .map(|&(i, _, _, _)| i)
                .collect();
            for &idx_pire in &pires {
                // Double mutation pour sortir du bassin d'extinction.
                let r1 = croiser_et_muter(regles_ref, regles_ref, &config_eval, &mut rng_meta);
                let nouvelles_regles =
                    croiser_et_muter(r1, regles_ref, &config_eval, &mut rng_meta);
                let mut copie = monde_ref.clone();
                copie
                    .appliquer_regles_meta(nouvelles_regles)
                    .map_err(|e| format!("règles méta invalides lors du sauvetage :\n{e}"))?;
                compteur_clones += 1;
                let nouvelle_graine = options
                    .graine
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(2_000_000 + compteur_clones);
                copie.deriver_pour_clone(nouvelle_graine, compteur_clones);
                membres[idx_pire].monde = copie;
                membres[idx_pire].especes_precedentes = especes_ref.clone();
            }
            println!(
                "  [Filet PBT] 0/{} coexistants : réinjection du dernier monde coexistant dans {} mondes.",
                options.population,
                pires.len()
            );
        } else if iter < options.iterations && iter.is_multiple_of(options.periode_remplacement) {
            let elites: Vec<usize> = scores[..n_elites].iter().map(|&(i, _, _, _)| i).collect();
            let pires: Vec<usize> = scores[options.population - n_elites..]
                .iter()
                .map(|&(i, _, _, _)| i)
                .collect();

            // Prépare les copies depuis les élites avant d'écraser les pires.
            let mut remplacements: Vec<(usize, Monde, BTreeSet<u32>)> =
                Vec::with_capacity(pires.len());
            for (rang, &idx_pire) in pires.iter().enumerate() {
                let idx_parent_a = elites[rang % elites.len()];
                let rang_b = (rng::uniforme(&mut rng_meta, 0.0, elites.len() as f32) as usize)
                    .min(elites.len() - 1);
                let idx_parent_b = elites[rang_b];
                let regles_a = membres[idx_parent_a].monde.regles_meta();
                let regles_b = membres[idx_parent_b].monde.regles_meta();
                let nouvelles_regles =
                    croiser_et_muter(regles_a, regles_b, &config_eval, &mut rng_meta);

                let mut copie = membres[idx_parent_a].monde.clone();
                copie
                    .appliquer_regles_meta(nouvelles_regles)
                    .map_err(|e| format!("règles méta invalides après mutation :\n{e}"))?;
                compteur_clones += 1;
                let nouvelle_graine = options
                    .graine
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1_000_000 + compteur_clones);
                copie.deriver_pour_clone(nouvelle_graine, compteur_clones);
                remplacements.push((
                    idx_pire,
                    copie,
                    membres[idx_parent_a].especes_precedentes.clone(),
                ));
            }
            for (idx_pire, copie, especes_prec) in remplacements {
                membres[idx_pire].monde = copie;
                membres[idx_pire].especes_precedentes = especes_prec;
            }
        }
    }

    // 6. Extraction de repli si aucun champion n'a encore été écrit au pic.
    let nb_champions = if nb_champions_pic > 0 {
        nb_champions_pic
    } else {
        let idx_vainqueur = membres
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| {
                let ma = calculer_modes(a.monde.creatures(), SEUIL_PERSISTANCE_GEN);
                let mb = calculer_modes(b.monde.creatures(), SEUIL_PERSISTANCE_GEN);
                ma.entropie_niches
                    .total_cmp(&mb.entropie_niches)
                    .then_with(|| a.monde.creatures().len().cmp(&b.monde.creatures().len()))
            })
            .map_or(0, |(i, _)| i);
        extraire_champions(&options.sortie, membres[idx_vainqueur].monde.creatures())?
    };

    println!(
        "Terminé en {:.1} s réelles. Meilleur score : {:.3}.",
        depart_chrono.elapsed().as_secs_f64(),
        meilleur_score_global
    );
    println!("  Historique : {}", chemin_csv.display());
    println!(
        "  Config     : {}",
        options.sortie.join("meilleur-config.toml").display()
    );
    println!(
        "  Champions  : {} extraits dans {}",
        nb_champions,
        options.sortie.join("champions").display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_fifo_et_score_nouveaute() {
        let mut archive = ArchiveNouveaute::nouvelle(3);
        let d0 = DescripteurComportement {
            valeurs: [0.0; DIM_DESCRIPTEUR],
        };
        let mut d1 = d0;
        d1.valeurs[0] = 1.0;
        let mut d2 = d0;
        d2.valeurs[1] = 1.0;
        let mut d3 = d0;
        d3.valeurs[2] = 1.0;

        assert_eq!(archive.score_nouveaute(&d0, 2), 0.0);
        archive.ajouter(d0);
        archive.ajouter(d1);
        archive.ajouter(d2);
        assert_eq!(archive.len(), 3);
        // d0 est dans l'archive (dist 0), d1 et d2 à dist 1 -> moyenne 2-NN = 0.5
        assert!((archive.score_nouveaute(&d0, 2) - 0.5).abs() < 1e-6);

        // Ajout d'un 4e : d0 est éjecté (FIFO), tous les voisins sont à dist 1.0.
        archive.ajouter(d3);
        assert_eq!(archive.len(), 3);
        assert!((archive.score_nouveaute(&d0, 2) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn score_meta_penalise_extinction_et_monoculture() {
        let vivant = calculer_score_meta(0.9, 0.7, 0.4, 0.3, 0, 120);
        let reensemence = calculer_score_meta(0.9, 0.7, 0.4, 0.3, 20, 120);
        let monoculture = calculer_score_meta(0.0, 0.7, 0.4, 0.3, 0, 120);
        let eteint = calculer_score_meta(0.0, 0.0, 0.0, 0.0, 0, 0);

        assert!(vivant > reensemence);
        assert!(reensemence > monoculture);
        assert!(monoculture > eteint);
        assert_eq!(eteint, 0.0);
    }

    #[test]
    fn croisement_et_mutation_respectent_les_bornes_et_determinisme() {
        let mut cfg = ConfigMonde::default();
        cfg.flore.actif = true;
        cfg.flore.part_fruits = 0.25;
        let base = ReglesMeta::depuis_config(&cfg);
        let mut r1 = rng::creer(123);
        let mut r2 = rng::creer(123);
        let a = croiser_et_muter(base, base, &cfg, &mut r1);
        let b = croiser_et_muter(base, base, &cfg, &mut r2);
        assert_eq!(a, b);
        let mut verif = cfg.clone();
        a.appliquer_a(&mut verif);
        assert!(verif.valider().is_ok());
    }

    #[test]
    fn redimensionnement_conserve_densite_energie_et_valide() {
        let mut cfg = ConfigMonde {
            largeur: 250.0,
            hauteur: 250.0,
            energie_totale_max: 500_000.0,
            debit_nourriture: 200.0,
            granules_initiales: 2500,
            ..Default::default()
        };
        cfg.evolution.actif = true;
        cfg.evolution.population_initiale = 250;
        cfg.evolution.population_min = 50;
        cfg.evolution.population_max = 2000;

        let petit = redimensionner_a_densite_constante(&cfg, 125);
        assert!(petit.valider().is_ok());
        // Surface divisée par 4 -> énergie et débit divisés par 4.
        assert!((petit.energie_totale_max - 125_000.0).abs() < 1.0);
        assert!((petit.debit_nourriture - 50.0).abs() < 1e-3);
    }

    #[test]
    fn commande_meta_deterministe_court_et_ecrit_sorties() {
        let tmp_a = std::env::temp_dir().join("genofauna-test-meta-a");
        let tmp_b = std::env::temp_dir().join("genofauna-test-meta-b");
        let _ = fs::remove_dir_all(&tmp_a);
        let _ = fs::remove_dir_all(&tmp_b);

        let cfg_path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config/run-carnivores-10c-250.toml");

        let faire = |sortie: PathBuf, sequentiel: bool| OptionsMeta {
            config: cfg_path.clone(),
            ilot: Some("savane".to_string()),
            population: 4,
            iterations: 2,
            horizon: 10.0,
            amorcage: 5.0,
            periode_remplacement: 1,
            taille: Some(100),
            graine: 77,
            population_depart: Vec::new(),
            sortie,
            sequentiel,
        };

        commande_meta(&faire(tmp_a.clone(), false)).unwrap();
        commande_meta(&faire(tmp_b.clone(), true)).unwrap();

        let hist_a = fs::read_to_string(tmp_a.join("historique.csv")).unwrap();
        let hist_b = fs::read_to_string(tmp_b.join("historique.csv")).unwrap();
        assert_eq!(
            hist_a, hist_b,
            "parallèle et séquentiel doivent donner exactement le même historique.csv"
        );
        assert!(tmp_a.join("meilleur-config.toml").exists());
        assert!(tmp_a.join("champions").is_dir());

        let _ = fs::remove_dir_all(&tmp_a);
        let _ = fs::remove_dir_all(&tmp_b);
    }
}
