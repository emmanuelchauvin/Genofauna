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
pub(super) const NOUVEAUX_TIRAGES_GRANULE: u32 = 10;

/// Nombre maximal de tirages pour placer un corps hors des obstacles
/// (étape 5c). Avec les fourrés de la démo (8 % du monde), la probabilité
/// d'échouer 100 fois de suite est négligeable.
pub(super) const TIRAGES_MAX_CORPS: u32 = 100;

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
pub(super) struct Cumuls {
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
    pub(super) fn espece_est_toxique(&self, espece: u8) -> bool {
        if let Some(fd) = &self.flore_dynamique {
            fd.est_toxique(espece)
        } else {
            self.config.flore.est_toxique(espece)
        }
    }

    #[inline]
    pub(super) fn espece_est_fruit(&self, espece: u8) -> bool {
        if let Some(fd) = &self.flore_dynamique {
            fd.est_fruit(espece)
        } else {
            self.config.flore.est_fruit(espece)
        }
    }

    #[inline]
    pub(super) fn facteur_energie_espece(&self, espece: u8) -> f32 {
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

    /// Note un événement dans le journal, s'il est tenu. L'événement n'est
    /// construit que dans ce cas (fermeture), pour ne rien coûter sinon.
    pub(super) fn noter(&mut self, evenement: impl FnOnce() -> Evenement) {
        if self.journal.is_some() {
            let evenement = evenement();
            if let Some(journal) = &mut self.journal {
                journal.push(evenement);
            }
        }
    }

    pub(super) fn nouvel_identifiant(&mut self) -> Identifiant {
        let id = self.prochain_id;
        self.prochain_id += 1;
        id
    }
}

mod ecologie;
mod empreinte;
mod migration;
mod objets;
mod perception;
mod physique;
mod reproduction;
mod social_culture;

use perception::{Apercu, Crieur, inverser_gradient_signe};
use physique::Place;

#[cfg(test)]
mod tests;
