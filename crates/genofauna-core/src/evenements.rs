//! Événements du monde : ce qui se passe pendant un pas (apparitions et
//! retraits de granules, naissances, repas, morsures, morts).
//!
//! Le monde ne les note que pendant que son **journal** est tenu
//! (`Monde::activer_journal`, `Monde::desactiver_journal`) : une
//! simulation ordinaire ne paie rien. Le journal n'influence ni la
//! simulation ni l'empreinte. Il sert au fichier de rejeu (module
//! `rejeu`), qui permet à la visionneuse de reconstituer le monde sans
//! exécuter aucune règle.

use crate::cerveau::Cerveau;
use crate::creature::{Creature, OrigineCreature, Pilote};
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

/// Description complète d'une créature à sa naissance : son corps, son
/// cerveau et sa lignée.
///
/// Dans une **fenêtre de rejeu** (enregistrement commencé en cours de
/// simulation), les créatures déjà vivantes au début de la fenêtre sont
/// décrites par une naissance marquée `debut_fenetre` : l'âge, les
/// granules mangées et les descendants sont alors ceux du début de la
/// fenêtre (ils valent 0 pour une vraie naissance).
#[derive(Debug, Clone, PartialEq)]
pub struct DescriptionCreature {
    pub id: Identifiant,
    pub rayon: f32,
    pub masse: f32,
    pub energie_corps: Energie,
    /// Les organes, dans l'ordre du plan du corps (avec la portée et
    /// l'ouverture de chaque œil, la force de chaque déplaceur).
    pub organes: Vec<Organe>,
    /// Le cerveau : un réseau, avec ses neurones cachés et ses câbles
    /// inactifs (pour `hasard`, un réseau vide qui donne seulement le
    /// nombre d'entrées et de sorties).
    pub cerveau: Cerveau,
    /// Commandes tirées au hasard (cerveau `hasard`) plutôt que calculées.
    pub hasard: bool,
    /// Parent (`None` : née au démarrage ou par réensemencement).
    pub parent: Option<Identifiant>,
    /// 0 pour un fondateur, celle du parent + 1 sinon.
    pub generation: u32,
    /// Fondateur de la lignée.
    pub fondateur: Identifiant,
    /// Comment la créature est née (départ, reproduction, réensemencement).
    pub origine: OrigineCreature,
    /// La créature vivait déjà avant la première image d'une fenêtre de
    /// rejeu : l'événement décrit son état au début de la fenêtre.
    pub debut_fenetre: bool,
    /// Âge, en pas, au moment de l'événement.
    pub age: u64,
    /// Granules mangées au moment de l'événement.
    pub granules_mangees: u64,
    /// Descendants directs au moment de l'événement.
    pub descendants: u32,
    /// Taille de la mâchoire, 0 sans mâchoire (étape 5b).
    pub machoire: f32,
    /// Régime : 0 herbivore pur, 1 carnivore pur (étape 5b).
    pub regime: f32,
    /// Créatures tuées au moment de l'événement (étape 5b).
    pub proies_tuees: u32,
}

impl DescriptionCreature {
    /// Décrit une créature telle qu'elle est (`debut_fenetre` faux).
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
            parent: creature.parent,
            generation: creature.generation,
            fondateur: creature.fondateur,
            origine: creature.origine,
            debut_fenetre: false,
            age: creature.age,
            granules_mangees: creature.granules_mangees,
            descendants: creature.descendants,
            machoire: creature.genome.machoire.map_or(0.0, |m| m.taille),
            regime: creature.genome.regime,
            proies_tuees: creature.proies_tuees,
        }
    }
}

/// Ce qui peut se passer dans le monde.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::large_enum_variant)]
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
    /// Une créature munie d'une mâchoire mord une autre créature
    /// (prédation) : `energie` est ce que perd la victime.
    Morsure {
        mordeur: Identifiant,
        victime: Identifiant,
        energie: Energie,
    },
    Mort {
        id: Identifiant,
        /// Âge à la mort, en pas.
        age: u64,
        granules_mangees: u64,
        /// La créature qui l'a tuée (prédation) ; `None` : morte de faim.
        tuee_par: Option<Identifiant>,
    },
}
