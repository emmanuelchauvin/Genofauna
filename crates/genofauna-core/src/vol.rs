//! Faune aérienne : oiseaux, rapaces et vol 3D (étape 9a).
//!
//! Ajoute un gène continu `Genome::vol ∈ [0 ; 1]` et une hauteur de vol
//! dynamique `Creature::hauteur_vol` au-dessus du relief/eau, inactifs par défaut
//! (`ConfigVol::actif = false` → empreintes 1 à 8b.3c strictement inchangées) :
//!
//! - **Décollage & croisière (`vol >= seuil_vol`) :** une créature volante
//!   s'élève au-dessus du relief et de l'eau, franchit librement falaises,
//!   montagnes, lacs et obstacles, bénéficie d'un bonus de vitesse et d'une
//!   portée visuelle élargie en altitude, et échappe aux prédateurs au sol.
//! - **Piqué & repas :** pour manger une granule au sol ou mordre une proie
//!   terrestre/aquatique, l'oiseau descend en piqué (`hauteur_vol <= HAUTEUR_CONTACT`),
//!   s'exposant brièvement avant de redécoller ; un rapace volant peut aussi
//!   chasser un autre oiseau en plein vol (`|Δhauteur| <= HAUTEUR_CONTACT`).
//! - **Compromis physique :** voler coûte une énergie continue proportionnelle
//!   à la surface corporelle et fortement majorée par la carapace (un oiseau
//!   est léger et agile, pas blindé).

use serde::{Deserialize, Serialize};

/// Hauteur maximale au-dessus du sol (u) permettant de manger une granule ou
/// de mordre une créature au sol (et écart maximal `|Δh|` pour un combat aérien).
pub const HAUTEUR_CONTACT_VOL: f32 = 2.5;

/// Paramètres de la faune aérienne et du vol 3D (étape 9a).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigVol {
    /// Active le gène `vol`, l'altitude de vol 3D et les règles aériennes.
    pub actif: bool,
    /// Seuil minimal de `Genome::vol` pour pouvoir décoller (`[0,1 ; 0,9]`, défaut `0,30`).
    pub seuil_vol: f32,
    /// Altitude maximale de croisière au-dessus du sol/eau à `vol = 1,0` (u).
    pub altitude_croisiere_max: f32,
    /// Bonus relatif de portée visuelle en altitude maximale (`0,55` = +55 %).
    pub bonus_portee_vue: f32,
    /// Bonus relatif de poussée en vol à `vol = 1,0` (`0,35` = +35 %, zéro pente).
    pub bonus_vitesse_vol: f32,
    /// Coût métabolique continu (par seconde) en vol à `vol = 1,0` (rayon référence).
    pub cout_vol: f32,
    /// Coût métabolique continu d'entretien des ailes même posé au sol.
    pub cout_ailes_sol: f32,
    /// Multiplicateur de surcoût de portance dû à la carapace (`2,0` = ×3 à carapace 1).
    pub surcout_carapace_vol: f32,
    /// Probabilité de muter `Genome::vol` à la reproduction.
    pub proba_perturber_vol: f32,
    /// Écart-type gaussien de la mutation de `Genome::vol`.
    pub ecart_type_vol: f32,
}

impl Default for ConfigVol {
    fn default() -> Self {
        Self {
            actif: false,
            seuil_vol: 0.30,
            altitude_croisiere_max: 16.0,
            bonus_portee_vue: 0.55,
            bonus_vitesse_vol: 0.35,
            cout_vol: 0.38,
            cout_ailes_sol: 0.08,
            surcout_carapace_vol: 2.0,
            proba_perturber_vol: 0.12,
            ecart_type_vol: 0.12,
        }
    }
}

impl ConfigVol {
    /// Vérifie la cohérence des paramètres de vol.
    pub fn valider(&self) -> Result<(), String> {
        if !self.seuil_vol.is_finite() || !(0.05..=0.95).contains(&self.seuil_vol) {
            return Err("vol.seuil_vol doit être dans [0.05, 0.95]".to_string());
        }
        if !self.altitude_croisiere_max.is_finite() || self.altitude_croisiere_max <= 0.0 {
            return Err("vol.altitude_croisiere_max doit être > 0".to_string());
        }
        if !self.bonus_portee_vue.is_finite() || self.bonus_portee_vue < 0.0 {
            return Err("vol.bonus_portee_vue doit être ≥ 0".to_string());
        }
        if !self.bonus_vitesse_vol.is_finite() || self.bonus_vitesse_vol < 0.0 {
            return Err("vol.bonus_vitesse_vol doit être ≥ 0".to_string());
        }
        if !self.cout_vol.is_finite() || self.cout_vol < 0.0 {
            return Err("vol.cout_vol doit être ≥ 0".to_string());
        }
        if !self.cout_ailes_sol.is_finite() || self.cout_ailes_sol < 0.0 {
            return Err("vol.cout_ailes_sol doit être ≥ 0".to_string());
        }
        if !self.surcout_carapace_vol.is_finite() || self.surcout_carapace_vol < 0.0 {
            return Err("vol.surcout_carapace_vol doit être ≥ 0".to_string());
        }
        if !self.proba_perturber_vol.is_finite() || !(0.0..=1.0).contains(&self.proba_perturber_vol)
        {
            return Err("vol.proba_perturber_vol doit être dans [0, 1]".to_string());
        }
        if !self.ecart_type_vol.is_finite() || self.ecart_type_vol < 0.0 {
            return Err("vol.ecart_type_vol doit être ≥ 0".to_string());
        }
        Ok(())
    }

    /// La créature est-elle capable de voler ?
    #[inline]
    pub fn peut_voler(&self, vol: f32) -> bool {
        self.actif && vol >= self.seuil_vol
    }

    /// Altitude de croisière cible au-dessus du sol/eau pour un gène `vol`.
    #[inline]
    pub fn altitude_croisiere(&self, vol: f32) -> f32 {
        if !self.peut_voler(vol) {
            return 0.0;
        }
        let frac = ((vol - self.seuil_vol) / (1.0 - self.seuil_vol).max(1e-4)).clamp(0.0, 1.0);
        self.altitude_croisiere_max * (0.28 + 0.72 * frac)
    }

    /// Multiplicateur de portée visuelle selon `hauteur_vol` (`1,0` au sol).
    #[inline]
    pub fn facteur_vue(&self, hauteur_vol: f32) -> f32 {
        if !self.actif || hauteur_vol <= 0.1 {
            return 1.0;
        }
        let h_norm = (hauteur_vol / self.altitude_croisiere_max.max(1.0)).clamp(0.0, 1.0);
        1.0 + self.bonus_portee_vue * h_norm
    }

    /// Multiplicateur de poussée en vol (zéro pente ; `1,0` + bonus jusqu'à `bonus_vitesse_vol`).
    #[inline]
    pub fn facteur_poussee_vol(&self, vol: f32) -> f32 {
        let frac = ((vol - self.seuil_vol) / (1.0 - self.seuil_vol).max(1e-4)).clamp(0.0, 1.0);
        1.0 + self.bonus_vitesse_vol * frac
    }

    /// Coût métabolique par seconde dû aux ailes et au vol (cycle d'énergie fermé).
    #[inline]
    pub fn cout_par_seconde(
        &self,
        vol: f32,
        hauteur_vol: f32,
        carapace: f32,
        facteur_taille: f32,
    ) -> f32 {
        if !self.actif || vol <= 0.0 {
            return 0.0;
        }
        let v = vol.clamp(0.0, 1.0);
        let entretien = self.cout_ailes_sol * v * facteur_taille;
        if hauteur_vol <= 0.1 {
            return entretien;
        }
        let part_vol = (hauteur_vol / self.altitude_croisiere_max.max(1.0)).clamp(0.2, 1.0);
        let poids = 1.0 + self.surcout_carapace_vol * carapace.clamp(0.0, 1.0);
        entretien + self.cout_vol * v * part_vol * facteur_taille * poids
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaut_inactif_et_valide() {
        let cfg = ConfigVol::default();
        assert!(!cfg.actif);
        cfg.valider().unwrap();
        assert!(!cfg.peut_voler(1.0));
        assert_eq!(cfg.facteur_vue(10.0), 1.0);
        assert_eq!(cfg.cout_par_seconde(1.0, 10.0, 0.5, 1.0), 0.0);
    }

    #[test]
    fn vol_actif_portee_altitude_et_penalite_carapace() {
        let cfg = ConfigVol {
            actif: true,
            ..Default::default()
        };
        cfg.valider().unwrap();
        assert!(!cfg.peut_voler(0.20));
        assert!(cfg.peut_voler(0.35));
        assert!(cfg.altitude_croisiere(1.0) > cfg.altitude_croisiere(0.4));
        assert!(cfg.facteur_vue(16.0) > 1.5);

        let cout_leger = cfg.cout_par_seconde(0.9, 12.0, 0.0, 1.0);
        let cout_blinde = cfg.cout_par_seconde(0.9, 12.0, 1.0, 1.0);
        assert!(cout_blinde > cout_leger * 2.0);
    }
}
