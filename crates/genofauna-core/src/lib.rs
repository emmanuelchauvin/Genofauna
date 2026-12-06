//! Cœur de Genofauna : génome, cerveau et règles du monde.
//!
//! Ce crate est une bibliothèque pure : il ne fait **aucune entrée-sortie**
//! (pas de fichiers, pas de console, pas de réseau). Tout ce qui touche au
//! disque se trouve dans `genofauna-lab`. Le même code est utilisé par
//! l'atelier et, via `genofauna-ffi`, par Unity.

pub mod collisions;
pub mod config;
pub mod empreinte;
pub mod energie;
pub mod entites;
pub mod geometrie;
pub mod grille;
pub mod monde;
pub mod physique;
pub mod rng;
pub mod version;

pub use config::{ConfigMonde, ErreurConfig};
pub use energie::Energie;
pub use entites::Identifiant;
pub use geometrie::Vec2;
pub use monde::{Monde, Statistiques};
pub use version::version;
