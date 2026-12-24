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
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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

/// Version du protocole d'échange de la Grille distribuée.
pub const VERSION_PROTOCOLE_GRILLE: u32 = 1;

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
    pub noeud_source: String,
    pub temps_s: f64,
    pub migrants: Vec<MigrantGrille>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bilan: Option<BilanNoeud>,
}

/// Requête de tirage envoyée par un nœud au relais HTTP.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequeteTirage {
    pub noeud_id: String,
    pub max_migrants: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bilan: Option<BilanNoeud>,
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
    pub migrants_en_file: usize,
    pub echanges_totaux: u64,
    pub noeuds: Vec<BilanNoeud>,
}

fn version_protocole_defaut() -> u32 {
    VERSION_PROTOCOLE_GRILLE
}

fn unix_secs_maintenant() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn nettoyer_identifiant_noeud(brut: &str) -> Result<String, String> {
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
// 1. Relais HTTP+JSON léger (serveur sans dépendance externe)
// ============================================================================

struct EtatInterneRelais {
    capacite_file: usize,
    file: VecDeque<MigrantGrille>,
    noeuds: BTreeMap<String, BilanNoeud>,
    echanges_totaux: u64,
}

impl EtatInterneRelais {
    fn nouveau(capacite_file: usize) -> Self {
        Self {
            capacite_file: capacite_file.max(16),
            file: VecDeque::new(),
            noeuds: BTreeMap::new(),
            echanges_totaux: 0,
        }
    }

    fn enregistrer_poussee(&mut self, paquet: PaquetMigrants) -> ReponsePoussee {
        if let Some(mut bilan) = paquet.bilan {
            bilan.horodatage_unix_s = unix_secs_maintenant();
            self.noeuds.insert(bilan.noeud_id.clone(), bilan);
        }
        let mut acceptes = 0usize;
        let mut refuses = 0usize;
        for m in paquet.migrants {
            if m.creature.valider().is_ok() {
                if self.file.len() >= self.capacite_file {
                    self.file.pop_front();
                }
                self.file.push_back(m);
                acceptes += 1;
            } else {
                refuses += 1;
            }
        }
        self.echanges_totaux += acceptes as u64;
        ReponsePoussee {
            acceptes,
            refuses,
            en_file: self.file.len(),
        }
    }

    fn traiter_tirage(&mut self, req: RequeteTirage) -> ReponseTirage {
        if let Some(mut bilan) = req.bilan {
            bilan.horodatage_unix_s = unix_secs_maintenant();
            self.noeuds.insert(bilan.noeud_id.clone(), bilan);
        }
        let mut tires = Vec::with_capacity(req.max_migrants);
        let mut conserves = VecDeque::with_capacity(self.file.len());
        while let Some(m) = self.file.pop_front() {
            if tires.len() < req.max_migrants && m.noeud_source != req.noeud_id {
                tires.push(m);
            } else {
                conserves.push_back(m);
            }
        }
        self.file = conserves;
        ReponseTirage {
            migrants: tires,
            noeuds_actifs: self.noeuds.len(),
        }
    }

    fn etat_public(&self) -> EtatRelais {
        EtatRelais {
            version: VERSION_PROTOCOLE_GRILLE,
            migrants_en_file: self.file.len(),
            echanges_totaux: self.echanges_totaux,
            noeuds: self.noeuds.values().cloned().collect(),
        }
    }
}

/// Poignée d'un serveur relais HTTP+JSON lancé en arrière-plan (tests ou CLI).
pub struct ServeurRelaisHandle {
    pub adresse: SocketAddr,
    arret: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl ServeurRelaisHandle {
    /// Demande l'arrêt propre du serveur relais et attend la fin de son fil.
    pub fn arreter(&mut self) {
        self.arret.store(true, Ordering::SeqCst);
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
    }
}

impl Drop for ServeurRelaisHandle {
    fn drop(&mut self) {
        self.arreter();
    }
}

/// Démarre le serveur relais HTTP+JSON sur l'adresse `ecoute` (ex. `0.0.0.0:7878`
/// ou `127.0.0.1:0` pour un port éphémère en test).
pub fn demarrer_serveur_relais(
    ecoute: &str,
    capacite_file: usize,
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

    let etat = Arc::new(Mutex::new(EtatInterneRelais::nouveau(capacite_file)));
    let arret_fil = Arc::clone(&arret);

    let thread = thread::spawn(move || {
        while !arret_fil.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((mut flux, _)) => {
                    let _ = flux.set_nonblocking(false);
                    let _ = flux.set_read_timeout(Some(Duration::from_secs(5)));
                    let _ = flux.set_write_timeout(Some(Duration::from_secs(5)));
                    let _ = gerer_connexion_http(&mut flux, &etat);
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(_) => {
                    thread::sleep(Duration::from_millis(25));
                }
            }
        }
    });

    Ok(ServeurRelaisHandle {
        adresse,
        arret,
        thread: Some(thread),
    })
}

fn lire_requete_http(flux: &mut TcpStream) -> Result<(String, String, Vec<u8>), String> {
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
    for ligne in lignes {
        if let Some((cle, val)) = ligne.split_once(':')
            && cle.trim().eq_ignore_ascii_case("content-length")
        {
            content_length = val
                .trim()
                .parse::<usize>()
                .map_err(|_| "Content-Length invalide".to_string())?;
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
    Ok((methode, chemin, corps))
}

fn ecrire_reponse_http(
    flux: &mut TcpStream,
    statut: &str,
    content_type: &str,
    corps: &[u8],
) -> std::io::Result<()> {
    let entete = format!(
        "HTTP/1.1 {statut}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        corps.len()
    );
    flux.write_all(entete.as_bytes())?;
    flux.write_all(corps)?;
    flux.flush()
}

fn page_html_etat(etat: &EtatRelais) -> String {
    let mut lignes = String::new();
    for n in &etat.noeuds {
        let ok = if n.energie_exacte { "OK" } else { "ALERTE" };
        lignes.push_str(&format!(
            "<tr><td><b>{}</b></td><td>{:.2} h</td><td>{}</td><td>{:.1}</td><td>{:.1}</td><td>{} (+{})</td><td>+{} / -{}</td><td>{}</td></tr>",
            n.noeud_id,
            n.temps_s / 3600.0,
            n.population,
            n.especes_moy,
            n.complexite_moy,
            n.bedau_tot,
            n.bedau_nouv_cumul,
            n.migrants_recus,
            n.migrants_envoyes,
            ok
        ));
    }
    if lignes.is_empty() {
        lignes.push_str(
            "<tr><td colspan='8' style='text-align:center;color:#94a3b8'>En attente de nœuds…</td></tr>",
        );
    }
    format!(
        "<!DOCTYPE html><html lang='fr'><head><meta charset='utf-8'><meta http-equiv='refresh' content='5'>\
<title>Genofauna — Relais Grille</title><style>\
body{{font-family:system-ui,sans-serif;background:#0f172a;color:#e2e8f0;margin:2rem;}}\
h1{{color:#38bdf8;margin-bottom:.25rem;}} .meta{{color:#94a3b8;margin-bottom:1.5rem;}}\
table{{border-collapse:collapse;width:100%;background:#1e293b;border-radius:8px;overflow:hidden;}}\
th,td{{padding:.65rem .9rem;text-align:left;border-bottom:1px solid #334155;}}\
th{{background:#0b1220;color:#7dd3fc;font-weight:600;}}\
</style></head><body><h1>Genofauna — Mode Grille (Étape 14b)</h1>\
<p class='meta'>Protocole v{} · Nœuds actifs : <b>{}</b> · Migrants en file : <b>{}</b> · Échanges cumulés : <b>{}</b> · Rafraîchissement 5 s (<a href='/etat' style='color:#38bdf8'>JSON</a>)</p>\
<table><thead><tr><th>Nœud</th><th>Temps simulé</th><th>Population</th><th>Espèces moy.</th><th>Complexité MODES</th><th>Bedau (tot / +nouv)</th><th>Migrants (+reçus / -envoyés)</th><th>Énergie</th></tr></thead>\
<tbody>{}</tbody></table></body></html>",
        etat.version,
        etat.noeuds.len(),
        etat.migrants_en_file,
        etat.echanges_totaux,
        lignes
    )
}

fn gerer_connexion_http(
    flux: &mut TcpStream,
    etat: &Arc<Mutex<EtatInterneRelais>>,
) -> Result<(), String> {
    let (methode, chemin, corps) = match lire_requete_http(flux) {
        Ok(v) => v,
        Err(e) => {
            let _ = ecrire_reponse_http(
                flux,
                "400 Bad Request",
                "text/plain; charset=utf-8",
                e.as_bytes(),
            );
            return Err(e);
        }
    };

    match (methode.as_str(), chemin.as_str()) {
        ("GET", "/") => {
            let snap = etat.lock().unwrap().etat_public();
            let html = page_html_etat(&snap);
            let _ =
                ecrire_reponse_http(flux, "200 OK", "text/html; charset=utf-8", html.as_bytes());
        }
        ("GET", "/sante") => {
            let snap = etat.lock().unwrap().etat_public();
            let corps = format!(
                "{{\"ok\":true,\"version\":{},\"noeuds\":{},\"migrants_en_file\":{},\"echanges_totaux\":{}}}",
                snap.version,
                snap.noeuds.len(),
                snap.migrants_en_file,
                snap.echanges_totaux
            );
            let _ = ecrire_reponse_http(flux, "200 OK", "application/json", corps.as_bytes());
        }
        ("GET", "/etat") => {
            let snap = etat.lock().unwrap().etat_public();
            let json = serde_json::to_vec_pretty(&snap).unwrap_or_default();
            let _ = ecrire_reponse_http(flux, "200 OK", "application/json", &json);
        }
        ("POST", "/migrants") => match serde_json::from_slice::<PaquetMigrants>(&corps) {
            Ok(paquet) => {
                let rep = etat.lock().unwrap().enregistrer_poussee(paquet);
                let json = serde_json::to_vec(&rep).unwrap_or_default();
                let _ = ecrire_reponse_http(flux, "200 OK", "application/json", &json);
            }
            Err(e) => {
                let msg = format!("{{\"erreur\":\"JSON PaquetMigrants invalide : {e}\"}}");
                let _ = ecrire_reponse_http(
                    flux,
                    "400 Bad Request",
                    "application/json",
                    msg.as_bytes(),
                );
            }
        },
        ("POST", "/tirer") => match serde_json::from_slice::<RequeteTirage>(&corps) {
            Ok(req) => {
                let rep = etat.lock().unwrap().traiter_tirage(req);
                let json = serde_json::to_vec(&rep).unwrap_or_default();
                let _ = ecrire_reponse_http(flux, "200 OK", "application/json", &json);
            }
            Err(e) => {
                let msg = format!("{{\"erreur\":\"JSON RequeteTirage invalide : {e}\"}}");
                let _ = ecrire_reponse_http(
                    flux,
                    "400 Bad Request",
                    "application/json",
                    msg.as_bytes(),
                );
            }
        },
        _ => {
            let _ = ecrire_reponse_http(
                flux,
                "404 Not Found",
                "application/json",
                br#"{"erreur":"route inconnue"}"#,
            );
        }
    }
    Ok(())
}

// ============================================================================
// 2. Transports abstraits : Client HTTP+JSON & Dossier partagé (repli)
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

/// Client HTTP/1.1 + JSON minimaliste vers `genofauna-lab grille-relais`.
pub struct TransportHttp {
    hote_port: String,
    timeout: Duration,
}

impl TransportHttp {
    pub fn nouveau(url: &str) -> Result<Self, String> {
        let sans_proto = url
            .trim()
            .strip_prefix("http://")
            .unwrap_or(url.trim())
            .trim_end_matches('/');
        if sans_proto.is_empty() || !sans_proto.contains(':') {
            return Err(format!(
                "adresse relais « {url} » invalide (attendu : http://hote:port ou hote:port)"
            ));
        }
        Ok(Self {
            hote_port: sans_proto.to_string(),
            timeout: Duration::from_secs(5),
        })
    }

    fn post_json<Req: Serialize, Resp: for<'de> Deserialize<'de>>(
        &self,
        chemin: &str,
        charge: &Req,
    ) -> Result<Resp, String> {
        let addrs: Vec<SocketAddr> = self
            .hote_port
            .to_socket_addrs()
            .map_err(|e| format!("résolution de « {} » : {e}", self.hote_port))?
            .collect();
        let addr = *addrs
            .first()
            .ok_or_else(|| format!("aucune adresse trouvée pour « {} »", self.hote_port))?;

        let mut flux = TcpStream::connect_timeout(&addr, self.timeout)
            .map_err(|e| format!("connexion au relais « {} » : {e}", self.hote_port))?;
        let _ = flux.set_read_timeout(Some(Duration::from_secs(10)));
        let _ = flux.set_write_timeout(Some(Duration::from_secs(10)));

        let corps = serde_json::to_vec(charge).map_err(|e| format!("sérialisation JSON : {e}"))?;
        let requete = format!(
            "POST {chemin} HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            self.hote_port,
            corps.len()
        );
        flux.write_all(requete.as_bytes())
            .and_then(|()| flux.write_all(&corps))
            .and_then(|()| flux.flush())
            .map_err(|e| format!("envoi HTTP vers {chemin} : {e}"))?;

        let mut reponse = Vec::new();
        flux.read_to_end(&mut reponse)
            .map_err(|e| format!("lecture réponse HTTP depuis {chemin} : {e}"))?;

        let sep = reponse
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .ok_or_else(|| "réponse HTTP mal formée (séparateur absent)".to_string())?;
        let entete = std::str::from_utf8(&reponse[..sep])
            .map_err(|_| "en-tête réponse HTTP non UTF-8".to_string())?;
        let premiere = entete.lines().next().unwrap_or("");
        if !premiere.contains(" 200 ") {
            return Err(format!("le relais a répondu « {premiere} » sur {chemin}"));
        }
        serde_json::from_slice(&reponse[sep + 4..])
            .map_err(|e| format!("réponse JSON invalide sur {chemin} : {e}"))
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
}

/// Exécute la commande `genofauna-lab grille-relais`.
pub fn commande_grille_relais(opt: &OptionsGrilleRelais) -> Result<(), String> {
    let arret = Arc::new(AtomicBool::new(false));
    let mut serveur = demarrer_serveur_relais(&opt.ecoute, opt.capacite_file, Arc::clone(&arret))?;
    println!(
        "Relais Grille Genofauna (v{VERSION_PROTOCOLE_GRILLE}) en écoute sur http://{}/",
        serveur.adresse
    );
    println!(
        "  Tableau de bord : http://{}/  |  JSON : http://{}/etat  |  Santé : http://{}/sante",
        serveur.adresse, serveur.adresse, serveur.adresse
    );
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

    let mut transport: Box<dyn TransportGrille> = match (&opt.relais, &opt.dossier_partage) {
        (Some(url), None) => Box::new(TransportHttp::nouveau(url)?),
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

    let mut config = charger_config_archipel(&opt.config)?;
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
            let emigrants = selectionner_emigrants(
                &archipel,
                &noeud_id,
                opt.migrants_par_echange,
                numero_echange,
            );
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
        assert!(html.contains("200 OK") && html.contains("Genofauna — Mode Grille"));

        serveur.arreter();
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
}
