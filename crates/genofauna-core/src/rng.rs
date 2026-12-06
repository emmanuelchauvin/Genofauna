//! Générateur aléatoire déterministe.
//!
//! **Tout** tirage aléatoire de la simulation passe par ce module, jamais par
//! un générateur du système : c'est ce qui garantit qu'une même graine donne
//! exactement la même simulation.

use rand::SeedableRng;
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

#[cfg(test)]
mod tests {
    use super::*;
    use rand::RngExt;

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
    fn identifiants_differents_suites_differentes() {
        let principal = suite(&mut creer(7), 1000);
        let a = suite(&mut deriver(7, 1), 1000);
        let b = suite(&mut deriver(7, 2), 1000);
        assert_ne!(a, b);
        assert_ne!(a, principal);
        assert_ne!(b, principal);
    }
}
