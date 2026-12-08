//! Perception : ce que voient les yeux d'une créature.
//!
//! Chaque œil renvoie une intensité dans `[0, 1]` pour chaque **canal de
//! perception**. Sans prédation, un seul canal existe, la nourriture ;
//! avec la prédation (étape 5b), les trois canaux de `CANAUX` : nourriture,
//! petite créature, danger. Le nombre de canaux est donc une grandeur du
//! monde (`ConfigPredation::nombre_canaux`).
//!
//! Les entrées du cerveau sont rangées œil par œil, puis canal par canal :
//! avec `n` canaux, l'entrée de l'œil `o` pour le canal `c` porte le numéro
//! `o × n + c`. Avec un seul canal, c'est la numérotation de l'étape 3.

use std::f32::consts::{PI, TAU};

use crate::geometrie::Vec2;

/// Un canal de perception : une sorte de chose qu'un œil sait voir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Canal {
    /// Les granules.
    Nourriture,
    /// Les créatures que je pourrais mordre si j'avais une mâchoire :
    /// `rayon ≤ mon rayon × rapport_taille_max`.
    PetiteCreature,
    /// Les créatures munies d'une mâchoire qui pourraient me mordre :
    /// `mon rayon ≤ leur rayon × rapport_taille_max`.
    Danger,
}

/// Tous les canaux de perception, dans l'ordre des entrées du cerveau. Un
/// monde sans prédation n'utilise que le premier.
pub const CANAUX: [Canal; 3] = [Canal::Nourriture, Canal::PetiteCreature, Canal::Danger];

/// Numéro de l'entrée du cerveau pour l'œil `oeil` et le canal `canal`,
/// dans un monde à `nombre_canaux` canaux.
pub fn numero_entree(oeil: usize, canal: usize, nombre_canaux: usize) -> usize {
    oeil * nombre_canaux + canal
}

/// Géométrie d'un œil dans le monde.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Oeil {
    /// Position de l'œil dans le repère du monde.
    pub position: Vec2,
    /// Direction de son axe, dans le repère du monde (radians).
    pub direction: f32,
    /// Distance de vision.
    pub portee: f32,
    /// Demi-ouverture du cône de vision (radians).
    pub demi_angle: f32,
}

impl Oeil {
    /// Visibilité d'un objet situé en `cible` :
    /// `proximite × alignement`, où
    /// - `proximite = 1 − distance / portee` (0 au-delà de la portée) ;
    /// - `alignement = 1 − |angle relatif à l'axe| / demi_angle` (0 hors du cône).
    ///
    /// Un objet exactement sur l'œil est considéré droit devant.
    pub fn visibilite(&self, cible: Vec2) -> f32 {
        let ecart = cible - self.position;
        let distance = ecart.norme();
        let proximite = 1.0 - distance / self.portee;
        if proximite <= 0.0 {
            return 0.0;
        }
        let angle = if distance > 0.0 {
            angle_relatif(ecart.y.atan2(ecart.x) - self.direction)
        } else {
            0.0
        };
        let alignement = 1.0 - angle.abs() / self.demi_angle;
        if alignement <= 0.0 {
            return 0.0;
        }
        (proximite * alignement).clamp(0.0, 1.0)
    }

    /// Intensité perçue : la **plus grande** visibilité parmi les cibles (la
    /// plus visible l'emporte ; pas de saturation par accumulation).
    pub fn intensite(&self, cibles: impl Iterator<Item = Vec2>) -> f32 {
        cibles.map(|c| self.visibilite(c)).fold(0.0, f32::max)
    }
}

/// Ramène un angle dans `[−π, π]`.
pub fn angle_relatif(angle: f32) -> f32 {
    let a = (angle + PI).rem_euclid(TAU) - PI;
    // rem_euclid peut renvoyer exactement TAU par arrondi.
    if a > PI { a - TAU } else { a }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn oeil(direction: f32) -> Oeil {
        Oeil {
            position: Vec2::ZERO,
            direction,
            portee: 15.0,
            demi_angle: 0.8,
        }
    }

    #[test]
    fn angle_relatif_dans_moins_pi_pi() {
        assert!((angle_relatif(0.5) - 0.5).abs() < 1e-6);
        assert!((angle_relatif(TAU + 0.5) - 0.5).abs() < 1e-5);
        assert!((angle_relatif(-TAU - 0.5) + 0.5).abs() < 1e-5);
        assert!((angle_relatif(3.0 * PI / 2.0) + PI / 2.0).abs() < 1e-5);
    }

    #[test]
    fn une_granule_devant_a_gauche_est_mieux_vue_par_l_oeil_gauche() {
        // Créature tournée vers +x ; granule devant, un peu à gauche.
        let gauche = oeil(0.5);
        let droit = oeil(-0.5);
        let granule = Vec2::new(8.0, 4.0);
        let g = gauche.intensite([granule].into_iter());
        let d = droit.intensite([granule].into_iter());
        assert!(g > d, "gauche {g} > droit {d}");
        assert!(g > 0.0 && g <= 1.0);
    }

    #[test]
    fn derriere_ou_hors_de_portee_donne_zero() {
        let o = oeil(0.0);
        assert_eq!(
            o.intensite([Vec2::new(-5.0, 0.0)].into_iter()),
            0.0,
            "derrière"
        );
        assert_eq!(
            o.intensite([Vec2::new(16.0, 0.0)].into_iter()),
            0.0,
            "trop loin"
        );
        assert_eq!(
            // Angle atan(5/3) ≈ 1,03 rad, au-delà du demi-angle de 0,8.
            o.intensite([Vec2::new(3.0, 5.0)].into_iter()),
            0.0,
            "hors du cône"
        );
        assert_eq!(o.intensite(std::iter::empty()), 0.0, "rien à voir");
    }

    #[test]
    fn l_intensite_reste_dans_zero_un_et_la_plus_visible_l_emporte() {
        let o = oeil(0.0);
        let proche = Vec2::new(1.0, 0.0);
        let loin = Vec2::new(10.0, 0.0);
        let seule = o.intensite([proche].into_iter());
        let deux = o.intensite([proche, loin].into_iter());
        assert_eq!(seule, deux, "maximum, pas de somme");
        assert!((seule - (1.0 - 1.0 / 15.0)).abs() < 1e-6);
        assert_eq!(o.intensite([Vec2::ZERO].into_iter()), 1.0);
        for i in 0..100 {
            let angle = i as f32 * 0.1;
            let v = o.visibilite(Vec2::depuis_angle(angle) * (i as f32 * 0.2));
            assert!((0.0..=1.0).contains(&v));
        }
    }

    #[test]
    fn numerotation_des_entrees() {
        // Un canal : numérotation de l'étape 3.
        assert_eq!(numero_entree(0, 0, 1), 0);
        assert_eq!(numero_entree(1, 0, 1), 1);
        // Trois canaux : œil par œil, puis canal par canal.
        assert_eq!(numero_entree(0, 2, 3), 2);
        assert_eq!(numero_entree(1, 0, 3), 3);
        assert_eq!(numero_entree(1, 2, 3), 5);
    }
}
