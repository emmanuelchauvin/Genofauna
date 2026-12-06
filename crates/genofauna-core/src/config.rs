//! Paramètres du monde.
//!
//! La lecture du fichier TOML se fait dans l'atelier (`genofauna-lab`) ;
//! ici, on ne décrit que la structure et ses valeurs par défaut.

use serde::Deserialize;

/// Tous les paramètres qui décrivent un monde.
///
/// Les valeurs par défaut (`ConfigMonde::default()`) sont identiques à celles
/// du fichier `config/monde-defaut.toml` ; un test de l'atelier le vérifie.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfigMonde {
    /// Graine du générateur aléatoire : même graine, même simulation.
    pub graine: u64,
    /// Largeur du monde, en unités de distance.
    pub largeur: f32,
    /// Hauteur du monde, en unités de distance.
    pub hauteur: f32,
    /// Durée simulée d'un pas, en secondes (1/30 par défaut).
    #[serde(default = "pas_de_temps_par_defaut")]
    pub pas_de_temps: f32,
    /// Quantité maximale d'énergie présente dans le monde.
    pub energie_totale_max: f32,
    /// Nombre de granules de nourriture qui apparaissent par seconde simulée.
    pub debit_nourriture: f32,
}

fn pas_de_temps_par_defaut() -> f32 {
    1.0 / 30.0
}

impl Default for ConfigMonde {
    fn default() -> Self {
        Self {
            graine: 42,
            largeur: 200.0,
            hauteur: 200.0,
            pas_de_temps: 0.0333333,
            energie_totale_max: 10000.0,
            debit_nourriture: 5.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_pas_de_temps_par_defaut_vaut_un_trentieme() {
        assert!((pas_de_temps_par_defaut() - 1.0 / 30.0).abs() < f32::EPSILON);
        assert!((ConfigMonde::default().pas_de_temps - 1.0 / 30.0).abs() < 1e-6);
    }
}
