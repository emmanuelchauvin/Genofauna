//! Le monde simulé : un espace 2D fermé par des murs, avec de la nourriture,
//! des créatures et des billes d'essai.
//!
//! **Cycle fermé de l'énergie** : l'énergie est comptée en millièmes
//! entiers (`Energie`) et se répartit entre trois compartiments, les
//! granules, les créatures et le réservoir (énergie libre). Leur somme
//! reste exactement égale à `energie_totale_max`.
//!
//! Ordre d'un pas (règle du monde, voir docs/SPEC.md) :
//! 1. repousse de la nourriture (depuis le réservoir) ;
//! 2. perception des créatures ;
//! 3. évaluation des cerveaux ;
//! 4. forces : déplaceurs des créatures, poussée aléatoire des billes ;
//! 5. intégration des corps ;
//! 6. collisions avec les murs ;
//! 7. reconstruction de la grille des corps mobiles ;
//! 8. collisions entre corps ;
//! 9. repas (avec la prédation, selon le régime), puis morsures
//!    (prédation active, étape « 9 bis ») ;
//! 10. dépenses énergétiques ;
//! 11. morts et carcasses ;
//! 12. retraits groupés (compactage des `Vec`) ;
//! 13. reproduction (évolution active) ;
//! 14. plancher : réensemencement (évolution active), puis « 14 bis »,
//!     plancher des carnivores (`carnivores_min`, s'il n'est pas nul) ;
//! 15. incrément du compteur de pas.

use std::f32::consts::TAU;

use rand::RngExt;
use serde::{Deserialize, Serialize};

use crate::archipel::{Bord, MigrantExtrait, RegleSortie};
use crate::bilan::{BilanFinal, Fin, Tueur};
use crate::collisions::resoudre_paire;
use crate::config::{ConfigMonde, ErreurConfig, TypeCerveau};
use crate::creature::{Creature, OrigineCreature, Pilote};
use crate::culture::{
    ActionObservable, EmetteurSignal, NB_BANDES_VOCALES, SEUIL_SIGNAL_VOCAL, StatsProtoLangage,
    code_signal, percevoir_observation_comportementale, percevoir_signaux_allies_grille,
    percevoir_signaux_stereo_grille, percevoir_spectre_vocal_stereo_grille,
};
use crate::ecologie::{Essaim, GrilleOdeurs};
use crate::empreinte::Empreinte;
use crate::energie::Energie;
use crate::entites::{BilleEssai, FORCE_BILLES, Granule, Identifiant, MASSE_BILLE, RAYON_BILLE};
use crate::evenements::{DescriptionCreature, Evenement, OrigineGranule};
use crate::export::CreatureExportee;
use crate::flore::{EtatFloreDynamique, RAYON_GRAINE_LOCALE, SolVivant};
use crate::genome::{Classe, Cote, Genome, RefNeurone};
use crate::geometrie::Vec2;
use crate::grille::{EntreeCorps, GrilleGranulesSoA, GrillePlate, GrilleSpatiale};
use crate::memoire_rapide::{DIM_CLE_MEMOIRE, normaliser_cle, percevoir_memoire_rapide};
use crate::memoire_sociale::{
    percevoir_memoire_sociale_grille, percevoir_memoire_sociale_stereo_grille,
};
use crate::mutation;
use crate::niche::{Nid, SEUIL_CONSTRUIRE_NID, SEUIL_TRANSPORT, percevoir_nids_allies};
use crate::objets_physiques::{
    ObjetPhysique, ObjetsPhysiquesSoA, SEUIL_RELACHEMENT_DEFAUT, abri_thermique_objets,
    repousser_corps_des_objets,
};
use crate::obstacles::{Rectangle, obstacles_des_fourres, repousser_des_obstacles};
use crate::organes::{TypeOrgane, produit_vectoriel};
use crate::outils::{
    CoqueDure, ObjetOutil, SEUIL_LACHER_OUTIL, percevoir_outils, percevoir_outils_stereo,
};
use crate::perception::{OeilRapide, numero_entree};
use crate::physique::CorpsPhysique;
use crate::reproduction::RegistreEspeces;
use crate::rng::{self, Generateur};
use crate::terrain::Terrain;

/// Nombre maximal de nouveaux tirages pour placer une granule sans
/// chevauchement, après le premier essai.
const NOUVEAUX_TIRAGES_GRANULE: u32 = 10;

/// Nombre maximal de tirages pour placer un corps hors des obstacles
/// (étape 5c). Avec les fourrés de la démo (8 % du monde), la probabilité
/// d'échouer 100 fois de suite est négligeable.
const TIRAGES_MAX_CORPS: u32 = 100;

/// Le rayon de capture d'une bouche vaut `rayon_granule + MARGE_CAPTURE_BOUCHE`.
pub const MARGE_CAPTURE_BOUCHE: f32 = 0.3;

/// Les granules d'une carcasse tombent dans un disque de rayon
/// `RAYON_CARCASSE × rayon du corps`, centré sur le corps.
pub const RAYON_CARCASSE: f32 = 3.0;

/// Nombre de génomes gardés dans l'archive (évolution).
pub const TAILLE_ARCHIVE: usize = 50;

/// Sous-ensemble borné de paramètres écologiques modifiables à chaud par la
/// boucle méta-évolutive (`genofauna-lab meta`).
///
/// Tous ces curseurs n'affectent que l'équilibrage écologique (prédation,
/// coûts des traits, saisons, toxicité, spéciation) sans jamais altérer la
/// géométrie, la physique de base, le budget d'énergie ni les taux de mutation
/// du cerveau.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ReglesMeta {
    pub rendement_predation: f32,
    pub cout_machoire: f32,
    pub force_morsure: f32,
    pub cout_vol: f32,
    pub cout_ailes_sol: f32,
    pub cout_carapace: f32,
    pub cout_camouflage: f32,
    pub cout_venin: f32,
    pub amplitude_saison_debit: f32,
    pub part_toxiques: f32,
    pub seuil_speciation: f32,
}

impl ReglesMeta {
    /// Lit les curseurs méta-évolutifs depuis une configuration de monde.
    pub fn depuis_config(config: &ConfigMonde) -> Self {
        Self {
            rendement_predation: config.predation.rendement_predation,
            cout_machoire: config.predation.cout_machoire,
            force_morsure: config.predation.force_morsure,
            cout_vol: config.vol.cout_vol,
            cout_ailes_sol: config.vol.cout_ailes_sol,
            cout_carapace: config.social.cout_carapace,
            cout_camouflage: config.cognition.cout_camouflage,
            cout_venin: config.ecologie.cout_venin,
            amplitude_saison_debit: config.climat.amplitude_saison_debit,
            part_toxiques: config.flore.part_toxiques,
            seuil_speciation: config.reproduction.seuil_speciation,
        }
    }

    /// Applique ces curseurs à une configuration de monde.
    pub fn appliquer_a(&self, config: &mut ConfigMonde) {
        config.predation.rendement_predation = self.rendement_predation;
        config.predation.cout_machoire = self.cout_machoire;
        config.predation.force_morsure = self.force_morsure;
        config.vol.cout_vol = self.cout_vol;
        config.vol.cout_ailes_sol = self.cout_ailes_sol;
        config.social.cout_carapace = self.cout_carapace;
        config.cognition.cout_camouflage = self.cout_camouflage;
        config.ecologie.cout_venin = self.cout_venin;
        config.climat.amplitude_saison_debit = self.amplitude_saison_debit;
        config.flore.part_toxiques = self.part_toxiques;
        config.reproduction.seuil_speciation = self.seuil_speciation;
    }
}

/// Paramètres d'environnement co-évolués par POET (étape 14c) : étend
/// [`ReglesMeta`] avec les curseurs de pression écologique, spatiale et
/// sociale (thermique, gradient de ressources, chasse en meute, portée vocale,
/// fertilité), tout en gardant figés le budget d'énergie total, la physique et
/// les coûts du cerveau.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ReglesPoet {
    pub meta: ReglesMeta,
    pub froid_nuit: f32,
    pub cout_froid_nord: f32,
    pub gradient_nord_sud: f32,
    pub bonus_meute: f32,
    pub portee_signal: f32,
    pub debit_nourriture: f32,
    // Curseurs évolutifs Substrat V2 (étape 19g-2 ; ignorés si module inactif ou == 0.0).
    #[serde(default)]
    pub declin_memoire_rapide: f32,
    #[serde(default)]
    pub energie_objet_moyen: f32,
    #[serde(default)]
    pub energie_objet_lourd: f32,
    #[serde(default)]
    pub debit_objets_lourds: f32,
}

impl ReglesPoet {
    /// Lit le profil environnemental POET depuis une configuration de monde.
    pub fn depuis_config(config: &ConfigMonde) -> Self {
        Self {
            meta: ReglesMeta::depuis_config(config),
            froid_nuit: config.climat.froid_nuit,
            cout_froid_nord: config.cout_froid_nord,
            gradient_nord_sud: config.gradient_nord_sud,
            bonus_meute: config.social.bonus_meute,
            portee_signal: config.culture.portee_signal,
            debit_nourriture: config.debit_nourriture,
            declin_memoire_rapide: if config.memoire_rapide.actif {
                config.memoire_rapide.declin_par_s
            } else {
                0.0
            },
            energie_objet_moyen: if config.objets_physiques.actif {
                config.objets_physiques.energie_objet_moyen
            } else {
                0.0
            },
            energie_objet_lourd: if config.objets_physiques.actif {
                config.objets_physiques.energie_objet_lourd
            } else {
                0.0
            },
            debit_objets_lourds: if config.objets_physiques.actif {
                config.objets_physiques.debit_lourds
            } else {
                0.0
            },
        }
    }

    /// Applique ce profil POET à une configuration de monde sans altérer la
    /// physique, le budget d'énergie total ni les coûts cérébraux.
    pub fn appliquer_a(&self, config: &mut ConfigMonde) {
        self.meta.appliquer_a(config);
        config.climat.froid_nuit = self.froid_nuit;
        config.cout_froid_nord = self.cout_froid_nord;
        config.gradient_nord_sud = self.gradient_nord_sud;
        config.social.bonus_meute = self.bonus_meute;
        config.culture.portee_signal = self.portee_signal;
        config.debit_nourriture = self.debit_nourriture;
        if config.memoire_rapide.actif && self.declin_memoire_rapide > 0.0 {
            config.memoire_rapide.declin_par_s = self.declin_memoire_rapide;
        }
        if config.objets_physiques.actif {
            if self.energie_objet_moyen > 0.0 {
                config.objets_physiques.energie_objet_moyen = self.energie_objet_moyen;
            }
            if self.energie_objet_lourd > 0.0 {
                config.objets_physiques.energie_objet_lourd = self.energie_objet_lourd;
            }
            if self.debit_objets_lourds > 0.0 {
                config.objets_physiques.debit_lourds = self.debit_objets_lourds;
            }
        }
    }
}

/// Un génome de l'archive (évolution) : celui d'une créature morte. L'atelier
/// écrit aussi la population finale dans ce format (créatures vivantes).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntreeArchive {
    pub id: Identifiant,
    /// Descendants directs laissés par la créature.
    pub descendants: u32,
    pub generation: u32,
    pub fondateur: Identifiant,
    pub genome: Genome,
}

/// Statistiques de l'évolution (étape 5a). Les moyennes portent sur les
/// créatures vivantes (0 s'il n'y en a aucune).
#[derive(Debug, Clone, PartialEq)]
pub struct StatistiquesEvolution {
    /// Créatures nées d'un parent depuis le début.
    pub naissances: u64,
    /// Créatures nées par réensemencement (plancher) depuis le début.
    pub reensemencements: u64,
    /// Les mêmes, par classe de leur génome (rang de `Classe`).
    pub reensemencements_par_classe: [u64; 3],
    pub generation_moyenne: f64,
    pub generation_max: u32,
    pub cables_actifs_moyens: f64,
    pub neurones_caches_moyens: f64,
    pub paires_yeux_moyennes: f64,
    pub rayon_moyen: f64,
    /// Temps vécu par toutes les créatures depuis le début (âges des mortes
    /// et des vivantes), en pas : la différence entre deux relevés donne le
    /// temps de vie de la période, pour compter les granules mangées par
    /// minute de vie.
    pub pas_vecus: u64,
}

/// Statistiques instantanées du monde. Les énergies sont données en unités
/// décimales (converties depuis les millièmes exacts).
#[derive(Debug, Clone, PartialEq)]
pub struct Statistiques {
    /// Numéro du pas (nombre de pas effectués).
    pub pas: u64,
    /// Temps simulé, en secondes.
    pub temps_simule: f64,
    pub nombre_granules: usize,
    /// Énergie contenue dans les granules.
    pub energie_granules: f64,
    /// Énergie totale du monde (granules + créatures + réservoir) : toujours
    /// égale à `energie_totale_max`.
    pub energie_totale: f64,
    /// Réservoir : énergie libre, pas encore repoussée en granules.
    pub reservoir: f64,
    /// Créatures vivantes.
    pub nombre_creatures: usize,
    /// Énergie portée par les créatures vivantes (réserve + corps).
    pub energie_creatures: f64,
    /// Énergie de réserve moyenne des créatures vivantes (0 s'il n'y en a pas).
    pub energie_moyenne_vivantes: f64,
    /// Granules mangées depuis le début.
    pub granules_mangees: u64,
    /// Créatures mortes depuis le début.
    pub morts: u64,
    /// Granules déposées par des carcasses depuis le début.
    pub granules_de_carcasse: u64,
    /// Durée de vie moyenne des créatures mortes, en secondes simulées
    /// (0 s'il n'y en a pas).
    pub duree_de_vie_moyenne_mortes: f64,
    pub nombre_billes: usize,
    /// Somme des énergies cinétiques des billes.
    pub energie_cinetique_billes: f32,
}

/// Ce qui a réellement été créé au démarrage d'un monde.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RapportDemarrage {
    pub creatures_demandees: u32,
    pub creatures_creees: u32,
    pub granules_demandees: u32,
    pub granules_creees: u32,
    /// Énergie qu'il aurait fallu en plus dans le budget pour tout créer
    /// (zéro si le budget suffisait).
    pub energie_manquante: Energie,
}

impl RapportDemarrage {
    /// Tout ce qui était demandé a-t-il été créé ?
    pub fn complet(&self) -> bool {
        self.creatures_creees == self.creatures_demandees
            && self.granules_creees == self.granules_demandees
    }

    /// Avertissement en français si le démarrage est incomplet.
    pub fn avertissement(&self) -> Option<String> {
        if self.complet() {
            return None;
        }
        let mut message = format!(
            "{} créatures créées sur {} demandées, {} granules créées sur {} demandées",
            self.creatures_creees,
            self.creatures_demandees,
            self.granules_creees,
            self.granules_demandees
        );
        if self.energie_manquante > Energie::ZERO {
            message.push_str(&format!(
                " ; il manque {} d'énergie dans le budget (energie_totale_max)",
                self.energie_manquante
            ));
        } else {
            message.push_str(" ; place insuffisante pour poser toutes les granules");
        }
        Some(message)
    }
}

/// Bilan des créatures depuis le début de la simulation (commande
/// `comparer` de l'atelier).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BilanCreatures {
    /// Créatures nées : au démarrage, puis par reproduction ou par
    /// réensemencement (évolution).
    pub nees: u64,
    /// Créatures encore vivantes.
    pub survivantes: u64,
    /// Somme des âges, en pas : âge à la mort pour les mortes, âge actuel
    /// pour les vivantes.
    pub somme_des_ages: u64,
    /// Granules mangées par toutes les créatures.
    pub granules_mangees: u64,
}

/// Compteurs cumulés depuis le début de la simulation.
#[derive(Debug, Clone, Default)]
struct Cumuls {
    nees: u64,
    morts: u64,
    /// Somme des âges à la mort, en pas.
    somme_ages_morts: u64,
    granules_mangees: u64,
    granules_de_carcasse: u64,
    /// Créatures nées d'un parent (évolution).
    naissances: u64,
    /// Créatures nées par réensemencement (évolution).
    reensemencements: u64,
    /// Les mêmes, par classe (rang de `Classe`).
    reensemencements_par_classe: [u64; 3],
    /// Morsures (prédation).
    morsures: u64,
    /// Créatures mortes tuées (prédation) ; les autres morts sont de faim.
    morts_tuees: u64,
    /// Parmi elles, celles qui étaient juvéniles (étape 5c, croissance).
    /// Mesure seulement : hors de l'empreinte.
    morts_tuees_juveniles: u64,
    /// Énergie assimilée par les mordeurs (morsures et corps des proies).
    energie_predation: Energie,
    /// Compteurs comportementaux passifs (thermomètre d'intelligence, hors empreinte).
    repas_fruits_riches: u64,
    repas_baies_toxiques: u64,
    morsures_embuscade: u64,
    morsures_meute: u64,
    apprentissages_sociaux: u64,
}

/// Compteurs comportementaux passifs (thermomètre d'intelligence, étape 10).
///
/// 100 % en lecture seule : hors de l'empreinte, zéro impact sur la simulation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StatistiquesCognition {
    pub repas_fruits_riches: u64,
    pub repas_baies_toxiques: u64,
    pub morsures_embuscade: u64,
    pub morsures_meute: u64,
    pub apprentissages_sociaux: u64,
}

/// Statistiques de la prédation (étape 5b), cumulées depuis le début.
#[derive(Debug, Clone, PartialEq)]
pub struct StatistiquesPredation {
    pub morsures: u64,
    pub morts_tuees: u64,
    /// Parmi les créatures tuées, celles qui étaient juvéniles (étape 5c,
    /// croissance).
    pub morts_tuees_juveniles: u64,
    pub morts_famine: u64,
    /// Énergie assimilée par les mordeurs, en unités.
    pub energie_predation: f64,
}

/// L'espace 2D simulé, fermé par des murs.
#[derive(Debug, Clone)]
pub struct Monde {
    config: ConfigMonde,
    nombre_de_pas: u64,
    /// Prochain identifiant à attribuer (commence à 1).
    prochain_id: Identifiant,
    /// Générateur du monde (placements, carcasses). Il correspond au flux 0,
    /// d'où des identifiants d'entités à partir de 1.
    generateur: Generateur,
    /// Granules, triées par identifiant croissant. Peut contenir, pendant
    /// un pas, des granules marquées `retiree` (compactées en fin de pas).
    granules: Vec<Granule>,
    /// Somme de l'énergie des granules présentes, tenue à jour à chaque
    /// ajout ou retrait.
    energie_granules: Energie,
    /// Réservoir : énergie libre, pas encore repoussée. Au démarrage, il
    /// contient `energie_totale_max`.
    reservoir: Energie,
    /// `energie_par_granule`, converti une fois pour toutes en millièmes.
    energie_par_granule: Energie,
    /// `creatures.energie_max`, en millièmes.
    energie_max_creature: Energie,
    /// Granules marquées pour retrait pendant le pas en cours.
    retraits_en_attente: bool,
    /// Créatures mortes pendant le pas en cours.
    morts_en_attente: bool,
    /// Fraction de granule en attente de repousse.
    accumulateur_repousse: f32,
    /// Créatures vivantes, triées par identifiant croissant.
    creatures: Vec<Creature>,
    /// Billes d'essai, triées par identifiant croissant.
    billes: Vec<BilleEssai>,
    cumuls: Cumuls,
    grille_granules: GrilleSpatiale,
    /// Vue plate SoA (`xs`, `ys`, `especes`) des granules pour le filtrage SIMD
    /// de la perception (étape 17a), reconstruite paresseusement dès qu'une
    /// granule apparaît ou disparaît.
    grille_granules_vue: GrilleGranulesSoA,
    granules_vue_sale: bool,
    /// Créatures et billes en grille plate CSR (mémoire contiguë L1).
    grille_corps: GrillePlate<EntreeCorps>,
    grille_corps_a_jour: bool,
    /// Sous-grille plate des seules créatures armées (accélère la détection de
    /// danger / peur chez les herbivores sans parcourir les congénères inoffensifs).
    grille_armes: GrillePlate<EntreeCorps>,
    /// Grille spatiale plate des créatures émettant un cri acoustique (étape 17a).
    grille_crieurs: GrillePlate<Crieur>,
    /// Grille spatiale plate des émetteurs vocaux `SignalA/B` (étape 17a).
    grille_emetteurs: GrillePlate<EmetteurSignal>,
    /// Mémoires réutilisées d'un pas à l'autre (évitent des allocations).
    tampon_voisins: Vec<Identifiant>,
    tampon_voisins_rangs: Vec<(Identifiant, u32)>,
    /// Tampon des autres créatures vues (perception, prédation).
    tampon_apercus: Vec<Apercu>,
    ordre_corps: Vec<(Identifiant, Place)>,
    /// Valeurs des neurones pendant l'évaluation d'un cerveau.
    tampon_neurones: Vec<f32>,
    /// Archive (évolution) : les génomes des créatures mortes qui ont laissé
    /// le plus de descendants directs, par descendants décroissants puis
    /// identifiant croissant ; au plus `TAILLE_ARCHIVE`.
    archive: Vec<EntreeArchive>,
    /// Génomes de la population de départ donnée (`nouveau_avec_population`),
    /// dans l'ordre, avec le fondateur partagé de leur groupe quand
    /// `lignee_partagee_depart` est vrai : le plancher des carnivores y puise
    /// quand l'archive n'a aucun carnivore. Vide sinon.
    genomes_depart: Vec<(Genome, Option<Identifiant>)>,
    /// Journal des événements (fichier de rejeu) : `None` quand il n'est
    /// pas tenu. N'influence ni la simulation ni l'empreinte.
    journal: Option<Vec<Evenement>>,
    /// Relevés des créatures mortes depuis le dernier `prendre_bilans_morts`
    /// (étape 5c, diagnostic) : `None` quand ils ne sont pas tenus. Mesure
    /// seulement, hors de l'empreinte.
    bilans_morts: Option<Vec<BilanFinal>>,
    /// Obstacles (étape 5c, deuxième passage) : les murs des fourrés de la
    /// configuration, calculés une fois pour toutes. Vide sans fourré.
    obstacles: Vec<Rectangle>,
    /// Terrain 3D et hydrologie (étape 8b.1) : `None` tant que `terrain.actif`
    /// est faux (empreintes 1–8a inchangées).
    terrain: Option<Terrain>,
    /// Registre déterministe des espèces biologiques actives (étape 10a ; vide
    /// tant que `reproduction.actif` est faux).
    registre_especes: RegistreEspeces,
    /// Grille olfactive basse résolution (étape 10c ; `None` si inactif).
    odeurs: Option<GrilleOdeurs>,
    /// Essaims légers de micro-faune (insectes / plancton, étape 10c ; vide si inactif).
    essaims: Vec<Essaim>,
    /// Grille de fertilité dynamique du sol (Niveau 1 : surpâturage + engrais ; `None` si inactif).
    sol_vivant: Option<SolVivant>,
    /// État dynamique et évolutif des espèces de flore (Niveaux 1 & 2 ; `None` si inactif).
    flore_dynamique: Option<EtatFloreDynamique>,
    /// Nids & abris physiques construits par la faune (étape 12 ; vide si inactif).
    nids: Vec<Nid>,
    /// Télémétrie passive d'information mutuelle du proto-langage et comptage
    /// d'imitations culturelles (étape 13 ; lecture seule hors empreinte).
    stats_proto_langage: StatsProtoLangage,
    /// Pierres manipulables (étape 17c — Palier 3 ; vide si `[outils]` inactif).
    objets: Vec<ObjetOutil>,
    /// Coques dures riches en énergie (étape 17c — Palier 3 ; vide si `[outils]` inactif).
    coques: Vec<CoqueDure>,
    /// Accumulateur de repousse des coques dures.
    accumulateur_coques: f32,
    /// Nombre cumulé de coques dures brisées à l'aide d'une pierre (télémétrie).
    coques_cassees: u64,
    /// Entités physiques combinatoires unifiées (V2.3 — étape 18c).
    objets_physiques: Vec<ObjetPhysique>,
    /// Tampon SoA contigu SIMD/AVX2 des objets physiques (reconstruit 1×/pas, V2.4).
    objets_physiques_soa: ObjetsPhysiquesSoA,
    /// Accumulateurs de repousse des objets moyens et lourds coopératifs.
    accumulateur_obj_moyens: f32,
    accumulateur_obj_lourds: f32,
    /// Compteurs cumulatifs de télémétrie physique V2.3 (hors empreinte).
    objets_fractures: u64,
    objets_fractures_coop: u64,
    objets_lies: u64,
}

impl Monde {
    /// Crée un monde à partir de sa configuration (voir
    /// [`Monde::nouveau_avec_rapport`]), sans rapport de démarrage.
    pub fn nouveau(config: ConfigMonde) -> Result<Self, ErreurConfig> {
        Self::nouveau_avec_rapport(config).map(|(monde, _)| monde)
    }

    /// Crée un monde à partir de sa configuration : vérifie la configuration,
    /// puis, en prenant l'énergie dans le réservoir (qui contient d'abord
    /// tout le budget) : les créatures, puis les granules initiales. Les
    /// billes d'essai viennent ensuite (elles n'ont pas d'énergie).
    ///
    /// Renvoie aussi un rapport de démarrage : si le réservoir ne suffit
    /// pas, il y a moins de créatures ou de granules que demandé.
    pub fn nouveau_avec_rapport(
        config: ConfigMonde,
    ) -> Result<(Self, RapportDemarrage), ErreurConfig> {
        Self::construire(config, None)
    }

    /// Crée un monde dont toutes les créatures sont des **clones** du
    /// génome donné, sans mutation : `creatures.nombre` créatures, placées
    /// comme celles de l'étape 3, mais faites de ce génome au lieu de celui
    /// du type de cerveau de la configuration. Sert à juger un génome
    /// évolué (`meilleur`, `comparer --genome`) : avec le génome de
    /// Braitenberg, c'est exactement le monde de l'étape 3.
    ///
    /// Refusé si le génome est invalide (version inconnue, bornes, cerveau)
    /// ou si la configuration active l'évolution (pas de reproduction ici).
    pub fn nouveau_avec_genome(
        config: ConfigMonde,
        genome: Genome,
    ) -> Result<(Self, RapportDemarrage), ErreurConfig> {
        let mut problemes = Vec::new();
        if config.evolution.actif {
            problemes.push(
                "un monde de clones demande l'évolution inactive (section [evolution], actif = false)"
                    .to_string(),
            );
        }
        if let Err(erreur) = genome.valider() {
            problemes.push(format!("génome refusé : {erreur}"));
        } else if let Err(erreur) = genome.cerveau_avec_options(crate::genome::OptionsCerveau {
            nombre_canaux: config.nombre_canaux(),
            nb_internes_vie: config.vie_interieure.nombre_entrees(),
            avec_cri: config.social.actif,
            avec_niche: config.niche.actif,
            avec_culture: config.culture.actif,
            avec_stereo: config.culture.audition_stereo,
            avec_spectre_vocal: config.culture.spectre_vocal_actif,
            avec_observation: config.culture.observation_comportementale,
            avec_memoire_sociale: config.memoire_sociale.actif,
            avec_memoire_sociale_stereo: config.memoire_sociale.perception_stereo,
            avec_outils: config.outils.actif,
            avec_outils_stereo: config.outils.perception_stereo,
            avec_memoire_rapide: config.memoire_rapide.actif,
            avec_objets_physiques: config.objets_physiques.actif,
            recurrent: config.vie_interieure.memoire_recurrente,
        }) {
            let detail = if !config.predation.actif {
                "dans un monde sans prédation (section [predation], actif = false)"
            } else if !config.vie_interieure.actif {
                "dans un monde sans vie intérieure (section [vie_interieure], actif = false)"
            } else if !config.vie_interieure.memoire_recurrente {
                "dans un monde sans mémoire récurrente (vie_interieure.memoire_recurrente = false)"
            } else {
                "dans ce monde"
            };
            problemes.push(format!("génome refusé {detail} : {erreur}"));
        }
        if !problemes.is_empty() {
            return Err(ErreurConfig { problemes });
        }
        let nombre = config.creatures.nombre;
        Self::construire(config, Some(vec![(genome, nombre)]))
    }

    /// Crée un monde dont la population de départ est faite de **clones**
    /// de plusieurs génomes, sans mutation : `nombre` clones de chaque
    /// génome, dans l'ordre de la liste (les identifiants suivent cet
    /// ordre : les clones du premier génome d'abord). Les positions et
    /// orientations sont tirées comme celles des autres créatures de départ.
    ///
    /// - Avec l'évolution active : remplace les `population_initiale`
    ///   fondateurs au génome de départ (protocole amorcé, Etape-5b §5.3) ;
    ///   chaque clone est son propre fondateur, puis l'évolution suit son
    ///   cours.
    /// - Sans évolution : remplace les `creatures.nombre` créatures de la
    ///   configuration (commande `fuite`, Etape-5b §5.5).
    ///
    /// Refusé si la liste est vide, si elle ne demande aucune créature, ou
    /// si un génome est invalide ou câble un canal que ce monde n'a pas.
    pub fn nouveau_avec_population(
        config: ConfigMonde,
        population: Vec<(Genome, u32)>,
    ) -> Result<(Self, RapportDemarrage), ErreurConfig> {
        let mut problemes = Vec::new();
        if population
            .iter()
            .map(|(_, nombre)| u64::from(*nombre))
            .sum::<u64>()
            == 0
        {
            problemes.push("la population de départ ne demande aucune créature".to_string());
        }
        for (rang, (genome, _)) in population.iter().enumerate() {
            if let Err(erreur) = genome.valider() {
                problemes.push(format!("génome {} refusé : {erreur}", rang + 1));
            } else if let Err(erreur) = genome.cerveau_avec_options(crate::genome::OptionsCerveau {
                nombre_canaux: config.nombre_canaux(),
                nb_internes_vie: config.vie_interieure.nombre_entrees(),
                avec_cri: config.social.actif,
                avec_niche: config.niche.actif,
                avec_culture: config.culture.actif,
                avec_stereo: config.culture.audition_stereo,
                avec_spectre_vocal: config.culture.spectre_vocal_actif,
                avec_observation: config.culture.observation_comportementale,
                avec_memoire_sociale: config.memoire_sociale.actif,
                avec_memoire_sociale_stereo: config.memoire_sociale.perception_stereo,
                avec_outils: config.outils.actif,
                avec_outils_stereo: config.outils.perception_stereo,
                avec_memoire_rapide: config.memoire_rapide.actif,
                avec_objets_physiques: config.objets_physiques.actif,
                recurrent: config.vie_interieure.memoire_recurrente,
            }) {
                let detail = if !config.predation.actif {
                    "dans un monde sans prédation (section [predation], actif = false)"
                } else if !config.vie_interieure.actif {
                    "dans un monde sans vie intérieure (section [vie_interieure], actif = false)"
                } else if !config.vie_interieure.memoire_recurrente {
                    "dans un monde sans mémoire récurrente (vie_interieure.memoire_recurrente = false)"
                } else {
                    "dans ce monde"
                };
                problemes.push(format!("génome {} refusé {detail} : {erreur}", rang + 1));
            }
        }
        if !problemes.is_empty() {
            return Err(ErreurConfig { problemes });
        }
        Self::construire(config, Some(population))
    }

    /// Construit le monde ; `population` : les génomes des créatures de
    /// départ et le nombre de clones de chacun (sinon, celui du type de
    /// cerveau de la configuration, ou le génome de départ si l'évolution
    /// est active).
    fn construire(
        config: ConfigMonde,
        population: Option<Vec<(Genome, u32)>>,
    ) -> Result<(Self, RapportDemarrage), ErreurConfig> {
        config.valider()?;
        let grille_granules =
            GrilleSpatiale::new(config.largeur, config.hauteur, config.taille_cellule_grille);
        let grille_granules_vue =
            GrilleGranulesSoA::new(config.largeur, config.hauteur, config.taille_cellule_grille);
        let grille_corps =
            GrillePlate::new(config.largeur, config.hauteur, config.taille_cellule_grille);
        let grille_armes =
            GrillePlate::new(config.largeur, config.hauteur, config.taille_cellule_grille);
        let pas_cri = (config.social.portee_cri * 0.5).max(config.taille_cellule_grille);
        let grille_crieurs = GrillePlate::new(config.largeur, config.hauteur, pas_cri);
        let pas_sig = (config.culture.portee_signal * 0.5).max(config.taille_cellule_grille);
        let grille_emetteurs = GrillePlate::new(config.largeur, config.hauteur, pas_sig);
        let mut monde = Self {
            generateur: rng::creer(config.graine),
            nombre_de_pas: 0,
            prochain_id: 1,
            granules: Vec::new(),
            energie_granules: Energie::ZERO,
            reservoir: Energie::depuis_unites(config.energie_totale_max),
            energie_par_granule: Energie::depuis_unites(config.energie_par_granule),
            energie_max_creature: Energie::depuis_unites(config.creatures.energie_max),
            retraits_en_attente: false,
            morts_en_attente: false,
            accumulateur_repousse: 0.0,
            creatures: Vec::new(),
            billes: Vec::new(),
            cumuls: Cumuls::default(),
            grille_granules,
            grille_granules_vue,
            granules_vue_sale: true,
            grille_corps,
            grille_corps_a_jour: false,
            grille_armes,
            grille_crieurs,
            grille_emetteurs,
            tampon_voisins: Vec::new(),
            tampon_voisins_rangs: Vec::new(),
            tampon_apercus: Vec::new(),
            ordre_corps: Vec::new(),
            tampon_neurones: Vec::new(),
            archive: Vec::new(),
            genomes_depart: population
                .iter()
                .flatten()
                .map(|(genome, _)| (genome.clone(), None))
                .collect(),
            journal: None,
            bilans_morts: None,
            obstacles: obstacles_des_fourres(&config.fourres),
            terrain: if config.terrain.actif {
                Some(Terrain::generer(
                    config.graine,
                    config.largeur,
                    config.hauteur,
                    &config.terrain,
                ))
            } else {
                None
            },
            registre_especes: RegistreEspeces::default(),
            odeurs: if config.ecologie.actif && config.ecologie.olfaction_active {
                Some(GrilleOdeurs::nouvelle(config.largeur, config.hauteur))
            } else {
                None
            },
            essaims: if config.ecologie.actif && config.ecologie.nombre_essaims > 0 {
                let mut rng_ess = rng::deriver(config.graine ^ 0x4543_4F31, 0);
                Essaim::creer_lot(
                    config.ecologie.nombre_essaims,
                    config.largeur,
                    config.hauteur,
                    &mut rng_ess,
                )
            } else {
                Vec::new()
            },
            sol_vivant: if config.flore.actif && config.flore.sol_vivant {
                Some(SolVivant::nouveau())
            } else {
                None
            },
            flore_dynamique: if config.flore.dynamique_active() {
                Some(EtatFloreDynamique::depuis_config(&config.flore))
            } else {
                None
            },
            nids: Vec::new(),
            stats_proto_langage: StatsProtoLangage::default(),
            objets: Vec::new(),
            coques: Vec::new(),
            accumulateur_coques: 0.0,
            coques_cassees: 0,
            objets_physiques: Vec::new(),
            objets_physiques_soa: ObjetsPhysiquesSoA::default(),
            accumulateur_obj_moyens: 0.0,
            accumulateur_obj_lourds: 0.0,
            objets_fractures: 0,
            objets_fractures_coop: 0,
            objets_lies: 0,
            config,
        };

        if let Some(population) = &population {
            // Population donnée : des clones de chaque génome, dans l'ordre.
            monde.placer_clones(population, false);
        } else if monde.config.evolution.actif {
            // Évolution : des fondateurs au génome de départ (sans câble ;
            // biais tirés avec le générateur du monde).
            for _ in 0..monde.config.evolution.population_initiale {
                let genome = Genome::depart(&monde.config.creatures, &mut monde.generateur);
                let position = monde.position_de_corps_au_hasard(genome.rayon);
                let orientation = monde.generateur.random::<f32>() * TAU;
                if !monde.ajouter_creature(
                    position,
                    orientation,
                    genome,
                    false,
                    OrigineCreature::Depart,
                ) {
                    break; // réservoir insuffisant
                }
            }
        } else {
            // Créatures de l'étape 3 : toutes du même génome, celui du type
            // de cerveau de la configuration.
            let type_cerveau = monde.config.creatures.cerveau;
            let genome = Genome::pour_type(type_cerveau, &monde.config.creatures);
            let nombre = monde.config.creatures.nombre;
            monde.placer_clones(&[(genome, nombre)], type_cerveau == TypeCerveau::Hasard);
        }
        for _ in 0..monde.config.granules_initiales {
            if !monde.reservoir_permet_une_granule() {
                break;
            }
            monde.placer_granule(OrigineGranule::Depart);
        }
        for _ in 0..monde.config.billes_essai {
            monde.ajouter_bille();
        }

        // Énergie nécessaire pour tout créer, comparée au budget.
        let c = &monde.config;
        let energie_initiale = Energie::depuis_unites(c.creatures.energie_initiale);
        let (creatures_demandees, energie_creatures) = match &population {
            // Population donnée : chaque génome avec son propre corps.
            Some(population) => population
                .iter()
                .fold((0u32, 0i64), |(n, e), (genome, nombre)| {
                    let par_creature = energie_initiale + genome.energie_corps(&c.creatures);
                    (
                        n.saturating_add(*nombre),
                        e + par_creature.milliemes() * i64::from(*nombre),
                    )
                }),
            None => {
                let demandees = if c.evolution.actif {
                    c.evolution.population_initiale
                } else {
                    c.creatures.nombre
                };
                // Énergie du corps : celle de la première créature (toutes
                // ont le même génome hors évolution ; avec l'évolution, le
                // génome de départ a le corps de référence).
                let energie_corps = monde.creatures.first().map_or(
                    Energie::depuis_unites(c.creatures.energie_corps),
                    |creature| creature.energie_corps,
                );
                let par_creature = energie_initiale + energie_corps;
                (demandees, par_creature.milliemes() * i64::from(demandees))
            }
        };
        let necessaire = Energie(
            energie_creatures
                + monde.energie_par_granule.milliemes() * i64::from(c.granules_initiales),
        );
        let budget = Energie::depuis_unites(c.energie_totale_max);
        let rapport = RapportDemarrage {
            creatures_demandees,
            creatures_creees: monde.creatures.len() as u32,
            granules_demandees: c.granules_initiales,
            granules_creees: monde.granules.len() as u32,
            energie_manquante: if necessaire > budget {
                necessaire - budget
            } else {
                Energie::ZERO
            },
        };
        Ok((monde, rapport))
    }

    /// Fait avancer la simulation d'un pas (durée : `config.pas_de_temps`).
    pub fn pas(&mut self) {
        let dt = self.config.pas_de_temps;
        self.repousse(dt); // 1
        if self.config.ecologie.actif {
            self.mettre_a_jour_ecologie(dt); // 1 bis (10c : odeurs & micro-faune)
        }
        self.percevoir_et_decider(self.journal.is_some()); // 2 et 3 (fusionnés, chaud en cache L1)
        self.appliquer_forces(); // 4
        self.integrer_et_contraindre(dt); // 5 et 6
        self.reconstruire_grille_corps(); // 7
        self.collisions_entre_corps(); // 8
        self.repas(); // 9
        if self.config.niche.actif {
            self.appliquer_niche(dt); // 9 bis-niche (étape 12 : dépôts, construction & érosion des nids)
        }
        if self.config.predation.actif {
            self.morsures(dt); // 9 bis
        }
        if self.config.culture.actif {
            self.appliquer_culture(dt); // 9 ter (étape 13 : imitation culturelle & mesure proto-langage)
        }
        if self.config.memoire_sociale.actif
            || (self.config.memoire_rapide.actif
                && (self.config.memoire_sociale.kleptoparasitisme_actif
                    || self.config.memoire_rapide.ecologie_sociale_repetee))
        {
            self.appliquer_memoire_sociale(dt); // 9 quater (étapes 17b/18b/19b : mémoire sociale, kleptoparasitisme & jeu social répété)
        }
        if self.config.outils.actif {
            self.appliquer_outils(dt); // 9 quinquies (étape 17c : pierres & coques dures)
        }
        if self.config.objets_physiques.actif {
            self.appliquer_objets_physiques(dt); // 9 sexies (V2.3 — 18c : physique combinatoire unifiée)
        }
        self.depenses(dt); // 10
        if self.config.croissance.active() {
            self.croissance(dt); // 10 bis
        }
        self.morts(); // 11
        if self.config.predation.duree_carcasse > 0.0 {
            self.pourrir_carcasses(dt); // 11 bis
        }
        self.compacter(); // 12
        if self.config.evolution.actif {
            self.reproduction(); // 13
            self.plancher(); // 14
            self.plancher_carnivores(); // 14 bis
        }
        self.nombre_de_pas += 1; // 15
    }

    /// Commence à tenir le **journal** des événements (voir le module
    /// `evenements`) : ceux des pas suivants y seront notés. Un journal
    /// déjà tenu est vidé.
    pub fn activer_journal(&mut self) {
        self.journal = Some(Vec::new());
    }

    /// Commence à garder le relevé de chaque créature qui meurt (étape 5c,
    /// diagnostic) ; l'appelant les prend avec `prendre_bilans_morts`. Sans
    /// effet sur la simulation.
    pub fn activer_bilans_morts(&mut self) {
        self.bilans_morts = Some(Vec::new());
    }

    /// Vide et renvoie les relevés des créatures mortes depuis le dernier
    /// appel, dans l'ordre des morts. Toujours vide s'ils ne sont pas tenus.
    pub fn prendre_bilans_morts(&mut self) -> Vec<BilanFinal> {
        self.bilans_morts
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }

    /// Relevé de la créature de rang `rang`, au pas en cours, avec la fin
    /// donnée.
    fn relever(&self, rang: usize, fin: Fin) -> BilanFinal {
        let c = &self.creatures[rang];
        let predation = &self.config.predation;
        let portee = c
            .plan
            .organes_de_type(TypeOrgane::Oeil)
            .map(|o| o.portee)
            .fold(0.0f32, f32::max);
        let proies_a_portee = self
            .creatures
            .iter()
            .filter(|autre| {
                autre.id != c.id
                    && !autre.morte
                    && predation.peut_mordre(
                        c.corps.rayon,
                        c.fondateur,
                        c.genome.classe(),
                        autre.corps.rayon,
                        autre.fondateur,
                        autre.genome.classe(),
                    )
                    && (autre.corps.position - c.corps.position).norme() <= portee
            })
            .count() as u32;
        // Le mordeur est encore dans la liste (le compactage vient après
        // les morts), même s'il est mort lui aussi pendant ce pas.
        let tueur = c.tuee_par.and_then(|id| {
            let rang = self.creatures.binary_search_by_key(&id, |m| m.id).ok()?;
            let m = &self.creatures[rang];
            Some(Tueur {
                classe: m.genome.classe(),
                rayon: m.corps.rayon,
                juvenile: m.en_croissance,
                meme_lignee: m.fondateur == c.fondateur,
            })
        });
        BilanFinal {
            id: c.id,
            pas: self.nombre_de_pas,
            fin,
            classe: c.genome.classe(),
            generation: c.generation,
            rayon: c.corps.rayon,
            machoire: c.genome.machoire.map_or(0.0, |m| m.taille),
            regime: c.genome.regime,
            age: c.age,
            proies_tuees: c.proies_tuees,
            descendants: c.descendants,
            reserve: c.energie,
            proies_a_portee,
            juvenile: c.en_croissance,
            tueur,
            bilan: c.bilan.clone(),
        }
    }

    /// Relevés des créatures vivantes, par identifiant croissant (étape 5c,
    /// diagnostic) : à prendre en fin de simulation.
    pub fn bilans_vivantes(&self) -> Vec<BilanFinal> {
        (0..self.creatures.len())
            .map(|rang| self.relever(rang, Fin::Vivante))
            .collect()
    }

    /// Cesse de tenir le journal ; les événements qui n'ont pas été pris
    /// sont perdus.
    pub fn desactiver_journal(&mut self) {
        self.journal = None;
    }

    /// Le monde tient-il un journal de ses événements ?
    pub fn est_journalise(&self) -> bool {
        self.journal.is_some()
    }

    /// Vide le journal et renvoie les événements notés depuis le dernier
    /// appel, dans l'ordre où ils se sont produits. Toujours vide si le
    /// journal n'est pas tenu.
    pub fn prendre_evenements(&mut self) -> Vec<Evenement> {
        self.journal
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }

    /// Nombre de pas effectués depuis la création du monde.
    pub fn nombre_de_pas(&self) -> u64 {
        self.nombre_de_pas
    }

    /// Temps simulé écoulé depuis la création du monde, en secondes.
    pub fn temps_simule(&self) -> f64 {
        self.nombre_de_pas as f64 * f64::from(self.config.pas_de_temps)
    }

    /// Configuration avec laquelle le monde a été créé.
    pub fn config(&self) -> &ConfigMonde {
        &self.config
    }

    /// Extrait le jeu courant des paramètres écologiques pilotables par la
    /// boucle méta-évolutive (`genofauna-lab meta`).
    pub fn regles_meta(&self) -> ReglesMeta {
        ReglesMeta::depuis_config(&self.config)
    }

    /// Applique à chaud un nouveau jeu de règles écologiques méta-évolutives
    /// après validation complète.
    ///
    /// Ne modifie jamais la géométrie, le budget `energie_totale_max`, la
    /// grille spatiale ni les paramètres du cerveau, ce qui préserve
    /// strictement l'invariant exact de conservation de l'énergie.
    pub fn appliquer_regles_meta(&mut self, regles: ReglesMeta) -> Result<(), ErreurConfig> {
        let mut candidate = self.config.clone();
        regles.appliquer_a(&mut candidate);
        candidate.valider()?;
        self.config = candidate;
        Ok(())
    }

    /// Applique un profil d'environnement POET (étape 14c) validé au monde
    /// courant, sans modifier le budget d'énergie ni les lois physiques.
    pub fn appliquer_regles_poet(&mut self, regles: ReglesPoet) -> Result<(), ErreurConfig> {
        let mut candidate = self.config.clone();
        regles.appliquer_a(&mut candidate);
        candidate.valider()?;
        self.config = candidate;
        Ok(())
    }

    /// Coupe les béquilles de réensemencement des prédateurs (`carnivores_min`,
    /// `omnivores_min` et `plancher_predateurs_jusqu_a`) afin de mesurer une
    /// coexistence réellement autonome.
    pub fn desactiver_bequilles_predateurs(&mut self) {
        self.config.evolution.carnivores_min = 0;
        self.config.evolution.omnivores_min = 0;
        self.config.evolution.plancher_predateurs_jusqu_a = 0.0;
    }

    /// Dérive de façon déterministe le générateur aléatoire et la graine d'un
    /// monde cloné (héritage lamarckien en PBT), afin que parent et copie
    /// divergent sans partager le même flux aléatoire.
    pub fn deriver_pour_clone(&mut self, nouvelle_graine: u64, flux: u64) {
        self.config.graine = nouvelle_graine;
        self.generateur = rng::deriver(nouvelle_graine, flux);
    }

    /// Terrain 3D de ce monde, s'il est actif (étape 8b.1).
    pub fn terrain(&self) -> Option<&Terrain> {
        self.terrain.as_ref()
    }

    /// Altitude au point `pos` (`0.0` sans terrain actif).
    #[inline]
    pub fn altitude(&self, pos: Vec2) -> f32 {
        self.terrain.as_ref().map_or(0.0, |t| t.hauteur(pos))
    }

    /// Éclairement ambiant courant dans `[lumiere_nuit_min ; 1.0]` (`1.0` sans cycle jour/nuit).
    #[inline]
    pub fn lumiere_ambiante(&self) -> f32 {
        self.config.climat.lumiere(self.temps_simule())
    }

    /// Phase du jour dans `[0 ; 1[` (`0.25` = midi si cycle jour/nuit inactif).
    #[inline]
    pub fn phase_jour(&self) -> f32 {
        self.config.climat.phase_jour(self.temps_simule())
    }

    /// Multiplicateur saisonnier courant du débit de nourriture (`1.0` si symétrique).
    #[inline]
    pub fn facteur_saison_debit(&self) -> f32 {
        self.config
            .climat
            .facteur_saison_debit(self.temps_simule(), self.config.periode_saison_nourriture)
    }

    /// Granules présentes, triées par identifiant.
    pub fn granules(&self) -> &[Granule] {
        &self.granules
    }

    /// Créatures vivantes, triées par identifiant.
    pub fn creatures(&self) -> &[Creature] {
        &self.creatures
    }

    /// Billes d'essai, triées par identifiant.
    pub fn billes(&self) -> &[BilleEssai] {
        &self.billes
    }

    /// Identifiants des granules dont le disque touche le disque de recherche,
    /// triés par identifiant.
    pub fn granules_proches(&self, position: Vec2, rayon: f32) -> Vec<Identifiant> {
        self.grille_granules.voisins(position, rayon)
    }

    /// Supprime la granule `id` et renvoie son énergie, qui retourne au
    /// réservoir. Renvoie `None` si elle n'existe pas (ou plus).
    ///
    /// Appelée de l'extérieur, entre deux pas : le `Vec` est compacté
    /// aussitôt, pour que `granules()` reste exact.
    pub fn retirer_granule(&mut self, id: Identifiant) -> Option<Energie> {
        let rang = self.rang_granule(id)?;
        let energie = self.marquer_granule_retiree(rang);
        self.reservoir += energie;
        self.compacter();
        Some(energie)
    }

    /// Énergie totale du monde, exacte, recalculée à partir de chaque
    /// compartiment (granules une à une, créatures une à une, réservoir).
    /// Doit toujours valoir `energie_totale_max` : c'est l'invariant du
    /// cycle fermé.
    pub fn energie_totale_exacte(&self) -> Energie {
        let granules: Energie = self
            .granules
            .iter()
            .filter(|g| !g.retiree)
            .map(|g| g.energie)
            .sum();
        let creatures: Energie = self.creatures.iter().map(Creature::energie_totale).sum();
        let nids: Energie = self.nids.iter().map(|n| n.energie_structure).sum();
        let coques: Energie = self.coques.iter().map(|c| c.energie).sum();
        let obj_phys: Energie = self
            .objets_physiques
            .iter()
            .map(ObjetPhysique::energie_totale)
            .sum();
        granules + creatures + nids + coques + obj_phys + self.reservoir
    }

    /// Objets physiques combinatoires unifiés présents dans le monde (V2.3 — 18c).
    pub fn objets_physiques(&self) -> &[ObjetPhysique] {
        &self.objets_physiques
    }

    /// Nombre cumulé d'objets physiques fracturés (télémétrie V2.3 — 18c).
    pub fn objets_fractures(&self) -> u64 {
        self.objets_fractures
    }

    /// Nombre cumulé d'objets lourds fracturés par coopération (télémétrie Palier 4).
    pub fn objets_fractures_coop(&self) -> u64 {
        self.objets_fractures_coop
    }

    /// Nombre cumulé de liaisons/ancrages physiques réalisés (télémétrie V2.3 — 18c).
    pub fn objets_lies(&self) -> u64 {
        self.objets_lies
    }

    /// Place un [`ObjetPhysique`] arbitraire dans le monde en prélevant exactement
    /// son `energie_interne + energie_liaison` dans le réservoir (conservation exacte).
    pub fn placer_objet_physique(&mut self, mut obj: ObjetPhysique) -> Option<Identifiant> {
        let cout = obj.energie_totale();
        if self.reservoir < cout {
            return None;
        }
        self.reservoir -= cout;
        let id = self.nouvel_identifiant();
        obj.id = id;
        self.objets_physiques.push(obj);
        Some(id)
    }

    /// Objets outils (pierres) présents dans le monde (étape 17c).
    pub fn objets_outils(&self) -> &[ObjetOutil] {
        &self.objets
    }

    /// Coques dures actuellement intactes dans le monde (étape 17c).
    pub fn coques_dures(&self) -> &[CoqueDure] {
        &self.coques
    }

    /// Nombre cumulé de coques dures cassées à l'aide d'un outil (étape 17c).
    pub fn coques_cassees(&self) -> u64 {
        self.coques_cassees
    }

    /// Nids actifs dans le monde (étape 12 ; vide si `[niche]` est inactif).
    pub fn nids(&self) -> &[Nid] {
        &self.nids
    }

    /// Télémétrie passive d'information mutuelle du proto-langage et
    /// d'imitations culturelles (étape 13).
    pub fn stats_proto_langage(&self) -> &StatsProtoLangage {
        &self.stats_proto_langage
    }

    /// Énergie contenue dans les granules présentes (exacte).
    pub fn energie_granules(&self) -> Energie {
        self.energie_granules
    }

    /// Réservoir : énergie libre, pas encore repoussée.
    pub fn reservoir(&self) -> Energie {
        self.reservoir
    }

    /// Ajuste le réservoir d'un delta exact (millièmes), utilisé uniquement
    /// par l'archipel lors du rééquilibrage climatique entre îlots d'un même
    /// continent (somme des deltas nulle sur le continent).
    pub(crate) fn ajuster_reservoir(&mut self, delta: Energie) {
        self.reservoir += delta;
        debug_assert!(
            self.reservoir >= Energie::ZERO,
            "le rééquilibrage ne doit jamais rendre un réservoir négatif"
        );
    }

    /// Bilan des créatures depuis le début.
    pub fn bilan_creatures(&self) -> BilanCreatures {
        BilanCreatures {
            nees: self.cumuls.nees,
            survivantes: self.creatures.len() as u64,
            somme_des_ages: self.cumuls.somme_ages_morts
                + self.creatures.iter().map(|c| c.age).sum::<u64>(),
            granules_mangees: self.cumuls.granules_mangees,
        }
    }

    /// Archive des génomes (évolution).
    pub fn archive(&self) -> &[EntreeArchive] {
        &self.archive
    }

    /// Nombre d'espèces biologiques actuellement représentées dans le monde
    /// (étape 10a ; `0` tant que `[reproduction]` est inactif).
    pub fn nombre_especes(&self) -> usize {
        self.registre_especes.nombre_actives()
    }

    /// Indique si la reproduction sexuée et la spéciation sont actives.
    pub fn reproduction_sexuee_active(&self) -> bool {
        self.config.reproduction.actif
    }

    /// Instantané des métriques MODES (télémétrie passive, lecture seule).
    pub fn metriques_modes(&self) -> crate::telemetrie::MetriquesModes {
        crate::telemetrie::calculer_modes(&self.creatures, crate::telemetrie::SEUIL_PERSISTANCE_GEN)
    }

    /// Compteurs comportementaux passifs (thermomètre d'intelligence).
    pub fn statistiques_cognition(&self) -> StatistiquesCognition {
        StatistiquesCognition {
            repas_fruits_riches: self.cumuls.repas_fruits_riches,
            repas_baies_toxiques: self.cumuls.repas_baies_toxiques,
            morsures_embuscade: self.cumuls.morsures_embuscade,
            morsures_meute: self.cumuls.morsures_meute,
            apprentissages_sociaux: self.cumuls.apprentissages_sociaux,
        }
    }

    /// Essaims mobiles de micro-faune (insectes / plancton, étape 10c).
    pub fn essaims(&self) -> &[Essaim] {
        &self.essaims
    }

    /// Grille de fertilité dynamique du sol (si `flore.sol_vivant` est actif).
    pub fn sol_vivant(&self) -> Option<&SolVivant> {
        self.sol_vivant.as_ref()
    }

    /// État dynamique et évolutif des espèces de flore (si actif).
    pub fn flore_dynamique(&self) -> Option<&EtatFloreDynamique> {
        self.flore_dynamique.as_ref()
    }

    #[inline]
    fn espece_est_toxique(&self, espece: u8) -> bool {
        if let Some(fd) = &self.flore_dynamique {
            fd.est_toxique(espece)
        } else {
            self.config.flore.est_toxique(espece)
        }
    }

    #[inline]
    fn espece_est_fruit(&self, espece: u8) -> bool {
        if let Some(fd) = &self.flore_dynamique {
            fd.est_fruit(espece)
        } else {
            self.config.flore.est_fruit(espece)
        }
    }

    #[inline]
    fn facteur_energie_espece(&self, espece: u8) -> f32 {
        if let Some(fd) = &self.flore_dynamique {
            fd.facteur_energie(espece)
        } else if self.config.flore.est_fruit(espece) {
            self.config.flore.facteur_energie_fruit
        } else {
            1.0
        }
    }

    #[cfg(test)]
    pub(crate) fn creatures_mut_test(&mut self) -> &mut [Creature] {
        &mut self.creatures
    }

    /// Statistiques de la prédation.
    pub fn statistiques_predation(&self) -> StatistiquesPredation {
        let c = &self.cumuls;
        StatistiquesPredation {
            morsures: c.morsures,
            morts_tuees: c.morts_tuees,
            morts_tuees_juveniles: c.morts_tuees_juveniles,
            morts_famine: c.morts - c.morts_tuees,
            energie_predation: c.energie_predation.en_unites(),
        }
    }

    /// Statistiques de l'évolution.
    pub fn statistiques_evolution(&self) -> StatistiquesEvolution {
        let nombre = self.creatures.len();
        let moyenne = |valeur: &dyn Fn(&Creature) -> f64| {
            if nombre == 0 {
                0.0
            } else {
                self.creatures.iter().map(valeur).sum::<f64>() / nombre as f64
            }
        };
        StatistiquesEvolution {
            naissances: self.cumuls.naissances,
            reensemencements: self.cumuls.reensemencements,
            reensemencements_par_classe: self.cumuls.reensemencements_par_classe,
            generation_moyenne: moyenne(&|c| f64::from(c.generation)),
            generation_max: self
                .creatures
                .iter()
                .map(|c| c.generation)
                .max()
                .unwrap_or(0),
            cables_actifs_moyens: moyenne(&|c| c.genome.nombre_cables_actifs() as f64),
            neurones_caches_moyens: moyenne(&|c| c.genome.neurones_caches.len() as f64),
            paires_yeux_moyennes: moyenne(&|c| c.genome.paires_yeux.len() as f64),
            rayon_moyen: moyenne(&|c| f64::from(c.genome.rayon)),
            pas_vecus: self.bilan_creatures().somme_des_ages,
        }
    }

    /// Statistiques instantanées.
    pub fn statistiques(&self) -> Statistiques {
        let dt = f64::from(self.config.pas_de_temps);
        let energie_creatures: Energie = self.creatures.iter().map(Creature::energie_totale).sum();
        let energie_nids: Energie = self.nids.iter().map(|n| n.energie_structure).sum();
        let energie_coques: Energie = self.coques.iter().map(|c| c.energie).sum();
        let reserves: Energie = self.creatures.iter().map(|c| c.energie).sum();
        let energie_totale = self.energie_granules
            + energie_creatures
            + energie_nids
            + energie_coques
            + self.reservoir;
        let moyenne = |total: f64, nombre: u64| {
            if nombre == 0 {
                0.0
            } else {
                total / nombre as f64
            }
        };
        Statistiques {
            pas: self.nombre_de_pas,
            temps_simule: self.nombre_de_pas as f64 * dt,
            nombre_granules: self.granules.len(),
            energie_granules: self.energie_granules.en_unites(),
            energie_totale: energie_totale.en_unites(),
            reservoir: self.reservoir.en_unites(),
            nombre_creatures: self.creatures.len(),
            energie_creatures: energie_creatures.en_unites(),
            energie_moyenne_vivantes: moyenne(reserves.en_unites(), self.creatures.len() as u64),
            granules_mangees: self.cumuls.granules_mangees,
            morts: self.cumuls.morts,
            granules_de_carcasse: self.cumuls.granules_de_carcasse,
            duree_de_vie_moyenne_mortes: moyenne(
                self.cumuls.somme_ages_morts as f64 * dt,
                self.cumuls.morts,
            ),
            nombre_billes: self.billes.len(),
            // fold à partir de +0 : la somme vide d'un `sum()` de f32 vaut −0.
            energie_cinetique_billes: self
                .billes
                .iter()
                .map(|b| b.corps.energie_cinetique())
                .fold(0.0, |total, e| total + e),
        }
    }

    /// Empreinte déterministe de tout l'état du monde (FNV-1a) : deux mondes
    /// identiques ont la même empreinte, sur la même machine.
    pub fn empreinte(&self) -> u64 {
        let mut e = Empreinte::new();
        e.ecrire_u64(self.nombre_de_pas);
        e.ecrire_u64(self.prochain_id);
        e.ecrire_i64(self.energie_granules.milliemes());
        e.ecrire_i64(self.reservoir.milliemes());
        e.ecrire_f32(self.accumulateur_repousse);
        e.ecrire_u128(self.generateur.get_word_pos());
        let c = &self.cumuls;
        for valeur in [
            c.nees,
            c.morts,
            c.somme_ages_morts,
            c.granules_mangees,
            c.granules_de_carcasse,
        ] {
            e.ecrire_u64(valeur);
        }

        e.ecrire_u64(self.granules.len() as u64);
        for granule in &self.granules {
            e.ecrire_u64(granule.id);
            e.ecrire_f32(granule.position.x);
            e.ecrire_f32(granule.position.y);
            e.ecrire_i64(granule.energie.milliemes());
        }

        e.ecrire_u64(self.creatures.len() as u64);
        for creature in &self.creatures {
            e.ecrire_u64(creature.id);
            ecrire_corps(&mut e, &creature.corps);
            e.ecrire_i64(creature.energie.milliemes());
            e.ecrire_i64(creature.energie_corps.milliemes());
            e.ecrire_u64(creature.age);
            e.ecrire_u64(creature.granules_mangees);
            e.ecrire_i64(creature.energie_mangee.milliemes());
            for &commande in &creature.commandes {
                e.ecrire_f32(commande);
            }
            e.ecrire_u128(creature.generateur.get_word_pos());
        }

        e.ecrire_u64(self.billes.len() as u64);
        for bille in &self.billes {
            e.ecrire_u64(bille.id);
            ecrire_corps(&mut e, &bille.corps);
            e.ecrire_u128(bille.generateur.get_word_pos());
        }

        // Évolution : seulement si elle est active, pour que les mondes des
        // étapes précédentes gardent leurs empreintes.
        if self.config.evolution.actif {
            e.ecrire_u64(self.cumuls.naissances);
            e.ecrire_u64(self.cumuls.reensemencements);
            for creature in &self.creatures {
                e.ecrire_u64(creature.parent.unwrap_or(0));
                e.ecrire_u64(u64::from(creature.generation));
                e.ecrire_u64(creature.fondateur);
                e.ecrire_u64(u64::from(creature.descendants));
                ecrire_genome(&mut e, &creature.genome);
            }
            e.ecrire_u64(self.archive.len() as u64);
            for entree in &self.archive {
                e.ecrire_u64(entree.id);
                e.ecrire_u64(u64::from(entree.descendants));
            }
        }
        // Prédation : seulement si elle est active (étape 5b).
        if self.config.predation.actif {
            for creature in &self.creatures {
                let taille = creature.genome.machoire.map_or(-1.0, |m| m.taille);
                e.ecrire_f32(taille);
                e.ecrire_f32(creature.genome.regime);
                e.ecrire_u64(u64::from(creature.proies_tuees));
            }
            e.ecrire_u64(self.cumuls.morsures);
            e.ecrire_u64(self.cumuls.morts_tuees);
            e.ecrire_i64(self.cumuls.energie_predation.milliemes());
        }
        // Vie intérieure : seulement si elle est active (étape 7a).
        if self.config.vie_interieure.actif {
            for creature in &self.creatures {
                e.ecrire_f32(creature.faim);
                e.ecrire_f32(creature.peur);
                e.ecrire_f32(creature.fatigue);
            }
        }
        // Mémoire récurrente CTRNN : seulement si elle est active (étape 7b).
        if self.config.vie_interieure.memoire_recurrente {
            for creature in &self.creatures {
                for n in &creature.genome.neurones_caches {
                    e.ecrire_f32(n.tau);
                }
                e.ecrire_u64(creature.etats_caches.len() as u64);
                for &h in &creature.etats_caches {
                    e.ecrire_f32(h);
                }
            }
        }
        // Flore diversifiée & DeltaNet : seulement si actif (étape 8b.3a).
        if self.config.flore.actif {
            for granule in &self.granules {
                e.ecrire_u64(u64::from(granule.espece));
            }
            for creature in &self.creatures {
                e.ecrire_f32(creature.genome.plasticite_delta);
                for v in creature.memoire_delta.valences() {
                    e.ecrire_f32(v);
                }
            }
        }
        // Carapace & vie sociale : seulement si actif (étape 8b.3b).
        if self.config.social.actif {
            for creature in &self.creatures {
                e.ecrire_f32(creature.genome.carapace);
                e.ecrire_f32(creature.genome.biais_cri);
                e.ecrire_f32(creature.cri);
            }
        }
        // Vie aquatique & amphibie : seulement si actif (étape 8b.3c).
        if self.config.terrain.actif && self.config.terrain.vie_aquatique {
            for creature in &self.creatures {
                e.ecrire_f32(creature.genome.aquatique);
            }
        }
        // Faune aérienne / vol 3D : seulement si actif (étape 9a).
        if self.config.vol.actif {
            for creature in &self.creatures {
                e.ecrire_f32(creature.genome.vol);
                e.ecrire_f32(creature.hauteur_vol);
            }
        }
        // Reproduction sexuée & spéciation : seulement si actif (étape 10a).
        if self.config.reproduction.actif {
            e.ecrire_u64(self.registre_especes.nombre_actives() as u64);
            for creature in &self.creatures {
                e.ecrire_u64(u64::from(creature.espece_id));
            }
        }
        // Cognition avancée 10b : seulement si actif.
        if self.config.cognition.actif {
            for creature in &self.creatures {
                e.ecrire_f32(creature.genome.camouflage);
            }
        }
        // Écologie avancée 10c : seulement si actif.
        if self.config.ecologie.actif {
            for creature in &self.creatures {
                e.ecrire_f32(creature.genome.venin);
                e.ecrire_f32(creature.empoisonnement);
            }
        }
        // Construction de niche physique : seulement si actif (étape 12).
        if self.config.niche.actif {
            e.ecrire_u64(self.nids.len() as u64);
            for nid in &self.nids {
                e.ecrire_u64(nid.id);
                e.ecrire_f32(nid.position.x);
                e.ecrire_f32(nid.position.y);
                e.ecrire_i64(nid.energie_structure.milliemes());
                e.ecrire_u64(u64::from(nid.espece_id));
                e.ecrire_u64(nid.fondateur);
                e.ecrire_u64(u64::from(nid.depots_caches));
            }
            for creature in &self.creatures {
                e.ecrire_f32(creature.genome.biais_niche);
                e.ecrire_i64(creature.energie_transportee.milliemes());
                e.ecrire_f32(creature.action_niche);
                e.ecrire_u64(u64::from(creature.cooldown_niche));
            }
        }
        // Communication multi-canaux & culture : seulement si actif (étape 13).
        if self.config.culture.actif {
            for creature in &self.creatures {
                e.ecrire_f32(creature.genome.biais_signal_a);
                e.ecrire_f32(creature.genome.biais_signal_b);
                e.ecrire_f32(creature.signal_a);
                e.ecrire_f32(creature.signal_b);
                e.ecrire_f32(creature.ecoute_a);
                e.ecrire_f32(creature.ecoute_b);
            }
        }
        // Mémoire sociale individuelle : seulement si actif (étape 17b — Palier 2).
        if self.config.memoire_sociale.actif {
            for creature in &self.creatures {
                e.ecrire_f32(creature.genome.memoire_sociale);
                for ent in creature.memoire_sociale.entrees() {
                    e.ecrire_u64(ent.id_autre);
                    e.ecrire_f32(ent.reputation);
                    e.ecrire_f32(ent.familiarite);
                }
            }
        }
        // Objets manipulables & coques dures : seulement si actif (étape 17c — Palier 3).
        if self.config.outils.actif {
            e.ecrire_u64(self.objets.len() as u64);
            for obj in &self.objets {
                e.ecrire_u64(obj.id);
                e.ecrire_f32(obj.position.x);
                e.ecrire_f32(obj.position.y);
                e.ecrire_u64(obj.porteur.unwrap_or(0));
            }
            e.ecrire_u64(self.coques.len() as u64);
            for coq in &self.coques {
                e.ecrire_u64(coq.id);
                e.ecrire_f32(coq.position.x);
                e.ecrire_f32(coq.position.y);
                e.ecrire_i64(coq.energie.milliemes());
            }
            for creature in &self.creatures {
                e.ecrire_f32(creature.genome.biais_outil);
                e.ecrire_u64(creature.objet_porte.unwrap_or(0));
                e.ecrire_f32(creature.action_outil);
                e.ecrire_u64(u64::from(creature.cooldown_outil));
            }
        }
        // Méta-plasticité locale V2.1 : seulement si actif (étape 18a).
        if self.config.cognition.actif && self.config.cognition.meta_plasticite_active {
            for creature in &self.creatures {
                e.ecrire_f32(creature.neuromodulateur);
                e.ecrire_u64(creature.genome.regles_plasticite.len() as u64);
                for r in &creature.genome.regles_plasticite {
                    e.ecrire_f32(r.plasticite.eta);
                    e.ecrire_f32(r.plasticite.a);
                    e.ecrire_f32(r.plasticite.b);
                    e.ecrire_f32(r.plasticite.c);
                    e.ecrire_f32(r.plasticite.d);
                    e.ecrire_f32(r.plasticite.tau_eligibilite);
                }
                e.ecrire_u64(creature.genome.modulateurs_internes.len() as u64);
                for &id_mod in &creature.genome.modulateurs_internes {
                    e.ecrire_u64(u64::from(id_mod));
                }
                if let Pilote::Cerveau(cerveau) = &creature.pilote {
                    for &(_, poids) in cerveau.liens_actifs() {
                        e.ecrire_f32(poids);
                    }
                    for &trace in cerveau.traces_eligibilite() {
                        e.ecrire_f32(trace);
                    }
                }
            }
        }
        // Mémoire rapide V2.2 : seulement si actif (étape 18b).
        if self.config.memoire_rapide.actif {
            for creature in &self.creatures {
                e.ecrire_f32(creature.genome.capacite_memoire_rapide);
                e.ecrire_f32(creature.genome.biais_memoire_porte);
                e.ecrire_f32(creature.genome.biais_memoire_val0);
                e.ecrire_f32(creature.genome.biais_memoire_val1);
                e.ecrire_f32(creature.neuromodulateur);
                for &s in &creature.signature_individuelle {
                    e.ecrire_f32(s);
                }
                if let Some(mr) = creature.memoire_rapide.as_deref() {
                    for slot in mr.emplacements() {
                        e.ecrire_f32(slot.force);
                        for &c in &slot.cle {
                            e.ecrire_f32(c);
                        }
                        for &v in &slot.valeur {
                            e.ecrire_f32(v);
                        }
                    }
                }
            }
        }
        // Physique combinatoire unifiée V2.3 : seulement si actif (étape 18c).
        if self.config.objets_physiques.actif {
            for creature in &self.creatures {
                e.ecrire_f32(creature.genome.biais_prehension);
                e.ecrire_f32(creature.genome.biais_impulsion);
                e.ecrire_f32(creature.genome.biais_liaison);
                e.ecrire_u64(creature.objet_physique_porte.unwrap_or(0));
            }
            e.ecrire_u64(self.objets_physiques.len() as u64);
            for obj in &self.objets_physiques {
                e.ecrire_u64(obj.id);
                e.ecrire_f32(obj.position.x);
                e.ecrire_f32(obj.position.y);
                e.ecrire_f32(obj.vitesse.x);
                e.ecrire_f32(obj.vitesse.y);
                e.ecrire_f32(obj.masse);
                e.ecrire_f32(obj.integrite);
                e.ecrire_i64(obj.energie_interne.milliemes());
                e.ecrire_i64(obj.energie_liaison.milliemes());
                e.ecrire_u64(obj.porteur.unwrap_or(0));
                e.ecrire_u64(obj.lie_a.unwrap_or(0));
            }
        }
        // Spectre vocal continu & modularité protégée V2.4 : seulement si actif (étape 18d).
        if (self.config.culture.actif
            && (self.config.culture.spectre_vocal_actif
                || self.config.culture.observation_comportementale))
            || (self.config.cognition.actif && self.config.cognition.modularite_protegee)
        {
            for creature in &self.creatures {
                for &b in &creature.bandes_vocales {
                    e.ecrire_f32(b);
                }
                for &bv in &creature.genome.biais_vocal {
                    e.ecrire_f32(bv);
                }
                for &t in &creature.genome.taux_mutation_modules {
                    e.ecrire_f32(t);
                }
            }
        }
        e.valeur()
    }

    // --- Étapes d'un pas ---------------------------------------------------

    /// 1 bis. Écologie 10c : évaporation/dépôt des traces olfactives et dérive +
    ///        micro-récolte des essaims d'insectes/plancton (conservation stricte).
    fn mettre_a_jour_ecologie(&mut self, dt: f32) {
        if let Some(odeurs) = &mut self.odeurs {
            odeurs.evaporer(dt, self.config.ecologie.duree_odeur);
            let depot = (0.35 * dt).min(0.25);
            for c in &self.creatures {
                if c.morte {
                    continue;
                }
                match c.genome.classe() {
                    Classe::Carnivore => odeurs.deposer_danger(c.corps.position, depot),
                    Classe::Herbivore => {
                        odeurs.deposer_proie(c.corps.position, depot);
                        if c.peur > 0.5 {
                            odeurs.deposer_danger(c.corps.position, depot * 0.5);
                        }
                    }
                    Classe::Omnivore => odeurs.deposer_proie(c.corps.position, depot * 0.6),
                }
            }
            for g in &self.granules {
                if !g.retiree && g.origine == OrigineGranule::Carcasse {
                    odeurs.deposer_proie(g.position, depot * 1.2);
                }
            }
            if self.config.ecologie.niche_omnivore {
                for ess in &self.essaims {
                    odeurs.deposer_proie(ess.position, depot * 0.8);
                }
            }
        }
        if !self.essaims.is_empty() {
            let l = self.config.largeur;
            let h = self.config.hauteur;
            let pas = self.nombre_de_pas;
            for (rang, ess) in self.essaims.iter_mut().enumerate() {
                ess.avancer(dt, l, h, pas, rang);
            }
            let r_ess = self.config.ecologie.rayon_essaim;
            let r_ess2 = r_ess * r_ess;
            let niche_omni = self.config.ecologie.niche_omnivore;
            let gain_pas = Energie::depuis_unites(self.config.ecologie.energie_essaim_par_s * dt);
            if gain_pas > Energie::ZERO && self.reservoir > Energie::ZERO {
                let energie_max = self.energie_max_creature;
                for c in &mut self.creatures {
                    if c.morte || c.energie >= energie_max || self.reservoir <= Energie::ZERO {
                        continue;
                    }
                    let gain_creature = if niche_omni {
                        if c.genome.classe() != Classe::Omnivore {
                            continue;
                        }
                        let f = crate::ecologie::ConfigEcologie::facteur_niche_omnivore(
                            c.genome.regime,
                        );
                        gain_pas.part(f)
                    } else {
                        gain_pas
                    };
                    if gain_creature == Energie::ZERO {
                        continue;
                    }
                    let pos = c.corps.position;
                    let touche = self
                        .essaims
                        .iter()
                        .any(|e| (e.position - pos).norme_carre() <= r_ess2);
                    if touche {
                        let place = (energie_max - c.energie).max(Energie::ZERO);
                        let pris = gain_creature.min(place).min(self.reservoir);
                        if pris > Energie::ZERO {
                            self.reservoir -= pris;
                            c.energie += pris;
                            c.energie_mangee += pris;
                        }
                    }
                }
            }
        }
    }

    /// 1. Repousse : l'accumulateur reçoit `debit × dt` (modulé par la saison
    ///    asymétrique si configurée) ; une granule naît par unité accumulée,
    ///    tant que le réservoir le permet.
    fn repousse(&mut self, dt: f32) {
        if let Some(sol) = &mut self.sol_vivant {
            sol.regenerer(dt, self.config.flore.temps_regeneration_sol);
        }
        if self.config.flore.defense_adaptative
            && let Some(fd) = &mut self.flore_dynamique
        {
            fd.evoluer_pas(dt, self.config.flore.temps_relachement_flore);
        }
        if self.config.flore.actif && self.config.flore.flore_evolutive {
            self.faner_vieilles_baies_toxiques();
            self.disperser_graines_endozoochorie();
        }
        let debit = if self.config.climat.amplitude_saison_debit > 0.0
            && self.config.periode_saison_nourriture > 0.0
        {
            self.config.debit_nourriture * self.facteur_saison_debit()
        } else {
            self.config.debit_nourriture
        };
        self.accumulateur_repousse += debit * dt;
        while self.accumulateur_repousse >= 1.0 {
            // Réservoir insuffisant, ou aucune place trouvée : on plafonne
            // l'accumulateur à 1 pour éviter une rafale de repousse plus tard.
            if !self.reservoir_permet_une_granule()
                || !self.placer_granule(OrigineGranule::Repousse)
            {
                self.accumulateur_repousse = self.accumulateur_repousse.min(1.0);
                return;
            }
            self.accumulateur_repousse -= 1.0;
        }
    }

    /// Fait faner les vieilles baies toxiques non mangées (> 120 s simulées)
    /// pour renvoyer leur énergie au réservoir et empêcher qu'elles ne
    /// monopolisent le budget énergétique du monde.
    fn faner_vieilles_baies_toxiques(&mut self) {
        let age_max_pas = (120.0 / self.config.pas_de_temps).round().max(1.0) as u32;
        let mut a_retirer: Vec<usize> = Vec::new();
        for rang in 0..self.granules.len() {
            if self.granules[rang].retiree
                || self.granules[rang].origine == OrigineGranule::Carcasse
            {
                continue;
            }
            let esp = self.granules[rang].espece;
            if self.espece_est_toxique(esp) {
                self.granules[rang].age += 1;
                if self.granules[rang].age >= age_max_pas {
                    a_retirer.push(rang);
                }
            }
        }
        for rang in a_retirer {
            let e = self.marquer_granule_retiree(rang);
            self.reservoir += e;
        }
    }

    /// Niveau 2 (endozoochorie) : les créatures ayant mangé un fruit riche
    /// sèment sa graine quelques secondes plus tard là où elles se trouvent,
    /// financée par le réservoir (conservation exacte de l'énergie).
    fn disperser_graines_endozoochorie(&mut self) {
        let mut a_semer: Vec<(Vec2, u8)> = Vec::new();
        for c in &mut self.creatures {
            if c.morte {
                continue;
            }
            if let Some((espece, restants)) = c.graine_transportee {
                if restants <= 1 {
                    c.graine_transportee = None;
                    a_semer.push((c.corps.position, espece));
                } else {
                    c.graine_transportee = Some((espece, restants - 1));
                }
            }
        }
        for (centre, espece) in a_semer {
            if !self.reservoir_permet_une_granule() {
                break;
            }
            let Some(pos) = self.place_dans_disque(centre, 4.0) else {
                continue;
            };
            if let Some(terrain) = &self.terrain
                && !terrain.granule_autorisee(pos)
            {
                continue;
            }
            let facteur = self.facteur_energie_espece(espece);
            let e_cible = Energie::depuis_unites(self.config.energie_par_granule * facteur);
            let (esp_final, energie) = if self.reservoir >= e_cible {
                (espece, e_cible)
            } else {
                (0, self.energie_par_granule)
            };
            self.reservoir -= energie;
            self.creer_granule_complete(pos, OrigineGranule::Repousse, esp_final, energie);
            if esp_final > 0
                && self.generateur.random::<f32>() < self.config.flore.proba_mutation_flore
                && let Some(fd) = &mut self.flore_dynamique
            {
                fd.muter_espece(esp_final, &mut self.generateur);
            }
        }
    }

    /// 2 et 3. Perception + évaluation des cerveaux fusionnées en une seule
    ///         passe par créature : garde `entrees` chaud en cache L1 et divise
    ///         par deux les synchronisations `rayon` en mode parallèle.
    fn percevoir_et_decider(&mut self, tous_canaux: bool) {
        let nombre_canaux = self.config.nombre_canaux();
        let social_actif = self.config.social.actif;
        let dt_pas = self.config.pas_de_temps;
        if self.granules_vue_sale {
            self.grille_granules_vue.reconstruire(
                self.granules
                    .iter()
                    .filter(|g| !g.retiree)
                    .map(|g| (g.position, g.espece)),
            );
            self.granules_vue_sale = false;
        }
        let mut apercus = std::mem::take(&mut self.tampon_apercus);
        apercus.clear();
        if (self.config.predation.actif
            || self.config.memoire_sociale.actif
            || self.config.memoire_rapide.actif)
            && !self.grille_corps_a_jour
        {
            self.reconstruire_grille_corps();
        }
        let mut rayon_max_arme = 0.0f32;
        if self.config.predation.actif {
            let cognition_actif = self.config.cognition.actif;
            let cognition = &self.config.cognition;
            let niche_actif_vis = self.config.niche.actif;
            let dissim_nid = self.config.niche.dissimulation_nid;
            apercus.extend(self.creatures.iter().map(|c| {
                let arme = c.genome.machoire.is_some();
                if arme && c.corps.rayon > rayon_max_arme {
                    rayon_max_arme = c.corps.rayon;
                }
                let mut vis = if cognition_actif && c.genome.camouflage > 0.0 {
                    cognition.facteur_visibilite(c.genome.camouflage, c.corps.vitesse.norme())
                } else {
                    1.0
                };
                if niche_actif_vis && c.abri_nid > 0.0 {
                    vis *= (1.0 - dissim_nid * c.abri_nid).clamp(0.05, 1.0);
                }
                Apercu {
                    id: c.id,
                    rayon: c.corps.rayon,
                    arme,
                    lignee: c.fondateur,
                    classe: c.genome.classe(),
                    cri: c.cri,
                    facteur_visibilite: vis,
                }
            }));
            self.grille_armes.reconstruire(
                0.0,
                self.creatures
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.genome.machoire.is_some())
                    .map(|(rang, c)| {
                        (
                            c.corps.position,
                            EntreeCorps {
                                id: c.id,
                                position: c.corps.position,
                                rayon: c.corps.rayon,
                                rang: rang as u32,
                            },
                        )
                    }),
            );
            if social_actif && self.config.social.portee_cri > 0.0 {
                self.grille_crieurs.reconstruire(
                    0.0,
                    self.creatures
                        .iter()
                        .filter(|c| c.cri > crate::social::SEUIL_CRI_ACOUSTIQUE)
                        .map(|c| {
                            (
                                c.corps.position,
                                Crieur {
                                    id: c.id,
                                    position: c.corps.position,
                                    cri: c.cri,
                                    classe: c.genome.classe(),
                                },
                            )
                        }),
                );
            }
        }
        let predation = &self.config.predation;
        let social = &self.config.social;
        let cognition = &self.config.cognition;
        let portee_cri = social.portee_cri;
        let vie_interieure_actif = self.config.vie_interieure.actif;
        let facteur_peur = if vie_interieure_actif {
            (-self.config.pas_de_temps / self.config.vie_interieure.duree_peur).exp()
        } else {
            0.0
        };
        let inv_energie_max = 1.0 / (self.energie_max_creature.milliemes().max(1) as f32);
        let jour_actif = self.config.climat.duree_jour > 0.0;
        let lumiere = if jour_actif {
            self.config.climat.lumiere(self.temps_simule())
        } else {
            1.0
        };
        let climat = &self.config.climat;
        let flore_actif = self.config.flore.actif;
        let poids_olfaction = if self.config.ecologie.actif && self.config.ecologie.olfaction_active
        {
            self.config.ecologie.poids_olfaction
        } else {
            0.0
        };
        let odeurs = self.odeurs.as_ref();
        let vol = &self.config.vol;
        let niche = &self.config.niche;
        let niche_actif = niche.actif;
        let culture = &self.config.culture;
        let culture_actif = culture.actif;
        let memoire_sociale_cfg = &self.config.memoire_sociale;
        let memoire_sociale_actif = memoire_sociale_cfg.actif;
        let outils_cfg = &self.config.outils;
        let outils_actif = outils_cfg.actif;
        let memoire_rapide_cfg = &self.config.memoire_rapide;
        let memoire_rapide_actif = memoire_rapide_cfg.actif;
        let objets_phys_cfg = &self.config.objets_physiques;
        let objets_phys_actif = objets_phys_cfg.actif;
        let signatures_par_rang: Vec<[f32; DIM_CLE_MEMOIRE]> = if memoire_rapide_actif {
            self.creatures
                .iter()
                .map(|c| c.signature_individuelle)
                .collect()
        } else {
            Vec::new()
        };
        let spectre_vocal_actif = culture_actif && culture.spectre_vocal_actif;
        let observation_active = culture_actif && culture.observation_comportementale;
        let actions_observables: Vec<ActionObservable> = if observation_active {
            self.creatures
                .iter()
                .map(|c| {
                    let portage = if c.objet_physique_porte.is_some()
                        || c.objet_porte.is_some()
                        || c.energie_transportee > Energie::ZERO
                    {
                        1.0
                    } else {
                        0.0
                    };
                    let impulsion = c.action_impulsion.max(c.action_outil).max(c.action_liaison);
                    let vocale = c
                        .signal_a
                        .max(c.signal_b)
                        .max(c.bandes_vocales[0])
                        .max(c.bandes_vocales[1])
                        .max(c.bandes_vocales[2]);
                    ActionObservable {
                        portage,
                        impulsion,
                        vocale,
                        valence: c.neuromodulateur,
                    }
                })
                .collect()
        } else {
            Vec::new()
        };
        if objets_phys_actif {
            self.objets_physiques_soa
                .reconstruire(&self.objets_physiques, objets_phys_cfg);
        }
        let a_objet_ancre_liaison = objets_phys_actif
            && objets_phys_cfg.rayon_abri_liaison > 0.0
            && self
                .objets_physiques
                .iter()
                .any(|o| o.ancre && o.porteur.is_none() && o.energie_liaison > Energie::ZERO);
        if culture_actif && culture.portee_signal > 0.0 {
            self.grille_emetteurs.reconstruire(
                0.0,
                self.creatures
                    .iter()
                    .filter(|c| {
                        c.signal_a >= SEUIL_SIGNAL_VOCAL
                            || c.signal_b >= SEUIL_SIGNAL_VOCAL
                            || (spectre_vocal_actif && c.bandes_vocales.iter().any(|&v| v >= 0.10))
                    })
                    .map(|c| {
                        (
                            c.corps.position,
                            EmetteurSignal {
                                id: c.id,
                                position: c.corps.position,
                                signal_a: c.signal_a,
                                signal_b: c.signal_b,
                                bandes_vocales: c.bandes_vocales,
                                espece_id: c.espece_id,
                                classe: c.genome.classe(),
                            },
                        )
                    }),
            );
        }
        let idx_sortie_niche = 2 + usize::from(social_actif);
        let idx_sortie_signal_a = idx_sortie_niche + usize::from(niche_actif);
        let idx_sortie_outil = idx_sortie_signal_a + culture.sorties_supplementaires();
        let idx_sortie_mem_rap = idx_sortie_outil + usize::from(outils_actif);
        let idx_sortie_obj_phys = idx_sortie_mem_rap + if memoire_rapide_actif { 3 } else { 0 };
        let signatures_ref = signatures_par_rang.as_slice();
        let actions_obs_ref = actions_observables.as_slice();
        let nids_ref = self.nids.as_slice();
        let objets_ref = self.objets.as_slice();
        let coques_ref = self.coques.as_slice();
        let objets_phys_ref = self.objets_physiques.as_slice();
        let objets_phys_soa = &self.objets_physiques_soa;
        let grille_emetteurs = &self.grille_emetteurs;
        let grille_granules = &self.grille_granules_vue;
        let grille_corps = &self.grille_corps;
        let grille_armes = &self.grille_armes;
        let apercus_ref = apercus.as_slice();
        let grille_crieurs = &self.grille_crieurs;

        let percevoir_et_decider_une = |tampon: &mut Vec<f32>, creature: &mut Creature| {
            // --- Phase 2 : perception ---
            if vie_interieure_actif {
                creature.faim =
                    (1.0 - creature.energie.milliemes() as f32 * inv_energie_max).clamp(0.0, 1.0);
                creature.peur *= facteur_peur;
            }
            let (masque, masque_conn): (u128, u128) = if tous_canaux {
                (u128::MAX, u128::MAX)
            } else {
                match &creature.pilote {
                    Pilote::Cerveau(cerveau) => (
                        cerveau.masque_entrees_lues(),
                        cerveau.masque_entrees_connectees(),
                    ),
                    Pilote::Hasard => (0, 0),
                }
            };
            let peut_etre_mordue = rayon_max_arme > 0.0
                && creature.corps.rayon <= rayon_max_arme * predation.rapport_taille_max;
            let besoin_danger_peur = vie_interieure_actif && nombre_canaux >= 3 && peut_etre_mordue;
            let ori_corps = creature.corps.orientation;
            let (sin_corps, cos_corps) =
                if masque != 0 || masque_conn != 0 || besoin_danger_peur || culture_actif {
                    ori_corps.sin_cos()
                } else {
                    (0.0, 1.0)
                };
            if masque == 0 && masque_conn == 0 && !besoin_danger_peur {
                if vie_interieure_actif {
                    let base = creature.yeux_precalcules.len() * nombre_canaux;
                    creature.entrees[base] = creature.faim;
                    creature.entrees[base + 1] = creature.peur;
                    creature.entrees[base + 2] = creature.fatigue;
                }
            } else {
                let (moi, mon_rayon, ma_lignee, ma_classe) = (
                    creature.id,
                    creature.corps.rayon,
                    creature.fondateur,
                    creature.genome.classe(),
                );
                let pos_corps = creature.corps.position;
                let mut facteur_portee = if jour_actif {
                    climat.facteur_vue(lumiere, creature.genome.vision_nocturne)
                } else {
                    1.0
                };
                if vol.actif && creature.hauteur_vol > 0.1 {
                    facteur_portee *= vol.facteur_vue(creature.hauteur_vol);
                }
                let valences = if flore_actif {
                    creature.memoire_delta.valences()
                } else {
                    [0.0; 4]
                };
                let a_aversion = flore_actif && valences.iter().any(|&v| v < -0.05);
                let est_lu = |idx: usize| idx >= 128 || (masque & (1u128 << idx)) != 0;
                let est_connecte = |idx: usize| idx >= 128 || (masque_conn & (1u128 << idx)) != 0;

                for (numero_oeil, pre) in creature.yeux_precalcules.iter().enumerate() {
                    let idx_nour = numero_entree(numero_oeil, 0, nombre_canaux);
                    let lire_nour = est_lu(idx_nour);
                    let (lire_proie, lire_danger_cerveau, lire_danger_corps, lire_allie) =
                        if nombre_canaux >= 3 {
                            let ldc = est_connecte(numero_entree(numero_oeil, 2, nombre_canaux));
                            (
                                est_lu(numero_entree(numero_oeil, 1, nombre_canaux)),
                                ldc,
                                ldc || besoin_danger_peur,
                                nombre_canaux >= 4
                                    && est_lu(numero_entree(numero_oeil, 3, nombre_canaux)),
                            )
                        } else {
                            (false, false, false, false)
                        };
                    if !lire_nour && !lire_proie && !lire_danger_corps && !lire_allie {
                        continue;
                    }

                    let oeil_rapide = OeilRapide::depuis_precalcule_echelle(
                        pre,
                        pos_corps,
                        ori_corps,
                        sin_corps,
                        cos_corps,
                        facteur_portee,
                    );
                    // L'inversion Y (`inverser_y = true`) a été identifiée en 19g-1 comme
                    // modifiant l'empreinte sur `etape19f` (ac7f72903c414a5e vs 41523cb7bc646f58) :
                    // maintenue à `false` pour préserver le déterminisme bit-à-bit exact.
                    let inverser_y = false;

                    let mut intensite_toxine = 0.0f32;
                    if !flore_actif {
                        if lire_nour {
                            let mut intensite_nourriture = 0.0f32;
                            grille_granules.parcourir_tranches_boite(
                                oeil_rapide.min,
                                oeil_rapide.max,
                                inverser_y,
                                |xs, ys, _| {
                                    intensite_nourriture = oeil_rapide
                                        .meilleure_visibilite_tranche(xs, ys, intensite_nourriture);
                                },
                            );
                            creature.entrees[idx_nour] = intensite_nourriture;
                        }
                    } else if lire_nour || (lire_danger_cerveau && a_aversion) {
                        let mut intensite_nourriture = 0.0f32;
                        grille_granules.parcourir_tranches_boite(
                            oeil_rapide.min,
                            oeil_rapide.max,
                            inverser_y,
                            |xs, ys, esps| {
                                oeil_rapide.meilleure_visibilite_flore_tranche(
                                    xs,
                                    ys,
                                    esps,
                                    &valences,
                                    lire_nour,
                                    lire_danger_cerveau,
                                    &mut intensite_nourriture,
                                    &mut intensite_toxine,
                                );
                            },
                        );
                        if lire_nour {
                            creature.entrees[idx_nour] = intensite_nourriture;
                        }
                    }

                    if lire_proie || lire_danger_corps || lire_allie {
                        let mut intensite_proie = 0.0f32;
                        let mut intensite_danger = 0.0f32;
                        let mut intensite_allie = 0.0f32;
                        // Si seule la détection de danger/peur est requise, ne
                        // parcourt que les créatures armées (`grille_armes`).
                        let grille_scan = if !lire_proie && !lire_allie {
                            grille_armes
                        } else {
                            grille_corps
                        };
                        grille_scan.parcourir_boite(oeil_rapide.min, oeil_rapide.max, |entree| {
                            let rang = entree.rang;
                            if rang == u32::MAX || entree.id == moi {
                                return; // une bille ou soi-même
                            }
                            if !oeil_rapide.dans_cone_rapide(entree.position) {
                                return;
                            }
                            let a = &apercus_ref[rang as usize];
                            let est_proie = lire_proie
                                && predation.peut_mordre(
                                    mon_rayon, ma_lignee, ma_classe, a.rayon, a.lignee, a.classe,
                                );
                            let est_danger = lire_danger_corps
                                && a.arme
                                && predation.peut_mordre(
                                    a.rayon, a.lignee, a.classe, mon_rayon, ma_lignee, ma_classe,
                                );
                            let est_allie = lire_allie && a.classe == ma_classe;
                            let f_vis = a.facteur_visibilite;
                            if f_vis == 1.0 {
                                if est_proie && est_danger {
                                    let seuil = intensite_proie.min(intensite_danger);
                                    let vis =
                                        oeil_rapide.visibilite_si_mieux(entree.position, seuil);
                                    if vis > seuil {
                                        intensite_proie = intensite_proie.max(vis);
                                        intensite_danger = intensite_danger.max(vis);
                                    }
                                } else if est_proie {
                                    intensite_proie = oeil_rapide
                                        .visibilite_si_mieux(entree.position, intensite_proie);
                                } else if est_danger {
                                    intensite_danger = oeil_rapide
                                        .visibilite_si_mieux(entree.position, intensite_danger);
                                }
                            } else if (est_proie || est_danger) && f_vis > 0.0 {
                                let seuil_eff = if est_proie && est_danger {
                                    intensite_proie.min(intensite_danger)
                                } else if est_proie {
                                    intensite_proie
                                } else {
                                    intensite_danger
                                };
                                let vis_brut = oeil_rapide
                                    .visibilite_si_au_dessus(entree.position, seuil_eff / f_vis);
                                if vis_brut > 0.0 {
                                    let vis = vis_brut * f_vis;
                                    if est_proie && vis > intensite_proie {
                                        intensite_proie = vis;
                                    }
                                    if est_danger && vis > intensite_danger {
                                        intensite_danger = vis;
                                    }
                                }
                            }
                            if est_allie {
                                let mult = social.intensite_signal_visuel(a.cri);
                                if mult > 0.0 {
                                    let vis = oeil_rapide.visibilite_si_mieux(
                                        entree.position,
                                        intensite_allie / mult,
                                    );
                                    let eff = vis * mult;
                                    if eff > intensite_allie {
                                        intensite_allie = eff;
                                    }
                                }
                            }
                        });
                        if lire_allie && portee_cri > 0.0 && !grille_crieurs.est_vide() {
                            let facteur_cri = portee_cri / pre.portee.max(1e-4);
                            let oeil_cri_rapide = OeilRapide::depuis_precalcule_echelle(
                                pre,
                                pos_corps,
                                ori_corps,
                                sin_corps,
                                cos_corps,
                                facteur_cri,
                            );
                            grille_crieurs.parcourir_boite(
                                oeil_cri_rapide.min,
                                oeil_cri_rapide.max,
                                |c| {
                                    if c.id == moi
                                        || c.classe != ma_classe
                                        || c.cri <= intensite_allie
                                    {
                                        return;
                                    }
                                    let vis = oeil_cri_rapide.visibilite_si_au_dessus(
                                        c.position,
                                        intensite_allie / c.cri,
                                    );
                                    if vis > 0.0 {
                                        let eff = vis * c.cri;
                                        if eff > intensite_allie {
                                            intensite_allie = eff;
                                        }
                                    }
                                },
                            );
                        }
                        if lire_proie {
                            let mut val_proie = intensite_proie;
                            // Olfaction stéréo : uniquement quand aucune proie n'est vue par cet œil
                            // (ne masque jamais la vision) ; sonde devant l'œil le long de son axe.
                            if val_proie == 0.0
                                && let Some(od) = odeurs
                                && poids_olfaction > 0.0
                                && ma_classe != Classe::Herbivore
                            {
                                let pt = oeil_rapide.oeil.position
                                    + oeil_rapide.direction_unitaire()
                                        * (oeil_rapide.oeil.portee * 0.75);
                                val_proie = od.sentir_proie_bilineaire(pt) * poids_olfaction;
                            }
                            creature.entrees[numero_entree(numero_oeil, 1, nombre_canaux)] =
                                val_proie;
                        }
                        if lire_danger_cerveau {
                            let mut val_danger = intensite_danger.max(intensite_toxine);
                            if val_danger == 0.0
                                && let Some(od) = odeurs
                                && poids_olfaction > 0.0
                                && ma_classe == Classe::Herbivore
                            {
                                let pt = oeil_rapide.oeil.position
                                    + oeil_rapide.direction_unitaire()
                                        * (oeil_rapide.oeil.portee * 0.75);
                                val_danger = od.sentir_danger_bilineaire(pt) * poids_olfaction;
                            }
                            creature.entrees[numero_entree(numero_oeil, 2, nombre_canaux)] =
                                val_danger;
                        }
                        if lire_danger_corps
                            && vie_interieure_actif
                            && intensite_danger > creature.peur
                        {
                            creature.peur = intensite_danger;
                        }
                        if lire_allie {
                            creature.entrees[numero_entree(numero_oeil, 3, nombre_canaux)] =
                                intensite_allie;
                        }
                    }
                }

                if vie_interieure_actif {
                    let base = creature.yeux_precalcules.len() * nombre_canaux;
                    creature.entrees[base] = creature.faim;
                    creature.entrees[base + 1] = creature.peur;
                    creature.entrees[base + 2] = creature.fatigue;
                }
            }
            let base_niche = creature.yeux_precalcules.len() * nombre_canaux
                + usize::from(vie_interieure_actif) * 3;
            if niche_actif {
                let (abri, cap) = percevoir_nids_allies(
                    nids_ref,
                    creature.corps.position,
                    creature.corps.orientation,
                    creature.espece_id,
                    creature.fondateur,
                    niche,
                );
                creature.abri_nid = abri;
                creature.entrees[base_niche] = (creature.energie_transportee.en_unites() as f32
                    / niche.energie_transport_max)
                    .clamp(0.0, 1.0);
                creature.entrees[base_niche + 1] = abri;
                creature.entrees[base_niche + 2] = cap;
            }
            if culture_actif {
                let base_culture = base_niche + usize::from(niche_actif) * 3;
                if culture.audition_stereo {
                    let (ea, eb, cap_s, ea_g, ea_d, eb_g, eb_d) = percevoir_signaux_stereo_grille(
                        grille_emetteurs,
                        creature.id,
                        creature.corps.position,
                        ori_corps,
                        sin_corps,
                        cos_corps,
                        creature.espece_id,
                        creature.genome.classe(),
                        culture,
                    );
                    creature.ecoute_a = ea;
                    creature.ecoute_b = eb;
                    creature.entrees[base_culture] = ea;
                    creature.entrees[base_culture + 1] = eb;
                    creature.entrees[base_culture + 2] = cap_s;
                    creature.entrees[base_culture + 3] = ea_g;
                    creature.entrees[base_culture + 4] = ea_d;
                    creature.entrees[base_culture + 5] = eb_g;
                    creature.entrees[base_culture + 6] = eb_d;
                } else {
                    let (ea, eb, cap_s) = percevoir_signaux_allies_grille(
                        grille_emetteurs,
                        creature.id,
                        creature.corps.position,
                        ori_corps,
                        creature.espece_id,
                        creature.genome.classe(),
                        culture,
                    );
                    creature.ecoute_a = ea;
                    creature.ecoute_b = eb;
                    creature.entrees[base_culture] = ea;
                    creature.entrees[base_culture + 1] = eb;
                    creature.entrees[base_culture + 2] = cap_s;
                }
                let base_spectre = base_culture + if culture.audition_stereo { 7 } else { 3 };
                if spectre_vocal_actif {
                    let spectre_lu = tous_canaux
                        || base_spectre + 6 > 128
                        || (masque_conn & (((1u128 << 6) - 1) << base_spectre)) != 0;
                    if spectre_lu {
                        let spec = percevoir_spectre_vocal_stereo_grille(
                            grille_emetteurs,
                            creature.id,
                            creature.corps.position,
                            sin_corps,
                            cos_corps,
                            creature.espece_id,
                            creature.genome.classe(),
                            culture,
                        );
                        creature.entrees[base_spectre..base_spectre + 6].copy_from_slice(&spec);
                    } else {
                        creature.entrees[base_spectre..base_spectre + 6].fill(0.0);
                    }
                }
                if observation_active {
                    let base_obs = base_spectre + if spectre_vocal_actif { 6 } else { 0 };
                    let obs_lu = tous_canaux
                        || base_obs + 4 > 128
                        || (masque_conn & (((1u128 << 4) - 1) << base_obs)) != 0;
                    if obs_lu {
                        let obs = percevoir_observation_comportementale(
                            creature.id,
                            creature.corps.position,
                            grille_corps,
                            actions_obs_ref,
                            culture,
                        );
                        creature.entrees[base_obs..base_obs + 4].copy_from_slice(&obs);
                    } else {
                        creature.entrees[base_obs..base_obs + 4].fill(0.0);
                    }
                }
            }
            if memoire_sociale_actif {
                let base_mem_soc =
                    base_niche + usize::from(niche_actif) * 3 + culture.entrees_supplementaires();
                if memoire_sociale_cfg.perception_stereo {
                    let (rep, fam, rep_g, rep_d) = percevoir_memoire_sociale_stereo_grille(
                        grille_corps,
                        &creature.memoire_sociale,
                        creature.id,
                        creature.corps.position,
                        sin_corps,
                        cos_corps,
                        memoire_sociale_cfg,
                    );
                    creature.reputation_proche = rep;
                    creature.familiarite_proche = fam;
                    creature.entrees[base_mem_soc] = rep;
                    creature.entrees[base_mem_soc + 1] = fam;
                    creature.entrees[base_mem_soc + 2] = rep_g;
                    creature.entrees[base_mem_soc + 3] = rep_d;
                } else {
                    let (rep, fam) = percevoir_memoire_sociale_grille(
                        grille_corps,
                        &creature.memoire_sociale,
                        creature.id,
                        creature.corps.position,
                        memoire_sociale_cfg,
                    );
                    creature.reputation_proche = rep;
                    creature.familiarite_proche = fam;
                    creature.entrees[base_mem_soc] = rep;
                    creature.entrees[base_mem_soc + 1] = fam;
                }
            }
            if outils_actif {
                let base_outils = base_niche
                    + usize::from(niche_actif) * 3
                    + culture.entrees_supplementaires()
                    + memoire_sociale_cfg.entrees_supplementaires();
                if outils_cfg.perception_stereo {
                    let (porte, cap_o, cap_c, outil_g, outil_d, coque_g, coque_d) =
                        percevoir_outils_stereo(
                            objets_ref,
                            coques_ref,
                            creature.corps.position,
                            ori_corps,
                            sin_corps,
                            cos_corps,
                            creature.objet_porte.is_some(),
                            outils_cfg,
                        );
                    creature.entrees[base_outils] = porte;
                    creature.entrees[base_outils + 1] = cap_o;
                    creature.entrees[base_outils + 2] = cap_c;
                    creature.entrees[base_outils + 3] = outil_g;
                    creature.entrees[base_outils + 4] = outil_d;
                    creature.entrees[base_outils + 5] = coque_g;
                    creature.entrees[base_outils + 6] = coque_d;
                } else {
                    let (porte, cap_o, cap_c) = percevoir_outils(
                        objets_ref,
                        coques_ref,
                        creature.corps.position,
                        creature.corps.orientation,
                        creature.objet_porte.is_some(),
                        outils_cfg,
                    );
                    creature.entrees[base_outils] = porte;
                    creature.entrees[base_outils + 1] = cap_o;
                    creature.entrees[base_outils + 2] = cap_c;
                }
            }
            if memoire_rapide_actif {
                let base_mr = base_niche
                    + usize::from(niche_actif) * 3
                    + culture.entrees_supplementaires()
                    + memoire_sociale_cfg.entrees_supplementaires()
                    + outils_cfg.entrees_supplementaires();
                let perc = if let Some(mr) = creature.memoire_rapide.as_deref() {
                    percevoir_memoire_rapide(
                        creature.id,
                        creature.corps.position,
                        ori_corps,
                        mr,
                        grille_corps,
                        signatures_ref,
                        memoire_rapide_cfg,
                    )
                } else {
                    crate::memoire_rapide::PerceptionMemoireRapide::default()
                };
                creature.derniere_signature_vue = perc.signature;
                creature.entrees[base_mr] = perc.signature[0];
                creature.entrees[base_mr + 1] = perc.signature[1];
                creature.entrees[base_mr + 2] = perc.signature[2];
                creature.entrees[base_mr + 3] = perc.valeur_lue[0];
                creature.entrees[base_mr + 4] = perc.valeur_lue[1];
                creature.entrees[base_mr + 5] = perc.confiance;
                creature.entrees[base_mr + 6] = perc.memoire_gauche;
                creature.entrees[base_mr + 7] = perc.memoire_droite;
                creature.entrees[base_mr + 8] = creature.neuromodulateur.clamp(-1.0, 1.0);
            }
            if objets_phys_actif {
                let base_op = base_niche
                    + usize::from(niche_actif) * 3
                    + culture.entrees_supplementaires()
                    + memoire_sociale_cfg.entrees_supplementaires()
                    + outils_cfg.entrees_supplementaires()
                    + memoire_rapide_cfg.entrees_supplementaires();
                let op_lu = tous_canaux
                    || base_op + 8 > 128
                    || (masque_conn & (((1u128 << 8) - 1) << base_op)) != 0;
                if op_lu {
                    let vals = objets_phys_soa.percevoir(
                        objets_phys_ref,
                        creature.corps.position,
                        ori_corps,
                        creature.objet_physique_porte,
                        objets_phys_cfg,
                    );
                    creature.entrees[base_op..base_op + 8].copy_from_slice(&vals);
                } else {
                    creature.entrees[base_op..base_op + 8].fill(0.0);
                }
                creature.abri_objet_phys = if a_objet_ancre_liaison {
                    abri_thermique_objets(objets_phys_ref, creature.corps.position, objets_phys_cfg)
                } else {
                    0.0
                };
            }

            // --- Phase 3 : décision cérébrale (entrees encore chaud en cache L1) ---
            let hebb_actif = cognition.actif && cognition.plasticite_hebb_active;
            let meta_actif = cognition.actif && cognition.meta_plasticite_active;
            match &mut creature.pilote {
                Pilote::Cerveau(cerveau) => {
                    if cerveau.est_recurrent() {
                        let gain = cognition.gain_emotionnel(
                            creature.peur,
                            creature.faim,
                            creature.fatigue,
                        );
                        cerveau.evaluer_ctrnn_module_avec(
                            &creature.entrees,
                            &mut creature.commandes,
                            &mut creature.etats_caches,
                            &creature.alphas_caches,
                            gain,
                            tampon,
                        );
                    } else {
                        cerveau.evaluer_avec(&creature.entrees, &mut creature.commandes, tampon);
                    }
                    if hebb_actif && creature.genome.plasticite_hebb > 0.01 {
                        cerveau.appliquer_hebb_neuromodule(
                            tampon,
                            creature.neuromodulateur,
                            cognition.taux_hebb_max * dt_pas * creature.genome.plasticite_hebb,
                            cognition.rappel_homeostatique * dt_pas,
                        );
                    }
                    if meta_actif && cerveau.nombre_synapses_plastiques() > 0 {
                        cerveau.appliquer_meta_plasticite(
                            tampon,
                            &creature.etats_caches,
                            creature.neuromodulateur,
                            cognition.poids_neuromod_interne,
                            cognition.taux_meta_max,
                            cognition.rappel_meta,
                            dt_pas,
                            cognition.poids_meta_max,
                            cognition.tau_eligibilite_min,
                            cognition.tau_eligibilite_max,
                        );
                    }
                }
                Pilote::Hasard => {
                    for commande in creature.commandes.iter_mut() {
                        *commande = creature.generateur.random::<f32>();
                    }
                }
            }
            if (hebb_actif || meta_actif || memoire_rapide_actif) && creature.neuromodulateur != 0.0
            {
                creature.neuromodulateur *= (-dt_pas / 1.5).exp();
                if creature.neuromodulateur.abs() < 1e-4 {
                    creature.neuromodulateur = 0.0;
                }
            }
            if social_actif {
                creature.cri = creature.commandes.get(2).copied().unwrap_or(0.0);
            }
            if niche_actif {
                creature.action_niche = creature
                    .commandes
                    .get(idx_sortie_niche)
                    .copied()
                    .unwrap_or(0.0);
            }
            if culture_actif {
                creature.signal_a = creature
                    .commandes
                    .get(idx_sortie_signal_a)
                    .copied()
                    .unwrap_or(0.0);
                creature.signal_b = creature
                    .commandes
                    .get(idx_sortie_signal_a + 1)
                    .copied()
                    .unwrap_or(0.0);
                if spectre_vocal_actif {
                    for k in 0..NB_BANDES_VOCALES {
                        creature.bandes_vocales[k] = creature
                            .commandes
                            .get(idx_sortie_signal_a + 2 + k)
                            .copied()
                            .unwrap_or(0.0);
                    }
                }
            }
            if outils_actif {
                creature.action_outil = creature
                    .commandes
                    .get(idx_sortie_outil)
                    .copied()
                    .unwrap_or(0.0);
            }
            if memoire_rapide_actif {
                let porte = creature
                    .commandes
                    .get(idx_sortie_mem_rap)
                    .copied()
                    .unwrap_or(0.0);
                let v0 = (creature
                    .commandes
                    .get(idx_sortie_mem_rap + 1)
                    .copied()
                    .unwrap_or(0.5)
                    - 0.5)
                    * 2.0;
                let v1 = (creature
                    .commandes
                    .get(idx_sortie_mem_rap + 2)
                    .copied()
                    .unwrap_or(0.5)
                    - 0.5)
                    * 2.0;
                creature.action_memoire_porte = porte;
                creature.action_memoire_val = [v0, v1];
                let cap_eff = memoire_rapide_cfg
                    .emplacements_effectifs(creature.genome.capacite_memoire_rapide);
                if let Some(mr) = creature.memoire_rapide.as_deref_mut() {
                    mr.decliner(dt_pas, memoire_rapide_cfg.declin_par_s);
                    if memoire_rapide_cfg.ecriture_par_neuromodulateur {
                        let m = creature.neuromodulateur.clamp(-1.0, 1.0);
                        if m.abs() > crate::memoire_rapide::SEUIL_SAILLANCE_ECRITURE {
                            mr.ecrire_modulee(
                                creature.derniere_signature_vue,
                                [m, v1],
                                1.0,
                                memoire_rapide_cfg.vitesse_ecriture,
                                dt_pas,
                                cap_eff,
                                true,
                            );
                        }
                    } else {
                        mr.ecrire_modulee(
                            creature.derniere_signature_vue,
                            [v0, v1],
                            porte,
                            memoire_rapide_cfg.vitesse_ecriture,
                            dt_pas,
                            cap_eff,
                            memoire_rapide_cfg.ecriture_modulee_par_saillance,
                        );
                    }
                }
            }
            if objets_phys_actif {
                creature.action_prehension = creature
                    .commandes
                    .get(idx_sortie_obj_phys)
                    .copied()
                    .unwrap_or(0.0);
                creature.action_impulsion = creature
                    .commandes
                    .get(idx_sortie_obj_phys + 1)
                    .copied()
                    .unwrap_or(0.0);
                creature.action_liaison = creature
                    .commandes
                    .get(idx_sortie_obj_phys + 2)
                    .copied()
                    .unwrap_or(0.0);
            }
        };

        #[cfg(feature = "parallel")]
        {
            if self.creatures.len() >= 128 {
                use rayon::prelude::*;
                self.creatures
                    .par_iter_mut()
                    .with_min_len(64)
                    .for_each_init(Vec::new, percevoir_et_decider_une);
                self.tampon_apercus = apercus;
                return;
            }
        }
        let mut tampon = std::mem::take(&mut self.tampon_neurones);
        for creature in &mut self.creatures {
            percevoir_et_decider_une(&mut tampon, creature);
        }
        self.tampon_neurones = tampon;
        self.tampon_apercus = apercus;
    }

    /// 2. Perception : remplit toutes les entrées des yeux (utilisée par les
    ///    tests unitaires).
    #[allow(dead_code)]
    fn percevoir(&mut self) {
        self.percevoir_interne(true);
    }

    /// 2. Perception interne (conservée pour les tests unitaires ciblés).
    #[allow(dead_code)]
    fn percevoir_interne(&mut self, tous_canaux: bool) {
        let nombre_canaux = self.config.nombre_canaux();
        let social_actif = self.config.social.actif;
        if self.granules_vue_sale {
            self.grille_granules_vue.reconstruire(
                self.granules
                    .iter()
                    .filter(|g| !g.retiree)
                    .map(|g| (g.position, g.espece)),
            );
            self.granules_vue_sale = false;
        }
        let mut apercus = std::mem::take(&mut self.tampon_apercus);
        apercus.clear();
        if (self.config.predation.actif
            || self.config.memoire_sociale.actif
            || self.config.memoire_rapide.actif)
            && !self.grille_corps_a_jour
        {
            self.reconstruire_grille_corps();
        }
        let mut rayon_max_arme = 0.0f32;
        if self.config.predation.actif {
            let cognition_actif = self.config.cognition.actif;
            let cognition = &self.config.cognition;
            let niche_actif_vis = self.config.niche.actif;
            let dissim_nid = self.config.niche.dissimulation_nid;
            apercus.extend(self.creatures.iter().map(|c| {
                let arme = c.genome.machoire.is_some();
                if arme && c.corps.rayon > rayon_max_arme {
                    rayon_max_arme = c.corps.rayon;
                }
                let mut vis = if cognition_actif && c.genome.camouflage > 0.0 {
                    cognition.facteur_visibilite(c.genome.camouflage, c.corps.vitesse.norme())
                } else {
                    1.0
                };
                if niche_actif_vis && c.abri_nid > 0.0 {
                    vis *= (1.0 - dissim_nid * c.abri_nid).clamp(0.05, 1.0);
                }
                Apercu {
                    id: c.id,
                    rayon: c.corps.rayon,
                    arme,
                    lignee: c.fondateur,
                    classe: c.genome.classe(),
                    cri: c.cri,
                    facteur_visibilite: vis,
                }
            }));
            self.grille_armes.reconstruire(
                0.0,
                self.creatures
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.genome.machoire.is_some())
                    .map(|(rang, c)| {
                        (
                            c.corps.position,
                            EntreeCorps {
                                id: c.id,
                                position: c.corps.position,
                                rayon: c.corps.rayon,
                                rang: rang as u32,
                            },
                        )
                    }),
            );
            if social_actif && self.config.social.portee_cri > 0.0 {
                self.grille_crieurs.reconstruire(
                    0.0,
                    self.creatures
                        .iter()
                        .filter(|c| c.cri > crate::social::SEUIL_CRI_ACOUSTIQUE)
                        .map(|c| {
                            (
                                c.corps.position,
                                Crieur {
                                    id: c.id,
                                    position: c.corps.position,
                                    cri: c.cri,
                                    classe: c.genome.classe(),
                                },
                            )
                        }),
                );
            }
        }
        let predation = &self.config.predation;
        let social = &self.config.social;
        let portee_cri = social.portee_cri;
        let vie_interieure_actif = self.config.vie_interieure.actif;
        let facteur_peur = if vie_interieure_actif {
            (-self.config.pas_de_temps / self.config.vie_interieure.duree_peur).exp()
        } else {
            0.0
        };
        let inv_energie_max = 1.0 / (self.energie_max_creature.milliemes().max(1) as f32);
        let jour_actif = self.config.climat.duree_jour > 0.0;
        let lumiere = if jour_actif {
            self.config.climat.lumiere(self.temps_simule())
        } else {
            1.0
        };
        let climat = &self.config.climat;
        let flore_actif = self.config.flore.actif;
        let poids_olfaction = if self.config.ecologie.actif && self.config.ecologie.olfaction_active
        {
            self.config.ecologie.poids_olfaction
        } else {
            0.0
        };
        let odeurs = self.odeurs.as_ref();
        let vol = &self.config.vol;
        let grille_granules = &self.grille_granules_vue;
        let grille_corps = &self.grille_corps;
        let apercus_ref = apercus.as_slice();
        let grille_crieurs = &self.grille_crieurs;
        let traiter_creature = |creature: &mut Creature| {
            if vie_interieure_actif {
                creature.faim =
                    (1.0 - creature.energie.milliemes() as f32 * inv_energie_max).clamp(0.0, 1.0);
                creature.peur *= facteur_peur;
            }
            let masque: u128 = if tous_canaux {
                u128::MAX
            } else {
                match &creature.pilote {
                    Pilote::Cerveau(cerveau) => cerveau.masque_entrees_lues(),
                    Pilote::Hasard => 0,
                }
            };
            let besoin_danger_peur = vie_interieure_actif && nombre_canaux >= 3;
            if masque == 0 && !besoin_danger_peur {
                if vie_interieure_actif {
                    let base = creature.yeux_precalcules.len() * nombre_canaux;
                    creature.entrees[base] = creature.faim;
                    creature.entrees[base + 1] = creature.peur;
                    creature.entrees[base + 2] = creature.fatigue;
                }
                return;
            }
            let (moi, mon_rayon, ma_lignee, ma_classe) = (
                creature.id,
                creature.corps.rayon,
                creature.fondateur,
                creature.genome.classe(),
            );
            let pos_corps = creature.corps.position;
            let ori_corps = creature.corps.orientation;
            let (sin_corps, cos_corps) = ori_corps.sin_cos();
            let mut facteur_portee = if jour_actif {
                climat.facteur_vue(lumiere, creature.genome.vision_nocturne)
            } else {
                1.0
            };
            if vol.actif && creature.hauteur_vol > 0.1 {
                facteur_portee *= vol.facteur_vue(creature.hauteur_vol);
            }
            let valences = if flore_actif {
                creature.memoire_delta.valences()
            } else {
                [0.0; 4]
            };
            let a_aversion = flore_actif && valences.iter().any(|&v| v < -0.05);
            let est_lu = |idx: usize| idx >= 128 || (masque & (1u128 << idx)) != 0;

            for (numero_oeil, pre) in creature.yeux_precalcules.iter().enumerate() {
                let idx_nour = numero_entree(numero_oeil, 0, nombre_canaux);
                let lire_nour = est_lu(idx_nour);
                let (lire_proie, lire_danger, lire_allie) = if nombre_canaux >= 3 {
                    (
                        est_lu(numero_entree(numero_oeil, 1, nombre_canaux)),
                        est_lu(numero_entree(numero_oeil, 2, nombre_canaux)) || besoin_danger_peur,
                        nombre_canaux >= 4 && est_lu(numero_entree(numero_oeil, 3, nombre_canaux)),
                    )
                } else {
                    (false, false, false)
                };
                if !lire_nour && !lire_proie && !lire_danger && !lire_allie {
                    continue;
                }

                let oeil_rapide = OeilRapide::depuis_precalcule_echelle(
                    pre,
                    pos_corps,
                    ori_corps,
                    sin_corps,
                    cos_corps,
                    facteur_portee,
                );

                let inverser_y = oeil_rapide.direction_unitaire().y < 0.0;
                let mut intensite_toxine = 0.0f32;
                if !flore_actif {
                    if lire_nour {
                        let mut intensite_nourriture = 0.0f32;
                        grille_granules.parcourir_tranches_boite(
                            oeil_rapide.min,
                            oeil_rapide.max,
                            inverser_y,
                            |xs, ys, _| {
                                intensite_nourriture = oeil_rapide.meilleure_visibilite_tranche(
                                    xs,
                                    ys,
                                    intensite_nourriture,
                                );
                            },
                        );
                        creature.entrees[idx_nour] = intensite_nourriture;
                    }
                } else if lire_nour || (lire_danger && a_aversion) {
                    let mut intensite_nourriture = 0.0f32;
                    grille_granules.parcourir_tranches_boite(
                        oeil_rapide.min,
                        oeil_rapide.max,
                        inverser_y,
                        |xs, ys, esps| {
                            oeil_rapide.meilleure_visibilite_flore_tranche(
                                xs,
                                ys,
                                esps,
                                &valences,
                                lire_nour,
                                lire_danger,
                                &mut intensite_nourriture,
                                &mut intensite_toxine,
                            );
                        },
                    );
                    if lire_nour {
                        creature.entrees[idx_nour] = intensite_nourriture;
                    }
                }

                if lire_proie || lire_danger || lire_allie {
                    let mut intensite_proie = 0.0f32;
                    let mut intensite_danger = 0.0f32;
                    let mut intensite_allie = 0.0f32;
                    grille_corps.parcourir_boite(oeil_rapide.min, oeil_rapide.max, |entree| {
                        let rang = entree.rang;
                        if rang == u32::MAX {
                            return; // une bille
                        }
                        let a = &apercus_ref[rang as usize];
                        if a.id == moi {
                            return;
                        }
                        let est_proie = lire_proie
                            && predation.peut_mordre(
                                mon_rayon, ma_lignee, ma_classe, a.rayon, a.lignee, a.classe,
                            );
                        let est_danger = lire_danger
                            && a.arme
                            && predation.peut_mordre(
                                a.rayon, a.lignee, a.classe, mon_rayon, ma_lignee, ma_classe,
                            );
                        let est_allie = lire_allie && a.classe == ma_classe;
                        let f_vis = a.facteur_visibilite;
                        if f_vis == 1.0 {
                            if est_proie && est_danger {
                                let seuil = intensite_proie.min(intensite_danger);
                                let vis = oeil_rapide.visibilite_si_mieux(entree.position, seuil);
                                if vis > seuil {
                                    intensite_proie = intensite_proie.max(vis);
                                    intensite_danger = intensite_danger.max(vis);
                                }
                            } else if est_proie {
                                intensite_proie = oeil_rapide
                                    .visibilite_si_mieux(entree.position, intensite_proie);
                            } else if est_danger {
                                intensite_danger = oeil_rapide
                                    .visibilite_si_mieux(entree.position, intensite_danger);
                            }
                        } else if (est_proie || est_danger) && f_vis > 0.0 {
                            let seuil_eff = if est_proie && est_danger {
                                intensite_proie.min(intensite_danger)
                            } else if est_proie {
                                intensite_proie
                            } else {
                                intensite_danger
                            };
                            let vis_brut = oeil_rapide
                                .visibilite_si_au_dessus(entree.position, seuil_eff / f_vis);
                            if vis_brut > 0.0 {
                                let vis = vis_brut * f_vis;
                                if est_proie && vis > intensite_proie {
                                    intensite_proie = vis;
                                }
                                if est_danger && vis > intensite_danger {
                                    intensite_danger = vis;
                                }
                            }
                        }
                        if est_allie {
                            let mult = social.intensite_signal_visuel(a.cri);
                            if mult > 0.0 {
                                let vis = oeil_rapide
                                    .visibilite_si_mieux(entree.position, intensite_allie / mult);
                                let eff = vis * mult;
                                if eff > intensite_allie {
                                    intensite_allie = eff;
                                }
                            }
                        }
                    });
                    if lire_allie && portee_cri > 0.0 && !grille_crieurs.est_vide() {
                        let facteur_cri = portee_cri / pre.portee.max(1e-4);
                        let oeil_cri_rapide = OeilRapide::depuis_precalcule_echelle(
                            pre,
                            pos_corps,
                            ori_corps,
                            sin_corps,
                            cos_corps,
                            facteur_cri,
                        );
                        grille_crieurs.parcourir_boite(
                            oeil_cri_rapide.min,
                            oeil_cri_rapide.max,
                            |c| {
                                if c.id == moi || c.classe != ma_classe || c.cri <= intensite_allie
                                {
                                    return;
                                }
                                let vis = oeil_cri_rapide
                                    .visibilite_si_au_dessus(c.position, intensite_allie / c.cri);
                                if vis > 0.0 {
                                    let eff = vis * c.cri;
                                    if eff > intensite_allie {
                                        intensite_allie = eff;
                                    }
                                }
                            },
                        );
                    }
                    if lire_proie {
                        let mut val_proie = intensite_proie;
                        if val_proie == 0.0
                            && let Some(od) = odeurs
                            && poids_olfaction > 0.0
                            && ma_classe != Classe::Herbivore
                        {
                            let pt = oeil_rapide.oeil.position
                                + oeil_rapide.direction_unitaire()
                                    * (oeil_rapide.oeil.portee * 0.75);
                            val_proie = od.sentir_proie_bilineaire(pt) * poids_olfaction;
                        }
                        creature.entrees[numero_entree(numero_oeil, 1, nombre_canaux)] = val_proie;
                    }
                    if lire_danger {
                        let mut val_danger = intensite_danger.max(intensite_toxine);
                        if val_danger == 0.0
                            && let Some(od) = odeurs
                            && poids_olfaction > 0.0
                            && ma_classe == Classe::Herbivore
                        {
                            let pt = oeil_rapide.oeil.position
                                + oeil_rapide.direction_unitaire()
                                    * (oeil_rapide.oeil.portee * 0.75);
                            val_danger = od.sentir_danger_bilineaire(pt) * poids_olfaction;
                        }
                        creature.entrees[numero_entree(numero_oeil, 2, nombre_canaux)] = val_danger;
                        if vie_interieure_actif && intensite_danger > creature.peur {
                            creature.peur = intensite_danger;
                        }
                    }
                    if lire_allie {
                        creature.entrees[numero_entree(numero_oeil, 3, nombre_canaux)] =
                            intensite_allie;
                    }
                }
            }

            if vie_interieure_actif {
                let base = creature.yeux_precalcules.len() * nombre_canaux;
                creature.entrees[base] = creature.faim;
                creature.entrees[base + 1] = creature.peur;
                creature.entrees[base + 2] = creature.fatigue;
            }
        };
        #[cfg(feature = "parallel")]
        {
            if self.creatures.len() >= 128 {
                use rayon::prelude::*;
                self.creatures
                    .par_iter_mut()
                    .with_min_len(64)
                    .for_each(traiter_creature);
            } else {
                self.creatures.iter_mut().for_each(traiter_creature);
            }
        }
        #[cfg(not(feature = "parallel"))]
        {
            self.creatures.iter_mut().for_each(traiter_creature);
        }
        self.tampon_apercus = apercus;
    }

    /// 3. Évaluation des cerveaux (conservée pour les tests unitaires ciblés).
    #[allow(dead_code)]
    fn decider(&mut self) {
        let social_actif = self.config.social.actif;
        let niche_actif = self.config.niche.actif;
        let culture_actif = self.config.culture.actif;
        let spectre_vocal_actif = culture_actif && self.config.culture.spectre_vocal_actif;
        let outils_actif = self.config.outils.actif;
        let memoire_rapide_cfg = &self.config.memoire_rapide;
        let memoire_rapide_actif = memoire_rapide_cfg.actif;
        let objets_phys_actif = self.config.objets_physiques.actif;
        let idx_sortie_niche = 2 + usize::from(social_actif);
        let idx_sortie_signal_a = idx_sortie_niche + usize::from(niche_actif);
        let idx_sortie_outil = idx_sortie_signal_a + self.config.culture.sorties_supplementaires();
        let idx_sortie_mem_rap = idx_sortie_outil + usize::from(outils_actif);
        let idx_sortie_obj_phys = idx_sortie_mem_rap + if memoire_rapide_actif { 3 } else { 0 };
        let cognition = &self.config.cognition;
        let dt_pas = self.config.pas_de_temps;
        let hebb_actif = cognition.actif && cognition.plasticite_hebb_active;
        let meta_actif = cognition.actif && cognition.meta_plasticite_active;
        let taux_hebb_pas = cognition.taux_hebb_max * dt_pas;
        let rappel_hebb_pas = cognition.rappel_homeostatique * dt_pas;
        let declin_neuromod = (-dt_pas / 1.5).exp();
        let evaluer_une = |tampon: &mut Vec<f32>, creature: &mut Creature| {
            match &mut creature.pilote {
                Pilote::Cerveau(cerveau) => {
                    if cerveau.est_recurrent() {
                        let gain = cognition.gain_emotionnel(
                            creature.peur,
                            creature.faim,
                            creature.fatigue,
                        );
                        cerveau.evaluer_ctrnn_module_avec(
                            &creature.entrees,
                            &mut creature.commandes,
                            &mut creature.etats_caches,
                            &creature.alphas_caches,
                            gain,
                            tampon,
                        );
                    } else {
                        cerveau.evaluer_avec(&creature.entrees, &mut creature.commandes, tampon);
                    }
                    if hebb_actif && creature.genome.plasticite_hebb > 0.01 {
                        cerveau.appliquer_hebb_neuromodule(
                            tampon,
                            creature.neuromodulateur,
                            taux_hebb_pas * creature.genome.plasticite_hebb,
                            rappel_hebb_pas,
                        );
                    }
                    if meta_actif && cerveau.nombre_synapses_plastiques() > 0 {
                        cerveau.appliquer_meta_plasticite(
                            tampon,
                            &creature.etats_caches,
                            creature.neuromodulateur,
                            cognition.poids_neuromod_interne,
                            cognition.taux_meta_max,
                            cognition.rappel_meta,
                            dt_pas,
                            cognition.poids_meta_max,
                            cognition.tau_eligibilite_min,
                            cognition.tau_eligibilite_max,
                        );
                    }
                }
                Pilote::Hasard => {
                    for commande in creature.commandes.iter_mut() {
                        *commande = creature.generateur.random::<f32>();
                    }
                }
            }
            if (hebb_actif || meta_actif || memoire_rapide_actif) && creature.neuromodulateur != 0.0
            {
                creature.neuromodulateur *= declin_neuromod;
                if creature.neuromodulateur.abs() < 1e-4 {
                    creature.neuromodulateur = 0.0;
                }
            }
            if social_actif {
                creature.cri = creature.commandes.get(2).copied().unwrap_or(0.0);
            }
            if niche_actif {
                creature.action_niche = creature
                    .commandes
                    .get(idx_sortie_niche)
                    .copied()
                    .unwrap_or(0.0);
            }
            if culture_actif {
                creature.signal_a = creature
                    .commandes
                    .get(idx_sortie_signal_a)
                    .copied()
                    .unwrap_or(0.0);
                creature.signal_b = creature
                    .commandes
                    .get(idx_sortie_signal_a + 1)
                    .copied()
                    .unwrap_or(0.0);
                if spectre_vocal_actif {
                    for k in 0..NB_BANDES_VOCALES {
                        creature.bandes_vocales[k] = creature
                            .commandes
                            .get(idx_sortie_signal_a + 2 + k)
                            .copied()
                            .unwrap_or(0.0);
                    }
                }
            }
            if outils_actif {
                creature.action_outil = creature
                    .commandes
                    .get(idx_sortie_outil)
                    .copied()
                    .unwrap_or(0.0);
            }
            if memoire_rapide_actif {
                let porte = creature
                    .commandes
                    .get(idx_sortie_mem_rap)
                    .copied()
                    .unwrap_or(0.0);
                let v0 = (creature
                    .commandes
                    .get(idx_sortie_mem_rap + 1)
                    .copied()
                    .unwrap_or(0.5)
                    - 0.5)
                    * 2.0;
                let v1 = (creature
                    .commandes
                    .get(idx_sortie_mem_rap + 2)
                    .copied()
                    .unwrap_or(0.5)
                    - 0.5)
                    * 2.0;
                creature.action_memoire_porte = porte;
                creature.action_memoire_val = [v0, v1];
            }
            if objets_phys_actif {
                creature.action_prehension = creature
                    .commandes
                    .get(idx_sortie_obj_phys)
                    .copied()
                    .unwrap_or(0.0);
                creature.action_impulsion = creature
                    .commandes
                    .get(idx_sortie_obj_phys + 1)
                    .copied()
                    .unwrap_or(0.0);
                creature.action_liaison = creature
                    .commandes
                    .get(idx_sortie_obj_phys + 2)
                    .copied()
                    .unwrap_or(0.0);
            }
        };
        #[cfg(feature = "parallel")]
        {
            if self.creatures.len() >= 128 {
                use rayon::prelude::*;
                self.creatures
                    .par_iter_mut()
                    .with_min_len(64)
                    .for_each_init(Vec::new, evaluer_une);
                return;
            }
        }
        let tampon = &mut self.tampon_neurones;
        for creature in &mut self.creatures {
            evaluer_une(tampon, creature);
        }
    }

    /// 4. Forces. Chaque déplaceur pousse dans sa direction (repère local),
    ///    avec une intensité `commande × force_deplaceur × force` (`force` :
    ///    le facteur propre au déplaceur, 1 pour le corps fixe) ; la poussée,
    ///    appliquée à la position du déplaceur, produit aussi un couple.
    ///    Pour le corps fixe : force = `(c_g + c_d) × F` vers l'avant,
    ///    couple = `(c_d − c_g) × F × rayon`. Les billes reçoivent leur
    ///    poussée aléatoire.
    fn appliquer_forces(&mut self) {
        let force_max = self.config.creatures.force_deplaceur;
        let dt = self.config.pas_de_temps;
        let vieillissement_actif = self.config.vieillissement.actif();
        let vie_interieure_actif = self.config.vie_interieure.actif;
        for creature in &mut self.creatures {
            let mut force_effective = if vieillissement_actif {
                force_max
                    * self
                        .config
                        .vieillissement
                        .facteur_force(creature.age as f32 * dt, creature.genome.rayon)
            } else {
                force_max
            };
            if vie_interieure_actif {
                force_effective *= self.config.vie_interieure.facteur_force(creature.fatigue);
            }
            if self.config.cognition.actif && creature.genome.camouflage > 0.0 {
                force_effective *= self
                    .config
                    .cognition
                    .facteur_force(creature.genome.camouflage);
            }
            if self.config.ecologie.actif && creature.empoisonnement > 0.0 {
                force_effective *= self
                    .config
                    .ecologie
                    .facteur_force_poison(creature.empoisonnement);
            }
            if self.config.vol.actif && creature.hauteur_vol > 0.5 {
                force_effective *= self.config.vol.facteur_poussee_vol(creature.genome.vol);
            } else if let Some(terrain) = &self.terrain {
                force_effective *= terrain.facteur_propulsion(
                    creature.corps.position,
                    creature.corps.orientation,
                    creature.genome.aquatique,
                );
            }
            let orientation = creature.corps.orientation;
            let mut force = Vec2::ZERO;
            let mut couple = 0.0;
            for (organe, &commande) in creature
                .plan
                .organes_de_type(TypeOrgane::Deplaceur)
                .zip(&creature.commandes)
            {
                let poussee = Vec2::depuis_angle(organe.orientation)
                    * (commande * force_effective * organe.force);
                force += poussee.tourner(orientation);
                couple += produit_vectoriel(organe.position, poussee);
            }
            creature.corps.force += force;
            creature.corps.couple += couple;
        }
        for bille in &mut self.billes {
            let angle = bille.generateur.random::<f32>() * TAU;
            let intensite = bille.generateur.random::<f32>() * FORCE_BILLES;
            bille.corps.force += Vec2::depuis_angle(angle) * intensite;
        }
    }

    /// 5. Intégration des corps et 6. collisions avec les murs.
    fn integrer_et_contraindre(&mut self, dt: f32) {
        let c = &self.config;
        let terrain = self.terrain.as_ref();
        let vol_actif = c.vol.actif;
        let nb_canaux = c.nombre_canaux();
        for cr in &mut self.creatures {
            let pos_avant = cr.corps.position;
            cr.corps.integrer(dt, c.frottement, c.frottement_angulaire);
            cr.corps
                .contraindre_aux_murs(c.largeur, c.hauteur, c.restitution_murs);
            if vol_actif && c.vol.peut_voler(cr.genome.vol) {
                let nb_moteurs = cr.commandes.len().min(2);
                let effort = if nb_moteurs == 0 {
                    0.0
                } else {
                    cr.commandes[..nb_moteurs].iter().sum::<f32>() / nb_moteurs as f32
                };
                let sur_obstacle = terrain.is_some_and(|t| {
                    !t.est_praticable_pour(cr.corps.position, cr.genome.aquatique)
                });
                let est_carn = cr.genome.machoire.is_some() && cr.genome.regime >= 0.5;
                let canal_cible = if est_carn && nb_canaux >= 3 { 1 } else { 0 };
                let mut attrait_sol = 0.0f32;
                let nb_yeux = cr.yeux_precalcules.len();
                for o in 0..nb_yeux {
                    let idx = crate::perception::numero_entree(o, canal_cible, nb_canaux);
                    if let Some(&v) = cr.entrees.get(idx)
                        && v > attrait_sol
                    {
                        attrait_sol = v;
                    }
                }
                // Hystérésis naturelle de repos : un oiseau essoufflé (`fatigue >= 0,78`) se pose
                // et reste au sol jusqu'à avoir repris son souffle (`fatigue <= 0,30`), sauf
                // au-dessus d'un obstacle ou de l'eau (`sur_obstacle`).
                let doit_se_reposer =
                    cr.fatigue >= 0.78 || (cr.hauteur_vol <= 0.5 && cr.fatigue > 0.30);
                let veut_piquer =
                    !sur_obstacle && (attrait_sol > 0.35 || effort <= 0.28 || doit_se_reposer);
                let h_cible = if veut_piquer {
                    0.0
                } else {
                    c.vol.altitude_croisiere(cr.genome.vol)
                };
                if cr.hauteur_vol < h_cible {
                    cr.hauteur_vol = (cr.hauteur_vol + 8.0 * dt).min(h_cible);
                } else if cr.hauteur_vol > h_cible {
                    cr.hauteur_vol = (cr.hauteur_vol - 12.0 * dt).max(h_cible);
                }
            }
            if !vol_actif || cr.hauteur_vol <= 1.0 {
                repousser_des_obstacles(&mut cr.corps, &self.obstacles, c.restitution_murs);
                if c.objets_physiques.actif && !self.objets_physiques.is_empty() {
                    repousser_corps_des_objets(
                        &mut cr.corps,
                        &self.objets_physiques,
                        cr.objet_physique_porte,
                        c.restitution_murs,
                    );
                }
                if let Some(t) = terrain {
                    t.contraindre_corps_pour(
                        &mut cr.corps,
                        pos_avant,
                        c.restitution_murs,
                        cr.genome.aquatique,
                    );
                }
            }
        }
        for b in &mut self.billes {
            let pos_avant = b.corps.position;
            b.corps.integrer(dt, c.frottement, c.frottement_angulaire);
            b.corps
                .contraindre_aux_murs(c.largeur, c.hauteur, c.restitution_murs);
            repousser_des_obstacles(&mut b.corps, &self.obstacles, c.restitution_murs);
            if let Some(t) = terrain {
                t.contraindre_corps(&mut b.corps, pos_avant, c.restitution_murs);
            }
        }
        self.grille_corps_a_jour = false;
    }

    /// 7. Reconstruction de la grille plate des corps mobiles.
    fn reconstruire_grille_corps(&mut self) {
        let mut rayon_max = 0.0f32;
        for c in &self.creatures {
            rayon_max = rayon_max.max(c.corps.rayon);
        }
        for b in &self.billes {
            rayon_max = rayon_max.max(b.corps.rayon);
        }
        let creatures_iter = self.creatures.iter().enumerate().map(|(rang, creature)| {
            let c = &creature.corps;
            (
                c.position,
                EntreeCorps {
                    id: creature.id,
                    position: c.position,
                    rayon: c.rayon,
                    rang: rang as u32,
                },
            )
        });
        let billes_iter = self.billes.iter().map(|bille| {
            let c = &bille.corps;
            (
                c.position,
                EntreeCorps {
                    id: bille.id,
                    position: c.position,
                    rayon: c.rayon,
                    rang: u32::MAX,
                },
            )
        });
        self.grille_corps
            .reconstruire(rayon_max, creatures_iter.chain(billes_iter));
        self.grille_corps_a_jour = true;
    }

    /// 8. Collisions entre corps (créatures et billes mélangées) : tous les
    ///    corps par identifiant croissant ; chaque paire une seule fois, la
    ///    plus petite identité d'abord ; voisins trouvés par la grille.
    fn collisions_entre_corps(&mut self) {
        let mut voisins = std::mem::take(&mut self.tampon_voisins_rangs);
        let mut collision = false;

        if self.billes.is_empty() {
            // Chemin rapide : `creatures` est déjà trié par `id` croissant et
            // chaque voisin fournit son `rang` direct sans recherche binaire.
            for i in 0..self.creatures.len() {
                let (id, position, rayon) = {
                    let c = &self.creatures[i];
                    (c.id, c.corps.position, c.corps.rayon)
                };
                self.grille_corps
                    .voisins_rangs_dans(position, rayon, &mut voisins);
                for &(autre_id, rang_autre) in &voisins {
                    if autre_id > id {
                        let (a, b) = deux_elements_mut(&mut self.creatures, i, rang_autre as usize);
                        resoudre_paire(&mut a.corps, &mut b.corps);
                        collision = true;
                    }
                }
            }
        } else {
            let mut ordre = std::mem::take(&mut self.ordre_corps);
            ordre.clear();
            ordre.extend(
                self.creatures
                    .iter()
                    .enumerate()
                    .map(|(rang, c)| (c.id, Place::Creature(rang))),
            );
            ordre.extend(
                self.billes
                    .iter()
                    .enumerate()
                    .map(|(rang, b)| (b.id, Place::Bille(rang))),
            );
            ordre.sort_unstable_by_key(|&(id, _)| id);

            for &(id, place) in &ordre {
                let (position, rayon) = {
                    let c = self.corps_a(place);
                    (c.position, c.rayon)
                };
                self.grille_corps
                    .voisins_rangs_dans(position, rayon, &mut voisins);
                for &(autre_id, rang_autre) in &voisins {
                    if autre_id > id {
                        let place_autre = if rang_autre != u32::MAX {
                            Place::Creature(rang_autre as usize)
                        } else {
                            self.place(autre_id)
                        };
                        let (a, b) = self.deux_corps_mut(place, place_autre);
                        resoudre_paire(a, b);
                        collision = true;
                    }
                }
            }
            self.ordre_corps = ordre;
        }

        if collision {
            self.grille_corps_a_jour = false;
        }
        self.tampon_voisins_rangs = voisins;
    }

    /// 9. Repas : créatures par identifiant croissant ; chacune mange,
    ///    par identifiant croissant, les granules dont le centre est dans le
    ///    rayon de capture d'une de ses bouches, tant que sa réserve est
    ///    sous `energie_max`. Une granule mangée est aussitôt marquée et
    ///    sortie de la grille : personne d'autre ne peut la manger.
    fn repas(&mut self) {
        let capture = self.config.rayon_granule + MARGE_CAPTURE_BOUCHE;
        let niche_actif = self.config.niche.actif;
        let energie_transport_max = if niche_actif {
            Energie::depuis_unites(self.config.niche.energie_transport_max)
        } else {
            Energie::ZERO
        };
        let delai_transport_pas = if niche_actif {
            (self.config.niche.delai_transport / self.config.pas_de_temps)
                .round()
                .max(1.0) as u16
        } else {
            0
        };
        let mut voisins = std::mem::take(&mut self.tampon_voisins);
        for i in 0..self.creatures.len() {
            let veut_saisir = niche_actif
                && self.creatures[i].cooldown_niche == 0
                && self.creatures[i].energie_transportee < energie_transport_max
                && self.creatures[i].action_niche >= SEUIL_TRANSPORT
                && self.creatures[i].action_niche < SEUIL_CONSTRUIRE_NID;
            if self.creatures[i].energie >= self.energie_max_creature && !veut_saisir {
                continue;
            }
            if self.config.vol.actif
                && self.creatures[i].hauteur_vol > crate::vol::HAUTEUR_CONTACT_VOL
            {
                continue;
            }
            let nombre_bouches = self.creatures[i].plan.nombre(TypeOrgane::Bouche);
            for numero_bouche in 0..nombre_bouches {
                let peut_saisir_maintenant = niche_actif
                    && self.creatures[i].cooldown_niche == 0
                    && self.creatures[i].energie_transportee < energie_transport_max
                    && self.creatures[i].action_niche >= SEUIL_TRANSPORT
                    && self.creatures[i].action_niche < SEUIL_CONSTRUIRE_NID;
                if self.creatures[i].energie >= self.energie_max_creature && !peut_saisir_maintenant
                {
                    break;
                }
                let bouche = {
                    let c = &self.creatures[i];
                    let organe = c
                        .plan
                        .organes_de_type(TypeOrgane::Bouche)
                        .nth(numero_bouche)
                        .expect("bouche comptée");
                    c.vers_monde(organe.position)
                };
                self.grille_granules
                    .voisins_dans(bouche, capture, &mut voisins);
                for &id in &voisins {
                    let peut_saisir = niche_actif
                        && self.creatures[i].cooldown_niche == 0
                        && self.creatures[i].energie_transportee < energie_transport_max
                        && self.creatures[i].action_niche >= SEUIL_TRANSPORT
                        && self.creatures[i].action_niche < SEUIL_CONSTRUIRE_NID;
                    if self.creatures[i].energie >= self.energie_max_creature && !peut_saisir {
                        break;
                    }
                    let Some(rang) = self.rang_granule(id) else {
                        continue;
                    };
                    if (self.granules[rang].position - bouche).norme_carre() > capture * capture {
                        continue; // le disque touche, mais le centre est hors de portée
                    }
                    // Niche aquatique protégée (étape 9b) : les oiseaux ne broutent pas les algues
                    // immergées, réservées aux poissons et amphibiens non volants.
                    if self.config.vol.actif
                        && self.config.vol.peut_voler(self.creatures[i].genome.vol)
                        && self
                            .terrain
                            .as_ref()
                            .is_some_and(|t| t.est_dans_l_eau(self.granules[rang].position))
                    {
                        continue;
                    }
                    // Étape 12b : protection des caches stockées dans un nid solide d'une autre espèce.
                    if niche_actif
                        && self.config.niche.protection_caches_nid
                        && !self.nids.is_empty()
                    {
                        let pos_g = self.granules[rang].position;
                        let esp_c = self.creatures[i].espece_id;
                        let fond_c = self.creatures[i].fondateur;
                        let e_max_n = self.config.niche.energie_nid_max;
                        let protegee_par_autre = self.nids.iter().any(|nid| {
                            nid.integrite(e_max_n) >= 0.25
                                && (nid.position - pos_g).norme() < nid.rayon
                                && !nid.est_allie(esp_c, fond_c)
                        });
                        if protegee_par_autre {
                            continue;
                        }
                    }
                    // Étape 12 : saisie pour transport/stockage en poche (conservation exacte).
                    if peut_saisir {
                        let pos_g = self.granules[rang].position;
                        let espece_g = self.granules[rang].espece;
                        let e_g = self.marquer_granule_retiree(rang);
                        self.creatures[i].energie_transportee += e_g;
                        self.creatures[i].espece_transportee = espece_g;
                        self.creatures[i].cooldown_niche = delai_transport_pas;
                        self.noter_pillage_nid_si_applicable(i, pos_g);
                        continue;
                    }
                    // Niche omnivore protégée (fruits à coque / noix) : quand `niche_omnivore`
                    // est actif, seuls les omnivores munis d'une mâchoire peuvent briser et
                    // consommer les fruits riches (`espece_fruit`), évitant que les herbivores
                    // purs ne les détruisent par compétition d'exploitation.
                    if self.config.ecologie.actif
                        && self.config.ecologie.niche_omnivore
                        && self.config.flore.actif
                        && self.granules[rang].origine != OrigineGranule::Carcasse
                        && self.espece_est_fruit(self.granules[rang].espece)
                        && self.creatures[i].genome.classe() != Classe::Omnivore
                    {
                        continue;
                    }
                    let (creature_id, energie_granule) =
                        (self.creatures[i].id, self.granules[rang].energie);
                    self.noter(|| Evenement::Repas {
                        creature: creature_id,
                        granule: id,
                        energie: energie_granule,
                    });
                    let carcasse = self.granules[rang].origine == OrigineGranule::Carcasse;
                    let pos_granule = self.granules[rang].position;
                    let espece_granule = self.granules[rang].espece;
                    let age_granule = self.granules[rang].age;
                    let mut energie = self.marquer_granule_retiree(rang);
                    self.noter_pillage_nid_si_applicable(i, pos_granule);
                    if !carcasse {
                        if let Some(sol) = &mut self.sol_vivant {
                            sol.brouter(
                                pos_granule,
                                self.config.largeur,
                                self.config.hauteur,
                                self.config.flore.epuisement_paturage,
                            );
                        }
                        if self.config.flore.defense_adaptative
                            && let Some(fd) = &mut self.flore_dynamique
                        {
                            fd.noter_repas(espece_granule, self.config.flore.vitesse_defense_flore);
                        }
                    }
                    let toxique = !carcasse && self.espece_est_toxique(espece_granule);
                    if toxique {
                        // Baie toxique (étape 8b.3a) : l'énergie de la baie
                        // retourne au réservoir, et la toxine retire de
                        // l'énergie à la créature au prorata de sa part
                        // herbivore `(1 - regime)`, renvoyée aussi au réservoir
                        // (conservation exacte de l'énergie).
                        self.reservoir += energie;
                        let regime = self.creatures[i].genome.regime;
                        let degats = self.config.flore.cout_toxine * (1.0 - regime).clamp(0.0, 1.0);
                        let perte = self.creatures[i]
                            .energie
                            .min(Energie::depuis_unites(degats));
                        self.creatures[i].energie -= perte;
                        self.reservoir += perte;
                        let declin = self.config.flore.declin_memoire;
                        let vie_active = self.config.vie_interieure.actif;
                        let creature = &mut self.creatures[i];
                        if vie_active && degats > 0.0 {
                            creature.peur = 1.0;
                        }
                        if self.config.cognition.neuromodulation_synaptique_active()
                            || self.config.memoire_rapide.actif
                        {
                            creature.neuromodulateur = (creature.neuromodulateur - 0.85).max(-1.0);
                        }
                        creature.memoire_delta.apprendre_repas(
                            espece_granule,
                            -1.0,
                            creature.genome.plasticite_delta,
                            declin,
                        );
                        creature.granules_mangees += 1;
                        self.cumuls.granules_mangees += 1;
                        self.cumuls.repas_baies_toxiques += 1;
                        if self.config.cognition.actif {
                            self.propager_apprentissage_social(i, espece_granule, -1.0);
                        }
                        continue;
                    }
                    if self.config.predation.actif {
                        // Digestion (étape 5b) : `energie × (1 − regime)` est
                        // assimilée, le reste va au réservoir. Une carcasse,
                        // avec les charognes, se digère aussi comme de la
                        // viande pour la part carnivore du régime, pondérée
                        // par sa fraîcheur si le pourrissement est actif.
                        let p = &self.config.predation;
                        let regime = self.creatures[i].genome.regime;
                        let mut fraction = p.rendement_granule(regime, carcasse);
                        if self.config.ecologie.actif
                            && self.config.ecologie.niche_omnivore
                            && self.creatures[i].genome.classe() == Classe::Omnivore
                        {
                            let f_omni =
                                crate::ecologie::ConfigEcologie::facteur_niche_omnivore(regime);
                            if carcasse {
                                fraction = (fraction + 0.50 * f_omni * p.rendement_predation)
                                    .min(p.rendement_predation);
                            } else if self.config.flore.actif
                                && self.espece_est_fruit(espece_granule)
                            {
                                fraction = (fraction + 0.75 * f_omni).min(1.0);
                            }
                        }
                        if carcasse && p.duree_carcasse > 0.0 {
                            fraction *=
                                p.fraicheur_carcasse(age_granule as f32 * self.config.pas_de_temps);
                        }
                        let assimilee = energie.part(fraction);
                        self.reservoir += energie - assimilee;
                        energie = assimilee;
                    }
                    let flore_actif = self.config.flore.actif;
                    let est_fruit = self.espece_est_fruit(espece_granule);
                    let declin = self.config.flore.declin_memoire;
                    let delai_graine = if flore_actif
                        && est_fruit
                        && !carcasse
                        && self.config.flore.flore_evolutive
                        && self.config.flore.delai_endozoochorie > 0.0
                    {
                        Some(
                            (self.config.flore.delai_endozoochorie / self.config.pas_de_temps)
                                .round()
                                .clamp(1.0, f32::from(u16::MAX)) as u16,
                        )
                    } else {
                        None
                    };
                    let creature = &mut self.creatures[i];
                    creature.energie += energie;
                    creature.granules_mangees += 1;
                    creature.energie_mangee += energie;
                    if self.config.cognition.neuromodulation_synaptique_active()
                        || self.config.memoire_rapide.actif
                    {
                        let boost = if est_fruit { 1.0 } else { 0.55 };
                        creature.neuromodulateur = (creature.neuromodulateur + boost).min(1.0);
                    }
                    if let Some(pas_graine) = delai_graine
                        && creature.graine_transportee.is_none()
                    {
                        creature.graine_transportee = Some((espece_granule, pas_graine));
                    }
                    if carcasse {
                        creature.bilan.gagne_carcasses += energie;
                    } else {
                        creature.bilan.gagne_plantes += energie;
                        if flore_actif {
                            let valence = if est_fruit { 1.0 } else { 0.35 };
                            creature.memoire_delta.apprendre_repas(
                                espece_granule,
                                valence,
                                creature.genome.plasticite_delta,
                                declin,
                            );
                            if est_fruit {
                                self.cumuls.repas_fruits_riches += 1;
                                if self.config.cognition.actif {
                                    self.propager_apprentissage_social(i, espece_granule, 1.0);
                                }
                            }
                        }
                    }
                    self.cumuls.granules_mangees += 1;
                }
            }
        }
        self.tampon_voisins = voisins;
    }

    /// Apprentissage social DeltaNet (étape 10b) : les alliés proches
    /// (`rayon_apprentissage_social`, même classe) observent un congénère
    /// manger un fruit riche ou une baie toxique et mettent à jour faiblement
    /// leur propre `MemoireDelta`.
    fn propager_apprentissage_social(
        &mut self,
        rang_mangeur: usize,
        espece_granule: u8,
        valence: f32,
    ) {
        let rayon = self.config.cognition.rayon_apprentissage_social;
        let taux = self.config.cognition.taux_apprentissage_social;
        if rayon <= 0.0 || taux <= 0.0 {
            return;
        }
        let pos = self.creatures[rang_mangeur].corps.position;
        let classe = self.creatures[rang_mangeur].genome.classe();
        let declin = self.config.flore.declin_memoire;
        let r_carre = rayon * rayon;
        let min_b = Vec2::new(pos.x - rayon, pos.y - rayon);
        let max_b = Vec2::new(pos.x + rayon, pos.y + rayon);
        let creatures = &mut self.creatures;
        let mut nb_appris = 0u64;
        self.grille_corps.parcourir_boite(min_b, max_b, |entree| {
            let r_idx = entree.rang;
            if r_idx == u32::MAX {
                return;
            }
            let k = r_idx as usize;
            if k == rang_mangeur || k >= creatures.len() {
                return;
            }
            let autre = &mut creatures[k];
            if autre.morte
                || autre.genome.plasticite_delta <= 0.0
                || autre.genome.classe() != classe
            {
                return;
            }
            let d = autre.corps.position - pos;
            if d.x * d.x + d.y * d.y <= r_carre {
                autre.memoire_delta.apprendre_repas(
                    espece_granule,
                    valence,
                    autre.genome.plasticite_delta * taux,
                    declin,
                );
                nb_appris += 1;
            }
        });
        self.cumuls.apprentissages_sociaux += nb_appris;
    }

    /// 9 bis. Morsures (prédation active). Les mordeurs, par identifiant
    ///     croissant, chacun muni d'une mâchoire et encore en vie. La
    ///     mâchoire est à l'avant du corps (comme la bouche). Une créature
    ///     est mordue si son centre est à moins de
    ///     `rayon_cible + portee_machoire` de la mâchoire et si
    ///     `rayon_cible ≤ rayon_mordeur × rapport_taille_max` et, avec
    ///     `epargner_sa_lignee`, si elle n'est pas de la lignée du mordeur
    ///     (`ConfigPredation::peut_mordre`) ; toutes celles
    ///     qui le sont, par identifiant croissant. Une morsure prend à la
    ///     victime `force_morsure × taille × dt` de sa réserve (au plus ce
    ///     qu'elle a) ; le mordeur en assimile la part
    ///     `regime × rendement_predation`, sans dépasser `energie_max` ; le
    ///     reste va au réservoir. Une victime dont la réserve tombe à zéro
    ///     meurt **tuée** : la même part de son corps va au mordeur (sans
    ///     dépasser `energie_max`), la part non assimilable au réservoir, et
    ///     ce que le mordeur ne peut plus absorber reste dans le corps, qui
    ///     devient une carcasse à l'étape 11.
    /// 9 bis-niche. Construction de niche physique (étape 12) :
    ///     - dépôt des granules transportées en poche (conservation exacte),
    ///     - construction / entretien des nids (transfert exact créature → nid),
    ///     - érosion naturelle des nids (retour exact nid → réservoir).
    fn appliquer_niche(&mut self, dt: f32) {
        let cfg = self.config.niche.clone();
        let delai_pas = (cfg.delai_transport / self.config.pas_de_temps)
            .round()
            .max(1.0) as u16;
        let reserve_securite = Energie::depuis_unites(30.0);
        let energie_nid_max = Energie::depuis_unites(cfg.energie_nid_max);
        let delta_construction = Energie::depuis_unites(cfg.debit_construction_nid * dt);
        let dist_min_nids = cfg.rayon_nid * 2.2;
        let hebb_actif = self.config.cognition.neuromodulation_synaptique_active()
            || self.config.memoire_rapide.actif;
        let vol_actif = self.config.vol.actif;

        // Dépôts à créer après la boucle sur les créatures.
        let mut depots: Vec<(Vec2, u8, Energie)> = Vec::new();
        // Soins parentaux au nid à appliquer après la boucle (passage 12b).
        let mut soins_nid: Vec<(usize, Vec2, f32, u32, Identifiant, u8, Energie)> = Vec::new();
        // Nouveaux nids à créer après la boucle sur les créatures.
        let mut nouveaux_nids: Vec<(Vec2, Energie, u32, Identifiant)> = Vec::new();

        for i in 0..self.creatures.len() {
            let creature = &mut self.creatures[i];
            if creature.morte {
                continue;
            }
            if creature.cooldown_niche > 0 {
                creature.cooldown_niche -= 1;
            }
            if vol_actif && creature.hauteur_vol > crate::vol::HAUTEUR_CONTACT_VOL {
                continue;
            }
            let act = creature.action_niche;

            // 1. Dépôt d'une granule transportée (zone moyenne).
            if (SEUIL_TRANSPORT..SEUIL_CONSTRUIRE_NID).contains(&act)
                && creature.cooldown_niche == 0
                && creature.energie_transportee > Energie::ZERO
            {
                let e = creature.energie_transportee;
                let esp = creature.espece_transportee;
                let pos = creature.corps.position;
                creature.energie_transportee = Energie::ZERO;
                creature.cooldown_niche = delai_pas;
                // Si déposée dans un nid allié, on crédite le nid (et on tente le soin parental
                // direct aux juvéniles du nid, passage 12b).
                let mut nid_allie_trouve: Option<(Vec2, f32)> = None;
                for nid in &mut self.nids {
                    if nid.est_allie(creature.espece_id, creature.fondateur)
                        && (nid.position - pos).norme() < nid.rayon
                    {
                        nid.depots_caches = nid.depots_caches.saturating_add(1);
                        nid_allie_trouve = Some((nid.position, nid.rayon));
                        if hebb_actif {
                            creature.neuromodulateur = (creature.neuromodulateur + 0.25).min(1.0);
                        }
                        break;
                    }
                }
                if let Some((nid_pos, nid_r)) = nid_allie_trouve
                    && cfg.soin_juveniles_nid
                {
                    soins_nid.push((
                        i,
                        nid_pos,
                        nid_r,
                        creature.espece_id,
                        creature.fondateur,
                        esp,
                        e,
                    ));
                } else {
                    depots.push((pos, esp, e));
                }
                continue;
            }

            // 2. Construction / entretien d'un nid (zone haute).
            if act >= SEUIL_CONSTRUIRE_NID
                && delta_construction > Energie::ZERO
                && creature.energie > reserve_securite
            {
                let dispo = creature.energie - reserve_securite;
                let invest = delta_construction.min(dispo);
                if invest <= Energie::ZERO {
                    continue;
                }
                let pos = creature.corps.position;
                // Cherche un nid allié existant à portée d'entretien.
                let mut nid_allie_proche: Option<usize> = None;
                let mut trop_proche_autre = false;
                for (idx, nid) in self.nids.iter().enumerate() {
                    let d = (nid.position - pos).norme();
                    if d < dist_min_nids {
                        if nid.est_allie(creature.espece_id, creature.fondateur) {
                            nid_allie_proche = Some(idx);
                            break;
                        } else {
                            trop_proche_autre = true;
                        }
                    }
                }
                if let Some(idx) = nid_allie_proche {
                    let nid = &mut self.nids[idx];
                    if nid.energie_structure < energie_nid_max {
                        let ajout = invest.min(energie_nid_max - nid.energie_structure);
                        creature.energie -= ajout;
                        creature.bilan.depense_totale += ajout;
                        nid.energie_structure += ajout;
                    }
                } else if !trop_proche_autre
                    && self.nids.len() + nouveaux_nids.len() < cfg.max_nids
                    && !nouveaux_nids
                        .iter()
                        .any(|(p, _, _, _)| (*p - pos).norme() < dist_min_nids)
                {
                    let ajout = invest.min(energie_nid_max);
                    creature.energie -= ajout;
                    creature.bilan.depense_totale += ajout;
                    nouveaux_nids.push((pos, ajout, creature.espece_id, creature.fondateur));
                }
            }
        }

        // Étape 12b : soin parental direct aux juvéniles alliés affamés dans le nid (conservation exacte).
        for (idx_parent, nid_pos, nid_r, esp_p, fond_p, esp_g, mut reste_e) in soins_nid {
            let mut meilleur_juv: Option<usize> = None;
            let mut min_energie = self.energie_max_creature;
            for (j, cand) in self.creatures.iter().enumerate() {
                if j == idx_parent || cand.morte || !cand.en_croissance {
                    continue;
                }
                if cand.energie >= min_energie {
                    continue;
                }
                let allie = if esp_p > 0 && cand.espece_id > 0 {
                    esp_p == cand.espece_id
                } else {
                    fond_p == cand.fondateur
                };
                if allie && (cand.corps.position - nid_pos).norme() < nid_r {
                    min_energie = cand.energie;
                    meilleur_juv = Some(j);
                }
            }
            if let Some(j) = meilleur_juv {
                let place = self.energie_max_creature - self.creatures[j].energie;
                let donne = reste_e.min(place);
                if donne > Energie::ZERO {
                    self.creatures[j].energie += donne;
                    self.creatures[j].bilan.gagne_plantes += donne;
                    reste_e -= donne;
                    if hebb_actif {
                        self.creatures[idx_parent].neuromodulateur =
                            (self.creatures[idx_parent].neuromodulateur + 0.35).min(1.0);
                        self.creatures[j].neuromodulateur =
                            (self.creatures[j].neuromodulateur + 0.30).min(1.0);
                    }
                }
            }
            if reste_e > Energie::ZERO {
                let pos_parent = self.creatures[idx_parent].corps.position;
                depots.push((pos_parent, esp_g, reste_e));
            }
        }

        // Création des granules déposées (énergie déjà prélevée de `energie_transportee`).
        for (pos, esp, e) in depots {
            let marge = self.config.rayon_granule;
            let pos_valide = Vec2::new(
                pos.x.clamp(marge, self.config.largeur - marge),
                pos.y.clamp(marge, self.config.hauteur - marge),
            );
            self.creer_granule_complete(pos_valide, OrigineGranule::Repousse, esp, e);
        }

        // Création des nouveaux nids.
        for (pos, energie_structure, espece_id, fondateur) in nouveaux_nids {
            let id = self.nouvel_identifiant();
            self.nids.push(Nid {
                id,
                position: pos,
                rayon: cfg.rayon_nid,
                energie_structure,
                espece_id,
                fondateur,
                age: 0,
                depots_caches: 0,
            });
        }

        // 3. Érosion naturelle des nids (retour exact au réservoir).
        let erosion = Energie::depuis_unites(cfg.taux_erosion_nid * dt);
        for nid in &mut self.nids {
            let perte = erosion.min(nid.energie_structure);
            nid.energie_structure -= perte;
            self.reservoir += perte;
            nid.age += 1;
        }
        self.nids.retain(|n| n.energie_structure > Energie::ZERO);
    }

    /// 9 ter. Transmission culturelle, imitation mentor → apprenant et mesure
    ///        passive d'information mutuelle du proto-langage (étape 13).
    ///
    /// Cadencée tous les 15 pas (~0,5 s simulé) pour conjuguer coût CPU
    /// négligeable, apprentissage lisse et déterminisme strict.
    fn appliquer_culture(&mut self, dt: f32) {
        const PERIODE_CULTURE: u64 = 15;
        if !self.nombre_de_pas.is_multiple_of(PERIODE_CULTURE) {
            return;
        }
        let cfg = self.config.culture.clone();
        let flore_actif = self.config.flore.actif;
        let niche_actif = self.config.niche.actif;
        let dt_eff = dt * PERIODE_CULTURE as f32;

        // 1. Imitation comportementale et transfert de mémoire gustative DeltaNet.
        if cfg.rayon_imitation > 0.0
            && (cfg.taux_imitation > 0.0 || (flore_actif && cfg.taux_transmission_delta > 0.0))
        {
            if !self.grille_corps_a_jour {
                self.reconstruire_grille_corps();
            }
            let r2 = cfg.rayon_imitation * cfg.rayon_imitation;
            let n = self.creatures.len();
            let mut voisins = std::mem::take(&mut self.tampon_voisins_rangs);
            let mut transferts: Vec<(usize, [f32; 8], usize, f32, crate::flore::MemoireDelta)> =
                Vec::new();

            for i in 0..n {
                let app = &self.creatures[i];
                if app.morte || (!app.en_croissance && app.genome.plasticite_hebb < 0.15) {
                    continue;
                }
                let pos_i = app.corps.position;
                let esp_i = app.espece_id;
                let classe_i = app.genome.classe();
                let age_i = app.age;
                let energie_i = app.energie;

                self.grille_corps
                    .voisins_rangs_dans(pos_i, cfg.rayon_imitation, &mut voisins);
                let mut meilleur: Option<(usize, u32, i64, Identifiant)> = None;
                for &(id_autre, rang_autre) in &voisins {
                    if rang_autre == u32::MAX {
                        continue;
                    }
                    let j = rang_autre as usize;
                    if j == i || j >= n {
                        continue;
                    }
                    let cand = &self.creatures[j];
                    if cand.morte || cand.age <= age_i || cand.energie <= energie_i {
                        continue;
                    }
                    let allie = if esp_i > 0 && cand.espece_id > 0 {
                        esp_i == cand.espece_id
                    } else {
                        classe_i == cand.genome.classe()
                    };
                    if !allie || (cand.corps.position - pos_i).norme_carre() > r2 {
                        continue;
                    }
                    let cle = (cand.descendants, cand.energie.milliemes());
                    match meilleur {
                        None => meilleur = Some((j, cle.0, cle.1, id_autre)),
                        Some((_, d_best, e_best, id_best))
                            if cle > (d_best, e_best)
                                || (cle == (d_best, e_best) && id_autre < id_best) =>
                        {
                            meilleur = Some((j, cle.0, cle.1, id_autre));
                        }
                        _ => {}
                    }
                }
                if let Some((j, _, _, _)) = meilleur {
                    let mentor = &self.creatures[j];
                    let mut cmds = [0.0f32; 8];
                    let nb_cmd = mentor.commandes.len().min(8);
                    cmds[..nb_cmd].copy_from_slice(&mentor.commandes[..nb_cmd]);
                    transferts.push((
                        i,
                        cmds,
                        nb_cmd,
                        mentor.corps.orientation,
                        mentor.memoire_delta,
                    ));
                }
            }
            self.tampon_voisins_rangs = voisins;

            for (i, cmds_mentor, nb_cmd, ori_mentor, delta_mentor) in transferts {
                let app = &mut self.creatures[i];
                let mult_juv = if app.en_croissance {
                    cfg.bonus_imitation_juvenile
                } else {
                    1.0
                };
                let mut modifie = false;
                let alignes = (ori_mentor - app.corps.orientation).cos() > 0.7;
                let taux_cerv = cfg.taux_imitation
                    * dt_eff
                    * (0.08 + 0.92 * app.genome.plasticite_hebb)
                    * mult_juv;
                if taux_cerv > 0.0
                    && let Pilote::Cerveau(cerveau) = &mut app.pilote
                    && cerveau.appliquer_imitation_culturelle(
                        &app.entrees,
                        &app.etats_caches,
                        &app.commandes,
                        &cmds_mentor[..nb_cmd],
                        taux_cerv,
                        alignes,
                    )
                {
                    modifie = true;
                }
                if flore_actif && cfg.taux_transmission_delta > 0.0 {
                    let taux_delta = (cfg.taux_transmission_delta * dt_eff * mult_juv).min(1.0);
                    if app
                        .memoire_delta
                        .copier_culturellement(&delta_mentor, taux_delta)
                    {
                        modifie = true;
                    }
                }
                if modifie {
                    self.stats_proto_langage.imitations_cumulees += 1;
                }
            }
        }

        // 2. Mesure passive de l'information mutuelle de Shannon (lecture seule,
        //    aucune récompense scriptée : l'évolution choisit librement le code).
        for c in &self.creatures {
            if c.morte {
                continue;
            }
            let sig = code_signal(c.signal_a, c.signal_b);
            let mot_g = c.commandes.first().copied().unwrap_or(0.0);
            let mot_d = c.commandes.get(1).copied().unwrap_or(0.0);
            let ctx = if c.peur >= 0.35 {
                1 // danger
            } else if niche_actif
                && (c.energie_transportee > Energie::ZERO
                    || c.action_niche >= SEUIL_TRANSPORT
                    || c.abri_nid >= 0.5)
            {
                3 // niche / transport / abri
            } else if c.genome.machoire.is_some() && (mot_g + mot_d) >= 1.35 && c.faim >= 0.30 {
                4 // chasse active
            } else if c.faim >= 0.55 {
                2 // faim
            } else {
                0 // calme
            };
            self.stats_proto_langage.noter_emission(sig, ctx);

            let recu = code_signal(c.ecoute_a, c.ecoute_b);
            let action = if niche_actif && c.action_niche >= SEUIL_TRANSPORT {
                3 // action niche
            } else if (mot_g + mot_d) >= 1.45 {
                1 // sprint / fuite / poursuite
            } else if (mot_g - mot_d).abs() >= 0.35 {
                2 // virage / réorientation
            } else {
                0 // calme / croisière
            };
            self.stats_proto_langage.noter_reception(recu, action);
        }
    }

    /// Étape 17b-bis : si une créature prélève de la nourriture dans un nid actif
    /// sans entretenir ce nid, les témoins alliés à ce nid mémorisent cet individu
    /// comme tricheur/pilleur (dilemme social naturel entre congénères sosies).
    fn noter_pillage_nid_si_applicable(&mut self, rang_voleur: usize, pos_granule: Vec2) {
        if !self.config.memoire_sociale.actif
            || !self.config.memoire_sociale.kleptoparasitisme_actif
            || !self.config.niche.actif
            || self.nids.is_empty()
        {
            return;
        }
        if self.creatures[rang_voleur].action_niche >= SEUIL_CONSTRUIRE_NID {
            return;
        }
        let e_max_n = self.config.niche.energie_nid_max;
        let Some((nid_esp, nid_fond)) = self.nids.iter().find_map(|nid| {
            (nid.integrite(e_max_n) >= 0.25 && (nid.position - pos_granule).norme() < nid.rayon)
                .then_some((nid.espece_id, nid.fondateur))
        }) else {
            return;
        };
        let id_voleur = self.creatures[rang_voleur].id;
        let classe_v = self.creatures[rang_voleur].genome.classe();
        self.propager_trahison_temoins(
            pos_granule,
            id_voleur,
            0,
            nid_esp,
            nid_fond,
            classe_v,
            0.60,
        );
    }

    /// Étape 17b-bis : propage une pénalité de réputation aux témoins alliés
    /// présents dans `portee_reconnaissance` d'une agression ou d'un pillage.
    #[allow(clippy::too_many_arguments)]
    fn propager_trahison_temoins(
        &mut self,
        pos: Vec2,
        id_auteur: Identifiant,
        id_victime: Identifiant,
        espece_cible: u32,
        fondateur_cible: Identifiant,
        classe_cible: Classe,
        facteur_penalite: f32,
    ) {
        let portee = self.config.memoire_sociale.portee_reconnaissance;
        let pen_base = self.config.memoire_sociale.penalite_trahison * facteur_penalite;
        let capacite = self.config.memoire_sociale.capacite;
        if portee <= 0.0 || pen_base <= 0.0 {
            return;
        }
        let r2 = portee * portee;
        let min_b = Vec2::new(pos.x - portee, pos.y - portee);
        let max_b = Vec2::new(pos.x + portee, pos.y + portee);
        let creatures = &mut self.creatures;
        self.grille_corps.parcourir_boite(min_b, max_b, |entree| {
            let r_idx = entree.rang;
            if r_idx == u32::MAX {
                return;
            }
            let k = r_idx as usize;
            if k >= creatures.len() {
                return;
            }
            let temoin = &mut creatures[k];
            if temoin.morte
                || temoin.id == id_auteur
                || temoin.id == id_victime
                || temoin.genome.memoire_sociale <= 0.01
            {
                return;
            }
            let allie = if espece_cible > 0 && temoin.espece_id > 0 {
                espece_cible == temoin.espece_id
            } else if fondateur_cible > 0 {
                fondateur_cible == temoin.fondateur
            } else {
                classe_cible == temoin.genome.classe()
            };
            if !allie {
                return;
            }
            let d = temoin.corps.position - pos;
            if d.x * d.x + d.y * d.y <= r2 {
                let fm = temoin.genome.memoire_sociale;
                temoin.memoire_sociale.enregistrer_interaction(
                    id_auteur,
                    -pen_base * fm,
                    0.45 * fm,
                    capacite,
                );
            }
        });
    }

    /// 9 quater. Mémoire sociale individuelle (étape 17b — Palier 2) :
    /// déclin exponentiel lent de la mémoire associative, renforcement
    /// positif lors d'une coexistence pacifique bénéfique avec un voisin allié,
    /// et éventuel kleptoparasitisme de poche au contact (étape 17b-bis,
    /// conservation exacte `Energie(i64)`).
    ///
    /// Cadencée tous les 15 pas (~0,5 s simulé) : coût CPU négligeable et
    /// déterminisme strict.
    fn appliquer_memoire_sociale(&mut self, dt: f32) {
        const PERIODE_MEMOIRE_SOCIALE: u64 = 15;
        if !self.nombre_de_pas.is_multiple_of(PERIODE_MEMOIRE_SOCIALE) {
            return;
        }
        let cfg = self.config.memoire_sociale.clone();
        let dt_eff = dt * PERIODE_MEMOIRE_SOCIALE as f32;
        let facteur_declin = (-cfg.declin_par_s * dt_eff).exp();

        if cfg.actif {
            for c in &mut self.creatures {
                if !c.morte {
                    c.memoire_sociale.decliner(facteur_declin);
                }
            }
        }

        if !self.grille_corps_a_jour {
            self.reconstruire_grille_corps();
        }
        let n = self.creatures.len();
        let mut voisins = std::mem::take(&mut self.tampon_voisins_rangs);

        // 1. Coexistence pacifique bénéfique → réputation positive (mode 17b uniquement).
        if cfg.actif && cfg.portee_reconnaissance > 0.0 && cfg.gain_interaction_positive > 0.0 {
            let r2 = cfg.portee_reconnaissance * cfg.portee_reconnaissance;
            let mut ajouts: Vec<(usize, Identifiant, f32, f32)> = Vec::new();

            for i in 0..n {
                let c = &self.creatures[i];
                if c.morte || c.genome.memoire_sociale <= 0.01 {
                    continue;
                }
                let contexte_positif = c.neuromodulateur > 0.05
                    || c.abri_nid > 0.25
                    || c.ecoute_a.max(c.ecoute_b) > 0.25;
                if !contexte_positif {
                    continue;
                }
                let pos_i = c.corps.position;
                let esp_i = c.espece_id;
                let classe_i = c.genome.classe();
                let force_mem = c.genome.memoire_sociale;
                self.grille_corps.voisins_rangs_dans(
                    pos_i,
                    cfg.portee_reconnaissance,
                    &mut voisins,
                );
                for &(id_autre, rang_autre) in &voisins {
                    if rang_autre == u32::MAX {
                        continue;
                    }
                    let j = rang_autre as usize;
                    if j == i || j >= n {
                        continue;
                    }
                    let autre = &self.creatures[j];
                    if autre.morte {
                        continue;
                    }
                    let allie = if esp_i > 0 && autre.espece_id > 0 {
                        esp_i == autre.espece_id
                    } else {
                        classe_i == autre.genome.classe()
                    };
                    if !allie || (autre.corps.position - pos_i).norme_carre() > r2 {
                        continue;
                    }
                    // En mode kleptoparasitisme, un tricheur avéré ne regagne pas de crédit
                    // simplement en restant à proximité.
                    if cfg.kleptoparasitisme_actif
                        && c.memoire_sociale.consulter(id_autre).0 < -0.15
                    {
                        continue;
                    }
                    ajouts.push((
                        i,
                        id_autre,
                        cfg.gain_interaction_positive * dt_eff * force_mem,
                        0.20 * dt_eff * force_mem,
                    ));
                }
            }

            for (i, id_autre, d_rep, d_fam) in ajouts {
                self.creatures[i].memoire_sociale.enregistrer_interaction(
                    id_autre,
                    d_rep,
                    d_fam,
                    cfg.capacite,
                );
            }
        }

        // 2. Étape 17b-bis : kleptoparasitisme de poche au contact (transfert exact Energie(i64)).
        let mut vols_temoins: Vec<(Vec2, Identifiant, Identifiant, u32, Identifiant, Classe)> =
            Vec::new();
        if cfg.kleptoparasitisme_actif && cfg.part_vol_poche > 0.0 && self.config.niche.actif {
            let seuil_faim_voleur = self.energie_max_creature.part(0.85);
            for i in 0..n {
                if self.creatures[i].morte || self.creatures[i].energie_transportee <= Energie::ZERO
                {
                    continue;
                }
                let pos_i = self.creatures[i].corps.position;
                let r_i = self.creatures[i].corps.rayon;
                let id_i = self.creatures[i].id;
                let parent_i = self.creatures[i].parent;
                let fond_i = self.creatures[i].fondateur;
                let esp_i = self.creatures[i].espece_id;
                let classe_i = self.creatures[i].genome.classe();
                let rayon_contact = r_i + 3.5;
                self.grille_corps
                    .voisins_rangs_dans(pos_i, rayon_contact, &mut voisins);
                let mut voleur_trouve: Option<usize> = None;
                for &(_id_autre, rang_autre) in &voisins {
                    if rang_autre == u32::MAX {
                        continue;
                    }
                    let j = rang_autre as usize;
                    if j == i || j >= n {
                        continue;
                    }
                    let autre = &self.creatures[j];
                    if autre.morte
                        || autre.parent == Some(id_i)
                        || parent_i == Some(autre.id)
                        || autre.action_niche >= SEUIL_CONSTRUIRE_NID
                        || autre.energie >= seuil_faim_voleur
                    {
                        continue;
                    }
                    let non_parente =
                        autre.fondateur != fond_i || autre.energie < self.creatures[i].energie;
                    if !non_parente {
                        continue;
                    }
                    let d_max = r_i + autre.corps.rayon + 1.5;
                    if (autre.corps.position - pos_i).norme_carre() <= d_max * d_max {
                        voleur_trouve = Some(j);
                        break;
                    }
                }
                if let Some(j) = voleur_trouve {
                    let poche = self.creatures[i].energie_transportee;
                    let max_vol =
                        Energie::depuis_unites(poche.en_unites() as f32 * cfg.part_vol_poche);
                    let place =
                        (self.energie_max_creature - self.creatures[j].energie).max(Energie::ZERO);
                    let vole = max_vol.min(poche).min(place);
                    if vole > Energie::ZERO {
                        self.creatures[i].energie_transportee -= vole;
                        self.creatures[j].energie += vole;
                        self.creatures[j].bilan.gagne_plantes += vole;
                        let id_voleur = self.creatures[j].id;
                        let fm = self.creatures[i].genome.memoire_sociale;
                        if cfg.actif && fm > 0.01 {
                            self.creatures[i].memoire_sociale.enregistrer_interaction(
                                id_voleur,
                                -cfg.penalite_trahison * fm,
                                0.60 * fm,
                                cfg.capacite,
                            );
                        }
                        if self.config.cognition.neuromodulation_synaptique_active()
                            || self.config.memoire_rapide.actif
                        {
                            self.creatures[i].neuromodulateur =
                                (self.creatures[i].neuromodulateur - 0.60).max(-1.0);
                            self.creatures[j].neuromodulateur =
                                (self.creatures[j].neuromodulateur + 0.45).min(1.0);
                        }
                        if cfg.actif {
                            vols_temoins.push((pos_i, id_voleur, id_i, esp_i, fond_i, classe_i));
                        }
                    }
                }
            }
        }
        self.tampon_voisins_rangs = voisins;

        // 3. Étape 19b : jeu écologique répété (mutualisme vs parasitisme) pour V2.2b Fast Weights.
        // Tempérament indépendant de `signature_individuelle(id)`, conservation exacte `Energie(i64)`.
        if self.config.memoire_rapide.actif && self.config.memoire_rapide.ecologie_sociale_repetee {
            const PORTEE_COOP: f32 = 14.0;
            const PORTEE_PARASITE: f32 = 10.0;
            const PORTEE_COOP2: f32 = PORTEE_COOP * PORTEE_COOP;
            const PORTEE_PARASITE2: f32 = PORTEE_PARASITE * PORTEE_PARASITE;
            const REDUCTION_METABO_COOP: f32 = 0.30;
            let tribut_max = Energie::depuis_unites(1.5);
            let mut voisins = std::mem::take(&mut self.tampon_voisins_rangs);

            for c in &mut self.creatures {
                c.bonus_cooperateur_social = 0.0;
            }
            for i in 0..n {
                if self.creatures[i].morte {
                    continue;
                }
                let pos_i = self.creatures[i].corps.position;
                let id_i = self.creatures[i].id;
                self.grille_corps
                    .voisins_rangs_dans(pos_i, PORTEE_COOP, &mut voisins);

                let mut meilleur: Option<(f32, Identifiant, usize)> = None;
                for &(id_autre, rang_autre) in &voisins {
                    if rang_autre == u32::MAX || id_autre == id_i {
                        continue;
                    }
                    let j = rang_autre as usize;
                    if j == i || j >= n || self.creatures[j].morte {
                        continue;
                    }
                    let d2 = (self.creatures[j].corps.position - pos_i).norme_carre();
                    if d2 > PORTEE_COOP2 {
                        continue;
                    }
                    let remplace = match meilleur {
                        None => true,
                        Some((d2_m, id_m, _)) => {
                            d2 < d2_m - 1e-6 || ((d2 - d2_m).abs() <= 1e-6 && id_autre < id_m)
                        }
                    };
                    if remplace {
                        meilleur = Some((d2, id_autre, j));
                    }
                }

                if let Some((d2, id_autre, j)) = meilleur {
                    if crate::memoire_rapide::est_cooperateur_social(id_autre) {
                        self.creatures[i].bonus_cooperateur_social = REDUCTION_METABO_COOP;
                        self.creatures[i].neuromodulateur =
                            (self.creatures[i].neuromodulateur + 0.75).min(1.0);
                    } else if d2 <= PORTEE_PARASITE2 {
                        let place = (self.energie_max_creature - self.creatures[j].energie)
                            .max(Energie::ZERO);
                        let pris = tribut_max.min(self.creatures[i].energie).min(place);
                        if pris > Energie::ZERO {
                            self.creatures[i].energie -= pris;
                            self.creatures[i].bilan.perdu_morsures += pris;
                            self.creatures[j].energie += pris;
                            self.creatures[j].bilan.gagne_proies += pris;
                        }
                        self.creatures[i].neuromodulateur =
                            (self.creatures[i].neuromodulateur - 0.85).max(-1.0);
                    }
                }
            }
            self.tampon_voisins_rangs = voisins;
        }

        for (pos_v, id_vol, id_vic, esp_v, fond_v, classe_v) in vols_temoins {
            self.propager_trahison_temoins(pos_v, id_vol, id_vic, esp_v, fond_v, classe_v, 0.65);
        }
    }

    /// Enregistre directement une interaction sociale dans la mémoire d'une
    /// créature vivante (utilisé par les tests unitaires et l'épreuve causale
    /// `genofauna-lab palier2`).
    pub fn enregistrer_interaction_sociale(
        &mut self,
        id_observateur: Identifiant,
        id_autre: Identifiant,
        delta_rep: f32,
        delta_fam: f32,
    ) -> bool {
        let cap = self.config.memoire_sociale.capacite;
        if let Ok(rang) = self
            .creatures
            .binary_search_by_key(&id_observateur, |c| c.id)
        {
            self.creatures[rang]
                .memoire_sociale
                .enregistrer_interaction(id_autre, delta_rep, delta_fam, cap);
            true
        } else {
            false
        }
    }

    /// Surcharge la signature individuelle continue d'une créature (normalisée,
    /// utilisé par les tests de généralisation hors-distribution OOD V2.2).
    pub fn definir_signature_creature(
        &mut self,
        id: Identifiant,
        sig: [f32; DIM_CLE_MEMOIRE],
    ) -> bool {
        if let Ok(rang) = self.creatures.binary_search_by_key(&id, |c| c.id) {
            self.creatures[rang].signature_individuelle = normaliser_cle(sig);
            true
        } else {
            false
        }
    }

    /// Efface la mémoire rapide (*Fast Weights*) d'une créature (ablation causale).
    pub fn effacer_memoire_rapide_creature(&mut self, id: Identifiant) -> bool {
        if let Ok(rang) = self.creatures.binary_search_by_key(&id, |c| c.id)
            && let Some(mr) = self.creatures[rang].memoire_rapide.as_deref_mut()
        {
            mr.effacer();
            true
        } else {
            false
        }
    }

    /// Injecte directement un choc de valence interne (`neuromodulateur`) sur une
    /// créature (utilisé par les protocoles contrôlés d'interaction positive/négative).
    pub fn appliquer_valence_interne(&mut self, id: Identifiant, delta: f32) -> bool {
        if let Ok(rang) = self.creatures.binary_search_by_key(&id, |c| c.id) {
            self.creatures[rang].neuromodulateur =
                (self.creatures[rang].neuromodulateur + delta).clamp(-1.0, 1.0);
            true
        } else {
            false
        }
    }

    /// Fixe directement la valence interne (`neuromodulateur ∈ [−1 ; +1]`) d'une
    /// créature (utilisé par les protocoles OOD pour remettre la valence à zéro
    /// entre la phase d'apprentissage et la phase de test).
    pub fn definir_valence_interne(&mut self, id: Identifiant, valeur: f32) -> bool {
        if let Ok(rang) = self.creatures.binary_search_by_key(&id, |c| c.id) {
            self.creatures[rang].neuromodulateur = valeur.clamp(-1.0, 1.0);
            true
        } else {
            false
        }
    }

    /// Replace une créature vivante à une position et orientation exactes
    /// (utilisé par les épreuves causales contrôlées comme `palier2`).
    pub fn teleporter_creature(
        &mut self,
        id: Identifiant,
        position: Vec2,
        orientation: f32,
    ) -> bool {
        if let Ok(rang) = self.creatures.binary_search_by_key(&id, |c| c.id) {
            self.creatures[rang].corps.position = position;
            self.creatures[rang].corps.orientation = orientation;
            self.creatures[rang].corps.vitesse = Vec2::ZERO;
            self.creatures[rang].corps.vitesse_angulaire = 0.0;
            self.grille_corps_a_jour = false;
            true
        } else {
            false
        }
    }

    /// Place une pierre outil libre à `position` (utilisé par les tests et `palier3`).
    pub fn placer_objet_outil(&mut self, position: Vec2) -> Identifiant {
        let id = self.nouvel_identifiant();
        self.objets.push(ObjetOutil {
            id,
            position,
            rayon: self.config.outils.rayon_pierre,
            porteur: None,
        });
        id
    }

    /// Place une coque dure contenant `energie` (prélevée exactement du
    /// réservoir ; renvoie `None` si le réservoir est insuffisant).
    pub fn placer_coque_dure(&mut self, position: Vec2, energie: Energie) -> Option<Identifiant> {
        if energie <= Energie::ZERO || self.reservoir < energie {
            return None;
        }
        self.reservoir -= energie;
        let id = self.nouvel_identifiant();
        self.coques.push(CoqueDure {
            id,
            position,
            rayon: self.config.outils.rayon_coque,
            energie,
        });
        Some(id)
    }

    /// 9 quinquies. Objets manipulables & coques dures (étape 17c — Palier 3).
    ///
    /// - Maintient le parc cible de pierres inertes (`nombre_pierres`) et de
    ///   coques dures (`nombre_coques`, prélevées exactement du réservoir) ;
    /// - Permet à toute créature de saisir/transporter/lâcher une pierre via
    ///   `action_outil` et de briser une coque dure au contact de la pierre
    ///   portée, libérant exactement `coque.energie` en 3 granules comestibles.
    fn appliquer_outils(&mut self, dt: f32) {
        let cfg = self.config.outils.clone();
        let delai_pas = (cfg.delai_action / self.config.pas_de_temps)
            .round()
            .max(1.0) as u16;
        let hebb_actif = self.config.cognition.neuromodulation_synaptique_active()
            || self.config.memoire_rapide.actif;
        let vol_actif = self.config.vol.actif;

        // 1. Apparition des pierres inertes (0 énergie) jusqu'à `nombre_pierres`.
        while self.objets.len() < cfg.nombre_pierres {
            let pos = self.position_de_corps_au_hasard(cfg.rayon_pierre);
            let id = self.nouvel_identifiant();
            self.objets.push(ObjetOutil {
                id,
                position: pos,
                rayon: cfg.rayon_pierre,
                porteur: None,
            });
        }

        // 2. Apparition des coques dures (énergie exacte prélevée au réservoir).
        if cfg.nombre_coques > 0 && self.coques.len() < cfg.nombre_coques {
            let energie_coque = Energie::depuis_unites(cfg.energie_coque);
            // Au tout premier pas (pas 0), peuple initialement si `debit_coques > 0`.
            if self.nombre_de_pas == 0 && cfg.debit_coques > 0.0 {
                while self.coques.len() < cfg.nombre_coques && self.reservoir >= energie_coque {
                    let pos = self.position_de_corps_au_hasard(cfg.rayon_coque);
                    if self.placer_coque_dure(pos, energie_coque).is_none() {
                        break;
                    }
                }
            } else if cfg.debit_coques > 0.0 {
                self.accumulateur_coques =
                    (self.accumulateur_coques + cfg.debit_coques * dt).min(1.0);
                while self.accumulateur_coques >= 1.0
                    && self.coques.len() < cfg.nombre_coques
                    && self.reservoir >= energie_coque
                {
                    let pos = self.position_de_corps_au_hasard(cfg.rayon_coque);
                    if self.placer_coque_dure(pos, energie_coque).is_some() {
                        self.accumulateur_coques -= 1.0;
                    } else {
                        break;
                    }
                }
            }
        }

        // 3. Saisie, transport, lâcher et cassage de coques au contact.
        let mut eclats: Vec<(Vec2, Energie)> = Vec::new();
        let mut coques_a_retirer: Vec<usize> = Vec::new();

        for i in 0..self.creatures.len() {
            if self.creatures[i].morte {
                continue;
            }
            if self.creatures[i].cooldown_outil > 0 {
                self.creatures[i].cooldown_outil -= 1;
            }
            if vol_actif && self.creatures[i].hauteur_vol > crate::vol::HAUTEUR_CONTACT_VOL {
                continue;
            }
            let act = self.creatures[i].action_outil;
            let pos_c = self.creatures[i].corps.position;
            let r_c = self.creatures[i].corps.rayon;
            let ori = self.creatures[i].corps.orientation;
            let dir = Vec2::new(ori.cos(), ori.sin());
            let id_c = self.creatures[i].id;

            if let Some(id_obj) = self.creatures[i].objet_porte {
                // Met à jour la position de la pierre portée devant la bouche.
                let pos_pierre = Vec2::new(
                    (pos_c.x + dir.x * (r_c + cfg.rayon_pierre))
                        .clamp(cfg.rayon_pierre, self.config.largeur - cfg.rayon_pierre),
                    (pos_c.y + dir.y * (r_c + cfg.rayon_pierre))
                        .clamp(cfg.rayon_pierre, self.config.hauteur - cfg.rayon_pierre),
                );
                if let Some(obj) = self.objets.iter_mut().find(|o| o.id == id_obj) {
                    obj.position = pos_pierre;
                } else {
                    self.creatures[i].objet_porte = None;
                    continue;
                }

                // Teste le cassage d'une coque dure au contact de la pierre portée.
                let vitesse = self.creatures[i].corps.vitesse.norme();
                if act >= cfg.seuil_frapper || vitesse > 0.5 {
                    let r_contact = cfg.rayon_pierre + cfg.rayon_coque + 0.8;
                    let r_contact2 = r_contact * r_contact;
                    let mut idx_cassee: Option<usize> = None;
                    for (idx_coq, coq) in self.coques.iter().enumerate() {
                        if coques_a_retirer.contains(&idx_coq) {
                            continue;
                        }
                        if (coq.position - pos_pierre).norme_carre() <= r_contact2 {
                            idx_cassee = Some(idx_coq);
                            break;
                        }
                    }
                    if let Some(idx_coq) = idx_cassee {
                        let coq = self.coques[idx_coq];
                        coques_a_retirer.push(idx_coq);
                        eclats.push((coq.position, coq.energie));
                        self.coques_cassees += 1;
                        self.creatures[i].cooldown_outil = delai_pas;
                        if hebb_actif {
                            self.creatures[i].neuromodulateur =
                                (self.creatures[i].neuromodulateur + 0.55).min(1.0);
                        }
                    }
                }

                // Lâcher volontaire si `action_outil < SEUIL_LACHER_OUTIL`.
                if act < SEUIL_LACHER_OUTIL && self.creatures[i].cooldown_outil == 0 {
                    if let Some(obj) = self.objets.iter_mut().find(|o| o.id == id_obj) {
                        obj.porteur = None;
                    }
                    self.creatures[i].objet_porte = None;
                    self.creatures[i].cooldown_outil = delai_pas;
                }
            } else if act >= cfg.seuil_saisir && self.creatures[i].cooldown_outil == 0 {
                // Saisie d'une pierre libre à portée de bouche.
                let r_saisie = r_c + cfg.rayon_pierre + 1.5;
                let r_saisie2 = r_saisie * r_saisie;
                let mut meilleure: Option<(usize, f32)> = None;
                for (idx_o, obj) in self.objets.iter().enumerate() {
                    if obj.porteur.is_some() {
                        continue;
                    }
                    let d2 = (obj.position - pos_c).norme_carre();
                    if d2 <= r_saisie2 && meilleure.is_none_or(|(_, best)| d2 < best) {
                        meilleure = Some((idx_o, d2));
                    }
                }
                if let Some((idx_o, _)) = meilleure {
                    self.objets[idx_o].porteur = Some(id_c);
                    let id_obj = self.objets[idx_o].id;
                    self.creatures[i].objet_porte = Some(id_obj);
                    self.creatures[i].cooldown_outil = delai_pas;
                }
            }
        }

        // Retrait des coques cassées (en ordre inverse d'indice pour préserver l'ordre).
        if !coques_a_retirer.is_empty() {
            coques_a_retirer.sort_unstable();
            for idx in coques_a_retirer.into_iter().rev() {
                self.coques.remove(idx);
            }
        }

        // Libération exacte de l'énergie de chaque coque cassée en 3 granules comestibles.
        let marge = self.config.rayon_granule;
        for (pos_coq, energie_coq) in eclats {
            let total_m = energie_coq.milliemes();
            let part = total_m / 3;
            let reste = total_m - part * 3;
            let offsets = [
                Vec2::new(0.0, 0.0),
                Vec2::new(1.1, 0.6),
                Vec2::new(-1.1, -0.6),
            ];
            for (k, off) in offsets.into_iter().enumerate() {
                let m = if k == 0 { part + reste } else { part };
                if m <= 0 {
                    continue;
                }
                let p = Vec2::new(
                    (pos_coq.x + off.x).clamp(marge, self.config.largeur - marge),
                    (pos_coq.y + off.y).clamp(marge, self.config.hauteur - marge),
                );
                self.creer_granule_complete(p, OrigineGranule::Repousse, 0, Energie(m));
            }
        }
    }

    /// 9 sexies. Physique combinatoire unifiée (`ObjetPhysique`, V2.3 — étape 18c) :
    /// préhension, impulsion vectorielle (poussée/percussion solo & coopérative),
    /// liaison/ancrage avec abri thermique et fracture en conservation exacte `Energie(i64)`.
    fn appliquer_objets_physiques(&mut self, dt: f32) {
        let cfg = self.config.objets_physiques.clone();
        let delai_pas = (cfg.delai_action / self.config.pas_de_temps)
            .round()
            .max(1.0) as u16;
        let valence_active = self.config.cognition.neuromodulation_synaptique_active()
            || self.config.memoire_rapide.actif;
        let vol_actif = self.config.vol.actif;

        // 1. Maintien / apparition des objets légers, moyens et lourds coopératifs.
        let mut nb_legers = 0usize;
        let mut nb_moyens = 0usize;
        let mut nb_lourds = 0usize;
        for obj in &self.objets_physiques {
            if obj.masse > cfg.masse_solo_max {
                nb_lourds += 1;
            } else if obj.energie_interne > Energie::ZERO {
                nb_moyens += 1;
            } else {
                nb_legers += 1;
            }
        }
        while nb_legers < cfg.nombre_legers {
            let pos = self.position_de_corps_au_hasard(0.75);
            let id = self.nouvel_identifiant();
            self.objets_physiques.push(ObjetPhysique::leger(id, pos));
            nb_legers += 1;
        }
        let e_moy = Energie::depuis_unites(cfg.energie_objet_moyen);
        if cfg.nombre_moyens > 0 && nb_moyens < cfg.nombre_moyens && cfg.debit_moyens > 0.0 {
            if self.nombre_de_pas == 0 {
                while nb_moyens < cfg.nombre_moyens && self.reservoir >= e_moy {
                    let pos = self.position_de_corps_au_hasard(1.15);
                    if self
                        .placer_objet_physique(ObjetPhysique::moyen_energetique(0, pos, e_moy))
                        .is_some()
                    {
                        nb_moyens += 1;
                    } else {
                        break;
                    }
                }
            } else {
                self.accumulateur_obj_moyens =
                    (self.accumulateur_obj_moyens + cfg.debit_moyens * dt).min(1.0);
                while self.accumulateur_obj_moyens >= 1.0
                    && nb_moyens < cfg.nombre_moyens
                    && self.reservoir >= e_moy
                {
                    let pos = self.position_de_corps_au_hasard(1.15);
                    if self
                        .placer_objet_physique(ObjetPhysique::moyen_energetique(0, pos, e_moy))
                        .is_some()
                    {
                        self.accumulateur_obj_moyens -= 1.0;
                        nb_moyens += 1;
                    } else {
                        break;
                    }
                }
            }
        }
        let e_lourd = Energie::depuis_unites(cfg.energie_objet_lourd);
        if cfg.nombre_lourds > 0 && nb_lourds < cfg.nombre_lourds && cfg.debit_lourds > 0.0 {
            if self.nombre_de_pas == 0 {
                while nb_lourds < cfg.nombre_lourds && self.reservoir >= e_lourd {
                    let pos = self.position_de_corps_au_hasard(1.75);
                    if self
                        .placer_objet_physique(ObjetPhysique::lourd_cooperatif(0, pos, e_lourd))
                        .is_some()
                    {
                        nb_lourds += 1;
                    } else {
                        break;
                    }
                }
            } else {
                self.accumulateur_obj_lourds =
                    (self.accumulateur_obj_lourds + cfg.debit_lourds * dt).min(1.0);
                while self.accumulateur_obj_lourds >= 1.0
                    && nb_lourds < cfg.nombre_lourds
                    && self.reservoir >= e_lourd
                {
                    let pos = self.position_de_corps_au_hasard(1.75);
                    if self
                        .placer_objet_physique(ObjetPhysique::lourd_cooperatif(0, pos, e_lourd))
                        .is_some()
                    {
                        self.accumulateur_obj_lourds -= 1.0;
                        nb_lourds += 1;
                    } else {
                        break;
                    }
                }
            }
        }

        // 2. Remise à zéro des cumuls transitoires & érosion exacte des liaisons vers le réservoir.
        let erosion_pas = Energie::depuis_unites(cfg.erosion_liaison_par_s * dt);
        for obj in &mut self.objets_physiques {
            obj.impulsion_pas = Vec2::ZERO;
            obj.impact_pas = 0.0;
            obj.nb_acteurs_pas = 0;
            if obj.energie_liaison > Energie::ZERO && erosion_pas > Energie::ZERO {
                let erod = erosion_pas.min(obj.energie_liaison);
                obj.energie_liaison -= erod;
                self.reservoir += erod;
                if obj.energie_liaison <= Energie::ZERO {
                    obj.ancre = false;
                    obj.lie_a = None;
                }
            }
        }

        // 3. Actions génériques des créatures : Prehension, Impulsion, Liaison.
        let cout_liaison_e = Energie::depuis_unites(cfg.cout_liaison);
        for i in 0..self.creatures.len() {
            if self.creatures[i].morte {
                continue;
            }
            if self.creatures[i].cooldown_objet_phys > 0 {
                self.creatures[i].cooldown_objet_phys -= 1;
            }
            if vol_actif && self.creatures[i].hauteur_vol > crate::vol::HAUTEUR_CONTACT_VOL {
                continue;
            }
            let pos_c = self.creatures[i].corps.position;
            let r_c = self.creatures[i].corps.rayon;
            let ori = self.creatures[i].corps.orientation;
            let dir = Vec2::new(ori.cos(), ori.sin());
            let id_c = self.creatures[i].id;
            let act_preh = self.creatures[i].action_prehension;
            let act_imp = self.creatures[i].action_impulsion;
            let act_lia = self.creatures[i].action_liaison;
            let force_c = self.creatures[i].genome.paire_deplaceurs.force;

            // 3a. Préhension / transport / relâchement.
            let mut masse_portee = 0.0f32;
            let mut pos_outil = pos_c;
            if let Some(id_obj) = self.creatures[i].objet_physique_porte {
                if let Some(obj) = self.objets_physiques.iter_mut().find(|o| o.id == id_obj) {
                    let r_o = obj.rayon;
                    let p_o = Vec2::new(
                        (pos_c.x + dir.x * (r_c + r_o)).clamp(r_o, self.config.largeur - r_o),
                        (pos_c.y + dir.y * (r_c + r_o)).clamp(r_o, self.config.hauteur - r_o),
                    );
                    obj.position = p_o;
                    obj.vitesse = Vec2::ZERO;
                    masse_portee = obj.masse;
                    pos_outil = p_o;
                    if act_preh < SEUIL_RELACHEMENT_DEFAUT
                        && self.creatures[i].cooldown_objet_phys == 0
                    {
                        obj.porteur = None;
                        self.creatures[i].objet_physique_porte = None;
                        self.creatures[i].cooldown_objet_phys = delai_pas;
                        masse_portee = 0.0;
                    }
                } else {
                    self.creatures[i].objet_physique_porte = None;
                }
            } else if act_preh >= cfg.seuil_prehension && self.creatures[i].cooldown_objet_phys == 0
            {
                let mut meilleur: Option<(usize, f32)> = None;
                for (idx_o, obj) in self.objets_physiques.iter().enumerate() {
                    if obj.porteur.is_some() || obj.ancre || obj.masse > cfg.masse_portage_max {
                        continue;
                    }
                    let r_saisie = r_c + obj.rayon + 1.5;
                    let d2 = (obj.position - pos_c).norme_carre();
                    if d2 <= r_saisie * r_saisie && meilleur.is_none_or(|(_, best)| d2 < best) {
                        meilleur = Some((idx_o, d2));
                    }
                }
                if let Some((idx_o, _)) = meilleur {
                    self.objets_physiques[idx_o].porteur = Some(id_c);
                    self.objets_physiques[idx_o].vitesse = Vec2::ZERO;
                    let id_obj = self.objets_physiques[idx_o].id;
                    masse_portee = self.objets_physiques[idx_o].masse;
                    pos_outil = self.objets_physiques[idx_o].position;
                    self.creatures[i].objet_physique_porte = Some(id_obj);
                    self.creatures[i].cooldown_objet_phys = delai_pas;
                }
            }

            // 3b. Impulsion vectorielle (poussée & percussion cinétique solo ou coopérative).
            // Cône frontal obligatoire (`±60°`, `cos ≥ 0,5`) : une créature qui tourne le dos
            // (ou présente le flanc hors cône) à un objet ne peut pas le percuter ni le pousser.
            const COS_CONE_IMPULSION: f32 = 0.5;
            if act_imp >= cfg.seuil_impulsion {
                let mut cible: Option<(usize, f32)> = None;
                let id_porte = self.creatures[i].objet_physique_porte;
                for (idx_o, obj) in self.objets_physiques.iter().enumerate() {
                    if obj.porteur.is_some() || Some(obj.id) == id_porte {
                        continue;
                    }
                    let vers = obj.position - pos_c;
                    let d2_c = vers.norme_carre();
                    let dist_c = d2_c.sqrt();
                    if dist_c > 1e-6 && vers.produit_scalaire(dir) < COS_CONE_IMPULSION * dist_c {
                        continue;
                    }
                    let r_contact = r_c + obj.rayon + 2.0;
                    let d2_o = (obj.position - pos_outil).norme_carre();
                    let d2 = d2_c.min(d2_o);
                    if d2 <= r_contact * r_contact && cible.is_none_or(|(_, best)| d2 < best) {
                        cible = Some((idx_o, d2));
                    }
                }
                if let Some((idx_o, _)) = cible {
                    let cout_imp = Energie::depuis_unites(cfg.cout_impulsion * act_imp * dt);
                    let preleve = cout_imp.min(self.creatures[i].energie);
                    self.creatures[i].energie -= preleve;
                    self.reservoir += preleve;
                    if preleve > Energie::ZERO {
                        let f_poussee = act_imp * (0.95 + 0.15 * force_c);
                        // Sans outil : 0,65 (< dureté 0,85 moyenne, < 1,85 lourde).
                        // Avec outil léger (masse 1,0) : 1,35 (> 0,85 moyenne, < 1,85 lourde).
                        // 2 acteurs (ex. 1 outil + 1 pousseur = 2,00 > 1,85) → fracture coopérative !
                        let impact = if masse_portee > 0.0 {
                            act_imp * (0.65 + 0.70 * masse_portee.min(2.0))
                        } else {
                            act_imp * 0.65
                        };
                        let obj = &mut self.objets_physiques[idx_o];
                        obj.impulsion_pas += dir * f_poussee;
                        obj.impact_pas += impact;
                        obj.nb_acteurs_pas = obj.nb_acteurs_pas.saturating_add(1);
                    }
                }
            }

            // 3c. Liaison / ancrage physique (abris thermiques & barricades sans règle dédiée).
            if act_lia >= cfg.seuil_liaison
                && self.creatures[i].cooldown_objet_phys == 0
                && cout_liaison_e > Energie::ZERO
                && self.creatures[i].energie > cout_liaison_e
            {
                let id_porte = self.creatures[i].objet_physique_porte;
                let mut cible_lia: Option<(usize, f32)> = None;
                for (idx_o, obj) in self.objets_physiques.iter().enumerate() {
                    if obj.porteur.is_some() || Some(obj.id) == id_porte {
                        continue;
                    }
                    if obj.ancre && obj.energie_liaison >= cout_liaison_e {
                        continue;
                    }
                    let r_contact = r_c + obj.rayon + 2.0;
                    let d2 = (obj.position - pos_c).norme_carre();
                    if d2 <= r_contact * r_contact && cible_lia.is_none_or(|(_, best)| d2 < best) {
                        cible_lia = Some((idx_o, d2));
                    }
                }
                if let Some((idx_o, _)) = cible_lia {
                    let pos_o = self.objets_physiques[idx_o].position;
                    let id_o = self.objets_physiques[idx_o].id;
                    let r_lia2 = cfg.portee_liaison * cfg.portee_liaison;
                    let voisin_id = self
                        .objets_physiques
                        .iter()
                        .filter(|o| {
                            o.id != id_o
                                && o.porteur.is_none()
                                && (o.position - pos_o).norme_carre() <= r_lia2
                        })
                        .min_by(|a, b| {
                            (a.position - pos_o)
                                .norme_carre()
                                .total_cmp(&(b.position - pos_o).norme_carre())
                                .then_with(|| a.id.cmp(&b.id))
                        })
                        .map(|o| o.id);

                    self.creatures[i].energie -= cout_liaison_e;
                    let obj = &mut self.objets_physiques[idx_o];
                    obj.energie_liaison += cout_liaison_e;
                    obj.ancre = true;
                    obj.vitesse = Vec2::ZERO;
                    if voisin_id.is_some() {
                        obj.lie_a = voisin_id;
                    }
                    self.objets_lies += 1;
                    self.creatures[i].cooldown_objet_phys = delai_pas;
                }
            }
        }

        // 4. Intégration de la physique des objets (friction statique, glissement, fracture).
        let amort = (-cfg.amortissement_vitesse * dt).exp();
        let l_monde = self.config.largeur;
        let h_monde = self.config.hauteur;
        let mut fractures: Vec<(usize, Vec2, Energie, Energie, bool)> = Vec::new();

        for (idx_o, obj) in self.objets_physiques.iter_mut().enumerate() {
            if obj.porteur.is_some() {
                continue;
            }
            if !obj.ancre {
                let f_norm = obj.impulsion_pas.norme();
                let f_fric = cfg.friction_statique * obj.masse;
                if f_norm > f_fric && f_norm > 1e-6 {
                    let f_net = obj.impulsion_pas * ((f_norm - f_fric) / f_norm);
                    obj.vitesse += f_net * (dt * 12.0 / obj.masse.max(0.25));
                }
                if obj.vitesse.norme_carre() > 1e-8 {
                    obj.position += obj.vitesse * dt;
                    let r = obj.rayon;
                    if obj.position.x < r {
                        obj.position.x = r;
                        obj.vitesse.x = obj.vitesse.x.abs() * 0.3;
                    } else if obj.position.x > l_monde - r {
                        obj.position.x = l_monde - r;
                        obj.vitesse.x = -obj.vitesse.x.abs() * 0.3;
                    }
                    if obj.position.y < r {
                        obj.position.y = r;
                        obj.vitesse.y = obj.vitesse.y.abs() * 0.3;
                    } else if obj.position.y > h_monde - r {
                        obj.position.y = h_monde - r;
                        obj.vitesse.y = -obj.vitesse.y.abs() * 0.3;
                    }
                    obj.vitesse = obj.vitesse * amort;
                    if obj.vitesse.norme_carre() < 1e-6 {
                        obj.vitesse = Vec2::ZERO;
                    }
                }
            }
            if obj.impact_pas > obj.durete {
                let degats = (obj.impact_pas - obj.durete) * dt * 2.2;
                obj.integrite = (obj.integrite - degats).max(0.0);
                if obj.integrite <= 0.0 && (obj.energie_interne > Energie::ZERO || obj.durete < 4.5)
                {
                    let est_coop = obj.nb_acteurs_pas >= 2 || obj.masse > cfg.masse_solo_max;
                    fractures.push((
                        idx_o,
                        obj.position,
                        obj.energie_interne,
                        obj.energie_liaison,
                        est_coop,
                    ));
                }
            }
        }

        // Retrait des objets fracturés (ordre décroissant) + libération exacte d'énergie.
        if !fractures.is_empty() {
            let marge = self.config.rayon_granule;
            for (idx_o, pos_f, e_int, e_lia, est_coop) in fractures.into_iter().rev() {
                self.objets_physiques.remove(idx_o);
                self.reservoir += e_lia;
                self.objets_fractures += 1;
                if est_coop {
                    self.objets_fractures_coop += 1;
                }
                if e_int > Energie::ZERO {
                    let total_m = e_int.milliemes();
                    let part = total_m / 4;
                    let reste = total_m - part * 4;
                    let offsets = [
                        Vec2::new(0.8, 0.5),
                        Vec2::new(-0.8, 0.5),
                        Vec2::new(0.8, -0.5),
                        Vec2::new(-0.8, -0.5),
                    ];
                    for (k, off) in offsets.into_iter().enumerate() {
                        let m = if k == 0 { part + reste } else { part };
                        if m <= 0 {
                            continue;
                        }
                        let p = Vec2::new(
                            (pos_f.x + off.x).clamp(marge, l_monde - marge),
                            (pos_f.y + off.y).clamp(marge, h_monde - marge),
                        );
                        self.creer_granule_complete(p, OrigineGranule::Repousse, 0, Energie(m));
                    }
                }
                if valence_active {
                    let r_rew2 = 6.0 * 6.0;
                    for c in &mut self.creatures {
                        if !c.morte && (c.corps.position - pos_f).norme_carre() <= r_rew2 {
                            c.neuromodulateur = (c.neuromodulateur + 0.55).min(1.0);
                        }
                    }
                }
            }
        }
    }

    fn morsures(&mut self, dt: f32) {
        // Les corps ont pu bouger pendant les collisions : grille à jour.
        if !self.grille_corps_a_jour {
            self.reconstruire_grille_corps();
        }
        let p = &self.config.predation;
        let portee = p.portee_machoire;
        let force = p.force_morsure;
        let energie_max = self.energie_max_creature;
        let mut voisins = std::mem::take(&mut self.tampon_voisins_rangs);
        for i in 0..self.creatures.len() {
            let mordeur = &self.creatures[i];
            let Some(machoire) = mordeur.genome.machoire else {
                continue;
            };
            if mordeur.morte {
                continue;
            }
            let point = mordeur.vers_monde(Vec2::new(mordeur.corps.rayon, 0.0));
            let (id_mordeur, rayon_mordeur, lignee_mordeur, classe_mordeur, hauteur_mordeur) = (
                mordeur.id,
                mordeur.corps.rayon,
                mordeur.fondateur,
                mordeur.genome.classe(),
                mordeur.hauteur_vol,
            );
            let fraction = self
                .config
                .predation
                .rendement_viande(mordeur.genome.regime);
            let (facteur_elan, autorise_embuscade) = if self.config.predation.morsure_active {
                let poussee_avant = mordeur.commandes.iter().copied().fold(0.0f32, f32::max);
                if poussee_avant <= 0.0 {
                    (0.15, false)
                } else {
                    (0.15 + 0.85 * poussee_avant.clamp(0.0, 1.0), true)
                }
            } else {
                (1.0, true)
            };
            let force_morsure_base = force * machoire.taille * dt * facteur_elan;
            let prise = Energie::depuis_unites(force_morsure_base);
            // Corps dont le disque touche le disque de portée : candidats (rang direct).
            self.grille_corps
                .voisins_rangs_dans(point, portee, &mut voisins);
            for &(id, rang) in &voisins {
                if rang == u32::MAX {
                    continue; // une bille
                }
                let j = rang as usize;
                let victime = &self.creatures[j];
                if j == i
                    || victime.morte
                    || (self.config.vol.actif
                        && (hauteur_mordeur - victime.hauteur_vol).abs()
                            > crate::vol::HAUTEUR_CONTACT_VOL)
                    || !self.config.predation.peut_mordre(
                        rayon_mordeur,
                        lignee_mordeur,
                        classe_mordeur,
                        victime.corps.rayon,
                        victime.fondateur,
                        victime.genome.classe(),
                    )
                    || (victime.corps.position - point).norme() > victime.corps.rayon + portee
                {
                    continue;
                }
                // La morsure (réduite par la carapace, percée en meute, étape 8b.3b ;
                // amplifiée en embuscade si prédateur camouflé à l'affût, étape 10b).
                let facteur_embuscade = if autorise_embuscade
                    && self.config.cognition.actif
                    && self.creatures[i].genome.camouflage > 0.0
                {
                    self.config.cognition.facteur_embuscade(
                        self.creatures[i].genome.camouflage,
                        self.creatures[i].corps.vitesse.norme(),
                    )
                } else {
                    1.0
                };
                let mut allies_meute = 0u32;
                if self.config.social.actif && self.config.social.rayon_meute > 0.0 {
                    let r_meute = self.config.social.rayon_meute;
                    let pos_v = victime.corps.position;
                    let r_carre = r_meute * r_meute;
                    let min_b = Vec2::new(pos_v.x - r_meute, pos_v.y - r_meute);
                    let max_b = Vec2::new(pos_v.x + r_meute, pos_v.y + r_meute);
                    self.grille_corps.parcourir_boite(min_b, max_b, |entree| {
                        let r_idx = entree.rang;
                        if r_idx == u32::MAX {
                            return;
                        }
                        let k = r_idx as usize;
                        if k == i || k == j {
                            return;
                        }
                        let autre = &self.creatures[k];
                        if autre.morte
                            || autre.genome.machoire.is_none()
                            || autre.genome.classe() != classe_mordeur
                        {
                            return;
                        }
                        let d = autre.corps.position - pos_v;
                        if d.x * d.x + d.y * d.y <= r_carre {
                            allies_meute += 1;
                        }
                    });
                }
                let prise_base = if self.config.social.actif && victime.genome.carapace > 0.0 {
                    let facteur = self
                        .config
                        .social
                        .facteur_degats(victime.genome.carapace, allies_meute);
                    force_morsure_base * facteur * facteur_embuscade
                } else if facteur_embuscade > 1.0 {
                    force_morsure_base * facteur_embuscade
                } else {
                    prise.en_unites() as f32
                };
                let prise_effective = if self.config.niche.actif {
                    let mut mult_nid = 1.0f32;
                    // Protection de l'abri (surtout pour les juvéniles dans un nid allié).
                    if victime.abri_nid > 0.0 {
                        let prot = if victime.en_croissance {
                            self.config.niche.protection_juvenile_nid
                        } else {
                            self.config.niche.protection_adulte_nid
                        };
                        mult_nid *= (1.0 - prot * victime.abri_nid).clamp(0.1, 1.0);
                    }
                    // Bonus de défense territoriale si le mordeur défend son propre nid.
                    if self.creatures[i].abri_nid > 0.0 {
                        mult_nid *=
                            1.0 + self.config.niche.bonus_defense_nid * self.creatures[i].abri_nid;
                    }
                    if (mult_nid - 1.0).abs() > 1e-6 {
                        Energie::depuis_unites(prise_base * mult_nid)
                    } else if self.config.social.actif && victime.genome.carapace > 0.0
                        || facteur_embuscade > 1.0
                    {
                        Energie::depuis_unites(prise_base)
                    } else {
                        prise
                    }
                } else if self.config.social.actif && victime.genome.carapace > 0.0
                    || facteur_embuscade > 1.0
                {
                    Energie::depuis_unites(prise_base)
                } else {
                    prise
                };
                if facteur_embuscade > 1.0 {
                    self.cumuls.morsures_embuscade += 1;
                }
                if allies_meute > 0 {
                    self.cumuls.morsures_meute += 1;
                }
                let preleve = prise_effective.min(self.creatures[j].energie);
                self.creatures[j].energie -= preleve;
                self.creatures[j].bilan.perdu_morsures += preleve;
                if self.config.vie_interieure.actif {
                    self.creatures[j].peur = 1.0;
                }
                if self.config.cognition.neuromodulation_synaptique_active()
                    || self.config.memoire_rapide.actif
                {
                    self.creatures[i].neuromodulateur =
                        (self.creatures[i].neuromodulateur + 0.75).min(1.0);
                    self.creatures[j].neuromodulateur =
                        (self.creatures[j].neuromodulateur - 0.85).max(-1.0);
                }
                if self.config.memoire_sociale.actif {
                    let capacite = self.config.memoire_sociale.capacite;
                    let force_mem = self.creatures[j].genome.memoire_sociale;
                    if force_mem > 0.01 {
                        let pen = self.config.memoire_sociale.penalite_trahison * force_mem;
                        self.creatures[j].memoire_sociale.enregistrer_interaction(
                            id_mordeur,
                            -pen,
                            0.60 * force_mem,
                            capacite,
                        );
                    }
                    if self.config.memoire_sociale.kleptoparasitisme_actif {
                        let pos_v = self.creatures[j].corps.position;
                        let esp_v = self.creatures[j].espece_id;
                        let fond_v = self.creatures[j].fondateur;
                        let classe_v = self.creatures[j].genome.classe();
                        self.propager_trahison_temoins(
                            pos_v, id_mordeur, id, esp_v, fond_v, classe_v, 0.65,
                        );
                    }
                }
                if self.config.ecologie.actif {
                    let v_mordeur = self.creatures[i].genome.venin;
                    let v_victime = self.creatures[j].genome.venin;
                    let dose = self.config.ecologie.dose_venin_morsure;
                    if v_mordeur > 0.05 && dose > 0.0 {
                        self.creatures[j].empoisonnement =
                            (self.creatures[j].empoisonnement + dose * v_mordeur).min(1.0);
                    }
                    if v_victime > 0.10 && dose > 0.0 {
                        let contre = dose * self.config.ecologie.facteur_defense_venin * v_victime;
                        self.creatures[i].empoisonnement =
                            (self.creatures[i].empoisonnement + contre).min(1.0);
                    }
                }
                self.noter(|| Evenement::Morsure {
                    mordeur: id_mordeur,
                    victime: id,
                    energie: preleve,
                });
                let absorbee = self.absorber(i, preleve.part(fraction), energie_max);
                self.reservoir += preleve - absorbee;
                self.cumuls.morsures += 1;
                if self.creatures[j].energie > Energie::ZERO {
                    continue;
                }
                // Tuée : son corps est mangé avec le même rendement.
                let victime = &mut self.creatures[j];
                victime.morte = true;
                victime.tuee_par = Some(id_mordeur);
                let corps = victime.energie_corps;
                let assimilable = corps.part(fraction);
                let absorbee = self.absorber(i, assimilable, energie_max);
                self.reservoir += corps - assimilable;
                // Ce qui ne rentre pas reste dans le corps : carcasse.
                self.creatures[j].energie_corps = assimilable - absorbee;
                self.creatures[i].proies_tuees += 1;
                self.morts_en_attente = true;
            }
        }
        self.tampon_voisins_rangs = voisins;
    }

    /// Donne au mordeur `i` ce qu'il peut absorber de `energie` (sa réserve
    /// ne dépasse pas `energie_max`), et renvoie ce qu'il a pris.
    fn absorber(&mut self, i: usize, energie: Energie, energie_max: Energie) -> Energie {
        let mordeur = &mut self.creatures[i];
        let place = (energie_max - mordeur.energie).max(Energie::ZERO);
        let absorbee = energie.min(place);
        mordeur.energie += absorbee;
        mordeur.energie_mangee += absorbee;
        mordeur.bilan.noter_proie(absorbee, self.nombre_de_pas);
        self.cumuls.energie_predation += absorbee;
        absorbee
    }

    /// 10. Dépenses :
    ///     `(cout_corps + cout_deplaceur × Σ force × commande + cout_yeux + cout_cerveau) × dt`,
    ///     prélevées au plus sur la réserve et versées au réservoir.
    ///     `cout_corps`, `cout_yeux` et `cout_cerveau` sont propres à chaque
    ///     créature (calculés depuis son génome) ; pour le corps fixe, ils
    ///     valent `cout_base`, `2 × cout_oeil` et 0 (le prix du cerveau ne
    ///     compte que si l'évolution est active ; ajouter 0 ne change pas le
    ///     résultat). Une créature dont la réserve tombe à zéro meurt.
    fn depenses(&mut self, dt: f32) {
        let cout_deplaceur = self.config.creatures.cout_deplaceur;
        let vieillissement_actif = self.config.vieillissement.actif();
        let cout_proportionnel = self.config.croissance.cout_proportionnel;
        let cout_froid_nord = self.config.cout_froid_nord;
        let inv_hauteur = 1.0 / self.config.hauteur;
        let jour_actif = self.config.climat.duree_jour > 0.0;
        let (froid_nuit_effectif, cout_vision_nocturne) = if jour_actif {
            let lum = self.config.climat.lumiere(self.temps_simule());
            (
                self.config.climat.froid_nuit * (1.0 - lum),
                self.config.climat.cout_vision_nocturne,
            )
        } else {
            (0.0, 0.0)
        };
        for creature in &mut self.creatures {
            if creature.morte {
                // Tuée pendant les morsures (prédation) : rien à dépenser,
                // mais ce pas compte dans son âge, comme pour une mort de
                // faim (l'âge à la mort vaut toujours celui de la naissance
                // plus les pas écoulés jusqu'à la mort comprise).
                creature.age += 1;
                continue;
            }
            let poussee: f32 = creature
                .plan
                .organes_de_type(TypeOrgane::Deplaceur)
                .zip(&creature.commandes)
                .map(|(organe, &commande)| organe.force * commande)
                .sum();
            let mut facteur_depense = 1.0f32;
            let mut facteur_modifie = false;
            if cout_proportionnel && creature.en_croissance {
                facteur_depense *= creature.corps.rayon / creature.genome.rayon;
                facteur_modifie = true;
            }
            if vieillissement_actif {
                facteur_depense *= self
                    .config
                    .vieillissement
                    .facteur_metabolisme(creature.age as f32 * dt, creature.genome.rayon);
                facteur_modifie = true;
            }
            if self.config.memoire_sociale.actif {
                let red_allie = self.config.memoire_sociale.reduction_cout_allie_fiable;
                let surcout_trich = self.config.memoire_sociale.surcout_stress_tricheur;
                if red_allie > 0.0
                    && creature.reputation_proche > 0.25
                    && creature.familiarite_proche > 0.20
                {
                    facteur_depense *= (1.0
                        - red_allie * creature.reputation_proche.clamp(0.0, 1.0))
                    .clamp(0.5, 1.0);
                    facteur_modifie = true;
                } else if surcout_trich > 0.0 && creature.reputation_proche < -0.25 {
                    facteur_depense *=
                        1.0 + surcout_trich * (-creature.reputation_proche).clamp(0.0, 1.0);
                    facteur_modifie = true;
                }
            }
            if self.config.memoire_rapide.actif
                && self.config.memoire_rapide.ecologie_sociale_repetee
                && creature.bonus_cooperateur_social > 0.0
            {
                facteur_depense *= (1.0 - creature.bonus_cooperateur_social).clamp(0.5, 1.0);
                facteur_modifie = true;
            }
            let mut facteur_abri_froid = if self.config.niche.actif && creature.abri_nid > 0.0 {
                (1.0 - self.config.niche.reduction_froid_nid * creature.abri_nid).clamp(0.05, 1.0)
            } else {
                1.0
            };
            if self.config.objets_physiques.actif && creature.abri_objet_phys > 0.0 {
                let f_obj = (1.0
                    - self.config.objets_physiques.reduction_froid_liaison
                        * creature.abri_objet_phys)
                    .clamp(0.05, 1.0);
                facteur_abri_froid = facteur_abri_froid.min(f_obj);
            }
            let mut cout_corps = if cout_froid_nord > 0.0 {
                let nord = (creature.corps.position.y * inv_hauteur).clamp(0.0, 1.0);
                let r = creature.genome.rayon;
                creature.cout_corps + cout_froid_nord * nord * facteur_abri_froid / (r * r)
            } else {
                creature.cout_corps
            };
            if froid_nuit_effectif > 0.0 {
                let r = creature.genome.rayon;
                cout_corps += froid_nuit_effectif * facteur_abri_froid / (r * r);
            }
            if self.config.niche.actif && creature.energie_transportee > Energie::ZERO {
                let ratio_charge = (creature.energie_transportee.en_unites() as f32
                    / self.config.niche.energie_transport_max)
                    .clamp(0.0, 1.0);
                cout_corps += self.config.niche.cout_portage * ratio_charge;
            }
            let cout_yeux = if jour_actif && cout_vision_nocturne > 0.0 {
                creature.cout_yeux * (1.0 + cout_vision_nocturne * creature.genome.vision_nocturne)
            } else {
                creature.cout_yeux
            };
            let cout_delta = if self.config.flore.actif {
                self.config.flore.cout_plasticite_delta * creature.genome.plasticite_delta
            } else {
                0.0
            };
            let (cout_carapace, cout_cri) = if self.config.social.actif {
                let rapport = creature.genome.rayon / self.config.creatures.rayon;
                (
                    self.config.social.cout_carapace * creature.genome.carapace * rapport * rapport,
                    self.config.social.cout_cri * creature.cri,
                )
            } else {
                (0.0, 0.0)
            };
            let cout_vol = if self.config.vol.actif {
                let rapport = creature.genome.rayon / self.config.creatures.rayon;
                self.config.vol.cout_par_seconde(
                    creature.genome.vol,
                    creature.hauteur_vol,
                    creature.genome.carapace,
                    rapport * rapport,
                )
            } else {
                0.0
            };
            let cout_camouflage = if self.config.cognition.actif {
                let c_cam = self.config.cognition.cout_camouflage * creature.genome.camouflage;
                let c_hebb = if self.config.cognition.plasticite_hebb_active {
                    self.config.cognition.cout_plasticite_hebb * creature.genome.plasticite_hebb
                } else {
                    0.0
                };
                let c_meta = if self.config.cognition.meta_plasticite_active {
                    if let Pilote::Cerveau(cerveau) = &creature.pilote {
                        self.config.cognition.cout_synapse_plastique * cerveau.somme_eta_plastique()
                            + self.config.cognition.cout_neuromod_interne
                                * cerveau.nombre_modulateurs_internes() as f32
                    } else {
                        0.0
                    }
                } else {
                    0.0
                };
                c_cam + c_hebb + c_meta
            } else {
                0.0
            };
            let (cout_venin, degats_poison) = if self.config.ecologie.actif {
                let cv = self.config.ecologie.cout_venin * creature.genome.venin;
                let dp = self.config.ecologie.degats_poison_par_s * creature.empoisonnement;
                if creature.empoisonnement > 0.0 {
                    creature.empoisonnement *= (-dt / self.config.ecologie.duree_poison).exp();
                    if creature.empoisonnement < 1e-4 {
                        creature.empoisonnement = 0.0;
                    }
                }
                (cv, dp)
            } else {
                (0.0, 0.0)
            };
            let cout_signal = if self.config.culture.actif {
                let base_sig =
                    self.config.culture.cout_signal * (creature.signal_a + creature.signal_b);
                let spec_sig = if self.config.culture.spectre_vocal_actif {
                    let e_acoust: f32 = creature.bandes_vocales.iter().map(|&b| b * b).sum();
                    self.config.culture.cout_spectre_vocal * e_acoust
                } else {
                    0.0
                };
                base_sig + spec_sig
            } else {
                0.0
            };
            let cout_memoire_sociale = if self.config.memoire_sociale.actif {
                self.config.memoire_sociale.cout_memoire_sociale * creature.genome.memoire_sociale
            } else {
                0.0
            };
            let cout_port_outil = if self.config.outils.actif && creature.objet_porte.is_some() {
                self.config.outils.cout_port_outil
            } else {
                0.0
            };
            let cout_memoire_rapide = if self.config.memoire_rapide.actif {
                self.config.memoire_rapide.cout_memoire_rapide
                    * creature.genome.capacite_memoire_rapide
            } else {
                0.0
            };
            let cout_port_obj_phys = if self.config.objets_physiques.actif
                && let Some(id_op) = creature.objet_physique_porte
            {
                let masse = self
                    .objets_physiques
                    .iter()
                    .find(|o| o.id == id_op)
                    .map_or(1.0, |o| o.masse);
                self.config.objets_physiques.cout_portage_par_masse * masse
            } else {
                0.0
            };
            let cout_total_par_s = cout_corps
                + cout_carapace
                + cout_vol
                + cout_camouflage
                + cout_venin
                + degats_poison
                + cout_deplaceur * poussee
                + cout_yeux
                + creature.cout_cerveau
                + cout_delta
                + cout_cri
                + cout_signal
                + cout_memoire_sociale
                + cout_port_outil
                + cout_memoire_rapide
                + cout_port_obj_phys
                // 0 sans prédation : `x + 0` vaut exactement `x`.
                + creature.cout_machoire;
            let cout = Energie::depuis_unites(if facteur_modifie {
                cout_total_par_s * facteur_depense * dt
            } else {
                cout_total_par_s * dt
            });
            let preleve = cout.min(creature.energie);
            creature.energie -= preleve;
            self.reservoir += preleve;
            // Bilan (mesure) : le détail par poste, ramené à ce qui a été
            // réellement prélevé si la réserve ne suffisait pas.
            let part = if cout > Energie::ZERO {
                preleve.en_unites() / cout.en_unites()
            } else {
                0.0
            };
            let poste =
                |valeur: f32| f64::from(valeur) * f64::from(facteur_depense) * f64::from(dt) * part;
            let b = &mut creature.bilan;
            b.depense_totale += preleve;
            b.depense_corps += poste(cout_corps + cout_carapace + cout_vol);
            b.depense_yeux += poste(cout_yeux);
            b.depense_cerveau += poste(creature.cout_cerveau + cout_cri);
            b.depense_machoire += poste(creature.cout_machoire);
            b.depense_deplaceurs += poste(cout_deplaceur * poussee);
            creature.age += 1;
            if creature.cooldown_migration > 0 {
                creature.cooldown_migration -= 1;
            }
            if self.config.vie_interieure.actif {
                let v = &self.config.vie_interieure;
                let nb_moteurs = creature.commandes.len().min(2);
                let effort = if nb_moteurs == 0 {
                    0.0
                } else {
                    creature.commandes[..nb_moteurs].iter().sum::<f32>() / nb_moteurs as f32
                };
                let s = v.seuil_effort_fatigue;
                let en_vol = self.config.vol.actif && creature.hauteur_vol > 0.5;
                if en_vol {
                    // Battre des ailes consomme de l'endurance en continu : l'oiseau doit
                    // périodiquement se poser pour se reposer (rendant les proies volantes
                    // accessibles au sol aux prédateurs terrestres).
                    let effort_vol = effort.max(0.75);
                    let taux_vol = ((effort_vol - s) / (1.0 - s)).max(0.45);
                    creature.fatigue =
                        (creature.fatigue + taux_vol * (dt / (v.duree_sprint * 1.35))).min(1.0);
                } else if effort > s {
                    creature.fatigue = (creature.fatigue
                        + ((effort - s) / (1.0 - s)) * (dt / v.duree_sprint))
                        .min(1.0);
                } else {
                    creature.fatigue =
                        (creature.fatigue - ((s - effort) / s) * (dt / v.duree_repos)).max(0.0);
                }
            }
            if creature.energie <= Energie::ZERO {
                creature.morte = true;
                self.morts_en_attente = true;
            }
        }
    }

    /// 10 bis. Croissance (étape 5c, choix C ; seulement si les petits
    ///     naissent plus petits que l'adulte). Chaque juvénile encore en vie
    ///     prend la taille de son âge (vieilli à l'étape 10) :
    ///     `rayon_adulte × (f + (1 − f) × min(a / T, 1))`. Arrivé à la taille
    ///     adulte, il cesse d'être juvénile. Aucune énergie ne bouge : le
    ///     corps a été payé en entier à la naissance.
    fn croissance(&mut self, dt: f32) {
        let croissance = &self.config.croissance;
        for creature in &mut self.creatures {
            if !creature.en_croissance || creature.morte {
                continue;
            }
            // Âge en secondes, calculé en f64 pour rester exact sur de
            // longues vies, puis ramené en f32.
            let age = (creature.age as f64 * f64::from(dt)) as f32;
            let facteur = croissance.facteur(age);
            creature.prendre_taille(facteur);
            self.grille_corps_a_jour = false;
            if facteur >= 1.0 {
                creature.en_croissance = false;
            }
        }
    }

    /// 11. Morts et carcasses : l'énergie que porte encore la créature
    ///     (réserve + corps) devient des granules d'`energie_par_granule`,
    ///     posées dans un disque de rayon `3 × rayon` autour du corps ; le
    ///     reliquat (moins d'une granule, ou faute de place) retourne au
    ///     réservoir.
    fn morts(&mut self) {
        if !self.morts_en_attente {
            return;
        }
        for i in 0..self.creatures.len() {
            if !self.creatures[i].morte {
                continue;
            }
            if self.bilans_morts.is_some() {
                let fin = if self.creatures[i].tuee_par.is_some() {
                    Fin::Tuee
                } else {
                    Fin::Faim
                };
                let releve = self.relever(i, fin);
                if let Some(bilans) = &mut self.bilans_morts {
                    bilans.push(releve);
                }
            }
            let creature = &mut self.creatures[i];
            let centre = creature.corps.position;
            let rayon_disque = RAYON_CARCASSE * creature.corps.rayon;
            let mut reste = creature.energie_totale();
            let age = creature.age;
            let tuee = creature.tuee_par.is_some();
            let juvenile = creature.en_croissance;
            let mort = Evenement::Mort {
                id: creature.id,
                age,
                granules_mangees: creature.granules_mangees,
                tuee_par: creature.tuee_par,
            };
            let entree = self.config.evolution.actif.then(|| EntreeArchive {
                id: creature.id,
                descendants: creature.descendants,
                generation: creature.generation,
                fondateur: creature.fondateur,
                genome: creature.genome.clone(),
            });
            creature.energie = Energie::ZERO;
            creature.energie_corps = Energie::ZERO;
            creature.energie_transportee = Energie::ZERO;
            let obj_lache = creature.objet_porte.take();
            if let Some(id_obj) = obj_lache
                && let Some(obj) = self.objets.iter_mut().find(|o| o.id == id_obj)
            {
                obj.porteur = None;
                obj.position = centre;
            }
            let obj_phys_lache = creature.objet_physique_porte.take();
            if let Some(id_obj) = obj_phys_lache
                && let Some(obj) = self.objets_physiques.iter_mut().find(|o| o.id == id_obj)
            {
                obj.porteur = None;
                obj.position = centre;
            }
            self.noter(|| mort);
            if let Some(entree) = entree {
                self.archiver(entree);
            }

            while reste >= self.energie_par_granule {
                let Some(position) = self.place_dans_disque(centre, rayon_disque) else {
                    break;
                };
                reste -= self.energie_par_granule;
                self.creer_granule(position, OrigineGranule::Carcasse);
                self.cumuls.granules_de_carcasse += 1;
            }
            if let Some(sol) = &mut self.sol_vivant {
                sol.fertiliser(
                    centre,
                    self.config.largeur,
                    self.config.hauteur,
                    self.config.flore.engrais_carcasse,
                );
            }
            self.reservoir += reste;
            if tuee {
                self.cumuls.morts_tuees += 1;
                if juvenile {
                    self.cumuls.morts_tuees_juveniles += 1;
                }
            }
            self.cumuls.morts += 1;
            self.cumuls.somme_ages_morts += age;
        }
    }

    /// 12. Retraits groupés : une seule passe `retain` par `Vec`, qui garde
    ///     l'ordre des identifiants.
    fn compacter(&mut self) {
        if self.retraits_en_attente {
            self.granules.retain(|g| !g.retiree);
            self.retraits_en_attente = false;
        }
        if self.morts_en_attente {
            self.creatures.retain(|c| !c.morte);
            self.morts_en_attente = false;
            self.grille_corps_a_jour = false;
            if self.config.reproduction.actif {
                self.registre_especes.synchroniser(&self.creatures);
            }
        }
    }

    /// 13. Reproduction (évolution active). Les créatures, par identifiant
    ///     croissant, se reproduisent si leur réserve atteint
    ///     `seuil_reproduction`, si leur âge atteint `age_min_reproduction` et
    ///     si la population est sous `population_max`. Le génome du petit est
    ///     celui du parent, muté avec le générateur du petit
    ///     (`rng::deriver(graine, identifiant du petit)`). Le parent paie
    ///     tout : l'énergie initiale et l'énergie du corps du petit lui sont
    ///     prises et passent au petit, `cout_reproduction` va au réservoir.
    ///     S'il ne peut pas tout payer en gardant de la réserve, il attend ;
    ///     il attend aussi tant qu'il ne lui resterait pas au moins
    ///     `reserve_apres_naissance` (réglage R1 de l'étape 5c ; 0 par
    ///     défaut, sans effet). Un juvénile (croissance, étape 5c) ne se
    ///     reproduit pas. Le petit naît juste derrière le parent, avec la
    ///     même orientation, en fin de liste (les identifiants restent
    ///     croissants) ; il ne se reproduit pas pendant ce pas. Avec la
    ///     croissance, il naît juvénile, à `fraction_naissance` de sa taille
    ///     adulte.
    fn reproduction(&mut self) {
        if self.config.reproduction.actif {
            self.reproduction_sexuee();
            return;
        }
        let e = &self.config.evolution;
        let seuil = Energie::depuis_unites(e.seuil_reproduction);
        let cout_reproduction = Energie::depuis_unites(e.cout_reproduction);
        let age_min =
            (f64::from(e.age_min_reproduction) / f64::from(self.config.pas_de_temps)).ceil() as u64;
        let population_max = e.population_max as usize;
        let energie_initiale = Energie::depuis_unites(self.config.creatures.energie_initiale);
        let reserve_gardee = Energie::depuis_unites(e.reserve_apres_naissance);
        let nombre = self.creatures.len();
        for i in 0..nombre {
            if self.creatures.len() >= population_max {
                break;
            }
            let parent = &self.creatures[i];
            if parent.energie < seuil || parent.age < age_min || parent.en_croissance {
                continue;
            }
            // Le petit prendra le prochain identifiant ; son génome est muté
            // avec son propre générateur.
            let mut generateur = rng::deriver(self.config.graine, self.prochain_id);
            let mut genome = parent.genome.clone();
            mutation::muter_tout_v2(
                &mut genome,
                &self.config.evolution,
                &self.config.predation,
                &self.config.vie_interieure,
                &self.config.climat,
                &self.config.flore,
                &self.config.social,
                &self.config.niche,
                &self.config.culture,
                &self.config.memoire_sociale,
                &self.config.outils,
                &self.config.memoire_rapide,
                &self.config.objets_physiques,
                &mut generateur,
            );
            mutation::muter_aquatique(&mut genome, &self.config.terrain, &mut generateur);
            mutation::muter_vol(&mut genome, &self.config.vol, &mut generateur);
            mutation::muter_cognition(&mut genome, &self.config.cognition, &mut generateur);
            mutation::muter_ecologie(&mut genome, &self.config.ecologie, &mut generateur);
            // Mutation morphologique sur un sous-générateur dédié (active en mode
            // planète 3D / écologie 8b) : 100 % déterministe, zéro impact sur les
            // tirages physiques ni sur les empreintes historiques.
            if self.config.evolution.proba_perturber_corps > 0.0
                && (self.config.terrain.actif
                    || self.config.flore.actif
                    || self.config.social.actif)
            {
                let mut gen_morph =
                    rng::deriver(self.config.graine ^ 0x4D4F_5250, self.prochain_id);
                mutation::muter_morphologie(
                    &mut genome,
                    parent.fondateur,
                    parent.ilot_origine,
                    &mut gen_morph,
                );
            }
            // Garde-fou biologique : un petit ne peut pas naître bloqué hors de
            // son milieu (un aquatique pur naît dans l'eau, un terrestre sur terre).
            if let Some(terrain) = &self.terrain
                && terrain.vie_aquatique()
                && !terrain.est_praticable_pour(parent.corps.position, genome.aquatique)
            {
                if terrain.est_dans_l_eau(parent.corps.position) {
                    genome.aquatique = genome.aquatique.max(self.config.terrain.seuil_terrestre);
                } else {
                    genome.aquatique = genome.aquatique.min(self.config.terrain.seuil_aquatique);
                }
            }
            let prix =
                energie_initiale + genome.energie_corps(&self.config.creatures) + cout_reproduction;
            if parent.energie <= prix {
                continue;
            }
            // Réglage R1 : garder `reserve_apres_naissance` une fois le petit
            // payé. À 0, la condition ne retient jamais personne (la réserve
            // restante est déjà strictement positive).
            if parent.energie - prix < reserve_gardee {
                continue;
            }
            // Taille de naissance : `fraction_naissance` de l'adulte (1 sans
            // croissance, et le rayon est alors exactement celui du gène).
            let croissance = &self.config.croissance;
            let facteur_naissance = croissance.facteur(0.0);
            let rayon_naissance = if croissance.active() {
                genome.rayon * facteur_naissance
            } else {
                genome.rayon
            };
            let position = self.derriere_pour(parent, rayon_naissance, genome.aquatique);
            let orientation = parent.corps.orientation;
            let (parent_id, generation, fondateur, ilot_origine) = (
                parent.id,
                parent.generation + 1,
                parent.fondateur,
                parent.ilot_origine,
            );
            let cout_cerveau = self.prix_cerveau(&genome);
            let id = self.nouvel_identifiant();
            let mut petit = Creature::depuis_genome_complet_v2(
                id,
                position,
                orientation,
                genome,
                false,
                &self.config.creatures,
                &self.config.predation,
                &self.config.vie_interieure,
                &self.config.social,
                &self.config.niche,
                &self.config.culture,
                &self.config.memoire_sociale,
                &self.config.outils,
                &self.config.memoire_rapide,
                &self.config.objets_physiques,
                generateur,
            )
            .expect("une mutation garde le génome valide");
            petit.origine = OrigineCreature::Reproduction;
            petit.parent = Some(parent_id);
            petit.generation = generation;
            petit.fondateur = fondateur;
            petit.ilot_origine = ilot_origine;
            petit.cout_cerveau = cout_cerveau;
            if self.config.croissance.active() {
                petit.prendre_taille(facteur_naissance);
                petit.en_croissance = true;
            }
            let parent = &mut self.creatures[i];
            parent.energie -= petit.energie_totale() + cout_reproduction;
            parent.bilan.donne_aux_petits += petit.energie_totale() + cout_reproduction;
            parent.descendants += 1;
            self.reservoir += cout_reproduction;
            self.cumuls.naissances += 1;
            self.inscrire(petit);
        }
    }

    /// 13 bis. Reproduction sexuée sur rencontre, croisement NEAT et partage
    ///         exact du coût énergétique entre les deux parents (étape 10a).
    fn reproduction_sexuee(&mut self) {
        if !self.grille_corps_a_jour {
            self.reconstruire_grille_corps();
        }
        let e = &self.config.evolution;
        let repro = self.config.reproduction.clone();
        let seuil = Energie::depuis_unites(e.seuil_reproduction);
        let seuil_partenaire = Energie::depuis_unites(repro.seuil_energie_partenaire);
        let cout_reproduction = Energie::depuis_unites(e.cout_reproduction);
        let age_min =
            (f64::from(e.age_min_reproduction) / f64::from(self.config.pas_de_temps)).ceil() as u64;
        let population_max = e.population_max as usize;
        let energie_initiale = Energie::depuis_unites(self.config.creatures.energie_initiale);
        let reserve_gardee = Energie::depuis_unites(e.reserve_apres_naissance);
        let rayon_acc2 = repro.rayon_accouplement * repro.rayon_accouplement;
        let nombre = self.creatures.len();
        let mut voisins = std::mem::take(&mut self.tampon_voisins_rangs);
        let mut utilises = vec![false; nombre];
        // Effectif courant par espèce pour le repli asexué facultatif (anti effet Allee
        // pour les espèces rares : prédateurs, oiseaux, fondateurs migrants).
        let mut effectifs_especes: std::collections::BTreeMap<u32, u32> =
            std::collections::BTreeMap::new();
        if repro.repli_asexue_seuil_pop > 0 {
            for c in &self.creatures {
                *effectifs_especes.entry(c.espece_id).or_insert(0) += 1;
            }
        }

        for i in 0..nombre {
            if self.creatures.len() >= population_max {
                break;
            }
            if utilises[i] {
                continue;
            }
            let (pos_a, hauteur_a, energie_a) = {
                let p = &self.creatures[i];
                if p.energie < seuil || p.age < age_min || p.en_croissance {
                    continue;
                }
                (p.corps.position, p.hauteur_vol, p.energie)
            };

            // Recherche du partenaire adulte compatible le plus proche génétiquement
            // (départagé par identifiant croissant pour un déterminisme strict).
            self.grille_corps
                .voisins_rangs_dans(pos_a, repro.rayon_accouplement, &mut voisins);
            let mut meilleur: Option<(usize, f32, Identifiant)> = None;
            for &(autre_id, rang_autre) in &voisins {
                if rang_autre == u32::MAX {
                    continue;
                }
                let j = rang_autre as usize;
                if j >= nombre || j == i || utilises[j] {
                    continue;
                }
                let cand = &self.creatures[j];
                if cand.en_croissance || cand.age < age_min || cand.energie < seuil_partenaire {
                    continue;
                }
                if (cand.corps.position - pos_a).norme_carre() > rayon_acc2 {
                    continue;
                }
                if (cand.hauteur_vol - hauteur_a).abs() > crate::vol::HAUTEUR_CONTACT_VOL {
                    continue;
                }
                let d = crate::reproduction::distance_genetique(
                    &self.creatures[i].genome,
                    &cand.genome,
                    &repro,
                );
                if d <= repro.seuil_speciation {
                    match meilleur {
                        None => meilleur = Some((j, d, autre_id)),
                        Some((_, d_best, id_best))
                            if d < d_best || ((d - d_best).abs() < 1e-6 && autre_id < id_best) =>
                        {
                            meilleur = Some((j, d, autre_id));
                        }
                        _ => {}
                    }
                }
            }

            if let Some((j, _, _)) = meilleur {
                let a_plus_fort = energie_a >= self.creatures[j].energie;
                let mut generateur = rng::deriver(self.config.graine, self.prochain_id);
                let mut genome = crate::reproduction::croiser_genomes_modulaire(
                    &self.creatures[i].genome,
                    &self.creatures[j].genome,
                    a_plus_fort,
                    self.config.reproduction.proba_greffage_modulaire,
                    self.config.vie_interieure.memoire_recurrente,
                    &mut generateur,
                );
                mutation::muter_tout_v2(
                    &mut genome,
                    &self.config.evolution,
                    &self.config.predation,
                    &self.config.vie_interieure,
                    &self.config.climat,
                    &self.config.flore,
                    &self.config.social,
                    &self.config.niche,
                    &self.config.culture,
                    &self.config.memoire_sociale,
                    &self.config.outils,
                    &self.config.memoire_rapide,
                    &self.config.objets_physiques,
                    &mut generateur,
                );
                mutation::muter_aquatique(&mut genome, &self.config.terrain, &mut generateur);
                mutation::muter_vol(&mut genome, &self.config.vol, &mut generateur);
                mutation::muter_cognition(&mut genome, &self.config.cognition, &mut generateur);
                mutation::muter_ecologie(&mut genome, &self.config.ecologie, &mut generateur);
                let (fondateur_ref, ilot_ref) = if a_plus_fort {
                    (self.creatures[i].fondateur, self.creatures[i].ilot_origine)
                } else {
                    (self.creatures[j].fondateur, self.creatures[j].ilot_origine)
                };
                if self.config.evolution.proba_perturber_corps > 0.0
                    && (self.config.terrain.actif
                        || self.config.flore.actif
                        || self.config.social.actif)
                {
                    let mut gen_morph =
                        rng::deriver(self.config.graine ^ 0x4D4F_5250, self.prochain_id);
                    mutation::muter_morphologie(
                        &mut genome,
                        fondateur_ref,
                        ilot_ref,
                        &mut gen_morph,
                    );
                }
                if let Some(terrain) = &self.terrain
                    && terrain.vie_aquatique()
                    && !terrain.est_praticable_pour(pos_a, genome.aquatique)
                {
                    if terrain.est_dans_l_eau(pos_a) {
                        genome.aquatique =
                            genome.aquatique.max(self.config.terrain.seuil_terrestre);
                    } else {
                        genome.aquatique =
                            genome.aquatique.min(self.config.terrain.seuil_aquatique);
                    }
                }
                let prix = energie_initiale
                    + genome.energie_corps(&self.config.creatures)
                    + cout_reproduction;
                let part_b = Energie(
                    ((prix.milliemes() as f64) * f64::from(repro.part_cout_parent_b)).round()
                        as i64,
                )
                .clamp(Energie::ZERO, prix);
                let part_a = prix - part_b;
                if self.creatures[i].energie <= part_a
                    || self.creatures[i].energie - part_a < reserve_gardee
                    || self.creatures[j].energie <= part_b
                    || self.creatures[j].energie - part_b < reserve_gardee
                {
                    continue;
                }
                let croissance = &self.config.croissance;
                let facteur_naissance = croissance.facteur(0.0);
                let rayon_naissance = if croissance.active() {
                    genome.rayon * facteur_naissance
                } else {
                    genome.rayon
                };
                let position =
                    self.derriere_pour(&self.creatures[i], rayon_naissance, genome.aquatique);
                let orientation = self.creatures[i].corps.orientation;
                let parent_id = self.creatures[i].id;
                let generation = self.creatures[i]
                    .generation
                    .max(self.creatures[j].generation)
                    + 1;
                let cout_cerveau = self.prix_cerveau(&genome);
                let id = self.nouvel_identifiant();
                let mut petit = Creature::depuis_genome_complet_v2(
                    id,
                    position,
                    orientation,
                    genome,
                    false,
                    &self.config.creatures,
                    &self.config.predation,
                    &self.config.vie_interieure,
                    &self.config.social,
                    &self.config.niche,
                    &self.config.culture,
                    &self.config.memoire_sociale,
                    &self.config.outils,
                    &self.config.memoire_rapide,
                    &self.config.objets_physiques,
                    generateur,
                )
                .expect("un croisement NEAT muté garde le génome valide");
                petit.origine = OrigineCreature::Reproduction;
                petit.parent = Some(parent_id);
                petit.generation = generation;
                petit.fondateur = fondateur_ref;
                petit.ilot_origine = ilot_ref;
                petit.cout_cerveau = cout_cerveau;
                if self.config.croissance.active() {
                    petit.prendre_taille(facteur_naissance);
                    petit.en_croissance = true;
                }
                debug_assert_eq!(part_a + part_b, petit.energie_totale() + cout_reproduction);
                {
                    let pa = &mut self.creatures[i];
                    pa.energie -= part_a;
                    pa.bilan.donne_aux_petits += part_a;
                    pa.descendants += 1;
                }
                {
                    let pb = &mut self.creatures[j];
                    pb.energie -= part_b;
                    pb.bilan.donne_aux_petits += part_b;
                    pb.descendants += 1;
                }
                utilises[i] = true;
                utilises[j] = true;
                self.reservoir += cout_reproduction;
                self.cumuls.naissances += 1;
                self.inscrire(petit);
                if repro.repli_asexue_seuil_pop > 0
                    && let Some(dernier) = self.creatures.last()
                {
                    *effectifs_especes.entry(dernier.espece_id).or_insert(0) += 1;
                }
            } else if repro.repli_asexue_seuil_pop > 0
                && effectifs_especes
                    .get(&self.creatures[i].espece_id)
                    .copied()
                    .unwrap_or(1)
                    <= repro.repli_asexue_seuil_pop
                && self.creatures[i].generateur.random::<f32>() < repro.proba_repli_asexue
            {
                // Repli asexué facultatif pour un fondateur ou une espèce rare isolée.
                let mut generateur = rng::deriver(self.config.graine, self.prochain_id);
                let mut genome = self.creatures[i].genome.clone();
                mutation::muter_tout_v2(
                    &mut genome,
                    &self.config.evolution,
                    &self.config.predation,
                    &self.config.vie_interieure,
                    &self.config.climat,
                    &self.config.flore,
                    &self.config.social,
                    &self.config.niche,
                    &self.config.culture,
                    &self.config.memoire_sociale,
                    &self.config.outils,
                    &self.config.memoire_rapide,
                    &self.config.objets_physiques,
                    &mut generateur,
                );
                mutation::muter_aquatique(&mut genome, &self.config.terrain, &mut generateur);
                mutation::muter_vol(&mut genome, &self.config.vol, &mut generateur);
                mutation::muter_cognition(&mut genome, &self.config.cognition, &mut generateur);
                mutation::muter_ecologie(&mut genome, &self.config.ecologie, &mut generateur);
                if self.config.evolution.proba_perturber_corps > 0.0
                    && (self.config.terrain.actif
                        || self.config.flore.actif
                        || self.config.social.actif)
                {
                    let mut gen_morph =
                        rng::deriver(self.config.graine ^ 0x4D4F_5250, self.prochain_id);
                    mutation::muter_morphologie(
                        &mut genome,
                        self.creatures[i].fondateur,
                        self.creatures[i].ilot_origine,
                        &mut gen_morph,
                    );
                }
                if let Some(terrain) = &self.terrain
                    && terrain.vie_aquatique()
                    && !terrain.est_praticable_pour(pos_a, genome.aquatique)
                {
                    if terrain.est_dans_l_eau(pos_a) {
                        genome.aquatique =
                            genome.aquatique.max(self.config.terrain.seuil_terrestre);
                    } else {
                        genome.aquatique =
                            genome.aquatique.min(self.config.terrain.seuil_aquatique);
                    }
                }
                let prix = energie_initiale
                    + genome.energie_corps(&self.config.creatures)
                    + cout_reproduction;
                if self.creatures[i].energie <= prix
                    || self.creatures[i].energie - prix < reserve_gardee
                {
                    continue;
                }
                let croissance = &self.config.croissance;
                let facteur_naissance = croissance.facteur(0.0);
                let rayon_naissance = if croissance.active() {
                    genome.rayon * facteur_naissance
                } else {
                    genome.rayon
                };
                let position =
                    self.derriere_pour(&self.creatures[i], rayon_naissance, genome.aquatique);
                let orientation = self.creatures[i].corps.orientation;
                let (parent_id, generation, fondateur, ilot_origine) = (
                    self.creatures[i].id,
                    self.creatures[i].generation + 1,
                    self.creatures[i].fondateur,
                    self.creatures[i].ilot_origine,
                );
                let cout_cerveau = self.prix_cerveau(&genome);
                let id = self.nouvel_identifiant();
                let mut petit = Creature::depuis_genome_complet_v2(
                    id,
                    position,
                    orientation,
                    genome,
                    false,
                    &self.config.creatures,
                    &self.config.predation,
                    &self.config.vie_interieure,
                    &self.config.social,
                    &self.config.niche,
                    &self.config.culture,
                    &self.config.memoire_sociale,
                    &self.config.outils,
                    &self.config.memoire_rapide,
                    &self.config.objets_physiques,
                    generateur,
                )
                .expect("une mutation garde le génome valide");
                petit.origine = OrigineCreature::Reproduction;
                petit.parent = Some(parent_id);
                petit.generation = generation;
                petit.fondateur = fondateur;
                petit.ilot_origine = ilot_origine;
                petit.cout_cerveau = cout_cerveau;
                if self.config.croissance.active() {
                    petit.prendre_taille(facteur_naissance);
                    petit.en_croissance = true;
                }
                let parent = &mut self.creatures[i];
                parent.energie -= petit.energie_totale() + cout_reproduction;
                parent.bilan.donne_aux_petits += petit.energie_totale() + cout_reproduction;
                parent.descendants += 1;
                utilises[i] = true;
                self.reservoir += cout_reproduction;
                self.cumuls.naissances += 1;
                self.inscrire(petit);
                if let Some(dernier) = self.creatures.last() {
                    *effectifs_especes.entry(dernier.espece_id).or_insert(0) += 1;
                }
            }
        }
        self.tampon_voisins_rangs = voisins;
    }

    /// 14. Plancher (évolution active) : tant que la population est sous
    ///     `population_min` et que le réservoir le permet, une créature naît
    ///     par réensemencement, à une place tirée au hasard. Son génome est
    ///     tiré dans l'archive (générateur du monde) parmi les génomes
    ///     permis, sinon c'est le génome de départ ; il n'est pas muté.
    ///     Génomes permis (Etape-5b §2.2) : les herbivores, et les autres
    ///     classes seulement avant `plancher_predateurs_jusqu_a` ; le
    ///     plancher ne fabrique donc pas de prédateurs. Chaque
    ///     réensemencement est compté, avec sa classe.
    fn plancher(&mut self) {
        let population_min = self.config.evolution.population_min as usize;
        if self.creatures.len() >= population_min {
            return;
        }
        let temps = self.nombre_de_pas as f64 * f64::from(self.config.pas_de_temps);
        let predateurs_permis =
            temps < f64::from(self.config.evolution.plancher_predateurs_jusqu_a);
        // Rangs des génomes permis de l'archive (elle ne change pas pendant
        // le plancher : personne ne meurt).
        let permis: Vec<usize> = (0..self.archive.len())
            .filter(|&i| predateurs_permis || self.archive[i].genome.classe() == Classe::Herbivore)
            .collect();
        while self.creatures.len() < population_min {
            let genome = if permis.is_empty() {
                Genome::depart(&self.config.creatures, &mut self.generateur)
            } else {
                let rang = self.generateur.random_range(0..permis.len() as u32) as usize;
                self.archive[permis[rang]].genome.clone()
            };
            let classe = genome.classe();
            let c = &self.config.creatures;
            let cout = Energie::depuis_unites(c.energie_initiale) + genome.energie_corps(c);
            if self.reservoir < cout {
                break;
            }
            let position = self.position_de_corps_au_hasard(genome.rayon);
            let orientation = self.generateur.random::<f32>() * TAU;
            let ajoutee = self.ajouter_creature(
                position,
                orientation,
                genome,
                false,
                OrigineCreature::Reensemencement,
            );
            debug_assert!(ajoutee, "réservoir vérifié juste avant");
            self.cumuls.reensemencements += 1;
            self.cumuls.reensemencements_par_classe[classe.rang()] += 1;
        }
    }

    /// 14 bis. **Plancher des carnivores** (choix B du 2026-12-08) : tant
    /// que le temps simulé est sous `plancher_predateurs_jusqu_a` et qu'il y
    /// a moins de `carnivores_min` carnivores vivants, un carnivore naît par
    /// réensemencement, si le réservoir le permet. Son génome est tiré parmi
    /// les carnivores de l'archive, sinon parmi ceux de la population de
    /// départ ; s'il n'y en a aucun, rien ne naît. Sans effet (et sans aucun
    /// tirage) quand `carnivores_min` vaut 0.
    fn plancher_carnivores(&mut self) {
        let c_min = self.config.evolution.carnivores_min as usize;
        let o_min = self.config.evolution.omnivores_min as usize;
        if c_min > 0 {
            self.plancher_classe(Classe::Carnivore, c_min);
        }
        if o_min > 0 {
            self.plancher_classe(Classe::Omnivore, o_min);
        }
    }

    fn plancher_classe(&mut self, classe: Classe, minimum: usize) {
        let e = &self.config.evolution;
        if minimum == 0 {
            return;
        }
        let temps = self.nombre_de_pas as f64 * f64::from(self.config.pas_de_temps);
        if temps >= f64::from(e.plancher_predateurs_jusqu_a) {
            return;
        }
        let meme_classe = |g: &Genome| g.classe() == classe;
        let mut vivants = self
            .creatures
            .iter()
            .filter(|c| meme_classe(&c.genome))
            .count();
        if vivants >= minimum {
            return;
        }
        let partager = e.lignee_partagee_depart;
        let candidats: Vec<(Genome, Option<Identifiant>)> = {
            let de_l_archive: Vec<(Genome, Option<Identifiant>)> = self
                .archive
                .iter()
                .filter(|a| meme_classe(&a.genome))
                .map(|a| {
                    (
                        a.genome.clone(),
                        if partager { Some(a.fondateur) } else { None },
                    )
                })
                .collect();
            if de_l_archive.is_empty() {
                self.genomes_depart
                    .iter()
                    .filter(|(g, _)| meme_classe(g))
                    .map(|(g, f)| (g.clone(), if partager { *f } else { None }))
                    .collect()
            } else {
                de_l_archive
            }
        };
        if candidats.is_empty() {
            return;
        }
        while vivants < minimum {
            let rang = self.generateur.random_range(0..candidats.len() as u32) as usize;
            let (genome, fondateur) = candidats[rang].clone();
            let c = &self.config.creatures;
            let cout = Energie::depuis_unites(c.energie_initiale) + genome.energie_corps(c);
            if self.reservoir < cout {
                break;
            }
            let position = self.position_de_corps_au_hasard(genome.rayon);
            let orientation = self.generateur.random::<f32>() * TAU;
            let ajoutee = self
                .ajouter_creature_avec_fondateur(
                    position,
                    orientation,
                    genome,
                    false,
                    OrigineCreature::Reensemencement,
                    fondateur,
                )
                .is_some();
            debug_assert!(ajoutee, "réservoir vérifié juste avant");
            self.cumuls.reensemencements += 1;
            self.cumuls.reensemencements_par_classe[classe.rang()] += 1;
            vivants += 1;
        }
    }

    // --- Fonctions internes ------------------------------------------------

    /// Range un génome dans l'archive, à sa place (descendants décroissants,
    /// puis identifiant croissant), et ne garde que les `TAILLE_ARCHIVE`
    /// premiers.
    fn archiver(&mut self, entree: EntreeArchive) {
        let cle = |a: &EntreeArchive| (std::cmp::Reverse(a.descendants), a.id);
        let rang = self.archive.partition_point(|a| cle(a) < cle(&entree));
        if rang < TAILLE_ARCHIVE {
            self.archive.insert(rang, entree);
            self.archive.truncate(TAILLE_ARCHIVE);
        }
    }

    /// Prix du cerveau d'un génome, par seconde : 0 si l'évolution est
    /// inactive.
    fn prix_cerveau(&self, genome: &Genome) -> f32 {
        let e = &self.config.evolution;
        if e.actif {
            genome.cout_cerveau(e.cout_neurone, e.cout_cable)
        } else {
            0.0
        }
    }

    /// Place d'un petit de rayon `rayon` et de gène `aquatique` : juste derrière
    /// son parent, ramenée dans le monde et dans son milieu praticable.
    fn derriere_pour(&self, parent: &Creature, rayon: f32, aquatique: f32) -> Vec2 {
        let recul = Vec2::depuis_angle(parent.corps.orientation) * (parent.corps.rayon + rayon);
        let p = parent.corps.position - recul;
        let candidat = Vec2::new(
            p.x.clamp(rayon, self.config.largeur - rayon),
            p.y.clamp(rayon, self.config.hauteur - rayon),
        );
        if let Some(terrain) = &self.terrain
            && !terrain.est_praticable_pour(candidat, aquatique)
        {
            return parent.corps.position;
        }
        candidat
    }

    /// Inscrit une créature qui vient de naître : journal, liste, cumuls.
    fn inscrire(&mut self, mut creature: Creature) {
        if self.config.reproduction.actif {
            creature.espece_id = self.registre_especes.assigner(
                &creature.genome,
                &self.config.reproduction,
                self.nombre_de_pas,
            );
        }
        creature.initialiser_ctrnn(self.config.pas_de_temps);
        creature.bilan.pas_naissance = self.nombre_de_pas;
        creature.bilan.energie_naissance = creature.energie;
        self.noter(|| Evenement::Naissance(DescriptionCreature::de(&creature)));
        self.creatures.push(creature);
        self.grille_corps_a_jour = false;
        self.cumuls.nees += 1;
    }

    /// Note un événement dans le journal, s'il est tenu. L'événement n'est
    /// construit que dans ce cas (fermeture), pour ne rien coûter sinon.
    fn noter(&mut self, evenement: impl FnOnce() -> Evenement) {
        if self.journal.is_some() {
            let evenement = evenement();
            if let Some(journal) = &mut self.journal {
                journal.push(evenement);
            }
        }
    }

    fn nouvel_identifiant(&mut self) -> Identifiant {
        let id = self.prochain_id;
        self.prochain_id += 1;
        id
    }

    /// Position tirée uniformément dans le monde, à `marge` des murs.
    fn position_au_hasard(&mut self, marge: f32) -> Vec2 {
        Vec2::new(
            self.generateur
                .random_range(marge..self.config.largeur - marge),
            self.generateur
                .random_range(marge..self.config.hauteur - marge),
        )
    }

    /// Position d'un corps de rayon `rayon` tirée uniformément dans le
    /// monde, hors des obstacles. Sans obstacle, c'est exactement
    /// `position_au_hasard` (mêmes tirages, empreintes inchangées). Avec des
    /// obstacles, on tire à nouveau tant que le corps en touche un, au plus
    /// `TIRAGES_MAX_CORPS` fois ; la dernière position est alors gardée et
    /// la collision avec l'obstacle repousse le corps au pas suivant.
    fn position_de_corps_au_hasard(&mut self, rayon: f32) -> Vec2 {
        self.position_de_corps_au_hasard_pour(rayon, 0.0)
    }

    /// Comme [`Self::position_de_corps_au_hasard`], en respectant le milieu
    /// praticable du gène `aquatique` (étape 8b.3c).
    fn position_de_corps_au_hasard_pour(&mut self, rayon: f32, aquatique: f32) -> Vec2 {
        let mut position = self.position_au_hasard(rayon);
        for _ in 1..TIRAGES_MAX_CORPS {
            if !self.touche_un_obstacle_pour(position, rayon, aquatique) {
                break;
            }
            position = self.position_au_hasard(rayon);
        }
        position
    }

    /// Un disque de centre `position` et de rayon `rayon` touche-t-il un
    /// obstacle (mur de fourré ou zone impraticable du terrain 3D) ?
    fn touche_un_obstacle_pour(&self, position: Vec2, rayon: f32, aquatique: f32) -> bool {
        if let Some(terrain) = &self.terrain
            && !terrain.est_praticable_pour(position, aquatique)
        {
            return true;
        }
        self.obstacles
            .iter()
            .any(|o| o.touche_disque(position, rayon))
    }

    /// Tire la position d'une granule qui naît du réservoir (départ ou
    /// repousse), à `marge` des murs. Sans gradient nord-sud, c'est
    /// exactement `position_au_hasard` (mêmes tirages, empreintes des étapes
    /// précédentes inchangées). Avec un gradient `g` (étape 5c), `x` reste
    /// uniforme et `y` suit une densité proportionnelle à `1 + g × (1 − 2t)`,
    /// où `t` va de 0 (sud, en bas) à 1 (nord, en haut) entre les marges.
    fn position_de_granule_au_hasard(&mut self, marge: f32) -> Vec2 {
        let g = self.config.gradient_nord_sud;
        if g == 0.0 {
            return self.position_au_hasard(marge);
        }
        let periode = self.config.periode_saison_nourriture;
        if periode > 0.0 {
            // Saisons rapides (étape 7b) : la zone fertile tourne autour de
            // l'îlot avec une période `periode` (en secondes simulées).
            let phi =
                (TAU as f64 * (self.temps_simule() / f64::from(periode)).rem_euclid(1.0)) as f32;
            let (sin_p, cos_p) = phi.sin_cos();
            let ux: f32 = self.generateur.random();
            let uy: f32 = self.generateur.random();
            let tx = inverser_gradient_signe(g * cos_p, ux);
            let ty = inverser_gradient_signe(g * sin_p, uy);
            return Vec2::new(
                marge + tx * (self.config.largeur - 2.0 * marge),
                marge + ty * (self.config.hauteur - 2.0 * marge),
            );
        }
        let x = self
            .generateur
            .random_range(marge..self.config.largeur - marge);
        // Un seul tirage uniforme `u`, puis inversion de la fonction de
        // répartition F(t) = t + g × (t − t²). La racine de g t² − (1 + g) t
        // + u = 0 qui tombe dans [0 ; 1] s'écrit, sans diviser par g :
        // t = 2u / ((1 + g) + √((1 + g)² − 4 g u)).
        let u: f32 = self.generateur.random();
        let un_plus_g = 1.0 + g;
        let discriminant = (un_plus_g * un_plus_g - 4.0 * g * u).max(0.0);
        let t = (2.0 * u / (un_plus_g + discriminant.sqrt())).clamp(0.0, 1.0);
        let y = marge + t * (self.config.hauteur - 2.0 * marge);
        Vec2::new(x, y)
    }

    /// Crée une créature depuis un génome valide, si le réservoir contient
    /// son énergie initiale et celle de son corps ; renvoie `false` sinon.
    /// La créature est un fondateur (génération 0, sans parent).
    /// Place les créatures de départ : `nombre` clones de chaque génome,
    /// dans l'ordre, à des positions et orientations tirées au hasard.
    /// S'arrête dès que le réservoir ne suffit plus.
    fn placer_clones(&mut self, population: &[(Genome, u32)], hasard: bool) {
        let partager = self.config.evolution.lignee_partagee_depart;
        for (rang, (genome, nombre)) in population.iter().enumerate() {
            let mut fondateur_groupe: Option<Identifiant> = None;
            for _ in 0..*nombre {
                let position =
                    self.position_de_corps_au_hasard_pour(genome.rayon, genome.aquatique);
                let orientation = self.generateur.random::<f32>() * TAU;
                let Some(id) = self.ajouter_creature_avec_fondateur(
                    position,
                    orientation,
                    genome.clone(),
                    hasard,
                    OrigineCreature::Depart,
                    if partager { fondateur_groupe } else { None },
                ) else {
                    return; // réservoir insuffisant
                };
                if partager && fondateur_groupe.is_none() {
                    fondateur_groupe = Some(id);
                    if let Some(entree) = self.genomes_depart.get_mut(rang) {
                        entree.1 = Some(id);
                    }
                }
            }
        }
    }

    fn ajouter_creature(
        &mut self,
        position: Vec2,
        orientation: f32,
        genome: Genome,
        hasard: bool,
        origine: OrigineCreature,
    ) -> bool {
        self.ajouter_creature_avec_fondateur(position, orientation, genome, hasard, origine, None)
            .is_some()
    }

    fn ajouter_creature_avec_fondateur(
        &mut self,
        position: Vec2,
        orientation: f32,
        genome: Genome,
        hasard: bool,
        origine: OrigineCreature,
        fondateur: Option<Identifiant>,
    ) -> Option<Identifiant> {
        let c = &self.config.creatures;
        let cout = Energie::depuis_unites(c.energie_initiale) + genome.energie_corps(c);
        if self.reservoir < cout {
            return None;
        }
        let id = self.nouvel_identifiant();
        let cout_cerveau = self.prix_cerveau(&genome);
        let mut creature = Creature::depuis_genome_complet_v2(
            id,
            position,
            orientation,
            genome,
            hasard,
            &self.config.creatures,
            &self.config.predation,
            &self.config.vie_interieure,
            &self.config.social,
            &self.config.niche,
            &self.config.culture,
            &self.config.memoire_sociale,
            &self.config.outils,
            &self.config.memoire_rapide,
            &self.config.objets_physiques,
            rng::deriver(self.config.graine, id),
        )
        .expect("génome validé avant la création de la créature");
        creature.origine = origine;
        if let Some(f) = fondateur {
            creature.fondateur = f;
        }
        creature.cout_cerveau = cout_cerveau;
        self.reservoir -= creature.energie_totale();
        self.inscrire(creature);
        Some(id)
    }

    /// Où se trouve le corps mobile d'identifiant `id`.
    fn place(&self, id: Identifiant) -> Place {
        if let Ok(rang) = self.creatures.binary_search_by_key(&id, |c| c.id) {
            return Place::Creature(rang);
        }
        let rang = self
            .billes
            .binary_search_by_key(&id, |b| b.id)
            .expect("corps mobile présent dans la grille");
        Place::Bille(rang)
    }

    fn corps_a(&self, place: Place) -> &CorpsPhysique {
        match place {
            Place::Creature(rang) => &self.creatures[rang].corps,
            Place::Bille(rang) => &self.billes[rang].corps,
        }
    }

    /// Deux corps mobiles distincts, modifiables en même temps.
    fn deux_corps_mut(&mut self, a: Place, b: Place) -> (&mut CorpsPhysique, &mut CorpsPhysique) {
        match (a, b) {
            (Place::Creature(i), Place::Creature(j)) => {
                let (x, y) = deux_elements_mut(&mut self.creatures, i, j);
                (&mut x.corps, &mut y.corps)
            }
            (Place::Bille(i), Place::Bille(j)) => {
                let (x, y) = deux_elements_mut(&mut self.billes, i, j);
                (&mut x.corps, &mut y.corps)
            }
            (Place::Creature(i), Place::Bille(j)) => {
                (&mut self.creatures[i].corps, &mut self.billes[j].corps)
            }
            (Place::Bille(i), Place::Creature(j)) => {
                (&mut self.billes[i].corps, &mut self.creatures[j].corps)
            }
        }
    }

    /// Le réservoir contient-il assez d'énergie pour une granule ?
    fn reservoir_permet_une_granule(&self) -> bool {
        self.reservoir >= self.energie_par_granule
    }

    /// Rang de la granule `id` dans le `Vec` (encore présente, non marquée).
    fn rang_granule(&self, id: Identifiant) -> Option<usize> {
        let rang = self.granules.binary_search_by_key(&id, |g| g.id).ok()?;
        (!self.granules[rang].retiree).then_some(rang)
    }

    /// Marque la granule de rang `rang` pour retrait : elle sort tout de
    /// suite de la grille (personne ne peut plus la voir ni la manger) et
    /// du décompte des granules. Renvoie son énergie, que l'appelant doit
    /// transférer (au réservoir ou à une créature). Le `Vec` sera compacté
    /// en fin de pas.
    fn marquer_granule_retiree(&mut self, rang: usize) -> Energie {
        let granule = &mut self.granules[rang];
        debug_assert!(!granule.retiree, "granule retirée deux fois");
        granule.retiree = true;
        let (id, energie) = (granule.id, granule.energie);
        self.grille_granules.retirer(id, granule.position);
        self.granules_vue_sale = true;
        self.energie_granules -= energie;
        self.retraits_en_attente = true;
        self.noter(|| Evenement::RetraitGranule { id });
        energie
    }

    /// Tire une position libre (à `rayon_granule` des murs, sans chevaucher
    /// une autre granule) et y crée une granule, dont l'énergie est prise
    /// dans le réservoir. Jusqu'à 1 + 10 tirages ; renvoie `false` si aucun
    /// n'a abouti. L'appelant vérifie d'abord que le réservoir suffit.
    fn placer_granule(&mut self, origine: OrigineGranule) -> bool {
        // Niveau 2 : germination locale par graine autour d'une plante vivante
        // (uniquement les plantes non toxiques ou avec probabilité réduite si
        // toxique, pour empêcher les baies toxiques non mangées de monopoliser
        // le budget d'énergie).
        if self.config.flore.actif
            && self.config.flore.flore_evolutive
            && origine == OrigineGranule::Repousse
            && !self.granules.is_empty()
            && self.generateur.random::<f32>() < self.config.flore.part_graines_locales
        {
            let n_g = self.granules.len();
            let idx = self.generateur.random_range(0..n_g);
            let mere = &self.granules[idx];
            let mere_toxique = self.espece_est_toxique(mere.espece);
            if !mere.retiree
                && mere.origine != OrigineGranule::Carcasse
                && (!mere_toxique || self.generateur.random::<f32>() < 0.15)
            {
                let (centre_mere, espece_mere) = (mere.position, mere.espece);
                if let Some(pos) = self.place_dans_disque(centre_mere, RAYON_GRAINE_LOCALE) {
                    let terrain_ok = self.terrain.as_ref().is_none_or(|t| {
                        t.granule_autorisee(pos)
                            && (t.fertilite(pos) >= 1.0
                                || self.generateur.random::<f32>() <= t.fertilite(pos))
                    });
                    let sol_ok = self.sol_vivant.as_ref().is_none_or(|sol| {
                        let f = sol.fertilite_en(pos, self.config.largeur, self.config.hauteur);
                        f >= 1.0 || self.generateur.random::<f32>() <= f
                    });
                    if terrain_ok && sol_ok {
                        let facteur = self.facteur_energie_espece(espece_mere);
                        let e_cible =
                            Energie::depuis_unites(self.config.energie_par_granule * facteur);
                        let (esp, energie) = if self.reservoir >= e_cible {
                            (espece_mere, e_cible)
                        } else {
                            (0, self.energie_par_granule)
                        };
                        self.reservoir -= energie;
                        self.creer_granule_complete(pos, origine, esp, energie);
                        if esp > 0
                            && self.generateur.random::<f32>()
                                < self.config.flore.proba_mutation_flore
                            && let Some(fd) = &mut self.flore_dynamique
                        {
                            fd.muter_espece(esp, &mut self.generateur);
                        }
                        return true;
                    }
                }
            }
        }

        let r = self.config.rayon_granule;
        for _ in 0..=NOUVEAUX_TIRAGES_GRANULE {
            let position = self.position_de_granule_au_hasard(r);
            if let Some(terrain) = &self.terrain {
                if !terrain.granule_autorisee(position) {
                    continue;
                }
                let fert = terrain.fertilite(position);
                if fert < 1.0 && self.generateur.random::<f32>() > fert {
                    continue;
                }
            }
            if let Some(sol) = &self.sol_vivant {
                let fert_sol = sol.fertilite_en(position, self.config.largeur, self.config.hauteur);
                if fert_sol < 1.0 && self.generateur.random::<f32>() > fert_sol {
                    continue;
                }
            }
            if self.position_libre_pour_granule(position) {
                if self.config.flore.actif {
                    let u: f32 = self.generateur.random();
                    let (espece, energie) = if let Some(fd) = &self.flore_dynamique {
                        let part_speciales = (self.config.flore.part_fruits
                            + self.config.flore.part_toxiques)
                            .clamp(0.0, 1.0);
                        if u < part_speciales {
                            let esp = fd.tirer_espece_speciale(&mut self.generateur);
                            let e_cible = Energie::depuis_unites(
                                self.config.energie_par_granule * fd.facteur_energie(esp),
                            );
                            if self.reservoir >= e_cible {
                                (esp, e_cible)
                            } else {
                                (0, self.energie_par_granule)
                            }
                        } else {
                            (0, self.energie_par_granule)
                        }
                    } else {
                        let flore = &self.config.flore;
                        if u < flore.part_fruits {
                            let e_fruit = Energie::depuis_unites(
                                self.config.energie_par_granule * flore.facteur_energie_fruit,
                            );
                            if self.reservoir >= e_fruit {
                                (flore.espece_fruit, e_fruit)
                            } else {
                                (0, self.energie_par_granule)
                            }
                        } else if u < flore.part_fruits + flore.part_toxiques {
                            (flore.espece_toxique, self.energie_par_granule)
                        } else {
                            (0, self.energie_par_granule)
                        }
                    };
                    self.reservoir -= energie;
                    self.creer_granule_complete(position, origine, espece, energie);
                } else {
                    self.reservoir -= self.energie_par_granule;
                    self.creer_granule(position, origine);
                }
                return true;
            }
        }
        false
    }

    /// Tire une position libre pour une granule de carcasse, uniformément
    /// dans un disque, avec les mêmes règles qu'à la repousse (à
    /// `rayon_granule` des murs, sans chevauchement ; 1 + 10 tirages).
    fn place_dans_disque(&mut self, centre: Vec2, rayon_disque: f32) -> Option<Vec2> {
        let r = self.config.rayon_granule;
        let (largeur, hauteur) = (self.config.largeur, self.config.hauteur);
        for _ in 0..=NOUVEAUX_TIRAGES_GRANULE {
            // La racine carrée rend le tirage uniforme sur la surface du disque.
            let distance = rayon_disque * self.generateur.random::<f32>().sqrt();
            let angle = self.generateur.random::<f32>() * TAU;
            let position = centre + Vec2::depuis_angle(angle) * distance;
            let dans_le_monde = position.x >= r
                && position.x <= largeur - r
                && position.y >= r
                && position.y <= hauteur - r;
            if dans_le_monde && self.position_libre_pour_granule(position) {
                return Some(position);
            }
        }
        None
    }

    /// Aucune granule présente ne chevauche une granule placée en
    /// `position`, et celle-ci ne touche aucun obstacle.
    fn position_libre_pour_granule(&mut self, position: Vec2) -> bool {
        if self.touche_un_obstacle_pour(position, self.config.rayon_granule, 0.5) {
            return false;
        }
        self.grille_granules.voisins_dans(
            position,
            self.config.rayon_granule,
            &mut self.tampon_voisins,
        );
        self.tampon_voisins.is_empty()
    }

    /// Crée une granule d'`energie_par_granule` en `position`. L'énergie doit
    /// déjà avoir été retirée de son compartiment d'origine par l'appelant.
    fn creer_granule(&mut self, position: Vec2, origine: OrigineGranule) {
        self.creer_granule_complete(position, origine, 0, self.energie_par_granule);
    }

    fn creer_granule_complete(
        &mut self,
        position: Vec2,
        origine: OrigineGranule,
        espece: u8,
        energie: Energie,
    ) {
        let id = self.nouvel_identifiant();
        self.granules.push(Granule {
            id,
            position,
            energie,
            origine,
            espece,
            age: 0,
            retiree: false,
        });
        self.grille_granules
            .inserer(id, position, self.config.rayon_granule);
        self.granules_vue_sale = true;
        self.energie_granules += energie;
        self.noter(|| Evenement::ApparitionGranule {
            id,
            position,
            energie,
            origine,
        });
    }

    /// 11 bis. Pourrissement des carcasses (étape 5c) : les granules de
    ///     carcasse vieillissent à chaque pas et disparaissent quand elles
    ///     atteignent `predation.duree_carcasse`, en rendant leur énergie au
    ///     réservoir (cycle fermé).
    fn pourrir_carcasses(&mut self, dt: f32) {
        let duree = self.config.predation.duree_carcasse;
        let pourrir_fruits = self.config.ecologie.actif
            && self.config.ecologie.niche_omnivore
            && self.config.flore.actif;
        let conservation_nid_pas = if self.config.niche.actif
            && !self.nids.is_empty()
            && self.config.niche.facteur_conservation_nid > 0.0
        {
            (1.0 / self.config.niche.facteur_conservation_nid)
                .round()
                .max(1.0) as u64
        } else {
            1
        };
        for rang in 0..self.granules.len() {
            if self.granules[rang].retiree {
                continue;
            }
            let est_carcasse = self.granules[rang].origine == OrigineGranule::Carcasse;
            let est_fruit_perissable = pourrir_fruits
                && !est_carcasse
                && self.config.flore.est_fruit(self.granules[rang].espece);
            if !est_carcasse && !est_fruit_perissable {
                continue;
            }
            if conservation_nid_pas > 1 && !self.nombre_de_pas.is_multiple_of(conservation_nid_pas)
            {
                let pos_g = self.granules[rang].position;
                let dans_nid = self.nids.iter().any(|n| {
                    n.energie_structure > Energie::ZERO && (n.position - pos_g).norme() < n.rayon
                });
                if dans_nid {
                    continue;
                }
            }
            self.granules[rang].age += 1;
            if self.granules[rang].age as f32 * dt >= duree {
                let energie = self.marquer_granule_retiree(rang);
                self.reservoir += energie;
            }
        }
    }

    /// Crée une bille d'essai immobile, à une position tirée au hasard.
    fn ajouter_bille(&mut self) {
        let id = self.nouvel_identifiant();
        let position = self.position_de_corps_au_hasard(RAYON_BILLE);
        self.billes.push(BilleEssai {
            id,
            corps: CorpsPhysique::new(position, MASSE_BILLE, RAYON_BILLE),
            generateur: rng::deriver(self.config.graine, id),
        });
        self.grille_corps_a_jour = false;
    }

    /// Marque l'îlot d'origine de toutes les créatures vivantes (utilisé à
    /// l'initialisation d'un archipel).
    pub fn definir_ilot_origine_tous(&mut self, code: u16) {
        for creature in &mut self.creatures {
            creature.ilot_origine = code;
        }
    }

    /// Exporte une créature vivante par son identifiant dans le format autonome
    /// versionné (migrations et import/export manuel).
    pub fn exporter_creature(&self, id: Identifiant, nom_ilot: &str) -> Option<CreatureExportee> {
        let rang = self.creatures.binary_search_by_key(&id, |c| c.id).ok()?;
        let creature = &self.creatures[rang];
        if creature.morte {
            return None;
        }
        Some(CreatureExportee::depuis_creature(
            creature,
            nom_ilot.to_string(),
        ))
    }

    /// Extrait une créature vivante précise (capture / transfert manuel entre
    /// îlots, étape 8a). La créature quitte ce monde en emportant son énergie
    /// exacte (`energie + energie_corps`), sans toucher au réservoir. Renvoie
    /// son paquet autonome ainsi que sa pose d'origine (pour annulation sûre).
    pub(crate) fn extraire_creature_par_id(
        &mut self,
        id: Identifiant,
        nom_ilot: &str,
        cooldown_pas: u32,
    ) -> Option<(CreatureExportee, Vec2, f32, Vec2)> {
        let rang = self.creatures.binary_search_by_key(&id, |c| c.id).ok()?;
        let creature = &mut self.creatures[rang];
        if creature.morte {
            return None;
        }
        let pos = creature.corps.position;
        let orientation = creature.corps.orientation;
        let vitesse = creature.corps.vitesse;
        let mut export = CreatureExportee::depuis_creature(creature, nom_ilot.to_string());
        export.cooldown_migration = cooldown_pas;
        let obj_lache = creature.objet_porte.take();
        creature.morte = true;
        if let Some(id_obj) = obj_lache
            && let Some(obj) = self.objets.iter_mut().find(|o| o.id == id_obj)
        {
            obj.porteur = None;
            obj.position = pos;
        }
        self.morts_en_attente = true;
        self.compacter();
        Some((export, pos, orientation, vitesse))
    }

    /// Position aléatoire libre d'obstacle pour un corps de ce rayon (usage
    /// interne pour les transferts manuels).
    pub(crate) fn position_libre_au_hasard(&mut self, rayon: f32) -> Vec2 {
        self.position_de_corps_au_hasard(rayon)
    }

    /// Importe manuellement une créature depuis son format autonome.
    ///
    /// L'énergie (`energie_initiale + energie_corps`) est prélevée dans le
    /// `reservoir` tampon de ce monde, pour préserver son cycle fermé sans
    /// affamer les créatures déjà vivantes. Échoue proprement si le génome est
    /// invalide, si la population maximale est atteinte ou si le réservoir est
    /// insuffisant.
    pub fn importer_creature_manuelle(
        &mut self,
        export: &CreatureExportee,
    ) -> Result<Identifiant, String> {
        export.valider()?;
        if self.config.evolution.actif
            && self.creatures.len() >= self.config.evolution.population_max as usize
        {
            return Err("population maximale atteinte dans cet îlot".to_string());
        }
        let c = &self.config.creatures;
        let cout = Energie::depuis_unites(c.energie_initiale) + export.genome.energie_corps(c);
        if self.reservoir < cout {
            return Err(format!(
                "réservoir tampon insuffisant ({:.1} disponible, {:.1} requis)",
                self.reservoir.en_unites(),
                cout.en_unites()
            ));
        }
        let position =
            self.position_de_corps_au_hasard_pour(export.genome.rayon, export.genome.aquatique);
        let id = self.nouvel_identifiant();
        let cout_cerveau = self.prix_cerveau(&export.genome);
        let mut creature = Creature::depuis_genome_complet_v2(
            id,
            position,
            export.orientation,
            export.genome.clone(),
            false,
            &self.config.creatures,
            &self.config.predation,
            &self.config.vie_interieure,
            &self.config.social,
            &self.config.niche,
            &self.config.culture,
            &self.config.memoire_sociale,
            &self.config.outils,
            &self.config.memoire_rapide,
            &self.config.objets_physiques,
            rng::deriver(self.config.graine, id),
        )
        .map_err(|e| format!("génome invalide : {e}"))?;
        if self.config.vie_interieure.actif
            && let Some(etats) = &export.etats_internes
            && etats.len() >= 3
        {
            creature.faim = etats[0].clamp(0.0, 1.0);
            creature.peur = etats[1].clamp(0.0, 1.0);
            creature.fatigue = etats[2].clamp(0.0, 1.0);
        }
        if self.config.vie_interieure.memoire_recurrente
            && let Some(caches) = &export.etats_caches
            && caches.len() == creature.etats_caches.len()
        {
            for (dst, &src) in creature.etats_caches.iter_mut().zip(caches) {
                *dst = src.clamp(-1.0, 1.0);
            }
        }
        if let Some(delta) = &export.memoire_delta
            && let Some(mem) = crate::flore::MemoireDelta::depuis_tranche(delta)
        {
            creature.memoire_delta = mem;
        }
        creature.origine = OrigineCreature::Depart;
        creature.generation = export.generation;
        if export.fondateur != 0 {
            creature.fondateur = export.fondateur;
        }
        creature.ilot_origine = export.code_ilot_origine;
        creature.cout_cerveau = cout_cerveau;
        self.reservoir -= creature.energie_totale();
        self.inscrire(creature);
        Ok(id)
    }

    /// Extrait les créatures vivantes prêtes à migrer (sans cooldown) qui se
    /// trouvent dans la bande frontière d'une règle active et s'orientent vers
    /// l'extérieur. Les migrants emportent leur énergie exacte hors du monde.
    pub(crate) fn extraire_migrants(
        &mut self,
        nom_ilot: &str,
        regles: &mut [RegleSortie],
        cooldown_pas: u32,
    ) -> Vec<MigrantExtrait> {
        const MARGE_BANDE: f32 = 2.0;
        let largeur = self.config.largeur;
        let hauteur = self.config.hauteur;
        let mut extraits = Vec::new();

        for creature in &mut self.creatures {
            if creature.morte || creature.cooldown_migration > 0 {
                continue;
            }
            let pos = creature.corps.position;
            let vel = creature.corps.vitesse;
            let dir = Vec2::depuis_angle(creature.corps.orientation);
            let bande = creature.corps.rayon + MARGE_BANDE;

            let mut choix: Option<(usize, f32)> = None;
            for regle in regles.iter_mut() {
                if regle.debit_restant == 0 {
                    continue;
                }
                let dans_bord = match regle.bord {
                    Bord::Nord => {
                        pos.y >= hauteur - bande && (dir.y > 0.0 || vel.y > 0.0) && {
                            let t = (pos.x / largeur).clamp(0.0, 1.0);
                            t >= regle.t_min && t <= regle.t_max
                        }
                    }
                    Bord::Sud => {
                        pos.y <= bande && (dir.y < 0.0 || vel.y < 0.0) && {
                            let t = (pos.x / largeur).clamp(0.0, 1.0);
                            t >= regle.t_min && t <= regle.t_max
                        }
                    }
                    Bord::Est => {
                        pos.x >= largeur - bande && (dir.x > 0.0 || vel.x > 0.0) && {
                            let t = (pos.y / hauteur).clamp(0.0, 1.0);
                            t >= regle.t_min && t <= regle.t_max
                        }
                    }
                    Bord::Ouest => {
                        pos.x <= bande && (dir.x < 0.0 || vel.x < 0.0) && {
                            let t = (pos.y / hauteur).clamp(0.0, 1.0);
                            t >= regle.t_min && t <= regle.t_max
                        }
                    }
                };
                if dans_bord {
                    let t = match regle.bord {
                        Bord::Nord | Bord::Sud => (pos.x / largeur).clamp(0.0, 1.0),
                        Bord::Est | Bord::Ouest => (pos.y / hauteur).clamp(0.0, 1.0),
                    };
                    regle.debit_restant -= 1;
                    choix = Some((regle.rang_lien, t));
                    break;
                }
            }

            if let Some((rang_lien, t)) = choix {
                let mut migrant = CreatureExportee::depuis_creature(creature, nom_ilot.to_string());
                migrant.cooldown_migration = cooldown_pas;
                if let Some(id_obj) = creature.objet_porte.take()
                    && let Some(obj) = self.objets.iter_mut().find(|o| o.id == id_obj)
                {
                    obj.porteur = None;
                    obj.position = pos;
                }
                if let Some(id_obj) = creature.objet_physique_porte.take()
                    && let Some(obj) = self.objets_physiques.iter_mut().find(|o| o.id == id_obj)
                {
                    obj.porteur = None;
                    obj.position = pos;
                }
                creature.morte = true;
                self.morts_en_attente = true;
                extraits.push(MigrantExtrait {
                    rang_lien,
                    t,
                    migrant,
                });
            }
        }

        if !extraits.is_empty() {
            self.compacter();
        }
        extraits
    }

    /// Accueille un migrant naturel depuis une file de passage. Le migrant
    /// apporte son énergie exacte (`energie + energie_corps`) sans toucher au
    /// réservoir. Renvoie `Err(Box<migrant>)` si l'îlot est déjà à
    /// `population_max`.
    pub(crate) fn accueillir_migrant(
        &mut self,
        migrant: CreatureExportee,
        position: Vec2,
        orientation: f32,
        vitesse: Vec2,
    ) -> Result<Identifiant, Box<CreatureExportee>> {
        if self.config.evolution.actif
            && self.creatures.len() >= self.config.evolution.population_max as usize
        {
            return Err(Box::new(migrant));
        }
        let pos_effective = if self.touche_un_obstacle_pour(
            position,
            migrant.genome.rayon,
            migrant.genome.aquatique,
        ) {
            self.position_de_corps_au_hasard_pour(migrant.genome.rayon, migrant.genome.aquatique)
        } else {
            position
        };
        let id = self.nouvel_identifiant();
        let cout_cerveau = self.prix_cerveau(&migrant.genome);
        let Ok(mut creature) = Creature::depuis_genome_complet_v2(
            id,
            pos_effective,
            orientation,
            migrant.genome.clone(),
            false,
            &self.config.creatures,
            &self.config.predation,
            &self.config.vie_interieure,
            &self.config.social,
            &self.config.niche,
            &self.config.culture,
            &self.config.memoire_sociale,
            &self.config.outils,
            &self.config.memoire_rapide,
            &self.config.objets_physiques,
            rng::deriver(self.config.graine, id),
        ) else {
            return Err(Box::new(migrant));
        };
        if self.config.vie_interieure.actif
            && let Some(etats) = &migrant.etats_internes
            && etats.len() >= 3
        {
            creature.faim = etats[0].clamp(0.0, 1.0);
            creature.peur = etats[1].clamp(0.0, 1.0);
            creature.fatigue = etats[2].clamp(0.0, 1.0);
        }
        if self.config.vie_interieure.memoire_recurrente
            && let Some(caches) = &migrant.etats_caches
            && caches.len() == creature.etats_caches.len()
        {
            for (dst, &src) in creature.etats_caches.iter_mut().zip(caches) {
                *dst = src.clamp(-1.0, 1.0);
            }
        }
        if let Some(delta) = &migrant.memoire_delta
            && let Some(mem) = crate::flore::MemoireDelta::depuis_tranche(delta)
        {
            creature.memoire_delta = mem;
        }
        creature.origine = OrigineCreature::Depart;
        creature.generation = migrant.generation;
        creature.age = migrant.age;
        creature.fondateur = if migrant.fondateur != 0 {
            migrant.fondateur
        } else {
            id
        };
        creature.ilot_origine = migrant.code_ilot_origine;
        creature.cooldown_migration = migrant.cooldown_migration;
        creature.cout_cerveau = cout_cerveau;
        creature.energie = Energie(migrant.energie_milliemes);
        creature.energie_corps = Energie(migrant.energie_corps_milliemes);
        creature.energie_transportee = Energie(migrant.energie_transportee_milliemes);
        creature.corps.vitesse = vitesse;
        if self.config.croissance.active() {
            let facteur = self
                .config
                .croissance
                .facteur(migrant.age as f32 * self.config.pas_de_temps);
            if facteur < 1.0 {
                creature.prendre_taille(facteur);
                creature.en_croissance = true;
            }
        }
        self.inscrire(creature);
        Ok(id)
    }
}

/// Inversion exacte de la fonction de répartition d'une densité linéaire
/// `1 + w × (1 − 2t)` sur `[0 ; 1]`, pour `w ∈ [−1 ; 1]`.
fn inverser_gradient_signe(w: f32, u: f32) -> f32 {
    if w >= 0.0 {
        let un_plus_w = 1.0 + w;
        let disc = (un_plus_w * un_plus_w - 4.0 * w * u).max(0.0);
        (2.0 * u / (un_plus_w + disc.sqrt())).clamp(0.0, 1.0)
    } else {
        1.0 - inverser_gradient_signe(-w, 1.0 - u)
    }
}

/// Emplacement d'un corps mobile : rang dans la liste des créatures ou
/// dans celle des billes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Creature(usize),
    Bille(usize),
}

/// Deux éléments distincts d'une liste, modifiables en même temps.
fn deux_elements_mut<T>(liste: &mut [T], i: usize, j: usize) -> (&mut T, &mut T) {
    assert_ne!(i, j, "un corps ne se heurte pas lui-même");
    if i < j {
        let (avant, apres) = liste.split_at_mut(j);
        (&mut avant[i], &mut apres[0])
    } else {
        let (avant, apres) = liste.split_at_mut(i);
        (&mut apres[0], &mut avant[j])
    }
}

/// Ce qu'un œil sait d'une autre créature (prédation) : copie prise au
/// début de la perception, indexée comme `creatures`.
#[derive(Debug, Clone, Copy)]
struct Apercu {
    id: Identifiant,
    rayon: f32,
    /// Munie d'une mâchoire.
    arme: bool,
    /// Fondateur de sa lignée (reconnaître les siens).
    lignee: Identifiant,
    /// Classe du génome (herbivore, omnivore, carnivore).
    classe: Classe,
    /// Intensité du cri courant (`[0 ; 1]`, étape 8b.3b).
    cri: f32,
    /// Facteur de visibilité résiduelle lié au camouflage (`[0,05 ; 1]`, étape 10b).
    facteur_visibilite: f32,
}

/// Créature émettant un cri acoustique audible à distance (étape 8b.3b).
#[derive(Debug, Clone, Copy)]
struct Crieur {
    id: Identifiant,
    position: Vec2,
    cri: f32,
    classe: Classe,
}

/// Ajoute à l'empreinte tous les gènes d'un génome.
fn ecrire_genome(e: &mut Empreinte, g: &Genome) {
    e.ecrire_f32(g.rayon);
    e.ecrire_u64(g.paires_yeux.len() as u64);
    for p in &g.paires_yeux {
        e.ecrire_u64(u64::from(p.id));
        e.ecrire_f32(p.angle);
        e.ecrire_f32(p.demi_angle);
        e.ecrire_f32(p.portee);
    }
    e.ecrire_u64(u64::from(g.paire_deplaceurs.id));
    e.ecrire_f32(g.paire_deplaceurs.force);
    for biais in g.biais_sorties {
        e.ecrire_f32(biais);
    }
    e.ecrire_u64(g.neurones_caches.len() as u64);
    for n in &g.neurones_caches {
        e.ecrire_u64(u64::from(n.id));
        e.ecrire_f32(n.biais);
    }
    e.ecrire_u64(g.cables.len() as u64);
    for c in &g.cables {
        ecrire_ref_neurone(e, c.source);
        ecrire_ref_neurone(e, c.cible);
        e.ecrire_f32(c.poids);
        e.ecrire_u64(u64::from(c.actif));
    }
    e.ecrire_u64(u64::from(g.prochain_id));
}

/// Ajoute à l'empreinte une référence de neurone (sorte, puis champs).
fn ecrire_ref_neurone(e: &mut Empreinte, r: RefNeurone) {
    let cote = |c: Cote| u64::from(c == Cote::Droite);
    match r {
        RefNeurone::Entree {
            paire,
            cote: c,
            canal,
        } => {
            for valeur in [0, u64::from(paire), cote(c), u64::from(canal)] {
                e.ecrire_u64(valeur);
            }
        }
        RefNeurone::Sortie { cote: c } => {
            e.ecrire_u64(1);
            e.ecrire_u64(cote(c));
        }
        RefNeurone::Cache { id } => {
            e.ecrire_u64(2);
            e.ecrire_u64(u64::from(id));
        }
        RefNeurone::Interne { etat } => {
            e.ecrire_u64(3);
            e.ecrire_u64(etat.rang() as u64);
        }
        RefNeurone::Cri => {
            e.ecrire_u64(4);
        }
        RefNeurone::Niche => {
            e.ecrire_u64(5);
        }
        RefNeurone::SignalA => {
            e.ecrire_u64(6);
        }
        RefNeurone::SignalB => {
            e.ecrire_u64(7);
        }
        RefNeurone::ActionOutil => {
            e.ecrire_u64(8);
        }
        RefNeurone::MemoirePorte => {
            e.ecrire_u64(9);
        }
        RefNeurone::MemoireValEcrire0 => {
            e.ecrire_u64(10);
        }
        RefNeurone::MemoireValEcrire1 => {
            e.ecrire_u64(11);
        }
        RefNeurone::Prehension => {
            e.ecrire_u64(12);
        }
        RefNeurone::Impulsion => {
            e.ecrire_u64(13);
        }
        RefNeurone::Liaison => {
            e.ecrire_u64(14);
        }
        RefNeurone::VocalBande0 => {
            e.ecrire_u64(15);
        }
        RefNeurone::VocalBande1 => {
            e.ecrire_u64(16);
        }
        RefNeurone::VocalBande2 => {
            e.ecrire_u64(17);
        }
    }
}

/// Ajoute à l'empreinte tous les champs d'un corps physique.
fn ecrire_corps(e: &mut Empreinte, c: &CorpsPhysique) {
    for valeur in [
        c.position.x,
        c.position.y,
        c.vitesse.x,
        c.vitesse.y,
        c.orientation,
        c.vitesse_angulaire,
        c.masse,
        c.rayon,
    ] {
        e.ecrire_f32(valeur);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monde(config: ConfigMonde) -> Monde {
        Monde::nouveau(config).expect("configuration valide")
    }

    #[test]
    fn un_monde_neuf_n_a_fait_aucun_pas() {
        assert_eq!(monde(ConfigMonde::default()).nombre_de_pas(), 0);
    }

    #[test]
    fn mille_pas_donnent_mille() {
        let mut m = monde(ConfigMonde::default());
        for _ in 0..1000 {
            m.pas();
        }
        assert_eq!(m.nombre_de_pas(), 1000);
    }

    #[test]
    fn une_configuration_invalide_est_refusee() {
        let config = ConfigMonde {
            largeur: -1.0,
            ..ConfigMonde::default()
        };
        assert!(Monde::nouveau(config).is_err());
    }

    #[test]
    fn le_demarrage_pose_les_granules_initiales_dans_la_limite_du_budget() {
        let m = monde(ConfigMonde::default());
        assert_eq!(m.granules().len(), 200);
        assert_eq!(m.statistiques().energie_granules, 2000.0);
        assert_eq!(m.reservoir(), Energie::depuis_unites(8000.0));

        // Budget de 55 : seulement 5 granules de 10.
        let m = monde(ConfigMonde {
            energie_totale_max: 55.0,
            ..ConfigMonde::default()
        });
        assert_eq!(m.granules().len(), 5);
    }

    #[test]
    fn les_identifiants_commencent_a_un_et_croissent() {
        let m = monde(ConfigMonde {
            granules_initiales: 3,
            billes_essai: 2,
            ..ConfigMonde::default()
        });
        let ids: Vec<_> = m
            .granules()
            .iter()
            .map(|g| g.id)
            .chain(m.billes().iter().map(|b| b.id))
            .collect();
        assert_eq!(ids, vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn les_granules_ne_se_chevauchent_pas_et_restent_loin_des_murs() {
        let mut m = monde(ConfigMonde::default());
        for _ in 0..3000 {
            m.pas();
        }
        let r = m.config().rayon_granule;
        let granules = m.granules();
        assert!(granules.len() > 200);
        for (i, a) in granules.iter().enumerate() {
            assert!(a.position.x >= r && a.position.x <= m.config().largeur - r);
            assert!(a.position.y >= r && a.position.y <= m.config().hauteur - r);
            for b in &granules[i + 1..] {
                assert!((a.position - b.position).norme() > 2.0 * r);
            }
        }
    }

    #[test]
    fn l_energie_des_granules_ne_depasse_jamais_le_budget() {
        // Avec la configuration par défaut, le réservoir est vidé vers 160 s
        // simulées : les 100 000 pas couvrent largement ce régime.
        let mut m = monde(ConfigMonde::default());
        let max = Energie::depuis_unites(m.config().energie_totale_max);
        let par_granule = Energie::depuis_unites(m.config().energie_par_granule);
        let mut budget_atteint = false;
        for _ in 0..100_000 {
            m.pas();
            let reelle: Energie = m.granules().iter().map(|g| g.energie).sum();
            assert!(reelle <= max, "énergie {reelle} > budget {max}");
            assert_eq!(
                reelle.en_unites(),
                m.statistiques().energie_granules,
                "total tenu à jour"
            );
            assert!(m.reservoir() >= Energie::ZERO);
            // Conservation exacte, au millième près.
            assert_eq!(m.energie_totale_exacte(), max);
            budget_atteint |= m.reservoir() < par_granule;
        }
        assert!(budget_atteint, "le test doit couvrir le budget plein");
    }

    #[test]
    fn repousse_d_environ_150_granules_en_30_secondes() {
        let mut m = monde(ConfigMonde {
            granules_initiales: 0,
            debit_nourriture: 5.0,
            ..ConfigMonde::default()
        });
        for _ in 0..900 {
            m.pas(); // 900 pas × 1/30 s = 30 s
        }
        let n = m.granules().len();
        assert!((145..=155).contains(&n), "{n} granules après 30 s");
    }

    #[test]
    fn budget_plein_pas_de_rafale_ensuite() {
        // Budget de 3 granules, déjà posées : la repousse est bloquée pendant
        // 10 s, ce qui sans plafond accumulerait 50 granules en attente.
        let mut m = monde(ConfigMonde {
            energie_totale_max: 30.0,
            granules_initiales: 3,
            debit_nourriture: 5.0, // 1/6 de granule par pas
            ..ConfigMonde::default()
        });
        for _ in 0..300 {
            m.pas();
        }
        assert_eq!(m.granules().len(), 3);
        // On libère de la place pour deux granules : une seule renaît
        // aussitôt (l'accumulateur était plafonné à 1), la seconde attend
        // le débit normal (environ 6 pas).
        let ids: Vec<_> = m.granules().iter().take(2).map(|g| g.id).collect();
        for id in ids {
            m.retirer_granule(id);
        }
        m.pas();
        assert_eq!(m.granules().len(), 2);
        for _ in 0..4 {
            m.pas();
        }
        assert_eq!(m.granules().len(), 2, "pas de rafale");
        for _ in 0..5 {
            m.pas();
        }
        assert_eq!(m.granules().len(), 3);
    }

    #[test]
    fn retirer_granule_rend_l_energie_et_vide_la_grille() {
        let mut m = monde(ConfigMonde::default());
        let granule = m.granules()[10].clone();
        let avant = m.statistiques();
        assert!(
            m.granules_proches(granule.position, 0.0)
                .contains(&granule.id)
        );

        assert_eq!(m.retirer_granule(granule.id), Some(granule.energie));

        let apres = m.statistiques();
        assert_eq!(apres.nombre_granules, avant.nombre_granules - 1);
        assert_eq!(
            apres.reservoir,
            avant.reservoir + granule.energie.en_unites()
        );
        assert!(
            !m.granules_proches(granule.position, 0.0)
                .contains(&granule.id)
        );
        assert!(m.granules().iter().all(|g| g.id != granule.id));
        assert_eq!(m.retirer_granule(granule.id), None, "déjà retirée");
    }

    #[test]
    fn retraits_groupes_un_seul_compactage_garde_l_ordre() {
        let mut m = monde(ConfigMonde::default());
        let n = m.granules().len();
        let cibles: Vec<_> = [3, 7, 11]
            .iter()
            .map(|&r| m.granules()[r].clone())
            .collect();
        let total = m.energie_totale_exacte();

        // Pendant le pas : marquées, sorties de la grille, mais encore dans le Vec.
        for g in &cibles {
            let rang = m.rang_granule(g.id).unwrap();
            let energie = m.marquer_granule_retiree(rang);
            m.reservoir += energie;
            assert!(!m.granules_proches(g.position, 0.0).contains(&g.id));
            assert_eq!(m.rang_granule(g.id), None, "plus visible");
        }
        assert_eq!(m.granules().len(), n);
        assert_eq!(m.energie_totale_exacte(), total, "énergie conservée");

        // Fin de pas : une seule passe.
        m.compacter();
        assert_eq!(m.granules().len(), n - 3);
        assert!(m.granules().windows(2).all(|w| w[0].id < w[1].id));
        for g in &cibles {
            assert!(m.granules().iter().all(|x| x.id != g.id));
        }
        assert_eq!(m.energie_totale_exacte(), total);
    }

    #[test]
    fn les_billes_bougent_restent_dans_le_monde_et_ne_se_chevauchent_presque_pas() {
        let mut m = monde(ConfigMonde {
            billes_essai: 200,
            largeur: 60.0,
            hauteur: 60.0,
            ..ConfigMonde::default()
        });
        let depart: Vec<Vec2> = m.billes().iter().map(|b| b.corps.position).collect();
        for _ in 0..600 {
            m.pas();
        }
        let billes = m.billes();
        let ont_bouge = billes
            .iter()
            .zip(&depart)
            .filter(|(b, p)| (b.corps.position - **p).norme() > 0.5)
            .count();
        assert!(ont_bouge > 150, "seulement {ont_bouge} billes ont bougé");
        assert!(m.statistiques().energie_cinetique_billes > 0.0);
        for (i, a) in billes.iter().enumerate() {
            let p = a.corps.position;
            // Les collisions (étape 6) peuvent pousser une bille un peu
            // au-delà d'un mur ; elle est replacée au pas suivant.
            assert!(p.x > -0.5 && p.x < 60.5 && p.y > -0.5 && p.y < 60.5);
            for b in &billes[i + 1..] {
                let d = (a.corps.position - b.corps.position).norme();
                assert!(
                    d > 1.5,
                    "chevauchement important entre {} et {}",
                    a.id,
                    b.id
                );
            }
        }
    }

    #[test]
    fn meme_graine_meme_empreinte_graines_differentes_empreintes_differentes() {
        let config = ConfigMonde {
            billes_essai: 200,
            ..ConfigMonde::default()
        };
        let mut a = monde(config.clone());
        let mut b = monde(config.clone());
        let mut c = monde(ConfigMonde {
            graine: 43,
            ..config
        });
        for _ in 0..10_000 {
            a.pas();
            b.pas();
            c.pas();
        }
        assert_eq!(a.empreinte(), b.empreinte());
        assert_ne!(a.empreinte(), c.empreinte());
    }

    #[test]
    fn l_empreinte_change_quand_l_etat_change() {
        let mut m = monde(ConfigMonde::default());
        let e0 = m.empreinte();
        m.pas();
        assert_ne!(m.empreinte(), e0);
        let e1 = m.empreinte();
        let id = m.granules()[0].id;
        m.retirer_granule(id);
        assert_ne!(m.empreinte(), e1);
    }

    // --- Étape 3 : créatures ---------------------------------------------

    use crate::bilan::BilanFinal;
    use crate::cerveau::Cerveau;
    use crate::config::{ConfigCreatures, ConfigPredation};
    use crate::obstacles::Fourre;
    use std::f32::consts::PI;

    /// Monde sans nourriture ni repousse, pour poser les choses à la main.
    fn monde_vide() -> Monde {
        monde(ConfigMonde {
            granules_initiales: 0,
            debit_nourriture: 0.0,
            ..ConfigMonde::default()
        })
    }

    fn poser_creature(
        m: &mut Monde,
        position: Vec2,
        orientation: f32,
        cerveau: TypeCerveau,
    ) -> Identifiant {
        let genome = Genome::pour_type(cerveau, &m.config.creatures);
        assert!(m.ajouter_creature(
            position,
            orientation,
            genome,
            cerveau == TypeCerveau::Hasard,
            OrigineCreature::Depart
        ));
        m.creatures.last().unwrap().id
    }

    /// Pose une granule en prenant son énergie dans le réservoir.
    fn poser_granule(m: &mut Monde, position: Vec2) -> Identifiant {
        m.reservoir -= m.energie_par_granule;
        m.creer_granule(position, OrigineGranule::Depart);
        m.granules.last().unwrap().id
    }

    fn creature(m: &Monde, id: Identifiant) -> &Creature {
        m.creatures
            .iter()
            .find(|c| c.id == id)
            .expect("créature vivante")
    }

    /// Remplace le cerveau d'une créature par des commandes constantes.
    fn commandes_constantes(m: &mut Monde, id: Identifiant, gauche: f32, droite: f32) {
        let mut cerveau = Cerveau::vide(2, 2);
        cerveau.biais = vec![gauche, droite];
        let c = m.creatures.iter_mut().find(|c| c.id == id).unwrap();
        c.pilote = Pilote::Cerveau(cerveau);
    }

    fn config_creatures(nombre: u32, cerveau: TypeCerveau) -> ConfigMonde {
        ConfigMonde {
            energie_totale_max: 3000.0,
            debit_nourriture: 1.0,
            granules_initiales: 50,
            creatures: ConfigCreatures {
                nombre,
                cerveau,
                ..ConfigCreatures::default()
            },
            ..ConfigMonde::default()
        }
    }

    #[test]
    fn au_demarrage_les_creatures_prennent_leur_energie_dans_le_reservoir() {
        let m = monde(config_creatures(20, TypeCerveau::Braitenberg));
        assert_eq!(m.creatures().len(), 20);
        // Créatures d'abord (ids 1 à 20), puis les granules.
        assert_eq!(m.creatures()[0].id, 1);
        assert_eq!(m.granules()[0].id, 21);
        // 3 000 − 20 × (50 + 20) − 50 × 10 = 1 100.
        assert_eq!(m.reservoir(), Energie::depuis_unites(1100.0));
        assert_eq!(m.energie_totale_exacte(), Energie::depuis_unites(3000.0));

        // Réservoir trop petit : seulement 2 créatures de 70.
        let m = monde(ConfigMonde {
            energie_totale_max: 150.0,
            ..config_creatures(5, TypeCerveau::Braitenberg)
        });
        assert_eq!(m.creatures().len(), 2);
    }

    #[test]
    fn invariant_exact_a_chaque_pas_avec_morts_et_carcasses() {
        // Version courte (20 000 pas, billes comprises) ; la version longue
        // sur config/comparaison.toml est un test de l'atelier.
        let mut m = monde(ConfigMonde {
            billes_essai: 20,
            ..config_creatures(20, TypeCerveau::Hasard)
        });
        let max = Energie::depuis_unites(3000.0);
        for _ in 0..20_000 {
            m.pas();
            assert_eq!(m.energie_totale_exacte(), max, "pas {}", m.nombre_de_pas());
            assert!(m.reservoir() >= Energie::ZERO);
        }
        let s = m.statistiques();
        assert!(s.morts > 0, "au moins une mort");
        assert!(s.granules_de_carcasse > 0, "au moins une carcasse");
        assert!((s.energie_totale - 3000.0).abs() < 1e-9);
    }

    #[test]
    fn perception_dans_le_monde_oeil_gauche_et_oeil_droit() {
        let mut m = monde_vide();
        let id = poser_creature(&mut m, Vec2::new(100.0, 100.0), 0.0, TypeCerveau::Immobile);
        poser_granule(&mut m, Vec2::new(108.0, 104.0)); // devant, à gauche
        m.percevoir();
        let entrees = &creature(&m, id).entrees;
        assert!(
            entrees[0] > entrees[1],
            "gauche {} > droit {}",
            entrees[0],
            entrees[1]
        );
        assert!((0.0..=1.0).contains(&entrees[0]));

        // Granule derrière : rien.
        let mut m = monde_vide();
        let id = poser_creature(&mut m, Vec2::new(100.0, 100.0), 0.0, TypeCerveau::Immobile);
        poser_granule(&mut m, Vec2::new(95.0, 100.0));
        m.percevoir();
        assert_eq!(creature(&m, id).entrees, vec![0.0, 0.0]);
    }

    /// Monde vide avec la prédation active (trois canaux par œil).
    fn monde_vide_predation() -> Monde {
        monde(ConfigMonde {
            granules_initiales: 0,
            debit_nourriture: 0.0,
            predation: ConfigPredation {
                actif: true,
                ..ConfigPredation::default()
            },
            ..ConfigMonde::default()
        })
    }

    /// Pose une créature immobile de rayon `rayon`, avec ou sans mâchoire.
    fn poser_corps(m: &mut Monde, position: Vec2, rayon: f32, arme: bool) -> Identifiant {
        let mut genome = Genome::immobile(&m.config.creatures);
        genome.rayon = rayon;
        genome.machoire = arme.then_some(crate::genome::Machoire { taille: 0.6 });
        assert!(m.ajouter_creature(position, 0.0, genome, false, OrigineCreature::Depart));
        m.creatures.last().unwrap().id
    }

    #[test]
    fn le_canal_danger_voit_une_creature_armee_plus_grosse_et_petite_creature_l_inverse() {
        // Entrées de l'observateur (rayon 1,5, regarde vers +x), pour une
        // autre créature posée droit devant : par œil, nourriture, petite
        // créature, danger.
        let vu = |rayon: f32, arme: bool| {
            let mut m = monde_vide_predation();
            let moi = poser_corps(&mut m, Vec2::new(100.0, 100.0), 1.5, false);
            poser_corps(&mut m, Vec2::new(108.0, 100.0), rayon, arme);
            m.percevoir();
            let e = &creature(&m, moi).entrees;
            assert_eq!(e.len(), 6, "2 yeux × 3 canaux");
            assert_eq!(e[0..3], e[3..6], "symétrique : droit devant");
            assert_eq!(e[0], 0.0, "aucune granule");
            (e[1] > 0.0, e[2] > 0.0)
        };
        // (petite créature, danger)
        assert_eq!(vu(2.0, true), (false, true), "armée et plus grosse");
        assert_eq!(vu(2.0, false), (false, false), "plus grosse, sans arme");
        assert_eq!(vu(1.0, true), (true, false), "armée mais plus petite");
        assert_eq!(vu(1.0, false), (true, false), "plus petite");
        // Rapport de taille 0,8 (choix A) : la même taille n'est ni une
        // proie ni un danger ; 1,2 = 1,5 × 0,8 est encore une proie, et
        // 1,875 (1,5 = 1,875 × 0,8) encore un danger.
        assert_eq!(vu(1.5, true), (false, false), "armée, même taille");
        assert_eq!(vu(1.2, false), (true, false), "à la limite des proies");
        assert_eq!(vu(1.875, true), (false, true), "à la limite des dangers");
    }

    #[test]
    fn une_creature_ne_se_voit_pas_et_derriere_on_ne_voit_rien() {
        let mut m = monde_vide_predation();
        let moi = poser_corps(&mut m, Vec2::new(100.0, 100.0), 1.5, true);
        poser_corps(&mut m, Vec2::new(94.0, 100.0), 1.0, true); // derrière
        m.percevoir();
        assert_eq!(creature(&m, moi).entrees, vec![0.0; 6]);
    }

    /// Donne une mâchoire de taille `taille` et le régime `regime` à la
    /// créature `id` (directement : le phénotype ne change pas ici, seul
    /// compte ce que lit l'étape des morsures).
    fn armer(m: &mut Monde, id: Identifiant, taille: f32, regime: f32) {
        let c = m.creatures.iter_mut().find(|c| c.id == id).unwrap();
        c.genome.machoire = Some(crate::genome::Machoire { taille });
        c.genome.regime = regime;
    }

    fn creature_mut(m: &mut Monde, id: Identifiant) -> &mut Creature {
        m.creatures.iter_mut().find(|c| c.id == id).unwrap()
    }

    #[test]
    fn la_digestion_depend_du_regime_et_le_reste_va_au_reservoir() {
        for (regime, attendu) in [(0.0, 10.0), (0.25, 7.5), (1.0, 0.0)] {
            let mut m = monde_vide_predation();
            let id = poser_corps(&mut m, Vec2::new(100.0, 100.0), 1.5, false);
            creature_mut(&mut m, id).genome.regime = regime;
            // Granule juste devant la bouche (à l'avant du corps).
            poser_granule(&mut m, Vec2::new(101.6, 100.0));
            let (avant, reservoir) = (creature(&m, id).energie, m.reservoir);
            m.repas();
            let gain = creature(&m, id).energie - avant;
            assert_eq!(gain, Energie::depuis_unites(attendu), "régime {regime}");
            assert_eq!(
                m.reservoir - reservoir,
                Energie::depuis_unites(10.0) - gain,
                "le non-assimilé va au réservoir"
            );
        }
    }

    #[test]
    fn une_carcasse_se_digere_aussi_comme_de_la_viande() {
        // Rendement 0,9 : régime 0 → 10 (comme une plante) ; régime 0,5 →
        // 10 × (0,5 + 0,5 × 0,9) = 9,5 ; régime 1 → 9. Sans les charognes,
        // la même carcasse donne 10 × (1 − régime).
        for (charognes, regime, attendu) in [
            (true, 0.0, 10.0),
            (true, 0.5, 9.5),
            (true, 1.0, 9.0),
            (false, 0.5, 5.0),
            (false, 1.0, 0.0),
        ] {
            let mut m = monde_vide_predation();
            m.config.predation.rendement_predation = 0.9;
            m.config.predation.carcasse_comme_viande = charognes;
            let id = poser_corps(&mut m, Vec2::new(100.0, 100.0), 1.5, false);
            creature_mut(&mut m, id).genome.regime = regime;
            m.reservoir -= m.energie_par_granule;
            m.creer_granule(Vec2::new(101.6, 100.0), OrigineGranule::Carcasse);
            let (avant, reservoir) = (creature(&m, id).energie, m.reservoir);
            m.repas();
            let gain = creature(&m, id).energie - avant;
            assert_eq!(
                gain,
                Energie::depuis_unites(attendu),
                "charognes {charognes}, régime {regime}"
            );
            assert_eq!(
                m.reservoir - reservoir,
                Energie::depuis_unites(10.0) - gain,
                "le non-assimilé va au réservoir"
            );
        }
    }

    /// Un mordeur (rayon 1,5, regardant vers +x) en (100, 100) et une
    /// victime de rayon `rayon` en `position`.
    fn face_a_face(rayon: f32, position: Vec2, regime: f32) -> (Monde, Identifiant, Identifiant) {
        let mut m = monde_vide_predation();
        let mordeur = poser_corps(&mut m, Vec2::new(100.0, 100.0), 1.5, true);
        armer(&mut m, mordeur, 0.5, regime);
        let victime = poser_corps(&mut m, position, rayon, false);
        (m, mordeur, victime)
    }

    #[test]
    fn une_morsure_prend_a_la_victime_et_le_mordeur_assimile_selon_son_regime() {
        let dt = 0.0333333;
        // Mâchoire en (101,5 ; 100) ; victime de rayon 1 à 1,1 de là (≤ 1,3).
        let (mut m, mordeur, victime) = face_a_face(1.0, Vec2::new(102.6, 100.0), 1.0);
        let total = m.energie_totale_exacte();
        let (avant_m, avant_v) = (creature(&m, mordeur).energie, creature(&m, victime).energie);
        m.morsures(dt);
        let prise = Energie::depuis_unites(m.config.predation.force_morsure * 0.5 * dt);
        assert_eq!(avant_v - creature(&m, victime).energie, prise);
        assert_eq!(
            creature(&m, mordeur).energie - avant_m,
            prise.part(m.config.predation.rendement_predation),
            "carnivore pur : tout le rendement"
        );
        assert_eq!(m.energie_totale_exacte(), total);
        assert_eq!(m.statistiques_predation().morsures, 1);

        // Un herbivore pur muni d'une mâchoire mord, mais ne gagne rien.
        let (mut m, mordeur, _) = face_a_face(1.0, Vec2::new(102.6, 100.0), 0.0);
        let avant = creature(&m, mordeur).energie;
        m.morsures(dt);
        assert_eq!(creature(&m, mordeur).energie, avant);
        assert_eq!(m.statistiques_predation().morsures, 1);
    }

    #[test]
    fn le_releve_compte_les_proies_mordables_a_portee_de_vue() {
        let mut m = monde_vide_predation();
        let moi = poser_corps(&mut m, Vec2::new(100.0, 100.0), 1.5, true);
        let portee = creature(&m, moi)
            .plan
            .organes_de_type(TypeOrgane::Oeil)
            .map(|o| o.portee)
            .fold(0.0f32, f32::max);
        assert!(portee > 4.0);
        // Deux proies à portée (rayon ≤ 1,2), une trop loin, une trop grosse.
        poser_corps(&mut m, Vec2::new(103.0, 100.0), 1.0, false);
        poser_corps(&mut m, Vec2::new(100.0, 100.0 - portee * 0.9), 1.2, false);
        poser_corps(&mut m, Vec2::new(100.0 + portee * 1.2, 100.0), 1.0, false);
        poser_corps(&mut m, Vec2::new(96.0, 100.0), 1.3, false);
        let releves = m.bilans_vivantes();
        let r = releves.iter().find(|r| r.id == moi).unwrap();
        assert_eq!(r.proies_a_portee, 2);
        assert_eq!(r.fin, Fin::Vivante);
        assert_eq!(r.machoire, 0.6);
    }

    #[test]
    fn pas_de_morsure_par_l_arriere_ni_sur_plus_gros_ni_trop_loin() {
        for (rayon, position, cas) in [
            (1.0, Vec2::new(97.4, 100.0), "par l'arrière"),
            (2.0, Vec2::new(103.6, 100.0), "plus grosse"),
            (1.0, Vec2::new(103.0, 100.0), "trop loin (1,5 > 1,3)"),
        ] {
            let (mut m, _, victime) = face_a_face(rayon, position, 1.0);
            let avant = creature(&m, victime).energie;
            m.morsures(0.0333333);
            assert_eq!(creature(&m, victime).energie, avant, "{cas}");
            assert_eq!(m.statistiques_predation().morsures, 0, "{cas}");
        }
    }

    #[test]
    fn une_victime_mordue_jusqu_a_zero_meurt_tuee_et_son_corps_va_au_mordeur() {
        let (mut m, mordeur, victime) = face_a_face(1.0, Vec2::new(102.6, 100.0), 1.0);
        let total = m.energie_totale_exacte();
        let r = m.config.predation.rendement_predation;
        // La victime n'a presque plus de réserve ; le reste au réservoir.
        let v = creature_mut(&mut m, victime);
        let reste = v.energie - Energie(1);
        v.energie = Energie(1);
        let corps = v.energie_corps;
        m.reservoir += reste;
        let avant = creature(&m, mordeur).energie;
        m.morsures(0.0333333);
        let v = creature(&m, victime);
        assert!(v.morte);
        assert_eq!(v.tuee_par, Some(mordeur));
        assert_eq!(v.energie_corps, Energie::ZERO, "tout absorbé");
        assert_eq!(
            creature(&m, mordeur).energie - avant,
            Energie(1).part(r) + corps.part(r)
        );
        assert_eq!(creature(&m, mordeur).proies_tuees, 1);
        assert_eq!(m.energie_totale_exacte(), total);
        m.morts();
        m.compacter();
        let s = m.statistiques_predation();
        assert_eq!((s.morts_tuees, s.morts_famine), (1, 0));
        assert!(m.granules().is_empty(), "pas de carcasse");
        assert_eq!(m.energie_totale_exacte(), total);
    }

    #[test]
    fn la_morsure_et_la_mort_tuee_passent_dans_le_journal_et_le_rejeu() {
        use crate::rejeu::{EnteteRejeu, ImageRejeu, Rejeu, decoder, encoder};
        let (mut m, mordeur, victime) = face_a_face(1.0, Vec2::new(102.6, 100.0), 1.0);
        let v = creature_mut(&mut m, victime);
        let reste = v.energie - Energie(1);
        v.energie = Energie(1);
        m.reservoir += reste;
        m.activer_journal();
        m.morsures(0.0333333);
        m.morts();
        let evenements = m.prendre_evenements();
        assert_eq!(
            evenements[0],
            Evenement::Morsure {
                mordeur,
                victime,
                energie: Energie(1)
            }
        );
        assert!(evenements.iter().any(|e| matches!(
            e,
            Evenement::Mort { id, tuee_par: Some(t), .. } if *id == victime && *t == mordeur
        )));
        m.compacter();
        // Aller-retour par le format de rejeu.
        let rejeu = Rejeu {
            version: crate::rejeu::VERSION_FORMAT,
            entete: EnteteRejeu::de(&m, String::new(), 1),
            images: vec![ImageRejeu::de(&m, evenements.clone())],
            controles: Vec::new(),
            fin: None,
            avertissement: None,
        };
        let lu = decoder(&encoder(&rejeu)).unwrap();
        assert!(lu.entete.predation);
        assert_eq!(lu.entete.nombre_canaux, 3);
        assert_eq!(lu.images[0].evenements, evenements);
        assert_eq!(lu.images[0].creatures[0].entrees.len(), 6);
    }

    #[test]
    fn la_description_d_une_creature_donne_sa_machoire_son_regime_et_ses_proies() {
        let (mut m, mordeur, _) = face_a_face(1.0, Vec2::new(102.6, 100.0), 0.8);
        creature_mut(&mut m, mordeur).proies_tuees = 4;
        let d = crate::evenements::DescriptionCreature::de(creature(&m, mordeur));
        assert_eq!((d.machoire, d.regime, d.proies_tuees), (0.5, 0.8, 4));
        let mut m = monde_vide_predation();
        let proie = poser_corps(&mut m, Vec2::new(50.0, 50.0), 1.0, false);
        let d = crate::evenements::DescriptionCreature::de(creature(&m, proie));
        assert_eq!((d.machoire, d.regime, d.proies_tuees), (0.0, 0.0, 0));
    }

    #[test]
    fn ce_que_le_mordeur_ne_peut_pas_absorber_devient_une_carcasse() {
        let (mut m, mordeur, victime) = face_a_face(1.0, Vec2::new(102.6, 100.0), 1.0);
        let total = m.energie_totale_exacte();
        let r = m.config.predation.rendement_predation;
        // Le mordeur est presque plein (1 unité de place) ; la victime aussi
        // a une énergie du corps plus grosse, pour faire une carcasse.
        let max = m.energie_max_creature;
        let place = Energie::depuis_unites(1.0);
        let ajout = max - place - creature(&m, mordeur).energie;
        creature_mut(&mut m, mordeur).energie += ajout;
        m.reservoir -= ajout;
        let v = creature_mut(&mut m, victime);
        let reste = v.energie - Energie(1);
        v.energie = Energie(1);
        let gros = Energie::depuis_unites(40.0) - v.energie_corps;
        v.energie_corps += gros;
        m.reservoir += reste - gros;
        m.morsures(0.0333333);
        assert_eq!(creature(&m, mordeur).energie, max);
        // Le rendement de 40, moins la place restée après la morsure.
        let carcasse = creature(&m, victime).energie_corps;
        assert_eq!(
            carcasse,
            Energie::depuis_unites(40.0).part(r) - (place - Energie(1).part(r))
        );
        m.morts();
        m.compacter();
        // Des granules de 10 entières (le reste va au réservoir).
        assert_eq!(m.granules().len() as i64, carcasse.milliemes() / 10_000);
        assert_eq!(m.energie_totale_exacte(), total);
    }

    #[test]
    fn plusieurs_mordeurs_dans_l_ordre_des_identifiants_sans_rien_creer() {
        // Deux mordeurs face à face, la victime entre eux.
        let mut m = monde_vide_predation();
        let a = poser_corps(&mut m, Vec2::new(100.0, 100.0), 1.5, true);
        armer(&mut m, a, 1.0, 1.0);
        let victime = poser_corps(&mut m, Vec2::new(102.6, 100.0), 1.0, false);
        let b = poser_corps(&mut m, Vec2::new(105.2, 100.0), 1.5, true);
        armer(&mut m, b, 1.0, 1.0);
        creature_mut(&mut m, b).corps.orientation = PI; // regarde vers −x
        let total = m.energie_totale_exacte();
        // Assez de réserve pour deux morsures : chacun mord.
        m.morsures(0.0333333);
        assert_eq!(m.statistiques_predation().morsures, 2);
        assert_eq!(m.energie_totale_exacte(), total);
        // Plus qu'un millième : le premier (a, plus petit identifiant) tue,
        // le second ne mord plus une morte.
        let v = creature_mut(&mut m, victime);
        let reste = v.energie - Energie(1);
        v.energie = Energie(1);
        m.reservoir += reste;
        m.morsures(0.0333333);
        assert_eq!(creature(&m, victime).tuee_par, Some(a));
        assert_eq!(m.statistiques_predation().morsures, 3);
        assert_eq!(
            (creature(&m, a).proies_tuees, creature(&m, b).proies_tuees),
            (1, 0)
        );
        assert_eq!(m.energie_totale_exacte(), total);
    }

    #[test]
    fn avec_la_predation_les_yeux_et_la_machoire_coutent() {
        let c = ConfigCreatures::default();
        let mut genome = Genome::braitenberg(&c);
        genome.machoire = Some(crate::genome::Machoire { taille: 0.5 });
        let mut p = ConfigPredation::default();
        // Sans prédation : coûts de l'étape 5a, mâchoire gratuite.
        let sans = genome.phenotype(&c, &p).unwrap();
        assert_eq!(sans.cout_yeux, 2.0 * c.cout_oeil);
        assert_eq!(sans.cout_machoire, 0.0);
        assert_eq!(sans.cerveau.nombre_entrees, 2);
        // Avec : chaque œil coûte 1 + 0,2 × 2 = 1,4 fois plus ; la mâchoire
        // coûte cout_machoire × taille.
        p.actif = true;
        let avec = genome.phenotype(&c, &p).unwrap();
        assert!((avec.cout_yeux - 2.0 * c.cout_oeil * 1.4).abs() < 1e-7);
        assert!((avec.cout_machoire - p.cout_machoire * 0.5).abs() < 1e-7);
        assert_eq!(avec.cerveau.nombre_entrees, 6);
    }

    #[test]
    fn un_genome_qui_utilise_le_canal_danger_est_refuse_sans_predation() {
        let c = ConfigCreatures::default();
        let mut genome = Genome::immobile(&c);
        genome.cables.push(crate::genome::CableGene {
            source: RefNeurone::Entree {
                paire: genome.paires_yeux[0].id,
                cote: Cote::Gauche,
                canal: 2,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 1.0,
            actif: true,
        });
        genome.valider().unwrap();
        let config = ConfigMonde {
            creatures: ConfigCreatures {
                nombre: 3,
                ..c.clone()
            },
            ..ConfigMonde::default()
        };
        let erreur = Monde::nouveau_avec_genome(config.clone(), genome.clone()).unwrap_err();
        assert!(erreur.to_string().contains("sans prédation"), "{erreur}");
        let avec = ConfigMonde {
            predation: ConfigPredation {
                actif: true,
                ..ConfigPredation::default()
            },
            ..config
        };
        assert!(Monde::nouveau_avec_genome(avec, genome).is_ok());
    }

    #[test]
    fn braitenberg_mange_une_granule_devant_a_gauche_en_moins_de_300_pas() {
        let mut m = monde_vide();
        let id = poser_creature(
            &mut m,
            Vec2::new(100.0, 100.0),
            0.0,
            TypeCerveau::Braitenberg,
        );
        let granule = Vec2::new(100.0, 100.0) + Vec2::depuis_angle(0.5) * 10.0;
        poser_granule(&mut m, granule);
        for _ in 0..300 {
            m.pas();
            if creature(&m, id).granules_mangees == 1 {
                assert!(m.granules().is_empty());
                return;
            }
        }
        panic!("la granule n'a pas été mangée en 300 pas");
    }

    #[test]
    fn commandes_egales_trajectoire_droite() {
        let mut m = monde_vide();
        let id = poser_creature(&mut m, Vec2::new(50.0, 100.0), 0.0, TypeCerveau::Immobile);
        commandes_constantes(&mut m, id, 0.5, 0.5);
        for _ in 0..200 {
            m.pas();
        }
        let c = &creature(&m, id).corps;
        assert!(c.position.x > 55.0, "a avancé : {}", c.position.x);
        assert!(
            (c.position.y - 100.0).abs() < 1e-4,
            "tout droit : {}",
            c.position.y
        );
        assert!(c.orientation.abs() < 1e-6);
    }

    #[test]
    fn commande_droite_plus_forte_la_creature_tourne_a_gauche() {
        let mut m = monde_vide();
        let id = poser_creature(&mut m, Vec2::new(100.0, 100.0), 0.0, TypeCerveau::Immobile);
        commandes_constantes(&mut m, id, 0.2, 0.8);
        for _ in 0..10 {
            m.pas();
        }
        let c = &creature(&m, id).corps;
        assert!(
            c.orientation > 0.0 && c.orientation < PI,
            "orientation {}",
            c.orientation
        );
        assert!(c.position.y > 100.0, "dérive vers la gauche");
    }

    #[test]
    fn une_granule_dans_la_bouche_est_mangee_et_transfere_exactement_son_energie() {
        let mut m = monde_vide();
        let id = poser_creature(&mut m, Vec2::new(100.0, 100.0), 0.0, TypeCerveau::Immobile);
        poser_granule(&mut m, Vec2::new(101.5, 100.0)); // sur la bouche
        let avant = creature(&m, id).energie;
        m.pas();
        let c = creature(&m, id);
        assert_eq!(c.granules_mangees, 1);
        assert_eq!(c.energie_mangee, Energie::depuis_unites(10.0));
        // + 10 mangés − 0,02 de dépense (0,6 par seconde × 1/30 s).
        assert_eq!(c.energie, avant + Energie(10_000) - Energie(20));
        assert!(m.granules().is_empty());
        assert!(m.granules_proches(Vec2::new(101.5, 100.0), 1.0).is_empty());
        assert_eq!(m.statistiques().granules_mangees, 1);
    }

    #[test]
    fn une_creature_rassasiee_ne_mange_pas() {
        let mut m = monde_vide();
        let id = poser_creature(&mut m, Vec2::new(100.0, 100.0), 0.0, TypeCerveau::Immobile);
        // Réserve portée à energie_max (prise dans le réservoir).
        let manque = m.energie_max_creature - creature(&m, id).energie;
        m.reservoir -= manque;
        m.creatures[0].energie += manque;
        poser_granule(&mut m, Vec2::new(101.5, 100.0));
        m.pas();
        assert_eq!(creature(&m, id).granules_mangees, 0);
        assert_eq!(m.granules().len(), 1);
    }

    #[test]
    fn deux_creatures_ne_mangent_jamais_la_meme_granule() {
        let mut m = monde_vide();
        // Face à face, bouches au même point (101,5 ; 100).
        let a = poser_creature(&mut m, Vec2::new(100.0, 100.0), 0.0, TypeCerveau::Immobile);
        let b = poser_creature(&mut m, Vec2::new(103.0, 100.0), PI, TypeCerveau::Immobile);
        poser_granule(&mut m, Vec2::new(101.5, 100.0));
        m.pas();
        assert_eq!(
            creature(&m, a).granules_mangees,
            1,
            "la plus petite identité d'abord"
        );
        assert_eq!(creature(&m, b).granules_mangees, 0);
        assert_eq!(m.statistiques().granules_mangees, 1);
        assert_eq!(m.energie_totale_exacte(), Energie::depuis_unites(10_000.0));
    }

    #[test]
    fn une_creature_immobile_affamee_meurt_et_laisse_une_carcasse() {
        let mut m = monde_vide();
        let position = Vec2::new(100.0, 100.0);
        poser_creature(&mut m, position, 0.0, TypeCerveau::Immobile);
        // 50 / (0,5 + 2 × 0,05) = 83,3 s, soit 2 500 pas de 0,02.
        let attendu = 2500;
        for _ in 0..attendu - 1 {
            m.pas();
        }
        assert_eq!(
            m.creatures().len(),
            1,
            "encore vivante au pas {}",
            attendu - 1
        );
        m.pas();
        assert!(m.creatures().is_empty(), "morte au pas {attendu}");

        let s = m.statistiques();
        assert_eq!(s.morts, 1);
        assert!((s.duree_de_vie_moyenne_mortes - 2500.0 * 0.0333333).abs() < 1e-3);
        // Carcasse : energie_corps = 20 → 2 granules de 10, aucun reliquat.
        assert_eq!(m.granules().len(), 2);
        assert_eq!(s.granules_de_carcasse, 2);
        for g in m.granules() {
            assert!((g.position - position).norme() <= RAYON_CARCASSE * 1.5 + 1e-4);
        }
        assert_eq!(
            m.reservoir(),
            Energie::depuis_unites(10_000.0) - Energie::depuis_unites(20.0)
        );
        assert_eq!(m.energie_totale_exacte(), Energie::depuis_unites(10_000.0));
    }

    #[test]
    fn le_reliquat_d_une_carcasse_retourne_au_reservoir() {
        let mut m = monde(ConfigMonde {
            granules_initiales: 0,
            debit_nourriture: 0.0,
            creatures: ConfigCreatures {
                energie_corps: 25.0,
                ..ConfigCreatures::default()
            },
            ..ConfigMonde::default()
        });
        poser_creature(&mut m, Vec2::new(100.0, 100.0), 0.0, TypeCerveau::Immobile);
        while !m.creatures().is_empty() {
            m.pas();
        }
        // 25 → 2 granules de 10, 5 retournent au réservoir.
        assert_eq!(m.granules().len(), 2);
        assert_eq!(
            m.reservoir(),
            Energie::depuis_unites(10_000.0) - Energie::depuis_unites(20.0)
        );
    }

    #[test]
    fn retraits_groupes_apres_un_repas_les_vec_restent_tries() {
        let mut m = monde_vide();
        let mut mangees = Vec::new();
        for k in 0..3 {
            let y = 50.0 + 20.0 * k as f32;
            poser_creature(&mut m, Vec2::new(100.0, y), 0.0, TypeCerveau::Immobile);
            mangees.push(poser_granule(&mut m, Vec2::new(101.5, y)));
            poser_granule(&mut m, Vec2::new(150.0, y)); // hors de portée
        }
        m.pas();
        assert_eq!(m.statistiques().granules_mangees, 3);
        assert_eq!(m.granules().len(), 3);
        assert!(m.granules().windows(2).all(|w| w[0].id < w[1].id));
        assert!(m.creatures().windows(2).all(|w| w[0].id < w[1].id));
        for (id, k) in mangees.iter().zip(0..) {
            assert!(m.granules().iter().all(|g| g.id != *id));
            let bouche = Vec2::new(101.5, 50.0 + 20.0 * k as f32);
            assert!(!m.granules_proches(bouche, 0.0).contains(id));
        }
    }

    #[test]
    fn creatures_et_billes_se_heurtent() {
        let mut m = monde(ConfigMonde {
            granules_initiales: 0,
            debit_nourriture: 0.0,
            billes_essai: 1,
            ..ConfigMonde::default()
        });
        let id = poser_creature(&mut m, Vec2::new(100.0, 100.0), 0.0, TypeCerveau::Immobile);
        m.billes[0].corps.position = Vec2::new(101.0, 100.0);
        m.billes[0].corps.vitesse = Vec2::ZERO;
        m.pas();
        let d = (creature(&m, id).corps.position - m.billes()[0].corps.position).norme();
        assert!(d >= 2.5 - 1e-4, "séparées : {d}");
    }

    #[test]
    fn meme_graine_meme_empreinte_avec_creatures_et_billes() {
        let config = ConfigMonde {
            billes_essai: 100,
            ..config_creatures(20, TypeCerveau::Braitenberg)
        };
        let mut a = monde(config.clone());
        let mut b = monde(config.clone());
        let mut c = monde(ConfigMonde {
            graine: 43,
            ..config
        });
        for _ in 0..20_000 {
            a.pas();
            b.pas();
            c.pas();
        }
        assert_eq!(a.empreinte(), b.empreinte());
        assert_ne!(a.empreinte(), c.empreinte());
    }

    #[test]
    fn les_creatures_hasard_tirent_des_commandes_differentes() {
        let mut m = monde(config_creatures(3, TypeCerveau::Hasard));
        m.pas();
        let commandes: Vec<_> = m.creatures().iter().map(|c| c.commandes.clone()).collect();
        assert_ne!(commandes[0], commandes[1]);
        assert!(commandes.iter().flatten().all(|c| (0.0..=1.0).contains(c)));
    }

    #[test]
    fn bilan_des_creatures() {
        let mut m = monde(config_creatures(5, TypeCerveau::Immobile));
        for _ in 0..100 {
            m.pas();
        }
        let bilan = m.bilan_creatures();
        assert_eq!(bilan.nees, 5);
        assert_eq!(bilan.survivantes, 5);
        assert_eq!(bilan.somme_des_ages, 500);
    }

    #[test]
    fn le_rapport_de_demarrage_signale_un_reservoir_insuffisant() {
        // Complet : rien à signaler.
        let (_, rapport) =
            Monde::nouveau_avec_rapport(config_creatures(20, TypeCerveau::Braitenberg)).unwrap();
        assert!(rapport.complet());
        assert_eq!(rapport.avertissement(), None);

        // 1 000 créatures de 70 et 50 granules de 10 dans un budget de 3 000 :
        // 42 créatures (2 940), puis 6 granules avec les 60 restants ;
        // il manque 70 500 − 3 000 = 67 500.
        let (m, rapport) =
            Monde::nouveau_avec_rapport(config_creatures(1000, TypeCerveau::Braitenberg)).unwrap();
        assert_eq!(rapport.creatures_demandees, 1000);
        assert_eq!(rapport.creatures_creees, 42);
        assert_eq!(m.creatures().len(), 42);
        assert_eq!(rapport.granules_creees, 6);
        assert_eq!(rapport.energie_manquante, Energie::depuis_unites(67_500.0));
        let message = rapport.avertissement().unwrap();
        assert!(
            message.contains("42 créatures créées sur 1000 demandées"),
            "{message}"
        );
        assert!(message.contains("67500.000"), "{message}");
    }

    // --- Étape 5a : évolution ----------------------------------------------

    use crate::config::ConfigEvolution;
    use crate::creature::OrigineCreature;

    /// Petit monde d'évolution : 80 × 80, nourriture abondante.
    fn config_evolution(population_initiale: u32) -> ConfigMonde {
        ConfigMonde {
            graine: 3,
            largeur: 80.0,
            hauteur: 80.0,
            energie_totale_max: 6000.0,
            debit_nourriture: 4.0,
            granules_initiales: 200,
            evolution: ConfigEvolution {
                actif: true,
                population_initiale,
                population_min: 5,
                population_max: 40,
                ..ConfigEvolution::default()
            },
            ..ConfigMonde::default()
        }
    }

    /// Donne à la créature `rang` assez de réserve (+70, pris dans le
    /// réservoir) et d'âge pour se reproduire.
    fn rendre_feconde(m: &mut Monde, rang: usize) {
        let ajout = Energie::depuis_unites(70.0);
        m.reservoir -= ajout;
        let c = &mut m.creatures[rang];
        c.energie += ajout;
        c.age = 1000;
    }

    #[test]
    fn avec_l_evolution_les_fondateurs_naissent_avec_le_genome_de_depart() {
        let m = monde(ConfigMonde {
            creatures: ConfigCreatures {
                nombre: 3, // ignoré quand l'évolution est active
                ..ConfigCreatures::default()
            },
            ..config_evolution(10)
        });
        assert_eq!(m.creatures().len(), 10);
        for c in m.creatures() {
            assert!(c.genome.cables.is_empty());
            assert_eq!(c.genome.paires_yeux.len(), 1);
            assert_eq!(c.origine, OrigineCreature::Depart);
            assert_eq!((c.parent, c.generation, c.fondateur), (None, 0, c.id));
            assert_eq!(c.cout_cerveau, 0.0, "ni câble ni neurone caché");
        }
        assert_ne!(
            m.creatures[0].genome.biais_sorties,
            m.creatures[1].genome.biais_sorties
        );
    }

    #[test]
    fn la_reproduction_deplace_l_energie_sans_en_creer() {
        let mut m = monde(config_evolution(1));
        rendre_feconde(&mut m, 0);
        m.creatures[0].corps.position = Vec2::new(40.0, 40.0);
        m.creatures[0].corps.orientation = 0.0;
        let budget = m.energie_totale_exacte();
        let parent_avant = m.creatures[0].energie;
        let reservoir_avant = m.reservoir;
        m.reproduction();

        assert_eq!(m.creatures.len(), 2);
        let (parent, petit) = (&m.creatures[0], &m.creatures[1]);
        let cout = Energie::depuis_unites(m.config.evolution.cout_reproduction);
        assert_eq!(
            petit.energie,
            Energie::depuis_unites(m.config.creatures.energie_initiale)
        );
        assert_eq!(
            petit.energie_corps,
            petit.genome.energie_corps(&m.config.creatures)
        );
        assert_eq!(
            parent.energie,
            parent_avant - (petit.energie_totale() + cout),
            "le parent paie tout"
        );
        assert_eq!(
            m.reservoir,
            reservoir_avant + cout,
            "le réservoir reçoit le coût"
        );
        assert_eq!(m.energie_totale_exacte(), budget);

        // Parenté.
        assert!(petit.id > parent.id);
        assert_eq!(petit.parent, Some(parent.id));
        assert_eq!(petit.generation, 1);
        assert_eq!(petit.fondateur, parent.fondateur);
        assert_eq!(petit.origine, OrigineCreature::Reproduction);
        assert_eq!(parent.descendants, 1);
        assert_eq!(m.statistiques_evolution().naissances, 1);

        // Juste derrière le parent, même orientation.
        assert_eq!(petit.corps.orientation, 0.0);
        let attendue = Vec2::new(40.0 - (parent.corps.rayon + petit.corps.rayon), 40.0);
        assert!((petit.corps.position - attendue).norme() < 1e-4);

        // Le génome du petit : celui du parent, muté avec le générateur du
        // petit.
        let mut attendu = parent.genome.clone();
        let mut generateur = rng::deriver(m.config.graine, petit.id);
        mutation::muter(
            &mut attendu,
            &m.config.evolution,
            &m.config.predation,
            &mut generateur,
        );
        assert_eq!(petit.genome, attendu);
    }

    #[test]
    fn pas_de_reproduction_trop_jeune_trop_pauvre_ou_population_pleine() {
        // Trop jeune (moins de 5 s).
        let mut m = monde(config_evolution(1));
        rendre_feconde(&mut m, 0);
        m.creatures[0].age = 10;
        m.reproduction();
        assert_eq!(m.creatures.len(), 1);

        // Réserve (50) sous le seuil (100).
        let mut m = monde(config_evolution(1));
        m.creatures[0].age = 1000;
        m.reproduction();
        assert_eq!(m.creatures.len(), 1);

        // Population au maximum.
        let mut config = config_evolution(2);
        config.evolution.population_min = 1;
        config.evolution.population_max = 2;
        let mut m = monde(config);
        rendre_feconde(&mut m, 0);
        rendre_feconde(&mut m, 1);
        m.reproduction();
        assert_eq!(m.creatures.len(), 2);
    }

    #[test]
    fn avec_une_reserve_a_garder_le_parent_attend_d_en_avoir_assez() {
        // Petit à environ 80 (50 de réserve, 20 de corps, 10 de coût) ;
        // le parent doit garder 50 : il lui faut environ 130.
        let mut config = config_evolution(1);
        config.evolution.reserve_apres_naissance = 50.0;
        let mut m = monde(config);
        rendre_feconde(&mut m, 0); // 120 : il resterait environ 40
        m.reproduction();
        assert_eq!(m.creatures.len(), 1, "il attend");

        let ajout = Energie::depuis_unites(20.0);
        m.reservoir -= ajout;
        m.creatures[0].energie += ajout; // 140 : il restera environ 60
        let budget = m.energie_totale_exacte();
        m.reproduction();
        assert_eq!(m.creatures.len(), 2, "il se reproduit");
        assert!(m.creatures[0].energie >= Energie::depuis_unites(50.0));
        assert_eq!(m.energie_totale_exacte(), budget);
    }

    #[test]
    fn une_reserve_a_garder_negative_est_refusee() {
        let mut config = config_evolution(1);
        config.evolution.reserve_apres_naissance = -1.0;
        let erreur = config.valider().unwrap_err();
        assert!(
            erreur.problemes[0].contains("reserve_apres_naissance"),
            "{erreur}"
        );
    }

    /// Met la créature `rang` à bout de réserve (1 millième) : elle meurt
    /// pendant le prochain pas. Le reste de sa réserve va à `destination`.
    fn epuiser(m: &mut Monde, rang: usize, vers_le_reservoir: bool) {
        let reste = m.creatures[rang].energie - Energie(1);
        m.creatures[rang].energie = Energie(1);
        if vers_le_reservoir {
            m.reservoir += reste;
        } else {
            m.creatures[0].energie += reste;
        }
    }

    #[test]
    fn sous_le_plancher_la_population_y_revient_au_pas_suivant() {
        let mut m = monde(config_evolution(6)); // plancher : 5
        let mortes = [m.creatures[1].id, m.creatures[3].id];
        epuiser(&mut m, 1, true);
        epuiser(&mut m, 3, true);
        m.pas();
        assert_eq!(m.creatures().len(), 5, "6 − 2 mortes + 1 réensemencement");
        assert_eq!(m.statistiques_evolution().reensemencements, 1);
        let nouvelle = m.creatures().last().unwrap();
        assert_eq!(nouvelle.origine, OrigineCreature::Reensemencement);
        assert_eq!(
            (nouvelle.parent, nouvelle.generation, nouvelle.fondateur),
            (None, 0, nouvelle.id)
        );
        // Les deux mortes sont dans l'archive ; le génome vient de là.
        assert_eq!(m.archive().len(), 2);
        assert!(m.archive().iter().all(|a| mortes.contains(&a.id)));
        assert!(m.archive().iter().any(|a| a.genome == nouvelle.genome));
        assert_eq!(m.energie_totale_exacte(), Energie::depuis_unites(6000.0));
    }

    /// Donne une mâchoire et un régime carnivore au génome de la créature
    /// `rang` (seulement pour la classer : rien d'autre ne change à cette
    /// étape).
    fn rendre_carnivore(m: &mut Monde, rang: usize) {
        m.creatures[rang].genome.machoire = Some(crate::genome::Machoire { taille: 0.6 });
        m.creatures[rang].genome.regime = 0.9;
    }

    #[test]
    fn le_plancher_ne_reensemence_que_des_herbivores_par_defaut() {
        // Une carnivore et une herbivore meurent : le plancher (5) ne peut
        // reprendre que l'herbivore.
        let mut m = monde(config_evolution(6));
        rendre_carnivore(&mut m, 1);
        let herbivore = m.creatures[3].genome.clone();
        epuiser(&mut m, 1, true);
        epuiser(&mut m, 3, true);
        m.pas();
        assert_eq!(m.archive().len(), 2);
        let s = m.statistiques_evolution();
        assert_eq!(s.reensemencements_par_classe, [1, 0, 0]);
        assert_eq!(m.creatures().last().unwrap().genome, herbivore);

        // Deux carnivores meurent : l'archive n'a aucun génome permis, le
        // plancher prend le génome de départ (herbivore).
        let mut m = monde(config_evolution(6));
        rendre_carnivore(&mut m, 1);
        rendre_carnivore(&mut m, 3);
        epuiser(&mut m, 1, true);
        epuiser(&mut m, 3, true);
        m.pas();
        let nouvelle = m.creatures().last().unwrap();
        assert_eq!(nouvelle.genome.classe(), Classe::Herbivore);
        assert_eq!(nouvelle.genome.machoire, None);
        assert_eq!(
            m.statistiques_evolution().reensemencements_par_classe,
            [1, 0, 0]
        );
    }

    #[test]
    fn avant_plancher_predateurs_jusqu_a_le_plancher_peut_reprendre_un_carnivore() {
        let mut config = config_evolution(6);
        config.evolution.plancher_predateurs_jusqu_a = 3600.0;
        let mut m = monde(config);
        rendre_carnivore(&mut m, 1);
        rendre_carnivore(&mut m, 3);
        epuiser(&mut m, 1, true);
        epuiser(&mut m, 3, true);
        m.pas();
        let nouvelle = m.creatures().last().unwrap();
        assert_eq!(nouvelle.genome.classe(), Classe::Carnivore);
        assert_eq!(
            m.statistiques_evolution().reensemencements_par_classe,
            [0, 0, 1]
        );
        assert_eq!(m.energie_totale_exacte(), Energie::depuis_unites(6000.0));
    }

    #[test]
    fn sans_reserve_dans_le_reservoir_pas_de_reensemencement() {
        let mut m = monde(config_evolution(6));
        // Tout le réservoir passe dans la réserve de la créature 0.
        let reservoir = m.reservoir;
        m.reservoir = Energie::ZERO;
        m.creatures[0].energie += reservoir;
        epuiser(&mut m, 1, false);
        epuiser(&mut m, 3, false);
        m.pas();
        assert_eq!(m.creatures().len(), 4);
        assert_eq!(m.statistiques_evolution().reensemencements, 0);
        assert_eq!(m.energie_totale_exacte(), Energie::depuis_unites(6000.0));
    }

    #[test]
    fn l_archive_garde_les_plus_feconds_dans_l_ordre() {
        let mut m = monde(config_evolution(1));
        let genome = m.creatures[0].genome.clone();
        // 60 mortes, de 0 à 6 descendants (identifiant modulo 7).
        for id in 1..=60u64 {
            m.archiver(EntreeArchive {
                id,
                descendants: (id % 7) as u32,
                generation: 0,
                fondateur: id,
                genome: genome.clone(),
            });
        }
        let cles: Vec<(u32, u64)> = m.archive().iter().map(|a| (a.descendants, a.id)).collect();
        assert_eq!(cles.len(), TAILLE_ARCHIVE);
        // Descendants décroissants, puis identifiants croissants.
        assert!(
            cles.windows(2)
                .all(|w| w[0].0 > w[1].0 || (w[0].0 == w[1].0 && w[0].1 < w[1].1))
        );
        assert_eq!(cles[0], (6, 6));
        // 43 mortes ont de 2 à 6 descendants ; parmi les 9 qui en ont 1, les
        // 7 plus petits identifiants entrent ; aucune sans descendant.
        assert_eq!(*cles.last().unwrap(), (1, 43));
        assert!(cles.iter().all(|&(d, _)| d > 0));
    }

    #[test]
    fn le_prix_du_cerveau_ne_compte_qu_avec_l_evolution() {
        // Sans évolution : Braitenberg garde les coûts de l'étape 3.
        let m = monde(config_creatures(1, TypeCerveau::Braitenberg));
        assert_eq!(m.creatures[0].cout_cerveau, 0.0);
        // Avec : 2 câbles actifs, aucun neurone caché.
        let mut m = monde(config_evolution(0));
        let genome = Genome::braitenberg(&m.config.creatures);
        assert!(m.ajouter_creature(
            Vec2::new(40.0, 40.0),
            0.0,
            genome,
            false,
            OrigineCreature::Depart
        ));
        assert_eq!(
            m.creatures[0].cout_cerveau,
            2.0 * m.config.evolution.cout_cable
        );
    }

    /// Monde d'évolution riche et bon marché, pour voir en peu de pas des
    /// naissances, des morts et des réensemencements (plancher au-dessus de
    /// la population de départ).
    fn config_evolution_vivante() -> ConfigMonde {
        let mut config = config_evolution(10);
        config.energie_totale_max = 8000.0;
        config.granules_initiales = 400;
        config.debit_nourriture = 10.0;
        config.creatures.cout_base = 0.1;
        config.creatures.cout_deplaceur = 0.1;
        config.evolution.population_min = 12;
        config
    }

    #[test]
    fn avec_la_predation_le_monde_reste_deterministe_et_ferme() {
        let mut config = config_evolution_vivante();
        config.predation = ConfigPredation {
            actif: true,
            // Mâchoires fréquentes, pour qu'elles apparaissent vite.
            proba_ajouter_machoire: 0.5,
            ..ConfigPredation::default()
        };
        let max = Energie::depuis_unites(8000.0);
        let mut a = monde(config.clone());
        let mut b = monde(config);
        for _ in 0..3_000 {
            a.pas();
            b.pas();
            assert_eq!(a.energie_totale_exacte(), max, "pas {}", a.nombre_de_pas());
        }
        assert_eq!(a.empreinte(), b.empreinte());
        assert!(
            a.statistiques_evolution().naissances > 0,
            "aucune naissance"
        );
        assert!(
            a.creatures().iter().any(|c| c.genome.machoire.is_some()),
            "aucune mâchoire"
        );
        assert!(a.creatures().iter().all(|c| c.entrees.len() % 3 == 0));
    }

    #[test]
    fn avec_des_morsures_et_des_morts_tuees_l_invariant_tient_a_chaque_pas() {
        let mut config = config_evolution_vivante();
        config.predation = ConfigPredation {
            actif: true,
            // Rapport 1 : la même taille se mord (le défaut, 0,8, l'interdit).
            rapport_taille_max: 1.0,
            ..ConfigPredation::default()
        };
        let mut m = monde(config);
        // Une créature sur deux devient carnivore (même taille : elle peut
        // mordre les autres, et ses petits hériteront de la mâchoire).
        for rang in (0..m.creatures.len()).step_by(2) {
            let id = m.creatures[rang].id;
            armer(&mut m, id, 1.0, 0.9);
        }
        let max = Energie::depuis_unites(8000.0);
        for _ in 0..10_000 {
            m.pas();
            assert_eq!(m.energie_totale_exacte(), max, "pas {}", m.nombre_de_pas());
        }
        let s = m.statistiques_predation();
        assert!(s.morsures > 0, "aucune morsure");
        assert!(s.morts_tuees > 0, "aucune mort tuée");
        assert!(s.energie_predation > 0.0);
        assert!(
            m.statistiques_evolution().naissances > 0,
            "aucune naissance"
        );
        assert!(m.statistiques().granules_de_carcasse > 0, "aucune carcasse");
    }

    #[test]
    fn avec_l_evolution_l_invariant_tient_a_chaque_pas() {
        // Version courte ; la version longue (100 000 pas sur
        // config/evolution.toml) est un test ignoré de l'atelier.
        let mut m = monde(config_evolution_vivante());
        let max = Energie::depuis_unites(8000.0);
        for _ in 0..6_000 {
            m.pas();
            assert_eq!(m.energie_totale_exacte(), max, "pas {}", m.nombre_de_pas());
        }
        let s = m.statistiques_evolution();
        assert!(s.naissances > 0, "aucune naissance");
        assert!(s.reensemencements > 0, "aucun réensemencement");
        assert!(m.statistiques().morts > 0, "aucune mort");
    }

    #[test]
    fn un_monde_avec_evolution_est_deterministe() {
        let config = config_evolution_vivante();
        let mut a = monde(config.clone());
        let mut b = monde(config.clone());
        let mut c = monde(ConfigMonde {
            graine: 4,
            ..config
        });
        for pas in 1..=2_000 {
            a.pas();
            b.pas();
            c.pas();
            if pas % 500 == 0 {
                assert_eq!(a.empreinte(), b.empreinte(), "pas {pas}");
                assert_ne!(a.empreinte(), c.empreinte(), "pas {pas}");
            }
        }
    }

    #[test]
    fn un_monde_de_clones_de_braitenberg_est_le_monde_de_l_etape_3() {
        let config = config_creatures(20, TypeCerveau::Braitenberg);
        let genome = Genome::braitenberg(&config.creatures);
        let (mut clones, rapport) = Monde::nouveau_avec_genome(config.clone(), genome).unwrap();
        let mut reference = monde(config);
        assert_eq!(rapport.creatures_creees, 20);
        assert_eq!(clones.empreinte(), reference.empreinte());
        for _ in 0..500 {
            clones.pas();
            reference.pas();
        }
        assert_eq!(clones.empreinte(), reference.empreinte());
    }

    #[test]
    fn les_clones_ont_tous_le_genome_donne_et_aucun_prix_de_cerveau() {
        // Le cerveau `hasard` de la configuration est ignoré : le génome pilote.
        let config = config_creatures(5, TypeCerveau::Hasard);
        let mut genome = Genome::braitenberg(&config.creatures);
        genome.rayon = 2.0;
        genome.paires_yeux[0].portee = 20.0;
        let (m, rapport) = Monde::nouveau_avec_genome(config, genome.clone()).unwrap();
        assert_eq!(m.creatures().len(), 5);
        assert_eq!(rapport.energie_manquante, Energie::ZERO);
        for c in m.creatures() {
            assert_eq!(c.genome, genome);
            assert!(matches!(c.pilote, Pilote::Cerveau(_)));
            assert_eq!(c.cout_cerveau, 0.0, "pas de prix du cerveau sans évolution");
            assert_eq!(c.origine, OrigineCreature::Depart);
        }
    }

    #[test]
    fn un_monde_de_clones_refuse_un_genome_invalide_ou_l_evolution() {
        let config = config_creatures(5, TypeCerveau::Braitenberg);
        let mut genome = Genome::braitenberg(&config.creatures);
        genome.version = 99;
        let erreur = Monde::nouveau_avec_genome(config.clone(), genome).unwrap_err();
        assert!(erreur.to_string().contains("version 99"), "{erreur}");

        let mut genome = Genome::braitenberg(&config.creatures);
        genome.rayon = 9.0;
        let erreur = Monde::nouveau_avec_genome(config.clone(), genome).unwrap_err();
        assert!(erreur.to_string().contains("rayon"), "{erreur}");

        let mut avec_evolution = config.clone();
        avec_evolution.evolution.actif = true;
        let genome = Genome::braitenberg(&config.creatures);
        let erreur = Monde::nouveau_avec_genome(avec_evolution, genome).unwrap_err();
        assert!(
            erreur.to_string().contains("évolution inactive"),
            "{erreur}"
        );
    }

    /// Un prédateur pour les tests : rayon 1,5, mâchoire 0,6, régime 0,9,
    /// câblage croisé sur le canal petite créature (canal 1).
    fn predateur_de_test(c: &ConfigCreatures) -> Genome {
        let mut g = Genome::braitenberg(c);
        for cable in &mut g.cables {
            if let RefNeurone::Entree { canal, .. } = &mut cable.source {
                *canal = 1;
            }
        }
        g.machoire = Some(crate::genome::Machoire { taille: 0.6 });
        g.regime = 0.9;
        g
    }

    #[test]
    fn une_population_de_depart_place_les_clones_de_chaque_genome_dans_l_ordre() {
        let mut config = config_creatures(99, TypeCerveau::Hasard);
        config.predation.actif = true;
        let proie = Genome::braitenberg(&config.creatures);
        let predateur = predateur_de_test(&config.creatures);
        let (m, rapport) = Monde::nouveau_avec_population(
            config,
            vec![(proie.clone(), 4), (predateur.clone(), 2)],
        )
        .unwrap();
        // `creatures.nombre` (99) est ignoré : 4 proies puis 2 prédateurs.
        assert_eq!(rapport.creatures_demandees, 6);
        assert_eq!(rapport.creatures_creees, 6);
        assert_eq!(rapport.energie_manquante, Energie::ZERO);
        let genomes: Vec<&Genome> = m.creatures().iter().map(|c| &c.genome).collect();
        assert_eq!(
            genomes,
            [&proie, &proie, &proie, &proie, &predateur, &predateur]
        );
        for (rang, c) in m.creatures().iter().enumerate() {
            assert_eq!(c.id, rang as Identifiant + 1, "identifiants dans l'ordre");
            assert!(
                matches!(c.pilote, Pilote::Cerveau(_)),
                "pas de pilote hasard"
            );
        }
    }

    #[test]
    fn une_population_de_depart_refuse_un_canal_absent_ou_une_liste_vide() {
        let config = config_creatures(5, TypeCerveau::Braitenberg);
        let proie = Genome::braitenberg(&config.creatures);
        let predateur = predateur_de_test(&config.creatures);
        // Sans prédation, le canal petite créature n'existe pas.
        let erreur = Monde::nouveau_avec_population(
            config.clone(),
            vec![(proie.clone(), 3), (predateur, 1)],
        )
        .unwrap_err();
        assert!(erreur.to_string().contains("génome 2"), "{erreur}");
        let erreur = Monde::nouveau_avec_population(config.clone(), vec![]).unwrap_err();
        assert!(erreur.to_string().contains("aucune créature"), "{erreur}");
        let erreur = Monde::nouveau_avec_population(config, vec![(proie, 0)]).unwrap_err();
        assert!(erreur.to_string().contains("aucune créature"), "{erreur}");
    }

    #[test]
    fn avec_l_evolution_la_population_de_depart_remplace_les_fondateurs() {
        let mut config = config_evolution_vivante();
        config.predation.actif = true;
        let proie = Genome::braitenberg(&config.creatures);
        let predateur = predateur_de_test(&config.creatures);
        let population = vec![(proie.clone(), 9), (predateur.clone(), 3)];
        let (mut a, _) =
            Monde::nouveau_avec_population(config.clone(), population.clone()).unwrap();
        let (mut b, _) = Monde::nouveau_avec_population(config.clone(), population).unwrap();
        assert_eq!(a.creatures().len(), 12, "et non population_initiale (10)");
        for c in a.creatures() {
            assert_eq!(c.fondateur, c.id, "chaque clone est son propre fondateur");
            assert_eq!(c.generation, 0);
        }
        assert_eq!(a.creatures()[0].genome, proie);
        assert_eq!(a.creatures()[11].genome, predateur);
        // L'évolution suit son cours, déterministe, cycle fermé.
        let max = Energie::depuis_unites(config.energie_totale_max);
        for _ in 0..3000 {
            a.pas();
            b.pas();
            assert_eq!(a.energie_totale_exacte(), max);
        }
        assert_eq!(a.empreinte(), b.empreinte());
        assert!(
            a.statistiques_evolution().naissances > 0,
            "aucune naissance"
        );
    }

    /// Monde amorcé pour le plancher des carnivores : 9 proies et 3
    /// carnivores de départ, prédation active, plancher des carnivores à
    /// `minimum` pendant `jusqu_a` secondes.
    fn monde_plancher_carnivores(minimum: u32, jusqu_a: f32) -> Monde {
        let mut config = config_evolution_vivante();
        config.predation.actif = true;
        config.evolution.carnivores_min = minimum;
        config.evolution.plancher_predateurs_jusqu_a = jusqu_a;
        let proie = Genome::braitenberg(&config.creatures);
        let predateur = predateur_de_test(&config.creatures);
        Monde::nouveau_avec_population(config, vec![(proie, 9), (predateur, 3)])
            .unwrap()
            .0
    }

    fn carnivores(m: &Monde) -> usize {
        m.creatures()
            .iter()
            .filter(|c| c.genome.classe() == Classe::Carnivore)
            .count()
    }

    #[test]
    fn le_plancher_des_carnivores_en_garde_le_nombre_pendant_sa_fenetre() {
        let mut m = monde_plancher_carnivores(5, 20.0);
        // Dès le premier pas : 3 carnivores de départ, 2 réensemencés (le
        // génome du prédateur de départ, l'archive étant vide).
        m.pas();
        assert!(carnivores(&m) >= 5);
        let s = m.statistiques_evolution();
        assert!(s.reensemencements_par_classe[Classe::Carnivore.rang()] >= 2);
        // Pendant toute la fenêtre (20 s = 600 pas), jamais moins de 5.
        while (m.nombre_de_pas() as f32) * m.config.pas_de_temps < 20.0 {
            m.pas();
            assert!(carnivores(&m) >= 5, "pas {}", m.nombre_de_pas());
        }
        // Ensuite, plus de réensemencement de carnivore.
        let avant = m.statistiques_evolution().reensemencements_par_classe[2];
        for _ in 0..600 {
            m.pas();
        }
        assert_eq!(
            m.statistiques_evolution().reensemencements_par_classe[2],
            avant
        );
    }

    #[test]
    fn sans_plancher_des_carnivores_rien_ne_change() {
        // Fenêtre nulle (protocole spontané) : `carnivores_min` ne change
        // rien, pas même un tirage.
        let mut a = monde_plancher_carnivores(0, 0.0);
        let mut c = monde_plancher_carnivores(5, 0.0);
        for _ in 0..1000 {
            a.pas();
            c.pas();
        }
        assert_eq!(a.statistiques_evolution().reensemencements_par_classe[2], 0);
        assert_eq!(a.empreinte(), c.empreinte());
    }

    #[test]
    fn lignee_partagee_depart_partage_le_fondateur_au_depart_et_au_plancher() {
        let mut config = config_evolution_vivante();
        config.predation.actif = true;
        config.evolution.carnivores_min = 5;
        config.evolution.plancher_predateurs_jusqu_a = 20.0;
        config.evolution.lignee_partagee_depart = true;
        let proie = Genome::braitenberg(&config.creatures);
        let predateur = predateur_de_test(&config.creatures);
        let (mut m, _) =
            Monde::nouveau_avec_population(config, vec![(proie, 9), (predateur, 3)]).unwrap();

        // Au départ : les 9 proies partagent le fondateur de la première (id 1),
        // et les 3 carnivores partagent le fondateur du premier carnivore (id 10).
        let fondateur_proies = m.creatures()[0].id;
        let fondateur_carnivores = m.creatures()[9].id;
        assert_ne!(fondateur_proies, fondateur_carnivores);
        for c in &m.creatures()[0..9] {
            assert_eq!(c.fondateur, fondateur_proies);
        }
        for c in &m.creatures()[9..12] {
            assert_eq!(c.fondateur, fondateur_carnivores);
        }

        // Au premier pas : 2 carnivores naissent par réensemencement (plancher 5)
        // et héritent tous du même fondateur carnivore.
        m.pas();
        let carns: Vec<_> = m
            .creatures()
            .iter()
            .filter(|c| c.genome.classe() == Classe::Carnivore)
            .collect();
        assert!(carns.len() >= 5);
        for c in &carns {
            assert_eq!(
                c.fondateur, fondateur_carnivores,
                "un carnivore réensemencé ne doit pas créer une lignée rivale"
            );
        }
    }

    // ----- Étape 5c : gradient nord-sud de la nourriture -----

    /// Part des granules du monde dans chaque tiers de la hauteur :
    /// [sud (bas), milieu, nord (haut)].
    fn parts_par_tiers(m: &Monde) -> [f32; 3] {
        let hauteur = m.config().hauteur;
        let mut compte = [0u32; 3];
        for g in m.granules() {
            let tiers = ((g.position.y / hauteur) * 3.0).floor().clamp(0.0, 2.0) as usize;
            compte[tiers] += 1;
        }
        let total = m.granules().len() as f32;
        compte.map(|c| c as f32 / total)
    }

    #[test]
    fn avec_un_gradient_la_nourriture_est_plus_dense_au_sud() {
        // 3 000 granules posées au démarrage dans 200 × 200 (environ 6 % de
        // la surface : les chevauchements refusés pèsent peu).
        let config = ConfigMonde {
            gradient_nord_sud: 0.8,
            energie_totale_max: 40_000.0,
            granules_initiales: 3_000,
            ..ConfigMonde::default()
        };
        let m = monde(config);
        assert_eq!(m.granules().len(), 3_000);
        // Théorie : densité moyenne d'un tiers 1 + 2g/3 au sud, 1 au milieu,
        // 1 − 2g/3 au nord, soit 51,1 %, 33,3 % et 15,6 % pour g = 0,8.
        let theorie = [0.511, 0.333, 0.156];
        let parts = parts_par_tiers(&m);
        for (part, attendu) in parts.iter().zip(theorie) {
            assert!((part - attendu).abs() < 0.03, "parts {parts:?}");
        }
    }

    #[test]
    fn sans_gradient_la_nourriture_est_repartie_egalement() {
        let config = ConfigMonde {
            energie_totale_max: 40_000.0,
            granules_initiales: 3_000,
            ..ConfigMonde::default()
        };
        let parts = parts_par_tiers(&monde(config));
        for part in parts {
            assert!((part - 1.0 / 3.0).abs() < 0.03, "parts {parts:?}");
        }
    }

    #[test]
    fn avec_un_gradient_la_repousse_suit_le_gradient_loin_des_murs() {
        // Peu de granules au départ : presque toutes viennent de la repousse.
        let mut m = monde(ConfigMonde {
            gradient_nord_sud: 0.8,
            granules_initiales: 0,
            energie_totale_max: 40_000.0,
            debit_nourriture: 300.0,
            ..ConfigMonde::default()
        });
        for _ in 0..300 {
            m.pas();
        }
        let r = m.config().rayon_granule;
        let granules = m.granules();
        assert!(granules.len() > 2_000, "{} granules", granules.len());
        for (i, a) in granules.iter().enumerate() {
            assert!(a.position.x >= r && a.position.x <= m.config().largeur - r);
            assert!(a.position.y >= r && a.position.y <= m.config().hauteur - r);
            for b in &granules[i + 1..] {
                assert!((a.position - b.position).norme() > 2.0 * r);
            }
        }
        let parts = parts_par_tiers(&m);
        assert!(parts[0] > 0.45 && parts[2] < 0.21, "parts {parts:?}");
    }

    #[test]
    fn avec_un_gradient_le_monde_reste_deterministe_et_ferme() {
        let mut config = config_evolution_vivante();
        config.predation = ConfigPredation {
            actif: true,
            ..ConfigPredation::default()
        };
        let sans_gradient = config.clone();
        config.gradient_nord_sud = 0.8;
        let max = Energie::depuis_unites(8000.0);
        let mut a = monde(config.clone());
        let mut b = monde(config);
        let mut c = monde(sans_gradient);
        for _ in 0..3_000 {
            a.pas();
            b.pas();
            c.pas();
            assert_eq!(a.energie_totale_exacte(), max, "pas {}", a.nombre_de_pas());
        }
        assert_eq!(a.empreinte(), b.empreinte());
        assert_ne!(a.empreinte(), c.empreinte());
    }
    /// Quatre fourrés dans le monde de 80 × 80 des tests (étape 5c, deuxième
    /// passage), assez grands pour que beaucoup de tirages tombent dessus.
    fn quatre_fourres() -> Vec<Fourre> {
        [[20.0, 20.0], [60.0, 20.0], [20.0, 60.0], [60.0, 60.0]]
            .into_iter()
            .map(|centre| Fourre {
                centre,
                cote: 24.0,
                epaisseur: 2.0,
                passage: 2.3,
            })
            .collect()
    }

    #[test]
    fn avec_des_fourres_rien_ne_nait_dans_un_mur() {
        let mut config = config_evolution_vivante();
        config.gradient_nord_sud = 0.8;
        config.billes_essai = 20;
        config.fourres = quatre_fourres();
        let murs = obstacles_des_fourres(&config.fourres);
        let touche = |p: Vec2, r: f32| murs.iter().any(|m| m.touche_disque(p, r));
        let mut m = monde(config);
        // Créatures et billes de départ : hors des murs.
        assert!(!m.creatures().is_empty());
        for c in m.creatures() {
            assert!(
                !touche(c.corps.position, c.corps.rayon),
                "créature {}",
                c.id
            );
        }
        for b in m.billes() {
            assert!(!touche(b.corps.position, b.corps.rayon), "bille {}", b.id);
        }
        // Granules (départ, repousse, carcasses) : jamais dans un mur.
        for _ in 0..1_000 {
            m.pas();
        }
        let r = m.config().rayon_granule;
        assert!(m.granules().len() > 100);
        for g in m.granules() {
            assert!(!touche(g.position, r), "granule {}", g.id);
        }
        // Les corps restent hors des murs, à l'écrasement près d'une
        // collision entre corps dans le pas.
        for c in m.creatures() {
            assert!(
                !touche(c.corps.position, c.corps.rayon * 0.5),
                "créature {} dans un mur",
                c.id
            );
        }
    }

    #[test]
    fn avec_des_fourres_le_monde_reste_deterministe_et_ferme() {
        let mut config = config_evolution_vivante();
        config.predation = ConfigPredation {
            actif: true,
            ..ConfigPredation::default()
        };
        config.gradient_nord_sud = 0.8;
        let sans_fourre = config.clone();
        config.fourres = quatre_fourres();
        let max = Energie::depuis_unites(8000.0);
        let mut a = monde(config.clone());
        let mut b = monde(config);
        let mut c = monde(sans_fourre);
        for _ in 0..3_000 {
            a.pas();
            b.pas();
            c.pas();
            assert_eq!(a.energie_totale_exacte(), max, "pas {}", a.nombre_de_pas());
        }
        assert_eq!(a.empreinte(), b.empreinte());
        assert_ne!(a.empreinte(), c.empreinte());
    }

    #[test]
    fn des_fourres_qui_se_chevauchent_sont_refuses() {
        let mut fourres = quatre_fourres();
        fourres[1].centre = [35.0, 20.0];
        let config = ConfigMonde {
            fourres,
            ..ConfigMonde::default()
        };
        let erreur = config.valider().unwrap_err();
        assert_eq!(erreur.problemes.len(), 1, "{erreur}");
        assert!(erreur.problemes[0].contains("se chevauchent"), "{erreur}");
    }

    /// Monde vivant avec prédation, évolution et carcasses : de quoi faire
    /// jouer tous les compteurs du bilan.
    fn config_bilan() -> ConfigMonde {
        let mut config = config_evolution_vivante();
        config.predation = ConfigPredation {
            actif: true,
            proba_ajouter_machoire: 0.5,
            ..ConfigPredation::default()
        };
        config
    }

    /// Le monde de `config_bilan`, peuplé de 40 proies (rayon 1) et de 10
    /// carnivores armés (rayon 1,5, régime 1), avec une petite réserve de
    /// départ : il y a vite des morts de faim et des proies tuées.
    fn monde_bilan() -> Monde {
        let mut config = config_bilan();
        config.creatures.energie_initiale = 15.0;
        let mut generateur = rng::creer(7);
        let mut proie = Genome::depart(&config.creatures, &mut generateur);
        proie.rayon = 1.0;
        let mut predateur = Genome::depart(&config.creatures, &mut generateur);
        predateur.rayon = 1.5;
        predateur.machoire = Some(crate::genome::Machoire { taille: 0.6 });
        predateur.regime = 1.0;
        Monde::nouveau_avec_population(config, vec![(proie, 40), (predateur, 10)])
            .unwrap()
            .0
    }

    #[test]
    fn le_bilan_d_energie_tombe_juste_au_millieme() {
        let mut m = monde_bilan();
        m.activer_bilans_morts();
        let mut morts = Vec::new();
        for _ in 0..6_000 {
            m.pas();
            for c in m.creatures() {
                assert_eq!(c.bilan.reserve_attendue(), c.energie, "créature {}", c.id);
            }
            morts.extend(m.prendre_bilans_morts());
        }
        // Tous les compteurs ont servi.
        let somme =
            |f: fn(&BilanFinal) -> Energie| morts.iter().map(f).fold(Energie::ZERO, |a, b| a + b);
        let faim = morts.iter().filter(|r| r.fin == Fin::Faim).count();
        let tuees = morts.iter().filter(|r| r.fin == Fin::Tuee).count();
        assert!(
            faim > 0,
            "aucune mort de faim ({} morts, {tuees} tuées)",
            morts.len()
        );
        assert!(
            morts.iter().any(|r| r.fin == Fin::Tuee),
            "aucune proie tuée"
        );
        assert!(somme(|r| r.bilan.gagne_proies) > Energie::ZERO);
        assert!(somme(|r| r.bilan.gagne_plantes) > Energie::ZERO);
        assert!(somme(|r| r.bilan.gagne_carcasses) > Energie::ZERO);
        assert!(somme(|r| r.bilan.perdu_morsures) > Energie::ZERO);
        // Les parents sont souvent encore vivants à la fin.
        assert!(
            m.bilans_vivantes()
                .iter()
                .chain(&morts)
                .any(|r| r.bilan.donne_aux_petits > Energie::ZERO)
        );
        for r in &morts {
            // À la mort, la réserve est vide, et le bilan le dit.
            assert_eq!(r.reserve, Energie::ZERO);
            assert_eq!(
                r.bilan.reserve_attendue(),
                Energie::ZERO,
                "créature {}",
                r.id
            );
            // Le détail des dépenses retrouve le total, aux arrondis près.
            let b = &r.bilan;
            let detail = b.depense_corps
                + b.depense_yeux
                + b.depense_cerveau
                + b.depense_machoire
                + b.depense_deplaceurs;
            let total = b.depense_totale.en_unites();
            assert!(
                (detail - total).abs() <= 1e-3 * (r.age as f64 + 1.0),
                "{detail} ≠ {total}"
            );
            assert!(b.pas_naissance + r.age >= r.pas, "naissance cohérente");
        }
    }

    #[test]
    fn les_bilans_ne_changent_rien_a_la_simulation() {
        let mut a = monde_bilan();
        let mut b = monde_bilan();
        b.activer_bilans_morts();
        for _ in 0..2_000 {
            a.pas();
            b.pas();
        }
        assert_eq!(a.empreinte(), b.empreinte());
        assert!(a.prendre_bilans_morts().is_empty(), "pas tenus : vides");
    }

    // --- Étape 5c : croissance des petits (choix C) ------------------------

    /// Monde d'évolution où les petits naissent à moitié de leur taille et
    /// deviennent adultes en `duree` secondes.
    fn config_croissance(population_initiale: u32, duree: f32) -> ConfigMonde {
        let mut config = config_evolution(population_initiale);
        config.croissance = crate::config::ConfigCroissance {
            fraction_naissance: 0.5,
            duree,
            ..crate::config::ConfigCroissance::default()
        };
        config
    }

    #[test]
    fn un_petit_nait_a_moitie_de_sa_taille_et_grandit_en_ligne_droite() {
        let mut m = monde(config_croissance(1, 1.0));
        let dt = m.config.pas_de_temps;
        rendre_feconde(&mut m, 0);
        let budget = m.energie_totale_exacte();
        m.reproduction();
        assert_eq!(m.creatures.len(), 2);
        let adulte = m.creatures[1].genome.rayon;
        let petit = &m.creatures[1];
        assert!(petit.en_croissance);
        assert_eq!(petit.corps.rayon, adulte * 0.5);
        // Énergie du corps de l'adulte, payée en entier à la naissance.
        assert_eq!(
            petit.energie_corps,
            petit.genome.energie_corps(&m.config.creatures)
        );
        assert_eq!(m.energie_totale_exacte(), budget);

        // À mi-chemin (15 pas de 1/30 s) : trois quarts de la taille adulte.
        m.creatures[1].age = 15;
        m.croissance(dt);
        assert!((m.creatures[1].corps.rayon - adulte * 0.75).abs() < 1e-4);
        assert!(m.creatures[1].en_croissance);

        // Au-delà d'une seconde : adulte, exactement le rayon du gène.
        m.creatures[1].age = 31;
        m.croissance(dt);
        assert_eq!(m.creatures[1].corps.rayon, adulte);
        assert_eq!(m.creatures[1].plan, m.creatures[1].genome.plan());
        assert!(!m.creatures[1].en_croissance);
        assert_eq!(m.energie_totale_exacte(), budget, "aucune énergie ne bouge");
    }

    #[test]
    fn avec_la_croissance_les_creatures_de_depart_et_reensemencees_sont_adultes() {
        let mut m = monde(config_croissance(10, 30.0));
        let adultes = |m: &Monde| {
            m.creatures
                .iter()
                .all(|c| !c.en_croissance && c.corps.rayon == c.genome.rayon)
        };
        assert_eq!(m.creatures.len(), 10);
        assert!(adultes(&m), "créatures de départ");
        m.creatures.clear();
        m.plancher();
        assert!(!m.creatures.is_empty());
        assert!(
            m.creatures
                .iter()
                .all(|c| c.origine == OrigineCreature::Reensemencement)
        );
        assert!(adultes(&m), "créatures réensemencées");
    }

    #[test]
    fn un_juvenile_ne_se_reproduit_pas() {
        let mut m = monde(config_croissance(1, 30.0));
        rendre_feconde(&mut m, 0);
        m.reproduction();
        assert_eq!(m.creatures.len(), 2);
        // Le petit a l'âge et la réserve pour se reproduire, mais il grandit.
        rendre_feconde(&mut m, 1);
        m.creatures[0].energie = Energie::depuis_unites(60.0); // le parent non
        m.reproduction();
        assert_eq!(m.creatures.len(), 2, "le juvénile attend");
        m.creatures[1].en_croissance = false;
        m.reproduction();
        assert_eq!(m.creatures.len(), 3, "adulte, il se reproduit");
    }

    #[test]
    fn un_juvenile_d_une_grosse_espece_se_fait_mordre_tant_qu_il_est_petit() {
        // Mordeur de rayon 1,5 : il mord jusqu'à 1,2. Victime d'un génome de
        // rayon 2 : adulte, elle est trop grosse ; juvénile (1,0), non.
        let position = Vec2::new(102.6, 100.0);
        let (mut m, _, victime) = face_a_face(2.0, position, 1.0);
        let avant = creature(&m, victime).energie;
        m.morsures(0.0333333);
        assert_eq!(
            creature(&m, victime).energie,
            avant,
            "adulte : hors de portée"
        );

        let (mut m, _, victime) = face_a_face(2.0, position, 1.0);
        creature_mut(&mut m, victime).prendre_taille(0.5);
        let total = m.energie_totale_exacte();
        m.morsures(0.0333333);
        assert!(creature(&m, victime).energie < avant, "juvénile : mordu");
        assert_eq!(m.statistiques_predation().morsures, 1);
        assert_eq!(m.energie_totale_exacte(), total);
    }

    #[test]
    fn un_juvenile_tue_est_compte_a_part() {
        let (mut m, _, victime) = face_a_face(2.0, Vec2::new(102.6, 100.0), 1.0);
        let v = creature_mut(&mut m, victime);
        v.prendre_taille(0.5);
        v.en_croissance = true;
        let reste = v.energie - Energie(1);
        v.energie = Energie(1);
        m.reservoir += reste;
        m.morsures(0.0333333);
        m.morts();
        let stats = m.statistiques_predation();
        assert_eq!(stats.morts_tuees, 1);
        assert_eq!(stats.morts_tuees_juveniles, 1);
    }

    #[test]
    fn le_releve_d_une_creature_tuee_nomme_la_classe_et_la_taille_du_tueur() {
        let (mut m, mordeur, victime) = face_a_face(2.0, Vec2::new(102.6, 100.0), 1.0);
        m.activer_bilans_morts();
        let v = creature_mut(&mut m, victime);
        v.prendre_taille(0.5);
        v.en_croissance = true;
        let reste = v.energie - Energie(1);
        v.energie = Energie(1);
        m.reservoir += reste;
        m.morsures(0.0333333);
        m.morts();
        let bilans = m.prendre_bilans_morts();
        assert_eq!(bilans.len(), 1);
        let releve = &bilans[0];
        assert_eq!(releve.fin, Fin::Tuee);
        assert!(releve.juvenile);
        let tueur = releve.tueur.expect("tuée : le tueur est noté");
        let m_mordeur = creature(&m, mordeur);
        assert_eq!(tueur.classe, m_mordeur.genome.classe());
        assert_eq!(tueur.classe, Classe::Carnivore);
        assert_eq!(tueur.rayon, 1.5);
        assert!(!tueur.juvenile);
        // Une créature vivante n'a pas de tueur (après le compactage, qui
        // retire la victime, comme à la fin d'un pas).
        m.compacter();
        assert!(m.bilans_vivantes().iter().all(|r| r.tueur.is_none()));
    }

    #[test]
    fn un_juvenile_mange_avec_la_bouche_au_bord_de_son_corps() {
        // Rayon adulte 1,5 ; à 0,4, la bouche est à 0,6 du centre. Une
        // granule en (100,6 ; 100) est dans sa bouche (capture 0,8), mais à
        // 0,9 de celle de l'adulte.
        let manger = |facteur: f32| {
            let mut m = monde_vide();
            let id = poser_creature(&mut m, Vec2::new(100.0, 100.0), 0.0, TypeCerveau::Immobile);
            creature_mut(&mut m, id).prendre_taille(facteur);
            poser_granule(&mut m, Vec2::new(100.6, 100.0));
            m.repas();
            creature(&m, id).granules_mangees
        };
        assert_eq!(manger(0.4), 1, "juvénile");
        assert_eq!(manger(1.0), 0, "adulte");
    }

    #[test]
    fn avec_la_croissance_le_monde_reste_deterministe_et_ferme() {
        let mut config = config_evolution_vivante();
        config.predation = ConfigPredation {
            actif: true,
            proba_ajouter_machoire: 0.5,
            ..ConfigPredation::default()
        };
        let sans_croissance = config.clone();
        config.croissance = crate::config::ConfigCroissance {
            fraction_naissance: 0.5,
            duree: 30.0,
            ..crate::config::ConfigCroissance::default()
        };
        let max = Energie::depuis_unites(8000.0);
        let mut a = monde(config.clone());
        let mut b = monde(config);
        let mut c = monde(sans_croissance);
        let mut juveniles_vus = 0;
        for _ in 0..3_000 {
            a.pas();
            b.pas();
            c.pas();
            assert_eq!(a.energie_totale_exacte(), max, "pas {}", a.nombre_de_pas());
            for cr in a.creatures().iter().filter(|cr| cr.en_croissance) {
                juveniles_vus += 1;
                assert!(cr.corps.rayon < cr.genome.rayon);
                assert!(cr.corps.rayon >= cr.genome.rayon * 0.5);
            }
        }
        assert!(juveniles_vus > 0, "des petits sont nés juvéniles");
        assert_eq!(a.empreinte(), b.empreinte());
        assert_ne!(a.empreinte(), c.empreinte());
    }

    // --- Reconnaître les siens (étape 5c, choix 2 du 2026-12-10) ---

    /// Donne à `id` le fondateur de `parent` : même lignée.
    fn meme_lignee_que(m: &mut Monde, id: Identifiant, parent: Identifiant) {
        let fondateur = creature(m, parent).fondateur;
        creature_mut(m, id).fondateur = fondateur;
    }

    #[test]
    fn avec_la_regle_on_ne_mord_pas_sa_lignee_mais_les_autres_oui() {
        let dt = 0.0333333;
        // Mordu ? (règle active, même lignée, régime du mordeur)
        let mordu = |regle: bool, meme: bool, regime: f32| {
            let (mut m, mordeur, victime) = face_a_face(1.0, Vec2::new(102.6, 100.0), regime);
            m.config.predation.epargner_sa_lignee = regle;
            if meme {
                meme_lignee_que(&mut m, victime, mordeur);
            }
            let total = m.energie_totale_exacte();
            let avant = creature(&m, victime).energie;
            m.morsures(dt);
            assert_eq!(m.energie_totale_exacte(), total);
            let mordu = creature(&m, victime).energie < avant;
            assert_eq!(m.statistiques_predation().morsures, u64::from(mordu));
            mordu
        };
        // Carnivore pur.
        assert!(!mordu(true, true, 1.0), "règle : la lignée est épargnée");
        assert!(
            mordu(true, false, 1.0),
            "règle : une autre lignée est mordue"
        );
        assert!(
            mordu(false, true, 1.0),
            "sans la règle : la lignée est mordue"
        );
        // Herbivore à mâchoire : la règle ne dépend pas de la classe.
        assert!(!mordu(true, true, 0.0));
        assert!(mordu(true, false, 0.0));
    }

    #[test]
    fn avec_la_regle_la_vue_ne_montre_pas_sa_lignee() {
        // (petite créature, danger) vus par l'observateur (rayon 1,5), pour
        // une créature posée droit devant.
        let vu = |rayon: f32, arme: bool, regle: bool, meme: bool| {
            let mut m = monde_vide_predation();
            m.config.predation.epargner_sa_lignee = regle;
            let moi = poser_corps(&mut m, Vec2::new(100.0, 100.0), 1.5, false);
            let autre = poser_corps(&mut m, Vec2::new(108.0, 100.0), rayon, arme);
            if meme {
                meme_lignee_que(&mut m, autre, moi);
            }
            m.percevoir();
            let e = &creature(&m, moi).entrees;
            (e[1] > 0.0, e[2] > 0.0)
        };
        // Un petit : une proie, sauf de sa lignée avec la règle.
        assert_eq!(vu(1.0, false, true, false), (true, false));
        assert_eq!(vu(1.0, false, true, true), (false, false));
        assert_eq!(vu(1.0, false, false, true), (true, false));
        // Un gros armé : un danger, sauf de sa lignée avec la règle.
        assert_eq!(vu(2.0, true, true, false), (false, true));
        assert_eq!(vu(2.0, true, true, true), (false, false));
        assert_eq!(vu(2.0, true, false, true), (false, true));
    }

    #[test]
    fn avec_la_regle_le_releve_ne_compte_pas_sa_lignee_parmi_les_proies() {
        let compter = |regle: bool| {
            let mut m = monde_vide_predation();
            m.config.predation.epargner_sa_lignee = regle;
            let moi = poser_corps(&mut m, Vec2::new(100.0, 100.0), 1.5, true);
            poser_corps(&mut m, Vec2::new(103.0, 100.0), 1.0, false);
            let parent = poser_corps(&mut m, Vec2::new(97.0, 100.0), 1.0, false);
            meme_lignee_que(&mut m, parent, moi);
            let releves = m.bilans_vivantes();
            releves
                .iter()
                .find(|r| r.id == moi)
                .unwrap()
                .proies_a_portee
        };
        assert_eq!(compter(false), 2);
        assert_eq!(compter(true), 1);
    }

    #[test]
    fn le_releve_dit_si_le_tueur_est_de_la_lignee_de_sa_victime() {
        let tueur = |meme: bool| {
            let (mut m, mordeur, victime) = face_a_face(1.0, Vec2::new(102.6, 100.0), 1.0);
            m.activer_bilans_morts();
            if meme {
                meme_lignee_que(&mut m, victime, mordeur);
            }
            let v = creature_mut(&mut m, victime);
            let reste = v.energie - Energie(1);
            v.energie = Energie(1);
            m.reservoir += reste;
            m.morsures(0.0333333);
            m.morts();
            let bilans = m.prendre_bilans_morts();
            assert_eq!(bilans.len(), 1);
            bilans[0].tueur.expect("tuée : le tueur est noté")
        };
        // Sans la règle, on peut tuer dans sa lignée : c'est ce qu'on mesure.
        assert!(tueur(true).meme_lignee);
        assert!(!tueur(false).meme_lignee);
    }

    #[test]
    fn avec_la_regle_le_monde_reste_deterministe_et_ferme() {
        let mut config = config_evolution_vivante();
        config.predation = ConfigPredation {
            actif: true,
            proba_ajouter_machoire: 0.5,
            ..ConfigPredation::default()
        };
        config.croissance = crate::config::ConfigCroissance {
            fraction_naissance: 0.5,
            duree: 30.0,
            ..crate::config::ConfigCroissance::default()
        };
        let sans_regle = config.clone();
        config.predation.epargner_sa_lignee = true;
        let max = Energie::depuis_unites(8000.0);
        let mut a = monde(config.clone());
        let mut b = monde(config);
        let mut c = monde(sans_regle);
        for _ in 0..3_000 {
            a.pas();
            b.pas();
            c.pas();
            assert_eq!(a.energie_totale_exacte(), max, "pas {}", a.nombre_de_pas());
        }
        assert_eq!(a.empreinte(), b.empreinte());
        assert_ne!(a.empreinte(), c.empreinte(), "la règle change le monde");
    }

    #[test]
    fn epargner_sa_lignee_meme_classe_epargne_les_carnivores_mais_mord_les_herbivores() {
        let dt = 0.0333333;
        // Face-à-face entre un carnivore (1.0) et une victime de même lignée :
        // si la victime est herbivore, elle est mordue ; si elle est carnivore, elle est épargnée.
        let mordu = |regime_victime: f32, machoire_victime: bool| {
            let (mut m, mordeur, victime) = face_a_face(1.0, Vec2::new(102.6, 100.0), 1.0);
            m.config.predation.epargner_sa_lignee_meme_classe = true;
            meme_lignee_que(&mut m, victime, mordeur);
            let v = creature_mut(&mut m, victime);
            v.genome.regime = regime_victime;
            v.genome.machoire = if machoire_victime {
                Some(crate::genome::Machoire { taille: 0.5 })
            } else {
                None
            };
            let avant = v.energie;
            m.morsures(dt);
            creature(&m, victime).energie < avant
        };
        assert!(
            mordu(0.0, false),
            "herbivore de même lignée : mordu (ferme la faille d'immunité)"
        );
        assert!(!mordu(1.0, true), "carnivore de même lignée : épargné");
    }

    #[test]
    fn le_vieillissement_augmente_les_depenses_et_garde_le_cycle_ferme() {
        let mut config = config_evolution_vivante();
        config.croissance = crate::config::ConfigCroissance {
            fraction_naissance: 0.5,
            duree: 30.0,
            cout_proportionnel: true,
        };
        config.vieillissement = crate::config::ConfigVieillissement {
            debut: 10.0,
            periode_metabolisme: 10.0,
            duree_affaiblissement: 20.0,
            force_min: 0.3,
            selon_taille: true,
        };
        let sans_vieillissement = ConfigMonde {
            vieillissement: crate::config::ConfigVieillissement::default(),
            ..config.clone()
        };
        let max = Energie::depuis_unites(config.energie_totale_max);
        let mut a = monde(config.clone());
        let mut b = monde(config);
        let mut c = monde(sans_vieillissement);
        for _ in 0..3_000 {
            a.pas();
            b.pas();
            c.pas();
            assert_eq!(a.energie_totale_exacte(), max, "pas {}", a.nombre_de_pas());
        }
        assert_eq!(a.empreinte(), b.empreinte(), "déterministe");
        assert_ne!(a.empreinte(), c.empreinte(), "le vieillissement a un effet");
    }

    #[test]
    fn les_carcasses_pourrissent_et_rendent_leur_energie_au_reservoir() {
        let mut config = ConfigMonde::default();
        config.predation.actif = true;
        config.predation.duree_carcasse = 1.0; // 1 s = 30 pas
        config.debit_nourriture = 0.0;
        config.granules_initiales = 0;
        config.creatures.nombre = 0;
        let max = Energie::depuis_unites(config.energie_totale_max);
        let mut m = monde(config);

        // Pose une plante et une carcasse (énergie prise dans le réservoir).
        m.reservoir -= m.energie_par_granule;
        m.creer_granule(Vec2::new(50.0, 50.0), OrigineGranule::Repousse);
        m.reservoir -= m.energie_par_granule;
        m.creer_granule(Vec2::new(60.0, 60.0), OrigineGranule::Carcasse);
        assert_eq!(m.granules.len(), 2);
        assert_eq!(m.energie_totale_exacte(), max);

        // À mi-vie (15 pas ≈ 0,5 s) : la carcasse est encore là, fraîcheur ≈ 0,5.
        for _ in 0..15 {
            m.pas();
            assert_eq!(m.energie_totale_exacte(), max);
        }
        assert_eq!(m.granules.len(), 2);
        let age_s = m.granules[1].age as f32 * m.config.pas_de_temps;
        let fraicheur = m.config.predation.fraicheur_carcasse(age_s);
        assert!((fraicheur - 0.5).abs() < 0.05, "fraîcheur={fraicheur}");

        // Passé 1 s (31 pas au total) : la carcasse a pourri et disparu, la
        // plante est toujours là, et l'énergie totale reste exacte.
        for _ in 0..16 {
            m.pas();
            assert_eq!(m.energie_totale_exacte(), max);
        }
        assert_eq!(m.granules.len(), 1);
        assert_eq!(m.granules[0].origine, OrigineGranule::Repousse);
        assert_eq!(m.energie_granules(), m.energie_par_granule);
    }

    #[test]
    fn le_cout_du_froid_penalise_les_petits_au_nord_et_garde_le_cycle_ferme() {
        let mut config = ConfigMonde {
            largeur: 100.0,
            hauteur: 100.0,
            cout_froid_nord: 0.8,
            debit_nourriture: 0.0,
            granules_initiales: 0,
            ..ConfigMonde::default()
        };
        config.creatures.nombre = 0;
        let max = Energie::depuis_unites(config.energie_totale_max);
        let mut m = monde(config);

        // Deux petites créatures (rayon 1,0) : une au sud (y = 5), une au nord (y = 95).
        let sud = poser_corps(&mut m, Vec2::new(50.0, 5.0), 1.0, false);
        let nord_petite = poser_corps(&mut m, Vec2::new(50.0, 95.0), 1.0, false);
        // Une grosse créature (rayon 1,5) au nord (y = 95).
        let nord_grosse = poser_corps(&mut m, Vec2::new(60.0, 95.0), 1.5, false);

        for _ in 0..30 {
            m.pas();
            assert_eq!(m.energie_totale_exacte(), max);
        }
        let dep_sud = creature(&m, sud).bilan.depense_totale;
        let dep_nord_petite = creature(&m, nord_petite).bilan.depense_totale;
        let dep_nord_grosse = creature(&m, nord_grosse).bilan.depense_totale;
        assert!(
            dep_nord_petite > dep_sud,
            "au nord, une petite dépense plus qu'au sud ({dep_nord_petite} > {dep_sud})"
        );
        assert!(
            dep_nord_petite > dep_nord_grosse,
            "au nord, avec cout_froid_nord=0.8, une petite (1,0) dépense plus qu'une grosse (1,5) ({dep_nord_petite} > {dep_nord_grosse})"
        );
    }

    #[test]
    fn vie_interieure_faim_peur_fatigue_et_essoufflement() {
        use crate::config::ConfigVieInterieure;
        use crate::genome::{CableGene, EtatInterne};

        // 1. Faim & peur (visuelle + morsure + décroissance) + prédateur au sommet.
        let mut cfg = ConfigMonde {
            granules_initiales: 0,
            debit_nourriture: 0.0,
            predation: ConfigPredation {
                actif: true,
                ..ConfigPredation::default()
            },
            vie_interieure: ConfigVieInterieure {
                actif: true,
                ..ConfigVieInterieure::default()
            },
            ..ConfigMonde::default()
        };
        cfg.creatures.nombre = 0;
        let mut m = monde(cfg);
        let proie = poser_corps(&mut m, Vec2::new(50.0, 50.0), 1.0, false);
        let predateur = poser_corps(&mut m, Vec2::new(56.0, 50.0), 1.8, true);

        let faim_0 = creature(&m, proie).faim;
        for _ in 0..10 {
            m.pas();
        }
        let c_proie = creature(&m, proie);
        let c_pred = creature(&m, predateur);
        assert!(
            c_proie.faim > faim_0,
            "la faim monte quand l'énergie baisse ({} > {faim_0})",
            c_proie.faim
        );
        assert!(
            c_proie.peur > 0.2,
            "la proie voit le prédateur devant elle : peur = {}",
            c_proie.peur
        );
        assert_eq!(
            c_pred.peur, 0.0,
            "le gros prédateur au sommet n'a aucun danger devant lui"
        );
        // Vérifier que les 3 entrées internes sont bien remplies en fin de vecteur `entrees`.
        assert_eq!(c_proie.entrees.len(), 9, "2 yeux × 3 canaux + 3 internes");
        assert_eq!(c_proie.entrees[6], c_proie.faim);
        assert_eq!(c_proie.entrees[7], c_proie.peur);
        assert_eq!(c_proie.entrees[8], c_proie.fatigue);

        // Retirer le prédateur de la vue (le tourner ou l'éloigner) : la peur décroît doucement.
        let peur_avant = c_proie.peur;
        let rang_pred = m.creatures.iter().position(|c| c.id == predateur).unwrap();
        m.creatures[rang_pred].corps.position = Vec2::new(180.0, 180.0);
        m.grille_corps_a_jour = false;
        for _ in 0..30 {
            m.pas();
        }
        let peur_apres = creature(&m, proie).peur;
        assert!(
            peur_apres > 0.0 && peur_apres < peur_avant,
            "la peur décroît doucement sans danger ({peur_apres} < {peur_avant})"
        );

        // 2. Fatigue au sprint (effort = 1.0) vs repos (effort = 0.0) + essoufflement.
        let mut cfg_sprint = ConfigMonde {
            granules_initiales: 0,
            debit_nourriture: 0.0,
            vie_interieure: ConfigVieInterieure {
                actif: true,
                duree_sprint: 2.0,
                duree_repos: 2.0,
                penalite_fatigue: 0.4,
                ..ConfigVieInterieure::default()
            },
            ..ConfigMonde::default()
        };
        cfg_sprint.creatures.nombre = 0;
        let mut ms = monde(cfg_sprint.clone());
        let mut g_sprint = Genome::immobile(&ms.config.creatures);
        g_sprint.biais_sorties = [1.0, 1.0]; // sprint à fond (effort = 1.0)
        // Vérifier aussi qu'un câble depuis RefNeurone::Interne se valide et se compile.
        g_sprint.cables.push(CableGene {
            source: RefNeurone::Interne {
                etat: EtatInterne::Fatigue,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 0.0,
            actif: true,
        });
        assert!(g_sprint.valider().is_ok());
        assert!(ms.ajouter_creature(
            Vec2::new(20.0, 50.0),
            0.0,
            g_sprint,
            false,
            OrigineCreature::Depart
        ));
        let id_s = ms.creatures[0].id;
        for _ in 0..30 {
            ms.pas();
        }
        let v_frais = creature(&ms, id_s).corps.vitesse.norme();
        let fat_1s = creature(&ms, id_s).fatigue;
        assert!(fat_1s > 0.4, "fatigue après 1 s de sprint : {fat_1s}");
        for _ in 0..60 {
            ms.pas();
        }
        let fat_3s = creature(&ms, id_s).fatigue;
        let v_epuise = creature(&ms, id_s).corps.vitesse.norme();
        assert!(
            (fat_3s - 1.0).abs() < 1e-4,
            "fatigue saturée à 1 : {fat_3s}"
        );
        assert!(
            v_epuise < v_frais * 0.85,
            "l'essoufflement réduit la vitesse ({v_epuise} < {v_frais})"
        );
    }

    #[test]
    fn vie_interieure_conserve_l_energie_est_deterministe_et_exporte_ses_etats() {
        use crate::config::ConfigVieInterieure;

        let make = || {
            let mut c = ConfigMonde {
                graine: 77,
                largeur: 80.0,
                hauteur: 80.0,
                energie_totale_max: 25_000.0,
                debit_nourriture: 25.0,
                granules_initiales: 200,
                ..ConfigMonde::default()
            };
            c.evolution.actif = true;
            c.evolution.population_initiale = 30;
            c.evolution.population_min = 12;
            c.evolution.population_max = 120;
            c.evolution.proba_ajouter_cable = 0.5;
            c.predation.actif = true;
            c.vie_interieure = ConfigVieInterieure {
                actif: true,
                ..ConfigVieInterieure::default()
            };
            c
        };

        let mut a = Monde::nouveau(make()).unwrap();
        let mut b = Monde::nouveau(make()).unwrap();
        b.activer_journal();
        let budget = Energie::depuis_unites(25_000.0);

        for _ in 0..300 {
            a.pas();
            b.pas();
            assert_eq!(a.energie_totale_exacte(), budget);
        }
        assert_eq!(
            a.empreinte(),
            b.empreinte(),
            "déterminisme strict et invariance du journal avec vie intérieure"
        );

        // Vérifier que l'export + import manuel préserve bien [faim, peur, fatigue].
        a.creatures[0].faim = 0.42;
        a.creatures[0].peur = 0.77;
        a.creatures[0].fatigue = 0.33;
        let id_src = a.creatures[0].id;
        let export = a.exporter_creature(id_src, "savane").unwrap();
        assert_eq!(export.etats_internes, Some(vec![0.42, 0.77, 0.33]));
        let id_dst = b.importer_creature_manuelle(&export).unwrap();
        let imp = creature(&b, id_dst);
        assert_eq!((imp.faim, imp.peur, imp.fatigue), (0.42, 0.77, 0.33));
        assert_eq!(b.energie_totale_exacte(), budget);
    }

    #[test]
    fn ctrnn_memoire_persistante_cycles_saisons_et_export() {
        use crate::config::ConfigVieInterieure;
        use crate::genome::{CableGene, NeuroneCache};

        // 1. Un neurone caché CTRNN avec auto-boucle et grand tau (2 s) retient
        //    son état bien après le retour à zéro des entrées, et reste dans [-1, 1].
        let mut cfg = ConfigMonde {
            graine: 12,
            largeur: 100.0,
            hauteur: 100.0,
            granules_initiales: 0,
            debit_nourriture: 0.0,
            gradient_nord_sud: 0.8,
            periode_saison_nourriture: 120.0,
            vie_interieure: ConfigVieInterieure {
                actif: true,
                memoire_recurrente: true,
                ..ConfigVieInterieure::default()
            },
            ..ConfigMonde::default()
        };
        cfg.creatures.nombre = 0;
        let mut m = monde(cfg);
        let mut g = Genome::immobile(&m.config.creatures);
        let id_cache = g.nouvel_identifiant();
        g.neurones_caches.push(NeuroneCache {
            id: id_cache,
            biais: 0.0,
            tau: 2.0,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Cache { id: id_cache },
            cible: RefNeurone::Cache { id: id_cache },
            poids: 0.8,
            actif: true,
        });
        g.cables.push(CableGene {
            source: RefNeurone::Cache { id: id_cache },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 1.0,
            actif: true,
        });
        assert!(g.valider().is_ok());
        assert!(m.ajouter_creature(
            Vec2::new(50.0, 50.0),
            0.0,
            g,
            false,
            OrigineCreature::Depart
        ));
        let id = m.creatures[0].id;
        // Injecter un souvenir h = 0.8 puis simuler 1 s : doit décroître doucement sans s'effacer.
        m.creatures[0].etats_caches[0] = 0.8;
        for _ in 0..30 {
            m.pas();
        }
        let h_apres = creature(&m, id).etats_caches[0];
        assert!(
            h_apres > 0.3 && h_apres < 0.8,
            "le neurone CTRNN garde sa mémoire sur 1 s (h = {h_apres})"
        );
        // Export & import préservent les états cachés CTRNN.
        let exp = m.exporter_creature(id, "savane").unwrap();
        assert_eq!(exp.etats_caches, Some(vec![h_apres]));
        let id2 = m.importer_creature_manuelle(&exp).unwrap();
        assert_eq!(creature(&m, id2).etats_caches, vec![h_apres]);

        // 2. Saisons rapides + évolution CTRNN : énergie exacte, déterminisme et
        //    invariance du journal, + mutations CTRNN valides.
        let make = || {
            let mut c = ConfigMonde {
                graine: 99,
                largeur: 80.0,
                hauteur: 80.0,
                energie_totale_max: 25_000.0,
                debit_nourriture: 30.0,
                granules_initiales: 200,
                gradient_nord_sud: 0.8,
                periode_saison_nourriture: 120.0,
                ..ConfigMonde::default()
            };
            c.evolution.actif = true;
            c.evolution.population_initiale = 30;
            c.evolution.population_min = 12;
            c.evolution.population_max = 120;
            c.evolution.proba_ajouter_cable = 0.4;
            c.evolution.proba_inserer_neurone = 0.2;
            c.predation.actif = true;
            c.vie_interieure = ConfigVieInterieure {
                actif: true,
                memoire_recurrente: true,
                ..ConfigVieInterieure::default()
            };
            c
        };
        let mut a = Monde::nouveau(make()).unwrap();
        let mut b = Monde::nouveau(make()).unwrap();
        b.activer_journal();
        let budget = Energie::depuis_unites(25_000.0);
        for _ in 0..300 {
            a.pas();
            b.pas();
            assert_eq!(a.energie_totale_exacte(), budget);
        }
        assert_eq!(
            a.empreinte(),
            b.empreinte(),
            "CTRNN + saisons rapides : déterministe et invariant au journal"
        );
    }

    #[test]
    fn terrain_et_climat_conservent_l_energie_et_restent_deterministes() {
        use crate::config::ConfigClimat;
        use crate::terrain::{ConfigTerrain, ProfilTerrain};

        let make = || {
            let mut c = ConfigMonde {
                graine: 77,
                largeur: 200.0,
                hauteur: 200.0,
                energie_totale_max: 40_000.0,
                debit_nourriture: 35.0,
                granules_initiales: 250,
                gradient_nord_sud: 0.7,
                periode_saison_nourriture: 180.0,
                terrain: ConfigTerrain {
                    actif: true,
                    profil: ProfilTerrain::ForetRiviere,
                    resolution: 48,
                    ..ConfigTerrain::default()
                },
                climat: ConfigClimat {
                    duree_jour: 120.0,
                    lumiere_nuit_min: 0.20,
                    froid_nuit: 0.35,
                    cout_vision_nocturne: 0.35,
                    amplitude_saison_debit: 0.35,
                    ..ConfigClimat::default()
                },
                ..ConfigMonde::default()
            };
            c.evolution.actif = true;
            c.evolution.population_initiale = 40;
            c.evolution.population_min = 12;
            c.evolution.population_max = 150;
            c.predation.actif = true;
            c.vie_interieure.actif = true;
            c.vie_interieure.memoire_recurrente = true;
            c
        };
        let mut a = Monde::nouveau(make()).unwrap();
        let mut b = Monde::nouveau(make()).unwrap();
        let budget = Energie::depuis_unites(40_000.0);
        let terrain = a.terrain().expect("terrain actif").clone();
        // Aucune créature ne démarre dans l'eau.
        assert!(
            a.creatures()
                .iter()
                .all(|cr| !terrain.est_dans_l_eau(cr.corps.position))
        );
        // Aucune granule ne démarre dans l'eau.
        assert!(
            a.granules()
                .iter()
                .all(|g| !terrain.est_dans_l_eau(g.position))
        );

        for _ in 0..300 {
            a.pas();
            b.pas();
            assert_eq!(a.energie_totale_exacte(), budget);
        }
        assert_eq!(
            a.empreinte(),
            b.empreinte(),
            "terrain + climat déterministe"
        );
        assert!(
            a.creatures()
                .iter()
                .all(|cr| !terrain.est_dans_l_eau(cr.corps.position)),
            "aucune créature terrestre ne doit finir dans l'eau"
        );
    }

    #[test]
    fn flore_conservation_energie_et_apprentissage_deltanet() {
        let make = || {
            let mut c = ConfigMonde {
                graine: 8301,
                largeur: 80.0,
                hauteur: 80.0,
                energie_totale_max: 30_000.0,
                granules_initiales: 160,
                debit_nourriture: 10.0,
                ..ConfigMonde::default()
            };
            c.creatures.nombre = 16;
            c.predation.actif = true;
            c.vie_interieure.actif = true;
            c.flore.actif = true;
            c.flore.part_fruits = 0.25;
            c.flore.part_toxiques = 0.25;
            c.flore.espece_fruit = 1;
            c.flore.espece_toxique = 2;
            c.flore.cout_toxine = 18.0;
            c
        };
        let mut a = Monde::nouveau(make()).unwrap();
        let mut b = Monde::nouveau(make()).unwrap();
        let budget = Energie::depuis_unites(30_000.0);

        // Les 3 variétés attendues (0 herbe, 1 fruit or, 2 baie pourpre toxique) sont présentes.
        assert!(a.granules().iter().any(|g| g.espece == 0));
        assert!(a.granules().iter().any(|g| g.espece == 1));
        assert!(a.granules().iter().any(|g| g.espece == 2));

        // Donner de la plasticité DeltaNet à la moitié des créatures.
        for (i, cr) in a.creatures.iter_mut().enumerate() {
            if i % 2 == 0 {
                cr.genome.plasticite_delta = 0.85;
            }
        }
        for (i, cr) in b.creatures.iter_mut().enumerate() {
            if i % 2 == 0 {
                cr.genome.plasticite_delta = 0.85;
            }
        }

        for _ in 0..300 {
            a.pas();
            b.pas();
            assert_eq!(a.energie_totale_exacte(), budget);
        }
        assert_eq!(
            a.empreinte(),
            b.empreinte(),
            "flore + DeltaNet doit être 100 % déterministe"
        );

        // Vérifier l'apprentissage en un coup et la sérialisation d'une mémoire non vide.
        let cr = &mut a.creatures[0];
        cr.genome.plasticite_delta = 0.90;
        cr.memoire_delta.apprendre_repas(2, -1.0, 0.90, 0.995);
        assert!(cr.memoire_delta.predire_valence(2) <= -0.85);
        let exp = crate::export::CreatureExportee::depuis_creature(cr, "savane".into());
        assert!(exp.memoire_delta.is_some());
        assert!(exp.valider().is_ok());

        let mut accueil = Monde::nouveau(make()).unwrap();
        let id_imp = accueil
            .importer_creature_manuelle(&exp)
            .expect("import avec mémoire DeltaNet");
        let imp = accueil.creatures().iter().find(|c| c.id == id_imp).unwrap();
        assert_eq!(imp.memoire_delta, cr.memoire_delta);
        assert_eq!(accueil.energie_totale_exacte(), budget);
    }

    #[test]
    fn carapace_reduit_degats_morsure_et_meute_la_perce_en_conservant_energie() {
        let make_monde = |carapace: f32, nb_predateurs: u32| {
            let mut c = ConfigMonde {
                graine: 8310,
                largeur: 60.0,
                hauteur: 60.0,
                energie_totale_max: 20_000.0,
                granules_initiales: 0,
                debit_nourriture: 0.0,
                ..ConfigMonde::default()
            };
            c.predation.actif = true;
            c.predation.force_morsure = 60.0;
            c.predation.portee_machoire = 2.0;
            c.social.actif = true;
            c.social.reduction_degats_carapace = 0.75;
            c.social.surcout_masse_carapace = 1.0;
            c.social.rayon_meute = 14.0;
            c.social.bonus_meute = 0.75;

            let mut g_proie = Genome::immobile(&c.creatures);
            g_proie.rayon = 1.0;
            g_proie.carapace = carapace;
            let mut g_pred = Genome::immobile(&c.creatures);
            g_pred.rayon = 1.5;
            g_pred.machoire = Some(crate::genome::Machoire { taille: 1.0 });
            g_pred.regime = 1.0;

            let (mut monde, _) =
                Monde::nouveau_avec_population(c, vec![(g_proie, 1), (g_pred, nb_predateurs)])
                    .unwrap();
            // Placer la proie au centre et les prédateurs juste à portée de mâchoire.
            monde.creatures[0].corps.position = Vec2::new(30.0, 30.0);
            monde.creatures[0].corps.orientation = 0.0;
            // Prédateur 1 juste à gauche face à la proie.
            monde.creatures[1].corps.position = Vec2::new(27.3, 30.0);
            monde.creatures[1].corps.orientation = 0.0;
            if nb_predateurs >= 2 {
                // Prédateur 2 présent en soutien dans `rayon_meute`, mais hors portée de morsure directe
                // pour isoler strictement l'effet tenaille sur les dégâts du prédateur 1.
                monde.creatures[2].corps.position = Vec2::new(36.0, 30.0);
                monde.creatures[2].corps.orientation = std::f32::consts::PI;
            }
            monde.grille_corps_a_jour = false;
            monde
        };

        let mut m_nu = make_monde(0.0, 1);
        let mut m_blinde_solo = make_monde(1.0, 1);
        let mut m_blinde_meute = make_monde(1.0, 2);
        let budget = Energie::depuis_unites(20_000.0);

        // Masse doublée à carapace = 1.0.
        assert!(
            (m_blinde_solo.creatures[0].corps.masse - 2.0 * m_nu.creatures[0].corps.masse).abs()
                < 1e-4
        );

        m_nu.pas();
        m_blinde_solo.pas();
        m_blinde_meute.pas();

        assert_eq!(m_nu.energie_totale_exacte(), budget);
        assert_eq!(m_blinde_solo.energie_totale_exacte(), budget);
        assert_eq!(m_blinde_meute.energie_totale_exacte(), budget);

        let degats_nu = m_nu.creatures[0].bilan.perdu_morsures.milliemes();
        let degats_solo = m_blinde_solo.creatures[0].bilan.perdu_morsures.milliemes();
        let degats_meute = m_blinde_meute.creatures[0].bilan.perdu_morsures.milliemes();
        assert!(degats_nu > 0, "la morsure doit infliger des dégâts");
        assert!(
            degats_solo * 3 < degats_nu,
            "la carapace 1.0 doit réduire les dégâts d'environ 75 % (nu={degats_nu}, solo={degats_solo})"
        );
        assert!(
            degats_meute > degats_solo * 2,
            "un allié de meute proche doit réduire l'efficacité de la carapace (solo={degats_solo}, meute={degats_meute})"
        );
    }

    #[test]
    fn canal_allie_cri_acoustique_conservation_energie_et_determinisme() {
        let make = || {
            let mut c = ConfigMonde {
                graine: 8311,
                largeur: 120.0,
                hauteur: 120.0,
                energie_totale_max: 25_000.0,
                granules_initiales: 40,
                debit_nourriture: 4.0,
                ..ConfigMonde::default()
            };
            c.predation.actif = true;
            c.vie_interieure.actif = true;
            c.social.actif = true;
            c.social.portee_cri = 45.0;
            c.social.poids_presence_allie = 0.35;
            c.social.cout_cri = 0.20;

            let mut g_ecoute = Genome::immobile(&c.creatures);
            // Câbler le canal Allie (3) des deux yeux vers les déplaceurs pour qu'il soit lu.
            g_ecoute.cables.push(crate::genome::CableGene {
                source: RefNeurone::Entree {
                    paire: 1,
                    cote: Cote::Gauche,
                    canal: 3,
                },
                cible: RefNeurone::Sortie { cote: Cote::Droite },
                poids: 1.0,
                actif: true,
            });
            g_ecoute.cables.push(crate::genome::CableGene {
                source: RefNeurone::Entree {
                    paire: 1,
                    cote: Cote::Droite,
                    canal: 3,
                },
                cible: RefNeurone::Sortie { cote: Cote::Gauche },
                poids: 1.0,
                actif: true,
            });

            let mut g_crieur = Genome::immobile(&c.creatures);
            g_crieur.biais_cri = 1.0; // crie à plein volume (1.0)

            let (mut monde, _) =
                Monde::nouveau_avec_population(c, vec![(g_ecoute, 1), (g_crieur, 1)]).unwrap();
            // Placer le crieur à 30 u devant l'écouteur : au-delà de la vue directe (15 u),
            // mais dans `portee_cri` (45 u) !
            monde.creatures[0].corps.position = Vec2::new(20.0, 60.0);
            monde.creatures[0].corps.orientation = 0.0;
            monde.creatures[1].corps.position = Vec2::new(50.0, 60.0);
            monde.creatures[1].corps.orientation = 0.0;
            monde.grille_corps_a_jour = false;
            monde
        };

        let mut a = make();
        let mut b = make();
        let budget = Energie::depuis_unites(25_000.0);

        // Pas 1 : le crieur active son cri = 1.0. Pas 2 : l'écouteur entend le cri à 30 u !
        a.pas();
        b.pas();
        assert!((a.creatures[1].cri - 1.0).abs() < 1e-6);
        assert_eq!(a.creatures[0].cri, 0.0);
        a.pas();
        b.pas();

        let nombre_canaux = a.config().nombre_canaux();
        assert_eq!(nombre_canaux, 4);
        let allie_g = a.creatures[0].entrees[crate::perception::numero_entree(0, 3, nombre_canaux)];
        let allie_d = a.creatures[0].entrees[crate::perception::numero_entree(1, 3, nombre_canaux)];
        assert!(
            allie_g > 0.1 && allie_d > 0.1,
            "le cri à 30 u doit être perçu sur le canal Allie au-delà de la vue directe (g={allie_g}, d={allie_d})"
        );

        for _ in 0..120 {
            a.pas();
            b.pas();
            assert_eq!(a.energie_totale_exacte(), budget);
        }
        assert_eq!(
            a.empreinte(),
            b.empreinte(),
            "le mode social (carapace + canal allié + cri) doit être 100 % déterministe"
        );
    }

    #[test]
    fn vie_aquatique_terrestre_amphibie_aquatique_algues_et_determinisme() {
        let make = || {
            let mut c = ConfigMonde {
                graine: 8320,
                largeur: 200.0,
                hauteur: 200.0,
                energie_totale_max: 40_000.0,
                granules_initiales: 200,
                debit_nourriture: 12.0,
                ..ConfigMonde::default()
            };
            c.terrain.actif = true;
            c.terrain.profil = crate::terrain::ProfilTerrain::SavaneLac;
            c.terrain.resolution = 32;
            c.terrain.vie_aquatique = true;
            c.terrain.fertilite_aquatique = 0.90;

            let mut g_ter = Genome::braitenberg(&c.creatures);
            g_ter.aquatique = 0.0;
            let mut g_amp = Genome::braitenberg(&c.creatures);
            g_amp.aquatique = 0.5;
            let mut g_aqu = Genome::braitenberg(&c.creatures);
            g_aqu.aquatique = 1.0;

            Monde::nouveau_avec_population(c, vec![(g_ter, 4), (g_amp, 4), (g_aqu, 4)])
                .unwrap()
                .0
        };

        let mut a = make();
        let mut b = make();
        let budget = Energie::depuis_unites(40_000.0);

        // Des algues (granules sous le niveau de l'eau) doivent apparaître dans le lac.
        let terrain = a.terrain().unwrap().clone();
        assert!(
            a.granules()
                .iter()
                .any(|g| terrain.est_dans_l_eau(g.position)),
            "la vie aquatique doit faire pousser des algues dans le lac"
        );
        // Vérifier le compromis de propulsion terre vs eau.
        let pos_eau = a
            .creatures()
            .iter()
            .find(|cr| cr.genome.aquatique > 0.8)
            .unwrap()
            .corps
            .position;
        assert!(
            terrain.est_dans_l_eau(pos_eau),
            "une créature aquatique pure doit naître dans l'eau"
        );
        assert!(
            terrain.facteur_propulsion(pos_eau, 0.0, 1.0)
                > terrain.facteur_propulsion(pos_eau, 0.0, 0.5),
            "un aquatique pur nage plus vite qu'un amphibie dans l'eau"
        );

        for _ in 0..180 {
            a.pas();
            b.pas();
            assert_eq!(a.energie_totale_exacte(), budget);
        }

        // Chaque créature reste dans son milieu autorisé.
        for cr in a.creatures() {
            if cr.genome.aquatique < 0.25 {
                assert!(
                    !terrain.est_dans_l_eau(cr.corps.position),
                    "un terrestre pur ne doit jamais finir dans l'eau"
                );
            } else if cr.genome.aquatique > 0.75 {
                assert!(
                    terrain.est_dans_l_eau(cr.corps.position),
                    "un aquatique pur doit rester dans l'eau"
                );
            }
        }
        assert_eq!(
            a.empreinte(),
            b.empreinte(),
            "la vie aquatique doit être 100 % déterministe"
        );
    }

    #[test]
    fn vol_3d_decollage_immunite_sol_conservation_energie_et_determinisme() {
        let make = || {
            let mut c = ConfigMonde {
                graine: 9001,
                largeur: 120.0,
                hauteur: 120.0,
                energie_totale_max: 30_000.0,
                granules_initiales: 0,
                debit_nourriture: 0.0,
                ..ConfigMonde::default()
            };
            c.predation.actif = true;
            c.predation.force_morsure = 60.0;
            c.predation.portee_machoire = 2.5;
            c.terrain.actif = true;
            c.terrain.profil = crate::terrain::ProfilTerrain::SavaneLac;
            c.terrain.resolution = 24;
            c.vol.actif = true;

            let mut g_oiseau = Genome::immobile(&c.creatures);
            g_oiseau.rayon = 1.0;
            g_oiseau.vol = 0.90;
            g_oiseau.biais_sorties = [0.8, 0.8]; // vole activement

            let mut g_pred = Genome::immobile(&c.creatures);
            g_pred.rayon = 1.5;
            g_pred.machoire = Some(crate::genome::Machoire { taille: 1.0 });
            g_pred.regime = 1.0;
            g_pred.vol = 0.0; // prédateur terrestre au sol

            let (mut monde, _) =
                Monde::nouveau_avec_population(c, vec![(g_oiseau, 1), (g_pred, 1)]).unwrap();
            monde.creatures[0].corps.position = Vec2::new(60.0, 60.0);
            monde.creatures[0].corps.orientation = 0.0;
            monde.creatures[0].hauteur_vol = 8.0; // déjà en vol
            monde.creatures[1].corps.position = Vec2::new(58.0, 60.0);
            monde.creatures[1].corps.orientation = 0.0;
            monde.grille_corps_a_jour = false;
            monde
        };

        let mut a = make();
        let mut b = make();
        let budget = Energie::depuis_unites(30_000.0);

        for _ in 0..90 {
            a.pas();
            b.pas();
            assert_eq!(a.energie_totale_exacte(), budget);
        }

        // L'oiseau en altitude reste hors d'atteinte du prédateur au sol et vole haut.
        assert!(
            a.creatures[0].hauteur_vol > 5.0,
            "l'oiseau doit maintenir son altitude de vol ({})",
            a.creatures[0].hauteur_vol
        );
        assert_eq!(
            a.creatures[0].bilan.perdu_morsures,
            Energie::ZERO,
            "un prédateur terrestre ne doit pas pouvoir mordre un oiseau en altitude"
        );
        assert_eq!(
            a.empreinte(),
            b.empreinte(),
            "le vol 3D doit être 100 % déterministe"
        );
    }

    #[test]
    fn oiseau_se_fatigue_en_vol_et_doit_se_poser_pour_se_reposer() {
        let mut c = ConfigMonde {
            graine: 902,
            largeur: 160.0,
            hauteur: 160.0,
            energie_totale_max: 40_000.0,
            granules_initiales: 0,
            debit_nourriture: 0.0,
            ..ConfigMonde::default()
        };
        c.vie_interieure.actif = true;
        c.vie_interieure.duree_sprint = 10.0;
        c.vie_interieure.duree_repos = 6.0;
        c.vol.actif = true;

        let mut g_oiseau = Genome::immobile(&c.creatures);
        g_oiseau.rayon = 1.0;
        g_oiseau.vol = 0.90;
        g_oiseau.biais_sorties = [0.45, 0.45]; // effort modéré (< seuil 0,5) mais en vol !

        let (mut monde, _) = Monde::nouveau_avec_population(c, vec![(g_oiseau, 1)]).unwrap();
        monde.creatures[0].corps.position = Vec2::new(80.0, 80.0);
        monde.creatures[0].hauteur_vol = 10.0;
        let diff = Energie::depuis_unites(200.0) - monde.creatures[0].energie;
        monde.creatures[0].energie = Energie::depuis_unites(200.0);
        monde.ajuster_reservoir(Energie(-diff.milliemes()));

        let mut a_atterri = false;
        for _ in 0..900 {
            // 30 s simulées : la fatigue de vol doit forcer l'atterrissage.
            monde.pas();
            if monde.creatures[0].hauteur_vol <= 0.5 {
                a_atterri = true;
                break;
            }
        }
        assert!(
            a_atterri,
            "un oiseau en vol continu doit accumuler de la fatigue et finir par se poser (fatigue={}, h={})",
            monde.creatures[0].fatigue, monde.creatures[0].hauteur_vol
        );
    }

    #[test]
    fn oiseau_ne_peut_pas_brouter_les_algues_immergees() {
        let mut c = ConfigMonde {
            graine: 903,
            largeur: 120.0,
            hauteur: 120.0,
            energie_totale_max: 30_000.0,
            granules_initiales: 0,
            debit_nourriture: 0.0,
            ..ConfigMonde::default()
        };
        c.terrain.actif = true;
        c.terrain.profil = crate::terrain::ProfilTerrain::SavaneLac;
        c.terrain.resolution = 24;
        c.terrain.vie_aquatique = true;
        c.vol.actif = true;

        let mut g_oiseau = Genome::immobile(&c.creatures);
        g_oiseau.rayon = 1.0;
        g_oiseau.vol = 0.85;
        g_oiseau.aquatique = 0.50;

        let (mut monde, _) = Monde::nouveau_avec_population(c, vec![(g_oiseau, 1)]).unwrap();
        // Trouver un point immergé dans le lac de savane.
        let terrain = monde.terrain.as_ref().unwrap();
        let mut pos_eau = None;
        for ix in 1..24 {
            for iy in 1..24 {
                let p = Vec2::new(ix as f32 * 5.0, iy as f32 * 5.0);
                if terrain.est_dans_l_eau(p) {
                    pos_eau = Some(p);
                    break;
                }
            }
            if pos_eau.is_some() {
                break;
            }
        }
        let pos_eau = pos_eau.expect("le lac de savane doit contenir de l'eau");
        monde.creatures[0].corps.position = pos_eau;
        monde.creatures[0].hauteur_vol = 0.0;
        monde.granules.push(Granule {
            id: 9999,
            position: pos_eau,
            energie: Energie::depuis_unites(10.0),
            origine: OrigineGranule::Depart,
            espece: 0,
            age: 0,
            retiree: false,
        });
        let r_g = monde.config.rayon_granule;
        monde.grille_granules.inserer(9999, pos_eau, r_g);
        monde.ajuster_reservoir(Energie::depuis_unites(-10.0));

        monde.pas();
        assert_eq!(
            monde.granules.len(),
            1,
            "un oiseau ne doit pas pouvoir manger une algue immergée"
        );
    }

    #[test]
    fn reproduction_sexuee_conserve_l_energie_et_partage_le_cout() {
        let mut c = ConfigMonde {
            graine: 101,
            largeur: 80.0,
            hauteur: 80.0,
            energie_totale_max: 10_000.0,
            granules_initiales: 0,
            debit_nourriture: 0.0,
            ..ConfigMonde::default()
        };
        c.creatures.energie_initiale = 30.0;
        c.creatures.energie_max = 200.0;
        c.creatures.energie_corps = 15.0;
        c.evolution.actif = true;
        c.evolution.seuil_reproduction = 80.0;
        c.evolution.age_min_reproduction = 0.0;
        c.evolution.cout_reproduction = 10.0;
        c.evolution.population_min = 0;
        c.evolution.population_max = 20;
        c.reproduction.actif = true;
        c.reproduction.rayon_accouplement = 15.0;
        c.reproduction.seuil_energie_partenaire = 60.0;
        c.reproduction.part_cout_parent_b = 0.5;
        c.reproduction.repli_asexue_seuil_pop = 0;

        let g = Genome::immobile(&c.creatures);
        let (mut monde, _) = Monde::nouveau_avec_population(c, vec![(g, 2)]).unwrap();
        let energie_totale_avant = monde.energie_totale_exacte();
        // Place les deux adultes côte à côte avec une réserve suffisante.
        let bonus = Energie::depuis_unites(80.0);
        monde.creatures[0].corps.position = Vec2::new(40.0, 40.0);
        monde.creatures[1].corps.position = Vec2::new(44.0, 40.0);
        monde.creatures[0].energie += bonus;
        monde.creatures[1].energie += bonus;
        monde.ajuster_reservoir(Energie(-2 * bonus.milliemes()));

        assert_eq!(monde.nombre_especes(), 1);
        assert_eq!(monde.creatures[0].espece_id, 1);
        assert_eq!(monde.creatures[1].espece_id, 1);

        monde.pas();

        assert_eq!(
            monde.creatures.len(),
            3,
            "les deux partenaires compatibles doivent produire un petit"
        );
        assert_eq!(
            monde.creatures[0].descendants, 1,
            "parent A crédité d'un descendant"
        );
        assert_eq!(
            monde.creatures[1].descendants, 1,
            "parent B crédité d'un descendant"
        );
        assert_eq!(
            monde.energie_totale_exacte(),
            energie_totale_avant,
            "la reproduction sexuée doit conserver l'énergie totale au millième près"
        );
    }

    #[test]
    fn deux_especes_incompatibles_ne_peuvent_pas_s_accoupler() {
        let mut c = ConfigMonde {
            graine: 102,
            largeur: 80.0,
            hauteur: 80.0,
            energie_totale_max: 10_000.0,
            granules_initiales: 0,
            debit_nourriture: 0.0,
            ..ConfigMonde::default()
        };
        c.creatures.energie_initiale = 30.0;
        c.creatures.energie_max = 200.0;
        c.evolution.actif = true;
        c.evolution.seuil_reproduction = 80.0;
        c.evolution.age_min_reproduction = 0.0;
        c.evolution.population_min = 0;
        c.predation.actif = true;
        c.reproduction.actif = true;
        c.reproduction.rayon_accouplement = 15.0;
        c.reproduction.seuil_energie_partenaire = 60.0;
        c.reproduction.repli_asexue_seuil_pop = 0;

        let g_herb = Genome::immobile(&c.creatures);
        let mut g_carn = g_herb.clone();
        g_carn.regime = 1.0;

        let (mut monde, _) =
            Monde::nouveau_avec_population(c, vec![(g_herb, 1), (g_carn, 1)]).unwrap();
        let bonus = Energie::depuis_unites(80.0);
        monde.creatures[0].corps.position = Vec2::new(40.0, 40.0);
        monde.creatures[1].corps.position = Vec2::new(43.0, 40.0);
        monde.creatures[0].energie += bonus;
        monde.creatures[1].energie += bonus;
        monde.ajuster_reservoir(Energie(-2 * bonus.milliemes()));

        assert_eq!(monde.nombre_especes(), 2);
        assert_ne!(monde.creatures[0].espece_id, monde.creatures[1].espece_id);

        monde.pas();

        assert_eq!(
            monde.creatures.len(),
            2,
            "un herbivore et un carnivore d'espèces différentes ne doivent pas s'accoupler"
        );
    }

    #[test]
    fn reproduction_sexuee_est_strictement_deterministe() {
        let construire = || {
            let mut c = ConfigMonde {
                graine: 777,
                largeur: 80.0,
                hauteur: 80.0,
                energie_totale_max: 12_000.0,
                granules_initiales: 120,
                debit_nourriture: 8.0,
                ..ConfigMonde::default()
            };
            c.evolution.actif = true;
            c.evolution.population_initiale = 24;
            c.evolution.population_min = 6;
            c.reproduction.actif = true;
            let mut m = Monde::nouveau(c).unwrap();
            for _ in 0..300 {
                m.pas();
            }
            m.empreinte()
        };
        assert_eq!(construire(), construire());
    }

    #[test]
    fn camouflage_reduit_la_detection_visuelle_et_amplifie_l_embuscade() {
        let mut c = ConfigMonde {
            graine: 201,
            largeur: 80.0,
            hauteur: 80.0,
            energie_totale_max: 10_000.0,
            granules_initiales: 0,
            debit_nourriture: 0.0,
            ..ConfigMonde::default()
        };
        c.predation.actif = true;
        c.cognition.actif = true;

        let mut g_obs = Genome::immobile(&c.creatures);
        g_obs.regime = 1.0;
        g_obs.machoire = Some(crate::genome::Machoire { taille: 1.0 });
        g_obs.rayon = 1.8;
        g_obs.paires_yeux[0].angle = 0.0;

        let mut g_proie_vis = Genome::immobile(&c.creatures);
        g_proie_vis.rayon = 1.0;
        g_proie_vis.camouflage = 0.0;

        let mut g_proie_cam = g_proie_vis.clone();
        g_proie_cam.camouflage = 1.0;

        let (mut m_vis, _) =
            Monde::nouveau_avec_population(c.clone(), vec![(g_obs.clone(), 1), (g_proie_vis, 1)])
                .unwrap();
        let (mut m_cam, _) =
            Monde::nouveau_avec_population(c, vec![(g_obs, 1), (g_proie_cam, 1)]).unwrap();

        for m in [&mut m_vis, &mut m_cam] {
            m.creatures[0].corps.position = Vec2::new(40.0, 40.0);
            m.creatures[0].corps.orientation = 0.0;
            m.creatures[1].corps.position = Vec2::new(48.0, 40.0);
            m.reconstruire_grille_corps();
            m.percevoir_interne(true);
        }
        // Canal proie = canal 1 sur les yeux gauche (idx 1) et droit (idx 4).
        let vis_normale = m_vis.creatures[0].entrees[1].max(m_vis.creatures[0].entrees[4]);
        let vis_camouflee = m_cam.creatures[0].entrees[1].max(m_cam.creatures[0].entrees[4]);
        assert!(vis_normale > 0.3, "proie visible doit être détectée");
        assert!(
            vis_camouflee < vis_normale * 0.4,
            "proie camouflée immobile doit être bien moins visible ({vis_camouflee} vs {vis_normale})"
        );
    }

    #[test]
    fn apprentissage_social_deltanet_transmet_l_aversion_aux_allies_proches() {
        let mut c = ConfigMonde {
            graine: 202,
            largeur: 80.0,
            hauteur: 80.0,
            energie_totale_max: 10_000.0,
            granules_initiales: 0,
            debit_nourriture: 0.0,
            ..ConfigMonde::default()
        };
        c.flore.actif = true;
        c.flore.espece_toxique = 2;
        c.cognition.actif = true;
        c.cognition.rayon_apprentissage_social = 16.0;
        c.cognition.taux_apprentissage_social = 0.5;

        let mut g = Genome::immobile(&c.creatures);
        g.plasticite_delta = 1.0;

        let (mut monde, _) = Monde::nouveau_avec_population(c, vec![(g, 2)]).unwrap();
        // Mangeur à (40, 40) et allié observateur à (48, 40) (distance 8 <= 16).
        monde.creatures[0].corps.position = Vec2::new(40.0, 40.0);
        monde.creatures[1].corps.position = Vec2::new(48.0, 40.0);
        monde.reconstruire_grille_corps();

        // Pose une baie toxique (espèce 2) sur la bouche du mangeur.
        let bouche = monde.creatures[0].vers_monde(
            monde.creatures[0]
                .plan
                .organes_de_type(TypeOrgane::Bouche)
                .next()
                .unwrap()
                .position,
        );
        monde.granules.push(Granule {
            id: 9999,
            position: bouche,
            energie: Energie::depuis_unites(10.0),
            origine: OrigineGranule::Depart,
            espece: 2,
            age: 0,
            retiree: false,
        });
        let r_g = monde.config.rayon_granule;
        monde.grille_granules.inserer(9999, bouche, r_g);
        monde.ajuster_reservoir(Energie::depuis_unites(-10.0));

        assert_eq!(monde.creatures[1].memoire_delta.predire_valence(2), 0.0);
        monde.pas();
        assert!(
            monde.creatures[0].memoire_delta.predire_valence(2) < -0.3,
            "le mangeur apprend directement la toxicité"
        );
        assert!(
            monde.creatures[1].memoire_delta.predire_valence(2) < -0.1,
            "l'allié proche doit apprendre socialement la toxicité sans avoir mangé"
        );
    }

    #[test]
    fn cognition_10b_conserve_l_energie_et_est_strictement_deterministe() {
        let lancer = || {
            let mut c = ConfigMonde {
                graine: 1088,
                largeur: 80.0,
                hauteur: 80.0,
                energie_totale_max: 12_000.0,
                granules_initiales: 120,
                debit_nourriture: 8.0,
                ..ConfigMonde::default()
            };
            c.evolution.actif = true;
            c.evolution.population_initiale = 24;
            c.evolution.population_min = 6;
            c.predation.actif = true;
            c.vie_interieure.actif = true;
            c.vie_interieure.memoire_recurrente = true;
            c.flore.actif = true;
            c.reproduction.actif = true;
            c.cognition.actif = true;
            let mut m = Monde::nouveau(c).unwrap();
            let budget = m.energie_totale_exacte();
            for _ in 0..300 {
                m.pas();
            }
            assert_eq!(m.energie_totale_exacte(), budget);
            m.empreinte()
        };
        assert_eq!(lancer(), lancer());
    }

    #[test]
    fn venin_offensif_et_defensif_empoisonne_et_conserve_l_energie() {
        let mut c = ConfigMonde {
            graine: 301,
            largeur: 80.0,
            hauteur: 80.0,
            energie_totale_max: 10_000.0,
            granules_initiales: 0,
            debit_nourriture: 0.0,
            ..ConfigMonde::default()
        };
        c.predation.actif = true;
        c.ecologie.actif = true;
        c.ecologie.nombre_essaims = 0;

        let mut g_carn = Genome::immobile(&c.creatures);
        g_carn.regime = 1.0;
        g_carn.machoire = Some(crate::genome::Machoire { taille: 1.0 });
        g_carn.rayon = 1.8;
        g_carn.venin = 1.0;

        let mut g_proie = Genome::immobile(&c.creatures);
        g_proie.rayon = 1.0;
        g_proie.venin = 0.8;

        let (mut m, _) =
            Monde::nouveau_avec_population(c, vec![(g_carn, 1), (g_proie, 1)]).unwrap();
        let budget = m.energie_totale_exacte();
        m.creatures[0].corps.position = Vec2::new(40.0, 40.0);
        m.creatures[0].corps.orientation = 0.0;
        m.creatures[1].corps.position = Vec2::new(42.5, 40.0);

        m.pas();
        assert!(
            m.creatures[1].empoisonnement > 0.3,
            "la proie mordue doit être empoisonnée par le venin du prédateur"
        );
        assert!(
            m.creatures[0].empoisonnement > 0.15,
            "le prédateur doit subir la défense chimique d'une proie venimeuse"
        );
        assert_eq!(m.energie_totale_exacte(), budget);
    }

    #[test]
    fn ecologie_10c_conserve_l_energie_et_est_deterministe() {
        let lancer = || {
            let mut c = ConfigMonde {
                graine: 1099,
                largeur: 80.0,
                hauteur: 80.0,
                energie_totale_max: 12_000.0,
                granules_initiales: 120,
                debit_nourriture: 8.0,
                ..ConfigMonde::default()
            };
            c.evolution.actif = true;
            c.evolution.population_initiale = 24;
            c.evolution.population_min = 6;
            c.predation.actif = true;
            c.vie_interieure.actif = true;
            c.vie_interieure.memoire_recurrente = true;
            c.flore.actif = true;
            c.reproduction.actif = true;
            c.cognition.actif = true;
            c.ecologie.actif = true;
            let mut m = Monde::nouveau(c).unwrap();
            let budget = m.energie_totale_exacte();
            for _ in 0..300 {
                m.pas();
            }
            assert_eq!(m.energie_totale_exacte(), budget);
            m.empreinte()
        };
        assert_eq!(lancer(), lancer());
    }

    #[test]
    fn reproduction_sexuee_mute_camouflage_et_venin() {
        let mut c = ConfigMonde {
            graine: 2026,
            largeur: 100.0,
            hauteur: 100.0,
            energie_totale_max: 20_000.0,
            granules_initiales: 0,
            debit_nourriture: 0.0,
            ..ConfigMonde::default()
        };
        c.evolution.actif = true;
        c.evolution.seuil_reproduction = 80.0;
        c.evolution.age_min_reproduction = 0.0;
        c.evolution.reserve_apres_naissance = 5.0;
        c.reproduction.actif = true;
        c.reproduction.rayon_accouplement = 20.0;
        c.reproduction.seuil_energie_partenaire = 40.0;
        c.reproduction.repli_asexue_seuil_pop = 0;
        c.cognition.actif = true;
        c.cognition.proba_perturber_camouflage = 1.0;
        c.cognition.ecart_type_camouflage = 0.25;
        c.ecologie.actif = true;
        c.ecologie.proba_perturber_venin = 1.0;
        c.ecologie.ecart_type_venin = 0.25;

        let g = Genome::immobile(&c.creatures);
        let (mut m, _) = Monde::nouveau_avec_population(c, vec![(g, 20)]).unwrap();
        for (idx, cr) in m.creatures.iter_mut().enumerate() {
            cr.corps.position =
                Vec2::new(50.0 + (idx % 2) as f32 * 2.0, 50.0 + (idx / 2) as f32 * 0.5);
            cr.energie = Energie::depuis_unites(150.0);
        }
        m.grille_corps_a_jour = false;
        m.reproduction();

        assert!(m.creatures.len() > 20, "des petits sexués doivent naître");
        let nouveaux = &m.creatures[20..];
        assert!(
            nouveaux.iter().any(|cr| cr.genome.camouflage > 0.0),
            "camouflage doit muter en reproduction sexuée"
        );
        assert!(
            nouveaux.iter().any(|cr| cr.genome.venin > 0.0),
            "venin doit muter en reproduction sexuée"
        );
    }

    #[test]
    fn repli_asexue_par_espece_protege_espece_rare_contre_effet_allee() {
        let mut c = ConfigMonde {
            graine: 2027,
            largeur: 200.0,
            hauteur: 200.0,
            energie_totale_max: 40_000.0,
            granules_initiales: 0,
            debit_nourriture: 0.0,
            ..ConfigMonde::default()
        };
        c.evolution.actif = true;
        c.evolution.seuil_reproduction = 80.0;
        c.evolution.age_min_reproduction = 0.0;
        c.evolution.reserve_apres_naissance = 5.0;
        c.predation.actif = true;
        c.reproduction.actif = true;
        c.reproduction.rayon_accouplement = 5.0;
        c.reproduction.repli_asexue_seuil_pop = 3;
        c.reproduction.proba_repli_asexue = 1.0;

        let g_herb = Genome::immobile(&c.creatures);
        let mut g_carn = Genome::immobile(&c.creatures);
        g_carn.regime = 1.0;
        g_carn.machoire = Some(crate::genome::Machoire { taille: 1.0 });

        // 10 herbivores dispersés (> seuil 3) + 1 carnivore isolé (<= seuil 3) :
        // population totale = 11 > 3, seul le carnivore isolé doit utiliser le repli.
        let (mut m, _) =
            Monde::nouveau_avec_population(c, vec![(g_herb, 10), (g_carn, 1)]).unwrap();
        for (idx, cr) in m.creatures.iter_mut().enumerate() {
            cr.corps.position = Vec2::new(15.0 + idx as f32 * 16.0, 100.0);
            cr.energie = Energie::depuis_unites(150.0);
        }
        let budget = m.energie_totale_exacte();
        m.grille_corps_a_jour = false;
        m.reproduction();

        let nb_herb = m
            .creatures
            .iter()
            .filter(|cr| cr.genome.classe() == Classe::Herbivore)
            .count();
        let nb_carn = m
            .creatures
            .iter()
            .filter(|cr| cr.genome.classe() == Classe::Carnivore)
            .count();
        assert_eq!(
            nb_herb, 10,
            "l'espèce abondante (10 > 3) ne doit pas se cloner"
        );
        assert_eq!(
            nb_carn, 2,
            "le carnivore isolé (1 <= 3) doit survivre via le repli par espèce"
        );
        assert_eq!(m.energie_totale_exacte(), budget);
    }

    #[test]
    #[ignore]
    fn profil_pas_10c() {
        use std::time::Instant;
        let mut cfg = ConfigMonde {
            largeur: 250.0,
            hauteur: 250.0,
            energie_totale_max: 500_000.0,
            debit_nourriture: 200.0,
            granules_initiales: 2800,
            ..Default::default()
        };
        cfg.evolution.actif = true;
        cfg.evolution.population_initiale = 270;
        cfg.evolution.population_max = 3000;
        cfg.predation.actif = true;
        cfg.predation.duree_carcasse = 150.0;
        cfg.vie_interieure.actif = true;
        cfg.vie_interieure.memoire_recurrente = true;
        cfg.social.actif = true;
        cfg.vol.actif = true;
        cfg.reproduction.actif = true;
        cfg.reproduction.rayon_accouplement = 40.0;
        cfg.cognition.actif = true;
        cfg.ecologie.actif = true;
        cfg.ecologie.olfaction_active = true;
        cfg.terrain.actif = true;
        cfg.terrain.vie_aquatique = true;
        cfg.flore.actif = true;

        let h = Genome::braitenberg(&cfg.creatures);
        let c = predateur_de_test(&cfg.creatures);
        let (mut m, _) = Monde::nouveau_avec_population(cfg, vec![(h, 220), (c, 50)]).unwrap();

        for _ in 0..1000 {
            m.pas();
        }
        let pop_debut = m.creatures.len();
        let noms = [
            "1  repousse",
            "1b ecologie (odeurs+essaims)",
            "2+3 percevoir_et_decider",
            "4  appliquer_forces",
            "5+6 integrer_et_contraindre",
            "7  reconstruire_grille_corps",
            "8  collisions_entre_corps",
            "9  repas",
            "9b morsures",
            "10 depenses+croissance",
            "11 morts+carcasses",
            "12 compacter",
            "13 reproduction",
            "14 planchers",
        ];
        let mut acc = [0u128; 14];
        let steps = 2000;
        let dt = m.config.pas_de_temps;
        for _ in 0..steps {
            let mut t = Instant::now();
            m.repousse(dt);
            acc[0] += t.elapsed().as_nanos();
            t = Instant::now();
            if m.config.ecologie.actif {
                m.mettre_a_jour_ecologie(dt);
            }
            acc[1] += t.elapsed().as_nanos();
            t = Instant::now();
            m.percevoir_et_decider(false);
            acc[2] += t.elapsed().as_nanos();
            t = Instant::now();
            m.appliquer_forces();
            acc[3] += t.elapsed().as_nanos();
            t = Instant::now();
            m.integrer_et_contraindre(dt);
            acc[4] += t.elapsed().as_nanos();
            t = Instant::now();
            m.reconstruire_grille_corps();
            acc[5] += t.elapsed().as_nanos();
            t = Instant::now();
            m.collisions_entre_corps();
            acc[6] += t.elapsed().as_nanos();
            t = Instant::now();
            m.repas();
            acc[7] += t.elapsed().as_nanos();
            t = Instant::now();
            if m.config.predation.actif {
                m.morsures(dt);
            }
            acc[8] += t.elapsed().as_nanos();
            t = Instant::now();
            m.depenses(dt);
            if m.config.croissance.active() {
                m.croissance(dt);
            }
            acc[9] += t.elapsed().as_nanos();
            t = Instant::now();
            m.morts();
            if m.config.predation.duree_carcasse > 0.0 {
                m.pourrir_carcasses(dt);
            }
            acc[10] += t.elapsed().as_nanos();
            t = Instant::now();
            m.compacter();
            acc[11] += t.elapsed().as_nanos();
            t = Instant::now();
            if m.config.evolution.actif {
                m.reproduction();
            }
            acc[12] += t.elapsed().as_nanos();
            t = Instant::now();
            if m.config.evolution.actif {
                m.plancher();
                m.plancher_carnivores();
            }
            acc[13] += t.elapsed().as_nanos();
            m.nombre_de_pas += 1;
        }
        let total: u128 = acc.iter().sum();
        println!(
            "Pop debut: {pop_debut} -> fin: {} | {} pas | total: {:.1} ms ({:.1} us/pas)",
            m.creatures.len(),
            steps,
            total as f64 / 1e6,
            total as f64 / (steps as f64 * 1e3)
        );
        for (nom, ns) in noms.iter().zip(acc.iter()) {
            let pct = 100.0 * (*ns as f64) / (total as f64);
            let us = (*ns as f64) / (steps as f64 * 1e3);
            println!("  {nom:<30} : {pct:5.1}%  ({us:7.1} us/pas)");
        }
    }

    #[test]
    fn morsure_active_penalise_la_marche_arriere_et_preserve_le_bond() {
        let mut c = ConfigMonde {
            graine: 301,
            largeur: 80.0,
            hauteur: 80.0,
            energie_totale_max: 10_000.0,
            granules_initiales: 0,
            debit_nourriture: 0.0,
            ..ConfigMonde::default()
        };
        c.predation.actif = true;
        c.predation.morsure_active = true;
        c.predation.portee_machoire = 2.0;
        c.predation.force_morsure = 60.0;
        c.cognition.actif = true;
        c.cognition.bonus_embuscade = 0.80;

        let mut g_pred = Genome::immobile(&c.creatures);
        g_pred.rayon = 1.6;
        g_pred.machoire = Some(crate::genome::Machoire { taille: 1.0 });
        g_pred.regime = 1.0;
        g_pred.camouflage = 1.0;

        let mut g_proie = Genome::immobile(&c.creatures);
        g_proie.rayon = 1.0;

        let (mut m_recul, _) = Monde::nouveau_avec_population(
            c.clone(),
            vec![(g_pred.clone(), 1), (g_proie.clone(), 1)],
        )
        .unwrap();
        let (mut m_bond, _) =
            Monde::nouveau_avec_population(c, vec![(g_pred, 1), (g_proie, 1)]).unwrap();

        for m in [&mut m_recul, &mut m_bond] {
            m.creatures[0].corps.position = Vec2::new(40.0, 40.0);
            m.creatures[0].corps.orientation = 0.0;
            m.creatures[1].corps.position = Vec2::new(42.5, 40.0);
            m.reconstruire_grille_corps();
        }
        let budget_recul = m_recul.energie_totale_exacte();
        let budget_bond = m_bond.energie_totale_exacte();

        // Prédateur en marche arrière vs prédateur qui bondit vers l'avant.
        m_recul.creatures[0].commandes = vec![-0.8, -0.5];
        m_bond.creatures[0].commandes = vec![1.0, 1.0];

        let dt = m_recul.config.pas_de_temps;
        m_recul.morsures(dt);
        m_bond.morsures(dt);

        let perte_recul = m_recul.creatures[1].bilan.perdu_morsures.en_unites();
        let perte_bond = m_bond.creatures[1].bilan.perdu_morsures.en_unites();
        assert!(
            perte_bond > perte_recul * 5.0,
            "le bond vers l'avant ({perte_bond}) doit infliger bien plus qu'en recul ({perte_recul})"
        );
        assert_eq!(m_recul.energie_totale_exacte(), budget_recul);
        assert_eq!(m_bond.energie_totale_exacte(), budget_bond);
    }

    #[test]
    fn niche_omnivore_reserve_les_essaims_et_favorise_fruits_et_carcasses() {
        let mut c = ConfigMonde {
            graine: 302,
            largeur: 80.0,
            hauteur: 80.0,
            energie_totale_max: 10_000.0,
            granules_initiales: 0,
            debit_nourriture: 0.0,
            ..ConfigMonde::default()
        };
        c.predation.actif = true;
        c.predation.specialisation_digestive = true;
        c.predation.carcasse_viande_pure = true;
        c.flore.actif = true;
        c.flore.espece_fruit = 1;
        c.ecologie.actif = true;
        c.ecologie.niche_omnivore = true;
        c.ecologie.nombre_essaims = 1;
        c.ecologie.rayon_essaim = 10.0;
        c.ecologie.energie_essaim_par_s = 12.0;

        let g_herb = Genome::immobile(&c.creatures);
        let mut g_omni = Genome::immobile(&c.creatures);
        g_omni.machoire = Some(crate::genome::Machoire { taille: 0.6 });
        g_omni.regime = 0.5;
        let mut g_carn = Genome::immobile(&c.creatures);
        g_carn.machoire = Some(crate::genome::Machoire { taille: 0.6 });
        g_carn.regime = 1.0;

        let (mut m, _) =
            Monde::nouveau_avec_population(c, vec![(g_herb, 1), (g_omni, 1), (g_carn, 1)]).unwrap();
        let budget = m.energie_totale_exacte();

        // Place les 3 créatures exactement sur l'essaim.
        let pos_ess = m.essaims[0].position;
        for cr in &mut m.creatures {
            cr.corps.position = pos_ess;
            cr.energie = Energie::depuis_unites(40.0);
        }
        // Recalcule le budget après ajustement manuel d'énergie.
        let budget_ess = m.energie_totale_exacte();
        let dt = m.config.pas_de_temps;
        m.mettre_a_jour_ecologie(dt);
        assert_eq!(m.energie_totale_exacte(), budget_ess);
        assert_eq!(
            m.creatures[0].energie_mangee,
            Energie::ZERO,
            "herbivore pur ne récolte pas l'essaim"
        );
        assert!(
            m.creatures[1].energie_mangee > Energie::ZERO,
            "omnivore doit récolter l'essaim"
        );
        assert_eq!(
            m.creatures[2].energie_mangee,
            Energie::ZERO,
            "carnivore pur ne récolte pas l'essaim"
        );

        // Vérifie le bonus omnivore sur un fruit riche (vs 0,25 sans niche_omnivore).
        let bouche = m.creatures[1].vers_monde(
            m.creatures[1]
                .plan
                .organes_de_type(TypeOrgane::Bouche)
                .next()
                .unwrap()
                .position,
        );
        let avant_fruit = m.creatures[1].energie;
        let e_fruit = Energie::depuis_unites(10.0);
        m.reservoir -= e_fruit;
        m.granules.push(Granule {
            id: 99999,
            position: bouche,
            energie: e_fruit,
            origine: OrigineGranule::Repousse,
            espece: 1,
            age: 0,
            retiree: false,
        });
        let r_g = m.config.rayon_granule;
        m.grille_granules.inserer(99999, bouche, r_g);
        m.repas();
        let gain_fruit = (m.creatures[1].energie - avant_fruit).en_unites();
        assert!(
            gain_fruit > 7.5,
            "l'omnivore doit bien assimiler un fruit riche (attendu > 7,5 sur 10, obtenu {gain_fruit})"
        );
        assert_eq!(m.energie_totale_exacte(), budget_ess);
        let _ = budget;
    }

    #[test]
    fn regles_meta_conservent_energie_et_derivent_clone() {
        let mut c = ConfigMonde {
            largeur: 100.0,
            hauteur: 100.0,
            energie_totale_max: 60_000.0,
            debit_nourriture: 20.0,
            granules_initiales: 200,
            ..Default::default()
        };
        c.evolution.actif = true;
        c.evolution.population_initiale = 20;
        c.evolution.population_min = 5;
        c.evolution.carnivores_min = 3;
        c.evolution.omnivores_min = 2;
        c.evolution.plancher_predateurs_jusqu_a = 3600.0;
        c.predation.actif = true;
        c.vol.actif = true;
        c.social.actif = true;
        c.cognition.actif = true;
        c.ecologie.actif = true;
        c.flore.actif = true;
        c.reproduction.actif = true;

        let mut monde = Monde::nouveau(c).unwrap();
        let budget = monde.energie_totale_exacte();
        for _ in 0..100 {
            monde.pas();
        }
        assert_eq!(monde.energie_totale_exacte(), budget);

        let mut copie = monde.clone();
        copie.desactiver_bequilles_predateurs();
        assert_eq!(copie.config().evolution.carnivores_min, 0);
        assert_eq!(copie.config().evolution.omnivores_min, 0);
        assert_eq!(copie.config().evolution.plancher_predateurs_jusqu_a, 0.0);

        let mut regles = copie.regles_meta();
        regles.cout_vol = 1.25;
        regles.cout_venin = 0.35;
        regles.amplitude_saison_debit = 0.25;
        copie.appliquer_regles_meta(regles).unwrap();
        copie.deriver_pour_clone(999, 7);

        // Une règle invalide doit être refusée sans modifier le monde.
        let mut invalide = regles;
        invalide.rendement_predation = -1.0;
        assert!(copie.appliquer_regles_meta(invalide).is_err());
        assert_eq!(copie.regles_meta().cout_vol, 1.25);

        for _ in 0..150 {
            monde.pas();
            copie.pas();
        }
        assert_eq!(monde.energie_totale_exacte(), budget);
        assert_eq!(copie.energie_totale_exacte(), budget);
        assert_ne!(monde.empreinte(), copie.empreinte());
    }

    #[test]
    fn flore_vivante_niveaux_1_et_2_conserve_energie_et_reste_deterministe() {
        let faire = || {
            let mut c = ConfigMonde {
                graine: 55,
                largeur: 100.0,
                hauteur: 100.0,
                energie_totale_max: 60_000.0,
                debit_nourriture: 30.0,
                granules_initiales: 300,
                ..Default::default()
            };
            c.evolution.actif = true;
            c.evolution.population_initiale = 30;
            c.evolution.population_min = 10;
            c.flore.actif = true;
            c.flore.part_fruits = 0.20;
            c.flore.part_toxiques = 0.15;
            c.flore.sol_vivant = true;
            c.flore.defense_adaptative = true;
            c.flore.flore_evolutive = true;
            c.flore.delai_endozoochorie = 2.0;
            c
        };

        let mut a = Monde::nouveau(faire()).unwrap();
        let mut b = Monde::nouveau(faire()).unwrap();
        let budget = a.energie_totale_exacte();
        assert!(a.sol_vivant().is_some());
        assert!(a.flore_dynamique().is_some());

        for _ in 0..600 {
            a.pas();
            b.pas();
            assert_eq!(a.energie_totale_exacte(), budget);
        }
        assert_eq!(a.empreinte(), b.empreinte());
    }

    #[test]
    fn plasticite_hebb_ctrnn_modifie_poids_en_vie_conserve_energie_et_determinisme() {
        let faire = || {
            let mut c = ConfigMonde {
                graine: 77,
                largeur: 100.0,
                hauteur: 100.0,
                energie_totale_max: 60_000.0,
                debit_nourriture: 35.0,
                granules_initiales: 400,
                ..Default::default()
            };
            c.evolution.actif = true;
            c.vie_interieure.actif = true;
            c.vie_interieure.memoire_recurrente = true;
            c.cognition.actif = true;
            c.cognition.plasticite_hebb_active = true;
            c.cognition.taux_hebb_max = 0.25;
            c
        };

        let mut g = Genome::braitenberg(&ConfigMonde::default().creatures);
        g.plasticite_hebb = 0.9;

        let (mut a, _) = Monde::nouveau_avec_population(faire(), vec![(g.clone(), 20)]).unwrap();
        let (mut b, _) = Monde::nouveau_avec_population(faire(), vec![(g, 20)]).unwrap();
        let budget = a.energie_totale_exacte();

        for _ in 0..400 {
            a.pas();
            b.pas();
            assert_eq!(a.energie_totale_exacte(), budget);
        }
        assert_eq!(a.empreinte(), b.empreinte());
        let modes = a.metriques_modes();
        assert!(
            modes.derive_synaptique_moy > 0.0,
            "les cerveaux plastiques doivent apprendre en vie (dérive = {})",
            modes.derive_synaptique_moy
        );
    }

    #[test]
    fn niche_construction_erosion_et_conservation_exacte_energie() {
        let faire = || {
            let mut c = ConfigMonde {
                graine: 12_001,
                largeur: 80.0,
                hauteur: 80.0,
                energie_totale_max: 20_000.0,
                granules_initiales: 40,
                ..Default::default()
            };
            c.predation.actif = true;
            c.vie_interieure.actif = true;
            c.social.actif = true;
            c.niche.actif = true;
            c
        };
        let mut g = Genome::immobile(&ConfigMonde::default().creatures);
        g.biais_niche = 2.0; // sortie Niche ≈ 1.0 → construction de nid

        let (mut a, _) = Monde::nouveau_avec_population(faire(), vec![(g.clone(), 4)]).unwrap();
        let (mut b, _) = Monde::nouveau_avec_population(faire(), vec![(g, 4)]).unwrap();
        let budget = a.energie_totale_exacte();

        for _ in 0..120 {
            a.pas();
            b.pas();
            assert_eq!(a.energie_totale_exacte(), budget);
        }
        assert_eq!(a.empreinte(), b.empreinte());
        assert!(
            !a.nids().is_empty(),
            "des créatures avec biais_niche élevé doivent construire au moins un nid"
        );
        let energie_nids_avant: Energie = a.nids().iter().map(|n| n.energie_structure).sum();
        assert!(energie_nids_avant > Energie::ZERO);

        // On vérifie aussi l'abri thermique : en mode froid, la créature dans son nid a `abri_nid > 0`.
        assert!(
            a.creatures().iter().any(|c| c.abri_nid > 0.1),
            "les bâtisseurs doivent percevoir l'abri de leur nid"
        );
    }

    #[test]
    fn niche_transport_saisie_et_depot_conservent_energie() {
        let mut c = ConfigMonde {
            graine: 12_002,
            largeur: 60.0,
            hauteur: 60.0,
            energie_totale_max: 10_000.0,
            debit_nourriture: 0.0,
            granules_initiales: 0,
            ..Default::default()
        };
        c.vie_interieure.actif = true;
        c.niche.actif = true;
        c.niche.delai_transport = 0.2;

        let mut g = Genome::immobile(&c.creatures);
        g.biais_niche = 0.5; // zone moyenne [0.35 ; 0.72) → saisir puis déposer

        let (mut m, _) = Monde::nouveau_avec_population(c, vec![(g, 1)]).unwrap();
        let budget = m.energie_totale_exacte();

        // Pose une granule exactement devant la bouche de la créature.
        let pos_bouche = {
            let cr = &m.creatures()[0];
            let bouche = cr.plan.organes_de_type(TypeOrgane::Bouche).next().unwrap();
            cr.vers_monde(bouche.position)
        };
        let e_g = m.energie_par_granule;
        m.reservoir -= e_g;
        m.creer_granule_complete(pos_bouche, OrigineGranule::Repousse, 0, e_g);
        assert_eq!(m.energie_totale_exacte(), budget);

        let mut a_porte = false;
        let mut a_depose = false;
        for _ in 0..40 {
            m.pas();
            assert_eq!(m.energie_totale_exacte(), budget);
            if m.creatures()[0].energie_transportee > Energie::ZERO {
                a_porte = true;
            } else if a_porte {
                a_depose = true;
                break;
            }
        }
        assert!(a_porte, "la créature doit saisir la granule en poche");
        assert!(
            a_depose,
            "la créature doit déposer la granule après le délai de transport"
        );
    }

    #[test]
    fn niche_12b_protection_caches_et_nourrissage_juvenile_conservent_energie() {
        let mut c = ConfigMonde {
            graine: 12_003,
            largeur: 60.0,
            hauteur: 60.0,
            energie_totale_max: 20_000.0,
            debit_nourriture: 0.0,
            granules_initiales: 0,
            ..Default::default()
        };
        c.vie_interieure.actif = true;
        c.niche.actif = true;
        c.niche.protection_caches_nid = true;
        c.niche.soin_juveniles_nid = true;

        let mut g_parent = Genome::immobile(&c.creatures);
        g_parent.biais_niche = 0.5; // zone moyenne → dépôt
        let g_intrus = Genome::immobile(&c.creatures);

        let (mut m, _) =
            Monde::nouveau_avec_population(c, vec![(g_parent.clone(), 2), (g_intrus, 1)]).unwrap();
        let budget = m.energie_totale_exacte();

        // Place le parent (0) et le juvénile allié (1) dans un nid solide (lignée 1), et l'intrus (2) aussi.
        let pos_nid = Vec2::new(30.0, 30.0);
        let fondateur_allie = m.creatures[0].fondateur;
        m.creatures[1].fondateur = fondateur_allie;
        m.creatures[1].en_croissance = true;
        m.creatures[0].corps.position = pos_nid;
        m.creatures[1].corps.position = pos_nid + Vec2::new(1.0, 0.0);
        m.creatures[2].corps.position = pos_nid + Vec2::new(-1.0, 0.0);

        // Crée un nid solide appartenant au fondateur allié (prélève sur le réservoir pour conserver le budget).
        let e_nid = Energie::depuis_unites(30.0);
        m.reservoir -= e_nid;
        let id_nid = m.nouvel_identifiant();
        m.nids.push(Nid {
            id: id_nid,
            position: pos_nid,
            rayon: 7.5,
            energie_structure: e_nid,
            espece_id: 0,
            fondateur: fondateur_allie,
            age: 0,
            depots_caches: 0,
        });

        // 1. Pose une cache devant la bouche de l'intrus : il ne doit PAS pouvoir la manger.
        let bouche_intrus = {
            let cr = &m.creatures[2];
            let b = cr.plan.organes_de_type(TypeOrgane::Bouche).next().unwrap();
            cr.vers_monde(b.position)
        };
        let e_cache = Energie::depuis_unites(10.0);
        m.reservoir -= e_cache;
        m.creer_granule_complete(bouche_intrus, OrigineGranule::Repousse, 0, e_cache);

        // 2. Donne de la nourriture en poche au parent (0) et vérifie qu'elle nourrit le juvénile (1).
        let e_poche = Energie::depuis_unites(12.0);
        m.reservoir -= e_poche;
        m.creatures[0].energie_transportee = e_poche;
        let e_juv_avant = m.creatures[1].energie;
        let nb_gran_avant = m.granules.len();
        assert_eq!(m.energie_totale_exacte(), budget);

        m.pas();

        assert_eq!(m.energie_totale_exacte(), budget);
        assert_eq!(
            m.creatures[1].energie,
            m.creatures[1].bilan.reserve_attendue(),
            "le bilan d'énergie du juvénile nourri doit rester exact au millième"
        );
        assert!(
            m.creatures[1].energie > e_juv_avant + Energie::depuis_unites(10.0),
            "le juvénile allié au nid doit recevoir directement la nourriture déposée par le parent"
        );
        assert_eq!(
            m.granules.len(),
            nb_gran_avant,
            "l'intrus ne doit pas pouvoir piller une cache protégée dans un nid solide allié"
        );
    }

    #[test]
    fn culture_signaux_multi_canaux_imitation_et_determinisme() {
        let mut c = ConfigMonde {
            graine: 13_001,
            largeur: 80.0,
            hauteur: 80.0,
            energie_totale_max: 20_000.0,
            debit_nourriture: 0.0,
            granules_initiales: 0,
            ..Default::default()
        };
        c.predation.actif = true;
        c.vie_interieure.actif = true;
        c.flore.actif = true;
        c.social.actif = true;
        c.niche.actif = true;
        c.culture.actif = true;

        let mut g_mentor = Genome::immobile(&c.creatures);
        g_mentor.biais_signal_a = 2.0; // émet SignalA fort
        g_mentor.biais_sorties = [1.5, -1.5];
        g_mentor.plasticite_delta = 1.0;

        let mut g_juv = Genome::immobile(&c.creatures);
        g_juv.plasticite_hebb = 0.8;
        g_juv.plasticite_delta = 1.0;
        // Câble EcouteA -> MotG pour tester l'imitation synaptique et la réception.
        g_juv.cables.push(crate::genome::CableGene {
            source: RefNeurone::Interne {
                etat: crate::genome::EtatInterne::EcouteA,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: -0.5,
            actif: true,
        });

        let lancer = || {
            let (mut m, _) = Monde::nouveau_avec_population(
                c.clone(),
                vec![(g_mentor.clone(), 1), (g_juv.clone(), 1)],
            )
            .unwrap();
            let budget = m.energie_totale_exacte();

            // Place mentor (0) et juvénile (1) proches l'un de l'autre.
            m.creatures[0].corps.position = Vec2::new(40.0, 40.0);
            m.creatures[1].corps.position = Vec2::new(45.0, 40.0);
            m.creatures[0].age = 500;
            m.creatures[1].age = 10;
            m.creatures[1].en_croissance = true;
            // Le mentor a plus d'énergie et connaît déjà la toxine (espèce 3) et le fruit (espèce 1).
            let bonus = Energie::depuis_unites(40.0);
            m.reservoir -= bonus;
            m.creatures[0].energie += bonus;
            m.creatures[0].bilan.gagne_plantes += bonus;
            m.creatures[0]
                .memoire_delta
                .apprendre_repas(1, 0.9, 1.0, 0.995);
            m.creatures[0]
                .memoire_delta
                .apprendre_repas(3, -0.9, 1.0, 0.995);

            for _ in 0..35 {
                m.pas();
                assert_eq!(m.energie_totale_exacte(), budget);
            }
            let val_fruit_juv = m.creatures[1].memoire_delta.valences()[1];
            let val_tox_juv = m.creatures[1].memoire_delta.valences()[3];
            (
                m.empreinte(),
                m.creatures[0].signal_a,
                m.creatures[1].ecoute_a,
                val_fruit_juv,
                val_tox_juv,
                m.stats_proto_langage().imitations_cumulees,
            )
        };

        let (emp1, sig_a, ec_a, v_fruit, v_tox, imits) = lancer();
        let (emp2, _, _, _, _, _) = lancer();
        assert_eq!(emp1, emp2, "la culture doit être strictement déterministe");
        assert!(sig_a > 0.7, "le mentor doit émettre SignalA (eu {sig_a})");
        assert!(
            ec_a > 0.5,
            "le juvénile proche doit percevoir EcouteA (eu {ec_a})"
        );
        assert!(
            v_fruit > 0.1 && v_tox < -0.1,
            "le juvénile doit hériter culturellement des valences DeltaNet du mentor (fruit={v_fruit}, tox={v_tox})"
        );
        assert!(
            imits >= 2,
            "au moins 2 imitations culturelles doivent être comptabilisées (eu {imits})"
        );
    }

    #[test]
    #[ignore = "profileur de phases 17a : lancer en --release -- --ignored --nocapture"]
    fn profiler_phases_etape17a() {
        use std::time::Instant;

        let mut cfg = ConfigMonde {
            largeur: 250.0,
            hauteur: 250.0,
            energie_totale_max: 500_000.0,
            granules_initiales: 2_500,
            debit_nourriture: 220.0,
            taille_cellule_grille: 8.0,
            ..ConfigMonde::default()
        };
        cfg.creatures.nombre = 0;
        cfg.predation.actif = true;
        cfg.vie_interieure.actif = true;
        cfg.vie_interieure.memoire_recurrente = true;
        cfg.social.actif = true;
        cfg.vol.actif = true;
        cfg.flore.actif = true;
        cfg.flore.sol_vivant = true;
        cfg.flore.flore_evolutive = true;
        cfg.cognition.actif = true;
        cfg.cognition.plasticite_hebb_active = true;
        cfg.ecologie.actif = true;
        cfg.niche.actif = true;
        cfg.culture.actif = true;
        cfg.culture.audition_stereo = true;
        cfg.culture.portee_signal = 65.0;
        cfg.evolution.actif = true;
        cfg.evolution.population_initiale = 0;
        cfg.evolution.population_min = 60;
        cfg.evolution.population_max = 1500;
        cfg.reproduction.actif = true;
        cfg.terrain.actif = true;
        cfg.terrain.vie_aquatique = true;

        // Crée 350 créatures avec cerveaux CTRNN riches (~40 câbles, 12 cachés) et signaux actifs.
        let mut g = Genome::braitenberg(&cfg.creatures);
        g.plasticite_hebb = 0.6;
        let mut gen_m = rng::creer(999);
        for _ in 0..80 {
            crate::mutation::muter(&mut g, &cfg.evolution, &cfg.predation, &mut gen_m);
        }
        let mut m = Monde::nouveau_avec_population(cfg, vec![(g, 350)])
            .unwrap()
            .0;

        let mut t_repousse = 0u128;
        let mut t_ecologie = 0u128;
        let mut t_percevoir = 0u128;
        let mut t_forces = 0u128;
        let mut t_integrer = 0u128;
        let mut t_grille = 0u128;
        let mut t_collisions = 0u128;
        let mut t_repas = 0u128;
        let mut t_niche = 0u128;
        let mut t_morsures = 0u128;
        let mut t_culture = 0u128;
        let mut t_fin = 0u128;

        let dt = m.config.pas_de_temps;
        for _ in 0..2000 {
            let t0 = Instant::now();
            m.repousse(dt);
            let t1 = Instant::now();
            m.mettre_a_jour_ecologie(dt);
            let t2 = Instant::now();
            m.percevoir_et_decider(false);
            let t3 = Instant::now();
            m.appliquer_forces();
            let t4 = Instant::now();
            m.integrer_et_contraindre(dt);
            let t5 = Instant::now();
            m.reconstruire_grille_corps();
            let t6 = Instant::now();
            m.collisions_entre_corps();
            let t7 = Instant::now();
            m.repas();
            let t8 = Instant::now();
            m.appliquer_niche(dt);
            let t9 = Instant::now();
            m.morsures(dt);
            let t10 = Instant::now();
            m.appliquer_culture(dt);
            let t11 = Instant::now();
            m.depenses(dt);
            m.morts();
            m.compacter();
            m.reproduction();
            m.plancher();
            m.nombre_de_pas += 1;
            let t12 = Instant::now();

            t_repousse += (t1 - t0).as_micros();
            t_ecologie += (t2 - t1).as_micros();
            t_percevoir += (t3 - t2).as_micros();
            t_forces += (t4 - t3).as_micros();
            t_integrer += (t5 - t4).as_micros();
            t_grille += (t6 - t5).as_micros();
            t_collisions += (t7 - t6).as_micros();
            t_repas += (t8 - t7).as_micros();
            t_niche += (t9 - t8).as_micros();
            t_morsures += (t10 - t9).as_micros();
            t_culture += (t11 - t10).as_micros();
            t_fin += (t12 - t11).as_micros();
        }
        let tot = (t_repousse
            + t_ecologie
            + t_percevoir
            + t_forces
            + t_integrer
            + t_grille
            + t_collisions
            + t_repas
            + t_niche
            + t_morsures
            + t_culture
            + t_fin)
            .max(1) as f64;
        println!(
            "=== PROFIL 2000 pas (pop fin={}, gran={}) : {:.1} ms ===",
            m.creatures.len(),
            m.granules.len(),
            tot / 1000.0
        );
        for (nom, us) in [
            ("percevoir_et_decider", t_percevoir),
            ("collisions_entre_corps", t_collisions),
            ("repas", t_repas),
            ("repousse", t_repousse),
            ("integrer_et_contraindre", t_integrer),
            ("fin (dep/mort/repro)", t_fin),
            ("ecologie", t_ecologie),
            ("niche", t_niche),
            ("morsures", t_morsures),
            ("reconstruire_grille_corps", t_grille),
            ("culture", t_culture),
            ("forces", t_forces),
        ] {
            println!(
                "  {nom:<26} {:7.2} ms ({:5.1} %)",
                us as f64 / 1000.0,
                us as f64 * 100.0 / tot
            );
        }

        // Sous-profilage chirurgical de percevoir_et_decider sur l'état final (100 itérations).
        let iters = 100usize;
        let t_a = Instant::now();
        for _ in 0..iters {
            m.grille_granules_vue.reconstruire(
                m.granules
                    .iter()
                    .filter(|g| !g.retiree)
                    .map(|g| (g.position, g.espece)),
            );
        }
        let d_recons_g = t_a.elapsed().as_micros() as f64 / iters as f64;

        let t_b = Instant::now();
        let mut sink = 0.0f32;
        for _ in 0..iters {
            for c in &m.creatures {
                let (s, co) = c.corps.orientation.sin_cos();
                let r = percevoir_signaux_stereo_grille(
                    &m.grille_emetteurs,
                    c.id,
                    c.corps.position,
                    c.corps.orientation,
                    s,
                    co,
                    c.espece_id,
                    c.genome.classe(),
                    &m.config.culture,
                );
                sink += r.0 + r.1 + r.2;
            }
        }
        let d_signaux = t_b.elapsed().as_micros() as f64 / iters as f64;

        let t_c = Instant::now();
        for _ in 0..iters {
            for c in &m.creatures {
                let r = percevoir_nids_allies(
                    &m.nids,
                    c.corps.position,
                    c.corps.orientation,
                    c.espece_id,
                    c.fondateur,
                    &m.config.niche,
                );
                sink += r.0 + r.1;
            }
        }
        let d_nids = t_c.elapsed().as_micros() as f64 / iters as f64;

        let t_d = Instant::now();
        let mut tamp = Vec::new();
        for _ in 0..iters {
            for c in &mut m.creatures {
                if let Pilote::Cerveau(ref cerv) = c.pilote {
                    cerv.evaluer_ctrnn_module_avec(
                        &c.entrees,
                        &mut c.commandes,
                        &mut c.etats_caches,
                        &c.alphas_caches,
                        1.0,
                        &mut tamp,
                    );
                }
            }
        }
        let d_ctrnn = t_d.elapsed().as_micros() as f64 / iters as f64;

        let t_e = Instant::now();
        for _ in 0..iters {
            m.percevoir_et_decider(false);
        }
        let d_total_p = t_e.elapsed().as_micros() as f64 / iters as f64;

        println!(
            "=== SOUS-PROFIL 1 pas (pop={}, gran={}, emet_vide={}) : {:.0} µs (sink={:.1}) ===",
            m.creatures.len(),
            m.granules.len(),
            m.grille_emetteurs.est_vide(),
            d_total_p,
            sink
        );
        println!(
            "  reconstruire_granules : {:7.1} µs ({:4.1} %)",
            d_recons_g,
            d_recons_g * 100.0 / d_total_p
        );
        println!(
            "  signaux_stereo        : {:7.1} µs ({:4.1} %)",
            d_signaux,
            d_signaux * 100.0 / d_total_p
        );
        println!(
            "  nids_allies           : {:7.1} µs ({:4.1} %)",
            d_nids,
            d_nids * 100.0 / d_total_p
        );
        println!(
            "  ctrnn_eval            : {:7.1} µs ({:4.1} %)",
            d_ctrnn,
            d_ctrnn * 100.0 / d_total_p
        );
        let reste_yeux = (d_total_p - d_recons_g - d_signaux - d_nids - d_ctrnn).max(0.0);
        println!(
            "  yeux (gran+corps+hebb): {:7.1} µs ({:4.1} %)",
            reste_yeux,
            reste_yeux * 100.0 / d_total_p
        );
    }

    #[test]
    fn memoire_sociale_distingue_agresseur_et_allie_en_conservation_energie() {
        let mut cfg = ConfigMonde {
            largeur: 100.0,
            hauteur: 100.0,
            energie_totale_max: 20_000.0,
            granules_initiales: 40,
            debit_nourriture: 2.0,
            ..ConfigMonde::default()
        };
        cfg.creatures.nombre = 0;
        cfg.predation.actif = true;
        cfg.vie_interieure.actif = true;
        cfg.memoire_sociale.actif = true;
        cfg.memoire_sociale.portee_reconnaissance = 25.0;

        let mut g_obs = Genome::braitenberg(&cfg.creatures);
        g_obs.memoire_sociale = 1.0;
        // Câble ReputationProche → déplaceur gauche/droit : avance vers un allié (+),
        // recule/freine face à un tricheur (−).
        g_obs.biais_sorties = [0.5, 0.5];
        g_obs.cables.push(crate::genome::CableGene {
            source: RefNeurone::Interne {
                etat: crate::genome::EtatInterne::ReputationProche,
            },
            cible: RefNeurone::Sortie {
                cote: crate::genome::Cote::Gauche,
            },
            poids: 0.5,
            actif: true,
        });
        g_obs.cables.push(crate::genome::CableGene {
            source: RefNeurone::Interne {
                etat: crate::genome::EtatInterne::ReputationProche,
            },
            cible: RefNeurone::Sortie {
                cote: crate::genome::Cote::Droite,
            },
            poids: 0.5,
            actif: true,
        });

        let g_autre = Genome::immobile(&cfg.creatures);
        let simuler = |reputation: f32| {
            let mut m = Monde::nouveau_avec_population(
                cfg.clone(),
                vec![(g_obs.clone(), 1), (g_autre.clone(), 1)],
            )
            .unwrap()
            .0;
            let budget = m.energie_totale_exacte();
            // Place les deux créatures face à face à distance 8 u.
            m.creatures[0].corps.position = Vec2::new(40.0, 50.0);
            m.creatures[0].corps.orientation = 0.0;
            m.creatures[1].corps.position = Vec2::new(48.0, 50.0);
            m.creatures[1].corps.orientation = std::f32::consts::PI;
            let id_obs = m.creatures[0].id;
            let id_autre = m.creatures[1].id;
            assert!(m.enregistrer_interaction_sociale(id_obs, id_autre, reputation, 0.9));
            for _ in 0..30 {
                m.pas();
                assert_eq!(m.energie_totale_exacte(), budget);
            }
            (
                m.empreinte(),
                m.creatures[0].commandes[0],
                m.creatures[0].corps.position.x,
            )
        };

        let (emp_a1, cmd_allie, x_allie) = simuler(0.85);
        let (emp_a2, _, _) = simuler(0.85);
        let (_, cmd_tricheur, x_tricheur) = simuler(-0.85);

        assert_eq!(emp_a1, emp_a2, "mémoire sociale strictement déterministe");
        assert!(
            cmd_allie > cmd_tricheur + 0.35,
            "réponse motrice doit différencier allié ({cmd_allie}) et tricheur ({cmd_tricheur})"
        );
        assert!(
            x_allie > x_tricheur + 0.5,
            "l'observateur doit avancer davantage vers l'allié ({x_allie}) que vers le tricheur ({x_tricheur})"
        );
    }

    #[test]
    fn kleptoparasitisme_poche_et_temoins_conservent_energie_exacte() {
        let mut cfg = ConfigMonde {
            graine: 17_002,
            largeur: 100.0,
            hauteur: 100.0,
            energie_totale_max: 30_000.0,
            granules_initiales: 0,
            debit_nourriture: 0.0,
            ..Default::default()
        };
        cfg.creatures.nombre = 0;
        cfg.evolution.actif = false;
        cfg.vie_interieure.actif = true;
        cfg.niche.actif = true;
        cfg.memoire_sociale.actif = true;
        cfg.memoire_sociale.kleptoparasitisme_actif = true;
        cfg.memoire_sociale.part_vol_poche = 0.50;
        cfg.memoire_sociale.portee_reconnaissance = 25.0;
        cfg.memoire_sociale.penalite_trahison = 0.85;

        let mut g = Genome::immobile(&cfg.creatures);
        g.memoire_sociale = 1.0;

        let mut m = Monde::nouveau_avec_population(cfg, vec![(g, 3)]).unwrap().0;
        let budget = m.energie_totale_exacte();
        // Créature 0 : victime porteuse en poche ; Créature 1 : voleur affamé au contact ;
        // Créature 2 : témoin allié à 10 u.
        m.creatures[0].corps.position = Vec2::new(50.0, 50.0);
        m.creatures[1].corps.position = Vec2::new(52.2, 50.0);
        m.creatures[2].corps.position = Vec2::new(40.0, 50.0);
        // Déplace 10 u du réservoir dans la poche de la victime (conservation exacte).
        let don = Energie::depuis_unites(10.0);
        m.reservoir -= don;
        m.creatures[0].energie_transportee += don;
        // Rend le voleur plus affamé que la victime et de lignée distincte.
        let retrait = Energie::depuis_unites(25.0);
        m.creatures[1].energie -= retrait;
        m.reservoir += retrait;
        m.creatures[1].fondateur = m.creatures[1].id;
        m.creatures[2].fondateur = m.creatures[0].fondateur;
        m.grille_corps_a_jour = false;

        let id_voleur = m.creatures[1].id;
        let e_voleur_avant = m.creatures[1].energie;
        let poche_avant = m.creatures[0].energie_transportee;
        assert_eq!(m.energie_totale_exacte(), budget);

        // Avance jusqu'au pas 15 (période de `appliquer_memoire_sociale`).
        for _ in 0..16 {
            m.pas();
            assert_eq!(m.energie_totale_exacte(), budget);
        }

        assert!(
            m.creatures[0].energie_transportee < poche_avant,
            "la poche de la victime doit avoir été partiellement dérobée"
        );
        assert!(
            m.creatures[1].energie > e_voleur_avant,
            "le voleur doit avoir reçu l'énergie dérobée"
        );
        let (rep_vic, fam_vic) = m.creatures[0].memoire_sociale.consulter(id_voleur);
        let (rep_tem, fam_tem) = m.creatures[2].memoire_sociale.consulter(id_voleur);
        assert!(
            rep_vic < -0.5 && fam_vic > 0.3,
            "la victime doit mémoriser le voleur négativement (rep={rep_vic}, fam={fam_vic})"
        );
        assert!(
            rep_tem < -0.3 && fam_tem > 0.2,
            "le témoin allié doit aussi mémoriser le voleur négativement (rep={rep_tem}, fam={fam_tem})"
        );
    }

    #[test]
    fn modulation_metabolique_allie_fiable_vs_tricheur_exacte() {
        let mut cfg = ConfigMonde {
            graine: 17_003,
            largeur: 100.0,
            hauteur: 100.0,
            energie_totale_max: 30_000.0,
            granules_initiales: 0,
            debit_nourriture: 0.0,
            ..Default::default()
        };
        cfg.creatures.nombre = 0;
        cfg.evolution.actif = false;
        cfg.vie_interieure.actif = true;
        cfg.memoire_sociale.actif = true;
        cfg.memoire_sociale.portee_reconnaissance = 25.0;
        cfg.memoire_sociale.declin_par_s = 0.0;
        cfg.memoire_sociale.reduction_cout_allie_fiable = 0.25;
        cfg.memoire_sociale.surcout_stress_tricheur = 0.25;

        let mut g = Genome::immobile(&cfg.creatures);
        g.memoire_sociale = 1.0;

        let simuler = |rep: f32| {
            let mut m = Monde::nouveau_avec_population(cfg.clone(), vec![(g.clone(), 2)])
                .unwrap()
                .0;
            let budget = m.energie_totale_exacte();
            let id_obs = m.creatures[0].id;
            let id_autre = m.creatures[1].id;
            m.teleporter_creature(id_obs, Vec2::new(45.0, 50.0), 0.0);
            m.teleporter_creature(id_autre, Vec2::new(53.0, 50.0), std::f32::consts::PI);
            m.enregistrer_interaction_sociale(id_obs, id_autre, rep, 0.9);
            for _ in 0..60 {
                m.pas();
                assert_eq!(m.energie_totale_exacte(), budget);
            }
            m.creatures[0].energie
        };

        let e_allie = simuler(0.85);
        let e_neutre = simuler(0.0);
        let e_tricheur = simuler(-0.85);
        assert!(
            e_allie > e_neutre && e_neutre > e_tricheur,
            "coût métabolique doit favoriser l'allié fiable ({e_allie:?}) > neutre ({e_neutre:?}) > tricheur ({e_tricheur:?})"
        );
    }

    #[test]
    fn outils_saisie_cassage_coque_et_conservation_exacte() {
        let mut cfg = ConfigMonde {
            graine: 17_301,
            largeur: 100.0,
            hauteur: 100.0,
            energie_totale_max: 30_000.0,
            granules_initiales: 0,
            debit_nourriture: 0.0,
            ..Default::default()
        };
        cfg.creatures.nombre = 0;
        cfg.evolution.actif = false;
        cfg.vie_interieure.actif = true;
        cfg.outils.actif = true;
        cfg.outils.nombre_pierres = 0;
        cfg.outils.nombre_coques = 0;
        cfg.outils.debit_coques = 0.0;

        // Créature qui avance droit devant et maintient ActionOutil > 0,55.
        let mut g = Genome::braitenberg(&cfg.creatures);
        g.biais_sorties = [0.8, 0.8];
        g.biais_outil = 0.85;

        let mut m = Monde::nouveau_avec_population(cfg.clone(), vec![(g.clone(), 1)])
            .unwrap()
            .0;
        let budget = m.energie_totale_exacte();
        let id_c = m.creatures[0].id;
        m.teleporter_creature(id_c, Vec2::new(40.0, 50.0), 0.0);
        m.placer_objet_outil(Vec2::new(44.0, 50.0));
        assert!(
            m.placer_coque_dure(Vec2::new(51.0, 50.0), Energie::depuis_unites(45.0))
                .is_some()
        );
        assert_eq!(m.energie_totale_exacte(), budget);

        let mut a_porte = false;
        for _ in 0..180 {
            m.pas();
            assert_eq!(m.energie_totale_exacte(), budget);
            if m.creatures[0].objet_porte.is_some() {
                a_porte = true;
            }
        }
        assert!(a_porte, "la créature doit avoir saisi la pierre");
        assert_eq!(m.coques_cassees(), 1, "la coque dure doit avoir été cassée");
        assert!(
            m.creatures[0].energie_mangee.en_unites() >= 15.0,
            "la créature doit avoir consommé les granules libérées ({})",
            m.creatures[0].energie_mangee.en_unites()
        );

        // Contrôle sans pierre : exactement même arène, 0 coque cassée, 0 énergie mangée.
        let mut m_sans = Monde::nouveau_avec_population(cfg, vec![(g, 1)]).unwrap().0;
        let id_s = m_sans.creatures[0].id;
        m_sans.teleporter_creature(id_s, Vec2::new(40.0, 50.0), 0.0);
        m_sans.placer_coque_dure(Vec2::new(51.0, 50.0), Energie::depuis_unites(45.0));
        for _ in 0..180 {
            m_sans.pas();
            assert_eq!(m_sans.energie_totale_exacte(), budget);
        }
        assert_eq!(m_sans.coques_cassees(), 0);
        assert_eq!(m_sans.creatures[0].energie_mangee, Energie::ZERO);
    }

    #[test]
    fn memoire_sociale_stereo_separe_spatialement_allie_et_tricheur_en_deux_cables() {
        let mut cfg = ConfigMonde {
            graine: 17_401,
            largeur: 100.0,
            hauteur: 100.0,
            energie_totale_max: 30_000.0,
            granules_initiales: 0,
            debit_nourriture: 0.0,
            ..Default::default()
        };
        cfg.creatures.nombre = 0;
        cfg.evolution.actif = false;
        cfg.predation.actif = true;
        cfg.vie_interieure.actif = true;
        cfg.memoire_sociale.actif = true;
        cfg.memoire_sociale.perception_stereo = true;
        cfg.memoire_sociale.portee_reconnaissance = 25.0;
        cfg.memoire_sociale.declin_par_s = 0.0;

        // Deux seuls câbles croisés (schéma Braitenberg) :
        // ReputationGauche → MotD (+1,4) et ReputationDroite → MotG (+1,4).
        // Un allié à gauche accélère le moteur droit → tourne vers l'allié.
        // Un tricheur à gauche freine le moteur droit → s'écarte du tricheur !
        let mut g_obs = Genome::immobile(&cfg.creatures);
        g_obs.memoire_sociale = 1.0;
        g_obs.biais_sorties = [0.6, 0.6];
        g_obs.cables.push(crate::genome::CableGene {
            source: RefNeurone::Interne {
                etat: crate::genome::EtatInterne::ReputationGauche,
            },
            cible: RefNeurone::Sortie { cote: Cote::Droite },
            poids: 1.4,
            actif: true,
        });
        g_obs.cables.push(crate::genome::CableGene {
            source: RefNeurone::Interne {
                etat: crate::genome::EtatInterne::ReputationDroite,
            },
            cible: RefNeurone::Sortie { cote: Cote::Gauche },
            poids: 1.4,
            actif: true,
        });

        let g_autre = Genome::immobile(&cfg.creatures);
        let simuler = |rep: f32| {
            let mut m = Monde::nouveau_avec_population(
                cfg.clone(),
                vec![(g_obs.clone(), 1), (g_autre.clone(), 1)],
            )
            .unwrap()
            .0;
            let budget = m.energie_totale_exacte();
            let id_obs = m.creatures[0].id;
            let id_autre = m.creatures[1].id;
            // Partenaire placé 8 u devant-gauche (+30°).
            m.teleporter_creature(id_obs, Vec2::new(45.0, 50.0), 0.0);
            m.teleporter_creature(id_autre, Vec2::new(52.0, 54.0), std::f32::consts::PI);
            assert!(m.enregistrer_interaction_sociale(id_obs, id_autre, rep, 0.9));
            for _ in 0..90 {
                m.pas();
                assert_eq!(m.energie_totale_exacte(), budget);
            }
            (m.creatures[0].corps.position - m.creatures[1].corps.position).norme()
        };

        let dist_allie = simuler(0.85);
        let dist_tricheur = simuler(-0.85);
        assert!(
            dist_tricheur - dist_allie > 3.0,
            "2 câbles stéréo doivent suffire à approcher l'allié ({dist_allie:.2} u) et éviter le tricheur ({dist_tricheur:.2} u)"
        );
    }

    #[test]
    fn outils_stereo_guide_vers_pierre_et_casse_coque_avec_conservation_energie() {
        let mut cfg = ConfigMonde {
            graine: 17_402,
            largeur: 100.0,
            hauteur: 100.0,
            energie_totale_max: 30_000.0,
            granules_initiales: 0,
            debit_nourriture: 0.0,
            ..Default::default()
        };
        cfg.creatures.nombre = 0;
        cfg.evolution.actif = false;
        cfg.vie_interieure.actif = true;
        cfg.outils.actif = true;
        cfg.outils.perception_stereo = true;
        cfg.outils.seuil_saisir = 0.35;
        cfg.outils.seuil_frapper = 0.25;
        cfg.outils.nombre_pierres = 0;
        cfg.outils.nombre_coques = 0;
        cfg.outils.debit_coques = 0.0;

        // Guidage stéréo pur (sans aucun script) :
        // OutilG/D → MotD/G (+1,8), CoqueG/D → MotD/G (+1,8), OutilG/D + PorteOutil → ActionOutil.
        let mut g = Genome::immobile(&cfg.creatures);
        g.biais_sorties = [0.25, 0.25];
        g.biais_outil = -0.2;
        for (src, dst, w) in [
            (
                RefNeurone::Interne {
                    etat: crate::genome::EtatInterne::OutilGauche,
                },
                RefNeurone::Sortie { cote: Cote::Droite },
                1.8,
            ),
            (
                RefNeurone::Interne {
                    etat: crate::genome::EtatInterne::OutilDroite,
                },
                RefNeurone::Sortie { cote: Cote::Gauche },
                1.8,
            ),
            (
                RefNeurone::Interne {
                    etat: crate::genome::EtatInterne::CoqueGauche,
                },
                RefNeurone::Sortie { cote: Cote::Droite },
                1.8,
            ),
            (
                RefNeurone::Interne {
                    etat: crate::genome::EtatInterne::CoqueDroite,
                },
                RefNeurone::Sortie { cote: Cote::Gauche },
                1.8,
            ),
            (
                RefNeurone::Interne {
                    etat: crate::genome::EtatInterne::OutilGauche,
                },
                RefNeurone::ActionOutil,
                1.2,
            ),
            (
                RefNeurone::Interne {
                    etat: crate::genome::EtatInterne::OutilDroite,
                },
                RefNeurone::ActionOutil,
                1.2,
            ),
            (
                RefNeurone::Interne {
                    etat: crate::genome::EtatInterne::PorteOutil,
                },
                RefNeurone::ActionOutil,
                1.2,
            ),
        ] {
            g.cables.push(crate::genome::CableGene {
                source: src,
                cible: dst,
                poids: w,
                actif: true,
            });
        }

        let mut m = Monde::nouveau_avec_population(cfg, vec![(g, 1)]).unwrap().0;
        let budget = m.energie_totale_exacte();
        let id_c = m.creatures[0].id;
        m.teleporter_creature(id_c, Vec2::new(40.0, 50.0), 0.0);
        // Pierre légèrement à gauche, coque dure à droite plus loin.
        m.placer_objet_outil(Vec2::new(45.0, 52.0));
        assert!(
            m.placer_coque_dure(Vec2::new(52.0, 48.0), Energie::depuis_unites(55.0))
                .is_some()
        );
        assert_eq!(m.energie_totale_exacte(), budget);

        for _ in 0..300 {
            m.pas();
            assert_eq!(m.energie_totale_exacte(), budget);
        }
        assert_eq!(
            m.coques_cassees(),
            1,
            "le guidage stéréo doit mener à la pierre puis casser la coque décalée"
        );
    }

    #[test]
    fn meta_plasticite_v21_conserve_energie_determinisme_et_derive_synaptique() {
        let faire_config = || {
            let mut c = ConfigMonde {
                graine: 1801,
                largeur: 80.0,
                hauteur: 80.0,
                energie_totale_max: 60_000.0,
                granules_initiales: 260,
                debit_nourriture: 12.0,
                ..ConfigMonde::default()
            };
            c.evolution.actif = true;
            c.evolution.population_initiale = 18;
            c.evolution.population_min = 6;
            c.predation.actif = true;
            c.vie_interieure.actif = true;
            c.vie_interieure.memoire_recurrente = true;
            c.cognition.actif = true;
            c.cognition.plasticite_hebb_active = false;
            c.cognition.meta_plasticite_active = true;
            c.cognition.proba_muter_plasticite_cable = 0.45;
            c.cognition.proba_basculer_modulateur = 0.20;
            c.reproduction.actif = true;
            c
        };

        // Créer une population de départ avec une synapse plastique + un caché modulateur
        // pour vérifier l'apprentissage en vie, le coût énergétique exact et le déterminisme.
        let cfg1 = faire_config();
        let mut g = Genome::braitenberg(&cfg1.creatures);
        g.neurones_caches.push(crate::genome::NeuroneCache {
            id: 10,
            biais: 0.2,
            tau: 2.0,
        });
        g.prochain_id = 11;
        g.cables.push(crate::genome::CableGene {
            source: crate::genome::RefNeurone::Entree {
                paire: 1,
                cote: crate::genome::Cote::Gauche,
                canal: 0,
            },
            cible: crate::genome::RefNeurone::Cache { id: 10 },
            poids: 1.0,
            actif: true,
        });
        g.regles_plasticite
            .push(crate::genome::ReglePlasticiteCable {
                source: g.cables[0].source,
                cible: g.cables[0].cible,
                plasticite: crate::cerveau::PlasticiteLocale {
                    eta: 0.7,
                    a: 1.0,
                    b: 0.0,
                    c: 0.0,
                    d: 0.0,
                    tau_eligibilite: 4.0,
                },
            });
        g.modulateurs_internes.push(10);
        g.valider().expect("génome V2.1 valide");

        let mut m1 = Monde::nouveau_avec_population(cfg1, vec![(g.clone(), 16)])
            .unwrap()
            .0;
        let mut m2 = Monde::nouveau_avec_population(faire_config(), vec![(g, 16)])
            .unwrap()
            .0;
        let budget = m1.energie_totale_exacte();
        assert_eq!(m1.empreinte(), m2.empreinte());

        for _ in 0..900 {
            m1.pas();
            m2.pas();
            assert_eq!(
                m1.energie_totale_exacte(),
                budget,
                "l'énergie doit rester exacte au millième avec la méta-plasticité V2.1"
            );
        }
        assert_eq!(
            m1.empreinte(),
            m2.empreinte(),
            "la méta-plasticité V2.1 doit être 100 % déterministe bit à bit"
        );
        let modes = crate::telemetrie::calculer_modes(
            m1.creatures(),
            crate::telemetrie::SEUIL_PERSISTANCE_GEN,
        );
        assert!(
            modes.derive_synaptique_moy > 1e-4,
            "la dérive synaptique V2.1 doit être strictement positive (eu {})",
            modes.derive_synaptique_moy
        );
        assert!(
            modes.pct_synapses_plastiques > 0.0,
            "la télémétrie doit refléter les synapses plastiques actives"
        );
    }

    #[test]
    fn memoire_rapide_v22_reussit_palier2_ood_sans_table_memoire_sociale() {
        // Test de vérité scientifique V2.2 (SUBSTRAT-V2.md §3 Pilier 1.3) :
        // `[memoire_sociale]` est TOTALEMENT DÉSACTIVÉ (zéro table sociale codée
        // en dur dans le moteur). La créature dispose uniquement de `MemoireRapide`
        // (*Fast Weights* clé→valeur neutre) et des signatures individuelles continues.
        // On teste deux paires de signatures OOD permutées + ablation causale.
        let faire_config = || {
            let mut c = ConfigMonde {
                graine: 1802,
                largeur: 100.0,
                hauteur: 100.0,
                energie_totale_max: 40_000.0,
                granules_initiales: 0,
                debit_nourriture: 0.0,
                ..ConfigMonde::default()
            };
            c.evolution.actif = false;
            c.predation.actif = true;
            c.vie_interieure.actif = true;
            c.vie_interieure.memoire_recurrente = true;
            c.memoire_sociale.actif = false;
            c.memoire_rapide.actif = true;
            c.memoire_rapide.portee_signature = 28.0;
            c.memoire_rapide.declin_par_s = 0.001;
            c.memoire_rapide.vitesse_ecriture = 6.0;
            c
        };

        let cfg0 = faire_config();
        let mut g = Genome::immobile(&cfg0.creatures);
        g.capacite_memoire_rapide = 1.0;
        g.biais_sorties = [0.35, 0.35];
        g.biais_memoire_porte = 1.5; // fermée à V=0 (1.5 − 0.9 − 0.9 < 0), ouverte dès |V| fort (> 0.8)
        // Deux neurones cachés asymétriques détectent |ValenceInterne| avec tanh :
        // H10 s'active sur valence positive, H11 sur valence négative.
        g.neurones_caches.push(crate::genome::NeuroneCache {
            id: 10,
            biais: -1.5,
            tau: 0.05,
        });
        g.neurones_caches.push(crate::genome::NeuroneCache {
            id: 11,
            biais: -1.5,
            tau: 0.05,
        });
        g.prochain_id = 12;
        g.biais_memoire_val0 = 0.5; // centré à 0 ; ValenceInterne pousse vers 1 (+) ou 0 (−)
        for (src, dst, w) in [
            (
                crate::genome::RefNeurone::Interne {
                    etat: crate::genome::EtatInterne::ValenceInterne,
                },
                crate::genome::RefNeurone::Cache { id: 10 },
                3.0,
            ),
            (
                crate::genome::RefNeurone::Interne {
                    etat: crate::genome::EtatInterne::ValenceInterne,
                },
                crate::genome::RefNeurone::Cache { id: 11 },
                -3.0,
            ),
            (
                crate::genome::RefNeurone::Cache { id: 10 },
                crate::genome::RefNeurone::MemoirePorte,
                1.0,
            ),
            (
                crate::genome::RefNeurone::Cache { id: 11 },
                crate::genome::RefNeurone::MemoirePorte,
                1.0,
            ),
            (
                crate::genome::RefNeurone::Interne {
                    etat: crate::genome::EtatInterne::ValenceInterne,
                },
                crate::genome::RefNeurone::MemoireValEcrire0,
                0.6,
            ),
            // Guidage bilatéral croisé sur la valeur rappelée : +approche, −évite.
            (
                crate::genome::RefNeurone::Interne {
                    etat: crate::genome::EtatInterne::MemoireGauche,
                },
                crate::genome::RefNeurone::Sortie {
                    cote: crate::genome::Cote::Droite,
                },
                2.5,
            ),
            (
                crate::genome::RefNeurone::Interne {
                    etat: crate::genome::EtatInterne::MemoireDroite,
                },
                crate::genome::RefNeurone::Sortie {
                    cote: crate::genome::Cote::Gauche,
                },
                2.5,
            ),
            // Freiner / accélérer légèrement selon la valeur globale rappelée.
            (
                crate::genome::RefNeurone::Interne {
                    etat: crate::genome::EtatInterne::MemoireGauche,
                },
                crate::genome::RefNeurone::Sortie {
                    cote: crate::genome::Cote::Gauche,
                },
                -1.2,
            ),
            (
                crate::genome::RefNeurone::Interne {
                    etat: crate::genome::EtatInterne::MemoireDroite,
                },
                crate::genome::RefNeurone::Sortie {
                    cote: crate::genome::Cote::Droite,
                },
                -1.2,
            ),
        ] {
            g.cables.push(crate::genome::CableGene {
                source: src,
                cible: dst,
                poids: w,
                actif: true,
            });
        }
        g.valider().expect("génome V2.2 valide");

        let partenaire = Genome::immobile(&cfg0.creatures);

        // Exécute le protocole OOD pour une paire de signatures arbitraires `(sig_allie, sig_tricheur)`.
        let mesurer_ood = |sig_allie: [f32; 3], sig_tricheur: [f32; 3], ablation: bool| -> f32 {
            let (mut monde, _) = Monde::nouveau_avec_population(
                faire_config(),
                vec![(g.clone(), 1), (partenaire.clone(), 1)],
            )
            .unwrap();
            let id_obs = monde.creatures()[0].id;
            let id_p = monde.creatures()[1].id;
            let budget = monde.energie_totale_exacte();

            // 1. Rencontre d'apprentissage avec l'allié (valence positive +0.9).
            monde.definir_signature_creature(id_p, sig_allie);
            monde.teleporter_creature(id_obs, Vec2::new(46.0, 50.0), 0.0);
            monde.teleporter_creature(id_p, Vec2::new(54.0, 50.0), std::f32::consts::PI);
            monde.appliquer_valence_interne(id_obs, 0.9);
            for _ in 0..20 {
                monde.pas();
            }

            // 2. Rencontre d'apprentissage avec le tricheur (valence négative −0.9).
            monde.definir_signature_creature(id_p, sig_tricheur);
            monde.teleporter_creature(id_obs, Vec2::new(46.0, 50.0), 0.0);
            monde.teleporter_creature(id_p, Vec2::new(54.0, 50.0), std::f32::consts::PI);
            monde.creatures[0].neuromodulateur = -0.9;
            for _ in 0..20 {
                monde.pas();
            }
            // Retour à une valence neutre (0.0) avant l'évaluation comportementale.
            monde.creatures[0].neuromodulateur = 0.0;
            if ablation {
                assert!(monde.effacer_memoire_rapide_creature(id_obs));
            }
            assert_eq!(monde.energie_totale_exacte(), budget);

            // 3. Évaluation contrôlée (partenaire décalé à +25° à 8 u) sur deux clones de l'état.
            let mut m_allie = monde.clone();
            let mut m_tricheur = monde;
            let pos_part = Vec2::new(50.0 + 8.0 * 0.44f32.cos(), 50.0 + 8.0 * 0.44f32.sin());

            m_allie.definir_signature_creature(id_p, sig_allie);
            m_allie.teleporter_creature(id_obs, Vec2::new(50.0, 50.0), 0.0);
            m_allie.teleporter_creature(id_p, pos_part, std::f32::consts::PI);

            m_tricheur.definir_signature_creature(id_p, sig_tricheur);
            m_tricheur.teleporter_creature(id_obs, Vec2::new(50.0, 50.0), 0.0);
            m_tricheur.teleporter_creature(id_p, pos_part, std::f32::consts::PI);

            let (mut s_a, mut s_t) = (0.0f32, 0.0f32);
            for _ in 0..180 {
                m_allie.pas();
                m_tricheur.pas();
                s_a += (m_allie.creatures()[0].corps.position
                    - m_allie.creatures()[1].corps.position)
                    .norme();
                s_t += (m_tricheur.creatures()[0].corps.position
                    - m_tricheur.creatures()[1].corps.position)
                    .norme();
            }
            (s_t - s_a) / 180.0
        };

        // Manche OOD 1 : paire de signatures (X, Y)
        let delta1 = mesurer_ood([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], false);
        // Manche OOD 2 : signatures permutées et inédites (Z, −X)
        let delta2 = mesurer_ood([0.0, 0.0, 1.0], [-1.0, 0.2, 0.0], false);
        // Contrôle d'ablation causale : mémoire rapide effacée
        let delta_abl = mesurer_ood([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], true);

        assert!(
            delta1 > 1.5,
            "manche OOD 1 : la mémoire rapide doit différencier allié/tricheur (Δ={delta1:.2} u)"
        );
        assert!(
            delta2 > 1.5,
            "manche OOD 2 (permutée) : la généralisation OOD doit tenir (Δ={delta2:.2} u)"
        );
        assert!(
            delta_abl.abs() < 1e-4,
            "sous ablation de la mémoire rapide, l'écart doit être nul (eu {delta_abl:.4} u)"
        );
    }

    #[test]
    fn memoire_rapide_v22_conserve_energie_et_determinisme_en_evolution() {
        let faire_config = || {
            let mut c = ConfigMonde {
                graine: 1803,
                largeur: 80.0,
                hauteur: 80.0,
                energie_totale_max: 60_000.0,
                granules_initiales: 260,
                debit_nourriture: 12.0,
                ..ConfigMonde::default()
            };
            c.evolution.actif = true;
            c.evolution.population_initiale = 18;
            c.evolution.population_min = 6;
            c.predation.actif = true;
            c.vie_interieure.actif = true;
            c.vie_interieure.memoire_recurrente = true;
            c.cognition.actif = true;
            c.cognition.meta_plasticite_active = true;
            c.reproduction.actif = true;
            c.memoire_rapide.actif = true;
            c
        };

        let mut m1 = Monde::nouveau(faire_config()).unwrap();
        let mut m2 = Monde::nouveau(faire_config()).unwrap();
        let budget = m1.energie_totale_exacte();
        assert_eq!(m1.empreinte(), m2.empreinte());
        for _ in 0..900 {
            m1.pas();
            m2.pas();
            assert_eq!(m1.energie_totale_exacte(), budget);
        }
        assert_eq!(
            m1.empreinte(),
            m2.empreinte(),
            "V2.1 + V2.2 doivent rester 100 % déterministes bit à bit"
        );
    }

    #[test]
    fn objets_physiques_v23_verrou_cooperatif_solo_echoue_et_duo_fracture_energie_exacte() {
        let faire_config = || {
            let mut c = ConfigMonde {
                graine: 18_301,
                largeur: 80.0,
                hauteur: 80.0,
                energie_totale_max: 40_000.0,
                granules_initiales: 0,
                debit_nourriture: 0.0,
                ..ConfigMonde::default()
            };
            c.creatures.nombre = 0;
            c.evolution.actif = false;
            c.objets_physiques.actif = true;
            c.objets_physiques.nombre_legers = 0;
            c.objets_physiques.nombre_moyens = 0;
            c.objets_physiques.nombre_lourds = 0;
            c
        };

        let cfg0 = faire_config();
        // Génome témoin qui saisit un objet léger proche (`biais_prehension = 1.0`)
        // et applique une impulsion soutenue (`biais_impulsion = 1.0`).
        let mut g_acteur = Genome::immobile(&cfg0.creatures);
        g_acteur.biais_prehension = 1.0;
        g_acteur.biais_impulsion = 1.0;

        // 1. Créature isolée avec objet léger face à un objet lourd coopératif : échoue.
        let (mut m_solo, _) =
            Monde::nouveau_avec_population(faire_config(), vec![(g_acteur.clone(), 1)]).unwrap();
        let budget_solo = m_solo.energie_totale_exacte();
        let id_c0 = m_solo.creatures()[0].id;
        m_solo.teleporter_creature(id_c0, Vec2::new(37.2, 40.0), 0.0);
        m_solo
            .placer_objet_physique(ObjetPhysique::leger(0, Vec2::new(38.0, 40.0)))
            .unwrap();
        let id_lourd_s = m_solo
            .placer_objet_physique(ObjetPhysique::lourd_cooperatif(
                0,
                Vec2::new(40.0, 40.0),
                Energie::depuis_unites(160.0),
            ))
            .unwrap();
        for _ in 0..180 {
            m_solo.pas();
            assert_eq!(m_solo.energie_totale_exacte(), budget_solo);
        }
        assert_eq!(
            m_solo.objets_fractures(),
            0,
            "une créature seule même armée ne doit pas fracturer un objet lourd coopératif"
        );
        let obj_s = m_solo
            .objets_physiques()
            .iter()
            .find(|o| o.id == id_lourd_s)
            .expect("l'objet lourd doit rester intact en solo");
        assert!(
            (obj_s.position - Vec2::new(40.0, 40.0)).norme() < 1e-4,
            "une créature seule ne doit pas déplacer un objet lourd"
        );

        // 2. Duo coopératif (1 porteur d'objet léger + 1 pousseur) : déplace ET fracture !
        let mut g_pousseur = Genome::immobile(&cfg0.creatures);
        g_pousseur.biais_impulsion = 1.0;
        let (mut m_duo, _) =
            Monde::nouveau_avec_population(faire_config(), vec![(g_acteur, 1), (g_pousseur, 1)])
                .unwrap();
        let budget_duo = m_duo.energie_totale_exacte();
        let id_a = m_duo.creatures()[0].id;
        let id_b = m_duo.creatures()[1].id;
        m_duo.teleporter_creature(id_a, Vec2::new(37.2, 39.2), 0.0);
        m_duo.teleporter_creature(id_b, Vec2::new(37.2, 40.8), 0.0);
        m_duo
            .placer_objet_physique(ObjetPhysique::leger(0, Vec2::new(37.9, 39.2)))
            .unwrap();
        m_duo
            .placer_objet_physique(ObjetPhysique::lourd_cooperatif(
                0,
                Vec2::new(40.0, 40.0),
                Energie::depuis_unites(160.0),
            ))
            .unwrap();
        for _ in 0..180 {
            m_duo.pas();
            assert_eq!(m_duo.energie_totale_exacte(), budget_duo);
        }
        assert_eq!(
            m_duo.objets_fractures_coop(),
            1,
            "le duo coopératif doit fracturer l'objet lourd"
        );
        assert!(
            m_duo.granules().len() >= 4,
            "la fracture doit libérer les granules comestibles exactes"
        );
    }

    #[test]
    fn objets_physiques_v23_liaison_abri_et_determinisme_evolution() {
        let faire_config = || {
            let mut c = ConfigMonde {
                graine: 18_302,
                largeur: 80.0,
                hauteur: 80.0,
                energie_totale_max: 60_000.0,
                granules_initiales: 220,
                debit_nourriture: 10.0,
                ..ConfigMonde::default()
            };
            c.evolution.actif = true;
            c.evolution.population_initiale = 16;
            c.evolution.population_min = 6;
            c.predation.actif = true;
            c.vie_interieure.actif = true;
            c.vie_interieure.memoire_recurrente = true;
            c.cognition.actif = true;
            c.cognition.meta_plasticite_active = true;
            c.memoire_rapide.actif = true;
            c.objets_physiques.actif = true;
            c.objets_physiques.nombre_legers = 8;
            c.objets_physiques.nombre_moyens = 6;
            c.objets_physiques.nombre_lourds = 4;
            c
        };

        let mut m1 = Monde::nouveau(faire_config()).unwrap();
        let mut m2 = Monde::nouveau(faire_config()).unwrap();
        let budget = m1.energie_totale_exacte();
        for _ in 0..600 {
            m1.pas();
            m2.pas();
            assert_eq!(m1.energie_totale_exacte(), budget);
        }
        assert_eq!(
            m1.empreinte(),
            m2.empreinte(),
            "V2.1 + V2.2 + V2.3 doivent rester 100 % déterministes bit à bit"
        );
    }

    #[test]
    fn substrat_v2_complet_18d_conserve_energie_protege_modules_et_determinisme() {
        let faire_config = || {
            let mut c = ConfigMonde {
                graine: 18_401,
                largeur: 80.0,
                hauteur: 80.0,
                energie_totale_max: 65_000.0,
                granules_initiales: 240,
                debit_nourriture: 11.0,
                ..ConfigMonde::default()
            };
            c.evolution.actif = true;
            c.evolution.population_initiale = 18;
            c.evolution.population_min = 6;
            c.evolution.proba_symetriser_circuit = 0.06;
            c.evolution.proba_dupliquer_module = 0.04;
            c.predation.actif = true;
            c.vie_interieure.actif = true;
            c.vie_interieure.memoire_recurrente = true;
            c.cognition.actif = true;
            c.cognition.meta_plasticite_active = true;
            c.cognition.modularite_protegee = true;
            c.culture.actif = true;
            c.culture.audition_stereo = true;
            c.culture.spectre_vocal_actif = true;
            c.culture.observation_comportementale = true;
            c.memoire_rapide.actif = true;
            c.objets_physiques.actif = true;
            c.objets_physiques.nombre_legers = 8;
            c.objets_physiques.nombre_moyens = 6;
            c.objets_physiques.nombre_lourds = 4;
            c
        };

        let mut m1 = Monde::nouveau(faire_config()).unwrap();
        let mut m2 = Monde::nouveau(faire_config()).unwrap();
        let budget = m1.energie_totale_exacte();
        assert_eq!(m1.empreinte(), m2.empreinte());
        for _ in 0..600 {
            m1.pas();
            m2.pas();
            assert_eq!(m1.energie_totale_exacte(), budget);
        }
        assert_eq!(
            m1.empreinte(),
            m2.empreinte(),
            "le Substrat V2 complet (18a+18b+18c+18d) doit être 100 % déterministe bit à bit"
        );
    }

    #[test]
    fn impulsion_v23_exige_cone_orientation_frontal_et_refuse_dos_tourne() {
        let faire_config = || {
            let mut c = ConfigMonde {
                graine: 19_601,
                largeur: 80.0,
                hauteur: 80.0,
                energie_totale_max: 40_000.0,
                granules_initiales: 0,
                debit_nourriture: 0.0,
                ..ConfigMonde::default()
            };
            c.creatures.nombre = 0;
            c.evolution.actif = false;
            c.objets_physiques.actif = true;
            c.objets_physiques.nombre_legers = 0;
            c.objets_physiques.nombre_moyens = 0;
            c.objets_physiques.nombre_lourds = 0;
            c
        };

        let cfg0 = faire_config();
        let mut g_frappeur = Genome::immobile(&cfg0.creatures);
        g_frappeur.biais_prehension = 1.0;
        g_frappeur.biais_impulsion = 1.0;

        // 1. Créature qui tourne le dos (π) ou le flanc (π/2, hors cône ±60°) :
        //    aucun impact, aucun déplacement, aucune fracture.
        for orientation in [std::f32::consts::PI, std::f32::consts::FRAC_PI_2] {
            let (mut m, _) =
                Monde::nouveau_avec_population(faire_config(), vec![(g_frappeur.clone(), 1)])
                    .unwrap();
            let budget = m.energie_totale_exacte();
            let id_c = m.creatures()[0].id;
            m.teleporter_creature(id_c, Vec2::new(37.4, 40.0), orientation);
            m.placer_objet_physique(ObjetPhysique::leger(0, Vec2::new(37.4, 40.0)))
                .unwrap();
            let id_moy = m
                .placer_objet_physique(ObjetPhysique::moyen_energetique(
                    0,
                    Vec2::new(40.0, 40.0),
                    Energie::depuis_unites(70.0),
                ))
                .unwrap();
            for _ in 0..120 {
                m.pas();
                assert_eq!(m.energie_totale_exacte(), budget);
            }
            assert_eq!(
                m.objets_fractures(),
                0,
                "orientation {orientation:.2} rad hors cône frontal ne doit pas fracturer"
            );
            let obj = m
                .objets_physiques()
                .iter()
                .find(|o| o.id == id_moy)
                .expect("l'objet moyen doit rester intact");
            assert!(
                (obj.integrite - 1.0).abs() < 1e-6,
                "intégrité doit rester à 1,0 hors cône frontal (eu {})",
                obj.integrite
            );
            assert!(
                (obj.position - Vec2::new(40.0, 40.0)).norme() < 1e-4,
                "l'objet ne doit pas être poussé dos tourné"
            );
        }

        // 2. Même configuration mais face à l'objet (orientation 0,35 rad ≈ 20° dans le cône ±60°) :
        //    percute et fracture en conservation exacte de l'énergie.
        let (mut m_face, _) =
            Monde::nouveau_avec_population(faire_config(), vec![(g_frappeur, 1)]).unwrap();
        let budget_f = m_face.energie_totale_exacte();
        let id_c = m_face.creatures()[0].id;
        m_face.teleporter_creature(id_c, Vec2::new(37.4, 40.0), 0.35);
        m_face
            .placer_objet_physique(ObjetPhysique::leger(0, Vec2::new(37.8, 40.0)))
            .unwrap();
        m_face
            .placer_objet_physique(ObjetPhysique::moyen_energetique(
                0,
                Vec2::new(40.0, 40.0),
                Energie::depuis_unites(70.0),
            ))
            .unwrap();
        for _ in 0..120 {
            m_face.pas();
            assert_eq!(m_face.energie_totale_exacte(), budget_f);
        }
        assert_eq!(
            m_face.objets_fractures(),
            1,
            "une créature orientée dans le cône frontal (±60°) avec outil doit fracturer l'objet moyen"
        );
    }
}
