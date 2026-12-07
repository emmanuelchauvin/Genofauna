//! Générateur aléatoire déterministe.
//!
//! **Tout** tirage aléatoire de la simulation passe par ce module, jamais par
//! un générateur du système : c'est ce qui garantit qu'une même graine donne
//! exactement la même simulation.

use std::f32::consts::TAU;

use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// Type du générateur utilisé partout dans la simulation.
pub type Generateur = ChaCha8Rng;

/// Crée le générateur principal à partir d'une graine.
pub fn creer(graine: u64) -> Generateur {
    Generateur::seed_from_u64(graine)
}

/// Crée un sous-générateur indépendant, identifié par `identifiant`.
///
/// Utile plus tard pour donner à chaque créature son propre générateur :
/// les tirages d'une créature ne dépendent alors pas de l'ordre dans lequel
/// les autres créatures ont tiré leurs nombres. Chaque identifiant
/// sélectionne un flux ChaCha distinct pour la même graine.
pub fn deriver(graine: u64, identifiant: u64) -> Generateur {
    let mut generateur = creer(graine);
    generateur.set_stream(identifiant);
    generateur
}

/// Tire un nombre selon une loi normale (gaussienne) de moyenne 0 et
/// d'écart-type `ecart_type`, par la méthode de Box-Muller : deux tirages
/// uniformes `u1`, `u2` donnent `√(−2 ln u1) × cos(2π u2)`. Le second nombre
/// que donnerait la méthode (avec `sin`) n'est pas gardé : chaque appel fait
/// exactement deux tirages.
pub fn gaussienne(generateur: &mut Generateur, ecart_type: f32) -> f32 {
    // u1 dans ]0, 1] : son logarithme reste fini.
    let u1 = 1.0 - generateur.random::<f32>();
    let u2 = generateur.random::<f32>();
    ecart_type * (-2.0 * u1.ln()).sqrt() * (TAU * u2).cos()
}

/// Tire un nombre uniformément dans `[min, max]` (sans paniquer si
/// `min == max`).
pub fn uniforme(generateur: &mut Generateur, min: f32, max: f32) -> f32 {
    min + generateur.random::<f32>() * (max - min)
}

/// Vrai avec la probabilité `p` (un tirage).
pub fn tirer(generateur: &mut Generateur, p: f32) -> bool {
    generateur.random::<f32>() < p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn suite(generateur: &mut Generateur, n: usize) -> Vec<u64> {
        (0..n).map(|_| generateur.random()).collect()
    }

    #[test]
    fn meme_graine_meme_suite() {
        let a = suite(&mut creer(7), 1000);
        let b = suite(&mut creer(7), 1000);
        assert_eq!(a, b);
    }

    #[test]
    fn graines_differentes_suites_differentes() {
        let a = suite(&mut creer(7), 1000);
        let b = suite(&mut creer(8), 1000);
        assert_ne!(a, b);
    }

    #[test]
    fn deriver_est_deterministe() {
        let a = suite(&mut deriver(7, 3), 1000);
        let b = suite(&mut deriver(7, 3), 1000);
        assert_eq!(a, b);
    }

    #[test]
    fn la_gaussienne_a_la_bonne_moyenne_et_le_bon_ecart_type() {
        let mut g = creer(3);
        let n = 100_000;
        let tirages: Vec<f64> = (0..n).map(|_| f64::from(gaussienne(&mut g, 0.3))).collect();
        let moyenne = tirages.iter().sum::<f64>() / n as f64;
        let variance = tirages.iter().map(|x| (x - moyenne).powi(2)).sum::<f64>() / n as f64;
        assert!(moyenne.abs() < 0.005, "moyenne {moyenne}");
        assert!(
            (variance.sqrt() - 0.3).abs() < 0.005,
            "écart-type {}",
            variance.sqrt()
        );
        // Environ 68 % des tirages à moins d'un écart-type.
        let proches = tirages.iter().filter(|x| x.abs() < 0.3).count() as f64 / n as f64;
        assert!((proches - 0.6827).abs() < 0.01, "{proches}");
    }

    #[test]
    fn uniforme_et_tirer_restent_dans_leurs_bornes() {
        let mut g = creer(4);
        for _ in 0..10_000 {
            let x = uniforme(&mut g, -2.0, 2.0);
            assert!((-2.0..=2.0).contains(&x));
        }
        assert_eq!(uniforme(&mut g, 1.5, 1.5), 1.5);
        assert!(!(0..1000).any(|_| tirer(&mut g, 0.0)));
        assert!((0..1000).all(|_| tirer(&mut g, 1.0)));
    }

    #[test]
    fn identifiants_differents_suites_differentes() {
        let principal = suite(&mut creer(7), 1000);
        let a = suite(&mut deriver(7, 1), 1000);
        let b = suite(&mut deriver(7, 2), 1000);
        assert_ne!(a, b);
        assert_ne!(a, principal);
        assert_ne!(b, principal);
    }
}
