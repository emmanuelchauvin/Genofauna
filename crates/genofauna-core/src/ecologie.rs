//! Écologie avancée 10c : venin, traces olfactives et micro-faune légère.
//!
//! Module pur et déterministe :
//! - `ConfigEcologie` est **inactif par défaut** (`actif = false`), afin que
//!   les empreintes historiques des étapes 1 à 10b restent strictement
//!   inchangées ;
//! - **Venin** (`Genome::venin ∈ [0 ; 1]`) : arme offensive (empoisonnement
//!   progressif qui draine l'énergie et ralentit la proie) et défense
//!   chimique (contre-coup sur le prédateur qui mord une proie venimeuse),
//!   en échange d'un coût métabolique continu ;
//! - **Traces olfactives (`GrilleOdeurs`)** : grille basse résolution `32 × 32`
//!   à 2 canaux (`0` = odeur de proie/charogne, `1` = odeur de danger/prédateur)
//!   avec évaporation et diffusion légères, détectable de nuit et derrière les
//!   obstacles ;
//! - **Micro-faune légère (`Essaim`)** : nuages mobiles d'insectes (terre/air)
//!   et de plancton (eau) offrant une ressource énergétique d'appoint prélevée
//!   sur le réservoir (conservation exacte au millième près).

use rand::RngExt;
use serde::{Deserialize, Serialize};

use crate::geometrie::Vec2;
use crate::rng::Generateur;

/// Résolution de la grille olfactive (`32 × 32` cellules = 1024 entrées).
pub const RES_ODEURS: usize = 32;

/// Paramètres de l'écologie avancée 10c (section `[ecologie]`).
///
/// Inactif par défaut (`actif = false`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigEcologie {
    /// Active le venin, les traces olfactives et la micro-faune légère.
    pub actif: bool,

    // --- 1. Venin ---
    /// Coût métabolique continu par seconde pour `venin = 1`.
    pub cout_venin: f32,
    /// Dose d'empoisonnement injectée par une morsure pour `venin = 1`.
    pub dose_venin_morsure: f32,
    /// Fraction de dose renvoyée au mordeur par une proie venimeuse (défense chimique).
    pub facteur_defense_venin: f32,
    /// Drain d'énergie par seconde à empoisonnement maximal (`1.0`).
    pub degats_poison_par_s: f32,
    /// Pénalité maximale de force motrice quand empoisonné (`1.0`).
    pub penalite_force_poison: f32,
    /// Temps caractéristique de dissipation du poison (secondes).
    pub duree_poison: f32,
    /// Probabilité de muter `venin` à la naissance.
    pub proba_perturber_venin: f32,
    /// Écart-type gaussien de mutation de `venin`.
    pub ecart_type_venin: f32,

    // --- 2. Traces olfactives ---
    /// Active la grille olfactive (pistes de proies/charognes et de prédateurs).
    pub olfaction_active: bool,
    /// Temps caractéristique d'évaporation d'une trace odorante (secondes).
    pub duree_odeur: f32,
    /// Intensité maximale perçue par l'odorat (`[0 ; 1]`, ajoutée à la perception).
    pub poids_olfaction: f32,

    // --- 3. Micro-faune (insectes & plancton) ---
    /// Nombre d'essaims mobiles dans le monde (`0` = désactivé).
    pub nombre_essaims: u32,
    /// Rayon d'un essaim (u).
    pub rayon_essaim: f32,
    /// Énergie récoltée par seconde au contact d'un essaim (prélevée sur le réservoir).
    pub energie_essaim_par_s: f32,
    /// Active la niche omnivore opportuniste : les essaims d'insectes sont
    /// réservés aux créatures à mâchoire selon une cloche centrée sur
    /// `regime = 0,5` (`4 · r · (1 − r)`), et les fruits riches + carcasses
    /// bénéficient d'un bonus d'assimilation omnivore. Faux par défaut.
    pub niche_omnivore: bool,
}

impl Default for ConfigEcologie {
    fn default() -> Self {
        Self {
            actif: false,
            cout_venin: 0.28,
            dose_venin_morsure: 0.55,
            facteur_defense_venin: 0.65,
            degats_poison_par_s: 3.5,
            penalite_force_poison: 0.45,
            duree_poison: 8.0,
            proba_perturber_venin: 0.12,
            ecart_type_venin: 0.10,
            olfaction_active: true,
            duree_odeur: 18.0,
            poids_olfaction: 0.45,
            nombre_essaims: 14,
            rayon_essaim: 7.0,
            energie_essaim_par_s: 2.2,
            niche_omnivore: false,
        }
    }
}

impl ConfigEcologie {
    /// Vérifie la cohérence des paramètres `[ecologie]`.
    pub fn valider(&self) -> Result<(), String> {
        for (nom, val) in [
            ("ecologie.cout_venin", self.cout_venin),
            ("ecologie.dose_venin_morsure", self.dose_venin_morsure),
            ("ecologie.facteur_defense_venin", self.facteur_defense_venin),
            ("ecologie.degats_poison_par_s", self.degats_poison_par_s),
            ("ecologie.ecart_type_venin", self.ecart_type_venin),
            ("ecologie.energie_essaim_par_s", self.energie_essaim_par_s),
        ] {
            if !val.is_finite() || val < 0.0 {
                return Err(format!("{nom} doit être ≥ 0 (valeur actuelle : {val})"));
            }
        }
        if !self.penalite_force_poison.is_finite()
            || !(0.0..=0.9).contains(&self.penalite_force_poison)
        {
            return Err("ecologie.penalite_force_poison doit être dans [0 ; 0,9]".to_string());
        }
        if !self.duree_poison.is_finite() || self.duree_poison <= 0.0 {
            return Err("ecologie.duree_poison doit être strictement positif".to_string());
        }
        if !self.proba_perturber_venin.is_finite()
            || !(0.0..=1.0).contains(&self.proba_perturber_venin)
        {
            return Err("ecologie.proba_perturber_venin doit être dans [0 ; 1]".to_string());
        }
        if !self.duree_odeur.is_finite() || self.duree_odeur <= 0.0 {
            return Err("ecologie.duree_odeur doit être strictement positif".to_string());
        }
        if !self.poids_olfaction.is_finite() || !(0.0..=1.0).contains(&self.poids_olfaction) {
            return Err("ecologie.poids_olfaction doit être dans [0 ; 1]".to_string());
        }
        if !self.rayon_essaim.is_finite() || self.rayon_essaim <= 0.0 {
            return Err("ecologie.rayon_essaim doit être strictement positif".to_string());
        }
        Ok(())
    }

    /// Multiplicateur de force motrice pour un niveau d'empoisonnement dans `[0 ; 1]`.
    #[inline]
    pub fn facteur_force_poison(&self, empoisonnement: f32) -> f32 {
        if !self.actif || empoisonnement <= 0.0 {
            return 1.0;
        }
        (1.0 - self.penalite_force_poison * empoisonnement.clamp(0.0, 1.0)).clamp(0.1, 1.0)
    }

    /// Affinité omnivore en cloche centrée sur `regime = 0,5` : `4 · r · (1 − r)`
    /// (`1,0` à `r = 0,5`, `0,75` aux bornes `0,25` et `0,75`, `0,0` à `0` et `1`).
    #[inline]
    pub fn facteur_niche_omnivore(regime: f32) -> f32 {
        let r = regime.clamp(0.0, 1.0);
        (4.0 * r * (1.0 - r)).clamp(0.0, 1.0)
    }
}

/// Grille olfactive basse résolution (`32 × 32`) à 2 canaux :
/// - canal `0` : piste de proie / charogne ;
/// - canal `1` : piste de danger / prédateur.
#[derive(Debug, Clone)]
pub struct GrilleOdeurs {
    largeur: f32,
    hauteur: f32,
    proie: Vec<f32>,
    danger: Vec<f32>,
}

impl GrilleOdeurs {
    pub fn nouvelle(largeur: f32, hauteur: f32) -> Self {
        let n = RES_ODEURS * RES_ODEURS;
        Self {
            largeur: largeur.max(1.0),
            hauteur: hauteur.max(1.0),
            proie: vec![0.0; n],
            danger: vec![0.0; n],
        }
    }

    #[inline]
    fn indice(&self, pos: Vec2) -> usize {
        let ix = ((pos.x / self.largeur) * RES_ODEURS as f32)
            .floor()
            .clamp(0.0, (RES_ODEURS - 1) as f32) as usize;
        let iy = ((pos.y / self.hauteur) * RES_ODEURS as f32)
            .floor()
            .clamp(0.0, (RES_ODEURS - 1) as f32) as usize;
        iy * RES_ODEURS + ix
    }

    /// Dépose une trace odorante de proie/charogne à `pos`.
    #[inline]
    pub fn deposer_proie(&mut self, pos: Vec2, quantite: f32) {
        let idx = self.indice(pos);
        self.proie[idx] = (self.proie[idx] + quantite).min(1.0);
    }

    /// Dépose une trace odorante de prédateur/danger à `pos`.
    #[inline]
    pub fn deposer_danger(&mut self, pos: Vec2, quantite: f32) {
        let idx = self.indice(pos);
        self.danger[idx] = (self.danger[idx] + quantite).min(1.0);
    }

    /// Lit l'odeur de proie/charogne à `pos` dans `[0 ; 1]`.
    #[inline]
    pub fn sentir_proie(&self, pos: Vec2) -> f32 {
        self.proie[self.indice(pos)]
    }

    /// Lit l'odeur de danger/prédateur à `pos` dans `[0 ; 1]`.
    #[inline]
    pub fn sentir_danger(&self, pos: Vec2) -> f32 {
        self.danger[self.indice(pos)]
    }

    /// Échantillonnage bilinéaire continu sur les centres de cellules : fournit
    /// un gradient spatial doux pour la chimiotaxie stéréo gauche/droite.
    #[inline]
    fn echantillonner_bilineaire(&self, champ: &[f32], pos: Vec2) -> f32 {
        let max_f = (RES_ODEURS - 1) as f32;
        let gx = ((pos.x / self.largeur) * RES_ODEURS as f32 - 0.5).clamp(0.0, max_f);
        let gy = ((pos.y / self.hauteur) * RES_ODEURS as f32 - 0.5).clamp(0.0, max_f);
        let x0 = gx.floor() as usize;
        let y0 = gy.floor() as usize;
        let x1 = (x0 + 1).min(RES_ODEURS - 1);
        let y1 = (y0 + 1).min(RES_ODEURS - 1);
        let tx = gx - x0 as f32;
        let ty = gy - y0 as f32;
        let c00 = champ[y0 * RES_ODEURS + x0];
        let c10 = champ[y0 * RES_ODEURS + x1];
        let c01 = champ[y1 * RES_ODEURS + x0];
        let c11 = champ[y1 * RES_ODEURS + x1];
        let bas = c00 + (c10 - c00) * tx;
        let haut = c01 + (c11 - c01) * tx;
        bas + (haut - bas) * ty
    }

    /// Lit l'odeur de proie/charogne interpolée à `pos` dans `[0 ; 1]`.
    #[inline]
    pub fn sentir_proie_bilineaire(&self, pos: Vec2) -> f32 {
        self.echantillonner_bilineaire(&self.proie, pos)
    }

    /// Lit l'odeur de danger/prédateur interpolée à `pos` dans `[0 ; 1]`.
    #[inline]
    pub fn sentir_danger_bilineaire(&self, pos: Vec2) -> f32 {
        self.echantillonner_bilineaire(&self.danger, pos)
    }

    /// Évaporation exponentielle déterministe sur toute la grille.
    pub fn evaporer(&mut self, dt: f32, duree_odeur: f32) {
        let facteur = (-dt / duree_odeur.max(0.1)).exp();
        for v in &mut self.proie {
            *v *= facteur;
            if *v < 1e-4 {
                *v = 0.0;
            }
        }
        for v in &mut self.danger {
            *v *= facteur;
            if *v < 1e-4 {
                *v = 0.0;
            }
        }
    }
}

/// Un essaim léger de micro-faune (insectes aériens/terrestres ou plancton aquatique).
#[derive(Debug, Clone, Copy)]
pub struct Essaim {
    pub position: Vec2,
    pub direction: f32,
    pub vitesse: f32,
}

impl Essaim {
    pub fn creer_lot(nombre: u32, largeur: f32, hauteur: f32, rng: &mut Generateur) -> Vec<Self> {
        let mut out = Vec::with_capacity(nombre as usize);
        for _ in 0..nombre {
            out.push(Self {
                position: Vec2::new(
                    rng.random_range(4.0..(largeur - 4.0).max(5.0)),
                    rng.random_range(4.0..(hauteur - 4.0).max(5.0)),
                ),
                direction: rng.random::<f32>() * std::f32::consts::TAU,
                vitesse: rng.random_range(1.2..3.0),
            });
        }
        out
    }

    /// Fait dériver l'essaim doucement dans les limites du monde.
    pub fn avancer(&mut self, dt: f32, largeur: f32, hauteur: f32, pas: u64, rang: usize) {
        // Virage sinusoïdal déterministe (zéro tirage RNG par pas).
        let phase = (pas as f32 * 0.03 + rang as f32 * 1.37).sin();
        self.direction += phase * 0.35 * dt;
        let d = Vec2::depuis_angle(self.direction) * (self.vitesse * dt);
        self.position += d;
        if self.position.x < 4.0 || self.position.x > largeur - 4.0 {
            self.direction = std::f32::consts::PI - self.direction;
            self.position.x = self.position.x.clamp(4.0, (largeur - 4.0).max(4.0));
        }
        if self.position.y < 4.0 || self.position.y > hauteur - 4.0 {
            self.direction = -self.direction;
            self.position.y = self.position.y.clamp(4.0, (hauteur - 4.0).max(4.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaut_inactif_et_valide() {
        let c = ConfigEcologie::default();
        assert!(!c.actif);
        assert_eq!(c.valider(), Ok(()));
        assert_eq!(c.facteur_force_poison(1.0), 1.0);
    }

    #[test]
    fn grille_odeurs_depose_sent_et_evapore() {
        let mut g = GrilleOdeurs::nouvelle(100.0, 100.0);
        let p = Vec2::new(25.0, 50.0);
        assert_eq!(g.sentir_proie(p), 0.0);
        g.deposer_proie(p, 0.8);
        assert!((g.sentir_proie(p) - 0.8).abs() < 1e-6);
        g.evaporer(18.0, 18.0);
        assert!(g.sentir_proie(p) < 0.35 && g.sentir_proie(p) > 0.25);
    }

    #[test]
    fn poison_ralentit_la_force_motrice() {
        let c = ConfigEcologie {
            actif: true,
            ..ConfigEcologie::default()
        };
        assert!((c.facteur_force_poison(1.0) - 0.55).abs() < 1e-6);
    }

    #[test]
    fn olfaction_bilineaire_donne_un_gradient_stereo_directionnel() {
        let mut g = GrilleOdeurs::nouvelle(320.0, 320.0);
        // Piste déposée à gauche (y > 160) devant une créature en (160, 160).
        g.deposer_proie(Vec2::new(175.0, 175.0), 1.0);
        let gauche = g.sentir_proie_bilineaire(Vec2::new(170.0, 170.0));
        let droite = g.sentir_proie_bilineaire(Vec2::new(170.0, 150.0));
        assert!(
            gauche > droite + 0.1,
            "l'échantillonnage bilinéaire doit distinguer gauche ({gauche}) > droite ({droite})"
        );
    }
}
