//! Mode Grille distribué multi-PC / multi-nœuds (étape 14b).
//!
//! Connecte de manière asynchrone plusieurs nœuds (`genofauna-lab grille-noeud`)
//! faisant tourner chacun un continent ou archipel local, avec deux transports
//! interchangeables (sans aucune dépendance réseau externe) :
//! - **Mode principal (LAN / Internet)** : relais HTTP/1.1 + JSON léger
//!   (`genofauna-lab grille-relais`) offrant aussi une page de suivi HTML (`GET /`)
//!   et un point de télémétrie (`GET /etat`, `GET /sante`) ;
//! - **Mode repli (sans serveur)** : boîtes aux lettres par dossier partagé
//!   (NAS, partage SMB, Syncthing) écrites atomiquement via `.tmp → rename`.
//!
//! **Conservation exacte de l'énergie (`Energie(i64)`)** :
//! - à l'export, un nœud diffuse des `CreatureExportee` (génome, lignée, états
//!   CTRNN, mémoire `DeltaNet`) sans altérer son propre budget fermé ;
//! - à l'import, le nœud récepteur injecte chaque migrant via
//!   `Archipel::importer_manuelle`, qui prélève exactement `energie_initiale +
//!   energie_corps` dans le réservoir tampon de l'îlot d'accueil. Chaque nœud
//!   conserve ainsi son énergie globale au millième près, même en cas de panne
//!   réseau ou de déconnexion d'un autre PC.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs::{self, File};
use std::io::{BufWriter, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use genofauna_core::archipel::Archipel;
use genofauna_core::export::CreatureExportee;
use genofauna_core::genome::Classe;
use genofauna_core::{Genome, SEUIL_PERSISTANCE_GEN, calculer_modes};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::archipel::{
    ENTETE_MIGRATIONS, ENTETE_STATS_ILOT, SECONDES_PAR_BILAN, SECONDES_PAR_CHECKPOINT,
    SECONDES_PAR_RELEVE, SuiviCognitionIlot, afficher_resume_archipel, charger_config_archipel,
    ecrire_json_atomique, ecrire_migration, ligne_stats_ilot, sauvegarder_checkpoint_archipel,
};
use crate::evolution::{ecrire_json, entrees_de_la_population, lire_entrees, lire_genome};
use crate::grille_securite::{
    CertificatRecord, ERREUR_PLAFOND_JETONS, EntreeHallOfFame, EtatParcelle, HallOfFame,
    InstantanePersistanceRelais, LimiteurDebit, NB_PARCELLES_PLANETE, PlaneteParcelles,
    RegistreJetons, TableauDeBordPublic, charger_json_optionnel, chemin_genome_record,
    page_html_tableau_de_bord, prevalider_certificat, quota_migrants_par_reputation,
    sauver_persistance, unix_secs_maintenant, valider_migrant_public,
};
use crate::score::{RadarSixAxes, RapportScoreIg, evaluer_score_genome, nom_palier};

/// Nombre fixe de threads traitant les connexions HTTP du relais.
const NB_WORKERS_HTTP: usize = 8;
/// Capacité bornée de la file de connexions en attente vers le pool HTTP.
const CAPACITE_FILE_HTTP: usize = 64;
/// Capacité bornée de la file dédiée aux vérifications `POST /soumettre-record`.
const CAPACITE_FILE_VERIF_RECORD: usize = 8;
/// Type MIME JSON systématiquement retourné par le relais.
const CONTENT_TYPE_JSON: &str = "application/json; charset=utf-8";

/// Version du protocole d'échange de la Grille distribuée (v2 : Étape 15).
pub const VERSION_PROTOCOLE_GRILLE: u32 = 2;
/// Configuration d'archipel par défaut de la Grille publique (Substrat V2 Pur).
pub const CONFIG_GRILLE_V2_DEFAUT: &str = "config/etape19f-unification-p4.toml";
/// Identifiant de profil par défaut correspondant au Substrat V2 Pur.
pub const PROFIL_GRILLE_DEFAUT: &str = "v2-pur";

/// Déduit l'identifiant de profil compatible à partir d'un [`ConfigArchipel`].
pub fn profil_depuis_archipel(arch: &genofauna_core::archipel::ConfigArchipel) -> String {
    let Some(premier) = arch.ilots.first() else {
        return PROFIL_GRILLE_DEFAUT.to_string();
    };
    let c = &premier.config;
    if c.memoire_rapide.actif && c.objets_physiques.actif && !c.outils.actif {
        "v2-pur".to_string()
    } else if c.memoire_rapide.actif
        || c.objets_physiques.actif
        || c.cognition.meta_plasticite_active
    {
        "v2-hybride".to_string()
    } else if c.outils.actif || c.memoire_sociale.actif {
        "v1-p23".to_string()
    } else {
        "v1-stereo".to_string()
    }
}

/// Déduit l'identifiant de profil Grille depuis un fichier TOML (avec repli
/// sûr sur le nom de fichier si le chemin relatif est absent dans un test).
pub fn deduire_profil_config(chemin: &Path) -> String {
    if let Ok(arch) = charger_config_archipel(chemin) {
        return profil_depuis_archipel(&arch);
    }
    let nom = chemin
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if nom.contains("19f") || nom.contains("19g") || nom.contains("19h") {
        "v2-pur".to_string()
    } else if nom.contains("18") || nom.contains("19") {
        "v2-hybride".to_string()
    } else if nom.contains("17") {
        "v1-p23".to_string()
    } else if nom.contains("14") || nom.contains("archipel-2x2") {
        "v1-stereo".to_string()
    } else {
        PROFIL_GRILLE_DEFAUT.to_string()
    }
}

/// Taille maximale acceptée pour un corps HTTP (4 Mio), contre tout débordement.
const MAX_TAILLE_CORPS_HTTP: usize = 4 * 1024 * 1024;

/// Nombre maximal de paquets conservés par nœud dans la boîte aux lettres
/// partagée (fenêtre glissante évitant l'accumulation disque).
const MAX_PAQUETS_DOSSIER_PAR_NOEUD: usize = 32;

const ENTETE_MIGRATIONS_GRILLE: &str =
    "temps_s,sens,noeud_distant,ilot_local,ilot_distant,classe,generation,cables_actifs,statut";

/// Un migrant transitant sur la Grille distribuée.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MigrantGrille {
    pub noeud_source: String,
    pub ilot_source: String,
    pub temps_source_s: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profil: Option<String>,
    pub creature: CreatureExportee,
}

/// Instantané télémétrique publié par un nœud worker vers le relais (ou le dossier partagé).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BilanNoeud {
    pub noeud_id: String,
    pub temps_s: f64,
    pub population: u64,
    pub nb_ilots: usize,
    pub especes_moy: f32,
    pub complexite_moy: f32,
    pub bedau_tot: u64,
    pub bedau_nouv_cumul: u64,
    pub migrants_envoyes: u64,
    pub migrants_recus: u64,
    pub migrants_refuses: u64,
    pub energie_exacte: bool,
    pub horodatage_unix_s: u64,
}

/// Paquet poussé par un nœud lors d'un cycle d'échange.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaquetMigrants {
    #[serde(default = "version_protocole_defaut")]
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profil: Option<String>,
    pub noeud_source: String,
    pub temps_s: f64,
    pub migrants: Vec<MigrantGrille>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bilan: Option<BilanNoeud>,
}

/// Requête de tirage envoyée par un nœud au relais HTTP.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequeteTirage {
    #[serde(default = "version_protocole_defaut")]
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profil: Option<String>,
    pub noeud_id: String,
    pub max_migrants: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bilan: Option<BilanNoeud>,
}

/// Requête d'inscription d'un nouveau contributeur (`POST /inscrire`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequeteInscription {
    pub pseudo: String,
}

/// Réponse d'inscription (`POST /inscrire` et `POST /jeton/renouveler`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReponseInscription {
    pub pseudo: String,
    pub jeton: String,
}

/// Requête administrative de révocation de jetons (`POST /jeton/revoquer`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequeteRevocation {
    #[serde(default)]
    pub pseudo: Option<String>,
    #[serde(default)]
    pub hash_jeton: Option<String>,
    #[serde(default)]
    pub jeton: Option<String>,
}

/// Réponse de révocation de jetons (`POST /jeton/revoquer`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReponseRevocation {
    pub revoques: usize,
}

/// Requête d'assignation d'une parcelle planétaire (`POST /parcelle`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequeteParcelle {
    #[serde(default = "version_protocole_defaut")]
    pub version: u32,
    pub noeud_id: String,
    pub pseudo: String,
}

/// Réponse à une soumission de record `IG` (`POST /soumettre-record`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReponseSoumissionRecord {
    pub statut: String,
    pub ig_verifie: u32,
    pub palier_atteint: u8,
    pub nom_palier: String,
    pub entree: EntreeHallOfFame,
}

/// Réponse du relais à `POST /migrants`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReponsePoussee {
    pub acceptes: usize,
    pub refuses: usize,
    pub en_file: usize,
}

/// Réponse du relais à `POST /tirer`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReponseTirage {
    pub migrants: Vec<MigrantGrille>,
    pub noeuds_actifs: usize,
}

/// État public complet du relais (`GET /etat`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EtatRelais {
    pub version: u32,
    #[serde(default)]
    pub profil_grille: String,
    pub migrants_en_file: usize,
    pub echanges_totaux: u64,
    pub noeuds: Vec<BilanNoeud>,
}

fn version_protocole_defaut() -> u32 {
    VERSION_PROTOCOLE_GRILLE
}

pub(crate) fn nettoyer_identifiant_noeud(brut: &str) -> Result<String, String> {
    let propre = brut.trim();
    if propre.is_empty() {
        return Err("l'identifiant de nœud (--id) ne peut pas être vide".to_string());
    }
    if !propre
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(format!(
            "identifiant de nœud « {propre} » invalide : utiliser uniquement [a-zA-Z0-9_-]"
        ));
    }
    Ok(propre.to_string())
}

// ============================================================================
// 1. Relais HTTP+JSON sécurisé & persistant (v2 — Étape 15b)
// ============================================================================

/// Configuration complète du serveur relais v2.
#[derive(Debug, Clone)]
pub struct ConfigServeurRelais {
    pub capacite_file: usize,
    pub mode_public: bool,
    pub etat_dir: Option<PathBuf>,
    pub max_req_par_min: usize,
    pub jeton_admin: Option<String>,
    pub config_verif: PathBuf,
    pub profil_grille: Option<String>,
    pub cors_origine: String,
    pub etalon_verif: PathBuf,
    pub predateur_verif: PathBuf,
    pub duree_playback_verif: f64,
    pub duree_fuite_verif: f64,
    pub graines_fuite_verif: u64,
}

impl Default for ConfigServeurRelais {
    fn default() -> Self {
        Self {
            capacite_file: 512,
            mode_public: false,
            etat_dir: None,
            max_req_par_min: 120,
            jeton_admin: None,
            config_verif: PathBuf::from(CONFIG_GRILLE_V2_DEFAUT),
            profil_grille: None,
            cors_origine: "*".to_string(),
            etalon_verif: PathBuf::from("genomes/etalon-palier1.json"),
            predateur_verif: PathBuf::from("genomes/carnivore-meute-10.json"),
            duree_playback_verif: 30.0,
            duree_fuite_verif: 300.0,
            graines_fuite_verif: 3,
        }
    }
}

struct EtatInterneRelais {
    cfg: ConfigServeurRelais,
    profil_grille: String,
    file: VecDeque<MigrantGrille>,
    noeuds: BTreeMap<String, BilanNoeud>,
    echanges_totaux: u64,
    heures_simulees_cumul: f64,
    bedau_nouv_total: u64,
    parcelles: PlaneteParcelles,
    hof: HallOfFame,
    jetons: RegistreJetons,
    limiteur: LimiteurDebit,
    modifie_depuis_sauvegarde: bool,
}

impl EtatInterneRelais {
    fn nouveau(cfg: ConfigServeurRelais) -> Self {
        let profil_grille = cfg
            .profil_grille
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| deduire_profil_config(&cfg.config_verif));
        let mut etat = Self {
            limiteur: LimiteurDebit::nouveau(cfg.max_req_par_min),
            cfg,
            profil_grille,
            file: VecDeque::new(),
            noeuds: BTreeMap::new(),
            echanges_totaux: 0,
            heures_simulees_cumul: 0.0,
            bedau_nouv_total: 0,
            parcelles: PlaneteParcelles::default(),
            hof: HallOfFame::default(),
            jetons: RegistreJetons::default(),
            modifie_depuis_sauvegarde: false,
        };
        if let Some(ref dir) = etat.cfg.etat_dir {
            if let Some(inst) =
                charger_json_optionnel::<InstantanePersistanceRelais>(&dir.join("etat-relais.json"))
            {
                etat.echanges_totaux = inst.echanges_totaux;
                etat.heures_simulees_cumul = inst.heures_simulees_cumul;
                etat.bedau_nouv_total = inst.bedau_nouv_total;
                etat.file = inst.file.into_iter().collect();
                etat.noeuds = inst.noeuds;
            }
            if let Some(p) =
                charger_json_optionnel::<PlaneteParcelles>(&dir.join("parcelles-96.json"))
            {
                etat.parcelles = p;
            }
            if let Some(h) = charger_json_optionnel::<HallOfFame>(&dir.join("hall-of-fame.json")) {
                etat.hof = h;
            }
            if let Some(j) = charger_json_optionnel::<RegistreJetons>(&dir.join("jetons.json")) {
                etat.jetons = j;
            }
        }
        if let Some(ref jeton_admin) = etat.cfg.jeton_admin {
            let _ = etat.jetons.enregistrer_jeton_fixe("admin", jeton_admin);
        }
        etat
    }

    fn persister_si_besoin(&mut self, forcer: bool) {
        if !forcer && !self.modifie_depuis_sauvegarde {
            return;
        }
        let Some(ref dir) = self.cfg.etat_dir else {
            return;
        };
        let inst = InstantanePersistanceRelais {
            version_protocole: VERSION_PROTOCOLE_GRILLE,
            echanges_totaux: self.echanges_totaux,
            heures_simulees_cumul: self.heures_simulees_cumul,
            bedau_nouv_total: self.bedau_nouv_total,
            file: self.file.iter().cloned().collect(),
            noeuds: self.noeuds.clone(),
        };
        if sauver_persistance(dir, &inst, &self.parcelles, &self.hof, &self.jetons).is_ok() {
            self.modifie_depuis_sauvegarde = false;
        }
    }

    fn maj_bilan(&mut self, mut bilan: BilanNoeud) {
        let maintenant = unix_secs_maintenant();
        bilan.horodatage_unix_s = maintenant;
        let prev = self.noeuds.get(&bilan.noeud_id);
        let delta_h = match prev {
            Some(p) if bilan.temps_s > p.temps_s => (bilan.temps_s - p.temps_s) / 3600.0,
            None => bilan.temps_s / 3600.0,
            _ => 0.0,
        };
        let delta_bedau = match prev {
            Some(p) if bilan.bedau_nouv_cumul > p.bedau_nouv_cumul => {
                bilan.bedau_nouv_cumul - p.bedau_nouv_cumul
            }
            None => bilan.bedau_nouv_cumul,
            _ => 0,
        };
        self.heures_simulees_cumul += delta_h.max(0.0);
        self.bedau_nouv_total += delta_bedau;
        self.parcelles.rafraichir_noeud(&bilan.noeud_id, maintenant);
        self.noeuds.insert(bilan.noeud_id.clone(), bilan);
        self.modifie_depuis_sauvegarde = true;
    }

    fn enregistrer_poussee(
        &mut self,
        paquet: PaquetMigrants,
        jeton: Option<&str>,
    ) -> ReponsePoussee {
        let energie_ok = paquet.bilan.as_ref().is_none_or(|b| b.energie_exacte);
        if let Some(bilan) = paquet.bilan {
            self.maj_bilan(bilan);
        }
        let quota = if self.cfg.mode_public {
            jeton
                .and_then(|j| self.jetons.verifier_jeton(j))
                .map_or(2, |info| quota_migrants_par_reputation(info.reputation))
        } else {
            usize::MAX
        };
        let mut acceptes = 0usize;
        let mut refuses = 0usize;
        let profil_paquet = paquet.profil.clone();
        for mut m in paquet.migrants {
            if m.profil.is_none() {
                m.profil = profil_paquet.clone();
            }
            if acceptes < quota && valider_migrant_public(&m).is_ok() {
                if self.file.len() >= self.cfg.capacite_file.max(16) {
                    self.file.pop_front();
                }
                self.file.push_back(m);
                acceptes += 1;
            } else {
                refuses += 1;
            }
        }
        if let Some(j) = jeton {
            self.jetons.crediter_cycle(j, energie_ok, acceptes as u64);
        }
        self.echanges_totaux += acceptes as u64;
        self.modifie_depuis_sauvegarde = true;
        ReponsePoussee {
            acceptes,
            refuses,
            en_file: self.file.len(),
        }
    }

    fn traiter_tirage(&mut self, req: RequeteTirage) -> ReponseTirage {
        if let Some(bilan) = req.bilan {
            self.maj_bilan(bilan);
        }
        let mut tires = Vec::with_capacity(req.max_migrants);
        let mut conserves = VecDeque::with_capacity(self.file.len());
        while let Some(m) = self.file.pop_front() {
            let compatible_profil = match (req.profil.as_deref(), m.profil.as_deref()) {
                (Some(dem), Some(src)) => dem == src,
                _ => true,
            };
            if tires.len() < req.max_migrants && m.noeud_source != req.noeud_id && compatible_profil
            {
                tires.push(m);
            } else {
                conserves.push_back(m);
            }
        }
        self.file = conserves;
        if !tires.is_empty() {
            self.modifie_depuis_sauvegarde = true;
        }
        ReponseTirage {
            migrants: tires,
            noeuds_actifs: self.noeuds.len(),
        }
    }

    fn etat_public(&self) -> EtatRelais {
        EtatRelais {
            version: VERSION_PROTOCOLE_GRILLE,
            profil_grille: self.profil_grille.clone(),
            migrants_en_file: self.file.len(),
            echanges_totaux: self.echanges_totaux,
            noeuds: self.noeuds.values().cloned().collect(),
        }
    }

    fn tableau_de_bord(&mut self) -> TableauDeBordPublic {
        let maintenant = unix_secs_maintenant();
        self.parcelles.purger_expirees(maintenant);
        let (record_ig, palier, nom_pal, radar) = match self.hof.champion_mondial() {
            Some(c) => (c.ig_total, c.palier_atteint, c.nom_palier.clone(), c.radar),
            None => (0, 0, nom_palier(0).to_string(), RadarSixAxes::default()),
        };
        TableauDeBordPublic {
            version_protocole: VERSION_PROTOCOLE_GRILLE,
            version_moteur: env!("CARGO_PKG_VERSION").to_string(),
            profil_grille: self.profil_grille.clone(),
            mode_public: self.cfg.mode_public,
            record_ig_mondial: record_ig,
            palier_mondial: palier,
            nom_palier_mondial: nom_pal,
            radar_champion: radar,
            noeuds_actifs: self.noeuds.len(),
            parcelles_actives: self.parcelles.nombre_actives(maintenant),
            parcelles_totales: NB_PARCELLES_PLANETE,
            migrants_en_file: self.file.len(),
            echanges_totaux: self.echanges_totaux,
            heures_simulees_totales: self.heures_simulees_cumul,
            bedau_innovations_totales: self.bedau_nouv_total,
            records_verifies: self.hof.records_verifies,
            records_rejetes: self.hof.records_rejetes,
            hall_of_fame: self.hof.entrees.clone(),
            parcelles: self.parcelles.parcelles.clone(),
            noeuds: self.noeuds.values().cloned().collect(),
        }
    }
}

/// Tâche envoyée au worker dédié à la re-vérification indépendante des records.
struct TacheVerifRecord {
    cert: CertificatRecord,
    cfg: ConfigServeurRelais,
    reponse: mpsc::SyncSender<Result<RapportScoreIg, String>>,
}

/// Poignée d'un serveur relais HTTP+JSON lancé en arrière-plan (tests ou CLI).
pub struct ServeurRelaisHandle {
    pub adresse: SocketAddr,
    arret: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    threads_workers: Vec<JoinHandle<()>>,
    thread_verif: Option<JoinHandle<()>>,
}

impl ServeurRelaisHandle {
    /// Demande l'arrêt propre du serveur relais (avec sauvegarde atomique finale).
    pub fn arreter(&mut self) {
        self.arret.store(true, Ordering::SeqCst);
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
        for w in self.threads_workers.drain(..) {
            let _ = w.join();
        }
        if let Some(h) = self.thread_verif.take() {
            let _ = h.join();
        }
    }
}

impl Drop for ServeurRelaisHandle {
    fn drop(&mut self) {
        self.arreter();
    }
}

/// Démarre le serveur relais en mode standard (utilisé par les tests).
#[cfg(test)]
pub fn demarrer_serveur_relais(
    ecoute: &str,
    capacite_file: usize,
    arret: Arc<AtomicBool>,
) -> Result<ServeurRelaisHandle, String> {
    let cfg = ConfigServeurRelais {
        capacite_file,
        ..ConfigServeurRelais::default()
    };
    demarrer_serveur_relais_avec_config(ecoute, cfg, arret)
}

/// Démarre le serveur relais v2 avec toutes les options de sécurité et persistance.
pub fn demarrer_serveur_relais_avec_config(
    ecoute: &str,
    cfg: ConfigServeurRelais,
    arret: Arc<AtomicBool>,
) -> Result<ServeurRelaisHandle, String> {
    let listener = TcpListener::bind(ecoute)
        .map_err(|e| format!("impossible d'écouter sur « {ecoute} » : {e}"))?;
    let adresse = listener
        .local_addr()
        .map_err(|e| format!("adresse locale indisponible : {e}"))?;
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("impossible de passer en mode non-bloquant : {e}"))?;

    let etat = Arc::new(Mutex::new(EtatInterneRelais::nouveau(cfg)));
    let cors_accept = etat.lock().unwrap().cfg.cors_origine.clone();
    let arret_fil = Arc::clone(&arret);

    // Worker dédié et borné pour les re-vérifications coûteuses de `POST /soumettre-record`.
    let (tx_verif, rx_verif) = mpsc::sync_channel::<TacheVerifRecord>(CAPACITE_FILE_VERIF_RECORD);
    let thread_verif = thread::spawn(move || {
        while let Ok(tache) = rx_verif.recv() {
            let verif = (|| -> Result<RapportScoreIg, String> {
                let arch = charger_config_archipel(&tache.cfg.config_verif)?;
                let etalon = lire_genome(&tache.cfg.etalon_verif)?;
                let pred = lire_genome(&tache.cfg.predateur_verif)?;
                evaluer_score_genome(
                    &tache.cert.genome,
                    &arch,
                    &tache.cfg.config_verif,
                    &etalon,
                    &pred,
                    tache.cfg.duree_playback_verif,
                    tache.cfg.duree_fuite_verif,
                    tache.cfg.graines_fuite_verif,
                    &format!("{}:{}", tache.cert.pseudo, tache.cert.noeud_id),
                )
            })();
            let _ = tache.reponse.send(verif);
        }
    });

    // Pool fixe de workers HTTP alimenté par un canal borné (protection anti-Slowloris).
    let (tx_http, rx_http) = mpsc::sync_channel::<(TcpStream, SocketAddr)>(CAPACITE_FILE_HTTP);
    let rx_http = Arc::new(Mutex::new(rx_http));
    let mut threads_workers = Vec::with_capacity(NB_WORKERS_HTTP);
    for _ in 0..NB_WORKERS_HTTP {
        let rx_w = Arc::clone(&rx_http);
        let etat_w = Arc::clone(&etat);
        let tx_verif_w = tx_verif.clone();
        threads_workers.push(thread::spawn(move || {
            loop {
                let tache = {
                    let g = rx_w.lock().unwrap();
                    g.recv()
                };
                let Ok((mut flux, peer)) = tache else {
                    break;
                };
                let _ = flux.set_nonblocking(false);
                let _ = flux.set_read_timeout(Some(Duration::from_secs(10)));
                let _ = flux.set_write_timeout(Some(Duration::from_secs(10)));
                let _ = gerer_connexion_http(&mut flux, peer.ip(), &etat_w, &tx_verif_w);
            }
        }));
    }
    drop(tx_verif);

    let thread = thread::spawn(move || {
        let mut derniere_sauvegarde = Instant::now();
        while !arret_fil.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((flux, peer)) => {
                    if let Err(mpsc::TrySendError::Full((mut flux_sature, _))) =
                        tx_http.try_send((flux, peer))
                    {
                        let _ = flux_sature.set_nonblocking(false);
                        let _ = flux_sature.set_write_timeout(Some(Duration::from_secs(2)));
                        let _ = ecrire_reponse_http(
                            &mut flux_sature,
                            "503 Service Unavailable",
                            CONTENT_TYPE_JSON,
                            &cors_accept,
                            br#"{"erreur":"relais temporairement sature, reessayer plus tard"}"#,
                        );
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(_) => {
                    thread::sleep(Duration::from_millis(25));
                }
            }
            if derniere_sauvegarde.elapsed() >= Duration::from_secs(15) {
                etat.lock().unwrap().persister_si_besoin(false);
                derniere_sauvegarde = Instant::now();
            }
        }
        drop(tx_http);
        etat.lock().unwrap().persister_si_besoin(true);
    });

    Ok(ServeurRelaisHandle {
        adresse,
        arret,
        thread: Some(thread),
        threads_workers,
        thread_verif: Some(thread_verif),
    })
}

struct RequeteHttp {
    methode: String,
    chemin: String,
    bearer: Option<String>,
    xff: Option<String>,
    corps: Vec<u8>,
}

fn lire_requete_http(flux: &mut TcpStream) -> Result<RequeteHttp, String> {
    let mut tampon = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    let mut fin_entetes = None;

    while fin_entetes.is_none() {
        let n = flux
            .read(&mut chunk)
            .map_err(|e| format!("lecture requête HTTP : {e}"))?;
        if n == 0 {
            return Err("connexion fermée avant la fin des en-têtes".to_string());
        }
        tampon.extend_from_slice(&chunk[..n]);
        if tampon.len() > 64 * 1024 {
            return Err("en-têtes HTTP trop volumineux".to_string());
        }
        fin_entetes = tampon.windows(4).position(|w| w == b"\r\n\r\n");
    }

    let pos = fin_entetes.unwrap();
    let entetes_str =
        std::str::from_utf8(&tampon[..pos]).map_err(|_| "en-têtes HTTP non UTF-8".to_string())?;
    let mut lignes = entetes_str.lines();
    let premiere = lignes
        .next()
        .ok_or_else(|| "requête HTTP vide".to_string())?;
    let mut morceaux = premiere.split_whitespace();
    let methode = morceaux
        .next()
        .ok_or_else(|| "méthode HTTP absente".to_string())?
        .to_string();
    let chemin = morceaux
        .next()
        .ok_or_else(|| "chemin HTTP absent".to_string())?
        .to_string();

    let mut content_length = 0usize;
    let mut bearer = None;
    let mut xff = None;
    for ligne in lignes {
        if let Some((cle, val)) = ligne.split_once(':') {
            let cle_t = cle.trim();
            let val_t = val.trim();
            if cle_t.eq_ignore_ascii_case("content-length") {
                content_length = val_t
                    .parse::<usize>()
                    .map_err(|_| "Content-Length invalide".to_string())?;
            } else if cle_t.eq_ignore_ascii_case("authorization")
                && let Some(tok) = val_t.strip_prefix("Bearer ")
            {
                bearer = Some(tok.trim().to_string());
            } else if cle_t.eq_ignore_ascii_case("x-forwarded-for")
                && let Some(premiere_ip) = val_t.split(',').next().map(str::trim)
                && !premiere_ip.is_empty()
            {
                xff = Some(premiere_ip.to_string());
            }
        }
    }
    if content_length > MAX_TAILLE_CORPS_HTTP {
        return Err(format!(
            "corps HTTP trop grand ({content_length} > {MAX_TAILLE_CORPS_HTTP})"
        ));
    }

    let mut corps = tampon[pos + 4..].to_vec();
    while corps.len() < content_length {
        let restant = content_length - corps.len();
        let a_lire = restant.min(chunk.len());
        let n = flux
            .read(&mut chunk[..a_lire])
            .map_err(|e| format!("lecture corps HTTP : {e}"))?;
        if n == 0 {
            break;
        }
        corps.extend_from_slice(&chunk[..n]);
    }
    corps.truncate(content_length);
    Ok(RequeteHttp {
        methode,
        chemin,
        bearer,
        xff,
        corps,
    })
}

fn ecrire_reponse_http(
    flux: &mut TcpStream,
    statut: &str,
    content_type: &str,
    cors_origine: &str,
    corps: &[u8],
) -> std::io::Result<()> {
    let vary = if cors_origine == "*" {
        ""
    } else {
        "Vary: Origin\r\n"
    };
    let entete = format!(
        "HTTP/1.1 {statut}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: {cors_origine}\r\n{vary}Access-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type, Authorization\r\nConnection: close\r\n\r\n",
        corps.len()
    );
    flux.write_all(entete.as_bytes())?;
    flux.write_all(corps)?;
    flux.flush()
}

fn verifier_auth_si_public(
    etat: &EtatInterneRelais,
    bearer: Option<&str>,
) -> Result<Option<String>, &'static str> {
    if !etat.cfg.mode_public {
        return Ok(bearer.map(str::to_string));
    }
    let Some(tok) = bearer else {
        return Err("jeton d'authentification Bearer requis (POST /inscrire)");
    };
    if etat.jetons.verifier_jeton(tok).is_some() {
        Ok(Some(tok.to_string()))
    } else {
        Err("jeton Bearer invalide ou révoqué")
    }
}

fn gerer_connexion_http(
    flux: &mut TcpStream,
    peer_ip: IpAddr,
    etat: &Arc<Mutex<EtatInterneRelais>>,
    tx_verif: &mpsc::SyncSender<TacheVerifRecord>,
) -> Result<(), String> {
    let cors = etat.lock().unwrap().cfg.cors_origine.clone();
    let req = match lire_requete_http(flux) {
        Ok(v) => v,
        Err(e) => {
            let _ = ecrire_reponse_http(
                flux,
                "400 Bad Request",
                "text/plain; charset=utf-8",
                &cors,
                e.as_bytes(),
            );
            return Err(e);
        }
    };

    // Rate-limiting par jeton (ou IP à défaut ; `X-Forwarded-For` est accepté
    // uniquement quand la connexion vient d'un reverse-proxy en loopback).
    let ip_client = if peer_ip.is_loopback() {
        req.xff.clone().unwrap_or_else(|| peer_ip.to_string())
    } else {
        peer_ip.to_string()
    };
    {
        let mut g = etat.lock().unwrap();
        let cle = req.bearer.as_deref().unwrap_or(&ip_client).to_string();
        if !g.limiteur.autoriser(&cle, unix_secs_maintenant()) {
            let _ = ecrire_reponse_http(
                flux,
                "429 Too Many Requests",
                CONTENT_TYPE_JSON,
                &cors,
                br#"{"erreur":"quota de requetes depasse, reessayer dans quelques secondes"}"#,
            );
            return Ok(());
        }
    }

    let chemin = req.chemin.split('?').next().unwrap_or(&req.chemin);

    if req.methode == "OPTIONS" {
        let _ = ecrire_reponse_http(
            flux,
            "204 No Content",
            "text/plain; charset=utf-8",
            &cors,
            b"",
        );
        return Ok(());
    }

    if req.methode == "GET"
        && chemin.starts_with("/api/records/")
        && chemin.ends_with("/genome.json")
    {
        let milieu = &chemin["/api/records/".len()..chemin.len() - "/genome.json".len()];
        if let Ok(id) = milieu.parse::<u64>() {
            let dir_opt = etat.lock().unwrap().cfg.etat_dir.clone();
            if let Some(dir) = dir_opt {
                let p = chemin_genome_record(&dir, id);
                if let Ok(bytes) = fs::read(&p) {
                    let _ = ecrire_reponse_http(flux, "200 OK", CONTENT_TYPE_JSON, &cors, &bytes);
                    return Ok(());
                }
            }
        }
        let _ = ecrire_reponse_http(
            flux,
            "404 Not Found",
            CONTENT_TYPE_JSON,
            &cors,
            br#"{"erreur":"genome de record introuvable"}"#,
        );
        return Ok(());
    }

    match (req.methode.as_str(), chemin) {
        ("GET", "/") => {
            let tb = etat.lock().unwrap().tableau_de_bord();
            let html = page_html_tableau_de_bord(&tb);
            let _ = ecrire_reponse_http(
                flux,
                "200 OK",
                "text/html; charset=utf-8",
                &cors,
                html.as_bytes(),
            );
        }
        ("GET", "/sante") => {
            let tb = etat.lock().unwrap().tableau_de_bord();
            let corps = format!(
                "{{\"ok\":true,\"version\":{},\"profil\":\"{}\",\"moteur\":\"{}\",\"public\":{},\"noeuds\":{},\"parcelles_actives\":{},\"migrants_en_file\":{},\"echanges_totaux\":{},\"record_ig\":{}}}",
                tb.version_protocole,
                tb.profil_grille,
                tb.version_moteur,
                tb.mode_public,
                tb.noeuds_actifs,
                tb.parcelles_actives,
                tb.migrants_en_file,
                tb.echanges_totaux,
                tb.record_ig_mondial
            );
            let _ = ecrire_reponse_http(flux, "200 OK", CONTENT_TYPE_JSON, &cors, corps.as_bytes());
        }
        ("GET", "/etat") => {
            let snap = etat.lock().unwrap().etat_public();
            let json = serde_json::to_vec_pretty(&snap).unwrap_or_default();
            let _ = ecrire_reponse_http(flux, "200 OK", CONTENT_TYPE_JSON, &cors, &json);
        }
        ("GET", "/api/tableau-de-bord") => {
            let tb = etat.lock().unwrap().tableau_de_bord();
            let json = serde_json::to_vec_pretty(&tb).unwrap_or_default();
            let _ = ecrire_reponse_http(flux, "200 OK", CONTENT_TYPE_JSON, &cors, &json);
        }
        ("GET", "/api/hall-of-fame") => {
            let hof = etat.lock().unwrap().hof.clone();
            let json = serde_json::to_vec_pretty(&hof).unwrap_or_default();
            let _ = ecrire_reponse_http(flux, "200 OK", CONTENT_TYPE_JSON, &cors, &json);
        }
        ("POST", "/inscrire") => match serde_json::from_slice::<RequeteInscription>(&req.corps) {
            Ok(dem) => {
                let mut g = etat.lock().unwrap();
                match g.jetons.inscrire(&dem.pseudo) {
                    Ok((pseudo, jeton)) => {
                        g.modifie_depuis_sauvegarde = true;
                        g.persister_si_besoin(true);
                        let rep = ReponseInscription { pseudo, jeton };
                        let json = serde_json::to_vec(&rep).unwrap_or_default();
                        let _ =
                            ecrire_reponse_http(flux, "200 OK", CONTENT_TYPE_JSON, &cors, &json);
                    }
                    Err(e) => {
                        let statut = if e.contains(ERREUR_PLAFOND_JETONS) {
                            "503 Service Unavailable"
                        } else {
                            "400 Bad Request"
                        };
                        let msg = format!("{{\"erreur\":\"{e}\"}}");
                        let _ = ecrire_reponse_http(
                            flux,
                            statut,
                            CONTENT_TYPE_JSON,
                            &cors,
                            msg.as_bytes(),
                        );
                    }
                }
            }
            Err(e) => {
                let msg = format!("{{\"erreur\":\"JSON RequeteInscription invalide : {e}\"}}");
                let _ = ecrire_reponse_http(
                    flux,
                    "400 Bad Request",
                    CONTENT_TYPE_JSON,
                    &cors,
                    msg.as_bytes(),
                );
            }
        },
        ("POST", "/jeton/renouveler") => {
            let Some(tok) = req.bearer.as_deref() else {
                let _ = ecrire_reponse_http(
                    flux,
                    "401 Unauthorized",
                    CONTENT_TYPE_JSON,
                    &cors,
                    br#"{"erreur":"jeton Bearer requis pour la rotation"}"#,
                );
                return Ok(());
            };
            let mut g = etat.lock().unwrap();
            match g.jetons.renouveler_jeton(tok) {
                Ok((pseudo, jeton)) => {
                    g.modifie_depuis_sauvegarde = true;
                    g.persister_si_besoin(true);
                    let rep = ReponseInscription { pseudo, jeton };
                    let json = serde_json::to_vec(&rep).unwrap_or_default();
                    let _ = ecrire_reponse_http(flux, "200 OK", CONTENT_TYPE_JSON, &cors, &json);
                }
                Err(e) => {
                    let msg = format!("{{\"erreur\":\"{e}\"}}");
                    let _ = ecrire_reponse_http(
                        flux,
                        "401 Unauthorized",
                        CONTENT_TYPE_JSON,
                        &cors,
                        msg.as_bytes(),
                    );
                }
            }
        }
        ("POST", "/jeton/revoquer") => {
            let Some(tok) = req.bearer.as_deref() else {
                let _ = ecrire_reponse_http(
                    flux,
                    "401 Unauthorized",
                    CONTENT_TYPE_JSON,
                    &cors,
                    br#"{"erreur":"jeton d'administration Bearer requis"}"#,
                );
                return Ok(());
            };
            let dem = match serde_json::from_slice::<RequeteRevocation>(&req.corps) {
                Ok(v) => v,
                Err(e) => {
                    let msg = format!("{{\"erreur\":\"JSON RequeteRevocation invalide : {e}\"}}");
                    let _ = ecrire_reponse_http(
                        flux,
                        "400 Bad Request",
                        CONTENT_TYPE_JSON,
                        &cors,
                        msg.as_bytes(),
                    );
                    return Ok(());
                }
            };
            let mut g = etat.lock().unwrap();
            if g.jetons.verifier_jeton(tok).is_none() {
                let _ = ecrire_reponse_http(
                    flux,
                    "401 Unauthorized",
                    CONTENT_TYPE_JSON,
                    &cors,
                    br#"{"erreur":"jeton Bearer invalide ou revoque"}"#,
                );
                return Ok(());
            }
            if !g.jetons.est_admin(tok) {
                let _ = ecrire_reponse_http(
                    flux,
                    "403 Forbidden",
                    CONTENT_TYPE_JSON,
                    &cors,
                    br#"{"erreur":"droits administrateur requis pour revoquer un jeton"}"#,
                );
                return Ok(());
            }
            let mut revoques = 0usize;
            if let Some(ref j) = dem.jeton
                && g.jetons.revoquer_jeton(j)
            {
                revoques += 1;
            }
            if let Some(ref h) = dem.hash_jeton
                && g.jetons.revoquer_par_hash(h)
            {
                revoques += 1;
            }
            if let Some(ref pseudo) = dem.pseudo {
                revoques += g.jetons.revoquer_pseudo(pseudo);
            }
            if revoques > 0 {
                g.modifie_depuis_sauvegarde = true;
                g.persister_si_besoin(true);
            }
            let json = serde_json::to_vec(&ReponseRevocation { revoques }).unwrap_or_default();
            let _ = ecrire_reponse_http(flux, "200 OK", CONTENT_TYPE_JSON, &cors, &json);
        }
        ("POST", "/parcelle") => match serde_json::from_slice::<RequeteParcelle>(&req.corps) {
            Ok(dem) => {
                if dem.version != VERSION_PROTOCOLE_GRILLE {
                    let msg = format!(
                        "{{\"erreur\":\"protocole v{} obsolete, version requise : v{VERSION_PROTOCOLE_GRILLE}\"}}",
                        dem.version
                    );
                    let _ = ecrire_reponse_http(
                        flux,
                        "426 Upgrade Required",
                        CONTENT_TYPE_JSON,
                        &cors,
                        msg.as_bytes(),
                    );
                    return Ok(());
                }
                let mut g = etat.lock().unwrap();
                if let Err(err_auth) = verifier_auth_si_public(&g, req.bearer.as_deref()) {
                    let msg = format!("{{\"erreur\":\"{err_auth}\"}}");
                    let _ = ecrire_reponse_http(
                        flux,
                        "401 Unauthorized",
                        CONTENT_TYPE_JSON,
                        &cors,
                        msg.as_bytes(),
                    );
                    return Ok(());
                }
                let parc = g
                    .parcelles
                    .assigner(&dem.noeud_id, &dem.pseudo, unix_secs_maintenant());
                g.modifie_depuis_sauvegarde = true;
                g.persister_si_besoin(true);
                let json = serde_json::to_vec(&parc).unwrap_or_default();
                let _ = ecrire_reponse_http(flux, "200 OK", CONTENT_TYPE_JSON, &cors, &json);
            }
            Err(e) => {
                let msg = format!("{{\"erreur\":\"JSON RequeteParcelle invalide : {e}\"}}");
                let _ = ecrire_reponse_http(
                    flux,
                    "400 Bad Request",
                    CONTENT_TYPE_JSON,
                    &cors,
                    msg.as_bytes(),
                );
            }
        },
        ("POST", "/migrants") => match serde_json::from_slice::<PaquetMigrants>(&req.corps) {
            Ok(paquet) => {
                if paquet.version != VERSION_PROTOCOLE_GRILLE {
                    let msg = format!(
                        "{{\"erreur\":\"protocole v{} obsolete, version requise : v{VERSION_PROTOCOLE_GRILLE}\"}}",
                        paquet.version
                    );
                    let _ = ecrire_reponse_http(
                        flux,
                        "426 Upgrade Required",
                        CONTENT_TYPE_JSON,
                        &cors,
                        msg.as_bytes(),
                    );
                    return Ok(());
                }
                let mut g = etat.lock().unwrap();
                let tok = match verifier_auth_si_public(&g, req.bearer.as_deref()) {
                    Ok(t) => t,
                    Err(err_auth) => {
                        let msg = format!("{{\"erreur\":\"{err_auth}\"}}");
                        let _ = ecrire_reponse_http(
                            flux,
                            "401 Unauthorized",
                            CONTENT_TYPE_JSON,
                            &cors,
                            msg.as_bytes(),
                        );
                        return Ok(());
                    }
                };
                if g.cfg.mode_public
                    && let Some(ref p) = paquet.profil
                    && p != &g.profil_grille
                {
                    let msg = format!(
                        "{{\"erreur\":\"profil incompatible : recu '{p}', relais en '{}'\"}}",
                        g.profil_grille
                    );
                    let _ = ecrire_reponse_http(
                        flux,
                        "409 Conflict",
                        CONTENT_TYPE_JSON,
                        &cors,
                        msg.as_bytes(),
                    );
                    return Ok(());
                }
                let rep = g.enregistrer_poussee(paquet, tok.as_deref());
                let json = serde_json::to_vec(&rep).unwrap_or_default();
                let _ = ecrire_reponse_http(flux, "200 OK", CONTENT_TYPE_JSON, &cors, &json);
            }
            Err(e) => {
                let msg = format!("{{\"erreur\":\"JSON PaquetMigrants invalide : {e}\"}}");
                let _ = ecrire_reponse_http(
                    flux,
                    "400 Bad Request",
                    CONTENT_TYPE_JSON,
                    &cors,
                    msg.as_bytes(),
                );
            }
        },
        ("POST", "/tirer") => match serde_json::from_slice::<RequeteTirage>(&req.corps) {
            Ok(dem) => {
                if dem.version != VERSION_PROTOCOLE_GRILLE {
                    let msg = format!(
                        "{{\"erreur\":\"protocole v{} obsolete, version requise : v{VERSION_PROTOCOLE_GRILLE}\"}}",
                        dem.version
                    );
                    let _ = ecrire_reponse_http(
                        flux,
                        "426 Upgrade Required",
                        CONTENT_TYPE_JSON,
                        &cors,
                        msg.as_bytes(),
                    );
                    return Ok(());
                }
                let mut g = etat.lock().unwrap();
                if let Err(err_auth) = verifier_auth_si_public(&g, req.bearer.as_deref()) {
                    let msg = format!("{{\"erreur\":\"{err_auth}\"}}");
                    let _ = ecrire_reponse_http(
                        flux,
                        "401 Unauthorized",
                        CONTENT_TYPE_JSON,
                        &cors,
                        msg.as_bytes(),
                    );
                    return Ok(());
                }
                let rep = g.traiter_tirage(dem);
                let json = serde_json::to_vec(&rep).unwrap_or_default();
                let _ = ecrire_reponse_http(flux, "200 OK", CONTENT_TYPE_JSON, &cors, &json);
            }
            Err(e) => {
                let msg = format!("{{\"erreur\":\"JSON RequeteTirage invalide : {e}\"}}");
                let _ = ecrire_reponse_http(
                    flux,
                    "400 Bad Request",
                    CONTENT_TYPE_JSON,
                    &cors,
                    msg.as_bytes(),
                );
            }
        },
        ("POST", "/soumettre-record") => {
            match serde_json::from_slice::<CertificatRecord>(&req.corps) {
                Ok(cert) => {
                    let cfg_verif = {
                        let mut g = etat.lock().unwrap();
                        if let Err(err_auth) = verifier_auth_si_public(&g, req.bearer.as_deref()) {
                            let msg = format!("{{\"erreur\":\"{err_auth}\"}}");
                            let _ = ecrire_reponse_http(
                                flux,
                                "401 Unauthorized",
                                CONTENT_TYPE_JSON,
                                &cors,
                                msg.as_bytes(),
                            );
                            return Ok(());
                        }
                        if let Some(ref p) = cert.profil
                            && p != &g.profil_grille
                        {
                            let msg = format!(
                                "{{\"erreur\":\"profil incompatible : recu '{p}', relais en '{}'\"}}",
                                g.profil_grille
                            );
                            let _ = ecrire_reponse_http(
                                flux,
                                "409 Conflict",
                                CONTENT_TYPE_JSON,
                                &cors,
                                msg.as_bytes(),
                            );
                            return Ok(());
                        }
                        if let Err(err_cert) = prevalider_certificat(&cert) {
                            g.hof.records_rejetes += 1;
                            g.modifie_depuis_sauvegarde = true;
                            let msg = format!("{{\"erreur\":\"{err_cert}\"}}");
                            let _ = ecrire_reponse_http(
                                flux,
                                "400 Bad Request",
                                CONTENT_TYPE_JSON,
                                &cors,
                                msg.as_bytes(),
                            );
                            return Ok(());
                        }
                        g.cfg.clone()
                    };

                    // Re-vérification indépendante et déterministe sur le worker dédié et borné.
                    let (tx_rep, rx_rep) = mpsc::sync_channel(1);
                    let tache = TacheVerifRecord {
                        cert: cert.clone(),
                        cfg: cfg_verif,
                        reponse: tx_rep,
                    };
                    if tx_verif.try_send(tache).is_err() {
                        let _ = ecrire_reponse_http(
                            flux,
                            "503 Service Unavailable",
                            CONTENT_TYPE_JSON,
                            &cors,
                            br#"{"erreur":"verification de record temporairement saturee, reessayer plus tard"}"#,
                        );
                        return Ok(());
                    }
                    let verif = rx_rep
                        .recv()
                        .unwrap_or_else(|_| Err("worker de verification indisponible".to_string()));

                    match verif {
                        Ok(rapport) => {
                            let mut g = etat.lock().unwrap();
                            let dir_rec = g.cfg.etat_dir.as_ref().map(|d| d.join("records"));
                            let entree =
                                g.hof
                                    .enregistrer_verifie(&cert, &rapport, dir_rec.as_deref());
                            g.modifie_depuis_sauvegarde = true;
                            g.persister_si_besoin(true);
                            let rep = ReponseSoumissionRecord {
                                statut: "verifie".to_string(),
                                ig_verifie: rapport.ig_total,
                                palier_atteint: rapport.palier_atteint,
                                nom_palier: rapport.nom_palier,
                                entree,
                            };
                            let json = serde_json::to_vec(&rep).unwrap_or_default();
                            let _ = ecrire_reponse_http(
                                flux,
                                "200 OK",
                                CONTENT_TYPE_JSON,
                                &cors,
                                &json,
                            );
                        }
                        Err(e) => {
                            let mut g = etat.lock().unwrap();
                            g.hof.records_rejetes += 1;
                            let msg = format!("{{\"erreur\":\"verification echouee : {e}\"}}");
                            let _ = ecrire_reponse_http(
                                flux,
                                "400 Bad Request",
                                CONTENT_TYPE_JSON,
                                &cors,
                                msg.as_bytes(),
                            );
                        }
                    }
                }
                Err(e) => {
                    let msg = format!("{{\"erreur\":\"JSON CertificatRecord invalide : {e}\"}}");
                    let _ = ecrire_reponse_http(
                        flux,
                        "400 Bad Request",
                        CONTENT_TYPE_JSON,
                        &cors,
                        msg.as_bytes(),
                    );
                }
            }
        }
        _ => {
            let _ = ecrire_reponse_http(
                flux,
                "404 Not Found",
                CONTENT_TYPE_JSON,
                &cors,
                br#"{"erreur":"route inconnue"}"#,
            );
        }
    }
    Ok(())
}

// ============================================================================
// 2. Transports abstraits : Client HTTP/HTTPS (`ureq`) & Dossier partagé
// ============================================================================

/// Abstraction de transport entre un nœud worker et la Grille.
pub trait TransportGrille {
    /// Pousse un paquet de migrants (et le bilan courant du nœud).
    fn pousser(&mut self, paquet: &PaquetMigrants) -> Result<usize, String>;
    /// Tire jusqu'à `max_migrants` migrants provenant d'autres nœuds.
    fn tirer(
        &mut self,
        noeud_id: &str,
        max_migrants: usize,
        bilan: Option<&BilanNoeud>,
    ) -> Result<Vec<MigrantGrille>, String>;
}

/// Client HTTP/HTTPS + JSON natif (via `ureq` + `rustls`, zéro dépendance OpenSSL).
pub struct TransportHttp {
    base_url: String,
    jeton: Option<String>,
    profil: Option<String>,
    agent: ureq::Agent,
}

impl TransportHttp {
    pub fn nouveau(url: &str) -> Result<Self, String> {
        Self::avec_jeton(url, None)
    }

    pub fn avec_jeton(url: &str, jeton: Option<String>) -> Result<Self, String> {
        let propre = url.trim().trim_end_matches('/');
        if propre.is_empty() {
            return Err("l'URL du relais ne peut pas être vide".to_string());
        }
        let base_url = if propre.starts_with("http://") || propre.starts_with("https://") {
            propre.to_string()
        } else {
            format!("http://{propre}")
        };
        let cfg = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(30)))
            .http_status_as_error(false)
            .build();
        Ok(Self {
            base_url,
            jeton: jeton.filter(|s| !s.trim().is_empty()),
            profil: None,
            agent: cfg.into(),
        })
    }

    pub fn definir_jeton(&mut self, jeton: String) {
        self.jeton = Some(jeton);
    }

    pub fn definir_profil(&mut self, profil: String) {
        self.profil = Some(profil);
    }

    pub fn post_json<Req: Serialize, Resp: for<'de> Deserialize<'de>>(
        &self,
        chemin: &str,
        charge: &Req,
    ) -> Result<Resp, String> {
        let url = format!("{}{chemin}", self.base_url);
        let corps = serde_json::to_vec(charge).map_err(|e| format!("sérialisation JSON : {e}"))?;
        let mut req = self
            .agent
            .post(&url)
            .header("Content-Type", CONTENT_TYPE_JSON);
        if let Some(ref tok) = self.jeton {
            req = req.header("Authorization", &format!("Bearer {tok}"));
        }
        let mut resp = req
            .send(&corps[..])
            .map_err(|e| format!("envoi HTTP vers {url} : {e}"))?;
        let statut = resp.status().as_u16();
        let texte = resp
            .body_mut()
            .read_to_string()
            .map_err(|e| format!("lecture réponse depuis {url} : {e}"))?;
        if statut != 200 {
            return Err(format!("HTTP {statut} sur {chemin} : {texte}"));
        }
        serde_json::from_str(&texte)
            .map_err(|e| format!("réponse JSON invalide sur {chemin} : {e}"))
    }

    pub fn get_json<Resp: for<'de> Deserialize<'de>>(&self, chemin: &str) -> Result<Resp, String> {
        let url = format!("{}{chemin}", self.base_url);
        let mut resp = self
            .agent
            .get(&url)
            .call()
            .map_err(|e| format!("requête GET {url} : {e}"))?;
        let statut = resp.status().as_u16();
        let texte = resp
            .body_mut()
            .read_to_string()
            .map_err(|e| format!("lecture GET {url} : {e}"))?;
        if statut != 200 {
            return Err(format!("HTTP {statut} sur {chemin} : {texte}"));
        }
        serde_json::from_str(&texte).map_err(|e| format!("JSON invalide sur {chemin} : {e}"))
    }

    pub fn inscrire(&self, pseudo: &str) -> Result<ReponseInscription, String> {
        self.post_json(
            "/inscrire",
            &RequeteInscription {
                pseudo: pseudo.to_string(),
            },
        )
    }

    pub fn demander_parcelle(&self, noeud_id: &str, pseudo: &str) -> Result<EtatParcelle, String> {
        self.post_json(
            "/parcelle",
            &RequeteParcelle {
                version: VERSION_PROTOCOLE_GRILLE,
                noeud_id: noeud_id.to_string(),
                pseudo: pseudo.to_string(),
            },
        )
    }

    pub fn soumettre_record(
        &self,
        cert: &CertificatRecord,
    ) -> Result<ReponseSoumissionRecord, String> {
        self.post_json("/soumettre-record", cert)
    }

    pub fn lire_tableau_de_bord(&self) -> Result<TableauDeBordPublic, String> {
        self.get_json("/api/tableau-de-bord")
    }
}

impl TransportGrille for TransportHttp {
    fn pousser(&mut self, paquet: &PaquetMigrants) -> Result<usize, String> {
        let rep: ReponsePoussee = self.post_json("/migrants", paquet)?;
        Ok(rep.acceptes)
    }

    fn tirer(
        &mut self,
        noeud_id: &str,
        max_migrants: usize,
        bilan: Option<&BilanNoeud>,
    ) -> Result<Vec<MigrantGrille>, String> {
        let req = RequeteTirage {
            version: VERSION_PROTOCOLE_GRILLE,
            profil: self.profil.clone(),
            noeud_id: noeud_id.to_string(),
            max_migrants,
            bilan: bilan.cloned(),
        };
        let rep: ReponseTirage = self.post_json("/tirer", &req)?;
        Ok(rep.migrants)
    }
}

/// Transport de repli sans serveur : boîtes aux lettres JSON dans un dossier
/// partagé (NAS, SMB, Syncthing, dossier local), avec écriture atomique.
pub struct TransportDossierPartage {
    racine: PathBuf,
    noeud_id: String,
    sequence_envoi: u64,
    fichiers_vus: BTreeSet<PathBuf>,
    tampon_entrant: VecDeque<MigrantGrille>,
}

impl TransportDossierPartage {
    pub fn nouveau(racine: &Path, noeud_id: &str) -> Result<Self, String> {
        let dir_boite = racine.join("boite").join(noeud_id);
        let dir_statuts = racine.join("statuts");
        fs::create_dir_all(&dir_boite).map_err(|e| {
            format!(
                "impossible de créer la boîte « {} » : {e}",
                dir_boite.display()
            )
        })?;
        fs::create_dir_all(&dir_statuts)
            .map_err(|e| format!("impossible de créer « {} » : {e}", dir_statuts.display()))?;
        Ok(Self {
            racine: racine.to_path_buf(),
            noeud_id: noeud_id.to_string(),
            sequence_envoi: 0,
            fichiers_vus: BTreeSet::new(),
            tampon_entrant: VecDeque::new(),
        })
    }

    fn purger_anciens_paquets(&self) {
        let dir_boite = self.racine.join("boite").join(&self.noeud_id);
        let Ok(entrees) = fs::read_dir(&dir_boite) else {
            return;
        };
        let mut fichiers: Vec<PathBuf> = entrees
            .filter_map(|e| e.ok().map(|x| x.path()))
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("paquet-") && n.ends_with(".json"))
            })
            .collect();
        fichiers.sort();
        if fichiers.len() > MAX_PAQUETS_DOSSIER_PAR_NOEUD {
            let a_supprimer = fichiers.len() - MAX_PAQUETS_DOSSIER_PAR_NOEUD;
            for p in fichiers.into_iter().take(a_supprimer) {
                let _ = fs::remove_file(p);
            }
        }
    }

    fn ecrire_statut(&self, bilan: &BilanNoeud) -> Result<(), String> {
        let chemin = self
            .racine
            .join("statuts")
            .join(format!("{}.json", self.noeud_id));
        ecrire_json_atomique(&chemin, bilan)
    }

    fn scanner_autres_noeuds(&mut self, noeud_id: &str) -> Result<(), String> {
        let dir_boites = self.racine.join("boite");
        let Ok(dossiers) = fs::read_dir(&dir_boites) else {
            return Ok(());
        };
        let mut autres: Vec<PathBuf> = dossiers
            .filter_map(|e| e.ok().map(|x| x.path()))
            .filter(|p| {
                p.is_dir()
                    && p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n != noeud_id)
            })
            .collect();
        autres.sort();

        for dir in autres {
            let Ok(entrees) = fs::read_dir(&dir) else {
                continue;
            };
            let mut fichiers: Vec<PathBuf> = entrees
                .filter_map(|e| e.ok().map(|x| x.path()))
                .filter(|p| {
                    p.file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with("paquet-") && n.ends_with(".json"))
                })
                .collect();
            fichiers.sort();

            for chemin in fichiers {
                if !self.fichiers_vus.insert(chemin.clone()) {
                    continue;
                }
                let Ok(texte) = fs::read_to_string(&chemin) else {
                    continue;
                };
                if let Ok(paquet) = serde_json::from_str::<PaquetMigrants>(&texte) {
                    for m in paquet.migrants {
                        if m.noeud_source != noeud_id && m.creature.valider().is_ok() {
                            self.tampon_entrant.push_back(m);
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

impl TransportGrille for TransportDossierPartage {
    fn pousser(&mut self, paquet: &PaquetMigrants) -> Result<usize, String> {
        self.sequence_envoi += 1;
        let chemin = self
            .racine
            .join("boite")
            .join(&self.noeud_id)
            .join(format!("paquet-{:06}.json", self.sequence_envoi));
        ecrire_json_atomique(&chemin, paquet)?;
        if let Some(ref b) = paquet.bilan {
            self.ecrire_statut(b)?;
        }
        self.purger_anciens_paquets();
        Ok(paquet.migrants.len())
    }

    fn tirer(
        &mut self,
        noeud_id: &str,
        max_migrants: usize,
        bilan: Option<&BilanNoeud>,
    ) -> Result<Vec<MigrantGrille>, String> {
        if let Some(b) = bilan {
            let _ = self.ecrire_statut(b);
        }
        self.scanner_autres_noeuds(noeud_id)?;
        let mut resultat = Vec::with_capacity(max_migrants);
        while resultat.len() < max_migrants {
            let Some(m) = self.tampon_entrant.pop_front() else {
                break;
            };
            resultat.push(m);
        }
        Ok(resultat)
    }
}

// ============================================================================
// 3. Sélection d'émigrants diversifiés & commandes CLI
// ============================================================================

/// Sélectionne jusqu'à `nombre` émigrants diversifiés depuis l'archipel local
/// (en alternant prolifique, complexe, carnivore/omnivore et échantillon varié),
/// sans prélever d'énergie dans les îlots émetteurs.
pub fn selectionner_emigrants(
    archipel: &Archipel,
    noeud_id: &str,
    nombre: usize,
    numero_echange: u64,
) -> Vec<MigrantGrille> {
    if nombre == 0 || archipel.ilots.is_empty() {
        return Vec::new();
    }
    let nb_ilots = archipel.ilots.len();
    let mut deja_pris: BTreeSet<(usize, u64)> = BTreeSet::new();
    let mut migrants = Vec::with_capacity(nombre);

    for k in 0..nombre {
        let idx_ilot = ((numero_echange as usize) + k) % nb_ilots;
        let ilot = &archipel.ilots[idx_ilot];
        let vivantes: Vec<_> = ilot
            .monde
            .creatures()
            .iter()
            .filter(|c| !c.morte && !deja_pris.contains(&(idx_ilot, c.id)))
            .collect();
        if vivantes.is_empty() {
            continue;
        }
        let choisie = match k % 4 {
            // 0 : la plus prolifique (ou la plus riche en énergie).
            0 => vivantes
                .iter()
                .max_by(|a, b| {
                    a.descendants
                        .cmp(&b.descendants)
                        .then_with(|| a.energie.cmp(&b.energie))
                        .then_with(|| b.id.cmp(&a.id))
                })
                .copied(),
            // 1 : le cerveau le plus complexe (câbles actifs + cachés).
            1 => vivantes
                .iter()
                .max_by_key(|c| {
                    (
                        c.genome.nombre_cables_actifs() + 2 * c.genome.neurones_caches.len(),
                        c.descendants,
                    )
                })
                .copied(),
            // 2 : un carnivore ou omnivore s'il en existe, sinon la plus âgée.
            2 => vivantes
                .iter()
                .filter(|c| c.genome.classe() != Classe::Herbivore)
                .max_by_key(|c| (c.proies_tuees, c.descendants, c.energie))
                .or_else(|| vivantes.iter().max_by_key(|c| c.age))
                .copied(),
            // 3 : diversité déterministe dans la population vivante.
            _ => {
                let pos = ((numero_echange as usize).wrapping_mul(31) + k * 7) % vivantes.len();
                Some(vivantes[pos])
            }
        };

        if let Some(c) = choisie {
            deja_pris.insert((idx_ilot, c.id));
            let export = CreatureExportee::depuis_creature(c, ilot.nom.clone());
            if export.valider().is_ok() {
                migrants.push(MigrantGrille {
                    noeud_source: noeud_id.to_string(),
                    ilot_source: ilot.nom.clone(),
                    temps_source_s: ilot.monde.temps_simule(),
                    profil: None,
                    creature: export,
                });
            }
        }
    }
    migrants
}

fn calculer_bilan_noeud(
    noeud_id: &str,
    archipel: &Archipel,
    bedau_tot: u64,
    bedau_nouv_cumul: u64,
    migrants_envoyes: u64,
    migrants_recus: u64,
    migrants_refuses: u64,
) -> BilanNoeud {
    let nb_ilots = archipel.ilots.len().max(1);
    let mut pop = 0u64;
    let mut sum_esp = 0.0f64;
    let mut sum_comp = 0.0f64;
    for ilot in &archipel.ilots {
        let cs = ilot.monde.creatures();
        pop += cs.len() as u64;
        let m = calculer_modes(cs, SEUIL_PERSISTANCE_GEN);
        sum_esp += f64::from(m.nb_especes);
        sum_comp += f64::from(m.complexite_effective);
    }
    BilanNoeud {
        noeud_id: noeud_id.to_string(),
        temps_s: archipel
            .ilots
            .first()
            .map_or(0.0, |i| i.monde.temps_simule()),
        population: pop,
        nb_ilots: archipel.ilots.len(),
        especes_moy: (sum_esp / nb_ilots as f64) as f32,
        complexite_moy: (sum_comp / nb_ilots as f64) as f32,
        bedau_tot,
        bedau_nouv_cumul,
        migrants_envoyes,
        migrants_recus,
        migrants_refuses,
        energie_exacte: archipel.energie_totale_exacte() == archipel.budget_energie_exact(),
        horodatage_unix_s: unix_secs_maintenant(),
    }
}

/// Options de `genofauna-lab grille-relais`.
pub struct OptionsGrilleRelais {
    pub ecoute: String,
    pub capacite_file: usize,
    pub duree_max_s: Option<u64>,
    pub mode_public: bool,
    pub etat_dir: Option<PathBuf>,
    pub max_req_par_min: usize,
    pub jeton_admin: Option<String>,
    pub config_verif: PathBuf,
    pub profil_grille: Option<String>,
    pub cors_origine: String,
    pub etalon_verif: PathBuf,
    pub predateur_verif: PathBuf,
}

/// Exécute la commande `genofauna-lab grille-relais`.
pub fn commande_grille_relais(opt: &OptionsGrilleRelais) -> Result<(), String> {
    let arret = Arc::new(AtomicBool::new(false));
    let cfg = ConfigServeurRelais {
        capacite_file: opt.capacite_file,
        mode_public: opt.mode_public,
        etat_dir: opt.etat_dir.clone(),
        max_req_par_min: opt.max_req_par_min,
        jeton_admin: opt.jeton_admin.clone(),
        config_verif: opt.config_verif.clone(),
        profil_grille: opt.profil_grille.clone(),
        cors_origine: opt.cors_origine.clone(),
        etalon_verif: opt.etalon_verif.clone(),
        predateur_verif: opt.predateur_verif.clone(),
        ..ConfigServeurRelais::default()
    };
    let mut serveur = demarrer_serveur_relais_avec_config(&opt.ecoute, cfg, Arc::clone(&arret))?;
    println!(
        "Relais Grande Grille Genofauna (v{VERSION_PROTOCOLE_GRILLE}, mode {}) en écoute sur http://{}/",
        if opt.mode_public { "PUBLIC" } else { "LAN" },
        serveur.adresse
    );
    println!(
        "  Tableau de bord : http://{}/  |  API : http://{}/api/tableau-de-bord  |  Hall of Fame : http://{}/api/hall-of-fame",
        serveur.adresse, serveur.adresse, serveur.adresse
    );
    if let Some(ref dir) = opt.etat_dir {
        println!("  Persistance atomique active : {}", dir.display());
    }
    if let Some(d) = opt.duree_max_s {
        println!("  Arrêt automatique après {d} s réelles.");
    } else {
        println!("  Appuyez sur Ctrl+C pour arrêter le relais.");
    }

    let debut = Instant::now();
    loop {
        if let Some(max_s) = opt.duree_max_s
            && debut.elapsed() >= Duration::from_secs(max_s)
        {
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    serveur.arreter();
    println!("Relais Grille arrêté proprement.");
    Ok(())
}

/// Options de `genofauna-lab grille-noeud`.
pub struct OptionsGrilleNoeud {
    pub id: String,
    pub config: PathBuf,
    pub duree: f64,
    pub sortie: PathBuf,
    pub relais: Option<String>,
    pub jeton: Option<String>,
    pub dossier_partage: Option<PathBuf>,
    pub periode_echange: f64,
    pub migrants_par_echange: usize,
    pub graine_decalage: u64,
    pub population_depart: Vec<(PathBuf, u32)>,
    pub reprendre: Option<PathBuf>,
    pub sequentiel: bool,
}

/// Exécute la commande `genofauna-lab grille-noeud`.
pub fn commande_grille_noeud(opt: &OptionsGrilleNoeud) -> Result<BilanNoeud, String> {
    let noeud_id = nettoyer_identifiant_noeud(&opt.id)?;
    if !opt.duree.is_finite() || opt.duree <= 0.0 {
        return Err("la durée (--duree) doit être strictement positive".to_string());
    }
    if !opt.periode_echange.is_finite() || opt.periode_echange <= 0.0 {
        return Err("la période d'échange (--periode-echange) doit être > 0".to_string());
    }

    let mut config = charger_config_archipel(&opt.config)?;
    let profil_local = profil_depuis_archipel(&config);
    let mut transport: Box<dyn TransportGrille> = match (&opt.relais, &opt.dossier_partage) {
        (Some(url), None) => {
            let mut cli = TransportHttp::avec_jeton(url, opt.jeton.clone())?;
            cli.definir_profil(profil_local.clone());
            Box::new(cli)
        }
        (None, Some(dir)) => Box::new(TransportDossierPartage::nouveau(dir, &noeud_id)?),
        (Some(_), Some(_)) => {
            return Err(
                "choisir un seul transport : --relais <http://...> OU --dossier-partage <chemin>"
                    .to_string(),
            );
        }
        (None, None) => {
            return Err(
                "fournir un transport : --relais <http://hote:port> ou --dossier-partage <chemin>"
                    .to_string(),
            );
        }
    };
    if opt.graine_decalage > 0 {
        for ilot in &mut config.ilots {
            ilot.config.graine = ilot.config.graine.wrapping_add(opt.graine_decalage);
        }
    }
    let nb_ilots = config.ilots.len();

    let mut populations_reprises: Option<Vec<Vec<(Genome, u32)>>> = None;
    if let Some(ref dir_reprise) = opt.reprendre {
        let mut par_ilot = Vec::with_capacity(nb_ilots);
        let mut nb_trouves = 0usize;
        for ilot in &config.ilots {
            let dir_ilot = dir_reprise.join(&ilot.nom);
            let fichier = ["population-checkpoint.json", "population-final.json"]
                .into_iter()
                .map(|n| dir_ilot.join(n))
                .find(|p| p.exists());
            if let Some(p) = fichier {
                let entrees = lire_entrees(&p)?;
                if !entrees.is_empty() {
                    nb_trouves += 1;
                    par_ilot.push(entrees.into_iter().map(|e| (e.genome, 1)).collect());
                    continue;
                }
            }
            par_ilot.push(Vec::new());
        }
        if nb_trouves == nb_ilots {
            println!(
                "Reprise Grille « {noeud_id} » depuis {} ({nb_trouves}/{nb_ilots} îlots chargés)",
                dir_reprise.display()
            );
            populations_reprises = Some(par_ilot);
        } else if nb_trouves > 0 {
            println!(
                "Reprise partielle ({nb_trouves}/{nb_ilots} îlots) ignorée dans {} → démarrage sur population initiale",
                dir_reprise.display()
            );
        }
    }

    let populations: Option<Vec<Vec<(Genome, u32)>>> = if let Some(rep) = populations_reprises {
        for ilot in &mut config.ilots {
            if ilot.config.evolution.plancher_predateurs_jusqu_a == 0.0 {
                ilot.config.evolution.plancher_predateurs_jusqu_a = 28_800.0;
            }
        }
        Some(rep)
    } else if opt.population_depart.is_empty() {
        None
    } else {
        for ilot in &mut config.ilots {
            if ilot.config.evolution.plancher_predateurs_jusqu_a == 0.0 {
                ilot.config.evolution.plancher_predateurs_jusqu_a = 28_800.0;
            }
        }
        let mut base = Vec::with_capacity(opt.population_depart.len());
        for (fichier, nombre) in &opt.population_depart {
            base.push((lire_genome(fichier)?, *nombre));
        }
        Some(vec![base; nb_ilots])
    };

    let mut archipel = Archipel::nouveau(config, populations)?;
    let budget = archipel.budget_energie_exact();
    let dt = f64::from(archipel.ilots[0].monde.config().pas_de_temps);
    let pas_synchro = u64::from(archipel.pas_synchronisation);
    let total_pas = (opt.duree / dt).round() as u64;
    let total_tranches = total_pas.div_ceil(pas_synchro).max(1);

    fs::create_dir_all(&opt.sortie).map_err(|e| {
        format!(
            "impossible de créer le dossier « {} » : {e}",
            opt.sortie.display()
        )
    })?;

    let mut csv_ilots = Vec::with_capacity(nb_ilots);
    let mut suivis_cognition = vec![SuiviCognitionIlot::default(); nb_ilots];
    for (ilot, suivi) in archipel.ilots.iter().zip(&mut suivis_cognition) {
        let dir = opt.sortie.join(&ilot.nom);
        fs::create_dir_all(&dir)
            .map_err(|e| format!("impossible de créer « {} » : {e}", dir.display()))?;
        let chemin_csv = dir.join("stats.csv");
        let mut w = BufWriter::new(
            File::create(&chemin_csv)
                .map_err(|e| format!("impossible de créer « {} » : {e}", chemin_csv.display()))?,
        );
        writeln!(w, "{ENTETE_STATS_ILOT}")
            .and_then(|()| writeln!(w, "{}", ligne_stats_ilot(ilot, suivi)))
            .map_err(|e| format!("erreur d'écriture « {} » : {e}", chemin_csv.display()))?;
        csv_ilots.push(w);
    }

    let mut csv_mig = BufWriter::new(
        File::create(opt.sortie.join("migrations.csv"))
            .map_err(|e| format!("impossible de créer migrations.csv : {e}"))?,
    );
    writeln!(csv_mig, "{ENTETE_MIGRATIONS}")
        .map_err(|e| format!("erreur écriture migrations.csv : {e}"))?;

    let mut csv_grille = BufWriter::new(
        File::create(opt.sortie.join("migrations-grille.csv"))
            .map_err(|e| format!("impossible de créer migrations-grille.csv : {e}"))?,
    );
    writeln!(csv_grille, "{ENTETE_MIGRATIONS_GRILLE}")
        .map_err(|e| format!("erreur écriture migrations-grille.csv : {e}"))?;

    let mode_transport = if let Some(ref u) = opt.relais {
        format!("HTTP ({u})")
    } else {
        format!(
            "Dossier partagé ({})",
            opt.dossier_partage.as_ref().unwrap().display()
        )
    };
    println!(
        "Nœud Grille « {noeud_id} » : {nb_ilots} îlots, durée = {:.0} s, échange tous les {:.0} s ({} migrants), transport = {mode_transport}",
        opt.duree, opt.periode_echange, opt.migrants_par_echange
    );
    afficher_resume_archipel(&archipel, 0);

    let chrono = Instant::now();
    let periode_checkpoint = std::env::var("GENOFAUNA_CHECKPOINT_S")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v >= 60.0)
        .unwrap_or(SECONDES_PAR_CHECKPOINT);

    let mut prochain_releve = SECONDES_PAR_RELEVE;
    let mut prochain_bilan = SECONDES_PAR_BILAN;
    let mut prochain_checkpoint = periode_checkpoint;
    let mut prochain_echange = opt.periode_echange;

    let mut total_migrations_locales = 0u64;
    let mut migrants_envoyes = 0u64;
    let mut migrants_recus = 0u64;
    let mut migrants_refuses = 0u64;
    let mut numero_echange = 0u64;
    let mut bedau_tot_dernier = 0u64;
    let mut bedau_nouv_cumul = 0u64;
    let mut suivis_bedau_bilan = vec![genofauna_core::SuiviBedau::default(); nb_ilots];

    for tranche in 1..=total_tranches {
        let evenements = if opt.sequentiel {
            archipel.avancer_tranche()
        } else {
            let n = archipel.pas_synchronisation;
            archipel.avancer_tranche_avec(|ilots| {
                ilots.par_iter_mut().for_each(|ilot| {
                    for _ in 0..n {
                        ilot.monde.pas();
                    }
                });
            })
        };

        for ev in &evenements {
            ecrire_migration(&mut csv_mig, ev)
                .map_err(|e| format!("erreur d'écriture migrations : {e}"))?;
        }
        total_migrations_locales += evenements.len() as u64;

        let t_s = archipel.ilots[0].monde.temps_simule();

        // Échange asynchrone avec la Grille (export + import).
        if t_s + 1e-6 >= prochain_echange || tranche == total_tranches {
            numero_echange += 1;
            let mut emigrants = selectionner_emigrants(
                &archipel,
                &noeud_id,
                opt.migrants_par_echange,
                numero_echange,
            );
            for m in &mut emigrants {
                m.profil = Some(profil_local.clone());
            }
            let bilan_actuel = calculer_bilan_noeud(
                &noeud_id,
                &archipel,
                bedau_tot_dernier,
                bedau_nouv_cumul,
                migrants_envoyes,
                migrants_recus,
                migrants_refuses,
            );
            let paquet = PaquetMigrants {
                version: VERSION_PROTOCOLE_GRILLE,
                profil: Some(profil_local.clone()),
                noeud_source: noeud_id.clone(),
                temps_s: t_s,
                migrants: emigrants.clone(),
                bilan: Some(bilan_actuel.clone()),
            };
            match transport.pousser(&paquet) {
                Ok(n_ok) => {
                    migrants_envoyes += n_ok as u64;
                    for m in &emigrants {
                        let _ = writeln!(
                            csv_grille,
                            "{t_s:.2},sortant,grille,{},{},{},{},{},envoye",
                            m.ilot_source,
                            m.ilot_source,
                            m.creature.genome.classe().nom(),
                            m.creature.generation,
                            m.creature.genome.nombre_cables_actifs(),
                        );
                    }
                }
                Err(e) => {
                    eprintln!("[grille:{noeud_id}] avertissement envoi à t={t_s:.0}s : {e}");
                }
            }

            match transport.tirer(&noeud_id, opt.migrants_par_echange, Some(&bilan_actuel)) {
                Ok(entrants) => {
                    for (idx_e, m) in entrants.into_iter().enumerate() {
                        // Cible l'îlot local portant le même nom, ou round-robin sinon.
                        let nom_cible = if archipel.ilots.iter().any(|i| i.nom == m.ilot_source) {
                            m.ilot_source.clone()
                        } else {
                            let rang = ((numero_echange as usize) + idx_e) % nb_ilots;
                            archipel.ilots[rang].nom.clone()
                        };
                        match archipel.importer_manuelle(&nom_cible, &m.creature) {
                            Ok(_) => {
                                migrants_recus += 1;
                                let _ = writeln!(
                                    csv_grille,
                                    "{t_s:.2},entrant,{},{},{},{},{},{},accepte",
                                    m.noeud_source,
                                    nom_cible,
                                    m.ilot_source,
                                    m.creature.genome.classe().nom(),
                                    m.creature.generation,
                                    m.creature.genome.nombre_cables_actifs(),
                                );
                            }
                            Err(raison) => {
                                migrants_refuses += 1;
                                let _ = writeln!(
                                    csv_grille,
                                    "{t_s:.2},entrant,{},{},{},{},{},{},refuse:{}",
                                    m.noeud_source,
                                    nom_cible,
                                    m.ilot_source,
                                    m.creature.genome.classe().nom(),
                                    m.creature.generation,
                                    m.creature.genome.nombre_cables_actifs(),
                                    raison.replace(',', ";"),
                                );
                            }
                        }
                    }
                }
                Err(e) => {
                    eprintln!("[grille:{noeud_id}] avertissement tirage à t={t_s:.0}s : {e}");
                }
            }
            let _ = csv_grille.flush();

            while prochain_echange <= t_s + 1e-6 {
                prochain_echange += opt.periode_echange;
            }
        }

        if t_s + 1e-6 >= prochain_releve || tranche == total_tranches {
            let mut sum_bedau_tot = 0u64;
            for (((ilot, w), suivi), sb) in archipel
                .ilots
                .iter()
                .zip(&mut csv_ilots)
                .zip(&mut suivis_cognition)
                .zip(&mut suivis_bedau_bilan)
            {
                writeln!(w, "{}", ligne_stats_ilot(ilot, suivi))
                    .map_err(|e| format!("erreur d'écriture stats îlot '{}' : {e}", ilot.nom))?;
                let bm = sb.enregistrer(ilot.monde.creatures());
                sum_bedau_tot += bm.activite_totale;
                bedau_nouv_cumul += u64::from(bm.nouvelle_activite);
            }
            bedau_tot_dernier = sum_bedau_tot;
            while prochain_releve <= t_s + 1e-6 {
                prochain_releve += SECONDES_PAR_RELEVE;
            }
        }

        if t_s + 1e-6 >= prochain_bilan {
            afficher_resume_archipel(&archipel, total_migrations_locales);
            println!(
                "  [grille:{noeud_id}] échanges distants : envoyés={migrants_envoyes}, reçus={migrants_recus}, refusés={migrants_refuses}"
            );
            for w in &mut csv_ilots {
                let _ = w.flush();
            }
            let _ = csv_mig.flush();
            while prochain_bilan <= t_s + 1e-6 {
                prochain_bilan += SECONDES_PAR_BILAN;
            }
        }

        if t_s + 1e-6 >= prochain_checkpoint && tranche < total_tranches {
            let heure_epoque = (t_s / 3600.0).round() as u64;
            sauvegarder_checkpoint_archipel(&archipel, &opt.sortie, Some(heure_epoque))?;
            while prochain_checkpoint <= t_s + 1e-6 {
                prochain_checkpoint += periode_checkpoint;
            }
        }
    }

    let energie_finale = archipel.energie_totale_exacte();
    if energie_finale != budget {
        return Err(format!(
            "violation de conservation d'énergie sur le nœud « {noeud_id} » : {:.3} != {:.3}",
            energie_finale.en_unites(),
            budget.en_unites()
        ));
    }

    for mut w in csv_ilots {
        w.flush().map_err(|e| format!("flush stats.csv : {e}"))?;
    }
    csv_mig
        .flush()
        .map_err(|e| format!("flush migrations.csv : {e}"))?;
    csv_grille
        .flush()
        .map_err(|e| format!("flush migrations-grille.csv : {e}"))?;

    for ilot in &archipel.ilots {
        let dir = opt.sortie.join(&ilot.nom);
        let pop = entrees_de_la_population(&ilot.monde);
        ecrire_json(&dir.join("population-final.json"), &pop)?;
        ecrire_json(&dir.join("archive-final.json"), ilot.monde.archive())?;
    }

    let bilan_final = calculer_bilan_noeud(
        &noeud_id,
        &archipel,
        bedau_tot_dernier,
        bedau_nouv_cumul,
        migrants_envoyes,
        migrants_recus,
        migrants_refuses,
    );
    ecrire_json_atomique(&opt.sortie.join("bilan-grille.json"), &bilan_final)?;

    let duree_reelle = chrono.elapsed().as_secs_f64();
    println!(
        "Nœud « {noeud_id} » terminé en {:.2} s (empreinte : {}, énergie exacte : OK, grille : +{migrants_recus}/-{migrants_envoyes})",
        duree_reelle,
        archipel.empreinte(),
    );
    Ok(bilan_final)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dossier_test(nom: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "genofauna-test-grille-{nom}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn relais_http_echange_migrants_entre_deux_noeuds_avec_energie_exacte() {
        let arret = Arc::new(AtomicBool::new(false));
        let mut serveur = demarrer_serveur_relais("127.0.0.1:0", 128, Arc::clone(&arret)).unwrap();
        let url = format!("http://{}", serveur.adresse);

        let dir_a = dossier_test("http-a");
        let dir_b = dossier_test("http-b");
        let config =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../config/archipel-2x2.toml");

        let url_a = url.clone();
        let cfg_a = config.clone();
        let out_a = dir_a.clone();
        let t_a = thread::spawn(move || {
            commande_grille_noeud(&OptionsGrilleNoeud {
                id: "noeud-alpha".to_string(),
                config: cfg_a,
                duree: 90.0,
                sortie: out_a,
                relais: Some(url_a),
                jeton: None,
                dossier_partage: None,
                periode_echange: 30.0,
                migrants_par_echange: 2,
                graine_decalage: 0,
                population_depart: Vec::new(),
                reprendre: None,
                sequentiel: true,
            })
        });

        let url_b = url.clone();
        let cfg_b = config;
        let out_b = dir_b.clone();
        let t_b = thread::spawn(move || {
            commande_grille_noeud(&OptionsGrilleNoeud {
                id: "noeud-beta".to_string(),
                config: cfg_b,
                duree: 90.0,
                sortie: out_b,
                relais: Some(url_b),
                jeton: None,
                dossier_partage: None,
                periode_echange: 30.0,
                migrants_par_echange: 2,
                graine_decalage: 1000,
                population_depart: Vec::new(),
                reprendre: None,
                sequentiel: true,
            })
        });

        let ba = t_a.join().unwrap().unwrap();
        let bb = t_b.join().unwrap().unwrap();

        assert!(
            ba.energie_exacte,
            "nœud A doit conserver son énergie exacte"
        );
        assert!(
            bb.energie_exacte,
            "nœud B doit conserver son énergie exacte"
        );
        assert!(ba.migrants_envoyes > 0 && bb.migrants_envoyes > 0);
        assert!(
            ba.migrants_recus > 0 || bb.migrants_recus > 0,
            "au moins un échange croisé doit avoir eu lieu via le relais HTTP"
        );
        assert!(dir_a.join("migrations-grille.csv").exists());
        assert!(dir_b.join("bilan-grille.json").exists());

        serveur.arreter();
        let _ = fs::remove_dir_all(&dir_a);
        let _ = fs::remove_dir_all(&dir_b);
    }

    #[test]
    fn dossier_partage_echange_migrants_sans_serveur() {
        let partage = dossier_test("partage-boite");
        let dir_a = dossier_test("partage-a");
        let dir_b = dossier_test("partage-b");
        let config =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../config/archipel-2x2.toml");

        // Nœud A tourne d'abord et dépose ses paquets dans la boîte partagée.
        let ba = commande_grille_noeud(&OptionsGrilleNoeud {
            id: "pc-1".to_string(),
            config: config.clone(),
            duree: 60.0,
            sortie: dir_a.clone(),
            relais: None,
            jeton: None,
            dossier_partage: Some(partage.clone()),
            periode_echange: 30.0,
            migrants_par_echange: 2,
            graine_decalage: 0,
            population_depart: Vec::new(),
            reprendre: None,
            sequentiel: true,
        })
        .unwrap();

        // Nœud B tourne ensuite en asynchrone et consomme les migrants de pc-1.
        let bb = commande_grille_noeud(&OptionsGrilleNoeud {
            id: "pc-2".to_string(),
            config,
            duree: 60.0,
            sortie: dir_b.clone(),
            relais: None,
            jeton: None,
            dossier_partage: Some(partage.clone()),
            periode_echange: 30.0,
            migrants_par_echange: 2,
            graine_decalage: 500,
            population_depart: Vec::new(),
            reprendre: None,
            sequentiel: true,
        })
        .unwrap();

        assert!(ba.energie_exacte && bb.energie_exacte);
        assert!(ba.migrants_envoyes >= 2);
        assert!(
            bb.migrants_recus >= 2,
            "pc-2 doit recevoir les migrants déposés par pc-1 (reçus: {})",
            bb.migrants_recus
        );
        assert!(partage.join("statuts").join("pc-1.json").exists());
        assert!(partage.join("statuts").join("pc-2.json").exists());

        let _ = fs::remove_dir_all(&partage);
        let _ = fs::remove_dir_all(&dir_a);
        let _ = fs::remove_dir_all(&dir_b);
    }

    #[test]
    fn relais_http_repond_sur_sante_etat_et_page_html() {
        let arret = Arc::new(AtomicBool::new(false));
        let mut serveur = demarrer_serveur_relais("127.0.0.1:0", 64, Arc::clone(&arret)).unwrap();
        let addr = serveur.adresse;

        let get = |chemin: &str| -> String {
            let mut flux = TcpStream::connect(addr).unwrap();
            let req = format!("GET {chemin} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
            flux.write_all(req.as_bytes()).unwrap();
            let mut buf = String::new();
            flux.read_to_string(&mut buf).unwrap();
            buf
        };

        let sante = get("/sante");
        assert!(sante.contains("200 OK") && sante.contains("\"ok\":true"));

        let etat = get("/etat");
        assert!(etat.contains("200 OK") && etat.contains("\"migrants_en_file\": 0"));

        let html = get("/");
        assert!(html.contains("200 OK") && html.contains("Grande Grille Citoyenne"));

        let api = get("/api/tableau-de-bord");
        assert!(api.contains("200 OK") && api.contains("\"parcelles_totales\": 96"));

        serveur.arreter();
    }

    #[test]
    fn relais_public_securite_persistance_et_anti_triche() {
        let etat_dir = dossier_test("relais-v2-sec");
        let racine = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let cfg = ConfigServeurRelais {
            capacite_file: 32,
            mode_public: true,
            etat_dir: Some(etat_dir.clone()),
            max_req_par_min: 100,
            jeton_admin: None,
            config_verif: racine.join("config/etape14e-stereo.toml"),
            profil_grille: None,
            cors_origine: "*".to_string(),
            etalon_verif: racine.join("genomes/etalon-palier1.json"),
            predateur_verif: racine.join("genomes/carnivore-meute-10.json"),
            duree_playback_verif: 5.0,
            duree_fuite_verif: 60.0,
            graines_fuite_verif: 1,
        };

        let arret = Arc::new(AtomicBool::new(false));
        let mut srv =
            demarrer_serveur_relais_avec_config("127.0.0.1:0", cfg.clone(), Arc::clone(&arret))
                .unwrap();
        let url = format!("http://{}", srv.adresse);

        // 1. Sans jeton, POST /parcelle doit être refusé (401).
        let client_anonyme = TransportHttp::nouveau(&url).unwrap();
        let err_401 = client_anonyme.demander_parcelle("n1", "alice").unwrap_err();
        assert!(err_401.contains("401"), "attendu 401, obtenu : {err_401}");

        // 2. Protocole obsolète (v1) -> 426 Upgrade Required.
        let err_426: String = client_anonyme
            .post_json::<_, ReponseTirage>(
                "/tirer",
                &RequeteTirage {
                    version: 1,
                    profil: None,
                    noeud_id: "n1".to_string(),
                    max_migrants: 2,
                    bilan: None,
                },
            )
            .unwrap_err();
        assert!(err_426.contains("426"), "attendu 426, obtenu : {err_426}");

        // 3. Inscription + assignation de parcelle avec jeton valide.
        let ins = client_anonyme.inscrire("Alice_15").unwrap();
        assert_eq!(ins.pseudo, "Alice_15");
        let mut client = TransportHttp::avec_jeton(&url, Some(ins.jeton.clone())).unwrap();
        let parc = client.demander_parcelle("alice-pc", "Alice_15").unwrap();
        assert_eq!(parc.id, 0);

        // 4. Soumission d'un génome fait main (génération 0) -> rejet 400 anti-triche.
        let etalon = lire_genome(&racine.join("genomes/etalon-palier1.json")).unwrap();
        let faux_cert = CertificatRecord {
            pseudo: "Alice_15".to_string(),
            noeud_id: "alice-pc".to_string(),
            parcelle_id: Some(parc.id),
            profil: Some("v1-stereo".to_string()),
            genome: etalon.clone(),
            generation: 0,
            fondateur: 1,
            temps_simule_s: 3600.0,
            config_nom: "etape14e-stereo.toml".to_string(),
            empreinte_monde: "test".to_string(),
            ig_estime_client: 1999,
        };
        let err_triche = client.soumettre_record(&faux_cert).unwrap_err();
        assert!(
            err_triche.contains("400") && err_triche.contains("anti-triche"),
            "attendu 400 anti-triche, obtenu : {err_triche}"
        );

        // 5. Soumission d'un génome évolué (génération >= 5) -> re-vérifié par le serveur !
        let vrai_cert = CertificatRecord {
            generation: 42,
            ..faux_cert
        };
        let rep_rec = client.soumettre_record(&vrai_cert).unwrap();
        assert_eq!(rep_rec.statut, "verifie");
        assert!(rep_rec.ig_verifie > 0);
        let id_rec = rep_rec.entree.id;

        // 6. Arrêt complet + redémarrage depuis --etat-dir -> persistance intacte !
        srv.arreter();
        let arret2 = Arc::new(AtomicBool::new(false));
        let mut srv2 =
            demarrer_serveur_relais_avec_config("127.0.0.1:0", cfg, Arc::clone(&arret2)).unwrap();
        let url2 = format!("http://{}", srv2.adresse);
        client = TransportHttp::avec_jeton(&url2, Some(ins.jeton)).unwrap();

        let tb = client.lire_tableau_de_bord().unwrap();
        assert_eq!(tb.records_verifies, 1);
        assert_eq!(tb.records_rejetes, 1);
        assert_eq!(tb.record_ig_mondial, rep_rec.ig_verifie);
        assert_eq!(tb.parcelles_actives, 1);
        assert!(chemin_genome_record(&etat_dir, id_rec).exists());

        // Le jeton persisté reste valide après redémarrage.
        let parc2 = client.demander_parcelle("alice-pc", "Alice_15").unwrap();
        assert_eq!(parc2.id, 0);

        srv2.arreter();
        let _ = fs::remove_dir_all(&etat_dir);
    }

    #[test]
    fn relais_securite_rotation_et_revocation_jetons() {
        let cfg = ConfigServeurRelais {
            capacite_file: 16,
            mode_public: true,
            etat_dir: None,
            max_req_par_min: 100,
            jeton_admin: Some("gf_admin_test_rotation_01".to_string()),
            ..ConfigServeurRelais::default()
        };
        let arret = Arc::new(AtomicBool::new(false));
        let mut srv =
            demarrer_serveur_relais_avec_config("127.0.0.1:0", cfg, Arc::clone(&arret)).unwrap();
        let url = format!("http://{}", srv.adresse);

        // 1. Inscription d'un contributeur.
        let anonyme = TransportHttp::nouveau(&url).unwrap();
        let ins = anonyme.inscrire("Bob_Sec").unwrap();
        let client_v1 = TransportHttp::avec_jeton(&url, Some(ins.jeton.clone())).unwrap();
        let _ = client_v1.demander_parcelle("bob-pc", "Bob_Sec").unwrap();

        // 2. Rotation via POST /jeton/renouveler : ancien jeton -> 401, nouveau -> 200.
        let rot: ReponseInscription = client_v1
            .post_json("/jeton/renouveler", &serde_json::json!({}))
            .unwrap();
        assert_eq!(rot.pseudo, "Bob_Sec");
        assert_ne!(rot.jeton, ins.jeton);
        let err_old = client_v1
            .demander_parcelle("bob-pc", "Bob_Sec")
            .unwrap_err();
        assert!(
            err_old.contains("401"),
            "ancien jeton doit être rejeté (401) : {err_old}"
        );

        let client_v2 = TransportHttp::avec_jeton(&url, Some(rot.jeton)).unwrap();
        let _ = client_v2.demander_parcelle("bob-pc", "Bob_Sec").unwrap();

        // 3. Un utilisateur non-admin ne peut pas révoquer -> 403 Forbidden.
        let err_403: String = client_v2
            .post_json::<_, ReponseRevocation>(
                "/jeton/revoquer",
                &RequeteRevocation {
                    pseudo: Some("Bob_Sec".to_string()),
                    hash_jeton: None,
                    jeton: None,
                },
            )
            .unwrap_err();
        assert!(
            err_403.contains("403"),
            "attendu 403 Forbidden, obtenu : {err_403}"
        );

        // 4. L'admin révoque Bob_Sec -> le jeton v2 est immédiatement refusé (401).
        let admin =
            TransportHttp::avec_jeton(&url, Some("gf_admin_test_rotation_01".to_string())).unwrap();
        let rep_rev: ReponseRevocation = admin
            .post_json(
                "/jeton/revoquer",
                &RequeteRevocation {
                    pseudo: Some("Bob_Sec".to_string()),
                    hash_jeton: None,
                    jeton: None,
                },
            )
            .unwrap();
        assert_eq!(rep_rev.revoques, 1);

        let err_rev = client_v2
            .demander_parcelle("bob-pc", "Bob_Sec")
            .unwrap_err();
        assert!(
            err_rev.contains("401"),
            "jeton révoqué doit renvoyer 401 : {err_rev}"
        );

        srv.arreter();
    }

    #[test]
    fn relais_rate_limiter_renvoie_429() {
        let cfg = ConfigServeurRelais {
            max_req_par_min: 4,
            ..ConfigServeurRelais::default()
        };
        let arret = Arc::new(AtomicBool::new(false));
        let mut srv =
            demarrer_serveur_relais_avec_config("127.0.0.1:0", cfg, Arc::clone(&arret)).unwrap();
        let url = format!("http://{}", srv.adresse);
        let client = TransportHttp::nouveau(&url).unwrap();
        for _ in 0..4 {
            assert!(client.lire_tableau_de_bord().is_ok());
        }
        let err = client.lire_tableau_de_bord().unwrap_err();
        assert!(err.contains("429"), "attendu 429, obtenu : {err}");
        srv.arreter();
    }

    #[test]
    fn grille_noeud_reprend_populations_depuis_dossier_precedent() {
        let partage = dossier_test("reprise-boite");
        let dir_1 = dossier_test("reprise-run1");
        let dir_2 = dossier_test("reprise-run2");
        let config =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../config/archipel-2x2.toml");

        let b1 = commande_grille_noeud(&OptionsGrilleNoeud {
            id: "spot-1".to_string(),
            config: config.clone(),
            duree: 30.0,
            sortie: dir_1.clone(),
            relais: None,
            jeton: None,
            dossier_partage: Some(partage.clone()),
            periode_echange: 30.0,
            migrants_par_echange: 1,
            graine_decalage: 0,
            population_depart: Vec::new(),
            reprendre: Some(dir_1.clone()), // inexistant au 1er boot -> repli propre
            sequentiel: true,
        })
        .unwrap();
        assert!(b1.energie_exacte);

        // 2e démarrage : recharge les 4 population-final.json du run 1.
        let b2 = commande_grille_noeud(&OptionsGrilleNoeud {
            id: "spot-1".to_string(),
            config,
            duree: 30.0,
            sortie: dir_2.clone(),
            relais: None,
            jeton: None,
            dossier_partage: Some(partage.clone()),
            periode_echange: 30.0,
            migrants_par_echange: 1,
            graine_decalage: 1,
            population_depart: Vec::new(),
            reprendre: Some(dir_1.clone()),
            sequentiel: true,
        })
        .unwrap();
        assert!(b2.energie_exacte && b2.population > 0);

        let _ = fs::remove_dir_all(&partage);
        let _ = fs::remove_dir_all(&dir_1);
        let _ = fs::remove_dir_all(&dir_2);
    }

    #[test]
    fn relais_repond_aux_preflights_cors_options() {
        let arret = Arc::new(AtomicBool::new(false));
        let mut srv = demarrer_serveur_relais_avec_config(
            "127.0.0.1:0",
            ConfigServeurRelais::default(),
            Arc::clone(&arret),
        )
        .unwrap();
        let mut flux = TcpStream::connect(srv.adresse).unwrap();
        flux.write_all(
            b"OPTIONS /api/tableau-de-bord HTTP/1.1\r\nHost: localhost\r\nOrigin: https://genofauna.org\r\nConnection: close\r\n\r\n",
        )
        .unwrap();
        let mut reponse = String::new();
        flux.read_to_string(&mut reponse).unwrap();
        assert!(reponse.starts_with("HTTP/1.1 204 No Content"), "{reponse}");
        assert!(reponse.contains("Access-Control-Allow-Origin: *"));
        assert!(reponse.contains("Access-Control-Allow-Methods: GET, POST, OPTIONS"));
        srv.arreter();
    }

    #[test]
    fn relais_anti_slowloris_ne_bloque_pas_sante() {
        let arret = Arc::new(AtomicBool::new(false));
        let mut srv = demarrer_serveur_relais_avec_config(
            "127.0.0.1:0",
            ConfigServeurRelais::default(),
            Arc::clone(&arret),
        )
        .unwrap();

        // Ouvre une connexion silencieuse (attaque Slowloris partielle).
        let mut lente = TcpStream::connect(srv.adresse).unwrap();
        lente
            .write_all(b"GET /sante HTTP/1.1\r\nHost: loc")
            .unwrap();
        lente.flush().unwrap();

        let debut = Instant::now();
        let mut rapide = TcpStream::connect(srv.adresse).unwrap();
        rapide
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        rapide
            .write_all(b"GET /sante HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .unwrap();
        let mut rep = String::new();
        rapide.read_to_string(&mut rep).unwrap();
        let ecoule = debut.elapsed();

        assert!(rep.starts_with("HTTP/1.1 200 OK"), "{rep}");
        assert!(
            rep.contains("application/json; charset=utf-8"),
            "Content-Type UTF-8 attendu : {rep}"
        );
        assert!(
            ecoule < Duration::from_millis(500),
            "GET /sante bloqué par connexion lente : {ecoule:?}"
        );

        drop(lente);
        srv.arreter();
    }

    #[test]
    fn relais_xff_loopback_separe_quotas_rate_limiter() {
        let cfg = ConfigServeurRelais {
            max_req_par_min: 4,
            ..ConfigServeurRelais::default()
        };
        let arret = Arc::new(AtomicBool::new(false));
        let mut srv =
            demarrer_serveur_relais_avec_config("127.0.0.1:0", cfg, Arc::clone(&arret)).unwrap();

        let requete_xff = |addr: SocketAddr, ip_xff: &str| -> String {
            let mut flux = TcpStream::connect(addr).unwrap();
            flux.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            let raw = format!(
                "GET /sante HTTP/1.1\r\nHost: localhost\r\nX-Forwarded-For: {ip_xff}, 10.0.0.1\r\nConnection: close\r\n\r\n"
            );
            flux.write_all(raw.as_bytes()).unwrap();
            let mut rep = String::new();
            flux.read_to_string(&mut rep).unwrap();
            rep
        };

        for _ in 0..4 {
            assert!(requete_xff(srv.adresse, "203.0.113.10").starts_with("HTTP/1.1 200 OK"));
        }
        assert!(
            requete_xff(srv.adresse, "203.0.113.10").starts_with("HTTP/1.1 429 Too Many Requests")
        );
        // Une autre IP client derrière le reverse-proxy conserve son propre quota.
        assert!(requete_xff(srv.adresse, "203.0.113.20").starts_with("HTTP/1.1 200 OK"));

        srv.arreter();
    }

    #[test]
    fn relais_profil_v2_rejette_profil_incompatible_en_409_et_isole_migrants() {
        let racine = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let cfg = ConfigServeurRelais {
            mode_public: true,
            config_verif: racine.join(CONFIG_GRILLE_V2_DEFAUT),
            profil_grille: None,
            ..ConfigServeurRelais::default()
        };
        let arret = Arc::new(AtomicBool::new(false));
        let mut srv =
            demarrer_serveur_relais_avec_config("127.0.0.1:0", cfg, Arc::clone(&arret)).unwrap();
        let url = format!("http://{}", srv.adresse);

        let anon = TransportHttp::nouveau(&url).unwrap();
        let tb = anon.lire_tableau_de_bord().unwrap();
        assert_eq!(tb.profil_grille, "v2-pur");

        let mut sante_flux = TcpStream::connect(srv.adresse).unwrap();
        sante_flux
            .write_all(b"GET /sante HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .unwrap();
        let mut sante = String::new();
        sante_flux.read_to_string(&mut sante).unwrap();
        assert!(sante.contains("\"profil\":\"v2-pur\""), "{sante}");

        let ins = anon.inscrire("TestV2").unwrap();
        let client = TransportHttp::avec_jeton(&url, Some(ins.jeton)).unwrap();

        let err_mig = client
            .post_json::<_, ReponsePoussee>(
                "/migrants",
                &PaquetMigrants {
                    version: VERSION_PROTOCOLE_GRILLE,
                    profil: Some("v1-stereo".to_string()),
                    noeud_source: "old-pc".to_string(),
                    temps_s: 10.0,
                    migrants: Vec::new(),
                    bilan: None,
                },
            )
            .unwrap_err();
        assert!(err_mig.contains("409"), "attendu 409, obtenu : {err_mig}");

        let etalon = lire_genome(&racine.join("genomes/etalon-palier1.json")).unwrap();
        let err_cert = client
            .soumettre_record(&CertificatRecord {
                pseudo: "TestV2".to_string(),
                noeud_id: "old-pc".to_string(),
                parcelle_id: Some(0),
                profil: Some("v1-stereo".to_string()),
                genome: etalon,
                generation: 20,
                fondateur: 1,
                temps_simule_s: 3600.0,
                config_nom: "etape14e-stereo.toml".to_string(),
                empreinte_monde: "test".to_string(),
                ig_estime_client: 1000,
            })
            .unwrap_err();
        assert!(err_cert.contains("409"), "attendu 409, obtenu : {err_cert}");

        // Vérifie aussi l'isolation des migrants par profil dans `traiter_tirage` (même en mode LAN).
        let mut etat_lan = EtatInterneRelais::nouveau(ConfigServeurRelais {
            config_verif: racine.join(CONFIG_GRILLE_V2_DEFAUT),
            ..ConfigServeurRelais::default()
        });
        let arch = charger_config_archipel(&racine.join(CONFIG_GRILLE_V2_DEFAUT)).unwrap();
        let mut monde = genofauna_core::Monde::nouveau(arch.ilots[0].config.clone()).unwrap();
        monde.pas();
        let c = monde.creatures().first().unwrap();
        let exp = CreatureExportee::depuis_creature(c, "savane".to_string());
        etat_lan.enregistrer_poussee(
            PaquetMigrants {
                version: VERSION_PROTOCOLE_GRILLE,
                profil: Some("v2-pur".to_string()),
                noeud_source: "noeud-v2".to_string(),
                temps_s: 1.0,
                migrants: vec![MigrantGrille {
                    noeud_source: "noeud-v2".to_string(),
                    ilot_source: "savane".to_string(),
                    temps_source_s: 1.0,
                    profil: None,
                    creature: exp,
                }],
                bilan: None,
            },
            None,
        );
        let tire_v1 = etat_lan.traiter_tirage(RequeteTirage {
            version: VERSION_PROTOCOLE_GRILLE,
            profil: Some("v1-stereo".to_string()),
            noeud_id: "noeud-v1".to_string(),
            max_migrants: 4,
            bilan: None,
        });
        assert!(
            tire_v1.migrants.is_empty(),
            "un nœud v1-stereo ne doit pas recevoir un migrant v2-pur"
        );
        let tire_v2 = etat_lan.traiter_tirage(RequeteTirage {
            version: VERSION_PROTOCOLE_GRILLE,
            profil: Some("v2-pur".to_string()),
            noeud_id: "noeud-v2-b".to_string(),
            max_migrants: 4,
            bilan: None,
        });
        assert_eq!(tire_v2.migrants.len(), 1);
        assert_eq!(tire_v2.migrants[0].profil.as_deref(), Some("v2-pur"));

        srv.arreter();
    }

    #[test]
    fn relais_cors_origine_configurable_emet_vary_origin() {
        let cfg = ConfigServeurRelais {
            cors_origine: "https://genofauna.com".to_string(),
            ..ConfigServeurRelais::default()
        };
        let arret = Arc::new(AtomicBool::new(false));
        let mut srv =
            demarrer_serveur_relais_avec_config("127.0.0.1:0", cfg, Arc::clone(&arret)).unwrap();

        let mut flux = TcpStream::connect(srv.adresse).unwrap();
        flux.write_all(b"GET /sante HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .unwrap();
        let mut rep = String::new();
        flux.read_to_string(&mut rep).unwrap();
        assert!(rep.starts_with("HTTP/1.1 200 OK"), "{rep}");
        assert!(
            rep.contains("Access-Control-Allow-Origin: https://genofauna.com\r\n"),
            "{rep}"
        );
        assert!(rep.contains("Vary: Origin\r\n"), "{rep}");
        srv.arreter();
    }
}
