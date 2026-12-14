//! Entités du monde : tout ce qui l'occupe.
//!
//! À l'étape 2 : les granules de nourriture (immobiles) et les billes d'essai
//! (mobiles, sans cerveau). Les créatures arriveront à l'étape 3.

use crate::energie::Energie;
use crate::evenements::OrigineGranule;
use crate::geometrie::Vec2;
use crate::physique::CorpsPhysique;
use crate::rng::Generateur;

/// Identifiant unique d'une entité, attribué dans l'ordre de création et
/// jamais réutilisé. Commence à 1 : la valeur 0 est réservée au générateur
/// aléatoire du monde lui-même (voir `Monde`).
pub type Identifiant = u64;

/// Unité de nourriture immobile, contenant de l'énergie.
#[derive(Debug, Clone, PartialEq)]
pub struct Granule {
    pub id: Identifiant,
    pub position: Vec2,
    pub energie: Energie,
    /// D'où vient la granule (départ, repousse ou carcasse) : la
    /// visionneuse colore les carcasses autrement.
    pub origine: OrigineGranule,
    /// Espèce de plante (étape 8b.3a : `0` = herbe, `1` = or, `2` = pourpre,
    /// `3` = cyan). Toujours `0` quand `[flore]` est inactif ou pour une carcasse.
    pub espece: u8,
    /// Âge de la granule, en pas (utilisé pour le pourrissement des carcasses).
    pub age: u32,
    /// Marquée pour retrait (mangée pendant le pas) : déjà sortie de la
    /// grille et du décompte d'énergie, elle disparaît du `Vec` lors du
    /// compactage de fin de pas (retraits groupés).
    pub retiree: bool,
}

/// Bille mobile sans cerveau, qui sert à tester la physique, les collisions
/// et les performances avant l'arrivée des créatures.
#[derive(Debug, Clone)]
pub struct BilleEssai {
    pub id: Identifiant,
    pub corps: CorpsPhysique,
    /// Sous-générateur propre à la bille : `rng::deriver(graine, id)`.
    pub generateur: Generateur,
}

/// Rayon d'une bille d'essai, en unités de monde.
pub const RAYON_BILLE: f32 = 1.0;
/// Masse d'une bille d'essai.
pub const MASSE_BILLE: f32 = 1.0;
/// Intensité maximale de la force aléatoire reçue par une bille à chaque pas.
/// Avec le frottement par défaut (2 par seconde), la vitesse limite est
/// d'environ `FORCE_BILLES / (masse × frottement)` = 2,5 u/s.
pub const FORCE_BILLES: f32 = 5.0;
