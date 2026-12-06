//! Paramètres du monde.
//!
//! La lecture du fichier TOML se fait dans l'atelier (`genofauna-lab`) ;
//! ici, on ne décrit que la structure, ses valeurs par défaut et sa validation.

use std::fmt;

use serde::Deserialize;

use crate::entites::RAYON_BILLE;

/// Tous les paramètres qui décrivent un monde.
///
/// Les valeurs par défaut (`ConfigMonde::default()`) sont identiques à celles
/// du fichier `config/monde-defaut.toml` ; un test de l'atelier le vérifie.
/// Un champ absent du fichier prend sa valeur par défaut ; un champ inconnu
/// est refusé (faute de frappe probable).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigMonde {
    /// Graine du générateur aléatoire : même graine, même simulation.
    pub graine: u64,
    /// Largeur du monde, en unités de monde (u).
    pub largeur: f32,
    /// Hauteur du monde, en unités de monde (u).
    pub hauteur: f32,
    /// Durée simulée d'un pas, en secondes (1/30 par défaut).
    pub pas_de_temps: f32,
    /// Budget d'énergie : quantité maximale d'énergie présente dans le monde.
    pub energie_totale_max: f32,
    /// Nombre de granules qui repoussent par seconde simulée.
    pub debit_nourriture: f32,
    /// Énergie contenue dans une granule.
    pub energie_par_granule: f32,
    /// Nombre de granules posées au démarrage (dans la limite du budget).
    pub granules_initiales: u32,
    /// Rayon d'une granule, en unités de monde.
    pub rayon_granule: f32,
    /// Amortissement de la vitesse, par seconde.
    pub frottement: f32,
    /// Amortissement de la rotation, par seconde.
    pub frottement_angulaire: f32,
    /// Rebond contre les murs : 0 = aucun, 1 = parfait.
    pub restitution_murs: f32,
    /// Taille d'une cellule de la grille spatiale, en unités de monde.
    pub taille_cellule_grille: f32,
    /// Nombre de billes d'essai (entités mobiles de test, sans cerveau).
    pub billes_essai: u32,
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
            energie_par_granule: 10.0,
            granules_initiales: 200,
            rayon_granule: 0.5,
            frottement: 2.0,
            frottement_angulaire: 4.0,
            restitution_murs: 0.3,
            taille_cellule_grille: 4.0,
            billes_essai: 0,
        }
    }
}

/// Configuration refusée : la liste de tous les problèmes trouvés.
#[derive(Debug, Clone, PartialEq)]
pub struct ErreurConfig {
    pub problemes: Vec<String>,
}

impl fmt::Display for ErreurConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, probleme) in self.problemes.iter().enumerate() {
            if i > 0 {
                writeln!(f)?;
            }
            write!(f, "- {probleme}")?;
        }
        Ok(())
    }
}

impl std::error::Error for ErreurConfig {}

impl ConfigMonde {
    /// Vérifie que la configuration est utilisable. Renvoie tous les
    /// problèmes d'un coup, avec des messages en français.
    pub fn valider(&self) -> Result<(), ErreurConfig> {
        let mut problemes = Vec::new();

        // `!is_finite()` refuse aussi NaN et l'infini.
        let mut strictement_positif = |nom: &str, valeur: f32| {
            if !valeur.is_finite() || valeur <= 0.0 {
                problemes.push(format!(
                    "{nom} doit être un nombre strictement positif (valeur actuelle : {valeur})"
                ));
            }
        };
        strictement_positif("largeur", self.largeur);
        strictement_positif("hauteur", self.hauteur);
        strictement_positif("pas_de_temps", self.pas_de_temps);
        strictement_positif("energie_par_granule", self.energie_par_granule);
        strictement_positif("rayon_granule", self.rayon_granule);
        strictement_positif("taille_cellule_grille", self.taille_cellule_grille);

        let mut positif_ou_nul = |nom: &str, valeur: f32| {
            if !valeur.is_finite() || valeur < 0.0 {
                problemes.push(format!(
                    "{nom} doit être un nombre positif ou nul (valeur actuelle : {valeur})"
                ));
            }
        };
        positif_ou_nul("energie_totale_max", self.energie_totale_max);
        positif_ou_nul("debit_nourriture", self.debit_nourriture);
        positif_ou_nul("frottement", self.frottement);
        positif_ou_nul("frottement_angulaire", self.frottement_angulaire);

        if !(0.0..=1.0).contains(&self.restitution_murs) {
            problemes.push(format!(
                "restitution_murs doit être comprise entre 0 et 1 (valeur actuelle : {})",
                self.restitution_murs
            ));
        }

        // Le monde doit pouvoir contenir la plus grande entité.
        let plus_grand_diametre = 2.0 * self.rayon_granule.max(RAYON_BILLE);
        if self.largeur > 0.0
            && self.hauteur > 0.0
            && (self.largeur <= plus_grand_diametre || self.hauteur <= plus_grand_diametre)
        {
            problemes.push(format!(
                "le monde ({} × {}) est trop petit : largeur et hauteur doivent dépasser {plus_grand_diametre} \
                 (diamètre de la plus grande entité)",
                self.largeur, self.hauteur
            ));
        }

        if problemes.is_empty() {
            Ok(())
        } else {
            Err(ErreurConfig { problemes })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_pas_de_temps_par_defaut_vaut_un_trentieme() {
        assert!((ConfigMonde::default().pas_de_temps - 1.0 / 30.0).abs() < 1e-6);
    }

    #[test]
    fn la_configuration_par_defaut_est_valide() {
        assert_eq!(ConfigMonde::default().valider(), Ok(()));
    }

    #[test]
    fn une_largeur_negative_est_refusee_avec_un_message_clair() {
        let config = ConfigMonde {
            largeur: -10.0,
            ..ConfigMonde::default()
        };
        let erreur = config.valider().unwrap_err();
        assert_eq!(erreur.problemes.len(), 1);
        assert!(erreur.problemes[0].contains("largeur"));
        assert!(erreur.problemes[0].contains("strictement positif"));
    }

    #[test]
    fn tous_les_problemes_sont_signales_d_un_coup() {
        let config = ConfigMonde {
            pas_de_temps: 0.0,
            energie_par_granule: f32::NAN,
            restitution_murs: 1.5,
            ..ConfigMonde::default()
        };
        let erreur = config.valider().unwrap_err();
        assert_eq!(erreur.problemes.len(), 3, "{erreur}");
    }

    #[test]
    fn un_monde_trop_petit_est_refuse() {
        let config = ConfigMonde {
            largeur: 1.5,
            ..ConfigMonde::default()
        };
        assert!(config.valider().unwrap_err().problemes[0].contains("trop petit"));
    }
}
