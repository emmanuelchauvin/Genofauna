//! Énergie comptée en nombres entiers.
//!
//! Le cycle fermé de l'énergie exige une conservation **exacte** : des `f32`
//! additionnés pendant des millions de pas finiraient par dériver. Toute
//! l'énergie stockée dans le monde est donc comptée en **millièmes**
//! d'unité, dans un entier `i64` : un transfert est une addition ou une
//! soustraction entière, sans aucune erreur d'arrondi.
//!
//! La configuration reste écrite en nombres décimaux ; la conversion se fait
//! une seule fois, au chargement (`Energie::depuis_unites`).

use std::fmt;
use std::iter::Sum;
use std::ops::{Add, AddAssign, Sub, SubAssign};

/// Nombre de millièmes dans une unité d'énergie.
pub const MILLIEMES_PAR_UNITE: i64 = 1000;

/// Une quantité d'énergie, en millièmes d'unité (1 unité = 1 000).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Energie(pub i64);

impl Energie {
    /// Aucune énergie.
    pub const ZERO: Energie = Energie(0);

    /// Convertit une valeur décimale (en unités) en millièmes, arrondie au
    /// millième le plus proche. Le calcul passe par `f64` pour ne pas
    /// perdre de précision sur les grandes valeurs.
    pub fn depuis_unites(unites: f32) -> Self {
        Energie((f64::from(unites) * MILLIEMES_PAR_UNITE as f64).round() as i64)
    }

    /// Valeur en unités décimales (pour l'affichage et les statistiques).
    pub fn en_unites(self) -> f64 {
        self.0 as f64 / MILLIEMES_PAR_UNITE as f64
    }

    /// Valeur brute, en millièmes.
    pub fn milliemes(self) -> i64 {
        self.0
    }

    /// Le plus petit des deux.
    pub fn min(self, autre: Energie) -> Energie {
        Energie(self.0.min(autre.0))
    }

    /// Le plus grand des deux.
    pub fn max(self, autre: Energie) -> Energie {
        Energie(self.0.max(autre.0))
    }

    /// La part `fraction` (de 0 à 1) de cette énergie, arrondie au
    /// millième le plus proche et comprise entre 0 et elle-même. Le reste,
    /// `self − part`, est exact : rien ne se crée ni ne se perd en
    /// partageant.
    pub fn part(self, fraction: f32) -> Energie {
        let part = (self.0 as f64 * f64::from(fraction)).round() as i64;
        Energie(part.clamp(0, self.0.max(0)))
    }
}

impl Add for Energie {
    type Output = Energie;
    fn add(self, autre: Energie) -> Energie {
        Energie(self.0 + autre.0)
    }
}

impl Sub for Energie {
    type Output = Energie;
    fn sub(self, autre: Energie) -> Energie {
        Energie(self.0 - autre.0)
    }
}

impl AddAssign for Energie {
    fn add_assign(&mut self, autre: Energie) {
        self.0 += autre.0;
    }
}

impl SubAssign for Energie {
    fn sub_assign(&mut self, autre: Energie) {
        self.0 -= autre.0;
    }
}

impl Sum for Energie {
    fn sum<I: Iterator<Item = Energie>>(iter: I) -> Energie {
        Energie(iter.map(|e| e.0).sum())
    }
}

impl<'a> Sum<&'a Energie> for Energie {
    fn sum<I: Iterator<Item = &'a Energie>>(iter: I) -> Energie {
        Energie(iter.map(|e| e.0).sum())
    }
}

/// Affiche l'énergie en unités, avec ses trois décimales exactes.
impl fmt::Display for Energie {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let signe = if self.0 < 0 { "-" } else { "" };
        let absolu = self.0.unsigned_abs();
        let unite = MILLIEMES_PAR_UNITE as u64;
        write!(f, "{signe}{}.{:03}", absolu / unite, absolu % unite)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversion_decimal_vers_milliemes() {
        assert_eq!(Energie::depuis_unites(10.0), Energie(10_000));
        assert_eq!(Energie::depuis_unites(0.5), Energie(500));
        assert_eq!(Energie::depuis_unites(0.0), Energie::ZERO);
        assert_eq!(Energie::depuis_unites(10_000.0), Energie(10_000_000));
    }

    #[test]
    fn arrondi_au_millieme_le_plus_proche() {
        // 1/30 d'unité = 33,33… millièmes → 33.
        assert_eq!(Energie::depuis_unites(1.0 / 30.0), Energie(33));
        // 2/3 d'unité = 666,66… millièmes → 667.
        assert_eq!(Energie::depuis_unites(2.0 / 3.0), Energie(667));
        assert_eq!(Energie::depuis_unites(0.0004), Energie(0));
        assert_eq!(Energie::depuis_unites(0.0006), Energie(1));
        assert_eq!(Energie::depuis_unites(-0.0006), Energie(-1));
    }

    #[test]
    fn conversion_milliemes_vers_decimal() {
        assert_eq!(Energie(10_000).en_unites(), 10.0);
        assert_eq!(Energie(1).en_unites(), 0.001);
        assert_eq!(Energie(-2_500).en_unites(), -2.5);
    }

    #[test]
    fn additions_et_soustractions_exactes() {
        let mut e = Energie::ZERO;
        // Un million de transferts de 0,033 : aucun écart, contrairement
        // à des f32.
        for _ in 0..1_000_000 {
            e += Energie(33);
        }
        assert_eq!(e, Energie(33_000_000));
        for _ in 0..1_000_000 {
            e -= Energie(33);
        }
        assert_eq!(e, Energie::ZERO);
        assert_eq!(Energie(5) + Energie(7) - Energie(2), Energie(10));
        assert_eq!(Energie(5).min(Energie(3)), Energie(3));
    }

    #[test]
    fn somme_et_affichage() {
        let total: Energie = [Energie(1), Energie(2), Energie(3)].iter().sum();
        assert_eq!(total, Energie(6));
        assert_eq!(Energie(12_345).to_string(), "12.345");
        assert_eq!(Energie(-5).to_string(), "-0.005");
        assert_eq!(Energie(10_000).to_string(), "10.000");
    }
}
