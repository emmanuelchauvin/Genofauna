//! Cœur de Genofauna : génome, cerveau et règles du monde.
//!
//! Ce crate est une bibliothèque pure : il ne fait **aucune entrée-sortie**
//! (pas de fichiers, pas de console, pas de réseau). Tout ce qui touche au
//! disque se trouve dans `genofauna-lab`. Le même code est utilisé par
//! l'atelier et, via `genofauna-ffi`, par Unity.

pub mod archipel;
pub mod bilan;
pub mod cerveau;
pub mod cognition;
pub mod collisions;
pub mod config;
pub mod creature;
pub mod culture;
pub mod ecologie;
pub mod empreinte;
pub mod energie;
pub mod entites;
pub mod evenements;
pub mod export;
pub mod flore;
pub mod genome;
pub mod geometrie;
pub mod grille;
pub mod memoire_rapide;
pub mod memoire_sociale;
pub mod monde;
pub mod mutation;
pub mod niche;
pub mod objets_physiques;
pub mod obstacles;
pub mod organes;
pub mod outils;
pub mod perception;
pub mod physique;
pub mod rejeu;
pub mod reproduction;
pub mod rng;
pub mod social;
pub mod telemetrie;
pub mod terrain;
pub mod version;
pub mod vol;

pub use cerveau::PlasticiteLocale;
pub use cognition::ConfigCognition;
pub use config::{
    ConfigClimat, ConfigCreatures, ConfigEvolution, ConfigMonde, ConfigVieInterieure, ErreurConfig,
    TypeCerveau,
};
pub use creature::Creature;
pub use culture::{ConfigCulture, StatsProtoLangage};
pub use ecologie::ConfigEcologie;
pub use energie::Energie;
pub use entites::Identifiant;
pub use flore::{ConfigFlore, EtatFloreDynamique, MemoireDelta, SolVivant};
pub use genome::{EtatInterne, Genome, ReglePlasticiteCable};
pub use geometrie::Vec2;
pub use memoire_rapide::{ConfigMemoireRapide, MemoireRapide, signature_individuelle};
pub use memoire_sociale::{ConfigMemoireSociale, EntreeSociale, MemoireSociale};
pub use monde::{
    BilanCreatures, EntreeArchive, Monde, RapportDemarrage, ReglesMeta, ReglesPoet, Statistiques,
    StatistiquesCognition, StatistiquesEvolution,
};
pub use niche::{ConfigNiche, Nid};
pub use objets_physiques::{ConfigObjetsPhysiques, ObjetPhysique};
pub use outils::{ConfigOutils, CoqueDure, ObjetOutil};
pub use reproduction::ConfigReproduction;
pub use social::ConfigSocial;
pub use telemetrie::{
    MetriquesBedau, MetriquesModes, SEUIL_ACTIVITE_BEDAU, SEUIL_PERSISTANCE_GEN, SuiviBedau,
    calculer_modes,
};
pub use terrain::{ConfigTerrain, ProfilTerrain, Terrain};
pub use version::version;
pub use vol::ConfigVol;
