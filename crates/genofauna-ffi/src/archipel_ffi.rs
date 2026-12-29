//! Pont C temps réel pour le continent `2 × 2` (`Archipel`, étape 8a).
//!
//! Permet à Unity 6.7 LTS de :
//! - charger un continent depuis un fichier TOML d'archipel (`config/archipel-2x2-7b-ctrnn.toml`)
//!   avec éventuellement des populations pré-évoluées (`dossier/<ilot>/population-final.json`)
//!   ou une population de départ (`fichier.json:N;...`) ;
//! - faire avancer les 4 îlots en parallèle (`rayon`) pas à pas (fluide à 30/60 FPS)
//!   ou en accéléré (jusqu'à ×50), tout en synchronisant exactement les migrations ;
//! - lire en tampons plats sans allocation les statistiques, frontières, obstacles,
//!   granules et créatures (y compris faim, peur, fatigue et récurrence CTRNN) ;
//! - inspecter le détail complet (organes, cônes de vue, cerveau CTRNN vivant)
//!   de la créature sélectionnée ;
//! - transférer directement une créature d'un îlot à l'autre (énergie globale
//!   conservée au millième exact), l'exporter ou l'importer au format JSON autonome
//!   `CreatureExportee`.

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char};
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use genofauna_core::archipel::{
    Archipel, Bord, ConfigArchipel, ConfigIlot, ConfigLienFrontiere, ModeFrontiere,
};
use genofauna_core::creature::Pilote;
use genofauna_core::evenements::OrigineGranule;
use genofauna_core::export::CreatureExportee;
use genofauna_core::genome::{Classe, Genome, RefNeurone};
use genofauna_core::obstacles::{Fourre, obstacles_des_fourres};
use genofauna_core::organes::TypeOrgane;
use genofauna_core::{
    ConfigClimat, ConfigCognition, ConfigCulture, ConfigEcologie, ConfigFlore, ConfigMonde,
    ConfigNiche, ConfigReproduction, ConfigSocial, ConfigTerrain, ConfigVieInterieure, ConfigVol,
    EntreeArchive, MetriquesModes,
};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

/// Intervalle minimal en pas simulés entre deux recalculs MODES côté FFI
/// (`15` pas = `0,5 s` simulée = 2 Hz à ×1).
const INTERVALLE_CACHE_MODES_PAS: u64 = 15;

/// Poignée opaque exposée à Unity pour piloter un continent temps réel.
pub struct ArchipelFfi {
    archipel: Archipel,
    obstacles_par_ilot: Vec<Vec<[f32; 4]>>,
    cache_modes: RefCell<Vec<Option<(u64, MetriquesModes)>>>,
}

thread_local! {
    static DERNIERE_ERREUR: RefCell<CString> = RefCell::new(CString::new("").expect("chaîne vide"));
}

fn enregistrer_erreur(msg: impl Into<String>) {
    let propre = msg.into().replace('\0', " ");
    let cs = CString::new(propre).unwrap_or_else(|_| CString::new("erreur interne").unwrap());
    DERNIERE_ERREUR.with(|cell| *cell.borrow_mut() = cs);
}

fn effacer_erreur() {
    DERNIERE_ERREUR.with(|cell| *cell.borrow_mut() = CString::new("").unwrap());
}

/// Statistiques temps réel d'un îlot, transférées en bloc plat vers Unity.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct GfStatIlot {
    pub largeur: f32,
    pub hauteur: f32,
    pub rayon_granule: f32,
    pub cout_froid_nord: f32,
    pub periode_saison_nourriture: f32,
    pub gradient_nord_sud: f32,
    pub temps_s: f64,
    pub pas: u64,
    pub population: u32,
    pub herbivores: u32,
    pub omnivores: u32,
    pub carnivores: u32,
    pub migrants_presents: u32,
    pub en_attente_file: u32,
    pub nb_granules: u32,
    pub code_ilot: u16,
    pub _pad: u16,
    pub migrations_sortantes: u64,
    pub migrations_entrantes: u64,
    pub energie_ilot: f32,
    pub reservoir: f32,
    pub budget_nominal: f32,
    pub faim_moy: f32,
    pub peur_moy: f32,
    pub fatigue_moy: f32,
    pub pct_recurrent: f32,
    /// Éclairement ambiant courant dans `[lumiere_nuit_min ; 1.0]` (`1.0` sans cycle jour/nuit).
    pub lumiere: f32,
    /// Phase du cycle jour/nuit dans `[0 ; 1[` (`0.0` aube, `0.25` midi, `0.5` crépuscule, `0.75` minuit).
    pub phase_jour: f32,
    /// Multiplicateur saisonnier courant du débit végétal (`1.0` si symétrique).
    pub saison_facteur: f32,
    /// Moyenne du gène `vision_nocturne` dans la population vivante (`[0 ; 1]`).
    pub vision_nocturne_moy: f32,
    /// Moyenne du gène `plasticite_delta` dans la population vivante (`[0 ; 1]`).
    pub plasticite_delta_moy: f32,
    /// Moyenne du gène `carapace` dans la population vivante (`[0 ; 1]`, étape 8b.3b).
    pub carapace_moy: f32,
    /// Moyenne du signal `cri` dans la population vivante (`[0 ; 1]`, étape 8b.3b).
    pub cri_moy: f32,
    /// Moyenne du gène `aquatique` dans la population vivante (`[0 ; 1]`, étape 8b.3c).
    pub aquatique_moy: f32,
    /// Moyenne du gène `vol` dans la population vivante (`[0 ; 1]`, étape 9a).
    pub vol_moy: f32,
    /// Nombre d'espèces biologiques actives sur cet îlot (étape 10a ; `0` si inactif).
    pub nb_especes: u32,
    /// `1` si la reproduction sexuée / spéciation est active sur cet îlot, `0` sinon.
    pub reproduction_sexuee: u8,
    pub _pad_repro: [u8; 3],
    /// Moyenne du gène `camouflage` dans la population vivante (`[0 ; 1]`, étape 10b).
    pub camouflage_moy: f32,
    /// Moyenne du gène `venin` dans la population vivante (`[0 ; 1]`, étape 10c).
    pub venin_moy: f32,
    /// Entropie de Shannon (bits) des espèces biologiques actives (MODES).
    pub entropie_especes: f32,
    /// Nombre de niches fonctionnelles occupées (`régime × milieu × vol × nocturne`, MODES).
    pub nb_niches: u32,
    /// Entropie de Shannon (bits) des niches fonctionnelles (MODES).
    pub entropie_niches: f32,
    /// Nombre de lignées fondatrices persistantes (`generation >= 5`, MODES).
    pub lignees_persistantes: u32,
    /// Complexité cérébrale effective pondérée par le coût métabolique (MODES).
    pub complexite_effective: f32,
    /// Nombre de morphologies distinctes actives (MODES).
    pub diversite_morphologique: u32,
    /// Nombre de nids actifs sur cet îlot (étape 12).
    pub nb_nids: u32,
    /// Moyenne du signal vocal/visuel libre A dans la population (étape 13).
    pub signal_a_moy: f32,
    /// Moyenne du signal vocal/visuel libre B dans la population (étape 13).
    pub signal_b_moy: f32,
    /// Moyenne du gène `plasticite_hebb` dans la population (étape 11).
    pub hebb_moy: f32,
    /// Nombre de créatures portant actuellement de la nourriture en poche/gueule (étape 12).
    pub nb_porteurs_niche: u32,
    /// Fertilité moyenne du sol vivant (`1.0` nominal, `< 1` surpâturé, `> 1` fertilisé).
    pub sol_fertilite_moy: f32,
}

/// État courant d'un lien de frontière d'un îlot (ouvert ou passage cyclique).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct GfLienFrontiere {
    /// `0` = Nord, `1` = Sud, `2` = Est, `3` = Ouest.
    pub bord_depart: u8,
    /// `1` si passage cyclique (pont/col), `0` si bord ouvert.
    pub cyclique: u8,
    /// `1` si ouvert à l'instant courant, `0` si fermé.
    pub ouvert: u8,
    pub _pad: u8,
    pub vers_ilot: u32,
    pub t_min: f32,
    pub t_max: f32,
}

/// Instantané plat d'une créature vivante pour le rendu 60 FPS et la sélection.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct GfCreature {
    pub id: u64,
    pub fondateur: u64,
    pub age_pas: u64,
    pub generation: u32,
    pub descendants: u32,
    pub x: f32,
    pub y: f32,
    pub orientation: f32,
    pub rayon: f32,
    pub rayon_adulte: f32,
    pub energie: f32,
    pub energie_max: f32,
    pub regime: f32,
    pub machoire: f32,
    pub faim: f32,
    pub peur: f32,
    pub fatigue: f32,
    pub effort: f32,
    /// `0` = herbivore, `1` = omnivore, `2` = carnivore.
    pub classe: u8,
    pub en_croissance: u8,
    pub est_recurrent: u8,
    pub nb_yeux: u8,
    pub ilot_origine: u16,
    pub nb_cables_actifs: u16,
    /// Altitude 3D du sol sous la créature (`0.0` sur terrain plat).
    pub altitude: f32,
    /// Gène de vision nocturne dans `[0 ; 1]` (`0` diurne, `1` nocturne).
    pub vision_nocturne: f32,
    /// Vitesse linéaire réelle sur le sol (unités/s), pilote la foulée 3D.
    pub vitesse: f32,
    /// Vitesse angulaire réelle (rad/s), pilote le roulis en virage et la queue.
    pub vitesse_angulaire: f32,
    /// Force génétique des déplaceurs (`[0,5 ; 1,5]`), pilote la musculature/pattes.
    pub force_moteur: f32,
    /// Portée visuelle maximale des yeux (`[5 ; 25]`), pilote la taille des yeux 3D.
    pub portee_oeil: f32,
    /// Plasticité associative DeltaNet (`[0 ; 1]`, étape 8b.3a).
    pub plasticite_delta: f32,
    /// Carapace défensive (`[0 ; 1]`, étape 8b.3b).
    pub carapace: f32,
    /// Intensité du cri / signal bioluminescent courant (`[0 ; 1]`, étape 8b.3b).
    pub cri: f32,
    /// Spécialisation aquatique (`[0 ; 1]`, étape 8b.3c : `0` terrestre, `0,5` amphibie, `1` aquatique).
    pub aquatique: f32,
    /// Angle réel de la première paire d'yeux (radians `[0 ; 1,5]` : frontal → latéral).
    pub angle_oeil_principal: f32,
    /// Morphologie héritable : `0` rampant, `1` bipède, `2` quadrupède, `3` hexapode, `4` arachnide.
    pub paires_pattes: u8,
    /// Organe buccal : `0` museau, `1` bec, `2` mandibules, `3` ventouse/trompe.
    pub type_bouche: u8,
    /// Motif dorsal : `0` uni, `1` bande, `2` rayures, `3` taches.
    pub motif: u8,
    pub _pad_morph: u8,
    /// Corpulence (`0` trapu/lourd → `1` svelte/fin).
    pub elancement: f32,
    /// Longueur du cou (`0` tête soudée → `1` long cou).
    pub longueur_cou: f32,
    /// Longueur de la queue (`0` sans queue → `1` longue queue/fouet).
    pub longueur_queue: f32,
    /// Segmentation / aspect squelettique (`0` lisse → `1` segments/côtes marqués).
    pub segmentation: f32,
    /// Teinte de peau propre à la lignée (`[0 ; 1]`).
    pub teinte: f32,
    /// Aptitude au vol 3D (`[0 ; 1]`, étape 9a).
    pub vol: f32,
    /// Hauteur de vol 3D courante au-dessus du sol/eau (u, étape 9a).
    pub hauteur_vol: f32,
    /// Identifiant d'espèce biologique émergente (étape 10a ; `0` si inactif).
    pub espece_id: u32,
    /// Gène de camouflage & embuscade (`[0 ; 1]`, étape 10b).
    pub camouflage: f32,
    /// Gène de venin offensif/défensif (`[0 ; 1]`, étape 10c).
    pub venin: f32,
    /// Niveau courant d'empoisonnement (`[0 ; 1]`, étape 10c).
    pub empoisonnement: f32,
    /// Énergie alimentaire transportée en poche/gueule (étape 12).
    pub energie_transportee: f32,
    /// Qualité d'abri d'un nid allié à la position courante (`[0 ; 1]`, étape 12).
    pub abri_nid: f32,
    /// Commande cérébrale courante de construction de niche (`[0 ; 1]`, étape 12).
    pub action_niche: f32,
    /// Gène de plasticité synaptique hebbienne (`[0 ; 1]`, étape 11).
    pub plasticite_hebb: f32,
    /// Espèce de la granule transportée (`0` herbe, `1..=3` fruits/baies, étape 12).
    pub espece_transportee: u8,
    pub _pad_niche: [u8; 3],
    /// Intensité du signal libre A émis au pas courant (`[0 ; 1]`, étape 13).
    pub signal_a: f32,
    /// Intensité du signal libre B émis au pas courant (`[0 ; 1]`, étape 13).
    pub signal_b: f32,
    /// Intensité reçue d'alliés sur le canal A (`[0 ; 1]`, étape 13/14e).
    pub ecoute_a: f32,
    /// Intensité reçue d'alliés sur le canal B (`[0 ; 1]`, étape 13/14e).
    pub ecoute_b: f32,
    /// Signal neuromodulateur interne Hebb dans `[−1 ; +1]` (étape 11).
    pub neuromodulateur: f32,
    /// `1` si la créature transporte une graine en transit (endozoochorie, étape 10).
    pub graine_transportee: u8,
    pub _pad_etape16: [u8; 3],
}

/// Instantané plat d'une granule (plante ou carcasse).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct GfGranule {
    pub x: f32,
    pub y: f32,
    pub altitude: f32,
    pub fraicheur: f32,
    pub est_carcasse: u8,
    /// Espèce de plante (`0` herbe, `1` or, `2` pourpre, `3` cyan ; `0` pour carcasse).
    pub espece: u8,
    pub _pad: [u8; 2],
}

/// Instantané plat d'un essaim de micro-faune (insectes / plancton, étape 10c).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct GfEssaim {
    pub x: f32,
    pub y: f32,
    pub altitude: f32,
    /// `1` si au-dessus de l'eau (plancton), `0` si au-dessus de la terre (insectes).
    pub est_plancton: u8,
    pub _pad: [u8; 3],
}

/// Instantané plat d'un nid / abri physique construit par la faune (étape 12).
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct GfNid {
    pub x: f32,
    pub y: f32,
    pub altitude: f32,
    pub rayon: f32,
    /// Intégrité normalisée dans `[0 ; 1]`.
    pub integrite: f32,
    /// Identifiant d'espèce propriétaire (`0` si spéciation inactive).
    pub espece_id: u32,
    /// Nombre cumulé de dépôts de nourriture effectués dans ce nid.
    pub depots_caches: u32,
}

/// Instantané plat d'un objet physique unifié V2.3 (`ObjetPhysique`) ou d'un
/// outil/coque V1 (`ObjetOutil` / `CoqueDure`) pour le rendu 3D temps réel.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct GfObjetPhysique {
    pub id: u64,
    pub porteur_id: u64,
    pub lie_a_id: u64,
    pub x: f32,
    pub y: f32,
    pub altitude: f32,
    pub rayon: f32,
    pub masse: f32,
    pub durete: f32,
    pub integrite: f32,
    pub energie_interne: f32,
    pub energie_liaison: f32,
    /// `0` = V2.3 `ObjetPhysique`, `1` = V1 pierre (`ObjetOutil`), `2` = V1 coque (`CoqueDure`).
    pub genre: u8,
    pub ancre: u8,
    pub bloquant: u8,
    pub _pad: u8,
}

// ---------------------------------------------------------------------------
// Chargement TOML d'un archipel (même schéma que `genofauna-lab`)
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct ConfigArchipelToml {
    #[serde(default = "pas_synchro_defaut")]
    pas_synchronisation: u32,
    #[serde(default = "cooldown_defaut")]
    cooldown_migration: f32,
    #[serde(default = "reequilibrage_defaut")]
    taux_reequilibrage_reservoir: f32,
    #[serde(default)]
    vie_interieure: Option<ConfigVieInterieure>,
    #[serde(default)]
    climat: Option<ConfigClimat>,
    #[serde(default)]
    flore: Option<ConfigFlore>,
    #[serde(default)]
    social: Option<ConfigSocial>,
    #[serde(default)]
    vol: Option<ConfigVol>,
    #[serde(default)]
    reproduction: Option<ConfigReproduction>,
    #[serde(default)]
    cognition: Option<ConfigCognition>,
    #[serde(default)]
    ecologie: Option<ConfigEcologie>,
    #[serde(default)]
    niche: Option<ConfigNiche>,
    #[serde(default)]
    culture: Option<ConfigCulture>,
    #[serde(default)]
    memoire_sociale: Option<genofauna_core::ConfigMemoireSociale>,
    #[serde(default)]
    memoire_rapide: Option<genofauna_core::ConfigMemoireRapide>,
    #[serde(default)]
    outils: Option<genofauna_core::ConfigOutils>,
    #[serde(default)]
    objets_physiques: Option<genofauna_core::ConfigObjetsPhysiques>,
    #[serde(default)]
    energie_max_creature: Option<f32>,
    #[serde(default)]
    duree_carcasse: Option<f32>,
    #[serde(default)]
    proba_symetriser_circuit: Option<f32>,
    #[serde(default)]
    proba_dupliquer_module: Option<f32>,
    #[serde(default)]
    config_base: Option<PathBuf>,
    ilots: Vec<ConfigIlotToml>,
}

fn pas_synchro_defaut() -> u32 {
    30
}
fn cooldown_defaut() -> f32 {
    30.0
}
fn reequilibrage_defaut() -> f32 {
    0.005
}

#[derive(Debug, Deserialize)]
struct ConfigIlotToml {
    nom: String,
    #[serde(default)]
    config: Option<PathBuf>,
    #[serde(default)]
    graine: Option<u64>,
    #[serde(default)]
    largeur: Option<f32>,
    #[serde(default)]
    hauteur: Option<f32>,
    #[serde(default)]
    taille_cellule_grille: Option<f32>,
    #[serde(default)]
    energie_totale_max: Option<f32>,
    #[serde(default)]
    debit_nourriture: Option<f32>,
    #[serde(default)]
    granules_initiales: Option<u32>,
    #[serde(default)]
    gradient_nord_sud: Option<f32>,
    #[serde(default)]
    periode_saison_nourriture: Option<f32>,
    #[serde(default)]
    cout_froid_nord: Option<f32>,
    #[serde(default)]
    population_initiale: Option<u32>,
    #[serde(default)]
    population_min: Option<u32>,
    #[serde(default)]
    population_max: Option<u32>,
    #[serde(default)]
    carnivores_min: Option<u32>,
    #[serde(default)]
    omnivores_min: Option<u32>,
    #[serde(default)]
    fourres: Option<Vec<Fourre>>,
    #[serde(default)]
    terrain: Option<ConfigTerrain>,
    #[serde(default)]
    flore: Option<ConfigFlore>,
    #[serde(default)]
    social: Option<ConfigSocial>,
    #[serde(default)]
    vol: Option<ConfigVol>,
    #[serde(default)]
    reproduction: Option<ConfigReproduction>,
    #[serde(default)]
    cognition: Option<ConfigCognition>,
    #[serde(default)]
    ecologie: Option<ConfigEcologie>,
    #[serde(default)]
    niche: Option<ConfigNiche>,
    #[serde(default)]
    culture: Option<ConfigCulture>,
    #[serde(default)]
    memoire_sociale: Option<genofauna_core::ConfigMemoireSociale>,
    #[serde(default)]
    memoire_rapide: Option<genofauna_core::ConfigMemoireRapide>,
    #[serde(default)]
    outils: Option<genofauna_core::ConfigOutils>,
    #[serde(default)]
    objets_physiques: Option<genofauna_core::ConfigObjetsPhysiques>,
    #[serde(default)]
    liens: Vec<ConfigLienFrontiere>,
}

#[derive(Debug, Deserialize)]
struct EntreePopulationJson {
    genome: Genome,
}

fn resoudre_chemin(base_fichier: &Path, cible: &Path) -> PathBuf {
    if cible.is_absolute() || cible.exists() {
        return cible.to_path_buf();
    }
    if let Some(parent) = base_fichier.parent() {
        let relatif = parent.join(cible);
        if relatif.exists() {
            return relatif;
        }
        if let Some(grand_parent) = parent.parent() {
            let depuis_racine = grand_parent.join(cible);
            if depuis_racine.exists() {
                return depuis_racine;
            }
        }
    }
    cible.to_path_buf()
}

fn charger_config_monde(chemin: &Path) -> Result<ConfigMonde, String> {
    let contenu = fs::read_to_string(chemin)
        .map_err(|e| format!("impossible de lire '{}' : {e}", chemin.display()))?;
    let cfg: ConfigMonde = toml::from_str(&contenu)
        .map_err(|e| format!("TOML invalide dans '{}' : {e}", chemin.display()))?;
    cfg.valider()
        .map_err(|e| format!("configuration invalide dans '{}' : {e}", chemin.display()))?;
    Ok(cfg)
}

fn charger_config_archipel(chemin: &Path) -> Result<ConfigArchipel, String> {
    let contenu = fs::read_to_string(chemin)
        .map_err(|e| format!("impossible de lire '{}' : {e}", chemin.display()))?;
    let brut: ConfigArchipelToml = toml::from_str(&contenu)
        .map_err(|e| format!("TOML d'archipel invalide dans '{}' : {e}", chemin.display()))?;
    let base = match &brut.config_base {
        Some(p) => charger_config_monde(&resoudre_chemin(chemin, p))?,
        None => ConfigMonde::default(),
    };
    let mut ilots = Vec::with_capacity(brut.ilots.len());
    for item in brut.ilots {
        let mut cfg = match &item.config {
            Some(p) => charger_config_monde(&resoudre_chemin(chemin, p))?,
            None => base.clone(),
        };
        if let Some(v) = item.graine {
            cfg.graine = v;
        }
        if let Some(v) = item.largeur {
            cfg.largeur = v;
        }
        if let Some(v) = item.hauteur {
            cfg.hauteur = v;
        }
        if let Some(v) = item.taille_cellule_grille {
            cfg.taille_cellule_grille = v;
        }
        if let Some(v) = item.energie_totale_max {
            cfg.energie_totale_max = v;
        }
        if let Some(v) = item.debit_nourriture {
            cfg.debit_nourriture = v;
        }
        if let Some(v) = item.granules_initiales {
            cfg.granules_initiales = v;
        }
        if let Some(v) = item.gradient_nord_sud {
            cfg.gradient_nord_sud = v;
        }
        if let Some(v) = item.periode_saison_nourriture {
            cfg.periode_saison_nourriture = v;
        }
        if let Some(v) = item.cout_froid_nord {
            cfg.cout_froid_nord = v;
        }
        if let Some(v) = item.population_initiale {
            cfg.evolution.population_initiale = v;
        }
        if let Some(v) = item.population_min {
            cfg.evolution.population_min = v;
        }
        if let Some(v) = item.population_max {
            cfg.evolution.population_max = v;
        }
        if let Some(v) = item.carnivores_min {
            cfg.evolution.carnivores_min = v;
        }
        if let Some(v) = item.omnivores_min {
            cfg.evolution.omnivores_min = v;
        }
        if let Some(f) = item.fourres {
            cfg.fourres = f;
        }
        if let Some(t) = item.terrain {
            cfg.terrain = t;
        }
        if let Some(ref vi) = brut.vie_interieure {
            cfg.vie_interieure = vi.clone();
        }
        if let Some(ref cl) = brut.climat {
            cfg.climat = cl.clone();
        }
        if let Some(ref fl) = brut.flore {
            cfg.flore = fl.clone();
        }
        if let Some(fl) = item.flore {
            cfg.flore = fl;
        }
        if let Some(ref sc) = brut.social {
            cfg.social = sc.clone();
        }
        if let Some(sc) = item.social {
            cfg.social = sc;
        }
        if let Some(ref vl) = brut.vol {
            cfg.vol = vl.clone();
        }
        if let Some(vl) = item.vol {
            cfg.vol = vl;
        }
        if let Some(ref rp) = brut.reproduction {
            cfg.reproduction = rp.clone();
        }
        if let Some(rp) = item.reproduction {
            cfg.reproduction = rp;
        }
        if let Some(ref cg) = brut.cognition {
            cfg.cognition = cg.clone();
        }
        if let Some(cg) = item.cognition {
            cfg.cognition = cg;
        }
        if let Some(ref ec) = brut.ecologie {
            cfg.ecologie = ec.clone();
        }
        if let Some(ec) = item.ecologie {
            cfg.ecologie = ec;
        }
        if let Some(ref ni) = brut.niche {
            cfg.niche = ni.clone();
        }
        if let Some(ni) = item.niche {
            cfg.niche = ni;
        }
        if let Some(ref cu) = brut.culture {
            cfg.culture = cu.clone();
        }
        if let Some(cu) = item.culture {
            cfg.culture = cu;
        }
        if let Some(ref ms) = brut.memoire_sociale {
            cfg.memoire_sociale = ms.clone();
        }
        if let Some(ms) = item.memoire_sociale {
            cfg.memoire_sociale = ms;
        }
        if let Some(ref mr) = brut.memoire_rapide {
            cfg.memoire_rapide = mr.clone();
        }
        if let Some(mr) = item.memoire_rapide {
            cfg.memoire_rapide = mr;
        }
        if let Some(ref ou) = brut.outils {
            cfg.outils = ou.clone();
        }
        if let Some(ou) = item.outils {
            cfg.outils = ou;
        }
        if let Some(ref op) = brut.objets_physiques {
            cfg.objets_physiques = op.clone();
        }
        if let Some(op) = item.objets_physiques {
            cfg.objets_physiques = op;
        }
        if let Some(v) = brut.energie_max_creature {
            cfg.creatures.energie_max = v;
        }
        if let Some(v) = brut.duree_carcasse {
            cfg.predation.duree_carcasse = v;
        }
        if let Some(v) = brut.proba_symetriser_circuit {
            cfg.evolution.proba_symetriser_circuit = v;
        }
        if let Some(v) = brut.proba_dupliquer_module {
            cfg.evolution.proba_dupliquer_module = v;
        }
        cfg.valider()
            .map_err(|e| format!("îlot '{}' invalide : {e}", item.nom))?;
        ilots.push(ConfigIlot {
            nom: item.nom,
            config: cfg,
            liens: item.liens,
        });
    }
    Ok(ConfigArchipel {
        pas_synchronisation: brut.pas_synchronisation,
        cooldown_migration: brut.cooldown_migration,
        taux_reequilibrage_reservoir: brut.taux_reequilibrage_reservoir,
        ilots,
    })
}

fn lire_genomes_depart(chemin: &Path) -> Result<Vec<Genome>, String> {
    let contenu = fs::read_to_string(chemin)
        .map_err(|e| format!("impossible de lire '{}' : {e}", chemin.display()))?;
    if let Ok(entrees) = serde_json::from_str::<Vec<EntreePopulationJson>>(&contenu) {
        if entrees.is_empty() {
            return Err(format!(
                "'{}' ne contient aucune créature",
                chemin.display()
            ));
        }
        return Ok(entrees.into_iter().map(|e| e.genome).collect());
    }
    if let Ok(g) = serde_json::from_str::<Genome>(&contenu) {
        return Ok(vec![g]);
    }
    Err(format!(
        "'{}' n'est ni un génome ni une population JSON valide",
        chemin.display()
    ))
}

fn charger_populations_par_spec(
    chemin_config: &Path,
    spec: &str,
    nb_ilots: usize,
) -> Result<Vec<Vec<(Genome, u32)>>, String> {
    let mut groupe: Vec<(Genome, u32)> = Vec::new();
    for item in spec.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let Some((chemin_str, nb_str)) = item.rsplit_once(':') else {
            return Err(format!(
                "format population_depart invalide '{item}' (attendu : fichier.json:N)"
            ));
        };
        let nb: u32 = nb_str
            .trim()
            .parse()
            .map_err(|_| format!("nombre invalide dans '{item}'"))?;
        if nb == 0 {
            continue;
        }
        let chemin = resoudre_chemin(chemin_config, Path::new(chemin_str.trim()));
        let genomes = lire_genomes_depart(&chemin)?;
        if genomes.len() == 1 {
            groupe.push((genomes.into_iter().next().unwrap(), nb));
        } else {
            // Répartit nb individus sur la liste chargée.
            let len = genomes.len();
            for i in 0..(nb as usize) {
                groupe.push((genomes[i % len].clone(), 1));
            }
        }
    }
    if groupe.is_empty() {
        return Err("aucune créature définie dans population_depart".to_string());
    }
    Ok(vec![groupe; nb_ilots])
}

fn charger_populations_depuis_dossier(
    dossier: &Path,
    ilots: &[ConfigIlot],
) -> Result<Vec<Vec<(Genome, u32)>>, String> {
    let mut resultat = Vec::with_capacity(ilots.len());
    for ilot in ilots {
        let fichier = dossier.join(&ilot.nom).join("population-final.json");
        let genomes = lire_genomes_depart(&fichier)?;
        let cap = ilot.config.evolution.population_max as usize;
        let pop: Vec<(Genome, u32)> = genomes.into_iter().take(cap).map(|g| (g, 1)).collect();
        resultat.push(pop);
    }
    Ok(resultat)
}

// ---------------------------------------------------------------------------
// Détail JSON d'une créature sélectionnée (organes, vie intérieure, CTRNN)
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct DetailOrgane {
    /// `"oeil"`, `"deplaceur"`, `"bouche"`.
    kind: &'static str,
    x: f32,
    y: f32,
    orientation: f32,
    portee: f32,
    demi_angle: f32,
}

#[derive(Serialize)]
struct DetailNeuroneCache {
    id: u32,
    biais: f32,
    tau: f32,
    etat: f32,
}

#[derive(Serialize)]
struct DetailCable {
    /// Numéro de neurone dans l'espace du `Cerveau` (0..entrees, entrees..entrees+sorties, puis cachés).
    source: usize,
    cible: usize,
    poids: f32,
    actif: bool,
    recurrent: bool,
}

#[derive(Serialize)]
struct DetailCreatureJson {
    id: u64,
    ilot: String,
    ilot_origine: u16,
    classe: u8,
    generation: u32,
    descendants: u32,
    fondateur: u64,
    age_s: f32,
    rayon: f32,
    rayon_adulte: f32,
    energie: f32,
    energie_max: f32,
    regime: f32,
    machoire: f32,
    faim: f32,
    peur: f32,
    fatigue: f32,
    effort: f32,
    altitude: f32,
    vision_nocturne: f32,
    plasticite_delta: f32,
    memoire_delta: [f32; 4],
    flore_actif: bool,
    flore_fruit: u8,
    flore_toxique: u8,
    social_actif: bool,
    carapace: f32,
    cri: f32,
    biais_cri: f32,
    vie_aquatique: bool,
    aquatique: f32,
    vol_actif: bool,
    vol: f32,
    hauteur_vol: f32,
    reproduction_sexuee: bool,
    espece_id: u32,
    cognition_actif: bool,
    camouflage: f32,
    ecologie_actif: bool,
    venin: f32,
    empoisonnement: f32,
    niche_actif: bool,
    energie_transportee: f32,
    espece_transportee: u8,
    abri_nid: f32,
    action_niche: f32,
    culture_actif: bool,
    audition_stereo: bool,
    signal_a: f32,
    signal_b: f32,
    ecoute_a: f32,
    ecoute_b: f32,
    hebb_actif: bool,
    plasticite_hebb: f32,
    neuromodulateur: f32,
    derive_hebb_moy: f32,
    morphologie_resume: String,
    est_recurrent: bool,
    nb_yeux: usize,
    nb_canaux: usize,
    nb_internes: usize,
    nb_entrees: usize,
    nb_sorties: usize,
    biais_sorties: [f32; 2],
    entrees: Vec<f32>,
    commandes: Vec<f32>,
    noms_entrees_internes: Vec<&'static str>,
    noms_sorties: Vec<&'static str>,
    organes: Vec<DetailOrgane>,
    neurones_caches: Vec<DetailNeuroneCache>,
    cables: Vec<DetailCable>,
}

/// Construit les libellés courts exacts des entrées internes actives dans
/// l'ordre canonique de `Genome::index_neurone` (Étapes 7a à 18d).
fn noms_entrees_internes_detail(cfg: &ConfigMonde) -> Vec<&'static str> {
    let mut noms = Vec::with_capacity(48);
    if cfg.vie_interieure.actif {
        noms.extend_from_slice(&["Faim", "Peur", "Fatig."]);
    }
    if cfg.niche.actif {
        noms.extend_from_slice(&["Transp.", "Abri", "CapNid"]);
    }
    if cfg.culture.actif {
        noms.extend_from_slice(&["EcA", "EcB", "CapS"]);
        if cfg.culture.audition_stereo {
            noms.extend_from_slice(&["EcAG", "EcAD", "EcBG", "EcBD"]);
        }
        if cfg.culture.spectre_vocal_actif {
            noms.extend_from_slice(&["Voc0G", "Voc0D", "Voc1G", "Voc1D", "Voc2G", "Voc2D"]);
        }
        if cfg.culture.observation_comportementale {
            noms.extend_from_slice(&["ObsPort", "ObsImp", "ObsVoc", "ObsVal"]);
        }
    }
    if cfg.memoire_sociale.actif {
        noms.extend_from_slice(&["Rep", "Fam"]);
        if cfg.memoire_sociale.perception_stereo {
            noms.extend_from_slice(&["RepG", "RepD"]);
        }
    }
    if cfg.outils.actif {
        noms.extend_from_slice(&["PortOut", "CapOut", "CapCoq"]);
        if cfg.outils.perception_stereo {
            noms.extend_from_slice(&["OutG", "OutD", "CoqG", "CoqD"]);
        }
    }
    if cfg.memoire_rapide.actif {
        noms.extend_from_slice(&[
            "Sig0", "Sig1", "Sig2", "MemV0", "MemV1", "MemCf", "MemG", "MemD", "Val",
        ]);
    }
    if cfg.objets_physiques.actif {
        noms.extend_from_slice(&[
            "ObjG", "ObjD", "ObjLG", "ObjLD", "PortObj", "Masse", "Durete", "ObjE",
        ]);
    }
    noms
}

/// Construit les libellés courts exacts des sorties neuronales actives dans
/// l'ordre canonique de `Genome::index_neurone` (Étapes 3 à 18d).
fn noms_sorties_detail(cfg: &ConfigMonde) -> Vec<&'static str> {
    let mut noms = vec!["Mot G", "Mot D"];
    if cfg.social.actif {
        noms.push("Cri");
    }
    if cfg.niche.actif {
        noms.push("Niche");
    }
    if cfg.culture.actif {
        noms.extend_from_slice(&["SigA", "SigB"]);
        if cfg.culture.spectre_vocal_actif {
            noms.extend_from_slice(&["Voc0", "Voc1", "Voc2"]);
        }
    }
    if cfg.outils.actif {
        noms.push("Outil");
    }
    if cfg.memoire_rapide.actif {
        noms.extend_from_slice(&["MemP", "MemW0", "MemW1"]);
    }
    if cfg.objets_physiques.actif {
        noms.extend_from_slice(&["Preh", "Imp", "Liais"]);
    }
    noms
}

fn construire_detail_creature(
    archipel: &Archipel,
    rang_ilot: usize,
    id: u64,
) -> Option<DetailCreatureJson> {
    let ilot = archipel.ilots.get(rang_ilot)?;
    let creature = ilot
        .monde
        .creatures()
        .iter()
        .find(|c| c.id == id && !c.morte)?;
    let cfg = ilot.monde.config();
    let nb_canaux = cfg.nombre_canaux();
    let nb_internes = cfg.vie_interieure.nombre_entrees()
        + cfg.niche.entrees_supplementaires()
        + cfg.culture.entrees_supplementaires()
        + cfg.memoire_sociale.entrees_supplementaires()
        + cfg.outils.entrees_supplementaires()
        + cfg.memoire_rapide.entrees_supplementaires()
        + cfg.objets_physiques.entrees_supplementaires();
    let nb_yeux = creature.plan.nombre(TypeOrgane::Oeil);
    let nb_entrees_yeux = nb_yeux * nb_canaux;
    let nb_entrees = nb_entrees_yeux + nb_internes;
    let nb_sorties = creature.commandes.len();
    let premier_cache = nb_entrees + nb_sorties;

    let nb_moteurs = creature.commandes.len().min(2);
    let effort = if nb_moteurs == 0 {
        0.0
    } else {
        creature.commandes[..nb_moteurs].iter().sum::<f32>() / nb_moteurs as f32
    };

    let organes = creature
        .plan
        .organes
        .iter()
        .map(|o| DetailOrgane {
            kind: match o.type_organe {
                TypeOrgane::Oeil => "oeil",
                TypeOrgane::Deplaceur => "deplaceur",
                TypeOrgane::Bouche => "bouche",
            },
            x: o.position.x,
            y: o.position.y,
            orientation: o.orientation,
            portee: o.portee,
            demi_angle: o.demi_angle,
        })
        .collect();

    let neurones_caches = creature
        .genome
        .neurones_caches
        .iter()
        .enumerate()
        .map(|(k, nc)| DetailNeuroneCache {
            id: nc.id,
            biais: nc.biais,
            tau: nc.tau,
            etat: creature.etats_caches.get(k).copied().unwrap_or(0.0),
        })
        .collect();

    let cables = match &creature.pilote {
        Pilote::Cerveau(cerveau) => cerveau
            .cables
            .iter()
            .map(|cb| DetailCable {
                source: cb.source,
                cible: cb.cible,
                poids: cb.poids,
                actif: cb.actif,
                recurrent: cb.source >= premier_cache && cb.cible >= premier_cache,
            })
            .collect(),
        Pilote::Hasard => Vec::new(),
    };

    let mut entrees = creature.entrees.clone();
    if entrees.len() < nb_entrees && cfg.vie_interieure.actif {
        entrees.resize(nb_entrees_yeux, 0.0);
        entrees.push(creature.faim);
        entrees.push(creature.peur);
        entrees.push(creature.fatigue);
    }

    let est_recurrent = creature.genome.cables.iter().any(|cb| {
        cb.actif
            && matches!(cb.source, RefNeurone::Cache { .. })
            && matches!(cb.cible, RefNeurone::Cache { .. })
    });
    let derive_hebb_moy = match &creature.pilote {
        Pilote::Cerveau(cerveau) => cerveau.derive_synaptique_moyenne(),
        Pilote::Hasard => 0.0,
    };

    Some(DetailCreatureJson {
        id: creature.id,
        ilot: ilot.nom.clone(),
        ilot_origine: creature.ilot_origine,
        classe: classe_code(creature.genome.classe()),
        generation: creature.generation,
        descendants: creature.descendants,
        fondateur: creature.fondateur,
        age_s: creature.age as f32 * cfg.pas_de_temps,
        rayon: creature.corps.rayon,
        rayon_adulte: creature.genome.rayon,
        energie: creature.energie.en_unites() as f32,
        energie_max: cfg.creatures.energie_max,
        regime: creature.genome.regime,
        machoire: creature.genome.machoire.map_or(0.0, |m| m.taille),
        faim: creature.faim,
        peur: creature.peur,
        fatigue: creature.fatigue,
        effort,
        altitude: ilot.monde.altitude(creature.corps.position),
        vision_nocturne: creature.genome.vision_nocturne,
        plasticite_delta: creature.genome.plasticite_delta,
        memoire_delta: creature.memoire_delta.valences(),
        flore_actif: cfg.flore.actif,
        flore_fruit: cfg.flore.espece_fruit,
        flore_toxique: cfg.flore.espece_toxique,
        social_actif: cfg.social.actif,
        carapace: creature.genome.carapace,
        cri: creature.cri,
        biais_cri: creature.genome.biais_cri,
        vie_aquatique: cfg.terrain.actif && cfg.terrain.vie_aquatique,
        aquatique: creature.genome.aquatique,
        vol_actif: cfg.vol.actif,
        vol: creature.genome.vol,
        hauteur_vol: creature.hauteur_vol,
        reproduction_sexuee: cfg.reproduction.actif,
        espece_id: creature.espece_id,
        cognition_actif: cfg.cognition.actif,
        camouflage: creature.genome.camouflage,
        ecologie_actif: cfg.ecologie.actif,
        venin: creature.genome.venin,
        empoisonnement: creature.empoisonnement,
        niche_actif: cfg.niche.actif,
        energie_transportee: creature.energie_transportee.en_unites() as f32,
        espece_transportee: creature.espece_transportee,
        abri_nid: creature.abri_nid,
        action_niche: creature.action_niche,
        culture_actif: cfg.culture.actif,
        audition_stereo: cfg.culture.actif && cfg.culture.audition_stereo,
        signal_a: creature.signal_a,
        signal_b: creature.signal_b,
        ecoute_a: creature.ecoute_a,
        ecoute_b: creature.ecoute_b,
        hebb_actif: cfg.cognition.plasticite_hebb_active,
        plasticite_hebb: creature.genome.plasticite_hebb,
        neuromodulateur: creature.neuromodulateur,
        derive_hebb_moy,
        morphologie_resume: creature
            .genome
            .morphologie
            .resolue(creature.fondateur, creature.ilot_origine, &creature.genome)
            .resume_fr(creature.genome.aquatique),
        est_recurrent,
        nb_yeux,
        nb_canaux,
        nb_internes,
        nb_entrees,
        nb_sorties,
        biais_sorties: creature.genome.biais_sorties,
        entrees,
        commandes: creature.commandes.clone(),
        noms_entrees_internes: noms_entrees_internes_detail(cfg),
        noms_sorties: noms_sorties_detail(cfg),
        organes,
        neurones_caches,
        cables,
    })
}

fn classe_code(c: Classe) -> u8 {
    match c {
        Classe::Herbivore => 0,
        Classe::Omnivore => 1,
        Classe::Carnivore => 2,
    }
}

fn bord_code(b: Bord) -> u8 {
    match b {
        Bord::Nord => 0,
        Bord::Sud => 1,
        Bord::Est => 2,
        Bord::Ouest => 3,
    }
}

fn copier_octets(donnees: &[u8], sortie: *mut u8, capacite: u32) -> i32 {
    let Ok(n) = i32::try_from(donnees.len()) else {
        return -1;
    };
    if sortie.is_null() || (capacite as usize) < donnees.len() {
        return n;
    }
    // SAFETY : sortie pointe vers au moins `capacite >= donnees.len()` octets valides.
    unsafe {
        std::ptr::copy_nonoverlapping(donnees.as_ptr(), sortie, donnees.len());
    }
    n
}

// ---------------------------------------------------------------------------
// Fonctions C exportées
// ---------------------------------------------------------------------------

/// Renvoie le dernier message d'erreur (chaîne C UTF-8 statique par thread ;
/// ne pas libérer). Chaîne vide si tout va bien.
#[unsafe(no_mangle)]
pub extern "C" fn gf_archipel_derniere_erreur() -> *const c_char {
    // Protège la frontière C contre toute panique (ex. emprunt réentrant ou
    // destruction de thread) en renvoyant une chaîne C vide statique valide.
    catch_unwind(|| DERNIERE_ERREUR.with(|cell| cell.borrow().as_ptr())).unwrap_or(c"".as_ptr())
}

/// Crée un continent temps réel depuis `chemin_config` (TOML d'archipel).
///
/// - Si `dossier_populations` est non nul et non vide, charge les fichiers
///   `<dossier>/<nom_ilot>/population-final.json` (ex. champions 40 h).
/// - Sinon, si `population_depart_spec` est non nul et non vide (format
///   `"genomes/proies-5a.json:210;genomes/predateur-amorce.json:15"`), applique
///   cette population de départ à chaque îlot.
/// - Sinon, démarre selon les réglages du TOML seul.
///
/// Renvoie nul en cas d'erreur (détail dans `gf_archipel_derniere_erreur`).
/// L'appelant doit libérer la poignée avec `gf_archipel_detruire`.
///
/// # Safety
///
/// Les pointeurs non nuls doivent être des chaînes C UTF-8 valides.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_archipel_creer(
    chemin_config: *const c_char,
    dossier_populations: *const c_char,
    population_depart_spec: *const c_char,
) -> *mut ArchipelFfi {
    effacer_erreur();
    if chemin_config.is_null() {
        enregistrer_erreur("chemin_config est nul");
        return std::ptr::null_mut();
    }
    let res = catch_unwind(|| -> Result<ArchipelFfi, String> {
        // SAFETY : chaînes C valides (contrat).
        let cfg_str = unsafe { CStr::from_ptr(chemin_config) }
            .to_str()
            .map_err(|e| format!("chemin_config UTF-8 invalide : {e}"))?;
        let chemin_cfg = PathBuf::from(cfg_str);
        let mut config = charger_config_archipel(&chemin_cfg)?;

        let dossier_opt = if dossier_populations.is_null() {
            None
        } else {
            let s = unsafe { CStr::from_ptr(dossier_populations) }
                .to_str()
                .map_err(|e| format!("dossier_populations UTF-8 invalide : {e}"))?
                .trim();
            if s.is_empty() {
                None
            } else {
                Some(PathBuf::from(s))
            }
        };

        let spec_opt = if population_depart_spec.is_null() {
            None
        } else {
            let s = unsafe { CStr::from_ptr(population_depart_spec) }
                .to_str()
                .map_err(|e| format!("population_depart_spec UTF-8 invalide : {e}"))?
                .trim();
            if s.is_empty() {
                None
            } else {
                Some(s.to_string())
            }
        };

        let populations = if let Some(dossier) = dossier_opt {
            Some(charger_populations_depuis_dossier(&dossier, &config.ilots)?)
        } else if let Some(spec) = spec_opt {
            for ilot in &mut config.ilots {
                if ilot.config.evolution.plancher_predateurs_jusqu_a == 0.0 {
                    ilot.config.evolution.plancher_predateurs_jusqu_a = 28_800.0;
                }
            }
            Some(charger_populations_par_spec(
                &chemin_cfg,
                &spec,
                config.ilots.len(),
            )?)
        } else {
            None
        };

        let obstacles_par_ilot = config
            .ilots
            .iter()
            .map(|i| {
                obstacles_des_fourres(&i.config.fourres)
                    .into_iter()
                    .map(|o| [o.min.x, o.min.y, o.max.x, o.max.y])
                    .collect()
            })
            .collect();

        let archipel = Archipel::nouveau(config, populations)?;
        let nb_ilots = archipel.ilots.len();
        Ok(ArchipelFfi {
            archipel,
            obstacles_par_ilot,
            cache_modes: RefCell::new(vec![None; nb_ilots]),
        })
    });
    match res {
        Ok(Ok(etat)) => Box::into_raw(Box::new(etat)),
        Ok(Err(msg)) => {
            enregistrer_erreur(msg);
            std::ptr::null_mut()
        }
        Err(_) => {
            enregistrer_erreur("panique interne lors de la création de l'archipel");
            std::ptr::null_mut()
        }
    }
}

/// Libère un continent créé par `gf_archipel_creer`.
///
/// # Safety
///
/// `archipel` doit être nul ou issu de `gf_archipel_creer`, libéré une seule fois.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_archipel_detruire(archipel: *mut ArchipelFfi) {
    if archipel.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY : propriété transférée depuis Box::into_raw.
        drop(unsafe { Box::from_raw(archipel) });
    }));
}

/// Fait avancer le continent de `nb_pas` pas (en parallèle `rayon` sur les
/// îlots, avec synchronisation exacte des migrations tous les
/// `pas_synchronisation` pas). Renvoie le nombre de migrations survenues.
///
/// # Safety
///
/// `archipel` doit être nul ou un pointeur valide non partagé.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_archipel_avancer(archipel: *mut ArchipelFfi, nb_pas: u32) -> u32 {
    if archipel.is_null() || nb_pas == 0 {
        return 0;
    }
    // SAFETY : contrat d'accès exclusif.
    let etat = unsafe { &mut *archipel };
    catch_unwind(AssertUnwindSafe(|| {
        let evs = etat.archipel.avancer_pas_avec(nb_pas, |ilots, bloc| {
            ilots.par_iter_mut().for_each(|ilot| {
                for _ in 0..bloc {
                    ilot.monde.pas();
                }
            });
        });
        evs.len() as u32
    }))
    .unwrap_or(0)
}

/// Nombre d'îlots dans le continent (0 si nul).
///
/// # Safety
///
/// `archipel` doit être nul ou valide.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_archipel_nombre_ilots(archipel: *const ArchipelFfi) -> u32 {
    if archipel.is_null() {
        return 0;
    }
    let etat = unsafe { &*archipel };
    catch_unwind(AssertUnwindSafe(|| etat.archipel.ilots.len() as u32)).unwrap_or(0)
}

/// Énergie totale exacte du continent (somme des îlots + files de transit).
///
/// # Safety
///
/// `archipel` doit être nul ou valide.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_archipel_energie_globale(archipel: *const ArchipelFfi) -> f64 {
    if archipel.is_null() {
        return 0.0;
    }
    let etat = unsafe { &*archipel };
    catch_unwind(AssertUnwindSafe(|| {
        etat.archipel.energie_totale_exacte().en_unites()
    }))
    .unwrap_or(0.0)
}

/// Budget énergétique nominal total du continent.
///
/// # Safety
///
/// `archipel` doit être nul ou valide.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_archipel_budget_global(archipel: *const ArchipelFfi) -> f64 {
    if archipel.is_null() {
        return 0.0;
    }
    let etat = unsafe { &*archipel };
    catch_unwind(AssertUnwindSafe(|| {
        etat.archipel.budget_energie_exact().en_unites()
    }))
    .unwrap_or(0.0)
}

/// Copie le nom UTF-8 (sans zéro terminal) de l'îlot `rang_ilot` dans `sortie`.
/// Renvoie le nombre d'octets requis, ou `-1` si hors bornes.
///
/// # Safety
///
/// `sortie` doit être nul ou contenir au moins `capacite` octets modifiables.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_archipel_nom_ilot(
    archipel: *const ArchipelFfi,
    rang_ilot: u32,
    sortie: *mut u8,
    capacite: u32,
) -> i32 {
    if archipel.is_null() {
        return -1;
    }
    let etat = unsafe { &*archipel };
    catch_unwind(AssertUnwindSafe(|| {
        let Some(ilot) = etat.archipel.ilots.get(rang_ilot as usize) else {
            return -1;
        };
        copier_octets(ilot.nom.as_bytes(), sortie, capacite)
    }))
    .unwrap_or(-1)
}

/// Remplit `*sortie` avec les statistiques temps réel de l'îlot `rang_ilot`.
/// Renvoie `0` si OK, `-1` si erreur.
///
/// # Safety
///
/// `sortie` doit pointer vers une structure `GfStatIlot` modifiable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_archipel_stats_ilot(
    archipel: *const ArchipelFfi,
    rang_ilot: u32,
    sortie: *mut GfStatIlot,
) -> i32 {
    if archipel.is_null() || sortie.is_null() {
        return -1;
    }
    let etat = unsafe { &*archipel };
    catch_unwind(AssertUnwindSafe(|| {
        let Some(ilot) = etat.archipel.ilots.get(rang_ilot as usize) else {
            return -1;
        };
        let cfg = ilot.monde.config();
        let creatures = ilot.monde.creatures();
        let mut h = 0u32;
        let mut o = 0u32;
        let mut c = 0u32;
        let mut migrants = 0u32;
        let mut nb_rec = 0u32;
        let mut sum_faim = 0.0f32;
        let mut sum_peur = 0.0f32;
        let mut sum_fat = 0.0f32;
        let mut sum_noct = 0.0f32;
        let mut sum_delta = 0.0f32;
        let mut sum_carapace = 0.0f32;
        let mut sum_cri = 0.0f32;
        let mut sum_aquatique = 0.0f32;
        let mut sum_vol = 0.0f32;
        let mut sum_camouflage = 0.0f32;
        let mut sum_venin = 0.0f32;
        let mut sum_sig_a = 0.0f32;
        let mut sum_sig_b = 0.0f32;
        let mut sum_hebb = 0.0f32;
        let mut nb_porteurs = 0u32;
        for cr in creatures {
            match cr.genome.classe() {
                Classe::Herbivore => h += 1,
                Classe::Omnivore => o += 1,
                Classe::Carnivore => c += 1,
            }
            if cr.ilot_origine != ilot.code {
                migrants += 1;
            }
            if cr.genome.cables.iter().any(|cb| {
                cb.actif
                    && matches!(cb.source, RefNeurone::Cache { .. })
                    && matches!(cb.cible, RefNeurone::Cache { .. })
            }) {
                nb_rec += 1;
            }
            sum_faim += cr.faim;
            sum_peur += cr.peur;
            sum_fat += cr.fatigue;
            sum_noct += cr.genome.vision_nocturne;
            sum_delta += cr.genome.plasticite_delta;
            sum_carapace += cr.genome.carapace;
            sum_cri += cr.cri;
            sum_aquatique += cr.genome.aquatique;
            sum_vol += cr.genome.vol;
            sum_camouflage += cr.genome.camouflage;
            sum_venin += cr.genome.venin;
            sum_sig_a += cr.signal_a;
            sum_sig_b += cr.signal_b;
            sum_hebb += cr.genome.plasticite_hebb;
            if cr.energie_transportee.milliemes() > 0 {
                nb_porteurs += 1;
            }
        }
        let n = creatures.len() as f32;
        let pas_actuel = ilot.monde.nombre_de_pas();
        let modes = {
            let mut cache = etat.cache_modes.borrow_mut();
            let idx = rang_ilot as usize;
            let valide = cache.get(idx).and_then(|c| *c).filter(|&(pas_c, _)| {
                pas_actuel >= pas_c && pas_actuel - pas_c < INTERVALLE_CACHE_MODES_PAS
            });
            if let Some((_, m)) = valide {
                m
            } else {
                let m = ilot.monde.metriques_modes();
                if let Some(slot) = cache.get_mut(idx) {
                    *slot = Some((pas_actuel, m));
                }
                m
            }
        };
        let stats = GfStatIlot {
            largeur: cfg.largeur,
            hauteur: cfg.hauteur,
            rayon_granule: cfg.rayon_granule,
            cout_froid_nord: cfg.cout_froid_nord,
            periode_saison_nourriture: cfg.periode_saison_nourriture,
            gradient_nord_sud: cfg.gradient_nord_sud,
            temps_s: ilot.monde.temps_simule(),
            pas: ilot.monde.nombre_de_pas(),
            population: creatures.len() as u32,
            herbivores: h,
            omnivores: o,
            carnivores: c,
            migrants_presents: migrants,
            en_attente_file: etat
                .archipel
                .files
                .get(rang_ilot as usize)
                .map_or(0, |f| f.len() as u32),
            nb_granules: ilot.monde.granules().len() as u32,
            code_ilot: ilot.code,
            _pad: 0,
            migrations_sortantes: ilot.migrations_sortantes,
            migrations_entrantes: ilot.migrations_entrantes,
            energie_ilot: ilot.monde.energie_totale_exacte().en_unites() as f32,
            reservoir: ilot.monde.reservoir().en_unites() as f32,
            budget_nominal: ilot.budget_nominal.en_unites() as f32,
            faim_moy: if n > 0.0 { sum_faim / n } else { 0.0 },
            peur_moy: if n > 0.0 { sum_peur / n } else { 0.0 },
            fatigue_moy: if n > 0.0 { sum_fat / n } else { 0.0 },
            pct_recurrent: if n > 0.0 {
                100.0 * nb_rec as f32 / n
            } else {
                0.0
            },
            lumiere: ilot.monde.lumiere_ambiante(),
            phase_jour: ilot.monde.phase_jour(),
            saison_facteur: ilot.monde.facteur_saison_debit(),
            vision_nocturne_moy: if n > 0.0 { sum_noct / n } else { 0.0 },
            plasticite_delta_moy: if n > 0.0 { sum_delta / n } else { 0.0 },
            carapace_moy: if n > 0.0 { sum_carapace / n } else { 0.0 },
            cri_moy: if n > 0.0 { sum_cri / n } else { 0.0 },
            aquatique_moy: if n > 0.0 { sum_aquatique / n } else { 0.0 },
            vol_moy: if n > 0.0 { sum_vol / n } else { 0.0 },
            nb_especes: ilot.monde.nombre_especes() as u32,
            reproduction_sexuee: u8::from(ilot.monde.reproduction_sexuee_active()),
            _pad_repro: [0; 3],
            camouflage_moy: if n > 0.0 { sum_camouflage / n } else { 0.0 },
            venin_moy: if n > 0.0 { sum_venin / n } else { 0.0 },
            entropie_especes: modes.entropie_especes,
            nb_niches: modes.nb_niches,
            entropie_niches: modes.entropie_niches,
            lignees_persistantes: modes.lignees_persistantes,
            complexite_effective: modes.complexite_effective,
            diversite_morphologique: modes.diversite_morphologique,
            nb_nids: ilot.monde.nids().len() as u32,
            signal_a_moy: if n > 0.0 { sum_sig_a / n } else { 0.0 },
            signal_b_moy: if n > 0.0 { sum_sig_b / n } else { 0.0 },
            hebb_moy: if n > 0.0 { sum_hebb / n } else { 0.0 },
            nb_porteurs_niche: nb_porteurs,
            sol_fertilite_moy: ilot.monde.sol_vivant().map_or(1.0, |s| s.moyenne()),
        };
        // SAFETY : sortie est non nul et valide (contrat).
        unsafe { *sortie = stats };
        0
    }))
    .unwrap_or(-1)
}

/// Obstacles (fourrés) de l'îlot `rang_ilot` : 4 `f32` par obstacle
/// (`min_x, min_y, max_x, max_y`). Renvoie le nombre d'obstacles (ou `-1`).
///
/// # Safety
///
/// `sortie` doit être nul ou contenir au moins `4 × capacite` `f32`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_archipel_obstacles_ilot(
    archipel: *const ArchipelFfi,
    rang_ilot: u32,
    sortie: *mut f32,
    capacite: u32,
) -> i32 {
    if archipel.is_null() {
        return -1;
    }
    let etat = unsafe { &*archipel };
    catch_unwind(AssertUnwindSafe(|| {
        let Some(obs) = etat.obstacles_par_ilot.get(rang_ilot as usize) else {
            return -1;
        };
        let Ok(n) = i32::try_from(obs.len()) else {
            return -1;
        };
        if sortie.is_null() || (capacite as usize) < obs.len() {
            return n;
        }
        for (i, rect) in obs.iter().enumerate() {
            for (j, &v) in rect.iter().enumerate() {
                unsafe { *sortie.add(4 * i + j) = v };
            }
        }
        n
    }))
    .unwrap_or(-1)
}

/// Carte d'altitude 3D de l'îlot `rang_ilot` (étape 8b.1).
///
/// Renvoie le nombre de sommets `(resolution + 1)²` si le terrain 3D est actif,
/// `0` si l'îlot est plat (terrain inactif), ou `-1` si hors bornes.
/// Les pointeurs `out_resolution`, `out_niveau_eau` et `out_hauteur_max` sont
/// optionnels (peuvent être nuls). Si `out_hauteurs` est non nul et
/// `capacite >= (resolution + 1)²`, les altitudes y sont copiées en ligne par
/// ligne `iy * (resolution + 1) + ix` (`x` ouest→est, `y` sud→nord).
///
/// # Safety
///
/// Les pointeurs non nuls doivent pointer vers de la mémoire modifiable valide.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_archipel_terrain_ilot(
    archipel: *const ArchipelFfi,
    rang_ilot: u32,
    out_hauteurs: *mut f32,
    capacite: u32,
    out_resolution: *mut u32,
    out_niveau_eau: *mut f32,
    out_hauteur_max: *mut f32,
) -> i32 {
    if archipel.is_null() {
        return -1;
    }
    let etat = unsafe { &*archipel };
    catch_unwind(AssertUnwindSafe(|| {
        let Some(ilot) = etat.archipel.ilots.get(rang_ilot as usize) else {
            return -1;
        };
        let Some(terrain) = ilot.monde.terrain() else {
            if !out_resolution.is_null() {
                unsafe { *out_resolution = 0 };
            }
            if !out_niveau_eau.is_null() {
                unsafe { *out_niveau_eau = 0.0 };
            }
            if !out_hauteur_max.is_null() {
                unsafe { *out_hauteur_max = 0.0 };
            }
            return 0;
        };
        if !out_resolution.is_null() {
            unsafe { *out_resolution = terrain.resolution() };
        }
        if !out_niveau_eau.is_null() {
            unsafe { *out_niveau_eau = terrain.niveau_eau() };
        }
        if !out_hauteur_max.is_null() {
            unsafe { *out_hauteur_max = terrain.hauteur_max() };
        }
        let hauteurs = terrain.hauteurs();
        let Ok(n) = i32::try_from(hauteurs.len()) else {
            return -1;
        };
        if out_hauteurs.is_null() || (capacite as usize) < hauteurs.len() {
            return n;
        }
        unsafe {
            std::ptr::copy_nonoverlapping(hauteurs.as_ptr(), out_hauteurs, hauteurs.len());
        }
        n
    }))
    .unwrap_or(-1)
}

/// Carte de fertilité végétale (`[0 ; 1]`) de l'îlot `rang_ilot`, sur la même
/// grille `(resolution + 1)²` que `gf_archipel_terrain_ilot`. Renvoie la taille
/// (ou `0` sans terrain actif, `-1` hors bornes).
///
/// # Safety
///
/// `out_fertilites` doit être nul ou contenir au moins `capacite` `f32`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_archipel_fertilite_ilot(
    archipel: *const ArchipelFfi,
    rang_ilot: u32,
    out_fertilites: *mut f32,
    capacite: u32,
) -> i32 {
    if archipel.is_null() {
        return -1;
    }
    let etat = unsafe { &*archipel };
    catch_unwind(AssertUnwindSafe(|| {
        let Some(ilot) = etat.archipel.ilots.get(rang_ilot as usize) else {
            return -1;
        };
        let Some(terrain) = ilot.monde.terrain() else {
            return 0;
        };
        let fert = terrain.fertilites();
        let Ok(n) = i32::try_from(fert.len()) else {
            return -1;
        };
        if out_fertilites.is_null() || (capacite as usize) < fert.len() {
            return n;
        }
        unsafe {
            std::ptr::copy_nonoverlapping(fert.as_ptr(), out_fertilites, fert.len());
        }
        n
    }))
    .unwrap_or(-1)
}

/// État temps réel des liens frontaliers de l'îlot `rang_ilot`. Renvoie le
/// nombre de liens (ou `-1`).
///
/// # Safety
///
/// `sortie` doit être nul ou contenir au moins `capacite` `GfLienFrontiere`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_archipel_liens_ilot(
    archipel: *const ArchipelFfi,
    rang_ilot: u32,
    sortie: *mut GfLienFrontiere,
    capacite: u32,
) -> i32 {
    if archipel.is_null() {
        return -1;
    }
    let etat = unsafe { &*archipel };
    catch_unwind(AssertUnwindSafe(|| {
        let Some(ilot) = etat.archipel.ilots.get(rang_ilot as usize) else {
            return -1;
        };
        let Ok(n) = i32::try_from(ilot.liens.len()) else {
            return -1;
        };
        if sortie.is_null() || (capacite as usize) < ilot.liens.len() {
            return n;
        }
        let temps_s = ilot.monde.temps_simule();
        for (i, lien) in ilot.liens.iter().enumerate() {
            let (cyclique, t_min_def, t_max_def) = match lien.mode {
                ModeFrontiere::Ouverte { .. } => (0u8, 0.0f32, 1.0f32),
                ModeFrontiere::PassageCyclique {
                    centre,
                    demi_largeur,
                    ..
                } => (
                    1u8,
                    (centre - demi_largeur).clamp(0.0, 1.0),
                    (centre + demi_largeur).clamp(0.0, 1.0),
                ),
            };
            let fenetre = lien.mode.fenetre_ouverte(temps_s);
            let (ouvert, t_min, t_max) = match fenetre {
                Some((a, b, _)) => (1u8, a, b),
                None => (0u8, t_min_def, t_max_def),
            };
            let item = GfLienFrontiere {
                bord_depart: bord_code(lien.bord_depart),
                cyclique,
                ouvert,
                _pad: 0,
                vers_ilot: lien.vers_ilot as u32,
                t_min,
                t_max,
            };
            unsafe { *sortie.add(i) = item };
        }
        n
    }))
    .unwrap_or(-1)
}

/// Copie les créatures vivantes de l'îlot `rang_ilot` dans `sortie`. Renvoie
/// le nombre de créatures (ou `-1`). Si `sortie` est nul ou `capacite`
/// insuffisante, rien n'est écrit et la taille requise est renvoyée.
///
/// # Safety
///
/// `sortie` doit être nul ou contenir au moins `capacite` `GfCreature`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_archipel_creatures_ilot(
    archipel: *const ArchipelFfi,
    rang_ilot: u32,
    sortie: *mut GfCreature,
    capacite: u32,
) -> i32 {
    if archipel.is_null() {
        return -1;
    }
    let etat = unsafe { &*archipel };
    catch_unwind(AssertUnwindSafe(|| {
        let Some(ilot) = etat.archipel.ilots.get(rang_ilot as usize) else {
            return -1;
        };
        let creatures = ilot.monde.creatures();
        let Ok(n) = i32::try_from(creatures.len()) else {
            return -1;
        };
        if sortie.is_null() || (capacite as usize) < creatures.len() {
            return n;
        }
        let energie_max = ilot.monde.config().creatures.energie_max;
        for (i, c) in creatures.iter().enumerate() {
            let nb_moteurs = c.commandes.len().min(2);
            let effort = if nb_moteurs == 0 {
                0.0
            } else {
                c.commandes[..nb_moteurs].iter().sum::<f32>() / nb_moteurs as f32
            };
            let mut nb_actifs = 0u16;
            let mut est_rec = 0u8;
            for cb in &c.genome.cables {
                if cb.actif {
                    nb_actifs = nb_actifs.saturating_add(1);
                    if matches!(cb.source, RefNeurone::Cache { .. })
                        && matches!(cb.cible, RefNeurone::Cache { .. })
                    {
                        est_rec = 1;
                    }
                }
            }
            let portee_oeil = c
                .genome
                .paires_yeux
                .iter()
                .map(|p| p.portee)
                .fold(0.0f32, f32::max);
            let morph = c
                .genome
                .morphologie
                .resolue(c.fondateur, c.ilot_origine, &c.genome);
            let item = GfCreature {
                id: c.id,
                fondateur: c.fondateur,
                age_pas: c.age,
                generation: c.generation,
                descendants: c.descendants,
                x: c.corps.position.x,
                y: c.corps.position.y,
                orientation: c.corps.orientation,
                rayon: c.corps.rayon,
                rayon_adulte: c.genome.rayon,
                energie: c.energie.en_unites() as f32,
                energie_max,
                regime: c.genome.regime,
                machoire: c.genome.machoire.map_or(0.0, |m| m.taille),
                faim: c.faim,
                peur: c.peur,
                fatigue: c.fatigue,
                effort,
                classe: classe_code(c.genome.classe()),
                en_croissance: u8::from(c.en_croissance),
                est_recurrent: est_rec,
                nb_yeux: c.plan.nombre(TypeOrgane::Oeil).min(255) as u8,
                ilot_origine: c.ilot_origine,
                nb_cables_actifs: nb_actifs,
                altitude: ilot.monde.altitude(c.corps.position),
                vision_nocturne: c.genome.vision_nocturne,
                vitesse: c.corps.vitesse.norme(),
                vitesse_angulaire: c.corps.vitesse_angulaire,
                force_moteur: c.genome.paire_deplaceurs.force,
                portee_oeil,
                plasticite_delta: c.genome.plasticite_delta,
                carapace: c.genome.carapace,
                cri: c.cri,
                aquatique: c.genome.aquatique,
                angle_oeil_principal: c.genome.paires_yeux.first().map_or(0.5, |p| p.angle),
                paires_pattes: morph.paires_pattes,
                type_bouche: morph.type_bouche,
                motif: morph.motif,
                _pad_morph: 0,
                elancement: morph.elancement,
                longueur_cou: morph.longueur_cou,
                longueur_queue: morph.longueur_queue,
                segmentation: morph.segmentation,
                teinte: morph.teinte,
                vol: c.genome.vol,
                hauteur_vol: c.hauteur_vol,
                espece_id: c.espece_id,
                camouflage: c.genome.camouflage,
                venin: c.genome.venin,
                empoisonnement: c.empoisonnement,
                energie_transportee: c.energie_transportee.en_unites() as f32,
                abri_nid: c.abri_nid,
                action_niche: c.action_niche,
                plasticite_hebb: c.genome.plasticite_hebb,
                espece_transportee: c.espece_transportee,
                _pad_niche: [0; 3],
                signal_a: c.signal_a,
                signal_b: c.signal_b,
                ecoute_a: c.ecoute_a,
                ecoute_b: c.ecoute_b,
                neuromodulateur: c.neuromodulateur,
                graine_transportee: u8::from(c.graine_transportee.is_some()),
                _pad_etape16: [0; 3],
            };
            unsafe { *sortie.add(i) = item };
        }
        n
    }))
    .unwrap_or(-1)
}

/// Copie les granules (plantes et carcasses) de l'îlot `rang_ilot` dans
/// `sortie`. Renvoie le nombre de granules (ou `-1`).
///
/// # Safety
///
/// `sortie` doit être nul ou contenir au moins `capacite` `GfGranule`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_archipel_granules_ilot(
    archipel: *const ArchipelFfi,
    rang_ilot: u32,
    sortie: *mut GfGranule,
    capacite: u32,
) -> i32 {
    if archipel.is_null() {
        return -1;
    }
    let etat = unsafe { &*archipel };
    catch_unwind(AssertUnwindSafe(|| {
        let Some(ilot) = etat.archipel.ilots.get(rang_ilot as usize) else {
            return -1;
        };
        let granules = ilot.monde.granules();
        let Ok(n) = i32::try_from(granules.len()) else {
            return -1;
        };
        if sortie.is_null() || (capacite as usize) < granules.len() {
            return n;
        }
        let cfg = ilot.monde.config();
        let dt = cfg.pas_de_temps;
        for (i, g) in granules.iter().enumerate() {
            let est_carcasse = matches!(g.origine, OrigineGranule::Carcasse);
            let fraicheur = if est_carcasse {
                cfg.predation.fraicheur_carcasse(g.age as f32 * dt)
            } else {
                1.0
            };
            let item = GfGranule {
                x: g.position.x,
                y: g.position.y,
                altitude: ilot.monde.altitude(g.position),
                fraicheur,
                est_carcasse: u8::from(est_carcasse),
                espece: g.espece,
                _pad: [0; 2],
            };
            unsafe { *sortie.add(i) = item };
        }
        n
    }))
    .unwrap_or(-1)
}

/// Copie les essaims de micro-faune (insectes/plancton, étape 10c) de l'îlot
/// `rang_ilot` dans `sortie`. Renvoie le nombre d'essaims (ou `-1`).
///
/// # Safety
///
/// `sortie` doit être nul ou contenir au moins `capacite` `GfEssaim`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_archipel_essaims_ilot(
    archipel: *const ArchipelFfi,
    rang_ilot: u32,
    sortie: *mut GfEssaim,
    capacite: u32,
) -> i32 {
    if archipel.is_null() {
        return -1;
    }
    let etat = unsafe { &*archipel };
    catch_unwind(AssertUnwindSafe(|| {
        let Some(ilot) = etat.archipel.ilots.get(rang_ilot as usize) else {
            return -1;
        };
        let essaims = ilot.monde.essaims();
        let Ok(n) = i32::try_from(essaims.len()) else {
            return -1;
        };
        if sortie.is_null() || (capacite as usize) < essaims.len() {
            return n;
        }
        let niveau_eau = ilot.monde.config().terrain.niveau_eau;
        let terrain_actif = ilot.monde.config().terrain.actif;
        for (i, e) in essaims.iter().enumerate() {
            let alt = ilot.monde.altitude(e.position);
            let est_plancton = u8::from(terrain_actif && alt < niveau_eau);
            let item = GfEssaim {
                x: e.position.x,
                y: e.position.y,
                altitude: if est_plancton != 0 { niveau_eau } else { alt },
                est_plancton,
                _pad: [0; 3],
            };
            unsafe { *sortie.add(i) = item };
        }
        n
    }))
    .unwrap_or(-1)
}

/// Copie les nids / abris physiques (étape 12) de l'îlot `rang_ilot` dans
/// `sortie`. Renvoie le nombre de nids actifs (ou `-1`).
///
/// # Safety
///
/// `sortie` doit être nul ou contenir au moins `capacite` `GfNid`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_archipel_nids_ilot(
    archipel: *const ArchipelFfi,
    rang_ilot: u32,
    sortie: *mut GfNid,
    capacite: u32,
) -> i32 {
    if archipel.is_null() {
        return -1;
    }
    let etat = unsafe { &*archipel };
    catch_unwind(AssertUnwindSafe(|| {
        let Some(ilot) = etat.archipel.ilots.get(rang_ilot as usize) else {
            return -1;
        };
        let nids = ilot.monde.nids();
        let Ok(n) = i32::try_from(nids.len()) else {
            return -1;
        };
        if sortie.is_null() || (capacite as usize) < nids.len() {
            return n;
        }
        let e_max = ilot.monde.config().niche.energie_nid_max;
        for (i, nid) in nids.iter().enumerate() {
            let item = GfNid {
                x: nid.position.x,
                y: nid.position.y,
                altitude: ilot.monde.altitude(nid.position),
                rayon: nid.rayon,
                integrite: nid.integrite(e_max),
                espece_id: nid.espece_id,
                depots_caches: nid.depots_caches,
            };
            unsafe { *sortie.add(i) = item };
        }
        n
    }))
    .unwrap_or(-1)
}

/// Copie les objets physiques V2.3 (`ObjetPhysique`) et les éventuels outils/coques
/// V1 (`ObjetOutil` / `CoqueDure`) d'un îlot pour le rendu 3D temps réel.
///
/// # Safety
/// `archipel` doit être valide (ou nul).
/// `sortie` doit être nul ou contenir au moins `capacite` `GfObjetPhysique`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_archipel_objets_physiques_ilot(
    archipel: *const ArchipelFfi,
    rang_ilot: u32,
    sortie: *mut GfObjetPhysique,
    capacite: u32,
) -> i32 {
    if archipel.is_null() {
        return -1;
    }
    let etat = unsafe { &*archipel };
    catch_unwind(AssertUnwindSafe(|| {
        let Some(ilot) = etat.archipel.ilots.get(rang_ilot as usize) else {
            return -1;
        };
        let objs = ilot.monde.objets_physiques();
        let pierres = ilot.monde.objets_outils();
        let coques = ilot.monde.coques_dures();
        let total = objs.len() + pierres.len() + coques.len();
        let Ok(n) = i32::try_from(total) else {
            return -1;
        };
        if sortie.is_null() || (capacite as usize) < total {
            return n;
        }
        let mut idx = 0usize;
        for o in objs {
            let item = GfObjetPhysique {
                id: o.id,
                porteur_id: o.porteur.unwrap_or(0),
                lie_a_id: o.lie_a.unwrap_or(0),
                x: o.position.x,
                y: o.position.y,
                altitude: ilot.monde.altitude(o.position),
                rayon: o.rayon,
                masse: o.masse,
                durete: o.durete,
                integrite: o.integrite,
                energie_interne: o.energie_interne.en_unites() as f32,
                energie_liaison: o.energie_liaison.en_unites() as f32,
                genre: 0,
                ancre: u8::from(o.ancre),
                bloquant: u8::from(o.bloquant),
                _pad: 0,
            };
            unsafe { *sortie.add(idx) = item };
            idx += 1;
        }
        let r_pierre = ilot.monde.config().outils.rayon_pierre;
        for p in pierres {
            let item = GfObjetPhysique {
                id: p.id,
                porteur_id: p.porteur.unwrap_or(0),
                lie_a_id: 0,
                x: p.position.x,
                y: p.position.y,
                altitude: ilot.monde.altitude(p.position),
                rayon: r_pierre,
                masse: 1.0,
                durete: 5.0,
                integrite: 1.0,
                energie_interne: 0.0,
                energie_liaison: 0.0,
                genre: 1,
                ancre: 0,
                bloquant: 0,
                _pad: 0,
            };
            unsafe { *sortie.add(idx) = item };
            idx += 1;
        }
        let r_coque = ilot.monde.config().outils.rayon_coque;
        for c in coques {
            let item = GfObjetPhysique {
                id: c.id,
                porteur_id: 0,
                lie_a_id: 0,
                x: c.position.x,
                y: c.position.y,
                altitude: ilot.monde.altitude(c.position),
                rayon: r_coque,
                masse: 2.5,
                durete: 0.85,
                integrite: 1.0,
                energie_interne: c.energie.en_unites() as f32,
                energie_liaison: 0.0,
                genre: 2,
                ancre: 0,
                bloquant: 0,
                _pad: 0,
            };
            unsafe { *sortie.add(idx) = item };
            idx += 1;
        }
        n
    }))
    .unwrap_or(-1)
}

/// Détail temps réel complet (organes, cônes de vue, vie intérieure, cerveau
/// CTRNN vivant) d'une créature sélectionnée, sérialisé en JSON UTF-8.
/// Renvoie la taille en octets (ou `-1` si introuvable).
///
/// # Safety
///
/// `sortie` doit être nul ou contenir au moins `capacite` octets.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_archipel_detail_creature_json(
    archipel: *const ArchipelFfi,
    rang_ilot: u32,
    id: u64,
    sortie: *mut u8,
    capacite: u32,
) -> i32 {
    if archipel.is_null() {
        return -1;
    }
    let etat = unsafe { &*archipel };
    catch_unwind(AssertUnwindSafe(|| {
        let Some(detail) = construire_detail_creature(&etat.archipel, rang_ilot as usize, id)
        else {
            return -1;
        };
        let Ok(json) = serde_json::to_vec(&detail) else {
            return -1;
        };
        copier_octets(&json, sortie, capacite)
    }))
    .unwrap_or(-1)
}

/// Exporte une créature vivante au format bestiaire autonome (`CreatureExportee`
/// JSON v1, indenté). Renvoie la taille en octets (ou `-1`).
///
/// # Safety
///
/// `sortie` doit être nul ou contenir au moins `capacite` octets.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_archipel_exporter_creature_json(
    archipel: *const ArchipelFfi,
    rang_ilot: u32,
    id: u64,
    sortie: *mut u8,
    capacite: u32,
) -> i32 {
    effacer_erreur();
    if archipel.is_null() {
        enregistrer_erreur("archipel est nul");
        return -1;
    }
    let etat = unsafe { &*archipel };
    catch_unwind(AssertUnwindSafe(|| {
        let Some(ilot) = etat.archipel.ilots.get(rang_ilot as usize) else {
            enregistrer_erreur(format!("rang_ilot hors bornes : {rang_ilot}"));
            return -1;
        };
        let Some(export) = etat.archipel.exporter_creature(&ilot.nom, id) else {
            enregistrer_erreur(format!("créature #{id} introuvable dans '{}'", ilot.nom));
            return -1;
        };
        let Ok(json) = serde_json::to_vec_pretty(&export) else {
            enregistrer_erreur("échec de sérialisation JSON");
            return -1;
        };
        copier_octets(&json, sortie, capacite)
    }))
    .unwrap_or(-1)
}

/// Importe manuellement une créature depuis un JSON `CreatureExportee` dans
/// l'îlot `rang_ilot` (énergie prélevée dans le réservoir tampon).
/// Renvoie le nouvel identifiant (> 0), ou `0` en cas d'erreur (message dans
/// `gf_archipel_derniere_erreur`).
///
/// # Safety
///
/// `json` doit être une chaîne C UTF-8 valide.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_archipel_importer_creature_json(
    archipel: *mut ArchipelFfi,
    rang_ilot: u32,
    json: *const c_char,
) -> u64 {
    effacer_erreur();
    if archipel.is_null() || json.is_null() {
        enregistrer_erreur("pointeur nul lors de l'import");
        return 0;
    }
    let etat = unsafe { &mut *archipel };
    let res = catch_unwind(AssertUnwindSafe(|| -> Result<u64, String> {
        let texte = unsafe { CStr::from_ptr(json) }
            .to_str()
            .map_err(|e| format!("JSON UTF-8 invalide : {e}"))?;
        let export: CreatureExportee =
            serde_json::from_str(texte).map_err(|e| format!("bestiaire JSON invalide : {e}"))?;
        let nom = etat
            .archipel
            .ilots
            .get(rang_ilot as usize)
            .ok_or_else(|| format!("rang_ilot hors bornes : {rang_ilot}"))?
            .nom
            .clone();
        etat.archipel.importer_manuelle(&nom, &export)
    }));
    match res {
        Ok(Ok(id)) => id,
        Ok(Err(msg)) => {
            enregistrer_erreur(msg);
            0
        }
        Err(_) => {
            enregistrer_erreur("panique interne lors de l'import");
            0
        }
    }
}

/// Copie la grille dynamique du sol vivant (`[0.15 ; 1.60]`, étape 10/16) de
/// l'îlot `rang_ilot` dans `sortie`. Renvoie le nombre de cellules (`res × res`),
/// `0` si le sol vivant est inactif, ou `-1` en cas d'erreur.
///
/// # Safety
///
/// `sortie` doit être nul ou contenir au moins `capacite` `f32`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_archipel_sol_vivant_ilot(
    archipel: *const ArchipelFfi,
    rang_ilot: u32,
    sortie: *mut f32,
    capacite: u32,
    out_resolution: *mut u32,
) -> i32 {
    if archipel.is_null() {
        return -1;
    }
    let etat = unsafe { &*archipel };
    catch_unwind(AssertUnwindSafe(|| {
        let Some(ilot) = etat.archipel.ilots.get(rang_ilot as usize) else {
            return -1;
        };
        let Some(sol) = ilot.monde.sol_vivant() else {
            if !out_resolution.is_null() {
                unsafe { *out_resolution = 0 };
            }
            return 0;
        };
        if !out_resolution.is_null() {
            unsafe { *out_resolution = sol.resolution() as u32 };
        }
        let grille = sol.grille();
        let Ok(n) = i32::try_from(grille.len()) else {
            return -1;
        };
        if sortie.is_null() || (capacite as usize) < grille.len() {
            return n;
        }
        unsafe {
            std::ptr::copy_nonoverlapping(grille.as_ptr(), sortie, grille.len());
        }
        n
    }))
    .unwrap_or(-1)
}

/// Importe directement un `Genome` brut JSON (ex. téléchargé depuis le Hall of
/// Fame de la Grande Grille `/api/records/<id>/genome.json` ou `genomes/*.json`)
/// ou une `CreatureExportee` dans l'îlot `rang_ilot`, en conservation exacte
/// d'énergie (`Energie(i64)`). Renvoie le nouvel identifiant (> 0), ou `0` en
/// cas d'erreur (`gf_archipel_derniere_erreur`).
///
/// # Safety
///
/// `json` doit être une chaîne C UTF-8 valide.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_archipel_importer_genome_json(
    archipel: *mut ArchipelFfi,
    rang_ilot: u32,
    json: *const c_char,
) -> u64 {
    effacer_erreur();
    if archipel.is_null() || json.is_null() {
        enregistrer_erreur("pointeur nul lors de l'import de génome");
        return 0;
    }
    let etat = unsafe { &mut *archipel };
    let res = catch_unwind(AssertUnwindSafe(|| -> Result<u64, String> {
        let texte = unsafe { CStr::from_ptr(json) }
            .to_str()
            .map_err(|e| format!("JSON UTF-8 invalide : {e}"))?;
        let export = if let Ok(exp) = serde_json::from_str::<CreatureExportee>(texte) {
            exp
        } else {
            let genome: Genome =
                serde_json::from_str(texte).map_err(|e| format!("génome JSON invalide : {e}"))?;
            genome
                .valider()
                .map_err(|e| format!("génome invalide : {e}"))?;
            CreatureExportee {
                version: genofauna_core::export::VERSION_EXPORT,
                genome,
                ilot_origine: "grille".to_string(),
                code_ilot_origine: 0,
                fondateur: 0,
                generation: 1,
                age: 0,
                energie_milliemes: 0,
                energie_corps_milliemes: 0,
                energie_transportee_milliemes: 0,
                orientation: 0.0,
                vitesse: genofauna_core::geometrie::Vec2::ZERO,
                cooldown_migration: 0,
                etats_internes: None,
                etats_caches: None,
                memoire_delta: None,
            }
        };
        let nom = etat
            .archipel
            .ilots
            .get(rang_ilot as usize)
            .ok_or_else(|| format!("rang_ilot hors bornes : {rang_ilot}"))?
            .nom
            .clone();
        etat.archipel.importer_manuelle(&nom, &export)
    }));
    match res {
        Ok(Ok(id)) => id,
        Ok(Err(msg)) => {
            enregistrer_erreur(msg);
            0
        }
        Err(_) => {
            enregistrer_erreur("panique interne lors de l'import de génome");
            0
        }
    }
}

/// Transfère directement une créature vivante de `depuis_ilot` vers `vers_ilot`
/// en conservant exactement l'énergie globale du continent. Renvoie le nouvel
/// identifiant dans l'îlot destinataire (> 0), ou `0` en cas d'erreur.
///
/// # Safety
///
/// `archipel` doit être nul ou un pointeur valide non partagé.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_archipel_transferer_creature(
    archipel: *mut ArchipelFfi,
    depuis_ilot: u32,
    id: u64,
    vers_ilot: u32,
) -> u64 {
    effacer_erreur();
    if archipel.is_null() {
        enregistrer_erreur("archipel est nul");
        return 0;
    }
    let etat = unsafe { &mut *archipel };
    let res = catch_unwind(AssertUnwindSafe(|| {
        etat.archipel
            .transferer_creature(depuis_ilot as usize, id, vers_ilot as usize)
    }));
    match res {
        Ok(Ok(nouvel_id)) => nouvel_id,
        Ok(Err(msg)) => {
            enregistrer_erreur(msg);
            0
        }
        Err(_) => {
            enregistrer_erreur("panique interne lors du transfert");
            0
        }
    }
}

/// Sauvegarde de manière atomique (`population-final.json` et `archive-final.json`
/// dans `<dossier_sortie>/<nom_ilot>/`) l'état des populations de chaque îlot,
/// directement rechargeable via `gf_archipel_creer(config, dossier_sortie, null)`.
/// Renvoie `0` si OK, `-1` en cas d'erreur (`gf_archipel_derniere_erreur`).
///
/// # Safety
///
/// `archipel` doit être un pointeur valide ; `dossier_sortie` une chaîne C UTF-8 valide.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gf_archipel_sauvegarder_populations(
    archipel: *const ArchipelFfi,
    dossier_sortie: *const c_char,
) -> i32 {
    effacer_erreur();
    if archipel.is_null() || dossier_sortie.is_null() {
        enregistrer_erreur("pointeur nul lors de la sauvegarde");
        return -1;
    }
    let etat = unsafe { &*archipel };
    let res = catch_unwind(AssertUnwindSafe(|| -> Result<(), String> {
        let dossier_str = unsafe { CStr::from_ptr(dossier_sortie) }
            .to_str()
            .map_err(|e| format!("dossier_sortie UTF-8 invalide : {e}"))?;
        let racine = PathBuf::from(dossier_str);
        fs::create_dir_all(&racine)
            .map_err(|e| format!("impossible de créer '{}' : {e}", racine.display()))?;
        for ilot in &etat.archipel.ilots {
            let dir_ilot = racine.join(&ilot.nom);
            fs::create_dir_all(&dir_ilot)
                .map_err(|e| format!("impossible de créer '{}' : {e}", dir_ilot.display()))?;
            let pop: Vec<EntreeArchive> = ilot
                .monde
                .creatures()
                .iter()
                .map(|c| EntreeArchive {
                    id: c.id,
                    descendants: c.descendants,
                    generation: c.generation,
                    fondateur: c.fondateur,
                    genome: c.genome.clone(),
                })
                .collect();
            let ecrire_atomique = |nom: &str, data: &[u8]| -> Result<(), String> {
                let cible = dir_ilot.join(nom);
                let tmp = dir_ilot.join(format!("{nom}.tmp"));
                fs::write(&tmp, data)
                    .map_err(|e| format!("écriture '{}' échouée : {e}", tmp.display()))?;
                fs::rename(&tmp, &cible)
                    .map_err(|e| format!("remplacement '{}' échoué : {e}", cible.display()))
            };
            let pop_json = serde_json::to_vec(&pop)
                .map_err(|e| format!("sérialisation population '{}' : {e}", ilot.nom))?;
            ecrire_atomique("population-final.json", &pop_json)?;
            let arch_json = serde_json::to_vec(ilot.monde.archive())
                .map_err(|e| format!("sérialisation archive '{}' : {e}", ilot.nom))?;
            ecrire_atomique("archive-final.json", &arch_json)?;
        }
        Ok(())
    }));
    match res {
        Ok(Ok(())) => 0,
        Ok(Err(msg)) => {
            enregistrer_erreur(msg);
            -1
        }
        Err(_) => {
            enregistrer_erreur("panique interne lors de la sauvegarde");
            -1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chemin_config_7b() -> PathBuf {
        let racine = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf();
        racine.join("config").join("archipel-2x2-7b-ctrnn.toml")
    }

    #[test]
    fn archipel_ffi_cycle_complet_avance_inspecte_transfere_et_exporte() {
        let cfg = CString::new(chemin_config_7b().to_str().unwrap()).unwrap();
        let spec =
            CString::new("genomes/proies-5a.json:10;genomes/predateur-amorce.json:2").unwrap();
        // SAFETY : chaînes C valides, poignée détruite en fin de test.
        unsafe {
            let a = gf_archipel_creer(cfg.as_ptr(), std::ptr::null(), spec.as_ptr());
            assert!(
                !a.is_null(),
                "erreur : {:?}",
                CStr::from_ptr(gf_archipel_derniere_erreur())
            );
            assert_eq!(gf_archipel_nombre_ilots(a), 4);
            let budget = gf_archipel_budget_global(a);
            assert!((budget - 1_080_000.0).abs() < 1e-3);
            assert!((gf_archipel_energie_globale(a) - budget).abs() < 1e-3);

            // Avance de 5 pas (temps réel) puis 25 pas (synchro à 30).
            gf_archipel_avancer(a, 5);
            gf_archipel_avancer(a, 25);
            assert!((gf_archipel_energie_globale(a) - budget).abs() < 1e-3);

            // Stats + nom + obstacles + liens.
            let mut stat = GfStatIlot::default();
            assert_eq!(gf_archipel_stats_ilot(a, 1, &mut stat), 0);
            assert_eq!(stat.pas, 30);
            assert!(stat.population >= 10);
            // Forêt (ilot 1) possède 4 fourrés × 8 murs = 32 obstacles.
            assert_eq!(
                gf_archipel_obstacles_ilot(a, 1, std::ptr::null_mut(), 0),
                32
            );
            assert!(gf_archipel_liens_ilot(a, 0, std::ptr::null_mut(), 0) >= 2);

            // Lecture des créatures de l'îlot 0 (savane).
            let nb = gf_archipel_creatures_ilot(a, 0, std::ptr::null_mut(), 0);
            assert!(nb > 0);
            let mut creatures = vec![GfCreature::default(); nb as usize];
            assert_eq!(
                gf_archipel_creatures_ilot(a, 0, creatures.as_mut_ptr(), nb as u32),
                nb
            );
            let id = creatures[0].id;

            // Détail JSON de la créature sélectionnée.
            let n_det = gf_archipel_detail_creature_json(a, 0, id, std::ptr::null_mut(), 0);
            assert!(n_det > 50);
            let mut buf_det = vec![0u8; n_det as usize];
            assert_eq!(
                gf_archipel_detail_creature_json(a, 0, id, buf_det.as_mut_ptr(), n_det as u32),
                n_det
            );
            let val: serde_json::Value = serde_json::from_slice(&buf_det).unwrap();
            assert_eq!(val["id"], id);
            assert_eq!(val["ilot"], "savane");

            // Export JSON autonome puis import manuel dans l'îlot 3 (aride).
            let n_exp = gf_archipel_exporter_creature_json(a, 0, id, std::ptr::null_mut(), 0);
            assert!(n_exp > 50);
            let mut buf_exp = vec![0u8; n_exp as usize];
            assert_eq!(
                gf_archipel_exporter_creature_json(a, 0, id, buf_exp.as_mut_ptr(), n_exp as u32),
                n_exp
            );
            let json_c = CString::new(buf_exp).unwrap();
            let id_imp = gf_archipel_importer_creature_json(a, 3, json_c.as_ptr());
            assert!(id_imp > 0);
            assert!((gf_archipel_energie_globale(a) - budget).abs() < 1e-3);

            // Transfert direct de savane (0) vers polaire (2).
            let id_trans = gf_archipel_transferer_creature(a, 0, id, 2);
            assert!(id_trans > 0);
            assert!((gf_archipel_energie_globale(a) - budget).abs() < 1e-3);

            gf_archipel_detruire(a);
        }
    }

    #[test]
    fn archipel_ffi_expose_terrain_3d_et_climat_8b1() {
        let racine = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf();
        let cfg = CString::new(
            racine
                .join("config")
                .join("archipel-2x2-8b-relief.toml")
                .to_str()
                .unwrap(),
        )
        .unwrap();
        let spec =
            CString::new("genomes/proies-5a.json:12;genomes/predateur-amorce.json:3").unwrap();
        unsafe {
            let a = gf_archipel_creer(cfg.as_ptr(), std::ptr::null(), spec.as_ptr());
            assert!(
                !a.is_null(),
                "erreur : {:?}",
                CStr::from_ptr(gf_archipel_derniere_erreur())
            );
            assert_eq!(gf_archipel_nombre_ilots(a), 4);
            let budget = gf_archipel_budget_global(a);
            assert!((budget - 1_080_000.0).abs() < 1e-3);

            // Chaque îlot 8b.1 possède un terrain 65×65 avec relief, eau et fertilité en patchs.
            for rang in 0..4u32 {
                let mut res = 0u32;
                let mut eau = 0.0f32;
                let mut hmax = 0.0f32;
                let n = gf_archipel_terrain_ilot(
                    a,
                    rang,
                    std::ptr::null_mut(),
                    0,
                    &mut res,
                    &mut eau,
                    &mut hmax,
                );
                assert_eq!(res, 64);
                assert_eq!(n, 65 * 65);
                let mut h = vec![0.0f32; n as usize];
                let n2 = gf_archipel_terrain_ilot(
                    a,
                    rang,
                    h.as_mut_ptr(),
                    n as u32,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                );
                assert_eq!(n2, n);
                assert!(
                    h.iter().any(|&v| v < eau),
                    "îlot {rang} doit avoir de l'eau"
                );
                assert!(
                    h.iter().copied().fold(f32::NEG_INFINITY, f32::max) > 6.0,
                    "îlot {rang} doit avoir du relief"
                );
                let mut f = vec![0.0f32; n as usize];
                let nf = gf_archipel_fertilite_ilot(a, rang, f.as_mut_ptr(), n as u32);
                assert_eq!(nf, n);
                assert!(
                    f.iter().any(|&v| v > 0.75),
                    "îlot {rang} doit avoir des patchs fertiles"
                );
            }

            // Avance d'un quart de jour (45 s à 30 pas/s = 1350 pas) pour vérifier le cycle lumineux.
            let mut st0 = GfStatIlot::default();
            assert_eq!(gf_archipel_stats_ilot(a, 0, &mut st0), 0);
            assert!((st0.largeur - 400.0).abs() < 1e-3);
            gf_archipel_avancer(a, 1350);
            let mut st1 = GfStatIlot::default();
            assert_eq!(gf_archipel_stats_ilot(a, 0, &mut st1), 0);
            assert!(
                (st1.lumiere - st0.lumiere).abs() > 0.25,
                "la lumière doit varier entre aube ({}) et midi ({})",
                st0.lumiere,
                st1.lumiere
            );
            assert!((gf_archipel_energie_globale(a) - budget).abs() < 1e-3);

            gf_archipel_detruire(a);
        }
    }

    #[test]
    fn archipel_ffi_sauvegarde_et_recharge_une_partie() {
        let cfg = CString::new(chemin_config_7b().to_str().unwrap()).unwrap();
        let spec =
            CString::new("genomes/proies-5a.json:10;genomes/predateur-amorce.json:2").unwrap();
        let dossier = std::env::temp_dir().join("genofauna_ffi_test_save_11a");
        let _ = fs::remove_dir_all(&dossier);
        let dossier_c = CString::new(dossier.to_str().unwrap()).unwrap();

        unsafe {
            let a = gf_archipel_creer(cfg.as_ptr(), std::ptr::null(), spec.as_ptr());
            assert!(!a.is_null());
            gf_archipel_avancer(a, 60);
            assert_eq!(
                gf_archipel_sauvegarder_populations(a, dossier_c.as_ptr()),
                0
            );
            gf_archipel_detruire(a);

            // Rechargement direct depuis le dossier sauvegardé.
            let b = gf_archipel_creer(cfg.as_ptr(), dossier_c.as_ptr(), std::ptr::null());
            assert!(
                !b.is_null(),
                "rechargement échoué : {:?}",
                CStr::from_ptr(gf_archipel_derniere_erreur())
            );
            assert_eq!(gf_archipel_nombre_ilots(b), 4);
            let mut st = GfStatIlot::default();
            assert_eq!(gf_archipel_stats_ilot(b, 0, &mut st), 0);
            assert!(st.population >= 8);
            gf_archipel_detruire(b);
        }
        let _ = fs::remove_dir_all(&dossier);
    }

    #[test]
    fn archipel_ffi_charge_champion_palier1_14e_stereo() {
        let racine = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap();
        let cfg = CString::new(
            racine
                .join("config")
                .join("etape14e-stereo.toml")
                .to_str()
                .unwrap(),
        )
        .unwrap();
        let spec = CString::new(
            "genomes/champion-palier1-14e.json:12;genomes/requin-10.json:4;genomes/carnivore-meute-10.json:4",
        )
        .unwrap();

        unsafe {
            let a = gf_archipel_creer(cfg.as_ptr(), std::ptr::null(), spec.as_ptr());
            assert!(
                !a.is_null(),
                "chargement 14e stéréo échoué : {:?}",
                CStr::from_ptr(gf_archipel_derniere_erreur())
            );
            let budget = gf_archipel_budget_global(a);
            gf_archipel_avancer(a, 30);
            assert!((gf_archipel_energie_globale(a) - budget).abs() < 1e-2);

            let nb = gf_archipel_creatures_ilot(a, 0, std::ptr::null_mut(), 0);
            assert!(nb >= 12);
            let mut crea = vec![GfCreature::default(); nb as usize];
            let n = gf_archipel_creatures_ilot(a, 0, crea.as_mut_ptr(), nb as u32);
            assert_eq!(n, nb);
            let mut buf = vec![0u8; 65536];
            let len = gf_archipel_detail_creature_json(
                a,
                0,
                crea[0].id,
                buf.as_mut_ptr(),
                buf.len() as u32,
            );
            assert!(
                len > 0,
                "taille JSON inattendue : {len} pour #{}",
                crea[0].id
            );
            let json = std::str::from_utf8(&buf[..len as usize]).unwrap();
            assert!(
                json.contains("\"nb_internes\":13"),
                "les 13 entrées internes (dont 4 oreilles stéréo 14e) doivent être exposées"
            );
            assert!(
                json.contains("\"culture_actif\":true")
                    && json.contains("\"audition_stereo\":true")
                    && json.contains("\"hebb_actif\":true"),
                "les champs culture/stéréo/Hebb de l'étape 16 doivent figurer dans DetailCreatureJson"
            );

            // Sol vivant (étape 10/16) exposé via FFI.
            let mut res_sol = 0u32;
            let n_sol = gf_archipel_sol_vivant_ilot(a, 0, std::ptr::null_mut(), 0, &mut res_sol);
            assert!(n_sol > 0 && res_sol > 0);
            let mut grille_sol = vec![0.0f32; n_sol as usize];
            assert_eq!(
                gf_archipel_sol_vivant_ilot(
                    a,
                    0,
                    grille_sol.as_mut_ptr(),
                    n_sol as u32,
                    std::ptr::null_mut(),
                ),
                n_sol
            );
            assert!(grille_sol.iter().all(|&v| (0.15..=1.60).contains(&v)));

            // Import direct d'un génome brut (format Hall of Fame de la Grande Grille).
            let genome_brut =
                fs::read_to_string(racine.join("genomes").join("champion-palier1-14e.json"))
                    .unwrap();
            let genome_c = CString::new(genome_brut).unwrap();
            let id_imp = gf_archipel_importer_genome_json(a, 1, genome_c.as_ptr());
            assert!(
                id_imp > 0,
                "import génome brut échoué : {:?}",
                CStr::from_ptr(gf_archipel_derniere_erreur())
            );
            assert!(
                (gf_archipel_energie_globale(a) - budget).abs() < 1e-2,
                "l'import d'un génome brut doit conserver exactement l'énergie globale"
            );
            gf_archipel_detruire(a);
        }
    }

    #[test]
    fn ffi_charge_config_substrat_v2_et_aligne_libelles_cerveau() {
        let racine = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf();
        let chemin = racine
            .join("config")
            .join("etape18d-substrat-v2-complet.toml");
        let cfg = charger_config_archipel(&chemin).expect("chargement config V2 complet");
        let m_cfg = &cfg.ilots[0].config;
        assert!(m_cfg.cognition.meta_plasticite_active);
        assert!(m_cfg.memoire_rapide.actif);
        assert!(m_cfg.objets_physiques.actif);
        assert!(m_cfg.culture.spectre_vocal_actif);
        assert!(m_cfg.culture.observation_comportementale);

        let nb_internes_attendu = m_cfg.vie_interieure.nombre_entrees()
            + m_cfg.niche.entrees_supplementaires()
            + m_cfg.culture.entrees_supplementaires()
            + m_cfg.memoire_sociale.entrees_supplementaires()
            + m_cfg.outils.entrees_supplementaires()
            + m_cfg.memoire_rapide.entrees_supplementaires()
            + m_cfg.objets_physiques.entrees_supplementaires();
        let noms_in = noms_entrees_internes_detail(m_cfg);
        assert_eq!(noms_in.len(), nb_internes_attendu);
        assert!(
            noms_in.contains(&"MemG") && noms_in.contains(&"ObjLG") && noms_in.contains(&"Voc2D")
        );

        let noms_out = noms_sorties_detail(m_cfg);
        assert!(
            noms_out.contains(&"Outil")
                && noms_out.contains(&"MemP")
                && noms_out.contains(&"Preh")
                && noms_out.contains(&"Voc2")
        );

        unsafe {
            assert_eq!(
                gf_archipel_objets_physiques_ilot(std::ptr::null(), 0, std::ptr::null_mut(), 0),
                -1
            );
            let chemin_c = CString::new(chemin.to_string_lossy().as_bytes()).unwrap();
            let a = gf_archipel_creer(chemin_c.as_ptr(), std::ptr::null(), std::ptr::null());
            assert!(!a.is_null(), "création archipel V2 échouée");
            let _ = gf_archipel_avancer(a, 5);
            let n = gf_archipel_objets_physiques_ilot(a, 0, std::ptr::null_mut(), 0);
            assert!(n > 0, "attendu des objets physiques/outils en V2, eu {n}");
            let mut buf = vec![GfObjetPhysique::default(); n as usize];
            let lu = gf_archipel_objets_physiques_ilot(a, 0, buf.as_mut_ptr(), n as u32);
            assert_eq!(lu, n);
            assert!(buf.iter().any(|o| o.genre == 0 && o.masse >= 7.0));
            gf_archipel_detruire(a);
        }
    }

    #[test]
    fn derniere_erreur_protegee_par_catch_unwind_ne_panique_jamais() {
        effacer_erreur();
        let p0 = gf_archipel_derniere_erreur();
        assert!(!p0.is_null());
        unsafe {
            assert_eq!(CStr::from_ptr(p0).to_str().unwrap(), "");
        }

        enregistrer_erreur("erreur test FFI");
        let p1 = gf_archipel_derniere_erreur();
        assert!(!p1.is_null());
        unsafe {
            assert_eq!(CStr::from_ptr(p1).to_str().unwrap(), "erreur test FFI");
        }

        // Simule un emprunt mutable concurrent sur le RefCell TLS : sans
        // `catch_unwind`, `cell.borrow()` paniquerait à travers `extern "C"`.
        DERNIERE_ERREUR.with(|cell| {
            let _garde_mut = cell.borrow_mut();
            let p_secours = gf_archipel_derniere_erreur();
            assert!(!p_secours.is_null());
            unsafe {
                assert_eq!(CStr::from_ptr(p_secours).to_str().unwrap(), "");
            }
        });
        effacer_erreur();
    }
}
