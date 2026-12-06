//! Le monde simulé.
//!
//! À l'étape 1, le monde est vide : `pas()` ne fait qu'incrémenter un
//! compteur. La nourriture, les créatures et la physique arrivent aux
//! étapes suivantes.

use crate::config::ConfigMonde;

/// L'espace 2D simulé, fermé par des murs.
#[derive(Debug, Clone)]
pub struct Monde {
    config: ConfigMonde,
    nombre_de_pas: u64,
}

impl Monde {
    /// Crée un monde vide à partir de sa configuration.
    pub fn nouveau(config: ConfigMonde) -> Self {
        Self {
            config,
            nombre_de_pas: 0,
        }
    }

    /// Fait avancer la simulation d'un pas (durée : `config.pas_de_temps`).
    pub fn pas(&mut self) {
        self.nombre_de_pas += 1;
    }

    /// Nombre de pas effectués depuis la création du monde.
    pub fn nombre_de_pas(&self) -> u64 {
        self.nombre_de_pas
    }

    /// Configuration avec laquelle le monde a été créé.
    pub fn config(&self) -> &ConfigMonde {
        &self.config
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_monde_neuf_n_a_fait_aucun_pas() {
        let monde = Monde::nouveau(ConfigMonde::default());
        assert_eq!(monde.nombre_de_pas(), 0);
    }

    #[test]
    fn mille_pas_donnent_mille() {
        let mut monde = Monde::nouveau(ConfigMonde::default());
        for _ in 0..1000 {
            monde.pas();
        }
        assert_eq!(monde.nombre_de_pas(), 1000);
    }
}
