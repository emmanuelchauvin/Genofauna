//! Organes et plan du corps d'une créature.
//!
//! Le corps est décrit par des **données** : une liste d'organes, chacun avec
//! son type, sa position et son orientation dans le repère de la créature
//! (avant = +x local, gauche = +y local). La physique, la perception et le
//! cerveau lisent cette liste ; rien n'est codé en dur pour un corps
//! particulier. À l'étape 5, c'est le génome qui fournira cette liste.

use crate::geometrie::Vec2;

/// Type d'un organe. Le glossaire en prévoit cinq ; trois existent à
/// l'étape 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeOrgane {
    /// Capteur de vision : renvoie une intensité par canal de perception.
    Oeil,
    /// Propulsion : pousse le corps dans sa direction, selon sa commande.
    Deplaceur,
    /// Collecteur : mange les granules qui passent à sa portée.
    Bouche,
}

/// Un organe, placé dans le repère de la créature.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Organe {
    pub type_organe: TypeOrgane,
    /// Position par rapport au centre du corps, repère local.
    pub position: Vec2,
    /// Orientation par rapport à l'avant de la créature (radians).
    pub orientation: f32,
    /// Œil : distance de vision (0 pour les autres organes).
    pub portee: f32,
    /// Œil : demi-ouverture du cône de vision, en radians (0 sinon).
    pub demi_angle: f32,
    /// Déplaceur : facteur de `force_deplaceur` (0 sinon).
    pub force: f32,
}

impl Organe {
    pub fn oeil(position: Vec2, orientation: f32, portee: f32, demi_angle: f32) -> Self {
        Self {
            type_organe: TypeOrgane::Oeil,
            position,
            orientation,
            portee,
            demi_angle,
            force: 0.0,
        }
    }

    pub fn deplaceur(position: Vec2, orientation: f32, force: f32) -> Self {
        Self {
            type_organe: TypeOrgane::Deplaceur,
            position,
            orientation,
            portee: 0.0,
            demi_angle: 0.0,
            force,
        }
    }

    pub fn bouche(position: Vec2) -> Self {
        Self {
            type_organe: TypeOrgane::Bouche,
            position,
            orientation: 0.0,
            portee: 0.0,
            demi_angle: 0.0,
            force: 0.0,
        }
    }
}

/// Plan du corps : la liste ordonnée de ses organes.
///
/// L'ordre compte : les yeux, dans l'ordre de la liste, alimentent les
/// entrées du cerveau ; les déplaceurs, dans l'ordre de la liste, reçoivent
/// ses sorties.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanCorps {
    pub organes: Vec<Organe>,
}

impl PlanCorps {
    /// Le corps fixe de l'étape 3, symétrique :
    /// - œil gauche (orienté à `+angle_oeil`), puis œil droit (`−angle_oeil`),
    ///   tous deux au centre, de portée `portee` et de demi-angle `demi_angle` ;
    /// - déplaceur gauche (flanc gauche, `+rayon` en y), puis déplaceur droit
    ///   (`−rayon`), poussant vers l'avant, de force 1 (× `force_deplaceur`) ;
    /// - une bouche à l'avant, à la distance `rayon` du centre.
    ///
    /// C'est aussi le corps que produit un génome à une paire d'yeux (module
    /// `genome`).
    pub fn fixe(rayon: f32, angle_oeil: f32, portee: f32, demi_angle: f32) -> Self {
        Self {
            organes: vec![
                Organe::oeil(Vec2::ZERO, angle_oeil, portee, demi_angle),
                Organe::oeil(Vec2::ZERO, -angle_oeil, portee, demi_angle),
                Organe::deplaceur(Vec2::new(0.0, rayon), 0.0, 1.0),
                Organe::deplaceur(Vec2::new(0.0, -rayon), 0.0, 1.0),
                Organe::bouche(Vec2::new(rayon, 0.0)),
            ],
        }
    }

    /// Les organes d'un type donné, dans l'ordre de la liste.
    pub fn organes_de_type(&self, type_organe: TypeOrgane) -> impl Iterator<Item = &Organe> {
        self.organes
            .iter()
            .filter(move |o| o.type_organe == type_organe)
    }

    /// Nombre d'organes d'un type donné.
    pub fn nombre(&self, type_organe: TypeOrgane) -> usize {
        self.organes_de_type(type_organe).count()
    }
}

/// Produit vectoriel 2D `a × b` (composante z) : sert au couple exercé par
/// une force `b` appliquée au point `a`.
pub fn produit_vectoriel(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_corps_fixe_est_symetrique() {
        let plan = PlanCorps::fixe(1.5, 0.5, 15.0, 0.8);
        assert_eq!(plan.nombre(TypeOrgane::Oeil), 2);
        assert_eq!(plan.nombre(TypeOrgane::Deplaceur), 2);
        assert_eq!(plan.nombre(TypeOrgane::Bouche), 1);

        let yeux: Vec<_> = plan.organes_de_type(TypeOrgane::Oeil).collect();
        assert_eq!(yeux[0].orientation, 0.5, "œil gauche d'abord");
        assert_eq!(yeux[1].orientation, -0.5);

        let deplaceurs: Vec<_> = plan.organes_de_type(TypeOrgane::Deplaceur).collect();
        assert_eq!(
            deplaceurs[0].position,
            Vec2::new(0.0, 1.5),
            "gauche d'abord"
        );
        assert_eq!(deplaceurs[1].position, Vec2::new(0.0, -1.5));

        let bouche = plan.organes_de_type(TypeOrgane::Bouche).next().unwrap();
        assert_eq!(bouche.position, Vec2::new(1.5, 0.0));
    }

    #[test]
    fn le_deplaceur_droit_fait_tourner_vers_la_gauche() {
        // Une poussée vers l'avant (+x) sur le flanc droit (y < 0) donne un
        // couple positif : rotation dans le sens trigonométrique.
        let poussee = Vec2::new(1.0, 0.0);
        assert!(produit_vectoriel(Vec2::new(0.0, -1.5), poussee) > 0.0);
        assert!(produit_vectoriel(Vec2::new(0.0, 1.5), poussee) < 0.0);
    }
}
