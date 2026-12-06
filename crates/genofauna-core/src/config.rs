//! Paramètres du monde.
//!
//! La lecture du fichier TOML se fait dans l'atelier (`genofauna-lab`) ;
//! ici, on ne décrit que la structure, ses valeurs par défaut et sa validation.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::entites::RAYON_BILLE;

/// Tous les paramètres qui décrivent un monde.
///
/// Les valeurs par défaut (`ConfigMonde::default()`) sont identiques à celles
/// du fichier `config/monde-defaut.toml` ; un test de l'atelier le vérifie.
/// Un champ absent du fichier prend sa valeur par défaut ; un champ inconnu
/// est refusé (faute de frappe probable).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    /// Créatures (section `[creatures]` du fichier TOML).
    pub creatures: ConfigCreatures,
}

/// Cerveau des créatures créées au démarrage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TypeCerveau {
    /// Câblage croisé excitateur : la créature tourne vers la nourriture.
    Braitenberg,
    /// Commandes aléatoires : témoin, même corps et mêmes coûts.
    Hasard,
    /// Commandes nulles : témoin qui mesure le seul coût du métabolisme.
    Immobile,
}

impl TypeCerveau {
    /// Les trois cerveaux, dans l'ordre d'affichage.
    pub const TOUS: [TypeCerveau; 3] = [
        TypeCerveau::Braitenberg,
        TypeCerveau::Hasard,
        TypeCerveau::Immobile,
    ];

    /// Nom tel qu'il s'écrit dans la configuration.
    pub fn nom(self) -> &'static str {
        match self {
            TypeCerveau::Braitenberg => "braitenberg",
            TypeCerveau::Hasard => "hasard",
            TypeCerveau::Immobile => "immobile",
        }
    }
}

impl fmt::Display for TypeCerveau {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.nom())
    }
}

/// Lecture depuis un texte (`"braitenberg"`, `"hasard"` ou `"immobile"`),
/// utilisée par l'option `--cerveau` de l'atelier.
impl std::str::FromStr for TypeCerveau {
    type Err = String;
    fn from_str(texte: &str) -> Result<Self, Self::Err> {
        TypeCerveau::TOUS
            .into_iter()
            .find(|c| c.nom() == texte)
            .ok_or_else(|| {
                format!("cerveau inconnu « {texte} » (attendu : braitenberg, hasard ou immobile)")
            })
    }
}

/// Paramètres des créatures faites à la main (étape 3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConfigCreatures {
    /// Créatures créées au démarrage.
    pub nombre: u32,
    /// Cerveau de ces créatures.
    pub cerveau: TypeCerveau,
    /// Rayon du corps (u).
    pub rayon: f32,
    /// Masse du corps.
    pub masse: f32,
    /// Énergie de réserve à la naissance.
    pub energie_initiale: f32,
    /// Au-delà de cette énergie de réserve, la créature ne mange plus.
    pub energie_max: f32,
    /// Énergie immobilisée dans le corps : prise dans le réservoir à la
    /// naissance, jamais dépensée, elle devient la carcasse à la mort.
    pub energie_corps: f32,
    /// Métabolisme, par seconde.
    pub cout_base: f32,
    /// Coût d'un déplaceur à pleine poussée, par seconde.
    pub cout_deplaceur: f32,
    /// Coût d'un œil, par seconde.
    pub cout_oeil: f32,
    /// Poussée maximale d'un déplaceur.
    pub force_deplaceur: f32,
    /// Distance de vision (u).
    pub portee_oeil: f32,
    /// Demi-ouverture du cône de vision (radians).
    pub demi_angle_oeil: f32,
    /// Décalage de chaque œil par rapport à l'avant (radians).
    pub angle_oeil: f32,
}

impl Default for ConfigCreatures {
    fn default() -> Self {
        Self {
            nombre: 0,
            cerveau: TypeCerveau::Braitenberg,
            rayon: 1.5,
            masse: 1.0,
            energie_initiale: 50.0,
            energie_max: 150.0,
            energie_corps: 20.0,
            cout_base: 0.5,
            cout_deplaceur: 0.5,
            cout_oeil: 0.05,
            force_deplaceur: 3.0,
            portee_oeil: 15.0,
            demi_angle_oeil: 0.8,
            angle_oeil: 0.5,
        }
    }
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
            creatures: ConfigCreatures::default(),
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

        let c = &self.creatures;
        strictement_positif_dans(&mut problemes, "creatures.rayon", c.rayon);
        strictement_positif_dans(&mut problemes, "creatures.masse", c.masse);
        strictement_positif_dans(
            &mut problemes,
            "creatures.energie_initiale",
            c.energie_initiale,
        );
        strictement_positif_dans(&mut problemes, "creatures.portee_oeil", c.portee_oeil);
        for (nom, valeur) in [
            ("creatures.energie_corps", c.energie_corps),
            ("creatures.cout_base", c.cout_base),
            ("creatures.cout_deplaceur", c.cout_deplaceur),
            ("creatures.cout_oeil", c.cout_oeil),
            ("creatures.force_deplaceur", c.force_deplaceur),
        ] {
            if !valeur.is_finite() || valeur < 0.0 {
                problemes.push(format!(
                    "{nom} doit être un nombre positif ou nul (valeur actuelle : {valeur})"
                ));
            }
        }
        if !c.energie_max.is_finite() || c.energie_max < c.energie_initiale {
            problemes.push(format!(
                "creatures.energie_max doit être au moins égale à creatures.energie_initiale \
                 (valeurs actuelles : {} et {})",
                c.energie_max, c.energie_initiale
            ));
        }
        if !(c.demi_angle_oeil > 0.0 && c.demi_angle_oeil <= std::f32::consts::PI) {
            problemes.push(format!(
                "creatures.demi_angle_oeil doit être compris entre 0 (exclu) et π (valeur actuelle : {})",
                c.demi_angle_oeil
            ));
        }
        if !c.angle_oeil.is_finite() {
            problemes.push(format!(
                "creatures.angle_oeil doit être un nombre fini (valeur actuelle : {})",
                c.angle_oeil
            ));
        }

        if !(0.0..=1.0).contains(&self.restitution_murs) {
            problemes.push(format!(
                "restitution_murs doit être comprise entre 0 et 1 (valeur actuelle : {})",
                self.restitution_murs
            ));
        }

        // Le monde doit pouvoir contenir la plus grande entité.
        let mut plus_grand_rayon = self.rayon_granule.max(RAYON_BILLE);
        if c.nombre > 0 && c.rayon.is_finite() {
            plus_grand_rayon = plus_grand_rayon.max(c.rayon);
        }
        let plus_grand_diametre = 2.0 * plus_grand_rayon;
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

/// Ajoute un problème si `valeur` n'est pas un nombre strictement positif.
fn strictement_positif_dans(problemes: &mut Vec<String>, nom: &str, valeur: f32) {
    if !valeur.is_finite() || valeur <= 0.0 {
        problemes.push(format!(
            "{nom} doit être un nombre strictement positif (valeur actuelle : {valeur})"
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_creatures_invalides_sont_refusees_avec_un_message_clair() {
        let config = ConfigMonde {
            creatures: ConfigCreatures {
                rayon: 0.0,
                energie_max: 10.0, // < energie_initiale (50)
                demi_angle_oeil: 4.0,
                ..ConfigCreatures::default()
            },
            ..ConfigMonde::default()
        };
        let erreur = config.valider().unwrap_err();
        assert_eq!(erreur.problemes.len(), 3, "{erreur}");
        assert!(erreur.to_string().contains("creatures.rayon"));
        assert!(erreur.to_string().contains("creatures.energie_max"));
        assert!(erreur.to_string().contains("creatures.demi_angle_oeil"));
    }

    #[test]
    fn le_cerveau_se_lit_depuis_un_texte() {
        assert_eq!("hasard".parse(), Ok(TypeCerveau::Hasard));
        assert_eq!("immobile".parse(), Ok(TypeCerveau::Immobile));
        let erreur = "genial".parse::<TypeCerveau>().unwrap_err();
        assert!(erreur.contains("cerveau inconnu"));
    }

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
