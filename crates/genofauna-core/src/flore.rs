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
        Ok(())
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
}
