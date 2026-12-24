//! Client volontaire 1-commande « Genofauna@Home » (`genofauna-lab contribuer`, étape 15c).
//!
//! Permet à tout passionné de contribuer au calcul collectif de la Grande Grille
//! Citoyenne sans configuration TOML complexe :
//! - inscription automatique (jeton persistant dans `<dossier>/identite.json`) ;
//! - assignation dynamique d'une parcelle planétaire (`0..95`) ;
//! - limitation douce du nombre de cœurs CPU (`--cpu 10..100`) ;
//! - respect optionnel d'une plage horaire (`--horaires 23:00-07:00`) ;
//! - reprise automatique sur checkpoint entre deux sessions ;
//! - soumission automatique des candidats records (`CertificatRecord`) pour
//!   vérification indépendante du score `IG` côté relais.

use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use genofauna_core::genome::Classe;
use serde::{Deserialize, Serialize};

use crate::archipel::{charger_config_archipel, ecrire_json_atomique};
use crate::evolution::lire_entrees;
use crate::grille::{
    BilanNoeud, OptionsGrilleNoeud, TransportHttp, commande_grille_noeud,
    nettoyer_identifiant_noeud,
};
use crate::grille_securite::{
    CertificatRecord, GENERATION_MIN_RECORD, charger_json_optionnel, nettoyer_pseudo,
    unix_secs_maintenant,
};

/// Plage horaire autorisée (en minutes depuis minuit `[0 ; 1439]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlageHoraire {
    pub debut_min: u16,
    pub fin_min: u16,
}

/// Analyse une plage horaire au format `HH:MM-HH:MM` (ex. `23:00-07:00`).
pub fn parse_plage_horaire(texte: &str) -> Result<PlageHoraire, String> {
    let (a, b) = texte.trim().split_once('-').ok_or_else(|| {
        format!("plage horaire « {texte} » invalide : attendu HH:MM-HH:MM (ex. 23:00-07:00)")
    })?;
    let parse_hm = |s: &str| -> Result<u16, String> {
        let (hh, mm) = s
            .trim()
            .split_once(':')
            .ok_or_else(|| format!("heure « {s} » invalide (attendu HH:MM)"))?;
        let h: u16 = hh.parse().map_err(|_| format!("heure « {s} » invalide"))?;
        let m: u16 = mm
            .parse()
            .map_err(|_| format!("minutes « {s} » invalides"))?;
        if h >= 24 || m >= 60 {
            return Err(format!("heure « {s} » hors bornes (00:00..23:59)"));
        }
        Ok(h * 60 + m)
    };
    Ok(PlageHoraire {
        debut_min: parse_hm(a)?,
        fin_min: parse_hm(b)?,
    })
}

/// Indique si `minute_du_jour` (`0..1440`) appartient à `plage` (gère les plages
/// à cheval sur minuit comme `23:00-07:00`).
pub fn dans_plage_horaire(minute_du_jour: u16, plage: PlageHoraire) -> bool {
    if plage.debut_min == plage.fin_min {
        return true;
    }
    if plage.debut_min < plage.fin_min {
        minute_du_jour >= plage.debut_min && minute_du_jour < plage.fin_min
    } else {
        minute_du_jour >= plage.debut_min || minute_du_jour < plage.fin_min
    }
}

fn minute_actuelle_avec_fuseau(decalage_heures: i32) -> u16 {
    let secs = unix_secs_maintenant() as i64 + i64::from(decalage_heures) * 3600;
    let mod_jour = secs.rem_euclid(86_400);
    (mod_jour / 60) as u16
}

/// Identité persistée d'un nœud volontaire dans `<dossier>/identite.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IdentiteVolontaire {
    pub pseudo: String,
    pub noeud_id: String,
    pub jeton: String,
    pub parcelle_id: u32,
    pub biome: String,
    pub sessions_terminees: u64,
}

/// Options de `genofauna-lab contribuer`.
pub struct OptionsContribuer {
    pub relais: String,
    pub pseudo: String,
    pub noeud_id: Option<String>,
    pub jeton: Option<String>,
    pub dossier: PathBuf,
    pub config: PathBuf,
    pub cpu_pct: u8,
    pub horaires: Option<String>,
    pub fuseau_heures: i32,
    pub duree_session_s: f64,
    pub sessions: u64,
    pub periode_echange_s: f64,
    pub migrants_par_echange: usize,
    pub soumettre_records: bool,
}

/// Résultat synthétique d'une exécution `contribuer`.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct BilanContribution {
    pub identite: IdentiteVolontaire,
    pub dernier_bilan: BilanNoeud,
    pub record_ig_verifie: Option<u32>,
}

/// Calcule le nombre de threads Rayon à allouer selon `--cpu <10..=100>`.
pub fn threads_pour_budget_cpu(cpu_pct: u8) -> usize {
    let total = thread::available_parallelism()
        .map(std::num::NonZeroUsize::get)
        .unwrap_or(2);
    let pct = usize::from(cpu_pct.clamp(10, 100));
    ((total * pct) / 100).max(1)
}

/// Sélectionne le meilleur candidat évolué (`generation >= GENERATION_MIN_RECORD`)
/// dans les `population-final.json` produits par la session.
fn trouver_meilleur_candidat_record(
    dossier_run: &std::path::Path,
    ilots: &[String],
) -> Option<(genofauna_core::Genome, u32, u64)> {
    let mut meilleur: Option<(genofauna_core::Genome, u32, u64, usize)> = None;
    for nom in ilots {
        let chemin = dossier_run.join(nom).join("population-final.json");
        let Ok(entrees) = lire_entrees(&chemin) else {
            continue;
        };
        for e in entrees {
            if e.generation < GENERATION_MIN_RECORD {
                continue;
            }
            if e.genome.classe() != Classe::Herbivore {
                continue;
            }
            let score_local = e.genome.nombre_cables_actifs() + 2 * e.genome.neurones_caches.len();
            if meilleur.as_ref().is_none_or(|m| score_local > m.3) {
                meilleur = Some((e.genome, e.generation, e.fondateur, score_local));
            }
        }
    }
    meilleur.map(|(g, generation, fond, _)| (g, generation, fond))
}

/// Exécute `genofauna-lab contribuer`.
pub fn commande_contribuer(opt: &OptionsContribuer) -> Result<BilanContribution, String> {
    let pseudo = nettoyer_pseudo(&opt.pseudo)?;
    let plage = match &opt.horaires {
        Some(h) => Some(parse_plage_horaire(h)?),
        None => None,
    };
    fs::create_dir_all(&opt.dossier).map_err(|e| {
        format!(
            "impossible de créer le dossier worker « {} » : {e}",
            opt.dossier.display()
        )
    })?;

    let chemin_id = opt.dossier.join("identite.json");
    let mut client = TransportHttp::avec_jeton(&opt.relais, opt.jeton.clone())?;

    let mut identite =
        if let Some(existante) = charger_json_optionnel::<IdentiteVolontaire>(&chemin_id) {
            client.definir_jeton(existante.jeton.clone());
            existante
        } else {
            let jeton = if let Some(ref j) = opt.jeton {
                j.clone()
            } else {
                let ins = client.inscrire(&pseudo)?;
                ins.jeton
            };
            client.definir_jeton(jeton.clone());
            let id_brut = opt
                .noeud_id
                .clone()
                .unwrap_or_else(|| format!("{}-{}", pseudo.to_lowercase(), std::process::id()));
            let noeud_id = nettoyer_identifiant_noeud(&id_brut)?;
            let parc = client.demander_parcelle(&noeud_id, &pseudo)?;
            let id = IdentiteVolontaire {
                pseudo: pseudo.clone(),
                noeud_id,
                jeton,
                parcelle_id: parc.id,
                biome: parc.biome,
                sessions_terminees: 0,
            };
            ecrire_json_atomique(&chemin_id, &id)?;
            id
        };

    // Rafraîchit l'assignation de parcelle au démarrage.
    if let Ok(parc) = client.demander_parcelle(&identite.noeud_id, &identite.pseudo) {
        identite.parcelle_id = parc.id;
        identite.biome = parc.biome;
    }

    let nb_threads = threads_pour_budget_cpu(opt.cpu_pct);
    println!(
        "=== GENOFAUNA@HOME — Contributeur « {} » (nœud {}, parcelle #{}/96 · {}) ===",
        identite.pseudo,
        identite.noeud_id,
        identite.parcelle_id + 1,
        identite.biome
    );
    println!(
        "  Relais : {}  |  Budget CPU : {} % ({} thread(s))  |  Session : {:.0} s simulées",
        opt.relais, opt.cpu_pct, nb_threads, opt.duree_session_s
    );
    if let Some(ref h) = opt.horaires {
        println!("  Plage horaire active : {h} (UTC{:+})", opt.fuseau_heures);
    }

    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(nb_threads)
        .build()
        .map_err(|e| format!("impossible d'initialiser le pool CPU ({nb_threads} fils) : {e}"))?;

    let arch_cfg = charger_config_archipel(&opt.config)?;
    let noms_ilots: Vec<String> = arch_cfg.ilots.iter().map(|i| i.nom.clone()).collect();

    let dir_run = opt.dossier.join("simulation");
    let nb_sessions = opt.sessions.max(1);
    let mut dernier_bilan = BilanNoeud::default();
    let mut record_ig_verifie = None;

    for session in 1..=nb_sessions {
        if let Some(p) = plage {
            while !dans_plage_horaire(minute_actuelle_avec_fuseau(opt.fuseau_heures), p) {
                println!("  [veille] Hors plage horaire — reprise automatique dès l'ouverture…");
                thread::sleep(Duration::from_secs(30));
            }
        }

        let reprendre = if dir_run.exists() {
            Some(dir_run.clone())
        } else {
            None
        };
        let graine_decalage = u64::from(identite.parcelle_id)
            .wrapping_mul(10_000)
            .wrapping_add(identite.sessions_terminees.wrapping_mul(100));

        let opts_noeud = OptionsGrilleNoeud {
            id: identite.noeud_id.clone(),
            config: opt.config.clone(),
            duree: opt.duree_session_s,
            sortie: dir_run.clone(),
            relais: Some(opt.relais.clone()),
            jeton: Some(identite.jeton.clone()),
            dossier_partage: None,
            periode_echange: opt.periode_echange_s,
            migrants_par_echange: opt.migrants_par_echange,
            graine_decalage,
            population_depart: Vec::new(),
            reprendre,
            sequentiel: nb_threads == 1,
        };

        println!(
            "  [session {session}/{nb_sessions}] Calcul sur parcelle #{}…",
            identite.parcelle_id + 1
        );
        dernier_bilan = pool.install(|| commande_grille_noeud(&opts_noeud))?;
        identite.sessions_terminees += 1;
        ecrire_json_atomique(&chemin_id, &identite)?;

        if opt.soumettre_records
            && let Some((genome, generation, fondateur)) =
                trouver_meilleur_candidat_record(&dir_run, &noms_ilots)
        {
            let cert = CertificatRecord {
                pseudo: identite.pseudo.clone(),
                noeud_id: identite.noeud_id.clone(),
                parcelle_id: Some(identite.parcelle_id),
                genome,
                generation,
                fondateur,
                temps_simule_s: dernier_bilan.temps_s.max(opt.duree_session_s),
                config_nom: opt
                    .config
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("config.toml")
                    .to_string(),
                empreinte_monde: format!("parcelle-{}", identite.parcelle_id),
                ig_estime_client: 0,
            };
            match client.soumettre_record(&cert) {
                Ok(rep) => {
                    println!(
                        "  [Hall of Fame] Record vérifié côté relais : {} IG ({})",
                        rep.ig_verifie, rep.nom_palier
                    );
                    record_ig_verifie = Some(rep.ig_verifie);
                }
                Err(e) => {
                    println!("  [Hall of Fame] Soumission non retenue : {e}");
                }
            }
        }
    }

    if let Ok(tb) = client.lire_tableau_de_bord() {
        println!(
            "  [Grille mondiale] Record : {} IG ({}) · {}/{} parcelles actives · {:.1} h cumulées",
            tb.record_ig_mondial,
            tb.nom_palier_mondial,
            tb.parcelles_actives,
            tb.parcelles_totales,
            tb.heures_simulees_totales
        );
    }

    Ok(BilanContribution {
        identite,
        dernier_bilan,
        record_ig_verifie,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grille::{ConfigServeurRelais, demarrer_serveur_relais_avec_config};
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn plage_horaire_jour_et_nuit_minuit() {
        let nuit = parse_plage_horaire("23:00-07:00").unwrap();
        assert!(dans_plage_horaire(23 * 60 + 30, nuit));
        assert!(dans_plage_horaire(2 * 60, nuit));
        assert!(!dans_plage_horaire(12 * 60, nuit));
        assert!(!dans_plage_horaire(7 * 60, nuit));

        let jour = parse_plage_horaire("08:30-18:00").unwrap();
        assert!(dans_plage_horaire(9 * 60, jour));
        assert!(!dans_plage_horaire(8 * 60, jour));
        assert!(parse_plage_horaire("25:00-07:00").is_err());
    }

    #[test]
    fn contribuer_inscription_parcelle_et_reprise_sur_relais_public() {
        let base =
            std::env::temp_dir().join(format!("genofauna-test-contribuer-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let etat_dir = base.join("relais-etat");
        let worker_dir = base.join("worker-1");
        let racine = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");

        let cfg = ConfigServeurRelais {
            capacite_file: 32,
            mode_public: true,
            etat_dir: Some(etat_dir),
            max_req_par_min: 120,
            jeton_admin: None,
            config_verif: racine.join("config/etape14e-stereo.toml"),
            etalon_verif: racine.join("genomes/etalon-palier1.json"),
            predateur_verif: racine.join("genomes/carnivore-meute-10.json"),
            duree_playback_verif: 5.0,
            duree_fuite_verif: 30.0,
            graines_fuite_verif: 1,
        };
        let arret = Arc::new(AtomicBool::new(false));
        let mut srv =
            demarrer_serveur_relais_avec_config("127.0.0.1:0", cfg, Arc::clone(&arret)).unwrap();
        let url = format!("http://{}", srv.adresse);

        let res = commande_contribuer(&OptionsContribuer {
            relais: url.clone(),
            pseudo: "Volontaire_15".to_string(),
            noeud_id: Some("vol-test-1".to_string()),
            jeton: None,
            dossier: worker_dir.clone(),
            config: racine.join("config/archipel-2x2.toml"),
            cpu_pct: 25,
            horaires: None,
            fuseau_heures: 1,
            duree_session_s: 30.0,
            sessions: 1,
            periode_echange_s: 15.0,
            migrants_par_echange: 2,
            soumettre_records: true,
        })
        .unwrap();

        assert!(res.dernier_bilan.energie_exacte);
        assert_eq!(res.identite.pseudo, "Volontaire_15");
        assert_eq!(res.identite.sessions_terminees, 1);
        assert!(worker_dir.join("identite.json").exists());

        let client = TransportHttp::nouveau(&url).unwrap();
        let tb = client.lire_tableau_de_bord().unwrap();
        assert_eq!(tb.parcelles_actives, 1);
        assert_eq!(tb.noeuds_actifs, 1);

        srv.arreter();
        let _ = fs::remove_dir_all(&base);
    }
}
