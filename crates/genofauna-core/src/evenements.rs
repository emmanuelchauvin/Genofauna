//! Événements du monde : ce qui se passe pendant un pas (apparitions et
//! retraits de granules, naissances, repas, morts).
//!
//! Le monde ne les note que si son **journal** est activé
//! (`Monde::nouveau_journalise`) : une simulation ordinaire ne paie rien.
//! Le journal n'influence ni la simulation ni l'empreinte. Il sert au
//! fichier de rejeu (module `rejeu`), qui permet à la visionneuse de
//! reconstituer le monde sans exécuter aucune règle.

use crate::cerveau::Cerveau;
use crate::creature::{Creature, Pilote};
use crate::energie::Energie;
use crate::entites::Identifiant;
use crate::geometrie::Vec2;
use crate::organes::Organe;

/// D'où vient une granule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrigineGranule {
    /// Posée au démarrage.
    Depart,
    /// Née de la repousse.
    Repousse,
    /// Déposée par la carcasse d'une créature morte.
    Carcasse,
}

/// Description complète d'une créature à sa naissance : son corps et son
/// cerveau. À l'étape 4, toutes les créatures sont identiques, mais le
/// format décrit déjà des corps et des cerveaux variés (étape 5).
#[derive(Debug, Clone, PartialEq)]
pub struct DescriptionCreature {
    pub id: Identifiant,
    pub rayon: f32,
    pub masse: f32,
    pub energie_corps: Energie,
    /// Les organes, dans l'ordre du plan du corps.
    pub organes: Vec<Organe>,
    /// Le cerveau : un réseau (pour `hasard`, un réseau vide qui donne
    /// seulement le nombre d'entrées et de sorties).
    pub cerveau: Cerveau,
    /// Commandes tirées au hasard (cerveau `hasard`) plutôt que calculées.
    pub hasard: bool,
}

impl DescriptionCreature {
    /// Décrit une créature telle qu'elle est.
    pub fn de(creature: &Creature) -> Self {
        let (cerveau, hasard) = match &creature.pilote {
            Pilote::Cerveau(cerveau) => (cerveau.clone(), false),
            Pilote::Hasard => (
                Cerveau::vide(creature.entrees.len(), creature.commandes.len()),
                true,
            ),
        };
        Self {
            id: creature.id,
            rayon: creature.corps.rayon,
            masse: creature.corps.masse,
            energie_corps: creature.energie_corps,
            organes: creature.plan.organes.clone(),
            cerveau,
            hasard,
        }
    }
}

/// Ce qui peut se passer dans le monde.
#[derive(Debug, Clone, PartialEq)]
pub enum Evenement {
    ApparitionGranule {
        id: Identifiant,
        position: Vec2,
        energie: Energie,
        origine: OrigineGranule,
    },
    /// La granule quitte le monde (mangée, ou retirée de l'extérieur).
    RetraitGranule {
        id: Identifiant,
    },
    Naissance(DescriptionCreature),
    /// Une créature mange une granule. Toujours suivi du `RetraitGranule`
    /// de cette granule.
    Repas {
        creature: Identifiant,
        granule: Identifiant,
        energie: Energie,
    },
    Mort {
        id: Identifiant,
        /// Âge à la mort, en pas.
        age: u64,
        granules_mangees: u64,
    },
}
