//! Cognition avancée, camouflage/embuscade et apprentissage social (étape 10b).
//!
//! Ce module est pur et déterministe :
//! - `ConfigCognition` est **inactif par défaut** (`actif = false`), afin que
//!   les empreintes historiques des étapes 1 à 10a restent strictement
//!   inchangées ;
//! - **Neuromodulation émotionnelle CTRNN** : `peur`, `faim` et `fatigue`
//!   modulent dynamiquement le gain des neurones cachés (adrénaline en fuite,
//!   vigilance en chasse, économie au repos) ;
//! - **Camouflage & embuscade** (`Genome::camouflage ∈ [0 ; 1]`) : réduit la
//!   détection visuelle par les autres créatures lorsque l'individu est lent
//!   ou immobile, donne un bonus de morsure en embuscade, en échange d'un coût
//!   métabolique continu et d'une légère pénalité motrice ;
//! - **Apprentissage social DeltaNet** : observer un allié proche manger un
//!   fruit riche ou une baie toxique met à jour faiblement sa propre mémoire
//!   associative.

use serde::{Deserialize, Serialize};

/// Paramètres de la cognition 10b (section `[cognition]`).
///
/// Inactif par défaut (`actif = false`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigCognition {
    /// Active la neuromodulation émotionnelle, le camouflage/embuscade et
    /// l'apprentissage social DeltaNet.
    pub actif: bool,

    // --- 1. Neuromodulation émotionnelle CTRNN ---
    /// Hausse maximale du gain des neurones cachés lorsque `peur = 1` (adrénaline).
    pub gain_peur: f32,
    /// Hausse maximale du gain des neurones cachés lorsque `faim = 1` (vigilance).
    pub gain_faim: f32,
    /// Réduction maximale du gain des neurones cachés lorsque `fatigue = 1` (repos).
    pub attenuation_fatigue: f32,

    // --- 2. Camouflage & embuscade ---
    /// Réduction maximale de la visibilité (`0,75` → −75 % de signal visuel
    /// quand `camouflage = 1` et la créature est immobile).
    pub reduction_visibilite_max: f32,
    /// Vitesse (u/s) au-delà de laquelle le mouvement brise totalement le camouflage.
    pub vitesse_rupture_camouflage: f32,
    /// Coût métabolique continu par seconde pour `camouflage = 1`.
    pub cout_camouflage: f32,
    /// Pénalité fractionnaire de force motrice pour `camouflage = 1`.
    pub penalite_force_camouflage: f32,
    /// Bonus multiplicatif maximal de dégâts de morsure en embuscade (`0,60` → +60 %).
    pub bonus_embuscade: f32,
    /// Probabilité de muter `camouflage` à chaque naissance.
    pub proba_perturber_camouflage: f32,
    /// Écart-type gaussien de mutation de `camouflage`.
    pub ecart_type_camouflage: f32,

    // --- 3. Apprentissage social DeltaNet ---
    /// Rayon (u) dans lequel un allié observe le repas d'un congénère.
    pub rayon_apprentissage_social: f32,
    /// Fraction de la plasticité DeltaNet appliquée lors d'un apprentissage
    /// par observation sociale (`[0 ; 1]`).
    pub taux_apprentissage_social: f32,

    // --- 4. Plasticité synaptique générale : Hebb neuromodulé CTRNN (étape 11) ---
    /// Active la plasticité hebbienne neuromodulée (règle d'Oja bornée) sur
    /// les poids du cerveau CTRNN au cours de la vie. Inactif par défaut.
    pub plasticite_hebb_active: bool,
    /// Vitesse d'apprentissage synaptique maximale à `plasticite_hebb = 1,0` (par s).
    pub taux_hebb_max: f32,
    /// Rappel homéostatique lent vers les poids innés du génome (par s).
    pub rappel_homeostatique: f32,
    /// Coût métabolique continu par seconde à `plasticite_hebb = 1,0`.
    pub cout_plasticite_hebb: f32,
    /// Probabilité de muter `Genome::plasticite_hebb` à chaque naissance.
    pub proba_perturber_hebb: f32,
    /// Écart-type gaussien de mutation de `Genome::plasticite_hebb`.
    pub ecart_type_hebb: f32,
}

impl Default for ConfigCognition {
    fn default() -> Self {
        Self {
            actif: false,
            gain_peur: 0.45,
            gain_faim: 0.25,
            attenuation_fatigue: 0.35,
            reduction_visibilite_max: 0.75,
            vitesse_rupture_camouflage: 4.0,
            cout_camouflage: 0.22,
            penalite_force_camouflage: 0.12,
            bonus_embuscade: 0.60,
            proba_perturber_camouflage: 0.12,
            ecart_type_camouflage: 0.10,
            rayon_apprentissage_social: 16.0,
            taux_apprentissage_social: 0.40,
            plasticite_hebb_active: false,
            taux_hebb_max: 0.06,
            rappel_homeostatique: 0.004,
            cout_plasticite_hebb: 0.20,
            proba_perturber_hebb: 0.12,
            ecart_type_hebb: 0.10,
        }
    }
}

impl ConfigCognition {
    /// Vérifie la cohérence des paramètres de `[cognition]`.
    pub fn valider(&self) -> Result<(), String> {
        for (nom, val) in [
            ("cognition.gain_peur", self.gain_peur),
            ("cognition.gain_faim", self.gain_faim),
            ("cognition.cout_camouflage", self.cout_camouflage),
            ("cognition.bonus_embuscade", self.bonus_embuscade),
            (
                "cognition.ecart_type_camouflage",
                self.ecart_type_camouflage,
            ),
            (
                "cognition.rayon_apprentissage_social",
                self.rayon_apprentissage_social,
            ),
        ] {
            if !val.is_finite() || val < 0.0 {
                return Err(format!("{nom} doit être ≥ 0 (valeur actuelle : {val})"));
            }
        }
        if !self.attenuation_fatigue.is_finite() || !(0.0..=0.9).contains(&self.attenuation_fatigue)
        {
            return Err("cognition.attenuation_fatigue doit être dans [0 ; 0,9]".to_string());
        }
        if !self.reduction_visibilite_max.is_finite()
            || !(0.0..=0.95).contains(&self.reduction_visibilite_max)
        {
            return Err("cognition.reduction_visibilite_max doit être dans [0 ; 0,95]".to_string());
        }
        if !self.vitesse_rupture_camouflage.is_finite() || self.vitesse_rupture_camouflage <= 0.0 {
            return Err(
                "cognition.vitesse_rupture_camouflage doit être strictement positif".to_string(),
            );
        }
        if !self.penalite_force_camouflage.is_finite()
            || !(0.0..=0.8).contains(&self.penalite_force_camouflage)
        {
            return Err("cognition.penalite_force_camouflage doit être dans [0 ; 0,8]".to_string());
        }
        if !self.proba_perturber_camouflage.is_finite()
            || !(0.0..=1.0).contains(&self.proba_perturber_camouflage)
        {
            return Err("cognition.proba_perturber_camouflage doit être dans [0 ; 1]".to_string());
        }
        if !self.taux_apprentissage_social.is_finite()
            || !(0.0..=1.0).contains(&self.taux_apprentissage_social)
        {
            return Err("cognition.taux_apprentissage_social doit être dans [0 ; 1]".to_string());
        }
        for (nom, val) in [
            ("cognition.taux_hebb_max", self.taux_hebb_max),
            ("cognition.rappel_homeostatique", self.rappel_homeostatique),
            ("cognition.cout_plasticite_hebb", self.cout_plasticite_hebb),
            ("cognition.ecart_type_hebb", self.ecart_type_hebb),
        ] {
            if !val.is_finite() || val < 0.0 {
                return Err(format!("{nom} doit être ≥ 0 (valeur actuelle : {val})"));
            }
        }
        if !self.proba_perturber_hebb.is_finite()
            || !(0.0..=1.0).contains(&self.proba_perturber_hebb)
        {
            return Err("cognition.proba_perturber_hebb doit être dans [0 ; 1]".to_string());
        }
        Ok(())
    }

    /// Gain émotionnel appliqué aux neurones cachés CTRNN (`1.0` si inactif).
    #[inline]
    pub fn gain_emotionnel(&self, peur: f32, faim: f32, fatigue: f32) -> f32 {
        if !self.actif {
            return 1.0;
        }
        let g = 1.0 + self.gain_peur * peur.clamp(0.0, 1.0) + self.gain_faim * faim.clamp(0.0, 1.0)
            - self.attenuation_fatigue * fatigue.clamp(0.0, 1.0);
        g.clamp(0.35, 2.2)
    }

    /// Camouflage instantané effectif dans `[0 ; 1]` selon le gène et la vitesse.
    /// Plus la créature reste immobile/lente, plus le camouflage est efficace.
    #[inline]
    pub fn camouflage_effectif(&self, camouflage: f32, vitesse: f32) -> f32 {
        if !self.actif || camouflage <= 0.0 {
            return 0.0;
        }
        let immobilite = (1.0 - vitesse.max(0.0) / self.vitesse_rupture_camouflage).clamp(0.0, 1.0);
        camouflage.clamp(0.0, 1.0) * immobilite
    }

    /// Facteur multiplicatif de visibilité perçue par un observateur (`1.0` = pleine visibilité).
    #[inline]
    pub fn facteur_visibilite(&self, camouflage: f32, vitesse: f32) -> f32 {
        let eff = self.camouflage_effectif(camouflage, vitesse);
        (1.0 - self.reduction_visibilite_max * eff).clamp(0.05, 1.0)
    }

    /// Facteur multiplicatif de dégâts de morsure en embuscade (`>= 1.0`).
    #[inline]
    pub fn facteur_embuscade(&self, camouflage: f32, vitesse: f32) -> f32 {
        let eff = self.camouflage_effectif(camouflage, vitesse);
        if eff <= 0.15 {
            1.0
        } else {
            1.0 + self.bonus_embuscade * eff
        }
    }

    /// Facteur multiplicatif de force motrice (`<= 1.0`).
    #[inline]
    pub fn facteur_force(&self, camouflage: f32) -> f32 {
        if !self.actif || camouflage <= 0.0 {
            return 1.0;
        }
        (1.0 - self.penalite_force_camouflage * camouflage.clamp(0.0, 1.0)).clamp(0.2, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaut_inactif_et_valide() {
        let c = ConfigCognition::default();
        assert!(!c.actif);
        assert_eq!(c.valider(), Ok(()));
        assert_eq!(c.gain_emotionnel(1.0, 1.0, 0.0), 1.0);
        assert_eq!(c.facteur_visibilite(1.0, 0.0), 1.0);
        assert_eq!(c.facteur_embuscade(1.0, 0.0), 1.0);
        assert_eq!(c.facteur_force(1.0), 1.0);
    }

    #[test]
    fn neuromodulation_amplifie_peur_et_faim_et_amortit_fatigue() {
        let c = ConfigCognition {
            actif: true,
            ..ConfigCognition::default()
        };
        let neutre = c.gain_emotionnel(0.0, 0.0, 0.0);
        let alerte = c.gain_emotionnel(1.0, 0.5, 0.0);
        let epuise = c.gain_emotionnel(0.0, 0.0, 1.0);
        assert!((neutre - 1.0).abs() < 1e-6);
        assert!(alerte > 1.5, "peur + faim doivent augmenter le gain");
        assert!(epuise < 0.7, "fatigue doit amortir le gain");
    }

    #[test]
    fn camouflage_reduit_visibilite_a_l_arret_et_se_rompt_en_course() {
        let c = ConfigCognition {
            actif: true,
            ..ConfigCognition::default()
        };
        let vis_immobile = c.facteur_visibilite(1.0, 0.0);
        let vis_lente = c.facteur_visibilite(1.0, 2.0);
        let vis_course = c.facteur_visibilite(1.0, 6.0);
        assert!((vis_immobile - 0.25).abs() < 1e-6);
        assert!(vis_lente > vis_immobile && vis_lente < 1.0);
        assert!((vis_course - 1.0).abs() < 1e-6);
        assert!(c.facteur_embuscade(1.0, 0.0) > 1.5);
        assert_eq!(c.facteur_embuscade(1.0, 6.0), 1.0);
    }
}
