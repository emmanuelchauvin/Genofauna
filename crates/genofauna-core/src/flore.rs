//! Flore diversifiée et micro-mémoire associative DeltaNet (étape 8b.3a).
//!
//! - **Flore diversifiée (`ConfigFlore`)** : 4 espèces visuelles de plantes
//!   (`0` = Herbe, `1` = Or, `2` = Pourpre, `3` = Cyan). Dans chaque biome,
//!   une espèce est un **fruit riche** (`facteur_energie_fruit × énergie`),
//!   une autre est une **baie toxique** (non assimilée + perte d'énergie
//!   renvoyée au réservoir + pic de peur), et l'herbe reste la base neutre.
//!   Les rôles (`espece_fruit`, `espece_toxique`) peuvent varier d'un biome à
//!   l'autre, créant un vrai choc cognitif lors des migrations.
//! - **Micro-mémoire associative DeltaNet (`MemoireDelta`)** : matrice `4 × 4`
//!   (64 octets, 1 ligne de cache L1) mise à jour uniquement au moment d'un
//!   repas via la **règle Delta conditionnée par la surprise** :
//!   `M_{t+1} = λ M_t + η_t (v_t − M_t k_e) k_eᵀ`,
//!   où `η_t = clamp(plasticite × ‖v_t − M_t k_e‖_∞, 0, 0.95)`.
//!   Elle permet l'apprentissage *one-shot* d'une baie toxique, le
//!   réapprentissage après migration, et reste figée sans dérive pendant
//!   l'exploration calme.

use serde::{Deserialize, Serialize};

use crate::geometrie::Vec2;
use crate::rng::{self, Generateur};

/// Résolution de la grille de fertilité dynamique (`32 × 32` cellules).
pub const RES_SOL_VIVANT: usize = 32;
/// Seuil de toxicité dynamique à partir duquel une espèce est une baie toxique.
pub const SEUIL_ESPECE_TOXIQUE: f32 = 0.55;
/// Seuil de toxicité dynamique en dessous duquel une espèce est un fruit riche.
pub const SEUIL_ESPECE_FRUIT: f32 = 0.30;
/// Rayon de germination locale d'une graine autour de sa plante mère (u).
pub const RAYON_GRAINE_LOCALE: f32 = 14.0;

/// Nombre d'espèces de flore distinctes (`0` = Herbe, `1` = Or, `2` = Pourpre, `3` = Cyan).
pub const NB_ESPECES_FLORE: usize = 4;
/// Dimension de la micro-matrice associative DeltaNet (`4 × 4` = 16 flottants).
pub const MEMOIRE_DELTA_DIM: usize = 4;
/// Nombre total de flottants sérialisés dans `CreatureExportee::memoire_delta`.
pub const MEMOIRE_DELTA_TAILLE: usize = MEMOIRE_DELTA_DIM * MEMOIRE_DELTA_DIM;

/// Paramètres de la flore diversifiée et de la plasticité DeltaNet (étape 8b.3a).
///
/// Inactif par défaut (`actif = false`), ce qui laisse toutes les simulations
/// et empreintes des étapes 1 à 8b.2 strictement inchangées.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigFlore {
    /// Active la flore diversifiée (fruits riches, baies toxiques) et DeltaNet.
    pub actif: bool,
    /// Fraction des nouvelles plantes qui poussent en **fruits riches** (`[0 ; 1]`).
    pub part_fruits: f32,
    /// Fraction des nouvelles plantes qui poussent en **baies toxiques** (`[0 ; 1]`).
    pub part_toxiques: f32,
    /// Multiplicateur d'énergie d'un fruit riche par rapport à l'herbe (`≥ 1`).
    pub facteur_energie_fruit: f32,
    /// Perte d'énergie subie par un herbivore pur en mangeant une baie toxique
    /// (l'énergie perdue retourne au réservoir : cycle fermé exact).
    pub cout_toxine: f32,
    /// Code d'espèce (`1..=3`) portant les fruits riches dans ce biome.
    pub espece_fruit: u8,
    /// Code d'espèce (`1..=3`, différent de `espece_fruit`) portant les baies toxiques.
    pub espece_toxique: u8,
    /// Coût métabolique continu (par seconde) du gène `plasticite_delta = 1.0`.
    pub cout_plasticite_delta: f32,
    /// Probabilité de muter `plasticite_delta` à la reproduction.
    pub proba_perturber_delta: f32,
    /// Écart-type gaussien de la mutation de `plasticite_delta`.
    pub ecart_type_delta: f32,
    /// Facteur de rétention `λ ∈ ]0 ; 1]` appliqué uniquement lors d'une écriture.
    pub declin_memoire: f32,

    // --- Niveau 1 : Sol vivant & défense adaptative (inactifs par défaut) ---
    /// Active la grille dynamique `SolVivant` (surpâturage local + engrais des carcasses).
    pub sol_vivant: bool,
    /// Baisse de fertilité locale sur la cellule broutée à chaque plante mangée.
    pub epuisement_paturage: f32,
    /// Hausse de fertilité locale sur la cellule où meurt une créature (engrais organique).
    pub engrais_carcasse: f32,
    /// Temps caractéristique de régénération du sol vers `1.0`, en secondes simulées.
    pub temps_regeneration_sol: f32,
    /// Active la défense chimique adaptative : les espèces trop broutées
    /// deviennent toxiques, celles délaissées redeviennent nutritives.
    pub defense_adaptative: bool,
    /// Hausse de toxicité d'une espèce (`1..=3`) par repas subi.
    pub vitesse_defense_flore: f32,
    /// Temps caractéristique de relâchement de la toxicité quand une espèce est délaissée (s).
    pub temps_relachement_flore: f32,

    // --- Niveau 2 : Flore évolutive & endozoochorie (inactif par défaut) ---
    /// Active la reproduction locale par graines, les traits évolutifs des
    /// espèces végétales et la dispersion de graines par les mangeurs de fruits.
    pub flore_evolutive: bool,
    /// Fraction `[0 ; 1]` des repousses issues d'une graine locale autour d'une plante vivante.
    pub part_graines_locales: f32,
    /// Délai (s) de transit intestinal avant qu'un mangeur de fruit ne sème une graine.
    pub delai_endozoochorie: f32,
    /// Probabilité de muter légèrement les traits d'une espèce lors d'une germination.
    pub proba_mutation_flore: f32,
}

impl Default for ConfigFlore {
    fn default() -> Self {
        Self {
            actif: false,
            part_fruits: 0.22,
            part_toxiques: 0.18,
            facteur_energie_fruit: 2.0,
            cout_toxine: 20.0,
            espece_fruit: 1,
            espece_toxique: 2,
            cout_plasticite_delta: 0.25,
            proba_perturber_delta: 0.12,
            ecart_type_delta: 0.10,
            declin_memoire: 0.995,
            sol_vivant: false,
            epuisement_paturage: 0.04,
            engrais_carcasse: 0.25,
            temps_regeneration_sol: 90.0,
            defense_adaptative: false,
            vitesse_defense_flore: 0.0005,
            temps_relachement_flore: 240.0,
            flore_evolutive: false,
            part_graines_locales: 0.45,
            delai_endozoochorie: 8.0,
            proba_mutation_flore: 0.15,
        }
    }
}

impl ConfigFlore {
    /// Vérifie la cohérence des paramètres de flore.
    pub fn valider(&self) -> Result<(), String> {
        if !self.part_fruits.is_finite() || !(0.0..=1.0).contains(&self.part_fruits) {
            return Err("flore.part_fruits doit être dans [0, 1]".to_string());
        }
        if !self.part_toxiques.is_finite() || !(0.0..=1.0).contains(&self.part_toxiques) {
            return Err("flore.part_toxiques doit être dans [0, 1]".to_string());
        }
        if self.part_fruits + self.part_toxiques > 1.0 + 1e-6 {
            return Err("flore.part_fruits + flore.part_toxiques doit être ≤ 1".to_string());
        }
        if !self.facteur_energie_fruit.is_finite() || self.facteur_energie_fruit < 1.0 {
            return Err("flore.facteur_energie_fruit doit être ≥ 1".to_string());
        }
        if !self.cout_toxine.is_finite() || self.cout_toxine < 0.0 {
            return Err("flore.cout_toxine doit être ≥ 0".to_string());
        }
        if !(1..NB_ESPECES_FLORE as u8).contains(&self.espece_fruit) {
            return Err("flore.espece_fruit doit être dans 1..=3".to_string());
        }
        if !(1..NB_ESPECES_FLORE as u8).contains(&self.espece_toxique) {
            return Err("flore.espece_toxique doit être dans 1..=3".to_string());
        }
        if self.actif && self.espece_fruit == self.espece_toxique {
            return Err("flore.espece_fruit et flore.espece_toxique doivent être distincts".into());
        }
        if !self.cout_plasticite_delta.is_finite() || self.cout_plasticite_delta < 0.0 {
            return Err("flore.cout_plasticite_delta doit être ≥ 0".to_string());
        }
        if !self.proba_perturber_delta.is_finite()
            || !(0.0..=1.0).contains(&self.proba_perturber_delta)
        {
            return Err("flore.proba_perturber_delta doit être dans [0, 1]".to_string());
        }
        if !self.ecart_type_delta.is_finite() || self.ecart_type_delta < 0.0 {
            return Err("flore.ecart_type_delta doit être ≥ 0".to_string());
        }
        if !self.declin_memoire.is_finite() || !(0.5..=1.0).contains(&self.declin_memoire) {
            return Err("flore.declin_memoire doit être dans [0.5, 1]".to_string());
        }
        if !self.epuisement_paturage.is_finite() || self.epuisement_paturage < 0.0 {
            return Err("flore.epuisement_paturage doit être ≥ 0".to_string());
        }
        if !self.engrais_carcasse.is_finite() || self.engrais_carcasse < 0.0 {
            return Err("flore.engrais_carcasse doit être ≥ 0".to_string());
        }
        if !self.temps_regeneration_sol.is_finite() || self.temps_regeneration_sol <= 0.0 {
            return Err("flore.temps_regeneration_sol doit être > 0".to_string());
        }
        if !self.vitesse_defense_flore.is_finite() || self.vitesse_defense_flore < 0.0 {
            return Err("flore.vitesse_defense_flore doit être ≥ 0".to_string());
        }
        if !self.temps_relachement_flore.is_finite() || self.temps_relachement_flore <= 0.0 {
            return Err("flore.temps_relachement_flore doit être > 0".to_string());
        }
        if !self.part_graines_locales.is_finite()
            || !(0.0..=1.0).contains(&self.part_graines_locales)
        {
            return Err("flore.part_graines_locales doit être dans [0, 1]".to_string());
        }
        if !self.delai_endozoochorie.is_finite() || self.delai_endozoochorie < 0.0 {
            return Err("flore.delai_endozoochorie doit être ≥ 0".to_string());
        }
        if !self.proba_mutation_flore.is_finite()
            || !(0.0..=1.0).contains(&self.proba_mutation_flore)
        {
            return Err("flore.proba_mutation_flore doit être dans [0, 1]".to_string());
        }
        Ok(())
    }

    /// Indique si la flore a une dynamique évolutive ou réactive active.
    #[inline]
    pub fn dynamique_active(&self) -> bool {
        self.actif && (self.defense_adaptative || self.flore_evolutive)
    }

    /// Indique si cette espèce est toxique dans ce biome.
    #[inline]
    pub fn est_toxique(&self, espece: u8) -> bool {
        self.actif && espece == self.espece_toxique
    }

    /// Indique si cette espèce est un fruit riche dans ce biome.
    #[inline]
    pub fn est_fruit(&self, espece: u8) -> bool {
        self.actif && espece == self.espece_fruit
    }
}

/// Grille `32 × 32` de fertilité dynamique du sol (Niveau 1 : construction de niche).
///
/// Le broutage répété épuise localement le sol (surpâturage → oblige la faune à
/// explorer et migrer), tandis que les carcasses fertilisent le sol (engrais
/// organique → les zones de chasse deviennent des prairies fertiles).
#[derive(Debug, Clone)]
pub struct SolVivant {
    fertilite: Vec<f32>,
}

impl SolVivant {
    pub fn nouveau() -> Self {
        Self {
            fertilite: vec![1.0; RES_SOL_VIVANT * RES_SOL_VIVANT],
        }
    }

    #[inline]
    fn indice(pos: Vec2, largeur: f32, hauteur: f32) -> usize {
        let nx = (pos.x / largeur.max(1e-3)).clamp(0.0, 0.9999);
        let ny = (pos.y / hauteur.max(1e-3)).clamp(0.0, 0.9999);
        let cx = (nx * RES_SOL_VIVANT as f32) as usize;
        let cy = (ny * RES_SOL_VIVANT as f32) as usize;
        cy * RES_SOL_VIVANT + cx
    }

    /// Fertilité dynamique locale dans `[0.15 ; 1.60]`.
    #[inline]
    pub fn fertilite_en(&self, pos: Vec2, largeur: f32, hauteur: f32) -> f32 {
        self.fertilite[Self::indice(pos, largeur, hauteur)]
    }

    /// Réduit la fertilité locale suite à un repas sur une plante (surpâturage).
    #[inline]
    pub fn brouter(&mut self, pos: Vec2, largeur: f32, hauteur: f32, epuisement: f32) {
        let idx = Self::indice(pos, largeur, hauteur);
        self.fertilite[idx] = (self.fertilite[idx] - epuisement).max(0.15);
    }

    /// Enrichit la fertilité locale suite à la mort d'une créature (engrais).
    #[inline]
    pub fn fertiliser(&mut self, pos: Vec2, largeur: f32, hauteur: f32, engrais: f32) {
        let idx = Self::indice(pos, largeur, hauteur);
        self.fertilite[idx] = (self.fertilite[idx] + engrais).min(1.60);
    }

    /// Régénère lentement toutes les cellules vers l'équilibre `1.0`.
    pub fn regenerer(&mut self, dt: f32, temps_regen: f32) {
        if temps_regen <= 0.0 || dt <= 0.0 {
            return;
        }
        let alpha = 1.0 - (-dt / temps_regen).exp();
        for f in &mut self.fertilite {
            *f += (1.0 - *f) * alpha;
        }
    }

    /// Fertilité moyenne de la grille (diagnostic / tests).
    pub fn moyenne(&self) -> f32 {
        self.fertilite.iter().sum::<f32>() / self.fertilite.len() as f32
    }

    /// Tranche brute des fertilités locales (`resolution × resolution`, dans `[0.15 ; 1.60]`).
    pub fn grille(&self) -> &[f32] {
        &self.fertilite
    }

    /// Résolution d'un côté de la grille du sol vivant.
    pub fn resolution(&self) -> usize {
        RES_SOL_VIVANT
    }
}

impl Default for SolVivant {
    fn default() -> Self {
        Self::nouveau()
    }
}

/// État dynamique et évolutif des 4 espèces de flore (`0` = Herbe neutre,
/// `1..=3` = espèces spéciales co-évolutives Or / Pourpre / Cyan).
///
/// - **Niveau 1 (`defense_adaptative`)** : le broutage répété fait monter
///   `toxicite[e]` ; les espèces délaissées relâchent leur toxicité et
///   redeviennent des fruits riches.
/// - **Niveau 2 (`flore_evolutive`)** : chaque espèce possède ses traits
///   évolutifs (`toxicite`, `richesse_fruit`, `vitesse_pousse`) soumis à un
///   compromis énergétique (produire des toxines ou des fruits riches ralentit
///   la pousse) et mutés lors des germinations par graines / endozoochorie.
#[derive(Debug, Clone)]
pub struct EtatFloreDynamique {
    pub toxicite: [f32; NB_ESPECES_FLORE],
    pub richesse_fruit: [f32; NB_ESPECES_FLORE],
    pub vitesse_pousse: [f32; NB_ESPECES_FLORE],
}

impl EtatFloreDynamique {
    /// Initialise l'état dynamique à partir des rôles initiaux de `ConfigFlore`.
    pub fn depuis_config(cfg: &ConfigFlore) -> Self {
        let mut toxicite = [0.0, 0.40, 0.40, 0.40];
        let ef = (cfg.espece_fruit as usize).min(NB_ESPECES_FLORE - 1);
        let et = (cfg.espece_toxique as usize).min(NB_ESPECES_FLORE - 1);
        if ef > 0 {
            toxicite[ef] = 0.10;
        }
        if et > 0 {
            toxicite[et] = 0.75;
        }
        let richesse_fruit = [
            1.0,
            cfg.facteur_energie_fruit,
            cfg.facteur_energie_fruit,
            cfg.facteur_energie_fruit,
        ];
        let mut etat = Self {
            toxicite,
            richesse_fruit,
            vitesse_pousse: [1.0; NB_ESPECES_FLORE],
        };
        etat.recalculer_vitesses();
        etat
    }

    /// Compromis énergétique végétal : plus une espèce investit dans les
    /// toxines ou dans des fruits très riches, plus sa vitesse de pousse baisse.
    fn recalculer_vitesses(&mut self) {
        self.vitesse_pousse[0] = 1.0;
        for e in 1..NB_ESPECES_FLORE {
            let cout_tox = 0.45 * self.toxicite[e];
            let cout_fruit = 0.25 * (self.richesse_fruit[e] - 1.0).max(0.0);
            self.vitesse_pousse[e] = (1.35 - cout_tox - cout_fruit).clamp(0.40, 1.50);
        }
    }

    /// Indique si l'espèce `e` est actuellement toxique.
    #[inline]
    pub fn est_toxique(&self, espece: u8) -> bool {
        let i = espece as usize;
        i > 0 && i < NB_ESPECES_FLORE && self.toxicite[i] >= SEUIL_ESPECE_TOXIQUE
    }

    /// Indique si l'espèce `e` est actuellement un fruit riche.
    #[inline]
    pub fn est_fruit(&self, espece: u8) -> bool {
        let i = espece as usize;
        i > 0 && i < NB_ESPECES_FLORE && self.toxicite[i] <= SEUIL_ESPECE_FRUIT
    }

    /// Facteur énergétique d'une espèce (`richesse_fruit` si fruit riche, `1.0` sinon).
    #[inline]
    pub fn facteur_energie(&self, espece: u8) -> f32 {
        let i = espece as usize;
        if i > 0 && i < NB_ESPECES_FLORE && self.est_fruit(espece) {
            self.richesse_fruit[i]
        } else {
            1.0
        }
    }

    /// Réaction défensive relative à somme nulle (Niveau 1) : l'espèce broutée
    /// devient plus toxique tandis que les deux autres relâchent symétriquement
    /// leur toxicité, maintenant en permanence au moins une espèce toxique et
    /// une espèce de fruit riche qui s'échangent leurs rôles.
    pub fn noter_repas(&mut self, espece: u8, vitesse_defense: f32) {
        let i = espece as usize;
        if i == 0 || i >= NB_ESPECES_FLORE || vitesse_defense <= 0.0 {
            return;
        }
        self.toxicite[i] = (self.toxicite[i] + vitesse_defense).min(0.95);
        let relache_autres = 0.50 * vitesse_defense;
        for (j, tox) in self.toxicite.iter_mut().enumerate().skip(1) {
            if j != i {
                *tox = (*tox - relache_autres).max(0.05);
            }
        }
        self.recalculer_vitesses();
    }

    /// Maintient une toxicité moyenne cible (`~0,42`) entre les 3 espèces
    /// spéciales : garantit qu'il existe toujours à la fois des baies toxiques
    /// (pression DeltaNet) et des fruits riches sans jamais basculer à 0 % ni
    /// à 100 % toxique.
    pub fn evoluer_pas(&mut self, dt: f32, temps_relachement: f32) {
        if temps_relachement <= 0.0 || dt <= 0.0 {
            return;
        }
        const TOXICITE_MOYENNE_CIBLE: f32 = 0.42;
        let alpha = 1.0 - (-dt / temps_relachement).exp();
        let moy = (self.toxicite[1] + self.toxicite[2] + self.toxicite[3]) / 3.0;
        let correction_moy = (TOXICITE_MOYENNE_CIBLE - moy) * alpha;
        for tox in self.toxicite.iter_mut().skip(1) {
            *tox = (*tox + correction_moy).clamp(0.05, 0.95);
        }
        self.recalculer_vitesses();
    }

    /// Petite mutation évolutive (Niveau 2) des traits d'une espèce végétale
    /// lors d'une germination réussie par graine ou endozoochorie.
    pub fn muter_espece(&mut self, espece: u8, rng: &mut Generateur) {
        let i = espece as usize;
        if i == 0 || i >= NB_ESPECES_FLORE {
            return;
        }
        let dt_tox = rng::uniforme(rng, -0.04, 0.04);
        let dt_ric = rng::uniforme(rng, -0.10, 0.10);
        self.toxicite[i] = (self.toxicite[i] + dt_tox).clamp(0.0, 1.0);
        self.richesse_fruit[i] = (self.richesse_fruit[i] + dt_ric).clamp(1.2, 2.6);
        self.recalculer_vitesses();
    }

    /// Tire une espèce spéciale (`1..=3`) pondérée par sa vitesse de pousse.
    pub fn tirer_espece_speciale(&self, rng: &mut Generateur) -> u8 {
        let s: f32 = self.vitesse_pousse[1..NB_ESPECES_FLORE].iter().sum();
        if s <= 0.0 {
            return 1;
        }
        let mut u = rng::uniforme(rng, 0.0, s);
        for (e, &vitesse) in self.vitesse_pousse.iter().enumerate().skip(1) {
            u -= vitesse;
            if u <= 0.0 {
                return e as u8;
            }
        }
        (NB_ESPECES_FLORE - 1) as u8
    }
}

/// Micro-matrice associative DeltaNet `4 × 4` (64 octets) d'une créature.
///
/// Ligne 0 : valence nutritive apprise `v̂(e) ∈ [−1 ; +1]` pour chacune des 4
/// espèces de flore (`0` Herbe, `1` Or, `2` Pourpre, `3` Cyan).
/// Ligne 1 : saillance apprise `|v(e)| ∈ [0 ; 1]`.
/// Lignes 2–3 : emplacements réservés aux futures associations (signaux/proies).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MemoireDelta {
    matrice: [[f32; MEMOIRE_DELTA_DIM]; MEMOIRE_DELTA_DIM],
}

impl Default for MemoireDelta {
    fn default() -> Self {
        Self::nouvelle()
    }
}

impl MemoireDelta {
    /// Matrice nulle à la naissance : la créature ne sait rien de la toxicité
    /// locale avant d'avoir goûté les plantes de son biome.
    #[inline]
    pub const fn nouvelle() -> Self {
        Self {
            matrice: [[0.0; MEMOIRE_DELTA_DIM]; MEMOIRE_DELTA_DIM],
        }
    }

    /// Vrai si aucune écriture n'a encore modifié la mémoire.
    #[inline]
    pub fn est_vide(&self) -> bool {
        self.matrice
            .iter()
            .all(|ligne| ligne.iter().all(|&v| v == 0.0))
    }

    /// Valences apprises `[herbe, or, pourpre, cyan]` dans `[−1 ; +1]` (`O(1)`).
    #[inline]
    pub fn valences(&self) -> [f32; NB_ESPECES_FLORE] {
        self.matrice[0]
    }

    /// Transmission culturelle verticale/horizontale (étape 13b) : un apprenant
    /// (ex. juvénile) absorbe une fraction `taux ∈ [0 ; 1]` du **savoir confirmé**
    /// d'un mentor allié, apprenant fruits riches et baies toxiques sans avoir à
    /// subir lui-même le poison — sans jamais qu'un mentor ignorant (`saillance`
    /// plus faible) puisse effacer ce que l'apprenant sait déjà.
    #[inline]
    pub fn copier_culturellement(&mut self, mentor: &Self, taux: f32) -> bool {
        if taux <= 0.0 || mentor.est_vide() {
            return false;
        }
        let t = taux.clamp(0.0, 1.0);
        let mut modifie = false;
        for c in 0..NB_ESPECES_FLORE {
            let saillance_mentor = mentor.matrice[1][c];
            let saillance_moi = self.matrice[1][c];
            if saillance_mentor <= saillance_moi + 0.05 || saillance_mentor < 0.15 {
                continue;
            }
            let diff_v = mentor.matrice[0][c] - self.matrice[0][c];
            let diff_s = saillance_mentor - saillance_moi;
            if diff_v.abs() > 0.02 || diff_s.abs() > 0.02 {
                self.matrice[0][c] = (self.matrice[0][c] + t * diff_v).clamp(-1.0, 1.0);
                self.matrice[1][c] = (self.matrice[1][c] + t * diff_s).clamp(0.0, 1.0);
                modifie = true;
            }
        }
        modifie
    }

    /// Valence prédite pour une espèce donnée (`0..4`).
    #[inline]
    pub fn predire_valence(&self, espece: u8) -> f32 {
        let idx = espece as usize;
        if idx < NB_ESPECES_FLORE {
            self.matrice[0][idx]
        } else {
            0.0
        }
    }

    /// Mise à jour DeltaNet conditionnée par la surprise lors d'un repas :
    /// `M_{t+1} = λ M_t + η_t (v_t − M_t k_e) k_eᵀ`,
    /// avec `η_t = clamp(plasticite × ‖v_t − M_t k_e‖_∞, 0, 0.95)`.
    #[inline]
    pub fn apprendre_repas(
        &mut self,
        espece: u8,
        valence_reelle: f32,
        plasticite: f32,
        lambda: f32,
    ) {
        let idx = espece as usize;
        if idx >= NB_ESPECES_FLORE || plasticite <= 0.0 {
            return;
        }
        let v0 = valence_reelle.clamp(-1.0, 1.0);
        let v1 = v0.abs();
        let pred0 = self.matrice[0][idx];
        let pred1 = self.matrice[1][idx];
        let err0 = v0 - pred0;
        let err1 = v1 - pred1;
        let surprise = err0.abs().max(err1.abs());
        if surprise <= 1e-4 {
            return;
        }
        let eta = (plasticite * surprise).clamp(0.0, 0.95);
        // Rétention douce sur l'ensemble de la matrice uniquement à l'écriture.
        if lambda < 1.0 {
            for ligne in &mut self.matrice {
                for cell in ligne.iter_mut() {
                    *cell *= lambda;
                }
            }
        }
        // Mise à jour règle Delta sur la colonne `idx` (`k_e` = vecteur de base e).
        self.matrice[0][idx] = (self.matrice[0][idx] + eta * err0).clamp(-1.0, 1.0);
        self.matrice[1][idx] = (self.matrice[1][idx] + eta * err1).clamp(0.0, 1.0);
    }

    /// Sérialise la matrice en 16 flottants (pour `CreatureExportee`).
    pub fn en_vec(&self) -> Vec<f32> {
        let mut out = Vec::with_capacity(MEMOIRE_DELTA_TAILLE);
        for ligne in &self.matrice {
            out.extend_from_slice(ligne);
        }
        out
    }

    /// Restaure la matrice depuis 16 flottants sérialisés.
    pub fn depuis_tranche(tranche: &[f32]) -> Option<Self> {
        if tranche.len() != MEMOIRE_DELTA_TAILLE
            || tranche
                .iter()
                .any(|&v| !v.is_finite() || !(-1.0..=1.0).contains(&v))
        {
            return None;
        }
        let mut matrice = [[0.0; MEMOIRE_DELTA_DIM]; MEMOIRE_DELTA_DIM];
        for (i, ligne) in matrice.iter_mut().enumerate() {
            let debut = i * MEMOIRE_DELTA_DIM;
            ligne.copy_from_slice(&tranche[debut..debut + MEMOIRE_DELTA_DIM]);
        }
        Some(Self { matrice })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apprentissage_one_shot_baie_toxique() {
        let mut mem = MemoireDelta::nouvelle();
        assert!(mem.est_vide());
        assert_eq!(mem.predire_valence(2), 0.0);

        // Premier repas toxique sur espèce 2 (Pourpre) avec plasticité 0.85 :
        // erreur = -1.0, surprise = 1.0, eta = 0.85 -> apprentissage en un coup !
        mem.apprendre_repas(2, -1.0, 0.85, 0.995);
        assert!(
            mem.predire_valence(2) <= -0.80,
            "valence apprise trop faible : {}",
            mem.predire_valence(2)
        );
        // Aucune interférence sur les autres espèces.
        assert_eq!(mem.predire_valence(0), 0.0);
        assert_eq!(mem.predire_valence(1), 0.0);
        assert_eq!(mem.predire_valence(3), 0.0);
    }

    #[test]
    fn reapprentissage_rapide_apres_migration() {
        let mut mem = MemoireDelta::nouvelle();
        // En savane, l'espèce 1 (Or) est un fruit riche (+1.0).
        mem.apprendre_repas(1, 1.0, 0.85, 0.995);
        assert!(mem.predire_valence(1) >= 0.80);

        // Après migration en polaire, l'espèce 1 (Or) est toxique (-1.0) :
        // surprise = |-1.0 - 0.85| = 1.85 -> eta saturé à 0.95 -> bascule immédiate !
        mem.apprendre_repas(1, -1.0, 0.85, 0.995);
        assert!(
            mem.predire_valence(1) <= -0.80,
            "la créature aurait dû réapprendre en un coup après migration : {}",
            mem.predire_valence(1)
        );
    }

    #[test]
    fn plasticite_nulle_n_ecrit_jamais() {
        let mut mem = MemoireDelta::nouvelle();
        mem.apprendre_repas(2, -1.0, 0.0, 0.995);
        assert!(mem.est_vide());
    }

    #[test]
    fn aller_retour_serialisation() {
        let mut mem = MemoireDelta::nouvelle();
        mem.apprendre_repas(0, 0.35, 0.8, 0.995);
        mem.apprendre_repas(1, 1.0, 0.8, 0.995);
        mem.apprendre_repas(2, -1.0, 0.8, 0.995);
        let v = mem.en_vec();
        assert_eq!(v.len(), MEMOIRE_DELTA_TAILLE);
        let restaure = MemoireDelta::depuis_tranche(&v).expect("tranche valide");
        assert_eq!(restaure, mem);
    }

    #[test]
    fn sol_vivant_surpaturage_engrais_et_regeneration() {
        let mut sol = SolVivant::nouveau();
        let pos = Vec2::new(50.0, 50.0);
        assert_eq!(sol.fertilite_en(pos, 100.0, 100.0), 1.0);
        sol.brouter(pos, 100.0, 100.0, 0.30);
        assert!((sol.fertilite_en(pos, 100.0, 100.0) - 0.70).abs() < 1e-5);
        sol.fertiliser(pos, 100.0, 100.0, 0.60);
        assert!((sol.fertilite_en(pos, 100.0, 100.0) - 1.30).abs() < 1e-5);
        sol.regenerer(180.0, 180.0);
        let apres = sol.fertilite_en(pos, 100.0, 100.0);
        assert!(apres > 1.0 && apres < 1.30, "retour vers 1.0 : {apres}");
    }

    #[test]
    fn flore_dynamique_bascule_toxicite_sous_pression_et_relache() {
        let cfg = ConfigFlore {
            actif: true,
            defense_adaptative: true,
            flore_evolutive: true,
            espece_fruit: 1,
            espece_toxique: 2,
            ..Default::default()
        };
        let mut fd = EtatFloreDynamique::depuis_config(&cfg);
        assert!(fd.est_fruit(1));
        assert!(fd.est_toxique(2));

        // Sur-broutage de l'espèce 1 -> elle devient toxique et une espèce
        // délaissée relâche sa toxicité pour devenir fruit riche !
        for _ in 0..80 {
            fd.noter_repas(1, 0.01);
        }
        assert!(
            fd.est_toxique(1),
            "l'espèce 1 sur-broutée doit devenir toxique"
        );
        assert!(
            fd.est_fruit(2) || fd.est_fruit(3),
            "une espèce délaissée doit devenir fruit riche"
        );

        // La toxicité moyenne reste centrée autour de la cible sans tomber à 0.
        fd.evoluer_pas(360.0, 180.0);
        let moy = (fd.toxicite[1] + fd.toxicite[2] + fd.toxicite[3]) / 3.0;
        assert!(
            (moy - 0.42).abs() < 0.10,
            "toxicité moyenne attendue ~0.42, obtenu {moy}"
        );
    }

    #[test]
    fn transmission_culturelle_ne_jamais_effacer_savoir_par_ignorance() {
        let mut mentor = MemoireDelta::nouvelle();
        // Le mentor connaît le fruit (espèce 1), mais ignore la toxine (espèce 3).
        mentor.apprendre_repas(1, 0.9, 1.0, 0.995);

        let mut apprenant = MemoireDelta::nouvelle();
        // L'apprenant connaît déjà la toxine (espèce 3), mais ignore le fruit (espèce 1).
        apprenant.apprendre_repas(3, -0.9, 1.0, 0.995);
        let aversion_avant = apprenant.predire_valence(3);

        let modifie = apprenant.copier_culturellement(&mentor, 0.5);
        assert!(modifie);
        assert!(
            apprenant.predire_valence(1) > 0.3,
            "le savoir confirmé du mentor sur le fruit doit être transmis"
        );
        assert_eq!(
            apprenant.predire_valence(3),
            aversion_avant,
            "l'ignorance du mentor sur la toxine ne doit jamais effacer l'aversion apprise"
        );
    }
}
