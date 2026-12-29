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

    // --- 5. Méta-plasticité locale hétérogène, traces d'éligibilité & neuromodulation interne (V2.1 — Étape 18a) ---
    /// Active la méta-plasticité locale hétérogène (règles ABCD par câble,
    /// traces d'éligibilité différées `e_ij` et neurones cachés neuromodulateurs
    /// internes). Strictement opt-in (`false` par défaut → empreintes 1–17c intactes).
    pub meta_plasticite_active: bool,
    /// Vitesse maximale d'apprentissage synaptique local quand `eta = 1,0` (par s).
    pub taux_meta_max: f32,
    /// Constante de temps minimale des traces d'éligibilité (secondes).
    pub tau_eligibilite_min: f32,
    /// Constante de temps maximale des traces d'éligibilité (secondes).
    pub tau_eligibilite_max: f32,
    /// Rappel homéostatique lent vers les poids innés (par s).
    pub rappel_meta: f32,
    /// Borne maximale en valeur absolue des poids synaptiques en mode méta-plastique
    /// (prévient la saturation motrice par dérive de poids non bornés ; `> 0`).
    pub poids_meta_max: f32,
    /// Coût métabolique continu par seconde et par unité d'`eta` plastique cumulée.
    pub cout_synapse_plastique: f32,
    /// Coût métabolique continu par seconde par neurone caché neuromodulateur interne.
    pub cout_neuromod_interne: f32,
    /// Poids du signal neuromodulateur interne émis par le cerveau dans `[0 ; 1]`.
    pub poids_neuromod_interne: f32,
    /// Probabilité de muter la règle de plasticité locale d'un câble actif à la naissance.
    pub proba_muter_plasticite_cable: f32,
    /// Probabilité, lorsqu'une synapse déjà plastique est tirée à mutation,
    /// de la re-figer immédiatement en synapse innée (`eta = 0`) afin de
    /// préserver la séparation réflexes innés / synapses plastiques sélectives.
    /// Défaut `0.0` → empreintes antérieures strictement intactes.
    pub proba_figer_synapse_plastique: f32,
    /// Probabilité de basculer le rôle neuromodulateur d'un neurone caché à la naissance.
    pub proba_basculer_modulateur: f32,

    // --- 6. Modularité cérébrale protégée anti-bloat (V2.4 — Étape 18d) ---
    /// Active les modules cérébraux à taux de mutation propre évolutif et l'élagage
    /// doux des câbles quasi-nuls au-delà de `seuil_elagage_bloat`.
    /// Strictement opt-in (`false` par défaut → empreintes 1–18c intactes).
    pub modularite_protegee: bool,
    /// Probabilité de muter le taux de mutation propre d'un module à la naissance.
    pub proba_muter_taux_module: f32,
    /// Nombre de câbles actifs au-delà duquel l'élagage anti-bloat des câbles
    /// quasi-nuls (`|w| < 0,025`) s'applique doucement.
    pub seuil_elagage_bloat: usize,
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
            meta_plasticite_active: false,
            taux_meta_max: 0.25,
            tau_eligibilite_min: 0.5,
            tau_eligibilite_max: 15.0,
            rappel_meta: 0.002,
            poids_meta_max: 6.0,
            cout_synapse_plastique: 0.003,
            cout_neuromod_interne: 0.015,
            poids_neuromod_interne: 0.50,
            proba_muter_plasticite_cable: 0.12,
            proba_figer_synapse_plastique: 0.0,
            proba_basculer_modulateur: 0.04,
            modularite_protegee: false,
            proba_muter_taux_module: 0.08,
            seuil_elagage_bloat: 80,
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
        for (nom, val) in [
            ("cognition.taux_meta_max", self.taux_meta_max),
            ("cognition.rappel_meta", self.rappel_meta),
            (
                "cognition.cout_synapse_plastique",
                self.cout_synapse_plastique,
            ),
            (
                "cognition.cout_neuromod_interne",
                self.cout_neuromod_interne,
            ),
        ] {
            if !val.is_finite() || val < 0.0 {
                return Err(format!("{nom} doit être ≥ 0 (valeur actuelle : {val})"));
            }
        }
        if !self.tau_eligibilite_min.is_finite()
            || !self.tau_eligibilite_max.is_finite()
            || self.tau_eligibilite_min <= 0.0
            || self.tau_eligibilite_max < self.tau_eligibilite_min
        {
            return Err(
                "cognition.tau_eligibilite_min/max invalides (0 < min ≤ max requis)".to_string(),
            );
        }
        if !self.poids_meta_max.is_finite() || self.poids_meta_max <= 0.0 {
            return Err("cognition.poids_meta_max doit être strictement positif".to_string());
        }
        for (nom, val) in [
            (
                "cognition.poids_neuromod_interne",
                self.poids_neuromod_interne,
            ),
            (
                "cognition.proba_muter_plasticite_cable",
                self.proba_muter_plasticite_cable,
            ),
            (
                "cognition.proba_figer_synapse_plastique",
                self.proba_figer_synapse_plastique,
            ),
            (
                "cognition.proba_basculer_modulateur",
                self.proba_basculer_modulateur,
            ),
            (
                "cognition.proba_muter_taux_module",
                self.proba_muter_taux_module,
            ),
        ] {
            if !val.is_finite() || !(0.0..=1.0).contains(&val) {
                return Err(format!(
                    "{nom} doit être dans [0 ; 1] (valeur actuelle : {val})"
                ));
            }
        }
        Ok(())
    }

    /// Indique si au moins une forme de plasticité synaptique neuromodulée
    /// (Hebb globale étape 11 ou méta-plasticité locale V2.1 étape 18a) consomme
    /// le signal `Creature::neuromodulateur`.
    #[inline]
    pub fn neuromodulation_synaptique_active(&self) -> bool {
        self.actif && (self.plasticite_hebb_active || self.meta_plasticite_active)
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
