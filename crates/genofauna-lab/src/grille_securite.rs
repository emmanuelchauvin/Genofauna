//! Sécurité, persistance, anti-triche, parcelles 96, Hall of Fame et tableau
//! de bord Web live du relais public « Grande Grille Citoyenne » (étape 15b/15c).

use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use genofauna_core::Genome;
use serde::{Deserialize, Serialize};

use crate::archipel::ecrire_json_atomique;
use crate::grille::{BilanNoeud, MigrantGrille, VERSION_PROTOCOLE_GRILLE};
use crate::score::{RadarSixAxes, RapportScoreIg, nom_palier};

/// Plafond anti-bloat sur les câbles d'un migrant entrant en Grille publique.
pub const MAX_CABLES_MIGRANT_PUBLIC: usize = 1024;
/// Plafond anti-bloat sur les neurones cachés d'un migrant entrant en Grille publique.
pub const MAX_CACHES_MIGRANT_PUBLIC: usize = 128;
/// Nombre total de parcelles sur la Planète Genofauna (cohérent avec Unity `Planete96`).
pub const NB_PARCELLES_PLANETE: usize = 96;
/// Durée d'inactivité (s) avant qu'une parcelle redevienne libre pour un autre nœud.
pub const EXPIRATION_PARCELLE_S: u64 = 900;
/// Génération minimale exigée pour tout record évolutif (bloque les génomes faits main à gén. 0).
pub const GENERATION_MIN_RECORD: u32 = 5;

static COMPTEUR_JETONS: AtomicU64 = AtomicU64::new(1);

pub fn unix_secs_maintenant() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Nettoie et valide un pseudo de contributeur (`1..=32` caractères sûrs).
pub fn nettoyer_pseudo(brut: &str) -> Result<String, String> {
    let propre = brut.trim();
    if propre.is_empty() || propre.len() > 32 {
        return Err("le pseudo doit contenir entre 1 et 32 caractères".to_string());
    }
    if !propre
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
    {
        return Err("pseudo invalide : utiliser uniquement [a-zA-Z0-9._-]".to_string());
    }
    Ok(propre.to_string())
}

/// Échappe le HTML pour empêcher toute injection XSS sur le tableau de bord Web.
pub fn echapper_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// Empreinte salée 128 bits (double FNV-1a) pour ne jamais stocker de jetons en clair.
pub fn hacher_jeton(sel: &str, jeton: &str) -> String {
    let h1 = fnv1a_64(&format!("{sel}:{jeton}:gf1"));
    let h2 = fnv1a_64(&format!("gf2:{jeton}:{sel}"));
    format!("{h1:016x}{h2:016x}")
}

fn fnv1a_64(texte: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in texte.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Valide strictement un migrant entrant sur la Grille publique (anti-bloat + intégrité).
pub fn valider_migrant_public(m: &MigrantGrille) -> Result<(), String> {
    m.creature
        .valider()
        .map_err(|e| format!("créature exportée invalide : {e}"))?;
    if m.creature.genome.cables.len() > MAX_CABLES_MIGRANT_PUBLIC {
        return Err(format!(
            "migrant rejeté (bloat câbles : {} > {MAX_CABLES_MIGRANT_PUBLIC})",
            m.creature.genome.cables.len()
        ));
    }
    if m.creature.genome.neurones_caches.len() > MAX_CACHES_MIGRANT_PUBLIC {
        return Err(format!(
            "migrant rejeté (bloat cachés : {} > {MAX_CACHES_MIGRANT_PUBLIC})",
            m.creature.genome.neurones_caches.len()
        ));
    }
    Ok(())
}

// ============================================================================
// 1. Authentification, jetons & réputation des contributeurs
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InfoContributeur {
    pub pseudo: String,
    pub hash_jeton: String,
    pub cree_unix_s: u64,
    pub reputation: u32,
    pub cycles_valides: u64,
    pub migrants_acceptes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistreJetons {
    pub sel: String,
    pub contributeurs: BTreeMap<String, InfoContributeur>,
}

impl Default for RegistreJetons {
    fn default() -> Self {
        let graine = unix_secs_maintenant() ^ u64::from(std::process::id()).rotate_left(17);
        Self {
            sel: format!("{graine:016x}"),
            contributeurs: BTreeMap::new(),
        }
    }
}

impl RegistreJetons {
    /// Inscrit un contributeur et renvoie `(pseudo_propre, jeton_en_clair)`.
    pub fn inscrire(&mut self, pseudo_brut: &str) -> Result<(String, String), String> {
        let pseudo = nettoyer_pseudo(pseudo_brut)?;
        let seq = COMPTEUR_JETONS.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0u128, |d| d.as_nanos());
        let mut s = (nanos as u64)
            ^ ((nanos >> 64) as u64).rotate_left(13)
            ^ seq.wrapping_mul(0xbf58_476d_1ce4_e5b9)
            ^ u64::from(std::process::id()).wrapping_mul(0x94d0_49bb_1331_11eb);
        let mut splitmix = || {
            s = s.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = s;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^ (z >> 31)
        };
        let a = splitmix();
        let b = splitmix();
        let jeton = format!("gf_{a:016x}{b:016x}");
        let hash_jeton = hacher_jeton(&self.sel, &jeton);

        let info = InfoContributeur {
            pseudo: pseudo.clone(),
            hash_jeton: hash_jeton.clone(),
            cree_unix_s: unix_secs_maintenant(),
            reputation: 1,
            cycles_valides: 0,
            migrants_acceptes: 0,
        };
        self.contributeurs.insert(hash_jeton, info);
        Ok((pseudo, jeton))
    }

    /// Ajoute un jeton prédéfini (pratique pour `--jeton-admin` ou tests).
    pub fn enregistrer_jeton_fixe(&mut self, pseudo: &str, jeton: &str) -> Result<(), String> {
        let pseudo = nettoyer_pseudo(pseudo)?;
        let hash_jeton = hacher_jeton(&self.sel, jeton);
        self.contributeurs.insert(
            hash_jeton.clone(),
            InfoContributeur {
                pseudo,
                hash_jeton,
                cree_unix_s: unix_secs_maintenant(),
                reputation: 10,
                cycles_valides: 10,
                migrants_acceptes: 0,
            },
        );
        Ok(())
    }

    pub fn verifier_jeton(&self, jeton: &str) -> Option<&InfoContributeur> {
        let h = hacher_jeton(&self.sel, jeton.trim());
        self.contributeurs.get(&h)
    }

    pub fn crediter_cycle(&mut self, jeton: &str, energie_exacte: bool, acceptes: u64) {
        let h = hacher_jeton(&self.sel, jeton.trim());
        if let Some(info) = self.contributeurs.get_mut(&h) {
            if energie_exacte {
                info.cycles_valides += 1;
                info.migrants_acceptes += acceptes;
                if info.reputation < 100 {
                    info.reputation += 1;
                }
            } else {
                info.reputation = info.reputation.saturating_sub(3);
            }
        }
    }
}

/// Quota de migrants acceptés par cycle selon la réputation du contributeur
/// (quarantaine progressive des nouveaux nœuds).
pub fn quota_migrants_par_reputation(reputation: u32) -> usize {
    match reputation {
        0..=2 => 2,
        3..=9 => 8,
        _ => 32,
    }
}

// ============================================================================
// 2. Limitation de débit (rate-limiting par fenêtre glissante 60 s)
// ============================================================================

#[derive(Debug, Default)]
pub struct LimiteurDebit {
    max_par_minute: usize,
    fenetres: BTreeMap<String, VecDeque<u64>>,
}

impl LimiteurDebit {
    pub fn nouveau(max_par_minute: usize) -> Self {
        Self {
            max_par_minute: max_par_minute.max(4),
            fenetres: BTreeMap::new(),
        }
    }

    /// Renvoie `true` si la requête est autorisée, `false` si le quota est dépassé (`429`).
    pub fn autoriser(&mut self, cle: &str, maintenant_s: u64) -> bool {
        let q = self.fenetres.entry(cle.to_string()).or_default();
        while let Some(&ts) = q.front() {
            if maintenant_s.saturating_sub(ts) >= 60 {
                q.pop_front();
            } else {
                break;
            }
        }
        if q.len() >= self.max_par_minute {
            return false;
        }
        q.push_back(maintenant_s);
        true
    }
}

// ============================================================================
// 3. Planète 96 parcelles (attribution dynamique)
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EtatParcelle {
    pub id: u32,
    pub biome: String,
    pub noeud_id: Option<String>,
    pub pseudo: Option<String>,
    pub dernier_contact_s: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaneteParcelles {
    pub parcelles: Vec<EtatParcelle>,
}

impl Default for PlaneteParcelles {
    fn default() -> Self {
        const BIOMES: [&str; 4] = ["savane", "foret", "polaire", "aride"];
        let parcelles = (0..NB_PARCELLES_PLANETE)
            .map(|i| EtatParcelle {
                id: i as u32,
                biome: BIOMES[i % BIOMES.len()].to_string(),
                noeud_id: None,
                pseudo: None,
                dernier_contact_s: 0,
            })
            .collect();
        Self { parcelles }
    }
}

impl PlaneteParcelles {
    pub fn purger_expirees(&mut self, maintenant_s: u64) {
        for p in &mut self.parcelles {
            if p.noeud_id.is_some()
                && maintenant_s.saturating_sub(p.dernier_contact_s) > EXPIRATION_PARCELLE_S
            {
                p.noeud_id = None;
                p.pseudo = None;
                p.dernier_contact_s = 0;
            }
        }
    }

    pub fn assigner(&mut self, noeud_id: &str, pseudo: &str, maintenant_s: u64) -> EtatParcelle {
        self.purger_expirees(maintenant_s);
        if let Some(p) = self
            .parcelles
            .iter_mut()
            .find(|p| p.noeud_id.as_deref() == Some(noeud_id))
        {
            p.pseudo = Some(pseudo.to_string());
            p.dernier_contact_s = maintenant_s;
            return p.clone();
        }
        if let Some(p) = self.parcelles.iter_mut().find(|p| p.noeud_id.is_none()) {
            p.noeud_id = Some(noeud_id.to_string());
            p.pseudo = Some(pseudo.to_string());
            p.dernier_contact_s = maintenant_s;
            return p.clone();
        }
        // Si toutes les 96 parcelles sont occupées, partage la plus ancienne.
        let p = self
            .parcelles
            .iter_mut()
            .min_by_key(|p| p.dernier_contact_s)
            .expect("96 parcelles non vides");
        p.noeud_id = Some(noeud_id.to_string());
        p.pseudo = Some(pseudo.to_string());
        p.dernier_contact_s = maintenant_s;
        p.clone()
    }

    pub fn rafraichir_noeud(&mut self, noeud_id: &str, maintenant_s: u64) {
        if let Some(p) = self
            .parcelles
            .iter_mut()
            .find(|p| p.noeud_id.as_deref() == Some(noeud_id))
        {
            p.dernier_contact_s = maintenant_s;
        }
    }

    pub fn nombre_actives(&self, maintenant_s: u64) -> usize {
        self.parcelles
            .iter()
            .filter(|p| {
                p.noeud_id.is_some()
                    && maintenant_s.saturating_sub(p.dernier_contact_s) <= EXPIRATION_PARCELLE_S
            })
            .count()
    }
}

// ============================================================================
// 4. Certificat anti-triche & Hall of Fame vérifié
// ============================================================================

/// Soumission d'un génome candidat à un record `IG` sur la Grande Grille.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CertificatRecord {
    pub pseudo: String,
    pub noeud_id: String,
    #[serde(default)]
    pub parcelle_id: Option<u32>,
    pub genome: Genome,
    pub generation: u32,
    pub fondateur: u64,
    pub temps_simule_s: f64,
    pub config_nom: String,
    pub empreinte_monde: String,
    #[serde(default)]
    pub ig_estime_client: u32,
}

/// Pré-validation anti-triche immédiate avant calcul serveur `score`.
pub fn prevalider_certificat(cert: &CertificatRecord) -> Result<(), String> {
    let _ = nettoyer_pseudo(&cert.pseudo)?;
    cert.genome
        .valider()
        .map_err(|e| format!("génome candidat invalide : {e}"))?;
    if cert.genome.cables.len() > MAX_CABLES_MIGRANT_PUBLIC {
        return Err("génome candidat dépasse la limite anti-bloat de câbles".to_string());
    }
    if cert.genome.neurones_caches.len() > MAX_CACHES_MIGRANT_PUBLIC {
        return Err("génome candidat dépasse la limite anti-bloat de neurones cachés".to_string());
    }
    if cert.generation < GENERATION_MIN_RECORD {
        return Err(format!(
            "rejet anti-triche : génération {} < {GENERATION_MIN_RECORD} (les génomes faits main ou non évolués ne sont pas éligibles au Hall of Fame)",
            cert.generation
        ));
    }
    if !cert.temps_simule_s.is_finite() || cert.temps_simule_s <= 0.0 {
        return Err("temps_simule_s invalide dans le certificat".to_string());
    }
    Ok(())
}

/// Entrée vérifiée et horodatée du Hall of Fame mondial.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntreeHallOfFame {
    pub id: u64,
    pub pseudo: String,
    pub noeud_id: String,
    pub parcelle_id: Option<u32>,
    pub horodatage_unix_s: u64,
    pub generation: u32,
    pub temps_simule_s: f64,
    pub ig_total: u32,
    pub palier_atteint: u8,
    pub nom_palier: String,
    pub empreinte_genome: String,
    pub radar: RadarSixAxes,
    pub cic_bits: f32,
    pub ratio_survie: f64,
    pub cables_actifs: usize,
    pub neurones_caches: usize,
    pub statut_verif: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HallOfFame {
    pub prochain_id: u64,
    pub records_verifies: u64,
    pub records_rejetes: u64,
    pub entrees: Vec<EntreeHallOfFame>,
}

impl HallOfFame {
    pub fn enregistrer_verifie(
        &mut self,
        cert: &CertificatRecord,
        rapport: &RapportScoreIg,
        dossier_records: Option<&Path>,
    ) -> EntreeHallOfFame {
        self.prochain_id += 1;
        let id = self.prochain_id;
        self.records_verifies += 1;

        let entree = EntreeHallOfFame {
            id,
            pseudo: cert.pseudo.clone(),
            noeud_id: cert.noeud_id.clone(),
            parcelle_id: cert.parcelle_id,
            horodatage_unix_s: unix_secs_maintenant(),
            generation: cert.generation,
            temps_simule_s: cert.temps_simule_s,
            ig_total: rapport.ig_total,
            palier_atteint: rapport.palier_atteint,
            nom_palier: rapport.nom_palier.clone(),
            empreinte_genome: rapport.empreinte_genome.clone(),
            radar: rapport.radar,
            cic_bits: rapport.epreuves.cic_bits,
            ratio_survie: rapport.epreuves.ratio_survie,
            cables_actifs: rapport.epreuves.cables_actifs,
            neurones_caches: rapport.epreuves.neurones_caches,
            statut_verif: "verifie".to_string(),
        };

        if let Some(dir) = dossier_records {
            let _ = fs::create_dir_all(dir);
            let _ =
                ecrire_json_atomique(&dir.join(format!("record-{id}-genome.json")), &cert.genome);
            let _ = ecrire_json_atomique(&dir.join(format!("record-{id}-rapport.json")), rapport);
        }

        // Déduplique sur l'empreinte du génome en gardant le meilleur score.
        if let Some(existante) = self
            .entrees
            .iter_mut()
            .find(|e| e.empreinte_genome == entree.empreinte_genome)
        {
            if entree.ig_total > existante.ig_total {
                *existante = entree.clone();
            }
        } else {
            self.entrees.push(entree.clone());
        }
        self.entrees.sort_by(|a, b| {
            b.ig_total
                .cmp(&a.ig_total)
                .then_with(|| a.horodatage_unix_s.cmp(&b.horodatage_unix_s))
        });
        self.entrees.truncate(50);
        entree
    }

    pub fn champion_mondial(&self) -> Option<&EntreeHallOfFame> {
        self.entrees.first()
    }
}

// ============================================================================
// 5. Persistance atomique du relais (`--etat-dir`)
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstantanePersistanceRelais {
    pub version_protocole: u32,
    pub echanges_totaux: u64,
    pub heures_simulees_cumul: f64,
    pub bedau_nouv_total: u64,
    pub file: Vec<MigrantGrille>,
    pub noeuds: BTreeMap<String, BilanNoeud>,
}

pub fn sauver_persistance(
    dir: &Path,
    inst: &InstantanePersistanceRelais,
    parcelles: &PlaneteParcelles,
    hof: &HallOfFame,
    jetons: &RegistreJetons,
) -> Result<(), String> {
    fs::create_dir_all(dir)
        .map_err(|e| format!("impossible de créer '{}' : {e}", dir.display()))?;
    ecrire_json_atomique(&dir.join("etat-relais.json"), inst)?;
    ecrire_json_atomique(&dir.join("parcelles-96.json"), parcelles)?;
    ecrire_json_atomique(&dir.join("hall-of-fame.json"), hof)?;
    ecrire_json_atomique(&dir.join("jetons.json"), jetons)?;
    Ok(())
}

pub fn charger_json_optionnel<T: for<'de> Deserialize<'de>>(chemin: &Path) -> Option<T> {
    let txt = fs::read_to_string(chemin).ok()?;
    serde_json::from_str(&txt).ok()
}

pub fn chemin_genome_record(etat_dir: &Path, id: u64) -> PathBuf {
    etat_dir
        .join("records")
        .join(format!("record-{id}-genome.json"))
}

// ============================================================================
// 6. Contrat JSON public (`GET /api/tableau-de-bord`) & Page Web live (`GET /`)
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TableauDeBordPublic {
    pub version_protocole: u32,
    pub version_moteur: String,
    pub mode_public: bool,
    pub record_ig_mondial: u32,
    pub palier_mondial: u8,
    pub nom_palier_mondial: String,
    pub radar_champion: RadarSixAxes,
    pub noeuds_actifs: usize,
    pub parcelles_actives: usize,
    pub parcelles_totales: usize,
    pub migrants_en_file: usize,
    pub echanges_totaux: u64,
    pub heures_simulees_totales: f64,
    pub bedau_innovations_totales: u64,
    pub records_verifies: u64,
    pub records_rejetes: u64,
    pub hall_of_fame: Vec<EntreeHallOfFame>,
    pub parcelles: Vec<EtatParcelle>,
    pub noeuds: Vec<BilanNoeud>,
}

fn svg_radar_6_axes(r: &RadarSixAxes) -> String {
    let cx = 110.0f32;
    let cy = 105.0f32;
    let rmax = 72.0f32;
    let vals = [r.eco, r.adapt, r.comm, r.soc, r.outil, r.cult];
    let labels = ["Éco", "Adapt", "Comm", "Soc", "Outil", "Cult"];

    let point = |i: usize, frac: f32| -> (f32, f32) {
        let ang = -std::f32::consts::FRAC_PI_2 + (i as f32) * std::f32::consts::TAU / 6.0;
        (cx + rmax * frac * ang.cos(), cy + rmax * frac * ang.sin())
    };

    let mut grille = String::new();
    for niv in [0.33f32, 0.66, 1.0] {
        let pts: Vec<String> = (0..6)
            .map(|i| {
                let (x, y) = point(i, niv);
                format!("{x:.1},{y:.1}")
            })
            .collect();
        grille.push_str(&format!(
            "<polygon points='{}' fill='none' stroke='#334155' stroke-width='1'/>",
            pts.join(" ")
        ));
    }
    let mut axes = String::new();
    for (i, lbl) in labels.iter().enumerate() {
        let (x, y) = point(i, 1.0);
        let (lx, ly) = point(i, 1.24);
        axes.push_str(&format!(
            "<line x1='{cx}' y1='{cy}' x2='{x:.1}' y2='{y:.1}' stroke='#334155' stroke-width='1'/>\
             <text x='{lx:.1}' y='{ly:.1}' fill='#94a3b8' font-size='10' text-anchor='middle' dominant-baseline='middle'>{lbl}</text>"
        ));
    }
    let poly_pts: Vec<String> = vals
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let (x, y) = point(i, (v.clamp(0.0, 100.0) / 100.0).max(0.04));
            format!("{x:.1},{y:.1}")
        })
        .collect();

    format!(
        "<svg viewBox='0 0 220 210' width='220' height='210'>{grille}{axes}\
         <polygon points='{}' fill='rgba(56,189,248,0.28)' stroke='#38bdf8' stroke-width='2'/></svg>",
        poly_pts.join(" ")
    )
}

/// Génère le tableau de bord HTML/CSS/SVG autonome de la Grande Grille Citoyenne.
pub fn page_html_tableau_de_bord(tb: &TableauDeBordPublic) -> String {
    let pct_jauge = ((tb.record_ig_mondial as f32) / 100.0).clamp(0.0, 100.0);
    let prochain_seuil = ((u32::from(tb.palier_mondial) + 1) * 1_000).min(10_000);
    let manque = prochain_seuil.saturating_sub(tb.record_ig_mondial);

    let mut jalons_html = String::new();
    for p in 0..=9u8 {
        let actif = if p <= tb.palier_mondial {
            "jalon ok"
        } else {
            "jalon"
        };
        let lib = if p == 9 {
            "P9 ★".to_string()
        } else {
            format!("P{p}")
        };
        jalons_html.push_str(&format!(
            "<div class='{actif}' title='{}'>{lib}<br><span>{}k</span></div>",
            echapper_html(nom_palier(p)),
            p
        ));
    }

    let mut parcelles_html = String::new();
    for p in &tb.parcelles {
        let active = p.noeud_id.is_some();
        let cls = format!("parc {}{}", p.biome, if active { " active" } else { "" });
        let tip = if let Some(ref ps) = p.pseudo {
            format!("#{} ({}) · {}", p.id + 1, p.biome, echapper_html(ps))
        } else {
            format!("#{} ({}) · libre", p.id + 1, p.biome)
        };
        parcelles_html.push_str(&format!("<div class='{cls}' title='{tip}'></div>"));
    }

    let mut hof_html = String::new();
    for (idx, e) in tb.hall_of_fame.iter().take(15).enumerate() {
        hof_html.push_str(&format!(
            "<tr><td>#{}</td><td><b>{} IG</b></td><td>P{}</td><td>{}</td><td>gén. {}</td><td>{:.3} b</td><td>×{:.2}</td><td><a href='/api/records/{}/genome.json'>JSON</a></td></tr>",
            idx + 1,
            e.ig_total,
            e.palier_atteint,
            echapper_html(&e.pseudo),
            e.generation,
            e.cic_bits,
            e.ratio_survie,
            e.id
        ));
    }
    if hof_html.is_empty() {
        hof_html.push_str(
            "<tr><td colspan='8' style='text-align:center;color:#94a3b8'>Aucun record vérifié soumis sur ce relais pour le moment.</td></tr>",
        );
    }

    let mut noeuds_html = String::new();
    for n in &tb.noeuds {
        let ok = if n.energie_exacte { "OK" } else { "ALERTE" };
        noeuds_html.push_str(&format!(
            "<tr><td><b>{}</b></td><td>{:.2} h</td><td>{}</td><td>{:.1}</td><td>{:.1}</td><td>{} (+{})</td><td>+{} / -{}</td><td>{}</td></tr>",
            echapper_html(&n.noeud_id),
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
    if noeuds_html.is_empty() {
        noeuds_html.push_str(
            "<tr><td colspan='8' style='text-align:center;color:#94a3b8'>En attente de nœuds volontaires…</td></tr>",
        );
    }

    let radar_svg = svg_radar_6_axes(&tb.radar_champion);
    let badge_mode = if tb.mode_public {
        "Relais Public Sécurisé"
    } else {
        "Relais LAN / Privé"
    };

    format!(
        "<!DOCTYPE html><html lang='fr'><head><meta charset='utf-8'><meta http-equiv='refresh' content='10'>\
<title>Genofauna — Grande Grille Citoyenne ({} IG)</title><style>\
body{{font-family:system-ui,-apple-system,sans-serif;background:#0b1220;color:#e2e8f0;margin:0;padding:1.5rem 2rem;}}\
h1{{color:#38bdf8;margin:0 0 .25rem 0;font-size:1.65rem;}} h2{{color:#7dd3fc;font-size:1.05rem;margin:0 0 .75rem 0;}}\
a{{color:#38bdf8;}} .meta{{color:#94a3b8;font-size:.9rem;margin-bottom:1.25rem;}}\
.grid2{{display:grid;grid-template-columns:2fr 1fr;gap:1rem;margin-bottom:1.25rem;}}\
.card{{background:#131c31;border:1px solid #1e293b;border-radius:10px;padding:1rem 1.2rem;}}\
.kpis{{display:grid;grid-template-columns:repeat(5,1fr);gap:.75rem;margin-bottom:1.25rem;}}\
.kpi{{background:#131c31;border:1px solid #1e293b;border-radius:8px;padding:.7rem .9rem;}}\
.kpi .v{{font-size:1.3rem;font-weight:700;color:#f8fafc;}} .kpi .l{{font-size:.78rem;color:#94a3b8;}}\
.jauge-bar{{height:22px;background:#0b1220;border-radius:999px;overflow:hidden;border:1px solid #334155;margin:.6rem 0;}}\
.jauge-fill{{height:100%;background:linear-gradient(90deg,#22c55e,#38bdf8,#a855f7);width:{pct_jauge:.1}%;}}\
.jalons{{display:grid;grid-template-columns:repeat(10,1fr);gap:4px;margin-top:.5rem;}}\
.jalon{{text-align:center;font-size:.72rem;padding:4px 2px;border-radius:6px;background:#0b1220;color:#64748b;border:1px solid #1e293b;}}\
.jalon.ok{{background:#0f2942;color:#7dd3fc;border-color:#0284c7;font-weight:600;}}\
.parcelles{{display:grid;grid-template-columns:repeat(16,1fr);gap:3px;}}\
.parc{{height:14px;border-radius:3px;opacity:.35;}} .parc.active{{opacity:1;box-shadow:0 0 6px #38bdf8;}}\
.parc.savane{{background:#eab308;}} .parc.foret{{background:#22c55e;}} .parc.polaire{{background:#38bdf8;}} .parc.aride{{background:#f97316;}}\
table{{border-collapse:collapse;width:100%;font-size:.86rem;}} th,td{{padding:.55rem .7rem;text-align:left;border-bottom:1px solid #1e293b;}}\
th{{color:#7dd3fc;background:#0b1220;}}\
</style></head><body>\
<h1>Genofauna — Grande Grille Citoyenne</h1>\
<p class='meta'>{badge_mode} · Protocole v{VERSION_PROTOCOLE_GRILLE} · Moteur {} · <a href='/api/tableau-de-bord'>API JSON</a> · <a href='/api/hall-of-fame'>Hall of Fame JSON</a> · <a href='/etat'>État brut</a></p>\
<div class='kpis'>\
<div class='kpi'><div class='v'>{} IG</div><div class='l'>Record mondial vérifié</div></div>\
<div class='kpi'><div class='v'>{} / {}</div><div class='l'>Parcelles actives</div></div>\
<div class='kpi'><div class='v'>{:.1} h</div><div class='l'>Heures simulées cumulées</div></div>\
<div class='kpi'><div class='v'>{}</div><div class='l'>Innovations de Bedau</div></div>\
<div class='kpi'><div class='v'>{}</div><div class='l'>Échanges de migrants ({} en file)</div></div>\
</div>\
<div class='grid2'>\
<div class='card'>\
<h2>Échelle officielle des 10 Paliers — Indice Genofauna (0 → 10 000 IG)</h2>\
<div><b>{}</b> — <b>{} IG</b> (+{} IG avant le seuil {} IG)</div>\
<div class='jauge-bar'><div class='jauge-fill'></div></div>\
<div class='jalons'>{jalons_html}</div>\
<h2 style='margin-top:1.1rem'>Planète partagée — 96 parcelles (Savane · Forêt · Polaire · Aride)</h2>\
<div class='parcelles'>{parcelles_html}</div>\
</div>\
<div class='card' style='display:flex;flex-direction:column;align-items:center;justify-content:center'>\
<h2>Radar 6 axes du champion</h2>{radar_svg}\
<div style='font-size:.78rem;color:#94a3b8;margin-top:.3rem'>Records vérifiés : {} · Rejetés : {}</div>\
</div></div>\
<div class='card' style='margin-bottom:1.25rem'><h2>Hall of Fame vérifié (anti-triche déterministe)</h2>\
<table><thead><tr><th>Rang</th><th>Score IG</th><th>Palier</th><th>Découvreur</th><th>Génération</th><th>CIC causal</th><th>Survie</th><th>Génome</th></tr></thead><tbody>{hof_html}</tbody></table></div>\
<div class='card'><h2>Nœuds volontaires connectés ({})</h2>\
<table><thead><tr><th>Nœud</th><th>Temps simulé</th><th>Pop.</th><th>Espèces</th><th>MODES</th><th>Bedau (tot/+nouv)</th><th>Migrants</th><th>Énergie</th></tr></thead><tbody>{noeuds_html}</tbody></table></div>\
</body></html>",
        tb.record_ig_mondial,
        echapper_html(&tb.version_moteur),
        tb.record_ig_mondial,
        tb.parcelles_actives,
        tb.parcelles_totales,
        tb.heures_simulees_totales,
        tb.bedau_innovations_totales,
        tb.echanges_totaux,
        tb.migrants_en_file,
        echapper_html(&tb.nom_palier_mondial),
        tb.record_ig_mondial,
        manque,
        prochain_seuil,
        tb.records_verifies,
        tb.records_rejetes,
        tb.noeuds.len(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use genofauna_core::ConfigCreatures;

    #[test]
    fn jetons_inscription_verification_et_reputation() {
        let mut reg = RegistreJetons::default();
        let (pseudo, jeton) = reg.inscrire("Emmanuel_01").unwrap();
        assert_eq!(pseudo, "Emmanuel_01");
        assert!(jeton.starts_with("gf_"));
        assert!(reg.verifier_jeton(&jeton).is_some());
        assert!(reg.verifier_jeton("gf_faux").is_none());
        assert_eq!(quota_migrants_par_reputation(1), 2);
        for _ in 0..10 {
            reg.crediter_cycle(&jeton, true, 4);
        }
        let info = reg.verifier_jeton(&jeton).unwrap();
        assert!(info.reputation >= 10);
        assert_eq!(quota_migrants_par_reputation(info.reputation), 32);
    }

    #[test]
    fn limiteur_debit_bloque_au_dela_du_plafond() {
        let mut lim = LimiteurDebit::nouveau(4);
        for _ in 0..4 {
            assert!(lim.autoriser("127.0.0.1", 1000));
        }
        assert!(!lim.autoriser("127.0.0.1", 1010));
        assert!(
            lim.autoriser("127.0.0.1", 1061),
            "fenêtre glissante expirée"
        );
    }

    #[test]
    fn parcelles_96_assignation_et_expiration() {
        let mut planete = PlaneteParcelles::default();
        assert_eq!(planete.parcelles.len(), 96);
        let p0 = planete.assigner("n1", "alice", 1000);
        let p1 = planete.assigner("n2", "bob", 1000);
        assert_ne!(p0.id, p1.id);
        assert_eq!(planete.assigner("n1", "alice", 1100).id, p0.id);
        assert_eq!(planete.nombre_actives(1100), 2);
        assert_eq!(planete.nombre_actives(3000), 0);
    }

    #[test]
    fn certificat_rejette_genome_fait_main_generation_zero() {
        let g = Genome::braitenberg(&ConfigCreatures::default());
        let cert = CertificatRecord {
            pseudo: "tricheur".to_string(),
            noeud_id: "pc-1".to_string(),
            parcelle_id: Some(0),
            genome: g,
            generation: 0,
            fondateur: 1,
            temps_simule_s: 3600.0,
            config_nom: "etape14e-stereo.toml".to_string(),
            empreinte_monde: "abc".to_string(),
            ig_estime_client: 1500,
        };
        let err = prevalider_certificat(&cert).unwrap_err();
        assert!(err.contains("anti-triche"), "{err}");
    }
}
