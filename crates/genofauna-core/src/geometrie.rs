//! Géométrie 2D : le vecteur `Vec2`, écrit maison (aucune dépendance).
//!
//! Conventions (voir docs/SPEC.md) : distances en unités de monde, angles en
//! radians, 0 = vers +x, sens trigonométrique.

use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

use serde::{Deserialize, Serialize};

/// Vecteur (ou point) du plan.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    /// Le vecteur nul.
    pub const ZERO: Vec2 = Vec2 { x: 0.0, y: 0.0 };

    /// Construit un vecteur à partir de ses deux composantes.
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    /// Vecteur unitaire qui pointe dans la direction `angle` (radians).
    pub fn depuis_angle(angle: f32) -> Self {
        Self::new(angle.cos(), angle.sin())
    }

    /// Produit scalaire.
    pub fn produit_scalaire(self, autre: Vec2) -> f32 {
        self.x * autre.x + self.y * autre.y
    }

    /// Norme au carré (évite une racine carrée quand on compare des distances).
    pub fn norme_carre(self) -> f32 {
        self.produit_scalaire(self)
    }

    /// Norme (longueur) du vecteur.
    pub fn norme(self) -> f32 {
        self.norme_carre().sqrt()
    }

    /// Vecteur de même direction et de norme 1 ; renvoie le vecteur nul si
    /// le vecteur est nul (ou trop petit pour avoir une direction fiable).
    pub fn normaliser(self) -> Vec2 {
        let norme = self.norme();
        if norme > f32::EPSILON {
            self * (1.0 / norme)
        } else {
            Vec2::ZERO
        }
    }

    /// Fait tourner le vecteur de `angle` radians (sens trigonométrique).
    pub fn tourner(self, angle: f32) -> Vec2 {
        let (sin, cos) = angle.sin_cos();
        Vec2::new(self.x * cos - self.y * sin, self.x * sin + self.y * cos)
    }
}

impl Add for Vec2 {
    type Output = Vec2;
    fn add(self, autre: Vec2) -> Vec2 {
        Vec2::new(self.x + autre.x, self.y + autre.y)
    }
}

impl Sub for Vec2 {
    type Output = Vec2;
    fn sub(self, autre: Vec2) -> Vec2 {
        Vec2::new(self.x - autre.x, self.y - autre.y)
    }
}

impl Neg for Vec2 {
    type Output = Vec2;
    fn neg(self) -> Vec2 {
        Vec2::new(-self.x, -self.y)
    }
}

impl Mul<f32> for Vec2 {
    type Output = Vec2;
    fn mul(self, scalaire: f32) -> Vec2 {
        Vec2::new(self.x * scalaire, self.y * scalaire)
    }
}

impl AddAssign for Vec2 {
    fn add_assign(&mut self, autre: Vec2) {
        *self = *self + autre;
    }
}

impl SubAssign for Vec2 {
    fn sub_assign(&mut self, autre: Vec2) {
        *self = *self - autre;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    fn proche(a: Vec2, b: Vec2) -> bool {
        (a - b).norme() < 1e-5
    }

    #[test]
    fn operations_de_base() {
        let a = Vec2::new(1.0, 2.0);
        let b = Vec2::new(3.0, -1.0);
        assert_eq!(a + b, Vec2::new(4.0, 1.0));
        assert_eq!(a - b, Vec2::new(-2.0, 3.0));
        assert_eq!(-a, Vec2::new(-1.0, -2.0));
        assert_eq!(a * 2.0, Vec2::new(2.0, 4.0));
        assert_eq!(a.produit_scalaire(b), 1.0);
        assert_eq!(Vec2::new(3.0, 4.0).norme_carre(), 25.0);
        assert_eq!(Vec2::new(3.0, 4.0).norme(), 5.0);

        let mut c = a;
        c += b;
        assert_eq!(c, Vec2::new(4.0, 1.0));
        c -= b;
        assert_eq!(c, a);
    }

    #[test]
    fn normaliser_donne_une_norme_de_un() {
        let n = Vec2::new(3.0, 4.0).normaliser();
        assert!((n.norme() - 1.0).abs() < 1e-6);
        assert!(proche(n, Vec2::new(0.6, 0.8)));
    }

    #[test]
    fn normaliser_un_vecteur_nul_donne_zero() {
        assert_eq!(Vec2::ZERO.normaliser(), Vec2::ZERO);
    }

    #[test]
    fn rotation_et_angle() {
        assert!(proche(
            Vec2::new(1.0, 0.0).tourner(FRAC_PI_2),
            Vec2::new(0.0, 1.0)
        ));
        assert!(proche(Vec2::depuis_angle(0.0), Vec2::new(1.0, 0.0)));
        assert!(proche(Vec2::depuis_angle(FRAC_PI_2), Vec2::new(0.0, 1.0)));
    }
}
