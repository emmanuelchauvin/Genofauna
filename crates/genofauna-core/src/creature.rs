//! Créature : un corps (plan d'organes + corps physique), un pilote (cerveau
//! ou hasard) et de l'énergie.

use crate::cerveau::Cerveau;
use crate::config::{ConfigCreatures, TypeCerveau};
use crate::energie::Energie;
use crate::entites::Identifiant;
use crate::geometrie::Vec2;
use crate::organes::{PlanCorps, TypeOrgane};
use crate::perception::CANAUX;
use crate::physique::CorpsPhysique;
use crate::rng::Generateur;

/// Ce qui décide des commandes des déplaceurs.
#[derive(Debug, Clone, PartialEq)]
pub enum Pilote {
    /// Un réseau de neurones (`braitenberg`, ou `immobile` : sans câble).
    Cerveau(Cerveau),
    /// Une commande aléatoire dans `[0, 1]` par déplaceur, tirée à chaque
    /// pas avec le générateur de la créature (témoin).
    Hasard,
}

impl Pilote {
    /// Pilote correspondant au type de cerveau de la configuration.
    pub fn depuis_type(type_cerveau: TypeCerveau, plan: &PlanCorps) -> Self {
        let entrees = plan.nombre(TypeOrgane::Oeil) * CANAUX.len();
        let sorties = plan.nombre(TypeOrgane::Deplaceur);
        match type_cerveau {
            TypeCerveau::Braitenberg => Pilote::Cerveau(Cerveau::braitenberg()),
            TypeCerveau::Hasard => Pilote::Hasard,
            TypeCerveau::Immobile => Pilote::Cerveau(Cerveau::vide(entrees, sorties)),
        }
    }
}

/// Une créature vivante.
#[derive(Debug, Clone)]
pub struct Creature {
    pub id: Identifiant,
    pub corps: CorpsPhysique,
    pub plan: PlanCorps,
    pub pilote: Pilote,
    /// Énergie de réserve : se dépense, se gagne en mangeant. À zéro, la
    /// créature meurt.
    pub energie: Energie,
    /// Énergie immobilisée dans le corps, rendue sous forme de carcasse à
    /// la mort.
    pub energie_corps: Energie,
    /// Âge, en pas.
    pub age: u64,
    pub granules_mangees: u64,
    pub energie_mangee: Energie,
    /// Sous-générateur propre : `rng::deriver(graine, id)`.
    pub generateur: Generateur,
    /// Dernières entrées du cerveau (œil × canal).
    pub entrees: Vec<f32>,
    /// Dernières commandes des déplaceurs, dans `[0, 1]`.
    pub commandes: Vec<f32>,
    /// Morte pendant le pas en cours : retirée lors du compactage.
    pub morte: bool,
}

impl Creature {
    /// Crée une créature au corps fixe de l'étape 3.
    pub fn nouvelle(
        id: Identifiant,
        position: Vec2,
        orientation: f32,
        config: &ConfigCreatures,
        type_cerveau: TypeCerveau,
        generateur: Generateur,
    ) -> Self {
        let plan = PlanCorps::fixe(config.rayon, config.angle_oeil);
        let pilote = Pilote::depuis_type(type_cerveau, &plan);
        let mut corps = CorpsPhysique::new(position, config.masse, config.rayon);
        corps.orientation = orientation;
        let entrees = vec![0.0; plan.nombre(TypeOrgane::Oeil) * CANAUX.len()];
        let commandes = vec![0.0; plan.nombre(TypeOrgane::Deplaceur)];
        Self {
            id,
            corps,
            plan,
            pilote,
            energie: Energie::depuis_unites(config.energie_initiale),
            energie_corps: Energie::depuis_unites(config.energie_corps),
            age: 0,
            granules_mangees: 0,
            energie_mangee: Energie::ZERO,
            generateur,
            entrees,
            commandes,
            morte: false,
        }
    }

    /// Énergie totale portée par la créature : réserve + corps.
    pub fn energie_totale(&self) -> Energie {
        self.energie + self.energie_corps
    }

    /// Position d'un point du repère local, dans le repère du monde.
    pub fn vers_monde(&self, local: Vec2) -> Vec2 {
        self.corps.position + local.tourner(self.corps.orientation)
    }
}
