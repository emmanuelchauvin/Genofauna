//! Sérialisation autonome d'une créature (étape 6 : migrations entre îlots et
//! import/export manuel de bestiaires).
//!
//! Format JSON versionné (`VERSION_EXPORT = 1`), léger et extensible : il
//! transporte le génome, la lignée, l'îlot d'origine, l'énergie et la
//! cinématique pour les migrations physiques, ainsi qu'un emplacement réservé
//! (`etats_internes`) pour la future étape 7.

use serde::{Deserialize, Serialize};

use crate::creature::Creature;
use crate::energie::Energie;
use crate::entites::Identifiant;
use crate::flore::MemoireDelta;
use crate::genome::Genome;
use crate::geometrie::Vec2;

/// Version actuelle du format d'export autonome d'une créature.
pub const VERSION_EXPORT: u32 = 1;

/// Une créature sérialisée de façon autonome, utilisable aussi bien dans une
/// file de migration entre îlots que dans un fichier JSON partagé à la main.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreatureExportee {
    #[serde(default = "version_defaut")]
    pub version: u32,
    pub genome: Genome,
    /// Nom de l'îlot d'origine de cette lignée (vide si inconnu ou monde seul).
    #[serde(default)]
    pub ilot_origine: String,
    /// Identifiant de l'îlot d'origine dans l'archipel (0 par défaut).
    #[serde(default)]
    pub code_ilot_origine: u16,
    /// Fondateur de la lignée.
    #[serde(default)]
    pub fondateur: Identifiant,
    /// Génération de la créature.
    #[serde(default)]
    pub generation: u32,
    /// Âge au moment de l'export, en pas.
    #[serde(default)]
    pub age: u64,
    /// Énergie de réserve (en millièmes) transportée en migration naturelle.
    #[serde(default)]
    pub energie_milliemes: i64,
    /// Énergie du corps (en millièmes) transportée en migration naturelle.
    #[serde(default)]
    pub energie_corps_milliemes: i64,
    /// Énergie alimentaire transportée en poche (en millièmes, étape 12).
    #[serde(default)]
    pub energie_transportee_milliemes: i64,
    /// Orientation au départ (radians).
    #[serde(default)]
    pub orientation: f32,
    /// Vitesse au départ.
    #[serde(default)]
    pub vitesse: Vec2,
    /// Délai anti ping-pong restant (en pas) avant une nouvelle migration.
    #[serde(default)]
    pub cooldown_migration: u32,
    /// États internes `[faim, peur, fatigue]` (étape 7a).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub etats_internes: Option<Vec<f32>>,
    /// États cachés persistants `h_i(t)` du CTRNN (étape 7b, dans `[−1 ; 1]`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub etats_caches: Option<Vec<f32>>,
    /// Micro-matrice associative DeltaNet `4 × 4` aplatie (16 flottants dans
    /// `[−1 ; 1]`, étape 8b.3a). Absente tant qu'elle est vide.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memoire_delta: Option<Vec<f32>>,
}

fn version_defaut() -> u32 {
    VERSION_EXPORT
}

impl CreatureExportee {
    /// Capture l'état complet d'une créature vivante pour export ou migration.
    pub fn depuis_creature(creature: &Creature, ilot_origine: String) -> Self {
        let etats_internes =
            if creature.faim != 0.0 || creature.peur != 0.0 || creature.fatigue != 0.0 {
                Some(vec![creature.faim, creature.peur, creature.fatigue])
            } else {
                None
            };
        let etats_caches = if !creature.etats_caches.is_empty() {
            Some(creature.etats_caches.clone())
        } else {
            None
        };
        let memoire_delta = if !creature.memoire_delta.est_vide() {
            Some(creature.memoire_delta.en_vec())
        } else {
            None
        };
        Self {
            version: VERSION_EXPORT,
            genome: creature.genome.clone(),
            ilot_origine,
            code_ilot_origine: creature.ilot_origine,
            fondateur: creature.fondateur,
            generation: creature.generation,
            age: creature.age,
            energie_milliemes: creature.energie.milliemes(),
            energie_corps_milliemes: creature.energie_corps.milliemes(),
            energie_transportee_milliemes: creature.energie_transportee.milliemes(),
            orientation: creature.corps.orientation,
            vitesse: creature.corps.vitesse,
            cooldown_migration: creature.cooldown_migration,
            etats_internes,
            etats_caches,
            memoire_delta,
        }
    }

    /// Énergie totale transportée (`réserve + corps + transportée`), en millièmes exacts.
    pub fn energie_totale(&self) -> Energie {
        Energie(
            self.energie_milliemes
                + self.energie_corps_milliemes
                + self.energie_transportee_milliemes,
        )
    }

    /// Vérifie que le format et le génome sont valides.
    pub fn valider(&self) -> Result<(), String> {
        if self.version == 0 || self.version > VERSION_EXPORT {
            return Err(format!(
                "version d'export inconnue : {} (attendu : 1..={VERSION_EXPORT})",
                self.version
            ));
        }
        self.genome
            .valider()
            .map_err(|e| format!("génome invalide : {e}"))?;
        if self.energie_milliemes < 0 || self.energie_corps_milliemes < 0 {
            return Err("une créature exportée ne peut pas avoir d'énergie négative".to_string());
        }
        if !self.orientation.is_finite()
            || !self.vitesse.x.is_finite()
            || !self.vitesse.y.is_finite()
        {
            return Err("cinématique invalide (NaN ou infini)".to_string());
        }
        if let Some(etats) = &self.etats_internes
            && etats
                .iter()
                .any(|&v| !v.is_finite() || !(0.0..=1.0).contains(&v))
        {
            return Err("états internes invalides (attendu dans [0, 1])".to_string());
        }
        if let Some(caches) = &self.etats_caches
            && caches
                .iter()
                .any(|&v| !v.is_finite() || !(-1.0..=1.0).contains(&v))
        {
            return Err("états cachés CTRNN invalides (attendu dans [-1, 1])".to_string());
        }
        if let Some(delta) = &self.memoire_delta
            && MemoireDelta::depuis_tranche(delta).is_none()
        {
            return Err(
                "mémoire DeltaNet invalide (attendu : 16 flottants finis dans [-1, 1])".to_string(),
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ConfigCreatures;

    #[test]
    fn validation_et_energie_creature_exportee() {
        let c = ConfigCreatures::default();
        let genome = Genome::braitenberg(&c);
        let export = CreatureExportee {
            version: VERSION_EXPORT,
            genome: genome.clone(),
            ilot_origine: "polaire".to_string(),
            code_ilot_origine: 2,
            fondateur: 42,
            generation: 15,
            age: 300,
            energie_milliemes: 65_000,
            energie_corps_milliemes: 20_000,
            energie_transportee_milliemes: 0,
            orientation: 1.25,
            vitesse: Vec2::new(1.5, -0.5),
            cooldown_migration: 900,
            etats_internes: None,
            etats_caches: None,
            memoire_delta: None,
        };
        export.valider().unwrap();
        assert_eq!(export.energie_totale(), Energie(85_000));
        assert_eq!(export.genome, genome);

        let mut invalide = export.clone();
        invalide.version = 99;
        assert!(invalide.valider().is_err());

        let mut energie_neg = export;
        energie_neg.energie_milliemes = -1;
        assert!(energie_neg.valider().is_err());
    }
}
