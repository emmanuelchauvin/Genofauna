//! Carapace défensive, canal allié et cri / bioluminescence (étape 8b.3b).
//!
//! Deux mécanismes couplés pour faire émerger la course aux armements
//! **blindage vs agilité** et les comportements collectifs (**troupeaux**
//! d'herbivores et **meutes** de prédateurs) sans aucun comportement scripté :
//!
//! 1. **Gène `carapace ∈ [0 ; 1]`** : réduit les dégâts de morsure subis
//!    jusqu'à `reduction_degats_carapace` (ex. −75 %), mais alourdit la masse
//!    du corps (`× (1 + surcout_masse_carapace × carapace)`) et impose un coût
//!    métabolique continu (`cout_carapace × carapace × (r / r_ref)²`).
//! 2. **Canal sensoriel `Allie` + sortie cérébrale `Cri ∈ [0 ; 1]`** :
//!    - chaque œil perçoit les congénères de même classe écologique sur le
//!      canal `Allie` (`poids_presence_allie` si silencieux, amplifié jusqu'à
//!      `1,0` quand ils crient) ;
//!    - un cri (`cri > 0,05`) porte au-delà de la vue directe jusqu'à
//!      `portee_cri` (même la nuit) dans la direction de l'émetteur, en
//!      échange d'un coût métabolique `cout_cri × cri` ;
//!    - lors d'une morsure sur une proie blindée, la présence d'alliés armés
//!      de même classe dans `rayon_meute` réduit l'efficacité de la carapace
//!      (effet tenaille / encerclement de meute), en conservant exactement
//!      l'énergie du monde.

use serde::{Deserialize, Serialize};

/// Seuil minimal de cri pour émettre un signal acoustique longue portée.
pub const SEUIL_CRI_ACOUSTIQUE: f32 = 0.05;

/// Paramètres de la carapace et de la vie sociale (étape 8b.3b).
///
/// Inactif par défaut (`actif = false`), ce qui laisse toutes les simulations
/// et empreintes des étapes 1 à 8b.3a strictement inchangées.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigSocial {
    /// Active la carapace, le 4e canal `Allie`, la 3e sortie `Cri` et l'effet meute.
    pub actif: bool,
    /// Réduction maximale des dégâts de morsure à `carapace = 1,0` (dans `[0 ; 0,95]`).
    pub reduction_degats_carapace: f32,
    /// Surcoût relatif de masse à `carapace = 1,0` (`1,0` = masse doublée).
    pub surcout_masse_carapace: f32,
    /// Coût métabolique continu par seconde à `carapace = 1,0` pour un corps de rayon référence.
    pub cout_carapace: f32,
    /// Probabilité de muter `carapace` à la reproduction.
    pub proba_perturber_carapace: f32,
    /// Écart-type gaussien de la mutation de `carapace`.
    pub ecart_type_carapace: f32,
    /// Intensité de base d'un allié silencieux sur le canal `Allie` (`[0 ; 1]`).
    pub poids_presence_allie: f32,
    /// Portée acoustique maximale d'un cri d'allié (unités de monde ; `0` = vue seule).
    pub portee_cri: f32,
    /// Coût métabolique par seconde d'un cri à pleine intensité (`cri = 1,0`).
    pub cout_cri: f32,
    /// Rayon autour de la victime dans lequel un autre prédateur de même classe
    /// compte comme allié de meute pendant une morsure.
    pub rayon_meute: f32,
    /// Facteur d'encerclement : divise l'efficacité de la carapace par
    /// `1 + bonus_meute × nb_allies_meute`.
    pub bonus_meute: f32,
}

impl Default for ConfigSocial {
    fn default() -> Self {
        Self {
            actif: false,
            reduction_degats_carapace: 0.75,
            surcout_masse_carapace: 1.0,
            cout_carapace: 0.35,
            proba_perturber_carapace: 0.12,
            ecart_type_carapace: 0.10,
            poids_presence_allie: 0.35,
            portee_cri: 40.0,
            cout_cri: 0.15,
            rayon_meute: 14.0,
            bonus_meute: 0.75,
        }
    }
}

impl ConfigSocial {
    /// Vérifie la cohérence des paramètres sociaux et de carapace.
    pub fn valider(&self) -> Result<(), String> {
        if !self.reduction_degats_carapace.is_finite()
            || !(0.0..=0.95).contains(&self.reduction_degats_carapace)
        {
            return Err("social.reduction_degats_carapace doit être dans [0, 0.95]".to_string());
        }
        if !self.surcout_masse_carapace.is_finite() || self.surcout_masse_carapace < 0.0 {
            return Err("social.surcout_masse_carapace doit être ≥ 0".to_string());
        }
        if !self.cout_carapace.is_finite() || self.cout_carapace < 0.0 {
            return Err("social.cout_carapace doit être ≥ 0".to_string());
        }
        if !self.proba_perturber_carapace.is_finite()
            || !(0.0..=1.0).contains(&self.proba_perturber_carapace)
        {
            return Err("social.proba_perturber_carapace doit être dans [0, 1]".to_string());
        }
        if !self.ecart_type_carapace.is_finite() || self.ecart_type_carapace < 0.0 {
            return Err("social.ecart_type_carapace doit être ≥ 0".to_string());
        }
        if !self.poids_presence_allie.is_finite()
            || !(0.0..=1.0).contains(&self.poids_presence_allie)
        {
            return Err("social.poids_presence_allie doit être dans [0, 1]".to_string());
        }
        if !self.portee_cri.is_finite() || self.portee_cri < 0.0 {
            return Err("social.portee_cri doit être ≥ 0".to_string());
        }
        if !self.cout_cri.is_finite() || self.cout_cri < 0.0 {
            return Err("social.cout_cri doit être ≥ 0".to_string());
        }
        if !self.rayon_meute.is_finite() || self.rayon_meute < 0.0 {
            return Err("social.rayon_meute doit être ≥ 0".to_string());
        }
        if !self.bonus_meute.is_finite() || self.bonus_meute < 0.0 {
            return Err("social.bonus_meute doit être ≥ 0".to_string());
        }
        Ok(())
    }

    /// Multiplicateur de masse dû à la carapace (`1,0` si inactif ou carapace nulle).
    #[inline]
    pub fn facteur_masse(&self, carapace: f32) -> f32 {
        if !self.actif || carapace <= 0.0 {
            1.0
        } else {
            1.0 + self.surcout_masse_carapace * carapace.clamp(0.0, 1.0)
        }
    }

    /// Multiplicateur de dégâts de morsure subis par une victime de carapace
    /// `carapace` attaquée en présence de `allies_meute` autres prédateurs
    /// alliés dans `rayon_meute`.
    #[inline]
    pub fn facteur_degats(&self, carapace: f32, allies_meute: u32) -> f32 {
        if !self.actif || carapace <= 0.0 {
            return 1.0;
        }
        let reduction_base =
            (self.reduction_degats_carapace * carapace.clamp(0.0, 1.0)).clamp(0.0, 0.95);
        let reduction_eff = if allies_meute > 0 && self.bonus_meute > 0.0 {
            reduction_base / (1.0 + self.bonus_meute * allies_meute as f32)
        } else {
            reduction_base
        };
        (1.0 - reduction_eff).clamp(0.05, 1.0)
    }

    /// Multiplicateur d'intensité visuelle d'un allié sur le canal `Allie`
    /// selon son niveau de cri (`[poids_presence_allie ; 1,0]`).
    #[inline]
    pub fn intensite_signal_visuel(&self, cri: f32) -> f32 {
        let base = self.poids_presence_allie;
        (base + (1.0 - base) * cri.clamp(0.0, 1.0)).clamp(0.0, 1.0)
    }

    /// Nombre de sorties supplémentaires du cerveau (`1` pour le cri si actif, `0` sinon).
    #[inline]
    pub fn sorties_supplementaires(&self) -> usize {
        usize::from(self.actif)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaut_inactif_et_valide() {
        let cfg = ConfigSocial::default();
        assert!(!cfg.actif);
        cfg.valider().unwrap();
        assert_eq!(cfg.facteur_masse(1.0), 1.0);
        assert_eq!(cfg.facteur_degats(1.0, 0), 1.0);
        assert_eq!(cfg.sorties_supplementaires(), 0);
    }

    #[test]
    fn carapace_reduit_degats_et_meute_perce_blindage() {
        let cfg = ConfigSocial {
            actif: true,
            ..Default::default()
        };
        cfg.valider().unwrap();
        assert!((cfg.facteur_masse(0.0) - 1.0).abs() < 1e-6);
        assert!((cfg.facteur_masse(1.0) - 2.0).abs() < 1e-6);

        let solo = cfg.facteur_degats(1.0, 0);
        let duo = cfg.facteur_degats(1.0, 1);
        let trio = cfg.facteur_degats(1.0, 2);
        assert!((solo - 0.25).abs() < 1e-6);
        assert!(duo > solo && trio > duo && trio < 1.0);
        assert_eq!(cfg.facteur_degats(0.0, 0), 1.0);
        assert_eq!(cfg.facteur_degats(0.0, 3), 1.0);
    }

    #[test]
    fn signal_visuel_croit_avec_le_cri() {
        let cfg = ConfigSocial {
            actif: true,
            ..Default::default()
        };
        assert!((cfg.intensite_signal_visuel(0.0) - 0.35).abs() < 1e-6);
        assert!((cfg.intensite_signal_visuel(1.0) - 1.0).abs() < 1e-6);
    }
}
