//! Génome : la recette d'une créature, son corps et son cerveau.
//!
//! Le génome est une **donnée** (sérialisable, versionnée), sans logique de
//! simulation. Il se traduit en un `PlanCorps` et un `Cerveau` (son
//! **phénotype**), les structures utilisées par le monde depuis l'étape 3.
//!
//! - **Symétrie bilatérale imposée** : le génome décrit des **paires**
//!   d'organes ; chaque paire produit un organe gauche et un organe droit.
//! - Les neurones d'entrée et de sortie sont rattachés à leur paire
//!   d'organes par un **identifiant stable** : si une paire d'yeux disparaît,
//!   ses entrées et les câbles qui en partent disparaissent avec elle.
//! - Les neurones cachés ont aussi un identifiant stable.
//!
//! Ordre des organes du phénotype : pour chaque paire d'yeux, l'œil gauche
//! puis l'œil droit ; le déplaceur gauche puis le droit ; la bouche, à
//! l'avant. Avec une paire d'yeux, c'est le corps fixe de l'étape 3.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::cerveau::{Cable, Cerveau, PlasticiteLocale};
use crate::config::{ConfigCreatures, ConfigPredation, ConfigVieInterieure, TypeCerveau};
use crate::culture::ConfigCulture;
use crate::energie::Energie;
use crate::geometrie::Vec2;
use crate::memoire_rapide::ConfigMemoireRapide;
use crate::memoire_sociale::ConfigMemoireSociale;
use crate::niche::ConfigNiche;
use crate::objets_physiques::ConfigObjetsPhysiques;
use crate::organes::{Organe, PlanCorps};
use crate::outils::ConfigOutils;
use crate::perception::{CANAUX_SOCIAUX, numero_entree};
use crate::rng::Generateur;
use crate::social::ConfigSocial;

use rand::RngExt;

/// Version du format du génome. La version 2 (étape 5b) ajoute la
/// mâchoire et le régime ; un génome en version 1 se lit encore (voir
/// `Genome::mettre_a_jour`).
pub const VERSION_GENOME: u32 = 2;

/// Versions du format que l'on sait lire.
pub const VERSIONS_GENOME_LISIBLES: std::ops::RangeInclusive<u32> = 1..=VERSION_GENOME;

/// Bornes des gènes du corps (Etape-5a §3.2).
pub const RAYON_MIN: f32 = 1.0;
pub const RAYON_MAX: f32 = 2.5;
pub const PAIRES_YEUX_MAX: usize = 3;
pub const ANGLE_OEIL_MIN: f32 = 0.0;
pub const ANGLE_OEIL_MAX: f32 = 1.5;
pub const DEMI_ANGLE_MIN: f32 = 0.2;
pub const DEMI_ANGLE_MAX: f32 = 1.2;
pub const PORTEE_MIN: f32 = 5.0;
pub const PORTEE_MAX: f32 = 50.0;
pub const FORCE_MIN: f32 = 0.5;
pub const FORCE_MAX: f32 = 1.5;

/// Bornes des gènes de la prédation (Etape-5b §3.1).
pub const TAILLE_MACHOIRE_MIN: f32 = 0.2;
pub const TAILLE_MACHOIRE_MAX: f32 = 1.0;
pub const REGIME_MIN: f32 = 0.0;
pub const REGIME_MAX: f32 = 1.0;

/// Biais des sorties du génome de départ : tirés dans `[0, BIAIS_DEPART_MAX]`.
pub const BIAIS_DEPART_MAX: f32 = 0.5;

/// Côté d'un organe dans sa paire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cote {
    Gauche,
    Droite,
}

impl Cote {
    pub const TOUS: [Cote; 2] = [Cote::Gauche, Cote::Droite];

    /// Signe de l'organe : +1 à gauche (y positif), −1 à droite.
    pub fn signe(self) -> f32 {
        match self {
            Cote::Gauche => 1.0,
            Cote::Droite => -1.0,
        }
    }

    /// Côté opposé par symétrie bilatérale (`Gauche ↔ Droite`).
    pub fn oppose(self) -> Self {
        match self {
            Cote::Gauche => Cote::Droite,
            Cote::Droite => Cote::Gauche,
        }
    }

    fn rang(self) -> usize {
        match self {
            Cote::Gauche => 0,
            Cote::Droite => 1,
        }
    }
}

/// Une paire d'yeux symétriques.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PaireYeux {
    pub id: u32,
    /// Écart de chaque œil à l'axe de la créature (radians) : l'œil gauche
    /// regarde à `+angle`, le droit à `−angle`.
    pub angle: f32,
    /// Demi-ouverture du cône de vision (radians).
    pub demi_angle: f32,
    /// Distance de vision (u).
    pub portee: f32,
}

/// La paire de déplaceurs (une seule à l'étape 5a).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PaireDeplaceurs {
    pub id: u32,
    /// Facteur de `force_deplaceur`.
    pub force: f32,
}

/// La mâchoire (étape 5b), à l'avant du corps, à côté de la bouche.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Machoire {
    /// Taille, dans `[TAILLE_MACHOIRE_MIN, TAILLE_MACHOIRE_MAX]`.
    pub taille: f32,
}

/// Classe d'une créature, **pour les statistiques seulement** : la
/// simulation n'en tient aucun compte (Etape-5b §5.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Classe {
    /// Pas de mâchoire, ou `regime < 0,3`.
    Herbivore,
    /// Mâchoire et `0,3 ≤ regime < 0,7`.
    Omnivore,
    /// Mâchoire et `regime ≥ 0,7`.
    Carnivore,
}

impl Classe {
    pub const TOUTES: [Classe; 3] = [Classe::Herbivore, Classe::Omnivore, Classe::Carnivore];

    /// Rang de la classe (0, 1, 2), pour ranger des compteurs.
    pub fn rang(self) -> usize {
        match self {
            Classe::Herbivore => 0,
            Classe::Omnivore => 1,
            Classe::Carnivore => 2,
        }
    }

    /// Nom en français, en minuscules.
    pub fn nom(self) -> &'static str {
        match self {
            Classe::Herbivore => "herbivore",
            Classe::Omnivore => "omnivore",
            Classe::Carnivore => "carnivore",
        }
    }
}

/// Un neurone caché (activation `tanh`, constante de temps CTRNN `tau` en
/// secondes simulées à l'étape 7b ; `0.0` par défaut = instantané).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NeuroneCache {
    pub id: u32,
    pub biais: f32,
    #[serde(default)]
    pub tau: f32,
}

/// État interne ressenti par la créature (étape 7a : vie intérieure ;
/// étape 12 : perception de transport et de nid).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EtatInterne {
    Faim,
    Peur,
    Fatigue,
    /// Charge alimentaire portée par la créature dans `[0 ; 1]` (étape 12).
    Transport,
    /// Qualité de l'abri d'un nid allié à la position courante dans `[0 ; 1]` (étape 12).
    AbriNid,
    /// Cap relatif normalisé `[−1 ; +1]` vers le nid allié le plus proche (étape 12).
    CapNid,
    /// Intensité reçue du canal vocal allié `SignalA` dans `[0 ; 1]` (étape 13).
    EcouteA,
    /// Intensité reçue du canal vocal allié `SignalB` dans `[0 ; 1]` (étape 13).
    EcouteB,
    /// Cap relatif normalisé `[−1 ; +1]` vers l'émetteur vocal allié dominant (étape 13).
    CapSignal,
    /// Audition stéréo oreille gauche du canal `SignalA` dans `[0 ; 1]` (étape 14e).
    EcouteAGauche,
    /// Audition stéréo oreille droite du canal `SignalA` dans `[0 ; 1]` (étape 14e).
    EcouteADroite,
    /// Audition stéréo oreille gauche du canal `SignalB` dans `[0 ; 1]` (étape 14e).
    EcouteBGauche,
    /// Audition stéréo oreille droite du canal `SignalB` dans `[0 ; 1]` (étape 14e).
    EcouteBDroite,
    /// Réputation mémorisée du voisin identifié le plus proche dans `[−1 ; +1]` (étape 17b).
    ReputationProche,
    /// Familiarité mémorisée du voisin identifié le plus proche dans `[0 ; 1]` (étape 17b).
    FamiliariteProche,
    /// Vaut `1,0` si la créature porte actuellement un objet outil, `0,0` sinon (étape 17c).
    PorteOutil,
    /// Cap relatif normalisé `[−1 ; +1]` vers la pierre libre la plus proche (étape 17c).
    CapOutil,
    /// Cap relatif normalisé `[−1 ; +1]` vers la coque dure la plus proche (étape 17c).
    CapCoque,
    /// Réputation stéréo projetée sur le capteur gauche (`+45°`) dans `[−1 ; +1]` (étape 17b-stéréo).
    ReputationGauche,
    /// Réputation stéréo projetée sur le capteur droit (`−45°`) dans `[−1 ; +1]` (étape 17b-stéréo).
    ReputationDroite,
    /// Proximité stéréo gauche (`+45°`) de la pierre libre la plus proche dans `[0 ; 1]` (étape 17c-stéréo).
    OutilGauche,
    /// Proximité stéréo droite (`−45°`) de la pierre libre la plus proche dans `[0 ; 1]` (étape 17c-stéréo).
    OutilDroite,
    /// Proximité stéréo gauche (`+45°`) de la coque dure la plus proche dans `[0 ; 1]` (étape 17c-stéréo).
    CoqueGauche,
    /// Proximité stéréo droite (`−45°`) de la coque dure la plus proche dans `[0 ; 1]` (étape 17c-stéréo).
    CoqueDroite,
    /// Composante 0 de la signature individuelle continue du voisin proche dans `[−1 ; +1]` (V2.2 — 18b).
    SignatureProche0,
    /// Composante 1 de la signature individuelle continue du voisin proche dans `[−1 ; +1]` (V2.2 — 18b).
    SignatureProche1,
    /// Composante 2 de la signature individuelle continue du voisin proche dans `[−1 ; +1]` (V2.2 — 18b).
    SignatureProche2,
    /// Valeur associative 0 relue dans la mémoire rapide (*Fast Weights*) dans `[−1 ; +1]` (V2.2 — 18b).
    MemoireVal0,
    /// Valeur associative 1 relue dans la mémoire rapide (*Fast Weights*) dans `[−1 ; +1]` (V2.2 — 18b).
    MemoireVal1,
    /// Confiance / familiarité du rappel courant de mémoire rapide dans `[0 ; 1]` (V2.2 — 18b).
    MemoireConfiance,
    /// Projection stéréo gauche (`+45°`) de `MemoireVal0` vers le voisin proche dans `[−1 ; +1]` (V2.2 — 18b).
    MemoireGauche,
    /// Projection stéréo droite (`−45°`) de `MemoireVal0` vers le voisin proche dans `[−1 ; +1]` (V2.2 — 18b).
    MemoireDroite,
    /// Valence interne courante (`Creature::neuromodulateur ∈ [−1 ; +1]`, V2.2 — 18b).
    ValenceInterne,
    /// Proximité stéréo gauche (`+45°`) de l'objet physique léger libre le plus proche (V2.3 — 18c).
    ObjPhysGauche,
    /// Proximité stéréo droite (`−45°`) de l'objet physique léger libre le plus proche (V2.3 — 18c).
    ObjPhysDroite,
    /// Proximité stéréo gauche (`+45°`) de l'objet lourd/énergétique le plus proche (V2.3 — 18c).
    ObjLourdGauche,
    /// Proximité stéréo droite (`−45°`) de l'objet lourd/énergétique le plus proche (V2.3 — 18c).
    ObjLourdDroite,
    /// Vaut `1,0` si la créature porte un `ObjetPhysique`, `0,0` sinon (V2.3 — 18c).
    PorteObjPhys,
    /// Masse normalisée `[0 ; 1]` de l'objet physique cible ou porté (V2.3 — 18c).
    ObjPropMasse,
    /// Dureté/intégrité normalisée `[0 ; 1]` de l'objet physique cible (V2.3 — 18c).
    ObjPropDurete,
    /// Richesse énergétique normalisée `[0 ; 1]` de l'objet physique cible (V2.3 — 18c).
    ObjPropEnergie,
    /// Spectre vocal continu stéréo bande 0 oreille gauche dans `[0 ; 1]` (V2.4 — 18d).
    VocalBande0Gauche,
    /// Spectre vocal continu stéréo bande 0 oreille droite dans `[0 ; 1]` (V2.4 — 18d).
    VocalBande0Droite,
    /// Spectre vocal continu stéréo bande 1 oreille gauche dans `[0 ; 1]` (V2.4 — 18d).
    VocalBande1Gauche,
    /// Spectre vocal continu stéréo bande 1 oreille droite dans `[0 ; 1]` (V2.4 — 18d).
    VocalBande1Droite,
    /// Spectre vocal continu stéréo bande 2 oreille gauche dans `[0 ; 1]` (V2.4 — 18d).
    VocalBande2Gauche,
    /// Spectre vocal continu stéréo bande 2 oreille droite dans `[0 ; 1]` (V2.4 — 18d).
    VocalBande2Droite,
    /// Observation comportementale neutre : portage visible du voisin proche (V2.4 — 18d).
    ObsActionPortage,
    /// Observation comportementale neutre : impulsion/action visible du voisin proche (V2.4 — 18d).
    ObsActionImpulsion,
    /// Observation comportementale neutre : activité vocale visible du voisin proche (V2.4 — 18d).
    ObsActionVocale,
    /// Observation comportementale neutre : valence visible (gain/douleur) du voisin proche (V2.4 — 18d).
    ObsIssueValence,
}

impl EtatInterne {
    /// Les trois états internes de vie intérieure (étape 7a), dans l'ordre fixe.
    pub const TOUS: [EtatInterne; 3] = [EtatInterne::Faim, EtatInterne::Peur, EtatInterne::Fatigue];

    /// Les trois entrées internes de construction de niche (étape 12).
    pub const TOUS_NICHE: [EtatInterne; 3] = [
        EtatInterne::Transport,
        EtatInterne::AbriNid,
        EtatInterne::CapNid,
    ];

    /// Les trois entrées internes de communication multi-canaux (étape 13).
    pub const TOUS_CULTURE: [EtatInterne; 3] = [
        EtatInterne::EcouteA,
        EtatInterne::EcouteB,
        EtatInterne::CapSignal,
    ];

    /// Les quatre entrées internes d'audition stéréo bilatérale (étape 14e).
    pub const TOUS_CULTURE_STEREO: [EtatInterne; 4] = [
        EtatInterne::EcouteAGauche,
        EtatInterne::EcouteADroite,
        EtatInterne::EcouteBGauche,
        EtatInterne::EcouteBDroite,
    ];

    /// Les deux entrées internes de mémoire sociale individuelle (étape 17b — Palier 2).
    pub const TOUS_MEMOIRE_SOCIALE: [EtatInterne; 2] = [
        EtatInterne::ReputationProche,
        EtatInterne::FamiliariteProche,
    ];

    /// Les deux entrées internes stéréo bilatérales de mémoire sociale (étape 17b-stéréo).
    pub const TOUS_MEMOIRE_SOCIALE_STEREO: [EtatInterne; 2] =
        [EtatInterne::ReputationGauche, EtatInterne::ReputationDroite];

    /// Les trois entrées internes d'outils simples (étape 17c — Palier 3).
    pub const TOUS_OUTILS: [EtatInterne; 3] = [
        EtatInterne::PorteOutil,
        EtatInterne::CapOutil,
        EtatInterne::CapCoque,
    ];

    /// Les quatre entrées internes stéréo bilatérales d'outils et coques (étape 17c-stéréo).
    pub const TOUS_OUTILS_STEREO: [EtatInterne; 4] = [
        EtatInterne::OutilGauche,
        EtatInterne::OutilDroite,
        EtatInterne::CoqueGauche,
        EtatInterne::CoqueDroite,
    ];

    /// Les neuf entrées internes neutres de la mémoire rapide (*Fast Weights*, V2.2 — étape 18b).
    pub const TOUS_MEMOIRE_RAPIDE: [EtatInterne; 9] = [
        EtatInterne::SignatureProche0,
        EtatInterne::SignatureProche1,
        EtatInterne::SignatureProche2,
        EtatInterne::MemoireVal0,
        EtatInterne::MemoireVal1,
        EtatInterne::MemoireConfiance,
        EtatInterne::MemoireGauche,
        EtatInterne::MemoireDroite,
        EtatInterne::ValenceInterne,
    ];

    /// Les huit entrées internes neutres de la physique combinatoire unifiée (V2.3 — étape 18c).
    pub const TOUS_OBJETS_PHYSIQUES: [EtatInterne; 8] = [
        EtatInterne::ObjPhysGauche,
        EtatInterne::ObjPhysDroite,
        EtatInterne::ObjLourdGauche,
        EtatInterne::ObjLourdDroite,
        EtatInterne::PorteObjPhys,
        EtatInterne::ObjPropMasse,
        EtatInterne::ObjPropDurete,
        EtatInterne::ObjPropEnergie,
    ];

    /// Les six entrées internes stéréo du spectre vocal continu 3 bandes (V2.4 — étape 18d).
    pub const TOUS_SPECTRE_VOCAL: [EtatInterne; 6] = [
        EtatInterne::VocalBande0Gauche,
        EtatInterne::VocalBande0Droite,
        EtatInterne::VocalBande1Gauche,
        EtatInterne::VocalBande1Droite,
        EtatInterne::VocalBande2Gauche,
        EtatInterne::VocalBande2Droite,
    ];

    /// Les quatre entrées internes neutres d'observation comportementale (V2.4 — étape 18d).
    pub const TOUS_OBSERVATION: [EtatInterne; 4] = [
        EtatInterne::ObsActionPortage,
        EtatInterne::ObsActionImpulsion,
        EtatInterne::ObsActionVocale,
        EtatInterne::ObsIssueValence,
    ];

    pub fn rang(self) -> usize {
        match self {
            EtatInterne::Faim => 0,
            EtatInterne::Peur => 1,
            EtatInterne::Fatigue => 2,
            EtatInterne::Transport => 3,
            EtatInterne::AbriNid => 4,
            EtatInterne::CapNid => 5,
            EtatInterne::EcouteA => 6,
            EtatInterne::EcouteB => 7,
            EtatInterne::CapSignal => 8,
            EtatInterne::EcouteAGauche => 9,
            EtatInterne::EcouteADroite => 10,
            EtatInterne::EcouteBGauche => 11,
            EtatInterne::EcouteBDroite => 12,
            EtatInterne::ReputationProche => 13,
            EtatInterne::FamiliariteProche => 14,
            EtatInterne::PorteOutil => 15,
            EtatInterne::CapOutil => 16,
            EtatInterne::CapCoque => 17,
            EtatInterne::ReputationGauche => 18,
            EtatInterne::ReputationDroite => 19,
            EtatInterne::OutilGauche => 20,
            EtatInterne::OutilDroite => 21,
            EtatInterne::CoqueGauche => 22,
            EtatInterne::CoqueDroite => 23,
            EtatInterne::SignatureProche0 => 24,
            EtatInterne::SignatureProche1 => 25,
            EtatInterne::SignatureProche2 => 26,
            EtatInterne::MemoireVal0 => 27,
            EtatInterne::MemoireVal1 => 28,
            EtatInterne::MemoireConfiance => 29,
            EtatInterne::MemoireGauche => 30,
            EtatInterne::MemoireDroite => 31,
            EtatInterne::ValenceInterne => 32,
            EtatInterne::ObjPhysGauche => 33,
            EtatInterne::ObjPhysDroite => 34,
            EtatInterne::ObjLourdGauche => 35,
            EtatInterne::ObjLourdDroite => 36,
            EtatInterne::PorteObjPhys => 37,
            EtatInterne::ObjPropMasse => 38,
            EtatInterne::ObjPropDurete => 39,
            EtatInterne::ObjPropEnergie => 40,
            EtatInterne::VocalBande0Gauche => 41,
            EtatInterne::VocalBande0Droite => 42,
            EtatInterne::VocalBande1Gauche => 43,
            EtatInterne::VocalBande1Droite => 44,
            EtatInterne::VocalBande2Gauche => 45,
            EtatInterne::VocalBande2Droite => 46,
            EtatInterne::ObsActionPortage => 47,
            EtatInterne::ObsActionImpulsion => 48,
            EtatInterne::ObsActionVocale => 49,
            EtatInterne::ObsIssueValence => 50,
        }
    }
}

/// Référence stable à un neurone du génome.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RefNeurone {
    /// Entrée : l'œil `cote` de la paire `paire`, pour le canal `canal`.
    Entree { paire: u32, cote: Cote, canal: u8 },
    /// Entrée interne : faim, peur, fatigue (7a), transport/nid (12), écoute/cap signal (13).
    Interne { etat: EtatInterne },
    /// Sortie : la commande du déplaceur `cote`.
    Sortie { cote: Cote },
    /// Sortie : intensité du cri / signal bioluminescent (étape 8b.3b).
    Cri,
    /// Sortie : action de construction de niche (saisie/dépôt ou construction de nid, étape 12).
    Niche,
    /// Sortie : canal vocal/visuel libre A (étape 13).
    SignalA,
    /// Sortie : canal vocal/visuel libre B (étape 13).
    SignalB,
    /// Sortie : manipulation d'objet outil (saisie / frappe / lâcher, étape 17c).
    ActionOutil,
    /// Sortie : porte d'écriture de la mémoire rapide (*Fast Weights*, V2.2 — 18b).
    MemoirePorte,
    /// Sortie : valeur 0 écrite en mémoire rapide (`2·s − 1 ∈ [−1 ; +1]`, V2.2 — 18b).
    MemoireValEcrire0,
    /// Sortie : valeur 1 écrite en mémoire rapide (`2·s − 1 ∈ [−1 ; +1]`, V2.2 — 18b).
    MemoireValEcrire1,
    /// Sortie : préhension / relâchement générique d'un `ObjetPhysique` portable (V2.3 — 18c).
    Prehension,
    /// Sortie : impulsion / poussée / percussion sur un `ObjetPhysique` (V2.3 — 18c).
    Impulsion,
    /// Sortie : ancrage / liaison physique d'un `ObjetPhysique` (V2.3 — 18c).
    Liaison,
    /// Sortie : bande spectrale vocale continue 0 dans `[0 ; 1]` (V2.4 — 18d).
    VocalBande0,
    /// Sortie : bande spectrale vocale continue 1 dans `[0 ; 1]` (V2.4 — 18d).
    VocalBande1,
    /// Sortie : bande spectrale vocale continue 2 dans `[0 ; 1]` (V2.4 — 18d).
    VocalBande2,
    /// Neurone caché d'identifiant `id`.
    Cache { id: u32 },
}

/// Nombre maximal de neurones cachés neuromodulateurs internes par génome (V2.1).
pub const MODULATEURS_INTERNES_MAX: usize = 2;

/// Règle de plasticité synaptique locale attachée à un câble identifié par
/// `(source, cible)` dans le génome (V2.1 — Étape 18a).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ReglePlasticiteCable {
    pub source: RefNeurone,
    pub cible: RefNeurone,
    pub plasticite: PlasticiteLocale,
}

/// Un câble du génome.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CableGene {
    pub source: RefNeurone,
    pub cible: RefNeurone,
    pub poids: f32,
    pub actif: bool,
}

/// Traits morphologiques héritables (aspect 3D, plan d'organisation, bouche,
/// peau et motifs) — sans effet sur la physique ni sur les empreintes
/// historiques (point 1 : diversité visuelle héritable + dérivée des gènes).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Morphologie {
    /// Faux tant que le génome provient d'un fichier antérieur sans morphologie
    /// explicite (dans ce cas, `Morphologie::resolue` la dérive de façon
    /// déterministe depuis la lignée et les gènes physiques).
    pub personnalisee: bool,
    /// Nombre de paires de pattes (`0` = rampant/serpent, `1` = bipède,
    /// `2` = quadrupède, `3` = hexapode/insecte, `4` = arachnide).
    pub paires_pattes: u8,
    /// Corpulence dans `[0 ; 1]` (`0` = lourd/trapu, `0,5` = équilibré, `1` = svelte/fin).
    pub elancement: f32,
    /// Longueur du cou dans `[0 ; 1]` (`0` = tête soudée au corps, `1` = long cou).
    pub longueur_cou: f32,
    /// Longueur de la queue dans `[0 ; 1]` (`0` = sans queue, `1` = longue queue/fouet).
    pub longueur_queue: f32,
    /// Segmentation / aspect squelettique dans `[0 ; 1]` (`0` = lisse, `1` = segments & côtes marqués).
    pub segmentation: f32,
    /// Organe buccal : `0` = museau/bouche, `1` = bec, `2` = mandibules/pinces, `3` = ventouse/trompe.
    pub type_bouche: u8,
    /// Teinte de peau propre à la lignée dans `[0 ; 1]`.
    pub teinte: f32,
    /// Motif dorsal : `0` = uni, `1` = bande dorsale, `2` = rayures, `3` = taches/bicolore.
    pub motif: u8,
}

impl Default for Morphologie {
    fn default() -> Self {
        Self {
            personnalisee: false,
            paires_pattes: 2,
            elancement: 0.5,
            longueur_cou: 0.25,
            longueur_queue: 0.5,
            segmentation: 0.2,
            type_bouche: 0,
            teinte: 0.5,
            motif: 0,
        }
    }
}

impl Morphologie {
    /// Renvoie une morphologie prête pour le rendu 3D : si `self.personnalisee`
    /// est vrai, renvoie `self` ; sinon, dérive de façon 100 % déterministe une
    /// morphologie riche et cohérente à partir de la lignée (`fondateur`), du
    /// biome d'origine et des gènes physiques du génome (utile pour les
    /// populations sauvegardées antérieures).
    pub fn resolue(&self, fondateur: u64, ilot_origine: u16, g: &Genome) -> Self {
        if self.personnalisee {
            return *self;
        }
        let h0 = hash_morph(fondateur, u64::from(ilot_origine) ^ 0xA511_E9B3);
        let h1 = hash_morph(h0, 1);
        let h2 = hash_morph(h0, 2);
        let h3 = hash_morph(h0, 3);
        let h4 = hash_morph(h0, 4);
        let u = |h: u64| ((h >> 40) as f32) / ((1u64 << 24) as f32);

        let est_carn = g.machoire.is_some() && g.regime >= 0.5;
        let force_n =
            ((g.paire_deplaceurs.force - FORCE_MIN) / (FORCE_MAX - FORCE_MIN)).clamp(0.0, 1.0);
        // Paires de pattes (0..=4) : influencées par la lignée et le blindage/aquatique.
        let paires_pattes = if g.carapace > 0.45 {
            if (h0 & 1) == 0 { 2 } else { 3 }
        } else {
            let r = (h0 % 100) as u8;
            if r < 14 {
                0 // rampant / serpent
            } else if r < 34 {
                1 // bipède / sauteur
            } else if r < 66 {
                2 // quadrupède
            } else if r < 86 {
                3 // hexapode / insecte
            } else {
                4 // arachnide / mille-pattes
            }
        };
        let elancement =
            (0.20 + 0.65 * u(h1) + 0.20 * force_n - 0.35 * g.carapace).clamp(0.05, 1.0);
        let longueur_cou = if paires_pattes == 0 {
            0.10 + 0.25 * u(h2)
        } else if paires_pattes == 1 {
            0.35 + 0.60 * u(h2)
        } else {
            u(h2) * (1.0 - 0.5 * g.carapace)
        }
        .clamp(0.0, 1.0);
        let longueur_queue = if paires_pattes == 1 {
            // Les bipèdes ont souvent une queue balancier.
            (0.45 + 0.55 * u(h3)).clamp(0.0, 1.0)
        } else if (h3 & 7) == 0 {
            0.0 // ~12 % sans queue (grenouille / crabe / scarabée)
        } else {
            u(h3)
        };
        let segmentation = if paires_pattes >= 3 || paires_pattes == 0 {
            (0.45 + 0.55 * u(h4)).clamp(0.0, 1.0)
        } else {
            (u(h4) * 0.85).clamp(0.0, 1.0)
        };
        let type_bouche = if est_carn {
            if (h1 & 3) == 0 { 1 } else { 2 } // mandibules ou bec rapace
        } else if g.aquatique > 0.35 && (h1 & 1) == 0 {
            3 // ventouse / trompe chez les brouteurs d'algues
        } else {
            ((h1 >> 8) % 4) as u8
        };
        let teinte = u(hash_morph(h0, 5));
        let motif = ((h2 >> 16) % 4) as u8;
        Self {
            personnalisee: true,
            paires_pattes,
            elancement,
            longueur_cou,
            longueur_queue,
            segmentation,
            type_bouche,
            teinte,
            motif,
        }
    }

    /// Résumé lisible en français pour l'inspecteur Unity.
    pub fn resume_fr(&self, aquatique: f32) -> String {
        let loco = if aquatique > 0.75 {
            "Nageur"
        } else {
            match self.paires_pattes {
                0 => "Rampant",
                1 => "Bipède",
                2 => "Quadrupède",
                3 => "Hexapode",
                _ => "Arachnide",
            }
        };
        let corps = if self.segmentation > 0.65 && self.elancement > 0.55 {
            "Squelettique"
        } else if self.elancement > 0.68 {
            "Svelte"
        } else if self.elancement < 0.32 {
            "Trapu"
        } else if self.segmentation > 0.60 {
            "Segmenté"
        } else {
            "Équilibré"
        };
        let bouche = match self.type_bouche {
            1 => "Bec",
            2 => "Mandibules",
            3 => "Ventouse",
            _ => "Museau",
        };
        let queue = if self.longueur_queue < 0.12 {
            "Sans queue"
        } else if self.longueur_queue > 0.72 {
            "Longue queue"
        } else {
            "Queue"
        };
        let motif = match self.motif {
            1 => "Bande",
            2 => "Rayé",
            3 => "Tacheté",
            _ => "Uni",
        };
        format!("{loco} · {corps} · {bouche} · {queue} · {motif}")
    }
}

fn hash_morph(a: u64, b: u64) -> u64 {
    let mut x = a.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ b.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Le génome d'une créature.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Genome {
    /// Version du format (`VERSION_GENOME`).
    pub version: u32,
    pub rayon: f32,
    /// De 1 à 3 paires d'yeux, dans l'ordre des entrées du cerveau.
    pub paires_yeux: Vec<PaireYeux>,
    pub paire_deplaceurs: PaireDeplaceurs,
    /// Biais des sorties : déplaceur gauche, puis droit.
    pub biais_sorties: [f32; 2],
    pub neurones_caches: Vec<NeuroneCache>,
    pub cables: Vec<CableGene>,
    /// Prochain identifiant libre (paires, neurones cachés).
    pub prochain_id: u32,
    /// Mâchoire (étape 5b) : absente par défaut, et dans un génome en
    /// version 1.
    #[serde(default)]
    pub machoire: Option<Machoire>,
    /// Régime (étape 5b) : 0 = herbivore pur, 1 = carnivore pur. 0 par
    /// défaut, et dans un génome en version 1.
    #[serde(default)]
    pub regime: f32,
    /// Vision nocturne (étape 8b.1) dans `[0 ; 1]` : 0 = purement diurne
    /// (yeux économiques), 1 = voit autant la nuit que le jour (yeux plus
    /// coûteux). 0 par défaut (rétrocompatible).
    #[serde(default)]
    pub vision_nocturne: f32,
    /// Plasticité associative DeltaNet (étape 8b.3a) dans `[0 ; 1]` : 0 = pas
    /// d'apprentissage gustatif (gratuit), 1 = apprentissage *one-shot* rapide
    /// des fruits riches et baies toxiques (coût métabolique continu).
    #[serde(default)]
    pub plasticite_delta: f32,
    /// Carapace défensive (étape 8b.3b) dans `[0 ; 1]` : 0 = agile et léger,
    /// 1 = fortement blindé contre les morsures mais plus lourd et coûteux.
    #[serde(default)]
    pub carapace: f32,
    /// Biais de la sortie `Cri` (étape 8b.3b ; `0.0` par défaut = silencieux).
    #[serde(default)]
    pub biais_cri: f32,
    /// Biais de la sortie `Niche` (étape 12 ; `0.0` par défaut = neutre).
    #[serde(default)]
    pub biais_niche: f32,
    /// Biais de la sortie vocale libre `SignalA` (étape 13 ; `0.0` par défaut = silence).
    #[serde(default)]
    pub biais_signal_a: f32,
    /// Biais de la sortie vocale libre `SignalB` (étape 13 ; `0.0` par défaut = silence).
    #[serde(default)]
    pub biais_signal_b: f32,
    /// Biais de la sortie de manipulation d'outil `ActionOutil` (étape 17c ; `0.0` par défaut).
    #[serde(default)]
    pub biais_outil: f32,
    /// Spécialisation aquatique (étape 8b.3c) dans `[0 ; 1]` : `0` = terrestre
    /// pur (bloqué par l'eau), `0,5` = amphibie (terre et eau), `1` = aquatique
    /// pur (nage rapide, bloqué sur terre). `0.0` par défaut.
    #[serde(default)]
    pub aquatique: f32,
    /// Aptitude au vol 3D (étape 9a) dans `[0 ; 1]` : `< seuil_vol` = non volant,
    /// `≥ seuil_vol` = oiseau/rapace capable de décoller et franchir montagnes et lacs.
    #[serde(default)]
    pub vol: f32,
    /// Camouflage & embuscade (étape 10b) dans `[0 ; 1]` : `0` = visible et
    /// économique, `1` = mimétique à l'arrêt/approche lente avec bonus d'embuscade.
    #[serde(default)]
    pub camouflage: f32,
    /// Venin offensif et défensif (étape 10c) dans `[0 ; 1]` : `0` = non
    /// venimeux, `1` = forte charge toxique en morsure et défense chimique.
    #[serde(default)]
    pub venin: f32,
    /// Plasticité synaptique hebbienne neuromodulée (étape 11) dans `[0 ; 1]` :
    /// `0` = poids CTRNN figés à la naissance, `1` = apprentissage maximal en vie.
    #[serde(default)]
    pub plasticite_hebb: f32,
    /// Capacité d'encodage de la mémoire sociale individuelle (étape 17b —
    /// Palier 2) dans `[0 ; 1]` : `0` = pas de mémoire sociale, `1` = encodage
    /// complet (soumis à `cout_memoire_sociale`).
    #[serde(default)]
    pub memoire_sociale: f32,
    /// Traits morphologiques héritables (aspect 3D, pattes/bipédie/rampant,
    /// cou, queue, bouche, peau et motifs). Sans effet sur la physique.
    #[serde(default)]
    pub morphologie: Morphologie,
    /// Règles de plasticité synaptique locale hétérogène (V2.1 — Étape 18a) :
    /// liste triée par `(source, cible)` des seuls câbles plastiques (`eta > 0`).
    /// Vide pour tous les génomes V1 (rétrocompatibilité JSON totale).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub regles_plasticite: Vec<ReglePlasticiteCable>,
    /// Identifiants triés des neurones cachés agissant comme neuromodulateurs
    /// internes (V2.1 — Étape 18a, au plus `MODULATEURS_INTERNES_MAX`). Vide en V1.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modulateurs_internes: Vec<u32>,
    /// Capacité évolutive de la mémoire rapide interne (*Fast Weights*, V2.2 —
    /// Étape 18b) dans `[0 ; 1]` (`0` = inactif, `1` = `capacite_max` emplacements).
    #[serde(default)]
    pub capacite_memoire_rapide: f32,
    /// Biais de la sortie `MemoirePorte` (V2.2 — Étape 18b ; `0.0` par défaut).
    #[serde(default)]
    pub biais_memoire_porte: f32,
    /// Biais de la sortie `MemoireValEcrire0` (V2.2 — Étape 18b ; `0.0` par défaut).
    #[serde(default)]
    pub biais_memoire_val0: f32,
    /// Biais de la sortie `MemoireValEcrire1` (V2.2 — Étape 18b ; `0.0` par défaut).
    #[serde(default)]
    pub biais_memoire_val1: f32,
    /// Biais de la sortie `Prehension` (V2.3 — Étape 18c ; `0.0` par défaut).
    #[serde(default)]
    pub biais_prehension: f32,
    /// Biais de la sortie `Impulsion` (V2.3 — Étape 18c ; `0.0` par défaut).
    #[serde(default)]
    pub biais_impulsion: f32,
    /// Biais de la sortie `Liaison` (V2.3 — Étape 18c ; `0.0` par défaut).
    #[serde(default)]
    pub biais_liaison: f32,
    /// Biais des 3 bandes vocales continues `VocalBande0..2` (V2.4 — Étape 18d).
    #[serde(default)]
    pub biais_vocal: [f32; 3],
    /// Appartenance optionnelle `(id_neurone_cache, module_id)` pour la modularité
    /// cérébrale protégée (V2.4 — Étape 18d ; vide en V1–18c).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modules_caches: Vec<(u32, u16)>,
    /// Multiplicateur évolutif de taux de mutation par module (`[0,05 ; 2,0]`,
    /// indexé par `module_id − 1`, V2.4 — Étape 18d ; vide en V1–18c).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub taux_mutation_modules: Vec<f32>,
}

/// Drapeaux de modules cérébraux actifs pour la construction du graphe neuronal
/// (évite la multiplication d'arguments booléens sur les incréments V2).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OptionsCerveau {
    pub nombre_canaux: usize,
    pub nb_internes_vie: usize,
    pub avec_cri: bool,
    pub avec_niche: bool,
    pub avec_culture: bool,
    pub avec_stereo: bool,
    pub avec_spectre_vocal: bool,
    pub avec_observation: bool,
    pub avec_memoire_sociale: bool,
    pub avec_memoire_sociale_stereo: bool,
    pub avec_outils: bool,
    pub avec_outils_stereo: bool,
    pub avec_memoire_rapide: bool,
    pub avec_objets_physiques: bool,
    pub recurrent: bool,
}

impl OptionsCerveau {
    /// Toutes les options activées (utilisé par `Genome::valider`).
    pub fn complet() -> Self {
        Self {
            nombre_canaux: CANAUX_SOCIAUX.len(),
            nb_internes_vie: EtatInterne::TOUS.len(),
            avec_cri: true,
            avec_niche: true,
            avec_culture: true,
            avec_stereo: true,
            avec_spectre_vocal: true,
            avec_observation: true,
            avec_memoire_sociale: true,
            avec_memoire_sociale_stereo: true,
            avec_outils: true,
            avec_outils_stereo: true,
            avec_memoire_rapide: true,
            avec_objets_physiques: true,
            recurrent: true,
        }
    }
}

/// Ce que donne un génome : le corps, le cerveau, et les grandeurs qui en
/// découlent (Etape-5a §3.3). Les références sont celles de `[creatures]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Phenotype {
    pub plan: PlanCorps,
    pub cerveau: Cerveau,
    pub rayon: f32,
    /// `masse × (rayon / rayon_ref)²`.
    pub masse: f32,
    /// `energie_corps × (rayon / rayon_ref)²`.
    pub energie_corps: Energie,
    /// Métabolisme, par seconde : `cout_base × (rayon / rayon_ref)²`.
    pub cout_corps: f32,
    /// Somme sur les yeux, par seconde :
    /// `cout_oeil × (portee / portee_ref) × (demi_angle / demi_angle_ref)`,
    /// multiplié, avec la prédation, par `1 + cout_canal × (canaux − 1)`.
    pub cout_yeux: f32,
    /// Métabolisme de la mâchoire, par seconde : `cout_machoire × taille`
    /// avec la prédation ; 0 sans mâchoire ou sans prédation.
    pub cout_machoire: f32,
}

/// Génome refusé (bornes, références, cycle, version).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ErreurGenome(pub String);

impl std::fmt::Display for ErreurGenome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ErreurGenome {}

impl Genome {
    /// Corps de l'étape 3 (une paire d'yeux, une paire de déplaceurs, aux
    /// valeurs de `[creatures]`), sans câble, biais nuls.
    fn corps_de_reference(c: &ConfigCreatures) -> Self {
        Self {
            version: VERSION_GENOME,
            rayon: c.rayon,
            paires_yeux: vec![PaireYeux {
                id: 1,
                angle: c.angle_oeil,
                demi_angle: c.demi_angle_oeil,
                portee: c.portee_oeil,
            }],
            paire_deplaceurs: PaireDeplaceurs { id: 2, force: 1.0 },
            biais_sorties: [0.0, 0.0],
            neurones_caches: Vec::new(),
            cables: Vec::new(),
            prochain_id: 3,
            machoire: None,
            regime: 0.0,
            vision_nocturne: 0.0,
            plasticite_delta: 0.0,
            carapace: 0.0,
            biais_cri: 0.0,
            biais_niche: 0.0,
            biais_signal_a: 0.0,
            biais_signal_b: 0.0,
            biais_outil: 0.0,
            aquatique: 0.0,
            vol: 0.0,
            camouflage: 0.0,
            venin: 0.0,
            plasticite_hebb: 0.0,
            memoire_sociale: 0.0,
            morphologie: Morphologie::default(),
            regles_plasticite: Vec::new(),
            modulateurs_internes: Vec::new(),
            capacite_memoire_rapide: 0.0,
            biais_memoire_porte: 0.0,
            biais_memoire_val0: 0.0,
            biais_memoire_val1: 0.0,
            biais_prehension: 0.0,
            biais_impulsion: 0.0,
            biais_liaison: 0.0,
            biais_vocal: [0.0; 3],
            modules_caches: Vec::new(),
            taux_mutation_modules: Vec::new(),
        }
    }

    /// La créature Braitenberg de l'étape 3 écrite comme un génome : câblage
    /// croisé (œil gauche → déplaceur droit, œil droit → déplaceur gauche),
    /// poids 1, biais 0,3.
    pub fn braitenberg(c: &ConfigCreatures) -> Self {
        let mut g = Self::corps_de_reference(c);
        for (oeil, deplaceur) in [(Cote::Gauche, Cote::Droite), (Cote::Droite, Cote::Gauche)] {
            g.cables.push(CableGene {
                source: RefNeurone::Entree {
                    paire: 1,
                    cote: oeil,
                    canal: 0,
                },
                cible: RefNeurone::Sortie { cote: deplaceur },
                poids: crate::cerveau::POIDS_BRAITENBERG,
                actif: true,
            });
        }
        g.biais_sorties = [crate::cerveau::BIAIS_BRAITENBERG; 2];
        g
    }

    /// Corps de l'étape 3, sans câble, biais nuls : la créature ne bouge pas.
    pub fn immobile(c: &ConfigCreatures) -> Self {
        Self::corps_de_reference(c)
    }

    /// Génome de départ de l'évolution (Etape-5a §3.5) : corps de l'étape
    /// 3, **aucun câble**, biais des sorties tirés dans `[0, 0,5]` avec le
    /// générateur de la créature.
    pub fn depart(c: &ConfigCreatures, generateur: &mut Generateur) -> Self {
        let mut g = Self::corps_de_reference(c);
        for biais in g.biais_sorties.iter_mut() {
            *biais = generateur.random::<f32>() * BIAIS_DEPART_MAX;
        }
        g
    }

    /// Génome d'une créature de l'étape 3 selon le type de cerveau
    /// (`hasard` : corps sans câble, les commandes viennent du pilote).
    pub fn pour_type(type_cerveau: TypeCerveau, c: &ConfigCreatures) -> Self {
        match type_cerveau {
            TypeCerveau::Braitenberg => Self::braitenberg(c),
            TypeCerveau::Hasard | TypeCerveau::Immobile => Self::immobile(c),
        }
    }

    /// Identifiant de module d'un neurone caché (`0` = non rattaché, V2.4).
    pub fn module_du_cache(&self, id: u32) -> u16 {
        self.modules_caches
            .iter()
            .find(|&&(nid, _)| nid == id)
            .map_or(0, |&(_, m)| m)
    }

    /// Facteur multiplicatif de mutation pour un neurone caché (`1,0` en V1–18c).
    pub fn facteur_mutation_cache(&self, id: u32) -> f32 {
        let m = self.module_du_cache(id);
        if m == 0 {
            1.0
        } else {
            self.taux_mutation_modules
                .get((m - 1) as usize)
                .copied()
                .unwrap_or(1.0)
                .clamp(0.05, 2.0)
        }
    }

    /// Facteur multiplicatif de mutation pour un câble (min des modules incidents,
    /// `1,0` si la modularité protégée n'est pas active sur ce génome).
    pub fn facteur_mutation_cable(&self, cable: &CableGene) -> f32 {
        if self.taux_mutation_modules.is_empty() {
            return 1.0;
        }
        let fs = match cable.source {
            RefNeurone::Cache { id } => self.facteur_mutation_cache(id),
            _ => 1.0,
        };
        let fc = match cable.cible {
            RefNeurone::Cache { id } => self.facteur_mutation_cache(id),
            _ => 1.0,
        };
        fs.min(fc)
    }

    /// Réserve un identifiant neuf (paire d'organes ou neurone caché).
    pub fn nouvel_identifiant(&mut self) -> u32 {
        let id = self.prochain_id;
        self.prochain_id += 1;
        id
    }

    /// Nombre d'yeux (deux par paire).
    pub fn nombre_yeux(&self) -> usize {
        2 * self.paires_yeux.len()
    }

    /// Nombre de neurones d'entrée dans un monde à `nombre_canaux` canaux
    /// (un par œil et par canal, sans entrées internes).
    pub fn nombre_entrees(&self, nombre_canaux: usize) -> usize {
        self.nombre_yeux() * nombre_canaux
    }

    /// Nombre total de neurones d'entrée (yeux + `nb_internes` entrées
    /// internes de l'étape 7a).
    pub fn nombre_entrees_avec_internes(&self, nombre_canaux: usize, nb_internes: usize) -> usize {
        self.nombre_yeux() * nombre_canaux + nb_internes
    }

    /// Nombre de câbles actifs.
    pub fn nombre_cables_actifs(&self) -> usize {
        self.cables.iter().filter(|c| c.actif).count()
    }

    /// Numéro, dans le cerveau du phénotype (monde à `nombre_canaux`
    /// canaux, sans entrées internes), du neurone référencé (`None` s'il
    /// n'existe pas).
    pub fn numero(&self, r: RefNeurone, nombre_canaux: usize) -> Option<usize> {
        self.numero_avec(r, nombre_canaux, 0, 2, |id| {
            self.neurones_caches.iter().position(|n| n.id == id)
        })
    }

    /// Comme [`Genome::numero`], avec toutes les couches d'entrées/sorties
    /// (`vie_interieure`, `[social]`, `[niche]`, `[culture]`).
    #[allow(clippy::too_many_arguments)]
    fn numero_avec_outils(
        &self,
        r: RefNeurone,
        nombre_canaux: usize,
        nb_internes_vie: usize,
        avec_cri: bool,
        avec_niche: bool,
        avec_culture: bool,
        avec_stereo: bool,
        avec_memoire_sociale: bool,
        avec_memoire_sociale_stereo: bool,
        avec_outils: bool,
        avec_outils_stereo: bool,
        rang_cache: impl Fn(u32) -> Option<usize>,
    ) -> Option<usize> {
        self.numero_avec_memoire_rapide(
            r,
            nombre_canaux,
            nb_internes_vie,
            avec_cri,
            avec_niche,
            avec_culture,
            avec_stereo,
            avec_memoire_sociale,
            avec_memoire_sociale_stereo,
            avec_outils,
            avec_outils_stereo,
            false,
            rang_cache,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn numero_avec_memoire_rapide(
        &self,
        r: RefNeurone,
        nombre_canaux: usize,
        nb_internes_vie: usize,
        avec_cri: bool,
        avec_niche: bool,
        avec_culture: bool,
        avec_stereo: bool,
        avec_memoire_sociale: bool,
        avec_memoire_sociale_stereo: bool,
        avec_outils: bool,
        avec_outils_stereo: bool,
        avec_memoire_rapide: bool,
        rang_cache: impl Fn(u32) -> Option<usize>,
    ) -> Option<usize> {
        self.numero_avec_options(
            r,
            OptionsCerveau {
                nombre_canaux,
                nb_internes_vie,
                avec_cri,
                avec_niche,
                avec_culture,
                avec_stereo,
                avec_spectre_vocal: false,
                avec_observation: false,
                avec_memoire_sociale,
                avec_memoire_sociale_stereo,
                avec_outils,
                avec_outils_stereo,
                avec_memoire_rapide,
                avec_objets_physiques: false,
                recurrent: false,
            },
            rang_cache,
        )
    }

    fn numero_avec_options(
        &self,
        r: RefNeurone,
        opt: OptionsCerveau,
        rang_cache: impl Fn(u32) -> Option<usize>,
    ) -> Option<usize> {
        let entrees_yeux = self.nombre_yeux() * opt.nombre_canaux;
        let nb_niche = if opt.avec_niche { 3 } else { 0 };
        let stereo = opt.avec_culture && opt.avec_stereo;
        let spectre_vocal = opt.avec_culture && opt.avec_spectre_vocal;
        let observation = opt.avec_culture && opt.avec_observation;
        let mem_soc_stereo = opt.avec_memoire_sociale && opt.avec_memoire_sociale_stereo;
        let outils_stereo = opt.avec_outils && opt.avec_outils_stereo;
        let nb_culture_base = if stereo {
            7
        } else if opt.avec_culture {
            3
        } else {
            0
        };
        let nb_spectre = if spectre_vocal { 6 } else { 0 };
        let nb_obs = if observation { 4 } else { 0 };
        let nb_culture = nb_culture_base + nb_spectre + nb_obs;
        let nb_mem_soc = if mem_soc_stereo {
            4
        } else if opt.avec_memoire_sociale {
            2
        } else {
            0
        };
        let nb_outils = if outils_stereo {
            7
        } else if opt.avec_outils {
            3
        } else {
            0
        };
        let nb_mem_rap = if opt.avec_memoire_rapide { 9 } else { 0 };
        let nb_obj_phys = if opt.avec_objets_physiques { 8 } else { 0 };
        let nb_internes = opt.nb_internes_vie
            + nb_niche
            + nb_culture
            + nb_mem_soc
            + nb_outils
            + nb_mem_rap
            + nb_obj_phys;
        let entrees = entrees_yeux + nb_internes;
        let nb_culture_out = if opt.avec_culture {
            2 + if spectre_vocal { 3 } else { 0 }
        } else {
            0
        };
        let nb_sorties = 2
            + usize::from(opt.avec_cri)
            + usize::from(opt.avec_niche)
            + nb_culture_out
            + usize::from(opt.avec_outils)
            + if opt.avec_memoire_rapide { 3 } else { 0 }
            + if opt.avec_objets_physiques { 3 } else { 0 };
        let base_culture_in = entrees_yeux + opt.nb_internes_vie + nb_niche;
        let base_spectre_in = base_culture_in + nb_culture_base;
        let base_obs_in = base_spectre_in + nb_spectre;
        let base_mem_soc_in = base_culture_in + nb_culture;
        let base_outils_in = base_mem_soc_in + nb_mem_soc;
        let base_mem_rap_in = base_outils_in + nb_outils;
        let base_obj_phys_in = base_mem_rap_in + nb_mem_rap;
        let base_culture_out =
            entrees + 2 + usize::from(opt.avec_cri) + usize::from(opt.avec_niche);
        let base_outils_out = base_culture_out + nb_culture_out;
        let base_mem_rap_out = base_outils_out + usize::from(opt.avec_outils);
        let base_obj_phys_out = base_mem_rap_out + if opt.avec_memoire_rapide { 3 } else { 0 };
        match r {
            RefNeurone::Entree { paire, cote, canal } => {
                let rang = self.paires_yeux.iter().position(|p| p.id == paire)?;
                ((canal as usize) < opt.nombre_canaux).then(|| {
                    numero_entree(2 * rang + cote.rang(), canal as usize, opt.nombre_canaux)
                })
            }
            RefNeurone::Interne { etat } => match etat {
                EtatInterne::Faim => (0 < opt.nb_internes_vie).then_some(entrees_yeux),
                EtatInterne::Peur => (1 < opt.nb_internes_vie).then_some(entrees_yeux + 1),
                EtatInterne::Fatigue => (2 < opt.nb_internes_vie).then_some(entrees_yeux + 2),
                EtatInterne::Transport => {
                    opt.avec_niche.then_some(entrees_yeux + opt.nb_internes_vie)
                }
                EtatInterne::AbriNid => opt
                    .avec_niche
                    .then_some(entrees_yeux + opt.nb_internes_vie + 1),
                EtatInterne::CapNid => opt
                    .avec_niche
                    .then_some(entrees_yeux + opt.nb_internes_vie + 2),
                EtatInterne::EcouteA => opt.avec_culture.then_some(base_culture_in),
                EtatInterne::EcouteB => opt.avec_culture.then_some(base_culture_in + 1),
                EtatInterne::CapSignal => opt.avec_culture.then_some(base_culture_in + 2),
                EtatInterne::EcouteAGauche => stereo.then_some(base_culture_in + 3),
                EtatInterne::EcouteADroite => stereo.then_some(base_culture_in + 4),
                EtatInterne::EcouteBGauche => stereo.then_some(base_culture_in + 5),
                EtatInterne::EcouteBDroite => stereo.then_some(base_culture_in + 6),
                EtatInterne::ReputationProche => {
                    opt.avec_memoire_sociale.then_some(base_mem_soc_in)
                }
                EtatInterne::FamiliariteProche => {
                    opt.avec_memoire_sociale.then_some(base_mem_soc_in + 1)
                }
                EtatInterne::ReputationGauche => mem_soc_stereo.then_some(base_mem_soc_in + 2),
                EtatInterne::ReputationDroite => mem_soc_stereo.then_some(base_mem_soc_in + 3),
                EtatInterne::PorteOutil => opt.avec_outils.then_some(base_outils_in),
                EtatInterne::CapOutil => opt.avec_outils.then_some(base_outils_in + 1),
                EtatInterne::CapCoque => opt.avec_outils.then_some(base_outils_in + 2),
                EtatInterne::OutilGauche => outils_stereo.then_some(base_outils_in + 3),
                EtatInterne::OutilDroite => outils_stereo.then_some(base_outils_in + 4),
                EtatInterne::CoqueGauche => outils_stereo.then_some(base_outils_in + 5),
                EtatInterne::CoqueDroite => outils_stereo.then_some(base_outils_in + 6),
                EtatInterne::SignatureProche0 => opt.avec_memoire_rapide.then_some(base_mem_rap_in),
                EtatInterne::SignatureProche1 => {
                    opt.avec_memoire_rapide.then_some(base_mem_rap_in + 1)
                }
                EtatInterne::SignatureProche2 => {
                    opt.avec_memoire_rapide.then_some(base_mem_rap_in + 2)
                }
                EtatInterne::MemoireVal0 => opt.avec_memoire_rapide.then_some(base_mem_rap_in + 3),
                EtatInterne::MemoireVal1 => opt.avec_memoire_rapide.then_some(base_mem_rap_in + 4),
                EtatInterne::MemoireConfiance => {
                    opt.avec_memoire_rapide.then_some(base_mem_rap_in + 5)
                }
                EtatInterne::MemoireGauche => {
                    opt.avec_memoire_rapide.then_some(base_mem_rap_in + 6)
                }
                EtatInterne::MemoireDroite => {
                    opt.avec_memoire_rapide.then_some(base_mem_rap_in + 7)
                }
                EtatInterne::ValenceInterne => {
                    opt.avec_memoire_rapide.then_some(base_mem_rap_in + 8)
                }
                EtatInterne::ObjPhysGauche => opt.avec_objets_physiques.then_some(base_obj_phys_in),
                EtatInterne::ObjPhysDroite => {
                    opt.avec_objets_physiques.then_some(base_obj_phys_in + 1)
                }
                EtatInterne::ObjLourdGauche => {
                    opt.avec_objets_physiques.then_some(base_obj_phys_in + 2)
                }
                EtatInterne::ObjLourdDroite => {
                    opt.avec_objets_physiques.then_some(base_obj_phys_in + 3)
                }
                EtatInterne::PorteObjPhys => {
                    opt.avec_objets_physiques.then_some(base_obj_phys_in + 4)
                }
                EtatInterne::ObjPropMasse => {
                    opt.avec_objets_physiques.then_some(base_obj_phys_in + 5)
                }
                EtatInterne::ObjPropDurete => {
                    opt.avec_objets_physiques.then_some(base_obj_phys_in + 6)
                }
                EtatInterne::ObjPropEnergie => {
                    opt.avec_objets_physiques.then_some(base_obj_phys_in + 7)
                }
                EtatInterne::VocalBande0Gauche => spectre_vocal.then_some(base_spectre_in),
                EtatInterne::VocalBande0Droite => spectre_vocal.then_some(base_spectre_in + 1),
                EtatInterne::VocalBande1Gauche => spectre_vocal.then_some(base_spectre_in + 2),
                EtatInterne::VocalBande1Droite => spectre_vocal.then_some(base_spectre_in + 3),
                EtatInterne::VocalBande2Gauche => spectre_vocal.then_some(base_spectre_in + 4),
                EtatInterne::VocalBande2Droite => spectre_vocal.then_some(base_spectre_in + 5),
                EtatInterne::ObsActionPortage => observation.then_some(base_obs_in),
                EtatInterne::ObsActionImpulsion => observation.then_some(base_obs_in + 1),
                EtatInterne::ObsActionVocale => observation.then_some(base_obs_in + 2),
                EtatInterne::ObsIssueValence => observation.then_some(base_obs_in + 3),
            },
            RefNeurone::Sortie { cote } => Some(entrees + cote.rang()),
            RefNeurone::Cri => opt.avec_cri.then_some(entrees + 2),
            RefNeurone::Niche => opt
                .avec_niche
                .then_some(entrees + 2 + usize::from(opt.avec_cri)),
            RefNeurone::SignalA => opt.avec_culture.then_some(base_culture_out),
            RefNeurone::SignalB => opt.avec_culture.then_some(base_culture_out + 1),
            RefNeurone::VocalBande0 => spectre_vocal.then_some(base_culture_out + 2),
            RefNeurone::VocalBande1 => spectre_vocal.then_some(base_culture_out + 3),
            RefNeurone::VocalBande2 => spectre_vocal.then_some(base_culture_out + 4),
            RefNeurone::ActionOutil => opt.avec_outils.then_some(base_outils_out),
            RefNeurone::MemoirePorte => opt.avec_memoire_rapide.then_some(base_mem_rap_out),
            RefNeurone::MemoireValEcrire0 => {
                opt.avec_memoire_rapide.then_some(base_mem_rap_out + 1)
            }
            RefNeurone::MemoireValEcrire1 => {
                opt.avec_memoire_rapide.then_some(base_mem_rap_out + 2)
            }
            RefNeurone::Prehension => opt.avec_objets_physiques.then_some(base_obj_phys_out),
            RefNeurone::Impulsion => opt.avec_objets_physiques.then_some(base_obj_phys_out + 1),
            RefNeurone::Liaison => opt.avec_objets_physiques.then_some(base_obj_phys_out + 2),
            RefNeurone::Cache { id } => Some(entrees + nb_sorties + rang_cache(id)?),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn numero_avec_social_mem(
        &self,
        r: RefNeurone,
        nombre_canaux: usize,
        nb_internes_vie: usize,
        avec_cri: bool,
        avec_niche: bool,
        avec_culture: bool,
        avec_stereo: bool,
        avec_memoire_sociale: bool,
        rang_cache: impl Fn(u32) -> Option<usize>,
    ) -> Option<usize> {
        self.numero_avec_outils(
            r,
            nombre_canaux,
            nb_internes_vie,
            avec_cri,
            avec_niche,
            avec_culture,
            avec_stereo,
            avec_memoire_sociale,
            false,
            false,
            false,
            rang_cache,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn numero_avec_culture_stereo(
        &self,
        r: RefNeurone,
        nombre_canaux: usize,
        nb_internes_vie: usize,
        avec_cri: bool,
        avec_niche: bool,
        avec_culture: bool,
        avec_stereo: bool,
        rang_cache: impl Fn(u32) -> Option<usize>,
    ) -> Option<usize> {
        self.numero_avec_social_mem(
            r,
            nombre_canaux,
            nb_internes_vie,
            avec_cri,
            avec_niche,
            avec_culture,
            avec_stereo,
            false,
            rang_cache,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn numero_avec_culture(
        &self,
        r: RefNeurone,
        nombre_canaux: usize,
        nb_internes_vie: usize,
        avec_cri: bool,
        avec_niche: bool,
        avec_culture: bool,
        rang_cache: impl Fn(u32) -> Option<usize>,
    ) -> Option<usize> {
        self.numero_avec_culture_stereo(
            r,
            nombre_canaux,
            nb_internes_vie,
            avec_cri,
            avec_niche,
            avec_culture,
            false,
            rang_cache,
        )
    }

    /// Comme [`Genome::numero`], avec `nb_internes` entrées internes,
    /// `nb_sorties` sorties (`2` par défaut, `3` avec `[social]`) et le
    /// rang d'un neurone caché donné par `rang_cache`.
    fn numero_avec(
        &self,
        r: RefNeurone,
        nombre_canaux: usize,
        nb_internes: usize,
        nb_sorties: usize,
        rang_cache: impl Fn(u32) -> Option<usize>,
    ) -> Option<usize> {
        self.numero_avec_culture(
            r,
            nombre_canaux,
            nb_internes,
            nb_sorties >= 3,
            false,
            false,
            rang_cache,
        )
    }

    /// Les références des neurones cachés, dans l'ordre du génome.
    pub fn caches(&self) -> Vec<RefNeurone> {
        self.neurones_caches
            .iter()
            .map(|n| RefNeurone::Cache { id: n.id })
            .collect()
    }

    /// Les références des deux neurones de sortie (déplaceur gauche, droit).
    pub fn sorties() -> [RefNeurone; 2] {
        Cote::TOUS.map(|cote| RefNeurone::Sortie { cote })
    }

    /// Prix du cerveau, par seconde : `cout_neurone` par neurone caché et
    /// `cout_cable` par câble actif.
    pub fn cout_cerveau(&self, cout_neurone: f32, cout_cable: f32) -> f32 {
        cout_neurone * self.neurones_caches.len() as f32
            + cout_cable * self.nombre_cables_actifs() as f32
    }

    /// Toutes les références de neurones d'entrée de ce génome, dans un
    /// monde à `nombre_canaux` canaux (sans entrées internes).
    pub fn entrees(&self, nombre_canaux: usize) -> Vec<RefNeurone> {
        self.entrees_avec_internes(nombre_canaux, 0)
    }

    /// Toutes les références de neurones d'entrée (yeux + vie intérieure 7a +
    /// niche 12 + communication multi-canaux 13 + audition stéréo 14e +
    /// mémoire sociale individuelle 17b).
    /// Toutes les références de neurones d'entrée incluant `[outils]` (étape 17c).
    #[allow(clippy::too_many_arguments)]
    pub fn entrees_avec_internes_outils(
        &self,
        nombre_canaux: usize,
        nb_internes_vie: usize,
        avec_niche: bool,
        avec_culture: bool,
        avec_stereo: bool,
        avec_memoire_sociale: bool,
        avec_memoire_sociale_stereo: bool,
        avec_outils: bool,
        avec_outils_stereo: bool,
    ) -> Vec<RefNeurone> {
        self.entrees_avec_internes_memoire_rapide(
            nombre_canaux,
            nb_internes_vie,
            avec_niche,
            avec_culture,
            avec_stereo,
            avec_memoire_sociale,
            avec_memoire_sociale_stereo,
            avec_outils,
            avec_outils_stereo,
            false,
        )
    }

    /// Toutes les références de neurones d'entrée incluant `[memoire_rapide]` (V2.2 — 18b).
    #[allow(clippy::too_many_arguments)]
    pub fn entrees_avec_internes_memoire_rapide(
        &self,
        nombre_canaux: usize,
        nb_internes_vie: usize,
        avec_niche: bool,
        avec_culture: bool,
        avec_stereo: bool,
        avec_memoire_sociale: bool,
        avec_memoire_sociale_stereo: bool,
        avec_outils: bool,
        avec_outils_stereo: bool,
        avec_memoire_rapide: bool,
    ) -> Vec<RefNeurone> {
        let stereo = avec_culture && avec_stereo;
        let mem_soc_stereo = avec_memoire_sociale && avec_memoire_sociale_stereo;
        let outils_stereo = avec_outils && avec_outils_stereo;
        let nb_culture = if stereo {
            7
        } else if avec_culture {
            3
        } else {
            0
        };
        let nb_mem_soc = if mem_soc_stereo {
            4
        } else if avec_memoire_sociale {
            2
        } else {
            0
        };
        let nb_outils = if outils_stereo {
            7
        } else if avec_outils {
            3
        } else {
            0
        };
        let nb_mem_rap = if avec_memoire_rapide { 9 } else { 0 };
        let nb_internes = nb_internes_vie
            + if avec_niche { 3 } else { 0 }
            + nb_culture
            + nb_mem_soc
            + nb_outils
            + nb_mem_rap;
        let mut refs =
            Vec::with_capacity(self.nombre_entrees_avec_internes(nombre_canaux, nb_internes));
        for paire in &self.paires_yeux {
            for cote in Cote::TOUS {
                for canal in 0..nombre_canaux {
                    refs.push(RefNeurone::Entree {
                        paire: paire.id,
                        cote,
                        canal: canal as u8,
                    });
                }
            }
        }
        for etat in EtatInterne::TOUS.into_iter().take(nb_internes_vie) {
            refs.push(RefNeurone::Interne { etat });
        }
        if avec_niche {
            for etat in EtatInterne::TOUS_NICHE {
                refs.push(RefNeurone::Interne { etat });
            }
        }
        if avec_culture {
            for etat in EtatInterne::TOUS_CULTURE {
                refs.push(RefNeurone::Interne { etat });
            }
            if stereo {
                for etat in EtatInterne::TOUS_CULTURE_STEREO {
                    refs.push(RefNeurone::Interne { etat });
                }
            }
        }
        if avec_memoire_sociale {
            for etat in EtatInterne::TOUS_MEMOIRE_SOCIALE {
                refs.push(RefNeurone::Interne { etat });
            }
            if mem_soc_stereo {
                for etat in EtatInterne::TOUS_MEMOIRE_SOCIALE_STEREO {
                    refs.push(RefNeurone::Interne { etat });
                }
            }
        }
        if avec_outils {
            for etat in EtatInterne::TOUS_OUTILS {
                refs.push(RefNeurone::Interne { etat });
            }
            if outils_stereo {
                for etat in EtatInterne::TOUS_OUTILS_STEREO {
                    refs.push(RefNeurone::Interne { etat });
                }
            }
        }
        if avec_memoire_rapide {
            for etat in EtatInterne::TOUS_MEMOIRE_RAPIDE {
                refs.push(RefNeurone::Interne { etat });
            }
        }
        refs
    }

    /// Toutes les références de neurones d'entrée selon [`OptionsCerveau`].
    pub fn entrees_avec_options(&self, opt: OptionsCerveau) -> Vec<RefNeurone> {
        let mut refs = self.entrees_avec_internes_memoire_rapide(
            opt.nombre_canaux,
            opt.nb_internes_vie,
            opt.avec_niche,
            opt.avec_culture,
            opt.avec_stereo,
            opt.avec_memoire_sociale,
            opt.avec_memoire_sociale_stereo,
            opt.avec_outils,
            opt.avec_outils_stereo,
            opt.avec_memoire_rapide,
        );
        if opt.avec_objets_physiques {
            for etat in EtatInterne::TOUS_OBJETS_PHYSIQUES {
                refs.push(RefNeurone::Interne { etat });
            }
        }
        if opt.avec_culture && opt.avec_spectre_vocal {
            for etat in EtatInterne::TOUS_SPECTRE_VOCAL {
                refs.push(RefNeurone::Interne { etat });
            }
        }
        if opt.avec_culture && opt.avec_observation {
            for etat in EtatInterne::TOUS_OBSERVATION {
                refs.push(RefNeurone::Interne { etat });
            }
        }
        refs
    }

    pub fn entrees_avec_internes_social_mem(
        &self,
        nombre_canaux: usize,
        nb_internes_vie: usize,
        avec_niche: bool,
        avec_culture: bool,
        avec_stereo: bool,
        avec_memoire_sociale: bool,
    ) -> Vec<RefNeurone> {
        self.entrees_avec_internes_outils(
            nombre_canaux,
            nb_internes_vie,
            avec_niche,
            avec_culture,
            avec_stereo,
            avec_memoire_sociale,
            false,
            false,
            false,
        )
    }

    /// Toutes les références de neurones d'entrée (yeux + vie intérieure 7a +
    /// niche 12 + communication multi-canaux 13 + audition stéréo 14e).
    pub fn entrees_avec_internes_culture_stereo(
        &self,
        nombre_canaux: usize,
        nb_internes_vie: usize,
        avec_niche: bool,
        avec_culture: bool,
        avec_stereo: bool,
    ) -> Vec<RefNeurone> {
        self.entrees_avec_internes_social_mem(
            nombre_canaux,
            nb_internes_vie,
            avec_niche,
            avec_culture,
            avec_stereo,
            false,
        )
    }

    /// Toutes les références de neurones d'entrée (yeux + vie intérieure 7a +
    /// niche 12 + communication multi-canaux 13).
    pub fn entrees_avec_internes_culture(
        &self,
        nombre_canaux: usize,
        nb_internes_vie: usize,
        avec_niche: bool,
        avec_culture: bool,
    ) -> Vec<RefNeurone> {
        self.entrees_avec_internes_culture_stereo(
            nombre_canaux,
            nb_internes_vie,
            avec_niche,
            avec_culture,
            false,
        )
    }

    /// Toutes les références de neurones d'entrée (yeux + éventuelles entrées
    /// internes de l'étape 7a et de construction de niche de l'étape 12).
    pub fn entrees_avec_internes_niche(
        &self,
        nombre_canaux: usize,
        nb_internes_vie: usize,
        avec_niche: bool,
    ) -> Vec<RefNeurone> {
        self.entrees_avec_internes_culture(nombre_canaux, nb_internes_vie, avec_niche, false)
    }

    /// Toutes les références de neurones d'entrée (yeux + éventuelles entrées
    /// internes de l'étape 7a).
    pub fn entrees_avec_internes(
        &self,
        nombre_canaux: usize,
        nb_internes: usize,
    ) -> Vec<RefNeurone> {
        self.entrees_avec_internes_niche(nombre_canaux, nb_internes, false)
    }

    /// Le cerveau décrit par le génome, dans un monde à `nombre_canaux`
    /// canaux (sans vie intérieure).
    pub fn cerveau(&self, nombre_canaux: usize) -> Result<Cerveau, ErreurGenome> {
        self.cerveau_avec_internes(nombre_canaux, 0)
    }

    /// Le cerveau décrit par le génome, dans un monde à `nombre_canaux`
    /// canaux et `nb_internes` entrées internes (sans récurrence).
    pub fn cerveau_avec_internes(
        &self,
        nombre_canaux: usize,
        nb_internes: usize,
    ) -> Result<Cerveau, ErreurGenome> {
        self.cerveau_complet(nombre_canaux, nb_internes, false)
    }

    /// Le cerveau complet décrit par le génome (canaux de perception, entrées
    /// internes de 7a et mode CTRNN récurrent de 7b).
    pub fn cerveau_complet(
        &self,
        nombre_canaux: usize,
        nb_internes: usize,
        recurrent: bool,
    ) -> Result<Cerveau, ErreurGenome> {
        self.cerveau_complet_social(nombre_canaux, nb_internes, false, recurrent)
    }

    /// Le cerveau complet décrit par le génome, incluant éventuellement la 3e
    /// sortie `Cri` lorsque `avec_cri` est vrai (étape 8b.3b).
    pub fn cerveau_complet_social(
        &self,
        nombre_canaux: usize,
        nb_internes: usize,
        avec_cri: bool,
        recurrent: bool,
    ) -> Result<Cerveau, ErreurGenome> {
        self.cerveau_complet_niche(nombre_canaux, nb_internes, avec_cri, false, recurrent)
    }

    /// Le cerveau complet décrit par le génome, incluant `[social]` (`Cri`) et
    /// `[niche]` (entrées `Transport`/`AbriNid`/`CapNid` et sortie `Niche`, étape 12).
    pub fn cerveau_complet_niche(
        &self,
        nombre_canaux: usize,
        nb_internes_vie: usize,
        avec_cri: bool,
        avec_niche: bool,
        recurrent: bool,
    ) -> Result<Cerveau, ErreurGenome> {
        self.cerveau_complet_culture(
            nombre_canaux,
            nb_internes_vie,
            avec_cri,
            avec_niche,
            false,
            recurrent,
        )
    }

    /// Le cerveau complet décrit par le génome, incluant `[social]`, `[niche]`,
    /// `[culture]` (13), audition stéréo (14e), `[memoire_sociale]` (17b) et
    /// `[outils]` (17c).
    #[allow(clippy::too_many_arguments)]
    pub fn cerveau_complet_outils(
        &self,
        nombre_canaux: usize,
        nb_internes_vie: usize,
        avec_cri: bool,
        avec_niche: bool,
        avec_culture: bool,
        avec_stereo: bool,
        avec_memoire_sociale: bool,
        avec_memoire_sociale_stereo: bool,
        avec_outils: bool,
        avec_outils_stereo: bool,
        recurrent: bool,
    ) -> Result<Cerveau, ErreurGenome> {
        self.cerveau_complet_memoire_rapide(
            nombre_canaux,
            nb_internes_vie,
            avec_cri,
            avec_niche,
            avec_culture,
            avec_stereo,
            avec_memoire_sociale,
            avec_memoire_sociale_stereo,
            avec_outils,
            avec_outils_stereo,
            false,
            recurrent,
        )
    }

    /// Le cerveau complet décrit par le génome, incluant `[memoire_rapide]` (V2.2 — 18b).
    #[allow(clippy::too_many_arguments)]
    pub fn cerveau_complet_memoire_rapide(
        &self,
        nombre_canaux: usize,
        nb_internes_vie: usize,
        avec_cri: bool,
        avec_niche: bool,
        avec_culture: bool,
        avec_stereo: bool,
        avec_memoire_sociale: bool,
        avec_memoire_sociale_stereo: bool,
        avec_outils: bool,
        avec_outils_stereo: bool,
        avec_memoire_rapide: bool,
        recurrent: bool,
    ) -> Result<Cerveau, ErreurGenome> {
        self.cerveau_avec_options(OptionsCerveau {
            nombre_canaux,
            nb_internes_vie,
            avec_cri,
            avec_niche,
            avec_culture,
            avec_stereo,
            avec_spectre_vocal: false,
            avec_observation: false,
            avec_memoire_sociale,
            avec_memoire_sociale_stereo,
            avec_outils,
            avec_outils_stereo,
            avec_memoire_rapide,
            avec_objets_physiques: false,
            recurrent,
        })
    }

    /// Construit le cerveau complet selon [`OptionsCerveau`] (V2.3+ inclus).
    pub fn cerveau_avec_options(&self, opt: OptionsCerveau) -> Result<Cerveau, ErreurGenome> {
        let stereo = opt.avec_culture && opt.avec_stereo;
        let spectre_vocal = opt.avec_culture && opt.avec_spectre_vocal;
        let observation = opt.avec_culture && opt.avec_observation;
        let mem_soc_stereo = opt.avec_memoire_sociale && opt.avec_memoire_sociale_stereo;
        let outils_stereo = opt.avec_outils && opt.avec_outils_stereo;
        let nb_culture = (if stereo {
            7
        } else if opt.avec_culture {
            3
        } else {
            0
        }) + if spectre_vocal { 6 } else { 0 }
            + if observation { 4 } else { 0 };
        let nb_mem_soc = if mem_soc_stereo {
            4
        } else if opt.avec_memoire_sociale {
            2
        } else {
            0
        };
        let nb_outils = if outils_stereo {
            7
        } else if opt.avec_outils {
            3
        } else {
            0
        };
        let nb_mem_rap = if opt.avec_memoire_rapide { 9 } else { 0 };
        let nb_obj_phys = if opt.avec_objets_physiques { 8 } else { 0 };
        let nb_internes = opt.nb_internes_vie
            + if opt.avec_niche { 3 } else { 0 }
            + nb_culture
            + nb_mem_soc
            + nb_outils
            + nb_mem_rap
            + nb_obj_phys;
        let nb_sorties = 2
            + usize::from(opt.avec_cri)
            + usize::from(opt.avec_niche)
            + if opt.avec_culture {
                2 + if spectre_vocal { 3 } else { 0 }
            } else {
                0
            }
            + usize::from(opt.avec_outils)
            + if opt.avec_memoire_rapide { 3 } else { 0 }
            + if opt.avec_objets_physiques { 3 } else { 0 };
        let rangs: BTreeMap<u32, usize> = self
            .neurones_caches
            .iter()
            .enumerate()
            .map(|(rang, n)| (n.id, rang))
            .collect();
        let numero = |r| self.numero_avec_options(r, opt, |id| rangs.get(&id).copied());
        let mut cables = Vec::with_capacity(self.cables.len());
        for c in &self.cables {
            let (Some(source), Some(cible)) = (numero(c.source), numero(c.cible)) else {
                return Err(ErreurGenome(format!(
                    "câble {:?} → {:?} : neurone absent du génome",
                    c.source, c.cible
                )));
            };
            cables.push(Cable {
                source,
                cible,
                poids: c.poids,
                actif: c.actif,
            });
        }
        let mut biais = Vec::with_capacity(nb_sorties + self.neurones_caches.len());
        biais.extend_from_slice(&self.biais_sorties);
        if opt.avec_cri {
            biais.push(self.biais_cri);
        }
        if opt.avec_niche {
            biais.push(self.biais_niche);
        }
        if opt.avec_culture {
            biais.push(self.biais_signal_a);
            biais.push(self.biais_signal_b);
            if spectre_vocal {
                biais.extend_from_slice(&self.biais_vocal);
            }
        }
        if opt.avec_outils {
            biais.push(self.biais_outil);
        }
        if opt.avec_memoire_rapide {
            biais.push(self.biais_memoire_porte);
            biais.push(self.biais_memoire_val0);
            biais.push(self.biais_memoire_val1);
        }
        if opt.avec_objets_physiques {
            biais.push(self.biais_prehension);
            biais.push(self.biais_impulsion);
            biais.push(self.biais_liaison);
        }
        biais.extend(self.neurones_caches.iter().map(|n| n.biais));
        let nb_entrees = self.nombre_entrees_avec_internes(opt.nombre_canaux, nb_internes);
        let mut cerveau = if opt.recurrent {
            Cerveau::nouveau_ctrnn(
                nb_entrees,
                nb_sorties,
                self.neurones_caches.len(),
                cables,
                biais,
            )
        } else {
            Cerveau::nouveau(
                nb_entrees,
                nb_sorties,
                self.neurones_caches.len(),
                cables,
                biais,
            )
        }
        .map_err(|e| ErreurGenome(e.0))?;

        if !self.regles_plasticite.is_empty() || !self.modulateurs_internes.is_empty() {
            let mut regles_idx = Vec::with_capacity(self.regles_plasticite.len());
            for r in &self.regles_plasticite {
                if r.plasticite.est_active()
                    && let (Some(s), Some(c)) = (numero(r.source), numero(r.cible))
                {
                    regles_idx.push(((s, c), r.plasticite));
                }
            }
            let mut mods_idx = Vec::with_capacity(self.modulateurs_internes.len());
            for &id in &self.modulateurs_internes {
                if let Some(&rang) = rangs.get(&id) {
                    mods_idx.push(rang);
                }
            }
            cerveau.configurer_meta_plasticite(&regles_idx, mods_idx);
        }
        Ok(cerveau)
    }

    /// Le cerveau complet décrit par le génome, incluant `[social]`, `[niche]`,
    /// `[culture]` (13), audition stéréo (14e) et `[memoire_sociale]` (17b).
    #[allow(clippy::too_many_arguments)]
    pub fn cerveau_complet_social_mem(
        &self,
        nombre_canaux: usize,
        nb_internes_vie: usize,
        avec_cri: bool,
        avec_niche: bool,
        avec_culture: bool,
        avec_stereo: bool,
        avec_memoire_sociale: bool,
        recurrent: bool,
    ) -> Result<Cerveau, ErreurGenome> {
        self.cerveau_complet_outils(
            nombre_canaux,
            nb_internes_vie,
            avec_cri,
            avec_niche,
            avec_culture,
            avec_stereo,
            avec_memoire_sociale,
            false,
            false,
            false,
            recurrent,
        )
    }

    /// Le cerveau complet décrit par le génome, incluant `[social]`, `[niche]`,
    /// `[culture]` (étape 13) et l'audition stéréo bilatérale (étape 14e).
    #[allow(clippy::too_many_arguments)]
    pub fn cerveau_complet_culture_stereo(
        &self,
        nombre_canaux: usize,
        nb_internes_vie: usize,
        avec_cri: bool,
        avec_niche: bool,
        avec_culture: bool,
        avec_stereo: bool,
        recurrent: bool,
    ) -> Result<Cerveau, ErreurGenome> {
        self.cerveau_complet_social_mem(
            nombre_canaux,
            nb_internes_vie,
            avec_cri,
            avec_niche,
            avec_culture,
            avec_stereo,
            false,
            recurrent,
        )
    }

    /// Le cerveau complet décrit par le génome, incluant `[social]`, `[niche]`
    /// et `[culture]` (étape 13 : entrées `EcouteA`/`EcouteB`/`CapSignal` et
    /// sorties `SignalA`/`SignalB`).
    #[allow(clippy::too_many_arguments)]
    pub fn cerveau_complet_culture(
        &self,
        nombre_canaux: usize,
        nb_internes_vie: usize,
        avec_cri: bool,
        avec_niche: bool,
        avec_culture: bool,
        recurrent: bool,
    ) -> Result<Cerveau, ErreurGenome> {
        self.cerveau_complet_culture_stereo(
            nombre_canaux,
            nb_internes_vie,
            avec_cri,
            avec_niche,
            avec_culture,
            false,
            recurrent,
        )
    }

    /// Le plan du corps décrit par le génome, à la taille adulte.
    pub fn plan(&self) -> PlanCorps {
        self.plan_au_rayon(self.rayon)
    }

    /// Le plan du corps pour un corps de rayon `r` (étape 5c, croissance) :
    /// les déplaceurs et la bouche sont au bord du corps, les yeux au
    /// centre. À `r = rayon`, c'est le plan adulte.
    pub fn plan_au_rayon(&self, r: f32) -> PlanCorps {
        let mut organes = Vec::with_capacity(self.nombre_yeux() + 3);
        for paire in &self.paires_yeux {
            for cote in Cote::TOUS {
                // Les yeux sont au centre du corps, comme à l'étape 3.
                organes.push(Organe::oeil(
                    Vec2::ZERO,
                    cote.signe() * paire.angle,
                    paire.portee,
                    paire.demi_angle,
                ));
            }
        }
        for cote in Cote::TOUS {
            organes.push(Organe::deplaceur(
                Vec2::new(0.0, cote.signe() * r),
                0.0,
                self.paire_deplaceurs.force,
            ));
        }
        organes.push(Organe::bouche(Vec2::new(r, 0.0)));
        PlanCorps { organes }
    }

    /// Facteur de taille `(rayon / rayon_ref)²`, où `rayon_ref` est le
    /// rayon de `[creatures]` : il vaut exactement 1 pour le corps de
    /// l'étape 3.
    pub fn facteur_taille(&self, c: &ConfigCreatures) -> f32 {
        let rapport = self.rayon / c.rayon;
        rapport * rapport
    }

    /// Énergie immobilisée dans le corps : `energie_corps × facteur_taille`.
    pub fn energie_corps(&self, c: &ConfigCreatures) -> Energie {
        Energie::depuis_unites(c.energie_corps * self.facteur_taille(c))
    }

    /// Le phénotype complet. Les références des coûts (rayon, masse, énergie
    /// du corps, portée et demi-angle des yeux) sont celles de `[creatures]` :
    /// la créature de l'étape 3 garde exactement ses coûts. Sans prédation
    /// (`predation.actif = false`), les yeux n'ont qu'un canal et la
    /// mâchoire ne coûte rien : les coûts sont ceux de l'étape 5a.
    pub fn phenotype(
        &self,
        c: &ConfigCreatures,
        predation: &ConfigPredation,
    ) -> Result<Phenotype, ErreurGenome> {
        self.phenotype_avec_internes(c, predation, &ConfigVieInterieure::default())
    }

    /// Phénotype complet avec prise en compte de la vie intérieure (étape 7a).
    pub fn phenotype_avec_internes(
        &self,
        c: &ConfigCreatures,
        predation: &ConfigPredation,
        vie_interieure: &ConfigVieInterieure,
    ) -> Result<Phenotype, ErreurGenome> {
        self.phenotype_complet(c, predation, vie_interieure, &ConfigSocial::default())
    }

    /// Phénotype complet incluant la carapace, le canal `Allie` et la sortie
    /// `Cri` lorsque `social.actif` est vrai (étape 8b.3b).
    pub fn phenotype_complet(
        &self,
        c: &ConfigCreatures,
        predation: &ConfigPredation,
        vie_interieure: &ConfigVieInterieure,
        social: &ConfigSocial,
    ) -> Result<Phenotype, ErreurGenome> {
        self.phenotype_complet_niche(
            c,
            predation,
            vie_interieure,
            social,
            &ConfigNiche::default(),
        )
    }

    /// Phénotype complet incluant `[social]` et `[niche]` (étape 12).
    pub fn phenotype_complet_niche(
        &self,
        c: &ConfigCreatures,
        predation: &ConfigPredation,
        vie_interieure: &ConfigVieInterieure,
        social: &ConfigSocial,
        niche: &ConfigNiche,
    ) -> Result<Phenotype, ErreurGenome> {
        self.phenotype_complet_culture(
            c,
            predation,
            vie_interieure,
            social,
            niche,
            &ConfigCulture::default(),
        )
    }

    /// Phénotype complet incluant `[social]`, `[niche]` et `[culture]` (étape 13).
    pub fn phenotype_complet_culture(
        &self,
        c: &ConfigCreatures,
        predation: &ConfigPredation,
        vie_interieure: &ConfigVieInterieure,
        social: &ConfigSocial,
        niche: &ConfigNiche,
        culture: &ConfigCulture,
    ) -> Result<Phenotype, ErreurGenome> {
        self.phenotype_complet_social_mem(
            c,
            predation,
            vie_interieure,
            social,
            niche,
            culture,
            &ConfigMemoireSociale::default(),
        )
    }

    /// Phénotype complet incluant `[memoire_sociale]` (étape 17b — Palier 2).
    #[allow(clippy::too_many_arguments)]
    pub fn phenotype_complet_social_mem(
        &self,
        c: &ConfigCreatures,
        predation: &ConfigPredation,
        vie_interieure: &ConfigVieInterieure,
        social: &ConfigSocial,
        niche: &ConfigNiche,
        culture: &ConfigCulture,
        memoire_sociale: &ConfigMemoireSociale,
    ) -> Result<Phenotype, ErreurGenome> {
        self.phenotype_complet_outils(
            c,
            predation,
            vie_interieure,
            social,
            niche,
            culture,
            memoire_sociale,
            &ConfigOutils::default(),
        )
    }

    /// Phénotype complet incluant `[outils]` (étape 17c — Palier 3).
    #[allow(clippy::too_many_arguments)]
    pub fn phenotype_complet_outils(
        &self,
        c: &ConfigCreatures,
        predation: &ConfigPredation,
        vie_interieure: &ConfigVieInterieure,
        social: &ConfigSocial,
        niche: &ConfigNiche,
        culture: &ConfigCulture,
        memoire_sociale: &ConfigMemoireSociale,
        outils: &ConfigOutils,
    ) -> Result<Phenotype, ErreurGenome> {
        self.phenotype_complet_memoire_rapide(
            c,
            predation,
            vie_interieure,
            social,
            niche,
            culture,
            memoire_sociale,
            outils,
            &ConfigMemoireRapide::default(),
        )
    }

    /// Phénotype complet incluant `[memoire_rapide]` (V2.2 — étape 18b).
    #[allow(clippy::too_many_arguments)]
    pub fn phenotype_complet_memoire_rapide(
        &self,
        c: &ConfigCreatures,
        predation: &ConfigPredation,
        vie_interieure: &ConfigVieInterieure,
        social: &ConfigSocial,
        niche: &ConfigNiche,
        culture: &ConfigCulture,
        memoire_sociale: &ConfigMemoireSociale,
        outils: &ConfigOutils,
        memoire_rapide: &ConfigMemoireRapide,
    ) -> Result<Phenotype, ErreurGenome> {
        self.phenotype_complet_v2(
            c,
            predation,
            vie_interieure,
            social,
            niche,
            culture,
            memoire_sociale,
            outils,
            memoire_rapide,
            &ConfigObjetsPhysiques::default(),
        )
    }

    /// Phénotype complet V2 incluant `[objets_physiques]` (V2.3 — étape 18c).
    #[allow(clippy::too_many_arguments)]
    pub fn phenotype_complet_v2(
        &self,
        c: &ConfigCreatures,
        predation: &ConfigPredation,
        vie_interieure: &ConfigVieInterieure,
        social: &ConfigSocial,
        niche: &ConfigNiche,
        culture: &ConfigCulture,
        memoire_sociale: &ConfigMemoireSociale,
        outils: &ConfigOutils,
        memoire_rapide: &ConfigMemoireRapide,
        objets_physiques: &ConfigObjetsPhysiques,
    ) -> Result<Phenotype, ErreurGenome> {
        let nombre_canaux =
            predation.nombre_canaux() + usize::from(social.actif && predation.actif);
        let cerveau = self.cerveau_avec_options(OptionsCerveau {
            nombre_canaux,
            nb_internes_vie: vie_interieure.nombre_entrees(),
            avec_cri: social.actif,
            avec_niche: niche.actif,
            avec_culture: culture.actif,
            avec_stereo: culture.audition_stereo,
            avec_spectre_vocal: culture.spectre_vocal_actif,
            avec_observation: culture.observation_comportementale,
            avec_memoire_sociale: memoire_sociale.actif,
            avec_memoire_sociale_stereo: memoire_sociale.perception_stereo,
            avec_outils: outils.actif,
            avec_outils_stereo: outils.perception_stereo,
            avec_memoire_rapide: memoire_rapide.actif,
            avec_objets_physiques: objets_physiques.actif,
            recurrent: vie_interieure.memoire_recurrente,
        })?;
        let facteur = self.facteur_taille(c);
        // Supplément des canaux, appliqué seulement avec la prédation (basé sur
        // les 3 canaux de prédation afin de ne pas surtaxer les yeux longue
        // portée quand le canal social `Allie` est activé).
        let supplement_canaux = 1.0 + predation.cout_canal * (predation.nombre_canaux() - 1) as f32;
        let cout_oeil = |p: &PaireYeux| {
            let cout =
                c.cout_oeil * (p.portee / c.portee_oeil) * (p.demi_angle / c.demi_angle_oeil);
            if predation.actif {
                cout * supplement_canaux
            } else {
                cout
            }
        };
        let cout_yeux = self
            .paires_yeux
            .iter()
            .flat_map(|p| [p, p])
            .map(cout_oeil)
            .fold(0.0, |somme, cout| somme + cout);
        let cout_machoire = match self.machoire {
            Some(m) if predation.actif => predation.cout_machoire * m.taille,
            _ => 0.0,
        };
        let masse = if social.actif {
            c.masse * facteur * social.facteur_masse(self.carapace)
        } else {
            c.masse * facteur
        };
        Ok(Phenotype {
            plan: self.plan(),
            cerveau,
            rayon: self.rayon,
            masse,
            energie_corps: self.energie_corps(c),
            cout_corps: c.cout_base * facteur,
            cout_yeux,
            cout_machoire,
        })
    }

    /// Classe du génome (statistiques seulement).
    pub fn classe(&self) -> Classe {
        match self.machoire {
            Some(_) if self.regime >= 0.7 => Classe::Carnivore,
            Some(_) if self.regime >= 0.3 => Classe::Omnivore,
            _ => Classe::Herbivore,
        }
    }

    /// Met à la version courante un génome lu dans une version plus
    /// ancienne. Version 1 → 2 : la mâchoire (absente) et le régime (0)
    /// ont déjà reçu leurs valeurs par défaut à la lecture ; seul le numéro
    /// change. Une version inconnue est laissée telle quelle (et refusée
    /// par `valider`).
    pub fn mettre_a_jour(&mut self) {
        if VERSIONS_GENOME_LISIBLES.contains(&self.version) {
            self.version = VERSION_GENOME;
        }
    }

    /// Vérifie la version du format.
    pub fn verifier_version(&self) -> Result<(), ErreurGenome> {
        if self.version == VERSION_GENOME {
            Ok(())
        } else {
            Err(ErreurGenome(format!(
                "version {} du génome non prise en charge (version lue : {VERSION_GENOME})",
                self.version
            )))
        }
    }

    /// Vérifie que le génome est valide : version, bornes des gènes du
    /// corps, identifiants uniques, câbles cohérents (sources et cibles
    /// existantes, pas de doublon) et cerveau sans cycle.
    pub fn valider(&self) -> Result<(), ErreurGenome> {
        self.verifier_version()?;
        let mut problemes = Vec::new();
        let mut dans = |nom: &str, v: f32, min: f32, max: f32| {
            if !(v >= min && v <= max) {
                problemes.push(format!("{nom} = {v} hors de [{min}, {max}]"));
            }
        };
        dans("rayon", self.rayon, RAYON_MIN, RAYON_MAX);
        for p in &self.paires_yeux {
            dans("angle", p.angle, ANGLE_OEIL_MIN, ANGLE_OEIL_MAX);
            dans("demi_angle", p.demi_angle, DEMI_ANGLE_MIN, DEMI_ANGLE_MAX);
            dans("portee", p.portee, PORTEE_MIN, PORTEE_MAX);
        }
        dans("force", self.paire_deplaceurs.force, FORCE_MIN, FORCE_MAX);
        if let Some(m) = self.machoire {
            dans(
                "taille de la mâchoire",
                m.taille,
                TAILLE_MACHOIRE_MIN,
                TAILLE_MACHOIRE_MAX,
            );
        }
        dans("regime", self.regime, REGIME_MIN, REGIME_MAX);
        dans("vision_nocturne", self.vision_nocturne, 0.0, 1.0);
        dans("plasticite_delta", self.plasticite_delta, 0.0, 1.0);
        dans("carapace", self.carapace, 0.0, 1.0);
        dans("aquatique", self.aquatique, 0.0, 1.0);
        dans("vol", self.vol, 0.0, 1.0);
        dans(
            "capacite_memoire_rapide",
            self.capacite_memoire_rapide,
            0.0,
            1.0,
        );
        dans(
            "morphologie.elancement",
            self.morphologie.elancement,
            0.0,
            1.0,
        );
        dans(
            "morphologie.longueur_cou",
            self.morphologie.longueur_cou,
            0.0,
            1.0,
        );
        dans(
            "morphologie.longueur_queue",
            self.morphologie.longueur_queue,
            0.0,
            1.0,
        );
        dans(
            "morphologie.segmentation",
            self.morphologie.segmentation,
            0.0,
            1.0,
        );
        dans("morphologie.teinte", self.morphologie.teinte, 0.0, 1.0);
        if self.morphologie.paires_pattes > 4 {
            problemes.push("morphologie.paires_pattes doit être dans 0..=4".to_string());
        }
        if self.morphologie.type_bouche > 3 {
            problemes.push("morphologie.type_bouche doit être dans 0..=3".to_string());
        }
        if self.morphologie.motif > 3 {
            problemes.push("morphologie.motif doit être dans 0..=3".to_string());
        }
        if self.paires_yeux.is_empty() || self.paires_yeux.len() > PAIRES_YEUX_MAX {
            problemes.push(format!(
                "{} paires d'yeux (de 1 à {PAIRES_YEUX_MAX})",
                self.paires_yeux.len()
            ));
        }
        let biais = self
            .biais_sorties
            .iter()
            .chain(std::iter::once(&self.biais_cri))
            .chain(std::iter::once(&self.biais_niche))
            .chain(std::iter::once(&self.biais_signal_a))
            .chain(std::iter::once(&self.biais_signal_b))
            .chain(std::iter::once(&self.biais_outil))
            .chain(std::iter::once(&self.biais_memoire_porte))
            .chain(std::iter::once(&self.biais_memoire_val0))
            .chain(std::iter::once(&self.biais_memoire_val1))
            .chain(std::iter::once(&self.biais_prehension))
            .chain(std::iter::once(&self.biais_impulsion))
            .chain(std::iter::once(&self.biais_liaison))
            .chain(self.biais_vocal.iter())
            .chain(self.neurones_caches.iter().map(|n| &n.biais));
        if biais
            .chain(self.cables.iter().map(|c| &c.poids))
            .any(|v| !v.is_finite())
        {
            problemes.push("biais ou poids non fini".to_string());
        }
        if self
            .neurones_caches
            .iter()
            .any(|n| !n.tau.is_finite() || n.tau < 0.0)
        {
            problemes.push("constante de temps tau invalide (négative ou non finie)".to_string());
        }
        if self
            .regles_plasticite
            .iter()
            .any(|r| !r.plasticite.est_valide())
        {
            problemes.push("règle de plasticité locale hors bornes ou non finie".to_string());
        }
        if self.modulateurs_internes.len() > MODULATEURS_INTERNES_MAX {
            problemes.push(format!(
                "trop de modulateurs internes ({} > {MODULATEURS_INTERNES_MAX})",
                self.modulateurs_internes.len()
            ));
        }
        let mut ids: Vec<u32> = self
            .paires_yeux
            .iter()
            .map(|p| p.id)
            .chain([self.paire_deplaceurs.id])
            .chain(self.neurones_caches.iter().map(|n| n.id))
            .collect();
        ids.sort_unstable();
        if ids.windows(2).any(|w| w[0] == w[1]) {
            problemes.push("identifiants en double".to_string());
        }
        if ids.last().is_some_and(|&max| max >= self.prochain_id) {
            problemes.push("prochain_id déjà utilisé".to_string());
        }
        let mut paires: Vec<(RefNeurone, RefNeurone)> =
            self.cables.iter().map(|c| (c.source, c.cible)).collect();
        paires.sort_unstable();
        if paires.windows(2).any(|w| w[0] == w[1]) {
            problemes.push("deux câbles relient les mêmes neurones".to_string());
        }
        // Le cerveau doit être valide dans le monde le plus riche (4 canaux
        // de perception + 3 états internes + 3 sorties + récurrence CTRNN) ;
        // un monde qui n'active pas ces options refusera un câble correspondant
        // à la construction.
        if let Err(e) = self.cerveau_avec_options(OptionsCerveau::complet()) {
            problemes.push(e.0);
        }
        if problemes.is_empty() {
            Ok(())
        } else {
            Err(ErreurGenome(format!(
                "génome invalide : {}",
                problemes.join(" ; ")
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::organes::TypeOrgane;
    use crate::rng;

    #[test]
    fn la_classe_depend_de_la_machoire_et_du_regime() {
        let mut g = Genome::braitenberg(&ConfigCreatures::default());
        assert_eq!(g.classe(), Classe::Herbivore);
        // Sans mâchoire, même un régime carnivore reste herbivore.
        g.regime = 1.0;
        assert_eq!(g.classe(), Classe::Herbivore);
        g.machoire = Some(Machoire { taille: 0.5 });
        for (regime, classe) in [
            (0.0, Classe::Herbivore),
            (0.29, Classe::Herbivore),
            (0.3, Classe::Omnivore),
            (0.69, Classe::Omnivore),
            (0.7, Classe::Carnivore),
            (1.0, Classe::Carnivore),
        ] {
            g.regime = regime;
            assert_eq!(g.classe(), classe, "régime {regime}");
            g.valider().unwrap();
        }
        // Bornes des nouveaux gènes.
        g.machoire = Some(Machoire { taille: 1.5 });
        assert!(g.valider().unwrap_err().0.contains("mâchoire"));
        g.machoire = None;
        g.regime = -0.1;
        assert!(g.valider().unwrap_err().0.contains("regime"));
    }

    #[test]
    fn le_genome_braitenberg_donne_le_corps_et_le_cerveau_de_l_etape_3() {
        let c = ConfigCreatures::default();
        let p = Genome::braitenberg(&c)
            .phenotype(&c, &crate::config::ConfigPredation::default())
            .unwrap();
        assert_eq!(
            p.plan,
            PlanCorps::fixe(c.rayon, c.angle_oeil, c.portee_oeil, c.demi_angle_oeil)
        );
        assert_eq!(p.cerveau, Cerveau::braitenberg());
        assert_eq!(p.masse, c.masse);
        assert_eq!(p.energie_corps, Energie::depuis_unites(c.energie_corps));
        // Coûts exacts de l'étape 3.
        assert_eq!(p.cout_corps, c.cout_base);
        assert_eq!(p.cout_yeux, c.cout_oeil * 2.0);
        Genome::braitenberg(&c).valider().unwrap();
    }

    #[test]
    fn un_oeil_deux_fois_plus_portant_coute_deux_fois_plus() {
        let c = ConfigCreatures::default();
        let mut g = Genome::immobile(&c);
        let avant = g
            .phenotype(&c, &crate::config::ConfigPredation::default())
            .unwrap()
            .cout_yeux;
        g.paires_yeux[0].portee *= 2.0;
        let apres = g
            .phenotype(&c, &crate::config::ConfigPredation::default())
            .unwrap()
            .cout_yeux;
        assert!((apres - 2.0 * avant).abs() < 1e-7, "{avant} → {apres}");
    }

    #[test]
    fn un_gros_corps_coute_et_pese_plus() {
        let c = ConfigCreatures::default();
        let mut g = Genome::immobile(&c);
        g.rayon = 2.0 * c.rayon;
        let p = g
            .phenotype(&c, &crate::config::ConfigPredation::default())
            .unwrap();
        assert_eq!(p.masse, 4.0 * c.masse);
        assert_eq!(p.cout_corps, 4.0 * c.cout_base);
        assert_eq!(
            p.energie_corps,
            Energie::depuis_unites(4.0 * c.energie_corps)
        );
        assert_eq!(
            p.plan
                .organes_de_type(TypeOrgane::Bouche)
                .next()
                .unwrap()
                .position,
            Vec2::new(3.0, 0.0)
        );
    }

    #[test]
    fn le_genome_de_depart_n_a_aucun_cable() {
        let c = ConfigCreatures::default();
        let g = Genome::depart(&c, &mut rng::deriver(1, 5));
        assert!(g.cables.is_empty());
        assert!(
            g.biais_sorties
                .iter()
                .all(|&b| (0.0..=BIAIS_DEPART_MAX).contains(&b))
        );
        assert_ne!(g.biais_sorties[0], g.biais_sorties[1]);
        assert_eq!(
            g,
            Genome::depart(&c, &mut rng::deriver(1, 5)),
            "déterministe"
        );
        g.valider().unwrap();
    }

    #[test]
    fn plusieurs_paires_d_yeux_donnent_les_entrees_dans_l_ordre() {
        let c = ConfigCreatures::default();
        let mut g = Genome::immobile(&c);
        g.paires_yeux.push(PaireYeux {
            id: 3,
            angle: 1.0,
            demi_angle: 0.5,
            portee: 20.0,
        });
        g.prochain_id = 4;
        g.cables.push(CableGene {
            source: RefNeurone::Entree {
                paire: 3,
                cote: Cote::Droite,
                canal: 0,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 1.0,
            actif: true,
        });
        g.valider().unwrap();
        let p = g
            .phenotype(&c, &crate::config::ConfigPredation::default())
            .unwrap();
        assert_eq!(p.plan.nombre(TypeOrgane::Oeil), 4);
        assert_eq!(p.cerveau.nombre_entrees, 4);
        // Paire 3, œil droit = 4e œil = entrée 3 ; sortie gauche = neurone 4.
        assert_eq!(p.cerveau.cables[0].source, 3);
        assert_eq!(p.cerveau.cables[0].cible, 4);
        let yeux: Vec<_> = p.plan.organes_de_type(TypeOrgane::Oeil).collect();
        assert_eq!(yeux[3].orientation, -1.0);
        assert_eq!(yeux[3].portee, 20.0);
    }

    #[test]
    fn un_genome_invalide_est_refuse() {
        let c = ConfigCreatures::default();
        let mut g = Genome::immobile(&c);
        g.rayon = 9.0;
        assert!(g.valider().unwrap_err().0.contains("rayon"));

        let mut g = Genome::immobile(&c);
        g.cables.push(CableGene {
            source: RefNeurone::Cache { id: 42 },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 1.0,
            actif: true,
        });
        assert!(g.valider().is_err(), "neurone absent");

        let mut g = Genome::immobile(&c);
        g.version = 9;
        assert!(g.valider().unwrap_err().0.contains("version 9"));
    }
}
