//! Sécurité, persistance, anti-triche, parcelles 96, Hall of Fame et tableau
//! de bord Web live du relais public « Grande Grille Citoyenne » (étape 15b/15c).

use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use genofauna_core::Genome;
use ring::hmac;
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;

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
/// Génération minimale exigée pour tout record évolutif (filtre heuristique sur métadonnées).
pub const GENERATION_MIN_RECORD: u32 = 5;
/// Taille en octets (256 bits) des secrets générés par le CSPRNG système (sel et jetons).
const OCTETS_ENTROPIE_JETON: usize = 32;
/// Plafond mémoire sur le nombre de jetons actifs (non révoqués) dans le registre.
pub const MAX_JETONS_ACTIFS: usize = 4096;
/// Préfixe d'erreur renvoyé quand le registre atteint `MAX_JETONS_ACTIFS` (→ HTTP `503`).
pub const ERREUR_PLAFOND_JETONS: &str = "plafond de contributeurs actifs atteint";

pub fn unix_secs_maintenant() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Formate un horodatage Unix (secondes) en `YYYY-MM-DD HH:MM UTC` sans dépendance externe.
/// Renvoie `"—"` si `unix_s == 0`.
pub fn formater_date_utc(unix_s: u64) -> String {
    if unix_s == 0 {
        return "—".to_string();
    }
    let jours = (unix_s / 86_400) as i64;
    let reste = unix_s % 86_400;
    let heure = reste / 3_600;
    let minute = (reste % 3_600) / 60;

    // Algorithme civil-from-days (Howard Hinnant) en calendrier grégorien proleptique.
    let z = jours + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let jour = doy - (153 * mp + 2) / 5 + 1;
    let mois = if mp < 10 { mp + 3 } else { mp - 9 };
    let annee = if mois <= 2 { y + 1 } else { y };

    format!("{annee:04}-{mois:02}-{jour:02} {heure:02}:{minute:02} UTC")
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

/// Encode une tranche d'octets en hexadécimal minuscule.
fn octets_vers_hex(octets: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(octets.len() * 2);
    for &b in octets {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// Génère `nb_octets` issus du générateur aléatoire cryptographique du système (CSPRNG).
fn generer_hex_csprng(nb_octets: usize) -> Result<String, String> {
    let rng = SystemRandom::new();
    let mut buf = vec![0u8; nb_octets];
    rng.fill(&mut buf)
        .map_err(|_| "échec du générateur aléatoire cryptographique système".to_string())?;
    Ok(octets_vers_hex(&buf))
}

/// Comparaison en temps constant de deux empreintes de jetons (`subtle::ConstantTimeEq`).
pub fn empreintes_egales_temps_constant(a: &str, b: &str) -> bool {
    bool::from(a.as_bytes().ct_eq(b.as_bytes()))
}

/// Empreinte cryptographique HMAC-SHA-256 (256 bits) pour ne jamais stocker de jetons en clair.
pub fn hacher_jeton(sel: &str, jeton: &str) -> String {
    let cle = hmac::Key::new(hmac::HMAC_SHA256, sel.as_bytes());
    let tag = hmac::sign(&cle, jeton.as_bytes());
    format!("hmac256:{}", octets_vers_hex(tag.as_ref()))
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
    /// Vrai si le jeton a été révoqué ou remplacé par rotation (refus immédiat `401`).
    #[serde(default)]
    pub revoque: bool,
    /// Vrai pour un jeton d'administration (`--jeton-admin`), autorisé à révoquer des jetons.
    #[serde(default)]
    pub est_admin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistreJetons {
    pub sel: String,
    pub contributeurs: BTreeMap<String, InfoContributeur>,
}

impl Default for RegistreJetons {
    fn default() -> Self {
        let sel = generer_hex_csprng(OCTETS_ENTROPIE_JETON)
            .expect("le CSPRNG système doit être disponible pour initialiser le relais");
        Self {
            sel,
            contributeurs: BTreeMap::new(),
        }
    }
}

impl RegistreJetons {
    /// Inscrit un contributeur avec un jeton CSPRNG 256 bits et renvoie `(pseudo_propre, jeton_en_clair)`.
    pub fn inscrire(&mut self, pseudo_brut: &str) -> Result<(String, String), String> {
        let actifs = self.contributeurs.values().filter(|i| !i.revoque).count();
        if actifs >= MAX_JETONS_ACTIFS {
            return Err(format!("{ERREUR_PLAFOND_JETONS} ({MAX_JETONS_ACTIFS})"));
        }
        let pseudo = nettoyer_pseudo(pseudo_brut)?;
        let secret = generer_hex_csprng(OCTETS_ENTROPIE_JETON)?;
        let jeton = format!("gf_{secret}");
        let hash_jeton = hacher_jeton(&self.sel, &jeton);

        let info = InfoContributeur {
            pseudo: pseudo.clone(),
            hash_jeton: hash_jeton.clone(),
            cree_unix_s: unix_secs_maintenant(),
            reputation: 1,
            cycles_valides: 0,
            migrants_acceptes: 0,
            revoque: false,
            est_admin: false,
        };
        self.contributeurs.insert(hash_jeton, info);
        Ok((pseudo, jeton))
    }

    /// Ajoute un jeton d'administration prédéfini (pour `--jeton-admin` ou tests).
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
                revoque: false,
                est_admin: true,
            },
        );
        Ok(())
    }

    /// Vérifie un jeton Bearer via HMAC-SHA-256, comparaison en temps constant et contrôle de révocation.
    pub fn verifier_jeton(&self, jeton: &str) -> Option<&InfoContributeur> {
        let h = hacher_jeton(&self.sel, jeton.trim());
        let info = self.contributeurs.get(&h)?;
        if info.revoque || !empreintes_egales_temps_constant(&info.hash_jeton, &h) {
            return None;
        }
        Some(info)
    }

    /// Indique si le jeton appartient à un administrateur actif du relais.
    pub fn est_admin(&self, jeton: &str) -> bool {
        self.verifier_jeton(jeton).is_some_and(|i| i.est_admin)
    }

    /// Rotation sécurisée d'un jeton actif : émet un nouveau jeton CSPRNG 256 bits,
    /// conserve la réputation et révoque immédiatement l'ancien jeton.
    pub fn renouveler_jeton(&mut self, ancien_jeton: &str) -> Result<(String, String), String> {
        let ancien_hash = hacher_jeton(&self.sel, ancien_jeton.trim());
        let ancien = self
            .contributeurs
            .get(&ancien_hash)
            .filter(|i| !i.revoque && empreintes_egales_temps_constant(&i.hash_jeton, &ancien_hash))
            .cloned()
            .ok_or_else(|| "jeton Bearer invalide ou révoqué".to_string())?;

        let secret = generer_hex_csprng(OCTETS_ENTROPIE_JETON)?;
        let nouveau_jeton = format!("gf_{secret}");
        let nouveau_hash = hacher_jeton(&self.sel, &nouveau_jeton);

        if let Some(entree_ancienne) = self.contributeurs.get_mut(&ancien_hash) {
            entree_ancienne.revoque = true;
        }
        let pseudo = ancien.pseudo.clone();
        self.contributeurs.insert(
            nouveau_hash.clone(),
            InfoContributeur {
                pseudo: pseudo.clone(),
                hash_jeton: nouveau_hash,
                cree_unix_s: unix_secs_maintenant(),
                reputation: ancien.reputation,
                cycles_valides: ancien.cycles_valides,
                migrants_acceptes: ancien.migrants_acceptes,
                revoque: false,
                est_admin: ancien.est_admin,
            },
        );
        Ok((pseudo, nouveau_jeton))
    }

    /// Révoque immédiatement un jeton donné en clair. Renvoie `true` s'il était actif.
    pub fn revoquer_jeton(&mut self, jeton: &str) -> bool {
        let h = hacher_jeton(&self.sel, jeton.trim());
        self.revoquer_par_hash(&h)
    }

    /// Révoque immédiatement un jeton identifié par son empreinte HMAC-SHA-256.
    pub fn revoquer_par_hash(&mut self, hash_jeton: &str) -> bool {
        let cible = hash_jeton.trim();
        if let Some(info) = self.contributeurs.get_mut(cible)
            && !info.revoque
            && empreintes_egales_temps_constant(&info.hash_jeton, cible)
        {
            info.revoque = true;
            return true;
        }
        false
    }

    /// Révoque tous les jetons actifs associés à `pseudo`. Renvoie le nombre de jetons révoqués.
    pub fn revoquer_pseudo(&mut self, pseudo: &str) -> usize {
        let cible = pseudo.trim();
        let mut n = 0usize;
        for info in self.contributeurs.values_mut() {
            if !info.revoque && info.pseudo == cible {
                info.revoque = true;
                n += 1;
            }
        }
        n
    }

    pub fn crediter_cycle(&mut self, jeton: &str, energie_exacte: bool, acceptes: u64) {
        let h = hacher_jeton(&self.sel, jeton.trim());
        if let Some(info) = self.contributeurs.get_mut(&h)
            && !info.revoque
            && empreintes_egales_temps_constant(&info.hash_jeton, &h)
        {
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
    /// Identifiant de profil Grille (`v2-pur`, `v2-hybride`, `v1-p23`, `v1-stereo`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profil: Option<String>,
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
///
/// Note de sécurité : le contrôle `generation >= GENERATION_MIN_RECORD` est un
/// filtre heuristique rapide sur une métadonnée déclarative du client ; la
/// véritable garantie anti-triche repose sur la ré-évaluation comportementale
/// déterministe côté serveur (`evaluer_score_genome`) et le contrôle anti-bloat.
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
    #[serde(default)]
    pub profil_grille: String,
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
        let date_utc = formater_date_utc(e.horodatage_unix_s);
        hof_html.push_str(&format!(
            "<tr><td>#{}</td><td><b>{} IG</b></td><td>P{}</td><td>{}</td><td><span data-i18n='gen_pfx'>gen.</span> {}</td><td>{:.3} b</td><td>×{:.2}</td><td class='hof-date' data-ts='{}' title='{}'>{}</td><td><a href='/api/records/{}/genome.json'>JSON</a></td></tr>",
            idx + 1,
            e.ig_total,
            e.palier_atteint,
            echapper_html(&e.pseudo),
            e.generation,
            e.cic_bits,
            e.ratio_survie,
            e.horodatage_unix_s,
            date_utc,
            date_utc,
            e.id
        ));
    }
    if hof_html.is_empty() {
        hof_html.push_str(
            "<tr><td colspan='9' style='text-align:center;color:#94a3b8' data-i18n='hof_empty'>No verified record submitted on this relay yet.</td></tr>",
        );
    }

    let mut noeuds_html = String::new();
    for n in &tb.noeuds {
        let ok = if n.energie_exacte { "OK" } else { "ALERT" };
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
            "<tr><td colspan='8' style='text-align:center;color:#94a3b8' data-i18n='nodes_empty'>Waiting for volunteer nodes…</td></tr>",
        );
    }

    let radar_svg = svg_radar_6_axes(&tb.radar_champion);
    let mode_key = if tb.mode_public {
        "mode_public"
    } else {
        "mode_lan"
    };
    let mode_en = if tb.mode_public {
        "Secure Public Relay"
    } else {
        "LAN / Private Relay"
    };
    let palier_idx = usize::from(tb.palier_mondial.min(9));

    format!(
        "<!DOCTYPE html><html lang='en'><head><meta charset='utf-8'><meta http-equiv='refresh' content='10'>\
<title>Genofauna — Citizen Compute Grid ({} IG)</title><style>\
body{{font-family:system-ui,-apple-system,sans-serif;background:#0b1220;color:#e2e8f0;margin:0;padding:1.5rem 2rem;}}\
.top{{display:flex;align-items:center;justify-content:space-between;gap:1rem;flex-wrap:wrap;}}\
.top-actions{{display:flex;gap:.5rem;align-items:center;}}\
.btn{{background:#131c31;color:#e2e8f0;border:1px solid #334155;border-radius:7px;padding:.38rem .75rem;font-size:.84rem;font-weight:600;cursor:pointer;text-decoration:none;}}\
.btn:hover{{border-color:#38bdf8;color:#38bdf8;}}\
h1{{color:#38bdf8;margin:0 0 .25rem 0;font-size:1.65rem;}} h2{{color:#7dd3fc;font-size:1.05rem;margin:0 0 .75rem 0;}}\
a{{color:#38bdf8;}} .meta{{color:#94a3b8;font-size:.9rem;margin:.25rem 0 1.25rem 0;}}\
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
.hof-date{{white-space:nowrap;}}\
@media(max-width:900px){{.grid2,.kpis{{grid-template-columns:1fr;}}}}\
</style></head><body>\
<div class='top'>\
<h1 data-i18n='title'>Genofauna — Citizen Compute Grid</h1>\
<div class='top-actions'>\
<a class='btn' href='https://genofauna.com' data-i18n='portal_link'>← genofauna.com</a>\
<button id='btn-lang' class='btn' type='button'>FR</button>\
</div></div>\
<p class='meta'><span data-i18n='{mode_key}'>{mode_en}</span> · <span data-i18n='proto'>Protocol</span> v{VERSION_PROTOCOLE_GRILLE} · <span data-i18n='profile_lbl'>Profile</span> <b>{}</b> · <span data-i18n='engine'>Engine</span> {} · <a href='/api/tableau-de-bord' data-i18n='api_json'>Dashboard API JSON</a> · <a href='/api/hall-of-fame'>Hall of Fame JSON</a> · <a href='/etat' data-i18n='raw_state'>Raw state</a></p>\
<div class='kpis'>\
<div class='kpi'><div class='v'>{} IG</div><div class='l' data-i18n='kpi_ig'>Verified world record</div></div>\
<div class='kpi'><div class='v'>{} / {}</div><div class='l' data-i18n='kpi_parcels'>Active parcels</div></div>\
<div class='kpi'><div class='v'>{:.1} h</div><div class='l' data-i18n='kpi_hours'>Cumulative simulated hours</div></div>\
<div class='kpi'><div class='v'>{}</div><div class='l' data-i18n='kpi_bedau'>Bedau innovations</div></div>\
<div class='kpi'><div class='v'>{}</div><div class='l'><span data-i18n='kpi_exch'>Migrant exchanges</span> ({} <span data-i18n='queued'>queued</span>)</div></div>\
</div>\
<div class='grid2'>\
<div class='card'>\
<h2 data-i18n='scale_h'>Official 10-Tier Cognitive Scale — Genofauna Index (0 → 10,000 IG)</h2>\
<div><b id='tier-name'>{}</b> — <b>{} IG</b> (+{} IG <span data-i18n='to_next'>to reach</span> {} IG)</div>\
<div class='jauge-bar'><div class='jauge-fill'></div></div>\
<div class='jalons'>{jalons_html}</div>\
<h2 style='margin-top:1.1rem' data-i18n='planet_h'>Shared Planet — 96 Parcels (Savanna · Forest · Polar · Arid)</h2>\
<div class='parcelles'>{parcelles_html}</div>\
</div>\
<div class='card' style='display:flex;flex-direction:column;align-items:center;justify-content:center'>\
<h2 data-i18n='radar_h'>Champion 6-Axis Radar</h2>{radar_svg}\
<div style='font-size:.78rem;color:#94a3b8;margin-top:.3rem'><span data-i18n='verif_lbl'>Verified records</span>: {} · <span data-i18n='rej_lbl'>Rejected</span>: {}</div>\
</div></div>\
<div class='card' style='margin-bottom:1.25rem'><h2 data-i18n='hof_h'>Verified Hall of Fame (Deterministic Server-Side Behavioral Verification)</h2>\
<table><thead><tr><th data-i18n='th_rank'>Rank</th><th data-i18n='th_ig'>IG Score</th><th data-i18n='th_tier'>Tier</th><th data-i18n='th_disc'>Discoverer</th><th data-i18n='th_gen'>Generation</th><th data-i18n='th_cic'>Causal CIC</th><th data-i18n='th_surv'>Survival</th><th data-i18n='th_date'>Date</th><th data-i18n='th_genome'>Genome</th></tr></thead><tbody>{hof_html}</tbody></table></div>\
<div class='card'><h2><span data-i18n='nodes_h'>Connected Volunteer Nodes</span> ({})</h2>\
<table><thead><tr><th data-i18n='th_node'>Node</th><th data-i18n='th_time'>Sim. Time</th><th data-i18n='th_pop'>Pop.</th><th data-i18n='th_sp'>Species</th><th>MODES</th><th data-i18n='th_bedau'>Bedau (tot/+new)</th><th data-i18n='th_mig'>Migrants</th><th data-i18n='th_energy'>Energy</th></tr></thead><tbody>{noeuds_html}</tbody></table></div>\
<script>(function(){{\
const D={{\
en:{{title:'Genofauna — Citizen Compute Grid',portal_link:'← genofauna.com',mode_public:'Secure Public Relay',mode_lan:'LAN / Private Relay',proto:'Protocol',profile_lbl:'Profile',engine:'Engine',api_json:'Dashboard API JSON',raw_state:'Raw state',kpi_ig:'Verified world record',kpi_parcels:'Active parcels',kpi_hours:'Cumulative simulated hours',kpi_bedau:'Bedau innovations',kpi_exch:'Migrant exchanges',queued:'queued',scale_h:'Official 10-Tier Cognitive Scale — Genofauna Index (0 → 10,000 IG)',to_next:'to reach',planet_h:'Shared Planet — 96 Parcels (Savanna · Forest · Polar · Arid)',radar_h:'Champion 6-Axis Radar',verif_lbl:'Verified records',rej_lbl:'Rejected',hof_h:'Verified Hall of Fame (Deterministic Server-Side Behavioral Verification)',th_rank:'Rank',th_ig:'IG Score',th_tier:'Tier',th_disc:'Discoverer',th_gen:'Generation',th_cic:'Causal CIC',th_surv:'Survival',th_date:'Date',th_genome:'Genome',gen_pfx:'gen.',hof_empty:'No verified record submitted on this relay yet.',nodes_h:'Connected Volunteer Nodes',th_node:'Node',th_time:'Sim. Time',th_pop:'Pop.',th_sp:'Species',th_bedau:'Bedau (tot/+new)',th_mig:'Migrants',th_energy:'Energy',nodes_empty:'Waiting for volunteer nodes…',tiers:['Tier 0 — Adaptive Organism (Insect / Fish)','Tier 1 — Causal Communication (Social Bird)','Tier 2 — Social Memory (Social Rodent)','Tier 3 — Simple Tool Use (Otter / Corvid)','Tier 4 — Role Cooperation (Wolf / Orca)','Tier 5 — Cumulative Culture (Cetacean / Crow)','Tier 6 — Compositional Language (Primate / Parrot)','Tier 7 — Chained Tools (Early Hominin)','Tier 8 — Theory of Mind (Late Hominid)','Tier 9 — Proto-Human Horizon ★']}},\
fr:{{title:'Genofauna — Grande Grille Citoyenne',portal_link:'← genofauna.com',mode_public:'Relais Public Sécurisé',mode_lan:'Relais LAN / Privé',proto:'Protocole',profile_lbl:'Profil',engine:'Moteur',api_json:'API Tableau de bord JSON',raw_state:'État brut',kpi_ig:'Record mondial vérifié',kpi_parcels:'Parcelles actives',kpi_hours:'Heures simulées cumulées',kpi_bedau:'Innovations de Bedau',kpi_exch:'Échanges de migrants',queued:'en file',scale_h:'Échelle officielle des 10 Paliers — Indice Genofauna (0 → 10 000 IG)',to_next:'avant le seuil',planet_h:'Planète partagée — 96 parcelles (Savane · Forêt · Polaire · Aride)',radar_h:'Radar 6 axes du champion',verif_lbl:'Records vérifiés',rej_lbl:'Rejetés',hof_h:'Hall of Fame (score comportemental vérifié serveur)',th_rank:'Rang',th_ig:'Score IG',th_tier:'Palier',th_disc:'Découvreur',th_gen:'Génération',th_cic:'CIC causal',th_surv:'Survie',th_date:'Date',th_genome:'Génome',gen_pfx:'gén.',hof_empty:'Aucun record vérifié soumis sur ce relais pour le moment.',nodes_h:'Nœuds volontaires connectés',th_node:'Nœud',th_time:'Temps simulé',th_pop:'Pop.',th_sp:'Espèces',th_bedau:'Bedau (tot/+nouv)',th_mig:'Migrants',th_energy:'Énergie',nodes_empty:'En attente de nœuds volontaires…',tiers:['Palier 0 — Organisme adaptatif (Insecte / Poisson)','Palier 1 — Communication causale (Oiseau grégaire)','Palier 2 — Mémoire sociale (Rongeur social)','Palier 3 — Outil simple (Loutre / Corvidé)','Palier 4 — Coopération à rôles (Loup / Orque)','Palier 5 — Culture cumulative (Cétacé / Corbeau)','Palier 6 — Langage compositionnel (Primate / Perroquet)','Palier 7 — Outils en chaîne (Homininé archaïque)','Palier 8 — Théorie de l’esprit (Hominidé tardif)','Palier 9 — Horizon Proto-Humain ★']}}\
}};\
let lang=localStorage.getItem('genofauna_lang')||'en';\
const pIdx={palier_idx};\
function apply(){{\
const t=D[lang]||D.en;document.documentElement.lang=lang;\
document.title=t.title+' ({} IG)';\
document.querySelectorAll('[data-i18n]').forEach(el=>{{const k=el.getAttribute('data-i18n');if(t[k])el.textContent=t[k];}});\
const tn=document.getElementById('tier-name');if(tn&&t.tiers[pIdx])tn.textContent=t.tiers[pIdx];\
document.querySelectorAll('.jalon').forEach((el,i)=>{{if(t.tiers[i])el.title=t.tiers[i];}});\
document.querySelectorAll('td.hof-date[data-ts]').forEach(el=>{{const ts=Number(el.getAttribute('data-ts'));if(Number.isFinite(ts)&&ts>0){{const d=new Date(ts*1000);if(!Number.isNaN(d.getTime())){{el.textContent=d.toLocaleString(lang==='fr'?'fr-FR':'en-GB',{{year:'numeric',month:'2-digit',day:'2-digit',hour:'2-digit',minute:'2-digit'}});}}}}}});\
const b=document.getElementById('btn-lang');if(b)b.textContent=lang==='en'?'FR':'EN';\
localStorage.setItem('genofauna_lang',lang);\
}}\
document.getElementById('btn-lang')?.addEventListener('click',()=>{{lang=lang==='en'?'fr':'en';apply();}});\
apply();\
}})();</script></body></html>",
        tb.record_ig_mondial,
        echapper_html(&tb.profil_grille),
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
        tb.record_ig_mondial,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use genofauna_core::ConfigCreatures;

    #[test]
    fn jetons_inscription_verification_et_reputation() {
        let mut reg = RegistreJetons::default();
        assert_eq!(
            reg.sel.len(),
            64,
            "le sel CSPRNG doit faire 256 bits (64 hex)"
        );
        let (pseudo, jeton) = reg.inscrire("Emmanuel_01").unwrap();
        assert_eq!(pseudo, "Emmanuel_01");
        assert!(jeton.starts_with("gf_"));
        assert_eq!(
            jeton.len(),
            3 + 64,
            "le jeton CSPRNG doit contenir 256 bits d'entropie (64 hex)"
        );
        let h = hacher_jeton(&reg.sel, &jeton);
        assert!(h.starts_with("hmac256:") && h.len() == "hmac256:".len() + 64);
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
    fn securite_csprng_hmac_rotation_et_revocation() {
        let mut reg1 = RegistreJetons::default();
        let reg2 = RegistreJetons::default();
        // Deux registres créés successivement doivent posséder des sels CSPRNG distincts.
        assert_ne!(reg1.sel, reg2.sel);

        let (_, tok_a) = reg1.inscrire("Alice").unwrap();
        let (_, tok_b) = reg1.inscrire("Alice").unwrap();
        assert_ne!(
            tok_a, tok_b,
            "deux jetons consécutifs doivent être distincts"
        );

        // HMAC-SHA-256 dépend strictement du sel et du jeton.
        assert_ne!(
            hacher_jeton(&reg1.sel, &tok_a),
            hacher_jeton(&reg2.sel, &tok_a)
        );
        assert_ne!(
            hacher_jeton(&reg1.sel, &tok_a),
            hacher_jeton(&reg1.sel, &tok_b)
        );
        assert!(empreintes_egales_temps_constant(
            "hmac256:abcd",
            "hmac256:abcd"
        ));
        assert!(!empreintes_egales_temps_constant(
            "hmac256:abcd",
            "hmac256:abce"
        ));

        // Crédit de réputation puis rotation : l'ancien jeton est révoqué, le nouveau hérite de la réputation.
        for _ in 0..5 {
            reg1.crediter_cycle(&tok_a, true, 2);
        }
        let (pseudo_rot, tok_a_v2) = reg1.renouveler_jeton(&tok_a).unwrap();
        assert_eq!(pseudo_rot, "Alice");
        assert_ne!(tok_a, tok_a_v2);
        assert!(
            reg1.verifier_jeton(&tok_a).is_none(),
            "l'ancien jeton doit être révoqué"
        );
        let info_v2 = reg1
            .verifier_jeton(&tok_a_v2)
            .expect("le nouveau jeton doit être valide");
        assert_eq!(info_v2.reputation, 6);
        assert_eq!(info_v2.cycles_valides, 5);
        assert!(
            reg1.renouveler_jeton(&tok_a).is_err(),
            "un jeton révoqué ne peut pas être renouvelé"
        );

        // Révocation par pseudo : révoque tous les jetons actifs restants (tok_a_v2 et tok_b).
        let n_rev = reg1.revoquer_pseudo("Alice");
        assert_eq!(n_rev, 2);
        assert!(reg1.verifier_jeton(&tok_a_v2).is_none());
        assert!(reg1.verifier_jeton(&tok_b).is_none());
        assert_eq!(reg1.revoquer_pseudo("Alice"), 0);

        // Jeton admin distinct d'un jeton utilisateur ordinaire.
        reg1.enregistrer_jeton_fixe("admin", "gf_secret_admin")
            .unwrap();
        assert!(reg1.est_admin("gf_secret_admin"));
        assert!(!reg1.est_admin(&tok_a_v2));
        assert!(reg1.revoquer_jeton("gf_secret_admin"));
        assert!(!reg1.est_admin("gf_secret_admin"));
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
            profil: None,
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

    #[test]
    fn registre_jetons_respecte_max_jetons_actifs() {
        let mut reg = RegistreJetons::default();
        for i in 0..MAX_JETONS_ACTIFS {
            reg.contributeurs.insert(
                format!("hmac256:test-{i}"),
                InfoContributeur {
                    pseudo: format!("u{i}"),
                    hash_jeton: format!("hmac256:test-{i}"),
                    cree_unix_s: 0,
                    reputation: 1,
                    cycles_valides: 0,
                    migrants_acceptes: 0,
                    revoque: false,
                    est_admin: false,
                },
            );
        }
        let err = reg.inscrire("TropTard").unwrap_err();
        assert!(err.contains(ERREUR_PLAFOND_JETONS), "{err}");

        // Révoquer une entrée libère immédiatement une place.
        assert!(reg.revoquer_par_hash("hmac256:test-0"));
        assert!(reg.inscrire("ApresLiberation").is_ok());
    }

    #[test]
    fn formater_date_utc_gere_zero_et_bissextile() {
        assert_eq!(formater_date_utc(0), "—");
        assert_eq!(formater_date_utc(1), "1970-01-01 00:00 UTC");
        assert_eq!(formater_date_utc(1_704_067_200), "2024-01-01 00:00 UTC");
        assert_eq!(formater_date_utc(1_709_217_300), "2024-02-29 14:35 UTC");
        assert_eq!(formater_date_utc(1_798_761_600), "2027-01-01 00:00 UTC");
    }

    #[test]
    fn page_html_affiche_colonne_date_hall_of_fame() {
        let radar = RadarSixAxes {
            eco: 0.0,
            adapt: 0.0,
            comm: 0.0,
            soc: 0.0,
            outil: 0.0,
            cult: 0.0,
        };
        let mut tb = TableauDeBordPublic {
            version_protocole: VERSION_PROTOCOLE_GRILLE,
            version_moteur: "0.19.0".to_string(),
            profil_grille: "v2-pur".to_string(),
            mode_public: true,
            record_ig_mondial: 0,
            palier_mondial: 0,
            nom_palier_mondial: nom_palier(0).to_string(),
            radar_champion: radar,
            noeuds_actifs: 0,
            parcelles_actives: 0,
            parcelles_totales: NB_PARCELLES_PLANETE,
            migrants_en_file: 0,
            echanges_totaux: 0,
            heures_simulees_totales: 0.0,
            bedau_innovations_totales: 0,
            records_verifies: 0,
            records_rejetes: 0,
            hall_of_fame: Vec::new(),
            parcelles: Vec::new(),
            noeuds: Vec::new(),
        };
        let html_vide = page_html_tableau_de_bord(&tb);
        assert!(html_vide.contains("th_date"));
        assert!(html_vide.contains("colspan='9'"));

        tb.hall_of_fame.push(EntreeHallOfFame {
            id: 1,
            pseudo: "Alice".to_string(),
            noeud_id: "pc-1".to_string(),
            parcelle_id: Some(0),
            horodatage_unix_s: 1_709_217_300,
            generation: 42,
            temps_simule_s: 3600.0,
            ig_total: 626,
            palier_atteint: 0,
            nom_palier: nom_palier(0).to_string(),
            empreinte_genome: "deadbeef".to_string(),
            radar,
            cic_bits: 0.401,
            ratio_survie: 2.20,
            cables_actifs: 12,
            neurones_caches: 2,
            statut_verif: "verifie".to_string(),
        });
        let html_plein = page_html_tableau_de_bord(&tb);
        assert!(html_plein.contains("data-ts='1709217300'"));
        assert!(html_plein.contains("2024-02-29 14:35 UTC"));
    }
}
