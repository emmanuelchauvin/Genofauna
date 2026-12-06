//! Physique simplifiée : corps physique, intégration et murs.
//!
//! Pas de moteur physique : position, vitesse, orientation, inertie et
//! frottement suffisent (voir docs/SPEC.md, étape 2).

use std::f32::consts::TAU;

use crate::geometrie::Vec2;

/// Corps mobile en forme de disque.
#[derive(Debug, Clone, PartialEq)]
pub struct CorpsPhysique {
    pub position: Vec2,
    pub vitesse: Vec2,
    /// Orientation en radians, ramenée dans [0, 2π).
    pub orientation: f32,
    pub vitesse_angulaire: f32,
    pub masse: f32,
    pub rayon: f32,
    /// Somme des forces du pas en cours ; remise à zéro après l'intégration.
    pub force: Vec2,
    /// Somme des couples du pas en cours ; remise à zéro après l'intégration.
    pub couple: f32,
}

impl CorpsPhysique {
    /// Corps immobile à `position`.
    pub fn new(position: Vec2, masse: f32, rayon: f32) -> Self {
        Self {
            position,
            vitesse: Vec2::ZERO,
            orientation: 0.0,
            vitesse_angulaire: 0.0,
            masse,
            rayon,
            force: Vec2::ZERO,
            couple: 0.0,
        }
    }

    /// Moment d'inertie simplifié d'un disque : masse × rayon² / 2.
    pub fn moment_inertie(&self) -> f32 {
        self.masse * self.rayon * self.rayon / 2.0
    }

    /// Énergie cinétique : ½ m v² + ½ I ω².
    pub fn energie_cinetique(&self) -> f32 {
        0.5 * self.masse * self.vitesse.norme_carre()
            + 0.5 * self.moment_inertie() * self.vitesse_angulaire * self.vitesse_angulaire
    }

    /// Avance le corps d'un pas `dt` (Euler semi-implicite), puis remet les
    /// accumulateurs `force` et `couple` à zéro.
    pub fn integrer(&mut self, dt: f32, frottement: f32, frottement_angulaire: f32) {
        // Translation.
        self.vitesse += self.force * (dt / self.masse);
        self.vitesse = self.vitesse * (1.0 - frottement * dt).max(0.0);
        self.position += self.vitesse * dt;

        // Rotation.
        self.vitesse_angulaire += self.couple / self.moment_inertie() * dt;
        self.vitesse_angulaire *= (1.0 - frottement_angulaire * dt).max(0.0);
        self.orientation = (self.orientation + self.vitesse_angulaire * dt).rem_euclid(TAU);

        self.force = Vec2::ZERO;
        self.couple = 0.0;
    }

    /// Garde le corps dans le monde `[0, largeur] × [0, hauteur]` : un corps
    /// qui dépasse est replacé contre le mur (en tenant compte de son rayon),
    /// et sa vitesse perpendiculaire au mur est inversée puis multipliée par
    /// `restitution`.
    pub fn contraindre_aux_murs(&mut self, largeur: f32, hauteur: f32, restitution: f32) {
        let r = self.rayon;
        if self.position.x < r {
            self.position.x = r;
            if self.vitesse.x < 0.0 {
                self.vitesse.x = -self.vitesse.x * restitution;
            }
        } else if self.position.x > largeur - r {
            self.position.x = largeur - r;
            if self.vitesse.x > 0.0 {
                self.vitesse.x = -self.vitesse.x * restitution;
            }
        }
        if self.position.y < r {
            self.position.y = r;
            if self.vitesse.y < 0.0 {
                self.vitesse.y = -self.vitesse.y * restitution;
            }
        } else if self.position.y > hauteur - r {
            self.position.y = hauteur - r;
            if self.vitesse.y > 0.0 {
                self.vitesse.y = -self.vitesse.y * restitution;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 30.0;

    #[test]
    fn sans_force_un_corps_ralentit_jusqu_a_l_arret() {
        let mut corps = CorpsPhysique::new(Vec2::new(50.0, 50.0), 1.0, 1.0);
        corps.vitesse = Vec2::new(10.0, -5.0);
        corps.vitesse_angulaire = 3.0;
        let mut vitesse_precedente = corps.vitesse.norme();
        for _ in 0..300 {
            corps.integrer(DT, 2.0, 4.0);
            let vitesse = corps.vitesse.norme();
            assert!(vitesse < vitesse_precedente, "la vitesse doit décroître");
            vitesse_precedente = vitesse;
        }
        assert!(corps.vitesse.norme() < 0.01, "quasi immobile après 10 s");
        assert!(corps.vitesse_angulaire.abs() < 0.001);
    }

    #[test]
    fn une_force_constante_fait_accelerer_dans_sa_direction() {
        let mut corps = CorpsPhysique::new(Vec2::new(50.0, 50.0), 2.0, 1.0);
        let depart = corps.position;
        for _ in 0..30 {
            corps.force += Vec2::new(0.0, 4.0);
            corps.integrer(DT, 0.0, 0.0);
        }
        // Sans frottement : v = F/m × t = 4/2 × 1 s = 2 u/s, vers +y.
        assert!((corps.vitesse.y - 2.0).abs() < 1e-4);
        assert_eq!(corps.vitesse.x, 0.0);
        assert!(corps.position.y > depart.y);
        assert_eq!(
            corps.force,
            Vec2::ZERO,
            "les accumulateurs sont remis à zéro"
        );
    }

    #[test]
    fn un_couple_fait_tourner_et_l_orientation_reste_dans_0_2pi() {
        let mut corps = CorpsPhysique::new(Vec2::new(50.0, 50.0), 1.0, 1.0);
        for _ in 0..300 {
            corps.couple += 1.0;
            corps.integrer(DT, 0.0, 0.0);
            assert!((0.0..TAU).contains(&corps.orientation));
        }
        assert!(corps.vitesse_angulaire > 0.0);
    }

    #[test]
    fn un_corps_qui_heurte_un_mur_reste_dans_le_monde_et_repart_plus_lentement() {
        let restitution = 0.3;
        let mut corps = CorpsPhysique::new(Vec2::new(5.0, 50.0), 1.0, 1.0);
        corps.vitesse = Vec2::new(-30.0, 0.0);
        let mut vitesse_avant_choc = 0.0;
        let mut a_rebondi = false;
        for _ in 0..60 {
            let vitesse_avant = corps.vitesse.x;
            corps.integrer(DT, 0.0, 0.0);
            corps.contraindre_aux_murs(100.0, 100.0, restitution);
            assert!(
                corps.position.x >= corps.rayon,
                "le corps reste dans le monde"
            );
            if !a_rebondi && corps.vitesse.x > 0.0 {
                a_rebondi = true;
                vitesse_avant_choc = vitesse_avant;
                assert!((corps.vitesse.x - (-vitesse_avant_choc) * restitution).abs() < 1e-4);
            }
        }
        assert!(a_rebondi);
        assert!(corps.vitesse.x.abs() < vitesse_avant_choc.abs());
    }

    #[test]
    fn les_quatre_murs_sont_respectes() {
        for vitesse in [
            Vec2::new(50.0, 0.0),
            Vec2::new(-50.0, 0.0),
            Vec2::new(0.0, 50.0),
            Vec2::new(0.0, -50.0),
        ] {
            let mut corps = CorpsPhysique::new(Vec2::new(10.0, 10.0), 1.0, 1.0);
            corps.vitesse = vitesse;
            for _ in 0..120 {
                corps.integrer(DT, 0.0, 0.0);
                corps.contraindre_aux_murs(20.0, 20.0, 1.0);
                let p = corps.position;
                assert!((1.0..=19.0).contains(&p.x) && (1.0..=19.0).contains(&p.y));
            }
        }
    }
}
